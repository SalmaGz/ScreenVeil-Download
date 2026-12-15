//! Enumerates connected displays in physical pixels, independent of DPI scaling.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{BOOL, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// A rectangle in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PixelRect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub device_name: String,
    pub bounds: PixelRect,
    pub is_primary: bool,
    /// Display scaling (1.0 = 100 %, 1.5 = 150 %).
    pub scale: f32,
}

unsafe extern "system" fn enum_proc(handle: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let monitors = &mut *(data as *mut Vec<MonitorInfo>);
    let mut info: MONITORINFOEXW = std::mem::zeroed();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(handle, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) != 0 {
        let r = info.monitorInfo.rcMonitor;
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        if GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) != 0 {
            dpi_x = 96;
        }
        monitors.push(MonitorInfo {
            device_name: super::from_wide(&info.szDevice),
            bounds: PixelRect { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top },
            is_primary: info.monitorInfo.dwFlags & 1 != 0,
            scale: (dpi_x as f32 / 96.0).max(0.5),
        });
    }
    1
}

pub fn monitors() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        EnumDisplayMonitors(null_mut(), std::ptr::null(), Some(enum_proc), &mut list as *mut _ as LPARAM);
    }
    if list.is_empty() {
        // Extremely unlikely, but never leave the user without a veil.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        list.push(MonitorInfo {
            device_name: "PRIMARY".into(),
            bounds: PixelRect { x: 0, y: 0, width: w.max(1), height: h.max(1) },
            is_primary: true,
            scale: 1.0,
        });
    }
    list.sort_by_key(|m| (!m.is_primary, m.bounds.x, m.bounds.y));
    list
}

pub fn cursor_position() -> Option<(i32, i32)> {
    let mut p = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
}

pub fn from_cursor(monitors: &[MonitorInfo]) -> Option<usize> {
    let (x, y) = cursor_position()?;
    monitors.iter().position(|m| m.bounds.contains(x, y))
}
