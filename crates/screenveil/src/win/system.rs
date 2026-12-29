//! Start with Windows, wallpaper, idle time, whether a video keeps the screen on, lock
//! notifications, localized clock text and dialogs.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use screenveil_core::Language;
use windows_sys::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, GetUserDefaultUILanguage, DATE_SHORTDATE, TIME_NOSECONDS};
use windows_sys::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER, SW_SHOWNORMAL};

use super::{from_wide, hwnd, wide, Hwnd};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "ScreenVeil";

/// The interface language Windows is set to. Chinese (any region) maps to Chinese for now.
pub fn system_language() -> Language {
    static LANGUAGE: std::sync::OnceLock<Language> = std::sync::OnceLock::new();
    *LANGUAGE.get_or_init(|| {
        let primary = unsafe { GetUserDefaultUILanguage() } & 0x3FF;
        match primary {
            0x04 => Language::Chinese,
            _ => Language::English,
        }
    })
}

/// Optional "start with Windows": the per-user Run key (no admin rights needed), or the package's
/// startup task when ScreenVeil was installed from the Microsoft Store.
pub fn apply_startup(enabled: bool) {
    if super::package::is_packaged() {
        super::package::set_startup_task(enabled);
        return;
    }
    unsafe {
        let mut key: HKEY = null_mut();
        let path = wide(RUN_KEY);
        if RegCreateKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, null(), 0, KEY_SET_VALUE, null(), &mut key, null_mut()) != ERROR_SUCCESS {
            crate::log::error("Updating the startup entry failed", "could not open the Run key");
            return;
        }
        let name = wide(RUN_VALUE);
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let command = wide(&format!("\"{}\" --tray", exe.display()));
                let bytes = (command.len() * 2) as u32;
                RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, command.as_ptr().cast(), bytes);
            }
        } else {
            RegDeleteValueW(key, name.as_ptr());
        }
        RegCloseKey(key);
    }
}

/// The current desktop wallpaper, for the "Empty Desktop" disguise.
pub fn wallpaper_path() -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let ok = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, buffer.len() as u32, buffer.as_mut_ptr().cast(), 0) != 0 };
    if ok {
        let path = PathBuf::from(from_wide(&buffer));
        if !path.as_os_str().is_empty() && path.is_file() {
            return Some(path);
        }
    }
    let transcoded = PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    transcoded.is_file().then_some(transcoded)
}

/// How long there has been no keyboard or mouse input.
pub fn idle_time() -> std::time::Duration {
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return std::time::Duration::ZERO;
    }
    let now = unsafe { GetTickCount() };
    std::time::Duration::from_millis(now.wrapping_sub(info.dwTime) as u64)
}

/// True while something asks Windows to keep the screen on: a playing video (browsers do this for
/// YouTube and other sites, and so do Netflix, VLC, Media Player and other players), a full-screen
/// app, or presentation mode.
pub fn screen_kept_on() -> bool {
    // Every app's "keep the display on" request (SetThreadExecutionState or a power request).
    let mut state: u32 = 0;
    let status = unsafe {
        CallNtPowerInformation(SystemExecutionState, std::ptr::null(), 0, (&mut state as *mut u32).cast(), std::mem::size_of::<u32>() as u32)
    };
    if status == 0 && state & ES_DISPLAY_REQUIRED != 0 {
        return true;
    }
    // A full-screen app (e.g. a video in full screen) or presentation mode.
    let mut quns: QUERY_USER_NOTIFICATION_STATE = 0;
    let ok = unsafe { SHQueryUserNotificationState(&mut quns) } >= 0;
    ok && matches!(quns, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

/// Asks Windows to send WM_WTSSESSION_CHANGE (lock/unlock) to `window`.
pub fn register_session_notifications(window: Hwnd, enabled: bool) {
    unsafe {
        if enabled {
            WTSRegisterSessionNotification(hwnd(window), NOTIFY_FOR_THIS_SESSION);
        } else {
            WTSUnRegisterSessionNotification(hwnd(window));
        }
    }
}

/// Localized clock strings, formatted the way the user configured Windows.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct ClockText {
    /// e.g. "14:05"
    pub time: String,
    /// e.g. "Thursday 12 November"
    pub long_date: String,
    /// e.g. "12/11/2026"
    pub short_date: String,
}

pub fn clock_text() -> ClockText {
    fn date(flags: u32, format: Option<&str>) -> String {
        let format = format.map(wide);
        let mut out = [0u16; 128];
        let n = unsafe {
            GetDateFormatEx(null(), flags, null(), format.as_ref().map_or(null(), |f| f.as_ptr()), out.as_mut_ptr(), out.len() as i32, null())
        };
        if n > 0 {
            from_wide(&out)
        } else {
            String::new()
        }
    }
    let mut out = [0u16; 64];
    let n = unsafe { GetTimeFormatEx(null(), TIME_NOSECONDS, null(), null(), out.as_mut_ptr(), out.len() as i32) };
    let time = if n > 0 { from_wide(&out) } else { chrono::Local::now().format("%H:%M").to_string() };
    let mut long_date = date(0, Some("dddd d MMMM"));
    if let Some(first) = long_date.chars().next() {
        long_date = first.to_uppercase().collect::<String>() + &long_date[first.len_utf8()..];
    }
    ClockText { time, long_date, short_date: date(DATE_SHORTDATE, None) }
}

pub fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    unsafe {
        ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(&path.display().to_string()).as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}
