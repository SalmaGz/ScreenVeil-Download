//! The notification-area icon, its menu and balloon notifications — ScreenVeil works fully from here.


use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{copy_wide, hwnd, wide, Hwnd};

pub const WM_TRAY: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;

/// One entry in the tray menu.
pub enum MenuItem {
    Action { id: u32, text: String, shortcut: Option<String>, bold: bool, checked: bool },
    /// Greyed-out information that can't be clicked.
    Note { text: String, shortcut: Option<String> },
    Submenu { text: String, items: Vec<MenuItem> },
    Separator,
}

pub struct Tray {
    window: Hwnd,
    icon: HICON,
    balloon_icon: HICON,
    visible: bool,
}

impl Tray {
    pub fn new(window: Hwnd) -> Self {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let mut tray = Self { window, icon: super::load_app_icon(size), balloon_icon: super::load_app_icon(32), visible: false };
        tray.add();
        tray
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd(self.window);
        data.uID = ICON_ID;
        data
    }

    /// Adds the icon (also used to bring it back after Explorer restarts).
    pub fn add(&mut self) {
        let mut data = self.data();
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = self.icon;
        copy_wide(&mut data.szTip, "ScreenVeil");
        unsafe {
            self.visible = Shell_NotifyIconW(NIM_ADD, &data) != 0;
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    pub fn set_tooltip(&self, text: &str) {
        let mut data = self.data();
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        copy_wide(&mut data.szTip, text);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub fn notify(&self, title: &str, message: &str) {
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        copy_wide(&mut data.szInfoTitle, title);
        copy_wide(&mut data.szInfo, message);
        data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        data.hBalloonIcon = self.balloon_icon;
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

}

/// Shows the tray menu at the cursor and returns the chosen item id. Runs a modal loop, so callers
/// must not hold any state that the window procedures need.
pub fn show_menu(window: Hwnd, items: &[MenuItem]) -> Option<u32> {
    unsafe {
        let menu = CreatePopupMenu();
        build(menu, items);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // Required so the menu closes when the user clicks elsewhere.
        SetForegroundWindow(hwnd(window));
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, hwnd(window), std::ptr::null());
        PostMessageW(hwnd(window), WM_NULL, 0, 0);
        DestroyMenu(menu);
        (id > 0).then_some(id as u32)
    }
}

unsafe fn build(menu: HMENU, items: &[MenuItem]) {
    for item in items {
        match item {
            MenuItem::Separator => {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            }
            MenuItem::Action { id, text, shortcut, bold, checked } => {
                let label = match shortcut {
                    Some(s) => format!("{text}\t{s}"),
                    None => text.clone(),
                };
                let flags = MF_STRING | if *checked { MF_CHECKED } else { 0 };
                AppendMenuW(menu, flags, *id as usize, wide(&label).as_ptr());
                if *bold {
                    SetMenuDefaultItem(menu, *id, 0);
                }
            }
            MenuItem::Note { text, shortcut } => {
                let label = match shortcut {
                    Some(s) => format!("{text}\t{s}"),
                    None => text.clone(),
                };
                AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(&label).as_ptr());
            }
            MenuItem::Submenu { text, items } => {
                let sub = CreatePopupMenu();
                build(sub, items);
                AppendMenuW(menu, MF_STRING | MF_POPUP, sub as usize, wide(text).as_ptr());
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.visible {
            let data = self.data();
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
        }
        for icon in [self.icon, self.balloon_icon] {
            if !icon.is_null() {
                unsafe {
                    DestroyIcon(icon);
                }
            }
        }
    }
}

/// The message Explorer broadcasts when the taskbar is (re)created.
pub fn taskbar_created_message() -> u32 {
    unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }
}
