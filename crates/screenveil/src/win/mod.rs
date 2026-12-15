//! Thin, safe-ish wrappers over the handful of Win32 APIs ScreenVeil needs.

pub mod auth;
pub mod capture;
pub mod guard;
pub mod hotkeys;
pub mod keyhook;
pub mod monitors;
pub mod package;
pub mod quiet;
pub mod system;
pub mod tray;
pub mod window;

use std::cell::Cell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A window handle stored as an integer, so it can live in plain structs and statics.
pub type Hwnd = isize;

pub fn hwnd(h: Hwnd) -> HWND {
    h as HWND
}

/// UTF-16, null-terminated, for Win32 `PCWSTR` parameters.
pub fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(std::iter::once(0)).collect()
}

/// Copies `text` into a fixed-size UTF-16 buffer (truncating, always null-terminated).
pub fn copy_wide(target: &mut [u16], text: &str) {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.truncate(target.len().saturating_sub(1));
    target[..units.len()].copy_from_slice(&units);
    target[units.len()] = 0;
}

pub fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

pub type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// Registers a window class once (later calls with the same name are harmless).
pub fn register_class(name: &str, proc_: WndProc, style: u32) -> Vec<u16> {
    let class = wide(name);
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style,
            lpfnWndProc: Some(proc_),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance(),
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
    }
    class
}

pub fn post(target: Hwnd, msg: u32, wparam: usize, lparam: isize) {
    unsafe {
        PostMessageW(hwnd(target), msg, wparam, lparam);
    }
}

pub fn set_timer(target: Hwnd, id: usize, ms: u32) {
    unsafe {
        SetTimer(hwnd(target), id, ms, None);
    }
}

pub fn kill_timer(target: Hwnd, id: usize) {
    unsafe {
        KillTimer(hwnd(target), id);
    }
}

pub fn is_window(h: Hwnd) -> bool {
    h != 0 && unsafe { IsWindow(hwnd(h)) != 0 }
}

pub fn foreground_window() -> Hwnd {
    unsafe { GetForegroundWindow() as Hwnd }
}

pub fn set_foreground(h: Hwnd) {
    if is_window(h) {
        unsafe {
            SetForegroundWindow(hwnd(h));
        }
    }
}

/// A window's outer rectangle in screen pixels: (left, top, right, bottom).
pub fn window_rect(h: Hwnd) -> Option<(i32, i32, i32, i32)> {
    if !is_window(h) {
        return None;
    }
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    (unsafe { GetWindowRect(hwnd(h), &mut r) } != 0).then_some((r.left, r.top, r.right, r.bottom))
}

thread_local! {
    static WAKE: Cell<bool> = const { Cell::new(false) };
}

/// Ends the current `pump_until_woken` loop after the message being handled.
pub fn wake_pump() {
    WAKE.with(|w| w.set(true));
}

/// Runs a plain Win32 message loop (used while the dashboard is closed and ScreenVeil lives in the
/// tray). Returns `false` when WM_QUIT arrives.
pub fn pump_until_woken() -> bool {
    WAKE.with(|w| w.set(false));
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        loop {
            if WAKE.with(|w| w.get()) {
                return true;
            }
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result == 0 || result == -1 {
                return false;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Loads an icon of roughly `size` pixels from the embedded .ico file.
pub fn load_app_icon(size: i32) -> HICON {
    const ICO: &[u8] = include_bytes!("../../res/ScreenVeil.ico");
    let count = u16::from_le_bytes([ICO[4], ICO[5]]) as usize;
    let mut best: Option<(i32, usize, usize)> = None; // (distance, offset, len)
    for i in 0..count {
        let e = &ICO[6 + i * 16..22 + i * 16];
        let width = if e[0] == 0 { 256 } else { e[0] as i32 };
        let len = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let offset = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        // Prefer the smallest image that is at least as large as requested.
        let distance = if width >= size { width - size } else { (size - width) * 4 };
        if best.is_none_or(|b| distance < b.0) {
            best = Some((distance, offset, len));
        }
    }
    let Some((_, offset, len)) = best else { return null_mut() };
    if offset + len > ICO.len() {
        return null_mut();
    }
    unsafe { CreateIconFromResourceEx(ICO[offset..].as_ptr(), len as u32, 1, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }
}
