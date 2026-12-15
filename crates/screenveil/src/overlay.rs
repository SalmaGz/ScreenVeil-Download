//! The veil: one borderless, topmost window per monitor. Veil windows never close themselves and
//! ignore Alt+F4; only ScreenVeil (shortcut, tray, dashboard) can lift the veil.
//!
//! Each window keeps its rendered scene in a GDI DIB section and paints by blitting it. Fades use
//! the layered-window alpha; Curtain and Bloom just move/scale the finished picture, and twinkling
//! stars and the fading hint redraw only their own small rectangles.
//!
//! Borrow discipline: the thread-local state below is never borrowed across a Win32 call that can
//! send messages to these windows synchronously (create, show, destroy, focus), because the window
//! procedure needs the same state.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::time::Instant;

use screenveil_core::imaging::{blur_snapshot, SmallImage};
use screenveil_core::{BlurLevel, HotkeyGesture, HotkeyModifiers, PrivacyScene, SceneStyle, SceneTransition};
use tiny_skia::{IntRect, Pixmap, PixmapPaint, Transform};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::render::{self, RenderContext, SceneLayers};
use crate::win::capture::{self, CaptureSupport};
use crate::win::monitors::{self, MonitorInfo};
use crate::win::system::{self, ClockText};
use crate::win::{self as w, hwnd, wide, Hwnd};

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayOptions {
    pub animations: bool,
    pub transition_ms: u32,
    pub hint_text: Option<String>,
    pub hint_persistent: bool,
    pub double_click_to_unveil: bool,
    pub hide_cursor: bool,
    pub cover_all_monitors: bool,
    pub toggle_gesture: Option<HotkeyGesture>,
    pub unveil_gesture: Option<HotkeyGesture>,
}

const TIMER_ANIM: usize = 1;
const TIMER_TWINKLE: usize = 2;
const TIMER_CLOCK: usize = 3;
const TIMER_HINT: usize = 4;
const HINT_VISIBLE_SECS: f32 = 3.5;
const HINT_FADE_SECS: f32 = 0.8;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    FadeIn { start: Instant, ms: f32 },
    Shown,
    FadeOut { start: Instant, ms: f32 },
}

struct Win {
    monitor: MonitorInfo,
    options: OverlayOptions,
    scene: PrivacyScene,
    snapshot: Option<SmallImage>,
    layers: SceneLayers,
    clock: ClockText,
    hint: Option<(Pixmap, i32, i32)>,
    hint_opacity: f32,
    shown_at: Instant,
    phase: Phase,
    /// Curtain/Bloom content motion, if still running.
    motion: Option<(SceneTransition, Instant, f32)>,
    dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Drop for Win {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                SelectObject(self.dc, self.old_bitmap);
                DeleteDC(self.dc);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

#[derive(Default)]
struct State {
    veiled: Vec<Hwnd>,
    /// Windows fading out after an unveil.
    closing: Vec<Hwnd>,
    scene: Option<PrivacyScene>,
    previous_foreground: Hwnd,
    /// Where to return focus once the last closing window is gone (cleared if a new veil starts).
    restore_to: Hwnd,
    unveil_target: Hwnd,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static WINDOWS: RefCell<HashMap<Hwnd, Win>> = RefCell::new(HashMap::new());
}

pub fn is_veiled() -> bool {
    STATE.with(|s| !s.borrow().veiled.is_empty())
}

pub fn scene() -> Option<PrivacyScene> {
    STATE.with(|s| s.borrow().scene.clone())
}

pub fn monitor_count() -> usize {
    STATE.with(|s| s.borrow().veiled.len())
}

pub fn veil_windows() -> Vec<Hwnd> {
    STATE.with(|s| s.borrow().veiled.clone())
}

/// Where unveil requests from the veil itself (fallback shortcut, double-click) are posted.
pub fn set_unveil_target(window: Hwnd) {
    STATE.with(|s| s.borrow_mut().unveil_target = window);
}

fn class() -> Vec<u16> {
    w::register_class("ScreenVeil.Veil", wnd_proc, CS_DBLCLKS)
}

// ----------------------------------------------------------------------------------- show / hide

pub fn show(scene: &PrivacyScene, options: &OverlayOptions, instant: bool) -> Result<(), String> {
    finish_closing_now();
    if is_veiled() {
        switch_scene(scene);
        return Ok(());
    }
    let foreground = w::foreground_window();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.previous_foreground = foreground;
        s.restore_to = 0;
    });
    create_windows(scene, options, instant)
}

fn create_windows(scene: &PrivacyScene, options: &OverlayOptions, instant: bool) -> Result<(), String> {
    let started = Instant::now();
    let all = monitors::monitors();
    let monitors: Vec<MonitorInfo> = if options.cover_all_monitors {
        all.clone()
    } else {
        vec![all.iter().find(|m| m.is_primary).unwrap_or(&all[0]).clone()]
    };
    let cursor_monitor = monitors::from_cursor(&monitors).unwrap_or(0);

    // Blur snapshots must be taken before any veil window appears.
    let snapshots: Vec<Option<SmallImage>> = if scene.style == SceneStyle::Blur {
        monitors.iter().map(|m| snapshot(m, scene.blur_level)).collect()
    } else {
        vec![None; monitors.len()]
    };

    let animate = !instant && options.animations && scene.transition != SceneTransition::Instant;
    let clock = system::clock_text();
    let class = class();
    let title = wide("ScreenVeil");
    let mut created = Vec::new();
    for (i, monitor) in monitors.iter().enumerate() {
        let b = monitor.bounds;
        let handle = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                b.x,
                b.y,
                b.width.max(1),
                b.height.max(1),
                null_mut(),
                null_mut(),
                w::instance(),
                null(),
            )
        } as Hwnd;
        if handle == 0 {
            // Never leave half a veil: remove what was already created.
            for h in created {
                destroy(h);
            }
            return Err("CreateWindowEx failed".into());
        }
        // If layering isn't available, stay fully opaque — privacy first, animation second.
        let layered = unsafe { SetLayeredWindowAttributes(hwnd(handle), 0, if animate { 0 } else { 255 }, LWA_ALPHA) != 0 };
        if !layered {
            unsafe {
                let style = GetWindowLongPtrW(hwnd(handle), GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd(handle), GWL_EXSTYLE, style & !(WS_EX_LAYERED as isize));
            }
        }

        let snapshot = snapshots[i].clone();
        let layers = render_layers(scene, monitor, snapshot.as_ref(), &clock, options.animations);
        let hint = (i == cursor_monitor)
            .then(|| options.hint_text.as_deref().filter(|t| !t.trim().is_empty()))
            .flatten()
            .map(|text| {
                let pill = render::render_hint(text, monitor.scale);
                let x = (b.width - pill.width() as i32) / 2;
                let y = b.height - (64.0 * monitor.scale) as i32 - pill.height() as i32;
                (pill, x, y)
            });
        let now = Instant::now();
        let mut win = Win {
            monitor: monitor.clone(),
            options: options.clone(),
            scene: scene.clone(),
            snapshot,
            layers,
            clock: clock.clone(),
            hint,
            hint_opacity: 1.0,
            shown_at: now,
            phase: if animate && layered { Phase::FadeIn { start: now, ms: options.transition_ms as f32 } } else { Phase::Shown },
            motion: (animate && matches!(scene.transition, SceneTransition::Curtain | SceneTransition::Bloom))
                .then_some((scene.transition, now, options.transition_ms as f32 * 1.25)),
            dc: null_mut(),
            bitmap: null_mut(),
            old_bitmap: null_mut(),
            bits: null_mut(),
            width: b.width.max(1),
            height: b.height.max(1),
        };
        allocate_dib(&mut win);
        compose_region(&mut win, None);
        WINDOWS.with(|m| m.borrow_mut().insert(handle, win));
        created.push(handle);
    }

    for (i, &h) in created.iter().enumerate() {
        let b = monitors[i].bounds;
        unsafe {
            SetWindowPos(hwnd(h), HWND_TOPMOST, b.x, b.y, b.width, b.height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    let target = created[cursor_monitor.min(created.len() - 1)];
    unsafe {
        SetForegroundWindow(hwnd(target));
        SetFocus(hwnd(target));
    }
    for &h in &created {
        start_timers(h, animate);
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.veiled = created.clone();
        s.scene = Some(scene.clone());
    });
    crate::log::info(&format!(
        "Veil shown on {} display(s) in {} ms (scene '{}', instant={}).",
        created.len(),
        started.elapsed().as_millis(),
        scene.name,
        !animate
    ));
    Ok(())
}

fn start_timers(h: Hwnd, animate: bool) {
    let (twinkles, hint_fades, has_clock) = WINDOWS.with(|m| {
        m.borrow().get(&h).map_or((false, false, false), |win| {
            (!win.layers.twinkles.is_empty(), win.hint.is_some() && !win.options.hint_persistent, needs_clock(&win.scene))
        })
    });
    if animate {
        w::set_timer(h, TIMER_ANIM, 15);
    }
    if twinkles {
        w::set_timer(h, TIMER_TWINKLE, 50);
    } else {
        w::kill_timer(h, TIMER_TWINKLE);
    }
    if hint_fades {
        w::set_timer(h, TIMER_HINT, 50);
    }
    if has_clock {
        schedule_clock(h);
    } else {
        w::kill_timer(h, TIMER_CLOCK);
    }
}

fn needs_clock(scene: &PrivacyScene) -> bool {
    scene.show_clock || scene.style == SceneStyle::Desktop
}

/// The clock shows hours and minutes, so it only redraws when the minute changes.
fn schedule_clock(h: Hwnd) {
    let now = chrono::Local::now();
    use chrono::Timelike;
    let ms = (60 - now.second()) * 1000 - now.timestamp_subsec_millis().min(999) + 50;
    w::set_timer(h, TIMER_CLOCK, ms.max(100));
}

fn snapshot(monitor: &MonitorInfo, level: BlurLevel) -> Option<SmallImage> {
    let capture = capture::capture(monitor.bounds)?;
    match blur_snapshot(&capture.pixels, capture.width, capture.height, capture.width as usize * 4, level) {
        Ok(img) => Some(img),
        Err(e) => {
            crate::log::error("Blur snapshot failed", &format!("{e:?}"));
            None
        }
    }
}

fn render_layers(scene: &PrivacyScene, monitor: &MonitorInfo, snapshot: Option<&SmallImage>, clock: &ClockText, animate: bool) -> SceneLayers {
    let ctx = RenderContext {
        width: monitor.bounds.width.max(1) as u32,
        height: monitor.bounds.height.max(1) as u32,
        scale: monitor.scale,
        preview: false,
        snapshot,
        clock,
        animate,
    };
    render::render(scene, &ctx)
}

/// Changes the scene while veiled, without ever exposing the screen.
pub fn switch_scene(scene: &PrivacyScene) {
    let windows = veil_windows();
    if windows.is_empty() {
        return;
    }
    let snapshots = if scene.style == SceneStyle::Blur { capture_beneath(&windows, scene.blur_level) } else { vec![None; windows.len()] };
    let clock = system::clock_text();
    for (i, &h) in windows.iter().enumerate() {
        WINDOWS.with(|m| {
            if let Some(win) = m.borrow_mut().get_mut(&h) {
                win.scene = scene.clone();
                win.snapshot = snapshots[i].clone();
                win.clock = clock.clone();
                win.layers = render_layers(scene, &win.monitor, win.snapshot.as_ref(), &clock, win.options.animations);
                compose_region(win, None);
            }
        });
        unsafe {
            InvalidateRect(hwnd(h), null(), 0);
        }
        start_timers(h, false);
    }
    STATE.with(|s| s.borrow_mut().scene = Some(scene.clone()));
}

/// Captures what is underneath the veil by briefly excluding our own windows from capture.
/// Nothing changes on screen while this happens.
fn capture_beneath(windows: &[Hwnd], level: BlurLevel) -> Vec<Option<SmallImage>> {
    if capture::support() != CaptureSupport::Exclude {
        return vec![None; windows.len()];
    }
    for &h in windows {
        capture::set_excluded(h, true);
    }
    capture::dwm_flush();
    capture::dwm_flush();
    let monitors: Vec<MonitorInfo> =
        windows.iter().filter_map(|h| WINDOWS.with(|m| m.borrow().get(h).map(|w| w.monitor.clone()))).collect();
    let result = monitors.iter().map(|m| snapshot(m, level)).collect();
    for &h in windows {
        capture::set_excluded(h, false);
    }
    result
}

pub fn hide(options: &OverlayOptions, instant: bool) {
    let (windows, previous) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let windows = std::mem::take(&mut s.veiled);
        s.scene = None;
        if !windows.is_empty() {
            s.restore_to = s.previous_foreground;
            s.closing.extend(windows.iter().copied());
        }
        (windows, s.previous_foreground)
    });
    if windows.is_empty() {
        return;
    }
    for &h in &windows {
        w::kill_timer(h, TIMER_TWINKLE);
        w::kill_timer(h, TIMER_CLOCK);
        w::kill_timer(h, TIMER_HINT);
    }
    let fade = !instant && options.animations;
    if fade {
        let ms = options.transition_ms.min(220) as f32;
        let start = Instant::now();
        for &h in &windows {
            WINDOWS.with(|m| {
                if let Some(win) = m.borrow_mut().get_mut(&h) {
                    // Replaces any fade-in still running, so the two never fight over the alpha.
                    win.phase = Phase::FadeOut { start, ms };
                    win.motion = None;
                }
            });
            w::set_timer(h, TIMER_ANIM, 15);
        }
    } else {
        for h in windows {
            destroy(h);
        }
    }
    let _ = previous;
}

/// Removes windows that are still fading out (a new veil is about to appear). Focus is not handed
/// back to the previous app in that case — the new veil takes it.
fn finish_closing_now() {
    let closing = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.restore_to = 0;
        std::mem::take(&mut s.closing)
    });
    for h in closing {
        destroy(h);
    }
}

/// Recreates the veil after a display change, creating new windows before removing old ones.
pub fn rebuild(options: &OverlayOptions) {
    let (old, scene) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        (std::mem::take(&mut s.veiled), s.scene.clone())
    });
    let Some(scene) = scene else { return };
    if old.is_empty() {
        return;
    }
    if create_windows(&scene, options, true).is_err() {
        // Keep the old veil rather than exposing the screen.
        STATE.with(|s| s.borrow_mut().veiled = old);
        return;
    }
    for h in old {
        destroy(h);
    }
}

fn destroy(h: Hwnd) {
    unsafe {
        DestroyWindow(hwnd(h));
    }
}

// ------------------------------------------------------------------------------------ drawing

fn allocate_dib(win: &mut Win) {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = win.width;
        info.bmiHeader.biHeight = -win.height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut std::ffi::c_void = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(null_mut());
        win.old_bitmap = SelectObject(dc, bitmap);
        win.dc = dc;
        win.bitmap = bitmap;
        win.bits = bits.cast();
    }
}

/// Redraws `rect` (or everything) into the DIB: scene layers, twinkles at the current time, the hint.
fn compose_region(win: &mut Win, rect: Option<IntRect>) {
    if win.bits.is_null() {
        return;
    }
    let full = IntRect::from_xywh(0, 0, win.width as u32, win.height as u32).unwrap();
    let Some(rect) = rect.unwrap_or(full).intersect(&full) else { return };
    let Some(mut out) = Pixmap::new(rect.width(), rect.height()) else { return };
    let t = win.shown_at.elapsed().as_secs_f32();
    win.layers.compose(rect, t, &mut out);
    if let Some((pill, x, y)) = &win.hint {
        if win.hint_opacity > 0.0 {
            let paint = PixmapPaint { opacity: win.hint_opacity, ..Default::default() };
            out.draw_pixmap(x - rect.x(), y - rect.y(), pill.as_ref(), &paint, Transform::identity(), None);
        }
    }
    let stride = win.width as usize * 4;
    let dib = unsafe { std::slice::from_raw_parts_mut(win.bits, stride * win.height as usize) };
    let src = out.data();
    let row_bytes = rect.width() as usize * 4;
    for row in 0..rect.height() as usize {
        let s = &src[row * row_bytes..(row + 1) * row_bytes];
        let start = (rect.y() as usize + row) * stride + rect.x() as usize * 4;
        let d = &mut dib[start..start + row_bytes];
        for (dp, sp) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
            dp[0] = sp[2];
            dp[1] = sp[1];
            dp[2] = sp[0];
            dp[3] = 255;
        }
    }
}

fn paint(h: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        WINDOWS.with(|m| {
            let map = m.borrow();
            let Some(win) = map.get(&(h as Hwnd)) else { return };
            if win.dc.is_null() {
                return;
            }
            let (wd, ht) = (win.width, win.height);
            match win.motion {
                Some((transition, start, ms)) => {
                    let p = (start.elapsed().as_secs_f32() * 1000.0 / ms.max(1.0)).min(1.0);
                    let ease = 1.0 - (1.0 - p).powi(3);
                    if transition == SceneTransition::Curtain {
                        let offset = (-(ht as f32) * 0.07 * (1.0 - ease)).round() as i32;
                        let bg = win.layers.background;
                        let brush = CreateSolidBrush((bg.b as u32) << 16 | (bg.g as u32) << 8 | bg.r as u32);
                        let band = RECT { left: 0, top: ht + offset, right: wd, bottom: ht };
                        FillRect(dc, &band, brush);
                        DeleteObject(brush);
                        BitBlt(dc, 0, offset, wd, ht, win.dc, 0, 0, SRCCOPY);
                    } else {
                        let scale = 1.06 - 0.06 * ease;
                        let (sw, sh) = ((wd as f32 / scale) as i32, (ht as f32 / scale) as i32);
                        SetStretchBltMode(dc, COLORONCOLOR);
                        StretchBlt(dc, 0, 0, wd, ht, win.dc, (wd - sw) / 2, (ht - sh) / 2, sw, sh, SRCCOPY);
                    }
                }
                None => {
                    BitBlt(dc, 0, 0, wd, ht, win.dc, 0, 0, SRCCOPY);
                }
            }
        });
        EndPaint(h, &ps);
    }
}

enum TickResult {
    Continue,
    Stop,
    Destroy,
}

fn anim_tick(h: Hwnd) {
    let result = WINDOWS.with(|m| {
        let mut map = m.borrow_mut();
        let Some(win) = map.get_mut(&h) else { return TickResult::Stop };
        let mut busy = false;
        let mut destroy_now = false;
        match win.phase {
            Phase::FadeIn { start, ms } => {
                let t = (start.elapsed().as_secs_f32() * 1000.0 / ms.max(1.0)).min(1.0);
                let level = 1.0 - (1.0 - t).powi(3);
                unsafe { SetLayeredWindowAttributes(hwnd(h), 0, (255.0 * level).round() as u8, LWA_ALPHA) };
                if t >= 1.0 {
                    win.phase = Phase::Shown;
                } else {
                    busy = true;
                }
            }
            Phase::FadeOut { start, ms } => {
                let t = (start.elapsed().as_secs_f32() * 1000.0 / ms.max(1.0)).min(1.0);
                unsafe { SetLayeredWindowAttributes(hwnd(h), 0, (255.0 * (1.0 - t * t)).round() as u8, LWA_ALPHA) };
                if t >= 1.0 {
                    destroy_now = true;
                } else {
                    busy = true;
                }
            }
            Phase::Shown => {}
        }
        if let Some((_, start, ms)) = win.motion {
            if start.elapsed().as_secs_f32() * 1000.0 >= ms {
                win.motion = None;
            } else {
                busy = true;
            }
            unsafe { InvalidateRect(hwnd(h), null(), 0) };
        }
        if destroy_now {
            TickResult::Destroy
        } else if busy {
            TickResult::Continue
        } else {
            TickResult::Stop
        }
    });
    match result {
        TickResult::Continue => {}
        TickResult::Stop => w::kill_timer(h, TIMER_ANIM),
        TickResult::Destroy => {
            w::kill_timer(h, TIMER_ANIM);
            destroy(h);
        }
    }
}

fn twinkle_tick(h: Hwnd) {
    WINDOWS.with(|m| {
        let mut map = m.borrow_mut();
        let Some(win) = map.get_mut(&h) else { return };
        let rects: Vec<IntRect> = win.layers.twinkles.iter().map(|t| t.bounds()).collect();
        for rect in rects {
            compose_region(win, Some(rect));
            let r = RECT { left: rect.x(), top: rect.y(), right: rect.right(), bottom: rect.bottom() };
            unsafe { InvalidateRect(hwnd(h), &r, 0) };
        }
    });
}

fn hint_tick(h: Hwnd) {
    let done = WINDOWS.with(|m| {
        let mut map = m.borrow_mut();
        let Some(win) = map.get_mut(&h) else { return true };
        let t = win.shown_at.elapsed().as_secs_f32();
        if t < HINT_VISIBLE_SECS {
            return false;
        }
        win.hint_opacity = (1.0 - (t - HINT_VISIBLE_SECS) / HINT_FADE_SECS).max(0.0);
        let Some((pill, x, y)) = &win.hint else { return true };
        let rect = IntRect::from_xywh(*x, *y, pill.width(), pill.height()).unwrap();
        let finished = win.hint_opacity <= 0.0;
        compose_region(win, Some(rect));
        if finished {
            win.hint = None;
        }
        let r = RECT { left: rect.x(), top: rect.y(), right: rect.right(), bottom: rect.bottom() };
        unsafe { InvalidateRect(hwnd(h), &r, 0) };
        finished
    });
    if done {
        w::kill_timer(h, TIMER_HINT);
    }
}

fn clock_tick(h: Hwnd) {
    let clock = system::clock_text();
    let changed = WINDOWS.with(|m| {
        let mut map = m.borrow_mut();
        let Some(win) = map.get_mut(&h) else { return false };
        if win.clock == clock {
            return true;
        }
        win.clock = clock.clone();
        let (twinkles, animate) = (std::mem::take(&mut win.layers.twinkles), win.options.animations);
        win.layers = render_layers(&win.scene, &win.monitor, win.snapshot.as_ref(), &clock, animate);
        if win.layers.twinkles.is_empty() {
            win.layers.twinkles = twinkles;
        }
        compose_region(win, None);
        true
    });
    if changed {
        unsafe { InvalidateRect(hwnd(h), null(), 0) };
        schedule_clock(h);
    }
}

fn current_modifiers() -> HotkeyModifiers {
    let down = |vk: VIRTUAL_KEY| unsafe { GetKeyState(vk as i32) as u16 & 0x8000 != 0 };
    let mut m = HotkeyModifiers::NONE;
    if down(VK_CONTROL) {
        m |= HotkeyModifiers::CONTROL;
    }
    if down(VK_MENU) {
        m |= HotkeyModifiers::ALT;
    }
    if down(VK_SHIFT) {
        m |= HotkeyModifiers::SHIFT;
    }
    if down(VK_LWIN) || down(VK_RWIN) {
        m |= HotkeyModifiers::WINDOWS;
    }
    m
}

fn request_unveil() {
    let target = STATE.with(|s| s.borrow().unveil_target);
    w::post(target, crate::controller::WM_APP_UNVEIL_REQUEST, 0, 0);
}

unsafe extern "system" fn wnd_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let key = h as Hwnd;
    match msg {
        WM_PAINT => {
            paint(h);
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            match wp {
                TIMER_ANIM => anim_tick(key),
                TIMER_TWINKLE => twinkle_tick(key),
                TIMER_HINT => hint_tick(key),
                TIMER_CLOCK => clock_tick(key),
                _ => {}
            }
            0
        }
        WM_WINDOWPOSCHANGING if lp != 0 => {
            // Whatever moves us (DPI changes, Win+arrow, minimise attempts), stay glued to the monitor.
            let bounds = WINDOWS.with(|m| m.borrow().get(&key).map(|w| w.monitor.bounds));
            if let Some(b) = bounds {
                let pos = &mut *(lp as *mut WINDOWPOS);
                pos.x = b.x;
                pos.y = b.y;
                pos.cx = b.width;
                pos.cy = b.height;
                pos.flags &= !(SWP_NOMOVE | SWP_NOSIZE);
            }
            0
        }
        WM_DPICHANGED => 0,
        // Only ScreenVeil closes the veil (with DestroyWindow); ignore Alt+F4 and close requests.
        WM_CLOSE => 0,
        WM_SYSCOMMAND => {
            let command = (wp & 0xFFF0) as u32;
            if matches!(command, SC_CLOSE | SC_MINIMIZE | SC_MAXIMIZE | SC_MOVE | SC_SIZE | SC_KEYMENU) {
                0
            } else {
                DefWindowProcW(h, msg, wp, lp)
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wp as u32;
            let modifiers = current_modifiers();
            if vk == VK_F4 as u32 && modifiers.contains(HotkeyModifiers::ALT) {
                return 0;
            }
            // Normally the global shortcut handles this; this is a fallback if registration failed.
            let gesture = HotkeyGesture::new(modifiers, vk);
            let matches = WINDOWS.with(|m| {
                m.borrow().get(&key).is_some_and(|w| Some(gesture) == w.options.toggle_gesture || Some(gesture) == w.options.unveil_gesture)
            });
            if matches {
                request_unveil();
            }
            0
        }
        WM_SYSCHAR | WM_SYSKEYUP => 0,
        WM_LBUTTONDBLCLK => {
            if WINDOWS.with(|m| m.borrow().get(&key).is_some_and(|w| w.options.double_click_to_unveil)) {
                request_unveil();
            }
            0
        }
        WM_SETCURSOR => {
            if WINDOWS.with(|m| m.borrow().get(&key).is_some_and(|w| w.options.hide_cursor)) {
                SetCursor(null_mut());
            } else {
                SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            }
            1
        }
        WM_DESTROY => {
            for id in [TIMER_ANIM, TIMER_TWINKLE, TIMER_CLOCK, TIMER_HINT] {
                KillTimer(h, id);
            }
            let removed = WINDOWS.with(|m| m.borrow_mut().remove(&key));
            drop(removed);
            let restore = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let was_closing = s.closing.contains(&key);
                s.closing.retain(|&c| c != key);
                s.veiled.retain(|&c| c != key);
                if was_closing && s.closing.is_empty() && s.veiled.is_empty() {
                    std::mem::take(&mut s.restore_to)
                } else {
                    0
                }
            });
            if restore != 0 {
                w::set_foreground(restore);
            }
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
