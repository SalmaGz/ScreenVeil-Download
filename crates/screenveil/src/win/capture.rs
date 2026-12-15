//! Reads screen pixels with GDI (only for the blur veil and the capture self-test; kept in memory,
//! never saved) and wraps `SetWindowDisplayAffinity`.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::SystemInformation::{GetVersionExW, OSVERSIONINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::monitors::PixelRect;
use super::{hwnd, wide, Hwnd};

/// Captured screen pixels, 32-bit BGRA, top-down.
pub struct CapturedPixels {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl CapturedPixels {
    /// Straight RGBA copy (for showing in the dashboard).
    pub fn to_rgba(&self) -> Vec<u8> {
        self.pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect()
    }
}

pub fn capture(rect: PixelRect) -> Option<CapturedPixels> {
    if rect.width <= 0 || rect.height <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, rect.width, rect.height);
        let mut result = None;
        if !memory.is_null() && !bitmap.is_null() {
            let previous = SelectObject(memory, bitmap);
            let copied = BitBlt(memory, 0, 0, rect.width, rect.height, screen, rect.x, rect.y, SRCCOPY | CAPTUREBLT) != 0;
            SelectObject(memory, previous);
            if copied {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = rect.width;
                info.bmiHeader.biHeight = -rect.height; // top-down rows
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                info.bmiHeader.biCompression = BI_RGB;
                let mut pixels = vec![0u8; rect.width as usize * rect.height as usize * 4];
                let lines = GetDIBits(memory, bitmap, 0, rect.height as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
                if lines != 0 {
                    result = Some(CapturedPixels { pixels, width: rect.width as u32, height: rect.height as u32 });
                }
            }
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !memory.is_null() {
            DeleteDC(memory);
        }
        ReleaseDC(null_mut(), screen);
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureSupport {
    /// Windows 10 version 2004+: windows can be fully excluded from capture.
    Exclude,
    /// Older Windows: protected windows appear as a black box in captures.
    BlackOut,
    /// Not available on this system.
    None,
}

/// The real Windows build number. `GetVersionExW` lies to unmanifested apps, so read it from ntdll.
fn os_build() -> (u32, u32, u32) {
    #[repr(C)]
    struct RtlOsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }
    type RtlGetVersion = unsafe extern "system" fn(*mut RtlOsVersionInfo) -> i32;
    unsafe {
        let ntdll = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(wide("ntdll.dll").as_ptr());
        if !ntdll.is_null() {
            if let Some(f) = windows_sys::Win32::System::LibraryLoader::GetProcAddress(ntdll, c"RtlGetVersion".as_ptr().cast()) {
                let f: RtlGetVersion = std::mem::transmute(f);
                let mut info: RtlOsVersionInfo = std::mem::zeroed();
                info.size = std::mem::size_of::<RtlOsVersionInfo>() as u32;
                if f(&mut info) == 0 {
                    return (info.major, info.minor, info.build);
                }
            }
        }
        let mut info: OSVERSIONINFOW = std::mem::zeroed();
        info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        GetVersionExW(&mut info);
        (info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber)
    }
}

pub fn support() -> CaptureSupport {
    let (major, minor, build) = os_build();
    if major >= 10 && build >= 19041 {
        CaptureSupport::Exclude
    } else if major > 6 || (major == 6 && minor >= 1) {
        CaptureSupport::BlackOut
    } else {
        CaptureSupport::None
    }
}

/// Includes or excludes one of ScreenVeil's own windows from supported screen capture. This cannot
/// stop cameras, capture cards or tools that bypass the Windows compositor.
pub fn set_excluded(window: Hwnd, excluded: bool) -> bool {
    let support = support();
    if window == 0 || support == CaptureSupport::None {
        return false;
    }
    let mode = match (excluded, support) {
        (false, _) => WDA_NONE,
        (true, CaptureSupport::Exclude) => WDA_EXCLUDEFROMCAPTURE,
        (true, _) => WDA_MONITOR,
    };
    unsafe { SetWindowDisplayAffinity(hwnd(window), mode) != 0 }
}

pub fn dwm_flush() {
    unsafe {
        DwmFlush();
    }
}

// ------------------------------------------------------------------------------- self-test card

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectionVerdict {
    Protected,
    NotProtected,
    Inconclusive,
}

pub struct ProtectionTestResult {
    pub verdict: ProtectionVerdict,
    pub visible_before: f64,
    pub visible_after: f64,
    pub before: Option<CapturedPixels>,
    pub after: Option<CapturedPixels>,
}

const TEST_COLOR: (u8, u8, u8) = (0xFF, 0x4F, 0xA3);
const TEST_TIMER: usize = 1;

/// The bright test card used by the honest capture self-test. It is driven by its own timer so the
/// dashboard stays responsive; poll `take_result` until it returns something.
pub struct ProtectionTest {
    window: Hwnd,
    rect: PixelRect,
    stage: u8,
    before: Option<CapturedPixels>,
    result: Option<ProtectionTestResult>,
}

thread_local! {
    static TEST: std::cell::RefCell<Option<ProtectionTest>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn card_proc(h: windows_sys::Win32::Foundation::HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(h, &mut rc);
            let brush = CreateSolidBrush((TEST_COLOR.2 as u32) << 16 | (TEST_COLOR.1 as u32) << 8 | TEST_COLOR.0 as u32);
            FillRect(dc, &rc, brush);
            DeleteObject(brush);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            let mut text = wide("ScreenVeil test card");
            DrawTextW(dc, text.as_mut_ptr(), -1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            EndPaint(h, &ps);
            0
        }
        WM_TIMER if wp == TEST_TIMER => {
            advance_test();
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// Starts the self-test, centered on `center` (screen pixels). Returns false if one is already running.
pub fn start_protection_test(center: (i32, i32), scale: f32) -> bool {
    if TEST.with(|t| t.borrow().as_ref().is_some_and(|t| t.result.is_none())) {
        return false;
    }
    let class = super::register_class("ScreenVeil.TestCard", card_proc, 0);
    let (w, h) = ((320.0 * scale) as i32, (180.0 * scale) as i32);
    let rect = PixelRect { x: center.0 - w / 2, y: center.1 - h / 2, width: w, height: h };
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("ScreenVeil test card").as_ptr(),
            WS_POPUP,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            null_mut(),
            null_mut(),
            super::instance(),
            null(),
        )
    } as Hwnd;
    if window == 0 {
        return false;
    }
    unsafe {
        ShowWindow(hwnd(window), SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd(window));
    }
    TEST.with(|t| *t.borrow_mut() = Some(ProtectionTest { window, rect, stage: 0, before: None, result: None }));
    super::set_timer(window, TEST_TIMER, 350);
    true
}

fn advance_test() {
    let finished = TEST.with(|t| {
        let mut slot = t.borrow_mut();
        let Some(test) = slot.as_mut() else { return None };
        match test.stage {
            0 => {
                test.before = capture(test.rect);
                set_excluded(test.window, true);
                dwm_flush();
                test.stage = 1;
                None
            }
            _ => {
                dwm_flush();
                let after = capture(test.rect);
                let visible_before = test.before.as_ref().map(match_ratio).unwrap_or(0.0);
                let visible_after = after.as_ref().map(match_ratio).unwrap_or(0.0);
                let verdict = if visible_before < 0.5 {
                    ProtectionVerdict::Inconclusive
                } else if visible_after < 0.05 {
                    ProtectionVerdict::Protected
                } else {
                    ProtectionVerdict::NotProtected
                };
                test.result = Some(ProtectionTestResult { verdict, visible_before, visible_after, before: test.before.take(), after });
                Some(test.window)
            }
        }
    });
    if let Some(window) = finished {
        super::kill_timer(window, TEST_TIMER);
        unsafe {
            DestroyWindow(hwnd(window));
        }
        crate::app::request_repaint();
    }
}

pub fn take_protection_result() -> Option<ProtectionTestResult> {
    TEST.with(|t| {
        let mut slot = t.borrow_mut();
        if slot.as_ref().is_some_and(|t| t.result.is_some()) {
            slot.take().and_then(|t| t.result)
        } else {
            None
        }
    })
}

pub fn protection_test_running() -> bool {
    TEST.with(|t| t.borrow().as_ref().is_some_and(|t| t.result.is_none()))
}

fn match_ratio(capture: &CapturedPixels) -> f64 {
    let (mut matched, mut total) = (0u64, 0u64);
    let stride = capture.width as usize * 4;
    for y in (0..capture.height as usize).step_by(2) {
        for x in (0..capture.width as usize).step_by(2) {
            let i = y * stride + x * 4;
            total += 1;
            let p = &capture.pixels[i..i + 3];
            if (p[0] as i32 - TEST_COLOR.2 as i32).abs() < 28
                && (p[1] as i32 - TEST_COLOR.1 as i32).abs() < 28
                && (p[2] as i32 - TEST_COLOR.0 as i32).abs() < 28
            {
                matched += 1;
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        matched as f64 / total as f64
    }
}
