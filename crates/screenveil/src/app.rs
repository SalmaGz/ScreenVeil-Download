//! Runs the dashboard window (eframe/egui). The window exists only while it is open; closing it
//! returns here and ScreenVeil keeps running in the tray.

use std::cell::{Cell, RefCell};

use eframe::egui;
use screenveil_core::i18n::{tr, Key};

use crate::controller::{self, DashboardMode};

thread_local! {
    static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    static FOCUS: Cell<bool> = const { Cell::new(false) };
    static CLOSE: Cell<bool> = const { Cell::new(false) };
    /// Set once OpenGL turned out to be unavailable, so later windows go straight to Direct3D.
    static USE_WGPU: Cell<bool> = const { Cell::new(false) };
}

/// Asks the dashboard (if open) to redraw soon.
pub fn request_repaint() {
    CTX.with(|c| {
        if let Ok(c) = c.try_borrow() {
            if let Some(ctx) = c.as_ref() {
                ctx.request_repaint();
            }
        }
    });
}

/// Brings the open dashboard to the front.
pub fn focus_dashboard() {
    FOCUS.with(|f| f.set(true));
    request_repaint();
}

/// Closes the dashboard (used when exiting).
pub fn close_dashboard() {
    CLOSE.with(|f| f.set(true));
    request_repaint();
}

pub fn take_focus_request() -> bool {
    FOCUS.with(|f| f.replace(false))
}

pub fn take_close_request() -> bool {
    CLOSE.with(|f| f.replace(false))
}

fn icon() -> Option<egui::IconData> {
    let png = include_bytes!("../../../assets/branding/logo-256.png");
    let image = image::load_from_memory(png).ok()?.to_rgba8();
    Some(egui::IconData { width: image.width(), height: image.height(), rgba: image.into_raw() })
}

/// Direct3D setup for PCs without OpenGL. wgpu's own choice skips software adapters (like
/// Microsoft's WARP renderer on machines without a graphics card), so ScreenVeil picks itself:
/// a real graphics card if there is one, otherwise anything that can draw the window.
fn wgpu_setup() -> eframe::egui_wgpu::WgpuSetup {
    use eframe::wgpu;
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::default();
    setup.instance_descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters: &[wgpu::Adapter], surface: Option<&wgpu::Surface<'_>>| {
        let names: Vec<String> = adapters
            .iter()
            .map(|a| {
                let info = a.get_info();
                format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
            })
            .collect();
        crate::log::info(&format!("Graphics adapters: [{}]", names.join("; ")));
        let fits = |a: &&wgpu::Adapter| surface.is_none_or(|s| a.is_surface_supported(s));
        let rank = |a: &&wgpu::Adapter| match a.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 1,
            wgpu::DeviceType::VirtualGpu => 2,
            wgpu::DeviceType::Other => 3,
            wgpu::DeviceType::Cpu => 4,
        };
        adapters
            .iter()
            .filter(fits)
            .min_by_key(rank)
            .or_else(|| adapters.iter().min_by_key(rank))
            .cloned()
            .ok_or_else(|| "no graphics adapter at all".to_owned())
    }));
    setup.into()
}

pub fn run_dashboard(mode: DashboardMode) {
    CLOSE.with(|f| f.set(false));
    FOCUS.with(|f| f.set(false));
    let (size, min) = match mode {
        DashboardMode::Dashboard => ([1080.0, 740.0], [860.0, 580.0]),
        DashboardMode::Onboarding => ([720.0, 600.0], [640.0, 540.0]),
    };
    let lang = controller::with(|c| c.lang()).unwrap_or_default();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(if mode == DashboardMode::Onboarding { tr(lang, Key::window_welcome_title) } else { "ScreenVeil" })
        .with_app_id("ScreenVeil")
        .with_inner_size(size)
        .with_min_inner_size(min);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let run = |renderer: eframe::Renderer| {
        let mut options = eframe::NativeOptions { viewport: viewport.clone(), renderer, run_and_return: true, centered: true, ..Default::default() };
        if renderer == eframe::Renderer::Wgpu {
            options.wgpu_options.wgpu_setup = wgpu_setup();
        }
        eframe::run_native(
            "ScreenVeil",
            options,
            Box::new(move |cc| {
                CTX.with(|c| *c.borrow_mut() = Some(cc.egui_ctx.clone()));
                crate::ui::setup_fonts(&cc.egui_ctx);
                Ok(Box::new(crate::ui::Dashboard::new(mode)))
            }),
        )
    };

    // OpenGL is the light default. Some PCs (virtual machines, remote desktops, missing graphics
    // drivers) don't offer it; then the window opens with Direct3D through wgpu instead, which
    // Windows always provides (in software if there is no graphics card).
    let mut result = if USE_WGPU.with(|u| u.get()) { run(eframe::Renderer::Wgpu) } else { run(eframe::Renderer::Glow) };
    if let Err(e) = &result {
        let message = e.to_string().to_ascii_lowercase();
        if !USE_WGPU.with(|u| u.get()) && (message.contains("opengl") || message.contains("glutin") || message.contains("glow")) {
            crate::log::info(&format!("OpenGL unavailable ({e}); opening the dashboard with Direct3D instead."));
            USE_WGPU.with(|u| u.set(true));
            CTX.with(|c| c.borrow_mut().take());
            result = run(eframe::Renderer::Wgpu);
        }
    }
    CTX.with(|c| c.borrow_mut().take());
    controller::with(|c| c.set_dashboard_window(0));
    if let Err(e) = result {
        crate::log::error("The dashboard window failed", &e.to_string());
        controller::with(|c| {
            let lang = c.lang();
            c.notify(tr(lang, Key::notify_window_failed_title), tr(lang, Key::notify_window_failed_message), true);
        });
    }
}
