//! ScreenVeil — a small, elegant digital privacy curtain for Windows.
//!
//! Command line: `--toggle` veils or unveils (useful for Stream Deck or other launchers);
//! `--tray` starts without opening the dashboard (used by "Start with Windows"); `--cover` works
//! like the cover shortcut (choose a part of the screen to cover, or uncover it); `--exit` works
//! like "Exit" in the tray menu.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("ScreenVeil is a Windows app.");

mod app;
mod controller;
mod covers;
mod log;
mod overlay;
mod render;
mod ui;
mod win;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

/// Also used by the installer (AppMutex) to detect a running copy.
const MUTEX_NAME: &str = "ScreenVeil.SingleInstance.5B8E2C1A";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));
    // "--tray" comes from the Run key; a Store install is started by its startup task instead.
    let started_with_windows = has("--tray") || win::package::launched_at_startup();
    let toggle_requested = has("--toggle");
    // Same as pressing the cover shortcut: choose a part of the screen to cover, or uncover it.
    let cover_requested = has("--cover");
    // Same as "Exit" in the tray menu (asks for the owner's PIN or password first, if that's on).
    let exit_requested = has("--exit");

    unsafe {
        // The manifest already asks for this; setting it here too covers builds without resources.
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mutex = unsafe { CreateMutexW(std::ptr::null(), 1, win::wide(MUTEX_NAME).as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Already running: ask the existing copy to show itself (or toggle the veil) and quit.
        let existing = unsafe { FindWindowW(win::wide(controller::CLASS_NAME).as_ptr(), std::ptr::null()) } as isize;
        if existing != 0 {
            let message = if toggle_requested {
                controller::WM_APP_TOGGLE
            } else if cover_requested {
                controller::WM_APP_COVER
            } else if exit_requested {
                controller::WM_APP_EXIT
            } else {
                controller::WM_APP_SHOW
            };
            win::post(existing, message, 0, 0);
        }
        unsafe { CloseHandle(mutex) };
        return;
    }
    if exit_requested {
        // Nothing is running, so there's nothing to close.
        unsafe { CloseHandle(mutex) };
        return;
    }

    std::panic::set_hook(Box::new(|info| {
        log::error("Unexpected error", &info.to_string());
    }));

    if let Err(e) = controller::init(started_with_windows) {
        log::error("Starting ScreenVeil failed", &e);
        return;
    }
    if toggle_requested {
        controller::with(|c| c.toggle(screenveil_core::VeilTrigger::Shortcut));
    } else if cover_requested {
        controller::with(|c| c.cover_shortcut());
    }

    // ScreenVeil lives in the tray. The dashboard window exists only while it is open; in between,
    // a plain message loop keeps shortcuts, the tray icon and the veil working.
    loop {
        if controller::is_exiting() {
            break;
        }
        if let Some(mode) = controller::take_dashboard_request() {
            app::run_dashboard(mode);
            continue;
        }
        if !win::pump_until_woken() {
            break;
        }
    }

    controller::shutdown();
    unsafe { CloseHandle(mutex) };
}
