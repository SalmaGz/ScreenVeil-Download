//! Other apps' windows: which one is under the mouse, and where it is right now (for covers that
//! follow a window).

use std::mem::size_of;

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::monitors::PixelRect;
use super::{hwnd, Hwnd};

/// Where a window is on screen, without its invisible borders and shadow. `None` while it can't be
/// seen: minimized, hidden, or on another virtual desktop.
pub fn visible_frame(window: Hwnd) -> Option<PixelRect> {
    let h = hwnd(window);
    unsafe {
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, (&mut cloaked as *mut u32).cast(), size_of::<u32>() as u32) == 0 && cloaked != 0 {
            return None;
        }
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as _, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32) != 0 && GetWindowRect(h, &mut r) == 0 {
            return None;
        }
        (r.right > r.left && r.bottom > r.top).then_some(PixelRect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top })
    }
}

/// Whether the window stays above normal windows, so it could come up above a cover.
pub fn is_topmost(window: Hwnd) -> bool {
    unsafe { GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

struct Search {
    x: i32,
    y: i32,
    found: Option<Hwnd>,
}

/// The frontmost app window at a point of the screen, looking through ScreenVeil's own windows.
/// `None` over the desktop or the taskbar.
pub fn at(x: i32, y: i32) -> Option<Hwnd> {
    let mut search = Search { x, y, found: None };
    unsafe {
        EnumWindows(Some(visit), &mut search as *mut Search as LPARAM);
    }
    search.found
}

/// Called from the frontmost window to the one at the back, until it returns 0.
unsafe extern "system" fn visit(h: HWND, search: LPARAM) -> BOOL {
    let search = &mut *(search as *mut Search);
    let mut process = 0;
    GetWindowThreadProcessId(h, &mut process);
    // Click-through windows are overlays drawn over everything, not something to cover.
    let click_through = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
    if process == GetCurrentProcessId() || click_through || !visible_frame(h as Hwnd).is_some_and(|r| r.contains(search.x, search.y)) {
        return 1;
    }
    let mut class = [0u16; 64];
    GetClassNameW(h, class.as_mut_ptr(), class.len() as i32);
    let is_shell = matches!(super::from_wide(&class).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
    search.found = (!is_shell).then_some(h as Hwnd);
    0
}
