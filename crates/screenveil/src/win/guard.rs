//! Keeps Windows' own switchers from showing what the veil or a cover hides.
//!
//! Task View (Win+Tab or a touchpad swipe) and Alt+Tab are drawn by the Windows shell above every
//! app, with live pictures of every window. While the veil or a cover is up:
//! - a low-level keyboard hook swallows the shortcuts that open them (rules in
//!   `screenveil_core::veil_guard`), letting ScreenVeil's own shortcuts through; while veiled,
//!   releasing the Windows key is also masked so Start can't open;
//! - WinEvent hooks spot a switcher the moment it becomes visible (a touchpad swipe can't be
//!   blocked, only undone), close it, put the veil or covers back on top, and keep checking every
//!   40 ms for as long as the swipe lasts.
//!
//! All of this runs on its own thread with its own message loop, so a busy dashboard can never
//! delay the keyboard or let Windows drop the hook for being slow.

use std::cell::Cell;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use screenveil_core::veil_guard::{self, GuardMode, Verdict};
use screenveil_core::{HotkeyGesture, HotkeyModifiers};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Marks keys ScreenVeil sends itself, so its own hook lets them through.
const INJECTED_TAG: usize = 0x5356_4755;
/// An unassigned virtual key (as AutoHotkey uses) that keeps a lone Windows key from opening Start.
const VK_MASK: u16 = 0xE8;
/// How often, and for how long after the last sighting, a switcher is checked for and closed.
const RECHECK_MS: u32 = 40;
const RECHECK_FOR: Duration = Duration::from_millis(1500);

static MODE: AtomicU8 = AtomicU8::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
static OWN_SHORTCUTS: Mutex<Vec<HotkeyGesture>> = Mutex::new(Vec::new());

fn mode() -> GuardMode {
    GuardMode::from_u8(MODE.load(Ordering::Relaxed))
}

/// Sets how strict the guard is (with ScreenVeil's current shortcuts). Starts or stops the guard
/// thread as needed.
pub fn set(new_mode: GuardMode, own_shortcuts: &[HotkeyGesture]) {
    if let Ok(mut own) = OWN_SHORTCUTS.lock() {
        *own = own_shortcuts.to_vec();
    }
    let old = GuardMode::from_u8(MODE.swap(new_mode.as_u8(), Ordering::SeqCst));
    if old == new_mode {
        return;
    }
    let running = THREAD.load(Ordering::SeqCst);
    if new_mode != GuardMode::Off && running == 0 {
        start();
    } else if new_mode == GuardMode::Off && running != 0 {
        THREAD.store(0, Ordering::SeqCst);
        unsafe {
            PostThreadMessageW(running, WM_QUIT, 0, 0);
        }
    } else {
        crate::log::info(&format!("Veil guard now protects {}.", describe(new_mode)));
    }
}

fn describe(mode: GuardMode) -> &'static str {
    match mode {
        GuardMode::Veil => "the veil (Task View, Alt+Tab and Start blocked)",
        GuardMode::Cover => "the cover (Task View and Alt+Tab blocked)",
        GuardMode::Off => "nothing",
    }
}

fn start() {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name("screenveil-guard".into()).spawn(move || run(ready_tx));
    if spawned.is_err() {
        crate::log::error("Veil guard", "its thread could not be started");
        return;
    }
    match ready_rx.recv_timeout(Duration::from_secs(2)) {
        Ok(id) => {
            THREAD.store(id, Ordering::SeqCst);
            // Turned off again while starting up: stop right away.
            if mode() == GuardMode::Off {
                THREAD.store(0, Ordering::SeqCst);
                unsafe {
                    PostThreadMessageW(id, WM_QUIT, 0, 0);
                }
            }
        }
        Err(_) => crate::log::error("Veil guard", "its thread did not start in time"),
    }
}

thread_local! {
    static BLOCKED: Cell<u32> = const { Cell::new(0) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    /// A Windows-key combo was swallowed since the Windows key went down.
    static WIN_COMBO_SWALLOWED: Cell<bool> = const { Cell::new(false) };
    /// The running re-check timer and when it stops.
    static RECHECK: Cell<(usize, Option<Instant>)> = const { Cell::new((0, None)) };
    /// When the current switcher was first seen (for logging how long it took to close).
    static SEEN_AT: Cell<Option<(Instant, &'static str)>> = const { Cell::new(None) };
}

fn run(ready: std::sync::mpsc::Sender<u32>) {
    unsafe {
        // Make sure this thread has a message queue before anyone posts WM_QUIT to it.
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), crate::win::instance(), 0);
        let events: Vec<HWINEVENTHOOK> = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_SWITCHSTART, EVENT_SYSTEM_SWITCHSTART), (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW), (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)]
            .iter()
            .map(|&(from, to)| SetWinEventHook(from, to, null_mut(), Some(event_proc), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS))
            .collect();
        if keyboard.is_null() {
            crate::log::error("Veil guard", "the keyboard filter could not be installed");
        }
        if events.iter().any(|e| e.is_null()) {
            crate::log::error("Veil guard", "a switcher watcher could not be installed");
        }
        crate::log::info(&format!("Veil guard on: protects {}.", describe(mode())));
        let _ = ready.send(GetCurrentThreadId());

        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !keyboard.is_null() {
            UnhookWindowsHookEx(keyboard);
        }
        for e in events.into_iter().filter(|e| !e.is_null()) {
            UnhookWinEvent(e);
        }
        let (timer, _) = RECHECK.with(|r| r.get());
        if timer != 0 {
            KillTimer(null_mut(), timer);
        }
    }
    crate::log::info(&format!(
        "Veil guard off (blocked {} shortcut(s), closed {} switcher(s)).",
        BLOCKED.with(|c| c.get()),
        CLOSED.with(|c| c.get())
    ));
}

fn held_modifiers() -> HotkeyModifiers {
    let down = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 };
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

fn key(vk: u16, up: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    if vk == VK_LWIN || vk == VK_RWIN {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: INJECTED_TAG } },
    }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn key_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mode = mode();
    if code < 0 || mode == GuardMode::Off {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }
    let info = &*(lparam as *const KBDLLHOOKSTRUCT);
    if info.dwExtraInfo == INJECTED_TAG {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }
    let msg = wparam as u32;
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let vk = info.vkCode;

    if vk == VK_LWIN as u32 || vk == VK_RWIN as u32 {
        let swallowed_combo = WIN_COMBO_SWALLOWED.with(|c| c.replace(false));
        if down || (mode != GuardMode::Veil && !swallowed_combo) {
            // Let it through: Win+L and any ScreenVeil shortcut using Win need Windows to see it.
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }
        // Hold back the real release and replay it after the mask key, so Windows never sees a
        // lone Windows-key tap (which opens Start): always while veiled, and after a swallowed
        // combo such as Win+Tab while covering.
        send(&[key(VK_MASK, false), key(VK_MASK, true), key(vk as u16, true)]);
        return 1;
    }
    if !down {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }
    let own = OWN_SHORTCUTS.try_lock().map(|s| s.clone()).unwrap_or_default();
    let held = held_modifiers();
    match veil_guard::judge(mode, vk, held, &own) {
        Verdict::Pass => CallNextHookEx(null_mut(), code, wparam, lparam),
        Verdict::Block => {
            BLOCKED.with(|c| c.set(c.get() + 1));
            if held.contains(HotkeyModifiers::WINDOWS) {
                WIN_COMBO_SWALLOWED.with(|c| c.set(true));
            }
            1
        }
    }
}

fn class_name(window: HWND) -> String {
    if window.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(window, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn static_name(class: &str) -> &'static str {
    match class {
        "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" => "Task View",
        "TaskSwitcherWnd" => "Alt+Tab",
        _ => "a switcher",
    }
}

fn is_cloaked(window: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED as _, &mut cloaked as *mut u32 as *mut _, size_of::<u32>() as u32) };
    hr == 0 && cloaked != 0
}

/// A switcher that is on screen right now, if any.
fn visible_switcher(mode: GuardMode) -> Option<HWND> {
    let foreground = unsafe { GetForegroundWindow() };
    if veil_guard::is_switcher_class(mode, &class_name(foreground)) {
        return Some(foreground);
    }
    for class in ["MultitaskingViewFrame", "TaskSwitcherWnd", "XamlExplorerHostIslandWindow"] {
        let name = crate::win::wide(class);
        let mut window: HWND = null_mut();
        loop {
            window = unsafe { FindWindowExW(null_mut(), window, name.as_ptr(), null_mut()) };
            if window.is_null() {
                break;
            }
            if unsafe { IsWindowVisible(window) } != 0 && !is_cloaked(window) {
                return Some(window);
            }
        }
    }
    None
}

unsafe extern "system" fn event_proc(_hook: HWINEVENTHOOK, event: u32, window: HWND, object: i32, _child: i32, _thread: u32, _time: u32) {
    let mode = mode();
    if mode == GuardMode::Off {
        return;
    }
    let spotted = match event {
        EVENT_SYSTEM_SWITCHSTART => true,
        EVENT_SYSTEM_FOREGROUND => veil_guard::is_switcher_class(mode, &class_name(window)),
        // Only whole windows, not the controls inside them.
        EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED => object == OBJID_WINDOW && veil_guard::is_switcher_class(mode, &class_name(window)),
        _ => false,
    };
    if spotted {
        if SEEN_AT.with(|s| s.get()).is_none() {
            let class = class_name(window);
            SEEN_AT.with(|s| s.set(Some((Instant::now(), static_name(&class)))));
            CLOSED.with(|c| c.set(c.get() + 1));
        }
        close_switcher(mode);
        keep_checking();
    }
}

/// Closes whatever switcher is open and puts ScreenVeil's windows back on top.
fn close_switcher(mode: GuardMode) {
    let foreground_is_switcher = veil_guard::is_switcher_class(mode, &class_name(unsafe { GetForegroundWindow() }));
    // Escape closes Task View and Alt+Tab. While covering, only send it to the switcher itself, so
    // it never lands in the app you're working in.
    if mode == GuardMode::Veil || foreground_is_switcher {
        send(&[key(VK_ESCAPE, false), key(VK_ESCAPE, true)]);
    }
    let class = if mode == GuardMode::Veil { "ScreenVeil.Veil" } else { "ScreenVeil.Cover" };
    let name = crate::win::wide(class);
    let mut window: HWND = null_mut();
    let mut first: HWND = null_mut();
    loop {
        window = unsafe { FindWindowExW(null_mut(), window, name.as_ptr(), null_mut()) };
        if window.is_null() {
            break;
        }
        // A cover that follows an ordinary window sits just above it, not on top of everything:
        // raising it would flash it over every other window (the taskbar's previews count as a
        // switcher here).
        if mode == GuardMode::Cover && unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST == 0 {
            continue;
        }
        if first.is_null() {
            first = window;
        }
        unsafe {
            SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS);
        }
    }
    if mode == GuardMode::Veil && !first.is_null() {
        // Taking focus back also makes Task View close.
        unsafe {
            SetForegroundWindow(first);
        }
    }
}

fn keep_checking() {
    let until = Instant::now() + RECHECK_FOR;
    let (timer, _) = RECHECK.with(|r| r.get());
    let timer = if timer != 0 { timer } else { unsafe { SetTimer(null_mut(), 0, RECHECK_MS, Some(recheck)) } };
    RECHECK.with(|r| r.set((timer, Some(until))));
}

unsafe extern "system" fn recheck(_window: HWND, _msg: u32, _id: usize, _time: u32) {
    let mode = mode();
    let (timer, until) = RECHECK.with(|r| r.get());
    let still_open = mode != GuardMode::Off && visible_switcher(mode).is_some();
    if still_open {
        close_switcher(mode);
        RECHECK.with(|r| r.set((timer, Some(Instant::now() + RECHECK_FOR))));
        return;
    }
    if let Some((seen, what)) = SEEN_AT.with(|s| s.take()) {
        crate::log::info(&format!("Closed {what} that opened over the {} ({} ms).", if mode == GuardMode::Cover { "cover" } else { "veil" }, seen.elapsed().as_millis()));
    }
    if until.is_none_or(|u| Instant::now() >= u) {
        KillTimer(null_mut(), timer);
        RECHECK.with(|r| r.set((0, None)));
    }
}
