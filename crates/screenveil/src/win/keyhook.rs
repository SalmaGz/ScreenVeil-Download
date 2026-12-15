//! Records a new shortcut. While recording, a low-level keyboard hook sees every key (including the
//! Windows key, which normal window input never receives) and swallows it, so pressing e.g. Win+K
//! doesn't also open a Windows panel.
//!
//! The hook runs on its own thread with a plain message loop. Windows delivers low-level hook calls
//! as "sent" messages, and the dashboard's event loop sleeps without waking for those, so a hook
//! installed there never got a single key: Windows timed it out and dropped it.

use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use eframe::egui;
use screenveil_core::virtual_keys::ModifierTracker;
use screenveil_core::{HotkeyGesture, HotkeyModifiers};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecorderEvent {
    /// Only modifiers are held so far (for showing "Ctrl + Alt + …").
    Partial(HotkeyModifiers),
    Finished(HotkeyGesture),
    Cleared,
    Cancelled,
}

/// The recorder thread, or 0 when not recording.
static THREAD: AtomicU32 = AtomicU32::new(0);
static EVENTS: Mutex<Vec<RecorderEvent>> = Mutex::new(Vec::new());
/// The dashboard, to redraw as soon as a key arrives.
static CTX: Mutex<Option<egui::Context>> = Mutex::new(None);

thread_local! {
    /// Modifiers held, tracked from the key events: the hook swallows modifier presses, so
    /// Windows itself never marks them as down.
    static MODIFIERS: Cell<ModifierTracker> = const { Cell::new(ModifierTracker::new()) };
    static SAW_KEY: Cell<bool> = const { Cell::new(false) };
}

/// Modifiers Windows knows are down (the hook swallows the ones pressed while it works).
pub fn held_modifiers() -> HotkeyModifiers {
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

/// Keys that can end a shortcut: everything except modifiers, mouse buttons, lock and IME keys.
fn is_shortcut_key(vk: u32) -> bool {
    !(vk < 0x08 || is_modifier(vk) || matches!(vk, 0x14..=0x1A | 0x1C..=0x1F | 0x90 | 0xE5 | 0xE7 | 0xE8 | 0xFF))
}

/// Forgets "pressed since last asked" flags, so keys pressed before recording started don't count.
pub fn forget_earlier_presses() {
    for vk in 0x08..0xFF {
        unsafe {
            GetAsyncKeyState(vk);
        }
    }
}

/// A key (other than a modifier) that is down now or was pressed since the last check, as the
/// virtual-key code Windows matches shortcuts against. Reading it straight from Windows means
/// the recorded shortcut is exactly what `RegisterHotKey` will see, on any keyboard layout
/// (AltGr combinations, the number pad, keys egui has no name for).
pub fn pressed_key() -> Option<u32> {
    (0x08u32..0xFF).filter(|&vk| is_shortcut_key(vk)).find(|&vk| unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8001 != 0 })
}

fn is_modifier(vk: u32) -> bool {
    screenveil_core::virtual_keys::is_modifier(vk)
}

fn push(event: RecorderEvent) {
    if let Ok(mut events) = EVENTS.lock() {
        events.push(event);
    }
    if let Ok(ctx) = CTX.lock() {
        if let Some(ctx) = ctx.as_ref() {
            ctx.request_repaint();
        }
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }
    let info = &*(lparam as *const KBDLLHOOKSTRUCT);
    if !SAW_KEY.with(|s| s.replace(true)) {
        crate::log::info(&format!("Shortcut recorder got its first key (vk 0x{:02X}).", info.vkCode));
    }
    let key_down = wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN;
    let vk = info.vkCode;
    if is_modifier(vk) {
        MODIFIERS.with(|m| {
            let mut tracker = m.get();
            tracker.key(vk, key_down);
            m.set(tracker);
        });
    }
    if key_down {
        let m = MODIFIERS.with(|m| m.get().held()) | held_modifiers();
        let event = if is_modifier(vk) {
            RecorderEvent::Partial(m)
        } else if vk == VK_ESCAPE as u32 && m == HotkeyModifiers::NONE {
            RecorderEvent::Cancelled
        } else if (vk == VK_BACK as u32 || vk == VK_DELETE as u32) && m == HotkeyModifiers::NONE {
            RecorderEvent::Cleared
        } else {
            RecorderEvent::Finished(HotkeyGesture::new(m, vk))
        };
        let done = !matches!(event, RecorderEvent::Partial(_));
        push(event);
        if done {
            // Ends this thread's message loop (and removes the hook) once this call returns.
            THREAD.store(0, Ordering::SeqCst);
            PostQuitMessage(0);
        }
    } else if is_modifier(vk) {
        // Let modifier releases through so Windows never thinks a key is stuck.
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }
    1
}

fn run(ready: std::sync::mpsc::Sender<Option<u32>>) {
    unsafe {
        // Create this thread's message queue before anyone posts WM_QUIT to it.
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), crate::win::instance(), 0);
        if hook.is_null() {
            let _ = ready.send(None);
            return;
        }
        let _ = ready.send(Some(GetCurrentThreadId()));
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(hook);
    }
}

/// Starts listening for a new shortcut. Returns false if the keyboard can't be listened to.
pub fn start(ctx: &egui::Context) -> bool {
    stop();
    if let Ok(mut events) = EVENTS.lock() {
        events.clear();
    }
    if let Ok(mut c) = CTX.lock() {
        *c = Some(ctx.clone());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if std::thread::Builder::new().name("screenveil-recorder".into()).spawn(move || run(tx)).is_err() {
        crate::log::error("Shortcut recorder", "its thread could not be started");
        return false;
    }
    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(Some(id)) => {
            THREAD.store(id, Ordering::SeqCst);
            true
        }
        _ => {
            crate::log::error("Shortcut recorder", "the keyboard hook could not be installed");
            false
        }
    }
}

/// Stops listening (events already recorded stay readable via `take_events`).
pub fn stop() {
    let id = THREAD.swap(0, Ordering::SeqCst);
    if id != 0 {
        unsafe {
            PostThreadMessageW(id, WM_QUIT, 0, 0);
        }
    }
}

pub fn is_recording() -> bool {
    THREAD.load(Ordering::SeqCst) != 0
}

pub fn take_events() -> Vec<RecorderEvent> {
    EVENTS.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default()
}
