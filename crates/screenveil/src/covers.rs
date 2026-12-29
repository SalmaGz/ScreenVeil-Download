//! Cover areas: an always-on-top patch over a chosen part of the screen, so a chat, an email or a
//! document stays hidden while the rest of the PC is used normally.
//!
//! * A cover is a borderless topmost window that never takes keyboard focus.
//! * It shows either a soft blur of what was underneath (one in-memory snapshot, taken when the
//!   cover appears) or the matching part of the laptop's wallpaper.
//! * For privacy a cover is locked: it can't be moved, resized, clicked away or closed. Only the
//!   cover shortcut (Ctrl+Alt+B by default) removes it, and the next press chooses a new area.
//! * A cover can also follow a window: it moves, resizes, hides and comes back with it, and goes
//!   away when the window is closed.
//! * Covers are ordinary windows for screen capture, so screenshots and screen shares show the
//!   cover too.
//!
//! Choosing an area uses a dimmed full-screen layer where the user drags a rectangle, or clicks a
//! window to cover that window.
//!
//! Borrow discipline (same as the veil): the thread-local state is never borrowed across a Win32
//! call that can synchronously send messages to these windows (create, show, destroy).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use screenveil_core::i18n::{tr, Key};
use screenveil_core::imaging::{box_blur, downscale, BlurProfile};
use screenveil_core::{BlurLevel, CoverArea, CoverLook, Language, PrivacyScene, Rgba, SceneStyle};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use uuid::Uuid;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_EXCLUDED_FROM_PEEK};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::render;
use crate::win::capture::{self, CapturedPixels};
use crate::win::monitors::{self, MonitorInfo, PixelRect};
use crate::win::{self as w, hwnd, wide, window, Hwnd};

/// Posted to the controller when the user finishes (or cancels) choosing an area.
pub const WM_APP_COVER_SELECTED: u32 = WM_APP + 20;
/// Posted to the controller when a window that a cover follows was closed.
pub const WM_APP_COVERED_WINDOW_CLOSED: u32 = WM_APP + 21;

const TIMER_FOLLOW: usize = 1;
/// How often a cover checks where its window is. Checking works for every window; Windows doesn't
/// report the moves of apps running as administrator.
const FOLLOW_MS: u32 = 15;
/// Moving the mouse less than this while pressing it is a click, not a drag.
const CLICK_SIZE: i32 = 6;
/// Posted to the selection layer to take the focus back.
const WM_APP_TAKE_FOCUS: u32 = WM_APP + 23;
/// Just after the selection layer opens, losing the focus isn't the user switching apps: the
/// dashboard minimizing itself or the tray menu closing hands it to another window. The layer
/// takes it back instead of cancelling.
const FOCUS_GRACE: Duration = Duration::from_millis(1500);

/// What the user chose to cover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub rect: PixelRect,
    /// Set when the cover should follow this window.
    pub window: Option<Hwnd>,
}

/// How blur covers look: the strength and tint of the user's blur scene.
#[derive(Debug, Clone, PartialEq)]
pub struct BlurStyle {
    pub level: BlurLevel,
    pub tint: Rgba,
    pub tint_opacity: f64,
}

impl BlurStyle {
    pub fn from_scenes(scenes: &[PrivacyScene], active: Uuid) -> Self {
        // Prefer the active scene if it is a blur, otherwise the first blur scene.
        let scene = scenes
            .iter()
            .find(|s| s.id == active && s.style == SceneStyle::Blur)
            .or_else(|| scenes.iter().find(|s| s.style == SceneStyle::Blur));
        match scene {
            Some(s) => Self { level: s.blur_level, tint: Rgba::parse_or(&s.primary_color, Rgba::rgb(0xF6, 0xEE, 0xFF)), tint_opacity: s.tint_opacity },
            None => Self::default(),
        }
    }
}

impl Default for BlurStyle {
    fn default() -> Self {
        Self { level: BlurLevel::Strong, tint: Rgba::rgb(0xF6, 0xEE, 0xFF), tint_opacity: 0.35 }
    }
}

struct Cover {
    area: CoverArea,
    /// Rendered content, 32-bit BGRA, top-down.
    bgra: Vec<u8>,
    image_w: i32,
    image_h: i32,
}

struct Selection {
    origin: (i32, i32),
    anchor: Option<(i32, i32)>,
    current: (i32, i32),
    scale: f32,
    was_active: bool,
    started: Instant,
    lang: Language,
}

thread_local! {
    static COVERS: RefCell<HashMap<Hwnd, Cover>> = RefCell::new(HashMap::new());
    static SELECTION: RefCell<Option<(Hwnd, Selection)>> = const { RefCell::new(None) };
    static RESULT: RefCell<Option<Choice>> = const { RefCell::new(None) };
    static TARGET: Cell<Hwnd> = const { Cell::new(0) };
}

/// Where the selection result is posted (the controller window).
pub fn set_target(window: Hwnd) {
    TARGET.with(|t| t.set(window));
}

fn rect_of(area: &CoverArea) -> PixelRect {
    PixelRect { x: area.x, y: area.y, width: area.width, height: area.height }
}

// ----------------------------------------------------------------------------------- syncing

/// Makes the cover windows match `areas`: creates new ones and removes the rest. A cover never
/// changes once it is on screen; a different area is always a new cover.
pub fn sync(areas: &[CoverArea], style: &BlurStyle) {
    let existing: Vec<(Hwnd, Uuid)> = COVERS.with(|c| c.borrow().iter().map(|(h, cover)| (*h, cover.area.id)).collect());

    for (h, id) in &existing {
        if !areas.iter().any(|a| a.id == *id) {
            destroy(*h);
        }
    }

    // Create the new ones. Blur snapshots are taken before the windows appear.
    let new_areas: Vec<&CoverArea> = areas.iter().filter(|a| !existing.iter().any(|(_, id)| *id == a.id)).collect();
    if new_areas.is_empty() {
        return;
    }
    if new_areas.iter().any(|a| a.look == CoverLook::Blur) {
        // Let anything that just closed (like the selection layer) leave the screen first.
        capture::dwm_flush();
        capture::dwm_flush();
    }
    let prepared: Vec<(CoverArea, Vec<u8>, i32, i32)> = new_areas
        .into_iter()
        .map(|area| {
            let beneath = if area.look == CoverLook::Blur { capture::capture(rect_of(area)) } else { None };
            let (bgra, iw, ih) = render_content(area, style, beneath.as_ref());
            (area.clone(), bgra, iw, ih)
        })
        .collect();
    for (area, bgra, iw, ih) in prepared {
        create(area, bgra, iw, ih);
    }
}

/// Removes every cover window.
pub fn destroy_all() {
    let handles: Vec<Hwnd> = COVERS.with(|c| c.borrow().keys().copied().collect());
    for h in handles {
        destroy(h);
    }
}

fn class() -> Vec<u16> {
    w::register_class("ScreenVeil.Cover", cover_proc, 0)
}

fn create(area: CoverArea, bgra: Vec<u8>, image_w: i32, image_h: i32) {
    let r = rect_of(&area);
    let class = class();
    let title = wide("ScreenVeil cover");
    let follows = area.window;
    // A cover over an area stays on top of everything. One that follows a window stays just above
    // that window instead (see keep_above), so it isn't created always-on-top.
    let topmost = if follows.is_some() { 0 } else { WS_EX_TOPMOST };
    let handle = unsafe {
        CreateWindowExW(
            topmost | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            r.x,
            r.y,
            r.width,
            r.height,
            null_mut(),
            null_mut(),
            w::instance(),
            null(),
        )
    } as Hwnd;
    if handle == 0 {
        crate::log::error("Creating a cover failed", "CreateWindowEx returned null");
        return;
    }
    crate::log::info(&format!("Cover shown: {}x{} at {},{} ({:?}).", r.width, r.height, r.x, r.y, area.look));
    COVERS.with(|c| c.borrow_mut().insert(handle, Cover { area, bgra, image_w, image_h }));
    unsafe {
        // Hovering a taskbar button "peeks" at that window by hiding every other one. The cover
        // stays, or peeking at the covered window would show what it hides.
        let stay: BOOL = 1;
        DwmSetWindowAttribute(hwnd(handle), DWMWA_EXCLUDED_FROM_PEEK as _, &stay as *const BOOL as *const _, size_of::<BOOL>() as u32);
        SetWindowPos(hwnd(handle), if follows.is_some() { HWND_TOP } else { HWND_TOPMOST }, r.x, r.y, r.width, r.height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    if let Some(target) = follows {
        keep_above(handle, target);
        w::set_timer(handle, TIMER_FOLLOW, FOLLOW_MS);
    }
}

/// Puts a cover that follows `target` just above it in the z-order. Windows you bring in front of
/// the covered window then stay in front of its cover too, and an always-on-top window is still
/// covered.
fn keep_above(cover: Hwnd, target: Hwnd) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let target_on_top = window::is_topmost(target);
    unsafe {
        // The veil guard raises covers over a switcher it closed; drop back into the window's band.
        if window::is_topmost(cover) != target_on_top {
            SetWindowPos(hwnd(cover), if target_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, flags);
        }
        let above = GetWindow(hwnd(target), GW_HWNDPREV);
        if above == hwnd(cover) {
            return;
        }
        // Directly above the window, or at the top of its band when nothing in that band is above it.
        let after = if above.is_null() || window::is_topmost(above as Hwnd) != target_on_top {
            if target_on_top { HWND_TOPMOST } else { HWND_TOP }
        } else {
            above
        };
        SetWindowPos(hwnd(cover), after, 0, 0, 0, 0, flags);
    }
}

/// Keeps a cover exactly over the window it follows.
fn follow(cover: Hwnd) {
    let Some((target, old)) = COVERS.with(|c| c.borrow().get(&cover).and_then(|c| Some((c.area.window?, rect_of(&c.area))))) else { return };
    if !w::is_window(target) {
        w::kill_timer(cover, TIMER_FOLLOW);
        w::post(TARGET.with(|t| t.get()), WM_APP_COVERED_WINDOW_CLOSED, 0, 0);
        return;
    }
    let shown = unsafe { IsWindowVisible(hwnd(cover)) } != 0;
    let Some(now) = window::visible_frame(target) else {
        if shown {
            unsafe {
                ShowWindow(hwnd(cover), SW_HIDE);
            }
        }
        return;
    };
    if !shown || now != old {
        // The window only accepts the position that is written here (see WM_WINDOWPOSCHANGING).
        COVERS.with(|c| {
            if let Some(c) = c.borrow_mut().get_mut(&cover) {
                (c.area.x, c.area.y, c.area.width, c.area.height) = (now.x, now.y, now.width, now.height);
            }
        });
        unsafe {
            SetWindowPos(hwnd(cover), null_mut(), now.x, now.y, now.width, now.height, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER);
            if (now.width, now.height) != (old.width, old.height) {
                InvalidateRect(hwnd(cover), null(), 0);
            }
        }
    }
    // Stay below the veil while it's up: it is always on top, so only an always-on-top window's
    // cover could rise above it.
    if !(crate::overlay::is_veiled() && window::is_topmost(target)) {
        keep_above(cover, target);
    }
}

fn destroy(h: Hwnd) {
    // Mark it as ours to remove; the window refuses every other way of closing.
    COVERS.with(|c| {
        if let Ok(mut map) = c.try_borrow_mut() {
            map.remove(&h);
        }
    });
    unsafe {
        DestroyWindow(hwnd(h));
    }
}

// ---------------------------------------------------------------------------------- rendering

fn monitor_for(rect: PixelRect) -> MonitorInfo {
    let all = monitors::monitors();
    let (cx, cy) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
    all.iter().find(|m| m.bounds.contains(cx, cy)).cloned().unwrap_or_else(|| all[0].clone())
}

/// Draws a cover's picture at its size. Returns BGRA bytes and the size.
fn render_content(area: &CoverArea, style: &BlurStyle, beneath: Option<&CapturedPixels>) -> (Vec<u8>, i32, i32) {
    let rect = rect_of(area);
    let (wd, ht) = (rect.width.max(1) as u32, rect.height.max(1) as u32);
    let Some(mut pixmap) = Pixmap::new(wd, ht) else { return (vec![0; 4], 1, 1) };
    let monitor = monitor_for(rect);

    match area.look {
        CoverLook::Blur => {
            let profile = BlurProfile::for_level(style.level);
            pixmap.fill(render::color(style.tint.with_alpha(255)));
            if let Some(cap) = beneath {
                // Shrink by the same factor the full-screen veil would use on this monitor, so text
                // becomes just as unreadable no matter how small the cover is.
                let factor = profile.factor_for(monitor.bounds.width.max(1) as u32);
                if let Ok(mut small) = downscale(&cap.pixels, cap.width, cap.height, cap.width as usize * 4, factor) {
                    if box_blur(&mut small.pixels, small.width, small.height, profile.radius, profile.passes).is_ok() {
                        render::draw_smooth_snapshot(&mut pixmap, &small, false);
                    }
                }
                let tint = style.tint_opacity.max(profile.minimum_tint).clamp(0.0, 1.0);
                render::fill_rect(&mut pixmap, 0.0, 0.0, wd as f32, ht as f32, style.tint.with_alpha((tint * 255.0) as u8), Transform::identity());
            }
        }
        CoverLook::Wallpaper => {
            pixmap.fill(render::color(Rgba::rgb(0xCD, 0xB8, 0xF7)));
            let m = monitor.bounds;
            let image = crate::win::system::wallpaper_path().and_then(|p| render::load_image(&p, (m.width.max(1) as u32).min(3840)));
            if let Some(image) = image {
                // Lay the wallpaper out exactly as Windows does on this monitor ("Fill"), then show
                // only the part under the cover.
                let source: &Pixmap = &image;
                let (iw, ih) = (source.width() as f32, source.height() as f32);
                let (mw, mh) = (m.width as f32, m.height as f32);
                let s = (mw / iw).max(mh / ih);
                let tx = (mw - iw * s) / 2.0 - (rect.x - m.x) as f32;
                let ty = (mh - ih * s) / 2.0 - (rect.y - m.y) as f32;
                let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
                pixmap.draw_pixmap(0, 0, source.as_ref(), &paint, Transform::from_row(s, 0.0, 0.0, s, tx, ty), None);
            }
        }
    }

    // A faint edge so the covered part reads as a deliberate, tidy patch.
    let edge = Rgba::argb(0x70, 0xFF, 0xFF, 0xFF);
    let (fw, fh) = (wd as f32, ht as f32);
    render::fill_rect(&mut pixmap, 0.0, 0.0, fw, 1.0, edge, Transform::identity());
    render::fill_rect(&mut pixmap, 0.0, fh - 1.0, fw, 1.0, edge, Transform::identity());
    render::fill_rect(&mut pixmap, 0.0, 0.0, 1.0, fh, edge, Transform::identity());
    render::fill_rect(&mut pixmap, fw - 1.0, 0.0, 1.0, fh, edge, Transform::identity());

    let bgra = pixmap.data().chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    (bgra, wd as i32, ht as i32)
}

/// Draws a BGRA image into `dc`, stretched to the destination rectangle.
unsafe fn stretch_bgra(dc: HDC, dest: (i32, i32, i32, i32), bgra: &[u8], width: i32, height: i32) {
    if bgra.len() < (width.max(0) * height.max(0) * 4) as usize {
        return;
    }
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    SetStretchBltMode(dc, HALFTONE);
    StretchDIBits(dc, dest.0, dest.1, dest.2, dest.3, 0, 0, width, height, bgra.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
}

// ------------------------------------------------------------------------------- cover windows

fn lparam_point(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32)
}

fn client_size(h: HWND) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe {
        GetClientRect(h, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

/// Mouse messages a cover swallows: it has no moving, resizing, clicking or menu of any kind.
fn is_mouse_input(msg: u32) -> bool {
    matches!(
        msg,
        WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_LBUTTONDBLCLK
            | WM_RBUTTONDOWN
            | WM_RBUTTONUP
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN
            | WM_MBUTTONUP
            | WM_MBUTTONDBLCLK
            | WM_XBUTTONDOWN
            | WM_XBUTTONUP
            | WM_XBUTTONDBLCLK
            | WM_MOUSEWHEEL
            | WM_MOUSEHWHEEL
            | WM_CONTEXTMENU
    )
}

unsafe extern "system" fn cover_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let key = h as Hwnd;
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let (cw, ch) = client_size(h);
            COVERS.with(|c| {
                if let Ok(map) = c.try_borrow() {
                    if let Some(cover) = map.get(&key) {
                        stretch_bgra(dc, (0, 0, cw, ch), &cover.bgra, cover.image_w, cover.image_h);
                    }
                }
            });
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER if wp == TIMER_FOLLOW => {
            follow(key);
            0
        }
        // Clicking a cover never takes the keyboard away from the app being used.
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            1
        }
        m if is_mouse_input(m) => 0,
        // Nothing may move or resize a cover (not even Windows' own snapping or arranging).
        WM_WINDOWPOSCHANGING => {
            let pos = &mut *(lp as *mut WINDOWPOS);
            let fixed = COVERS.with(|c| c.try_borrow().ok().and_then(|m| m.get(&key).map(|cv| rect_of(&cv.area))));
            if let Some(r) = fixed {
                pos.x = r.x;
                pos.y = r.y;
                pos.cx = r.width;
                pos.cy = r.height;
            }
            0
        }
        WM_SYSCOMMAND => 0,
        // Changing only the display scaling moves windows too, without always sending WM_DISPLAYCHANGE.
        WM_DPICHANGED => {
            w::post(TARGET.with(|t| t.get()), WM_DISPLAYCHANGE, 0, 0);
            0
        }
        // Only the cover shortcut removes a cover.
        WM_CLOSE => 0,
        WM_DESTROY => {
            COVERS.with(|c| {
                if let Ok(mut map) = c.try_borrow_mut() {
                    map.remove(&key);
                }
            });
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

// ---------------------------------------------------------------------------- choosing an area

/// The color made fully transparent in the selection layer, so the chosen area shows clearly.
const KEY: COLORREF = 0x00FE00FF;
const DIM: COLORREF = 0x00451F2A; // #2A1F45 as 0x00BBGGRR

pub fn is_selecting() -> bool {
    SELECTION.with(|s| s.borrow().is_some())
}

/// Closes the selection layer without choosing anything.
pub fn cancel_selection() {
    let handle = SELECTION.with(|s| s.borrow().as_ref().map(|(h, _)| *h));
    if let Some(h) = handle {
        finish_selection(h, None);
    }
}

/// What the user chose, or `None` if they cancelled.
pub fn take_selection() -> Option<Choice> {
    RESULT.with(|r| r.borrow_mut().take())
}

/// Shows the dimmed layer where the user drags out a new cover area.
pub fn start_selection(lang: Language) -> bool {
    if is_selecting() {
        return true;
    }
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
        )
    };
    let scale = monitors::monitors().iter().find(|m| m.is_primary).map(|m| m.scale).unwrap_or(1.0);
    let class = w::register_class("ScreenVeil.SelectArea", select_proc, 0);
    let title = wide(tr(lang, Key::covers_select_title));
    let handle = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            vx,
            vy,
            vw,
            vh,
            null_mut(),
            null_mut(),
            w::instance(),
            null(),
        )
    } as Hwnd;
    if handle == 0 {
        crate::log::error("Choosing an area failed", "CreateWindowEx returned null");
        return false;
    }
    crate::log::info("Choosing an area to cover.");
    RESULT.with(|r| r.borrow_mut().take());
    SELECTION.with(|s| *s.borrow_mut() = Some((handle, Selection { origin: (vx, vy), anchor: None, current: (0, 0), scale, was_active: false, started: Instant::now(), lang })));
    unsafe {
        SetLayeredWindowAttributes(hwnd(handle), KEY, 150, LWA_ALPHA | LWA_COLORKEY);
        SetWindowPos(hwnd(handle), HWND_TOPMOST, vx, vy, vw, vh, SWP_SHOWWINDOW);
        SetForegroundWindow(hwnd(handle));
        SetFocus(hwnd(handle));
    }
    true
}

fn finish_selection(h: Hwnd, result: Option<Choice>) {
    match result {
        Some(Choice { rect: r, window }) => crate::log::info(&format!("{} chosen: {}x{} at {},{}.", if window.is_some() { "Window" } else { "Area" }, r.width, r.height, r.x, r.y)),
        None => crate::log::info("Choosing an area was cancelled."),
    }
    RESULT.with(|r| *r.borrow_mut() = result);
    SELECTION.with(|s| s.borrow_mut().take());
    unsafe {
        DestroyWindow(hwnd(h));
    }
    w::post(TARGET.with(|t| t.get()), WM_APP_COVER_SELECTED, 0, 0);
}

/// What to do when the selection layer stops being the active window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusLost {
    Ignore,
    TakeBack,
    Cancel,
}

fn focus_lost(was_active: bool, dragging: bool, open_for: Duration) -> FocusLost {
    if !was_active {
        FocusLost::Ignore
    } else if !dragging && open_for < FOCUS_GRACE {
        FocusLost::TakeBack
    } else {
        FocusLost::Cancel
    }
}

fn normalized(a: (i32, i32), b: (i32, i32)) -> (i32, i32, i32, i32) {
    (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))
}

/// A small text pill (rendered with ScreenVeil's own text code) composited over the dim color.
fn pill(text: &str, scale: f32) -> (Vec<u8>, i32, i32) {
    let pixmap = render::render_hint(text, scale);
    let (dr, dg, db) = (0x2A_u32, 0x1F_u32, 0x45_u32);
    let bgra = pixmap
        .data()
        .chunks_exact(4)
        .flat_map(|p| {
            // Premultiplied source over the opaque dim background.
            let inv = 255 - p[3] as u32;
            let r = p[0] as u32 + dr * inv / 255;
            let g = p[1] as u32 + dg * inv / 255;
            let b = p[2] as u32 + db * inv / 255;
            [b.min(255) as u8, g.min(255) as u8, r.min(255) as u8, 255]
        })
        .collect();
    (bgra, pixmap.width() as i32, pixmap.height() as i32)
}

unsafe fn paint_selection(h: HWND, dc: HDC) {
    let (cw, ch) = client_size(h);
    let Some((anchor, current, scale, lang)) = SELECTION.with(|s| s.try_borrow().ok().and_then(|s| s.as_ref().map(|(_, sel)| (sel.anchor, sel.current, sel.scale, sel.lang)))) else { return };
    let memory = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, cw.max(1), ch.max(1));
    let previous = SelectObject(memory, bitmap);

    let dim = CreateSolidBrush(DIM);
    let full = RECT { left: 0, top: 0, right: cw, bottom: ch };
    FillRect(memory, &full, dim);
    DeleteObject(dim);

    let (text, tw, th) = pill(tr(lang, Key::covers_select_hint), scale);
    stretch_bgra(memory, ((cw - tw) / 2, (40.0 * scale) as i32, tw, th), &text, tw, th);

    if let Some(anchor) = anchor {
        let (l, t, r, b) = normalized(anchor, current);
        let key = CreateSolidBrush(KEY);
        let area = RECT { left: l, top: t, right: r, bottom: b };
        FillRect(memory, &area, key);
        DeleteObject(key);

        let pen = CreatePen(PS_SOLID, (3.0 * scale).round().max(2.0) as i32, 0x00C19AF4); // #F49AC1
        let old_pen = SelectObject(memory, pen);
        let old_brush = SelectObject(memory, GetStockObject(NULL_BRUSH));
        Rectangle(memory, l - 2, t - 2, r + 2, b + 2);
        SelectObject(memory, old_brush);
        SelectObject(memory, old_pen);
        DeleteObject(pen);

        let (label, lw, lh) = pill(&format!("{} × {}", r - l, b - t), scale);
        let ly = if t - lh - 8 > 0 { t - lh - 8 } else { b + 8 };
        stretch_bgra(memory, (l, ly, lw, lh), &label, lw, lh);
    }

    BitBlt(dc, 0, 0, cw, ch, memory, 0, 0, SRCCOPY);
    SelectObject(memory, previous);
    DeleteObject(bitmap);
    DeleteDC(memory);
}

unsafe extern "system" fn select_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let key = h as Hwnd;
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            paint_selection(h, dc);
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
            1
        }
        WM_LBUTTONDOWN => {
            let point = lparam_point(lp);
            SELECTION.with(|s| {
                if let Ok(mut s) = s.try_borrow_mut() {
                    if let Some((_, sel)) = s.as_mut() {
                        sel.anchor = Some(point);
                        sel.current = point;
                    }
                }
            });
            SetCapture(h);
            InvalidateRect(h, null(), 0);
            0
        }
        WM_MOUSEMOVE => {
            let point = lparam_point(lp);
            let dragging = SELECTION.with(|s| {
                let Ok(mut s) = s.try_borrow_mut() else { return false };
                match s.as_mut() {
                    Some((_, sel)) if sel.anchor.is_some() => {
                        sel.current = point;
                        true
                    }
                    _ => false,
                }
            });
            if dragging {
                InvalidateRect(h, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            let point = lparam_point(lp);
            let chosen = SELECTION.with(|s| {
                let mut s = s.try_borrow_mut().ok()?;
                let (_, sel) = s.as_mut()?;
                let anchor = sel.anchor.take()?;
                let (l, t, r, b) = normalized(anchor, point);
                let min = CoverArea::MIN_SIZE;
                let (x, y) = (l + sel.origin.0, t + sel.origin.1);
                if (r - l) < CLICK_SIZE && (b - t) < CLICK_SIZE {
                    let clicked = window::at(x, y)?;
                    return Some(Choice { rect: window::visible_frame(clicked)?, window: Some(clicked) });
                }
                ((r - l) >= min && (b - t) >= min).then_some(Choice { rect: PixelRect { x, y, width: r - l, height: b - t }, window: None })
            });
            match chosen {
                Some(choice) => finish_selection(key, Some(choice)),
                // Too small, or a click on the desktop: let the user try again.
                None => {
                    InvalidateRect(h, null(), 0);
                }
            }
            0
        }
        WM_RBUTTONUP => {
            finish_selection(key, None);
            0
        }
        WM_KEYDOWN if wp as u32 == VK_ESCAPE as u32 => {
            finish_selection(key, None);
            0
        }
        WM_ACTIVATE => {
            let active = (wp & 0xFFFF) != 0;
            let lost = SELECTION.with(|s| {
                let Ok(mut s) = s.try_borrow_mut() else { return FocusLost::Ignore };
                let Some((_, sel)) = s.as_mut() else { return FocusLost::Ignore };
                if active {
                    sel.was_active = true;
                    FocusLost::Ignore
                } else {
                    focus_lost(sel.was_active, sel.anchor.is_some(), sel.started.elapsed())
                }
            });
            match lost {
                FocusLost::Ignore => {}
                FocusLost::TakeBack => {
                    crate::log::info("Choosing an area lost the focus as it opened; taking it back.");
                    PostMessageW(h, WM_APP_TAKE_FOCUS, 0, 0);
                }
                // Switching to another app (Alt+Tab, Win key) cancels the selection.
                FocusLost::Cancel => finish_selection(key, None),
            }
            0
        }
        WM_APP_TAKE_FOCUS => {
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            SetForegroundWindow(h);
            SetFocus(h);
            0
        }
        WM_CLOSE => {
            finish_selection(key, None);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losing_the_focus_as_the_chooser_opens_does_not_cancel_it() {
        // The dashboard minimizing itself or the tray menu closing.
        assert_eq!(focus_lost(true, false, Duration::from_millis(200)), FocusLost::TakeBack);
        // Alt+Tab or the Win key once the chooser is open.
        assert_eq!(focus_lost(true, false, Duration::from_secs(3)), FocusLost::Cancel);
        assert_eq!(focus_lost(true, true, Duration::from_millis(200)), FocusLost::Cancel);
        // Never active yet: nothing to take back.
        assert_eq!(focus_lost(false, false, Duration::from_millis(200)), FocusLost::Ignore);
    }

    #[test]
    fn selection_rectangles_work_in_any_drag_direction() {
        assert_eq!(normalized((50, 80), (10, 20)), (10, 20, 50, 80));
        assert_eq!(normalized((10, 20), (50, 80)), (10, 20, 50, 80));
    }

    #[test]
    fn covers_ignore_every_kind_of_click() {
        for msg in [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONUP, WM_LBUTTONDBLCLK, WM_MOUSEWHEEL, WM_CONTEXTMENU, WM_MBUTTONDOWN] {
            assert!(is_mouse_input(msg), "message {msg:#x} must be swallowed");
        }
        assert!(!is_mouse_input(WM_PAINT));
    }
}
