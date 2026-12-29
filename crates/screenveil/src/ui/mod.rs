//! The dashboard: a sidebar with pages, the scene editor, the welcome tour and small dialogs.

mod editor;
mod onboarding;
mod pages;
mod widgets;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, RichText, Vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use screenveil_core::i18n::{tr, Key};
use screenveil_core::{AppTheme, Language, PrivacyScene, Rgba};
use uuid::Uuid;

use crate::controller::{self, Controller, DashboardMode};
use crate::render::{self, RenderContext};
use crate::win::system::{self, ClockText};

// ------------------------------------------------------------------------------------- theme

/// The dashboard's colors for one theme and accent.
#[derive(Clone)]
pub struct Palette {
    pub bg1: Color32,
    pub bg2: Color32,
    pub surface: Color32,
    pub surface_strong: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub sidebar: Color32,
    pub popup: Color32,
    pub toggle_off: Color32,
    pub glow1: Color32,
    pub glow2: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent2: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    /// Card shadow color (lilac for the pastel themes, plain grey for Black and White).
    pub shadow: Color32,
    pub dark: bool,
}

fn c32(hex: &str) -> Color32 {
    let c = Rgba::parse_or(hex, Rgba::rgb(255, 0, 255));
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

pub fn rgba32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

pub fn palette(theme: AppTheme, accent_hex: &str) -> Palette {
    // bg1, bg2, surface, surface strong, hover, border, text, muted, sidebar, popup, toggle off, blob1, blob2
    let p: [&str; 13] = match theme {
        AppTheme::Blush => ["#FFF5F9", "#F2EBFF", "#A6FFFFFF", "#EBFFFFFF", "#73FFFFFF", "#C8FFFFFF", "#3B2E58", "#857699", "#8CFFFFFF", "#FCFFFDFE", "#E6DCF0", "#FFC6DD", "#CDB8F7"],
        AppTheme::Lavender => ["#F5F1FF", "#E7EEFF", "#A6FFFFFF", "#EBFFFFFF", "#73FFFFFF", "#C8FFFFFF", "#33295A", "#7B729C", "#8CFFFFFF", "#FCFDFCFF", "#DFDAF3", "#D7C6FF", "#BFDDFB"],
        AppTheme::Cream => ["#FFFAF3", "#FFEFF1", "#A6FFFFFF", "#EBFFFFFF", "#73FFFFFF", "#C8FFFFFF", "#4A3650", "#92808F", "#8CFFFFFF", "#FCFFFEFC", "#EFE2E2", "#FFE2B8", "#FFC9DC"],
        AppTheme::Midnight => ["#1A1430", "#2B1F48", "#1FFFFFFF", "#2EFFFFFF", "#14FFFFFF", "#24FFFFFF", "#F4ECFF", "#B3A6D3", "#14FFFFFF", "#F52A2142", "#4A3D68", "#6A3E8E", "#3B2D78"],
        // Solid colors: translucent white blends far brighter than its alpha suggests on near-black
        // (the window blends in linear light), which turned the cards mid-grey.
        AppTheme::Black => ["#09090B", "#111114", "#18181B", "#222226", "#2A2A2F", "#2C2C31", "#F2F2F3", "#9A9AA2", "#0E0E10", "#FA1C1C20", "#3A3A40", "#16161A", "#121215"],
        AppTheme::White => ["#FFFFFF", "#F5F6F8", "#FFFFFF", "#F7F8FA", "#EEF0F3", "#E2E5E9", "#1C1D21", "#6B7079", "#FAFBFC", "#FFFFFFFF", "#D5D9DF", "#F0F2F5", "#ECEFF3"],
    };
    let dark = theme.is_dark();
    let neutral = matches!(theme, AppTheme::Black | AppTheme::White);
    let accent = Rgba::parse_or(accent_hex, Rgba::rgb(0xE5, 0x8F, 0xB8));
    // A pleasant second gradient color for the chosen accent.
    let hue = accent.hue();
    let target = if (245.0..=300.0).contains(&hue) { Rgba::rgb(0xF4, 0x9A, 0xC1) } else { Rgba::rgb(0xB7, 0x9C, 0xF2) };
    // Neutral themes keep gradients in the accent's own family instead of drifting to pink/lilac.
    let companion = if neutral { accent.lerp(Rgba::rgb(0x8A, 0x93, 0xA3), 0.3) } else { accent.lerp(target, 0.6) };
    Palette {
        bg1: c32(p[0]),
        bg2: c32(p[1]),
        surface: c32(p[2]),
        surface_strong: c32(p[3]),
        surface_hover: c32(p[4]),
        border: c32(p[5]),
        text: c32(p[6]),
        muted: c32(p[7]),
        sidebar: c32(p[8]),
        popup: c32(p[9]),
        toggle_off: c32(p[10]),
        glow1: c32(p[11]),
        glow2: c32(p[12]),
        accent: rgba32(accent),
        accent_soft: rgba32(accent.with_alpha(if dark { 0x40 } else { 0x2E })),
        accent2: rgba32(companion),
        success: if dark { c32("#7EDDB0") } else { c32("#3FA779") },
        warning: if dark { c32("#FFC27A") } else { c32("#C7791E") },
        danger: if dark { c32("#FF8A9A") } else { c32("#D64C64") },
        shadow: if neutral { Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 70 } else { 16 }) } else { Color32::from_rgba_unmultiplied(0x6A, 0x4A, 0x96, if dark { 40 } else { 22 }) },
        dark,
    }
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn light() -> FontFamily {
    FontFamily::Name("light".into())
}

/// Segoe UI for a native Windows look, with egui's built-in fonts as fallback (emoji, symbols).
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let dir = std::path::Path::new(&windir).join("Fonts");
    let mut load = |name: &str, file: &str| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                fonts.font_data.insert(name.to_string(), Arc::new(egui::FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let regular = load("segoe", "segoeui.ttf");
    let semi = load("segoe-semibold", "seguisb.ttf");
    let thin = load("segoe-light", "segoeuil.ttf");
    let symbol = load("segoe-symbol", "seguisym.ttf");
    // Chinese needs its own glyphs; Segoe UI has none. Microsoft YaHei ships with Windows.
    let cjk = match ["msyh.ttc", "simsun.ttc"].iter().find_map(|f| std::fs::read(dir.join(f)).ok()) {
        Some(bytes) => {
            fonts.font_data.insert("cjk".to_string(), Arc::new(egui::FontData::from_owned(bytes)));
            true
        }
        None => false,
    };
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let chain = |first: Option<&str>| {
        let mut list: Vec<String> = Vec::new();
        if let Some(f) = first {
            list.push(f.to_string());
        }
        if regular {
            list.push("segoe".into());
        }
        if symbol {
            list.push("segoe-symbol".into());
        }
        list.extend(defaults.iter().cloned());
        if cjk {
            list.push("cjk".into());
        }
        list.dedup();
        list
    };
    let proportional = chain(None);
    let semibold_chain = chain(semi.then_some("segoe-semibold"));
    let light_chain = chain(thin.then_some("segoe-light"));
    fonts.families.insert(FontFamily::Proportional, proportional);
    fonts.families.insert(semibold(), semibold_chain);
    fonts.families.insert(light(), light_chain);
    ctx.set_fonts(fonts);
}

fn apply_style(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.popup;
    visuals.window_stroke = egui::Stroke::new(1.0, p.border);
    visuals.extreme_bg_color = p.surface_strong;
    visuals.faint_bg_color = p.surface;
    visuals.override_text_color = Some(p.text);
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = egui::Stroke::new(1.5, p.accent);
    for (state, fill) in [
        (&mut visuals.widgets.inactive, p.surface_strong),
        (&mut visuals.widgets.hovered, p.surface_hover),
        (&mut visuals.widgets.active, p.accent_soft),
        (&mut visuals.widgets.open, p.surface_strong),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.corner_radius = egui::CornerRadius::same(10);
        state.fg_stroke = egui::Stroke::new(1.2, p.text);
        state.bg_stroke = egui::Stroke::new(1.0, p.border);
    }
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.border);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.accent);
    visuals.slider_trailing_fill = true;
    ctx.set_visuals(visuals);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.slider_width = 260.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::new(26.0, semibold()));
    });
}

/// The soft two-color window background with two gentle glows.
fn paint_background(ctx: &egui::Context, p: &Palette) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let mut mesh = egui::Mesh::default();
    let mid = p.bg1.lerp_to_gamma(p.bg2, 0.5);
    mesh.colored_vertex(rect.left_top(), p.bg1);
    mesh.colored_vertex(rect.right_top(), mid);
    mesh.colored_vertex(rect.right_bottom(), p.bg2);
    mesh.colored_vertex(rect.left_bottom(), mid);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    glow(&painter, rect.left_top() + egui::vec2(80.0, 40.0), 420.0, p.glow1.gamma_multiply(0.75));
    glow(&painter, rect.right_bottom() - egui::vec2(90.0, 50.0), 460.0, p.glow2.gamma_multiply(0.7));
}

fn glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let rings = [(0.0, 0xB0), (0.45, 0x60), (1.0, 0x00)];
    let segments = 48;
    mesh.colored_vertex(center, color.gamma_multiply(0xB0 as f32 / 255.0));
    for &(r, a) in &rings[1..] {
        for i in 0..segments {
            let angle = i as f32 / segments as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + egui::vec2(angle.cos(), angle.sin()) * radius * r, color.gamma_multiply(a as f32 / 255.0));
        }
    }
    for i in 0..segments {
        let n = (i + 1) % segments;
        mesh.add_triangle(0, 1 + i, 1 + n);
        mesh.add_triangle(1 + i, 1 + segments + i, 1 + segments + n);
        mesh.add_triangle(1 + i, 1 + segments + n, 1 + n);
    }
    painter.add(egui::Shape::mesh(mesh));
}

// ---------------------------------------------------------------------------------- previews

/// Renders scene previews with the same code as the real veil, cached as textures.
#[derive(Default)]
pub struct PreviewCache {
    textures: HashMap<(u64, u32, u32, ClockText), egui::TextureHandle>,
    clock: ClockText,
}

impl PreviewCache {
    pub fn refresh_clock(&mut self) {
        let clock = system::clock_text();
        if clock != self.clock {
            self.clock = clock;
            self.textures.clear();
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, scene: &PrivacyScene, width: u32, height: u32) -> egui::TextureHandle {
        let key = (render::look_key(scene), width, height, self.clock.clone());
        if let Some(t) = self.textures.get(&key) {
            return t.clone();
        }
        if self.textures.len() > 80 {
            self.textures.clear();
        }
        let render_ctx = RenderContext { width, height, scale: width as f32 / 1920.0, preview: true, snapshot: None, clock: &self.clock, animate: false };
        let pixmap = render::render(scene, &render_ctx).flatten(0.0);
        let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &render::pixmap_to_rgba(&pixmap));
        let texture = ctx.load_texture(format!("scene-{}-{width}", scene.id), image, egui::TextureOptions::LINEAR);
        self.textures.insert(key, texture.clone());
        texture
    }

    /// Draws a preview filling `rect`.
    pub fn paint(&mut self, ui: &egui::Ui, scene: &PrivacyScene, rect: Rect, p: &Palette) {
        let ppp = ui.ctx().pixels_per_point();
        let (w, h) = (((rect.width() * ppp).round() as u32).clamp(16, 1280), ((rect.height() * ppp).round() as u32).clamp(9, 720));
        let texture = self.get(ui.ctx(), scene, w, h);
        let painter = ui.painter();
        painter.image(texture.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        painter.line_segment([rect.left_bottom(), rect.right_bottom()], egui::Stroke::new(1.0, p.border));
    }
}

// --------------------------------------------------------------------------------- dashboard

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Scenes,
    Covers,
    Shortcuts,
    AutoVeil,
    Protection,
    Appearance,
    Activity,
    General,
}

impl Page {
    const ALL: [Page; 9] =
        [Page::Home, Page::Scenes, Page::Covers, Page::Shortcuts, Page::AutoVeil, Page::Protection, Page::Appearance, Page::Activity, Page::General];

    /// The page to open first. SCREENVEIL_START_PAGE (e.g. "Scenes") lets screenshot checks open
    /// any page directly; normally it's Home.
    fn from_env() -> Page {
        std::env::var("SCREENVEIL_START_PAGE")
            .ok()
            .and_then(|name| Page::ALL.into_iter().find(|p| format!("{p:?}").eq_ignore_ascii_case(name.trim())))
            .unwrap_or(Page::Home)
    }

    fn label(self, lang: Language) -> (&'static str, &'static str) {
        let text = match self {
            Page::Home => Key::page_home,
            Page::Scenes => Key::page_scenes,
            Page::Covers => Key::page_covers,
            Page::Shortcuts => Key::page_shortcuts,
            Page::AutoVeil => Key::page_auto_veil,
            Page::Protection => Key::page_protection,
            Page::Appearance => Key::page_appearance,
            Page::Activity => Key::page_activity,
            Page::General => Key::page_general,
        };
        let icon = match self {
            Page::Home => "⌂",
            Page::Scenes => "🖼",
            Page::Covers => "▣",
            Page::Shortcuts => "⌨",
            Page::AutoVeil => "⏱",
            Page::Protection => "🛡",
            Page::Appearance => "🎨",
            Page::Activity => "📋",
            Page::General => "⚙",
        };
        (icon, tr(lang, text))
    }
}

/// A small, on-brand confirmation or information dialog.
pub struct Dialog {
    pub title: String,
    pub message: String,
    pub confirm: String,
    pub danger: bool,
    pub cancel: Option<String>,
    pub action: DialogAction,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DialogAction {
    None,
    DeleteScene(Uuid),
    ClearActivity,
    ResetSettings,
    DiscardEditor,
}

impl Dialog {
    pub fn inform(title: &str, message: &str, lang: Language) -> Self {
        Self { title: title.into(), message: message.into(), confirm: tr(lang, Key::common_got_it).into(), danger: false, cancel: None, action: DialogAction::None }
    }

    pub fn confirm(title: &str, message: &str, confirm: &str, danger: bool, action: DialogAction, lang: Language) -> Self {
        Self { title: title.into(), message: message.into(), confirm: confirm.into(), danger, cancel: Some(tr(lang, Key::dialog_cancel).into()), action }
    }
}

pub struct Dashboard {
    mode: DashboardMode,
    pub page: Page,
    pub editor: Option<editor::Editor>,
    pub dialog: Option<Dialog>,
    pub previews: PreviewCache,
    pub shortcuts: pages::ShortcutsState,
    pub protection: pages::ProtectionState,
    pub onboarding_step: usize,
    window_known: bool,
    last_veiled: bool,
    style_key: Option<(AppTheme, String)>,
    palette: Palette,
}

impl Dashboard {
    pub fn new(mode: DashboardMode) -> Self {
        Self {
            mode,
            page: Page::from_env(),
            editor: None,
            dialog: None,
            previews: PreviewCache::default(),
            shortcuts: Default::default(),
            protection: Default::default(),
            onboarding_step: 0,
            window_known: false,
            last_veiled: false,
            style_key: None,
            palette: palette(AppTheme::Blush, "#E58FB8"),
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, c: &mut Controller) {
        let p = self.palette.clone();
        let lang = c.lang();
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            widgets::logo(ui, &p, 30.0);
            ui.label(RichText::new("ScreenVeil").size(19.0).family(semibold()));
        });
        ui.add_space(18.0);
        for page in Page::ALL {
            let (icon, label) = page.label(lang);
            let selected = self.page == page && self.editor.is_none();
            if widgets::nav_item(ui, &p, icon, label, selected).clicked() {
                if self.editor.is_some() {
                    self.close_editor(c, Some(page));
                } else {
                    self.page = page;
                }
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(16.0);
            let veiled = c.is_veiled();
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 4.5, if veiled { p.accent } else { p.success });
                ui.label(RichText::new(tr(lang, if veiled { Key::sidebar_screen_veiled } else { Key::sidebar_screen_visible })).color(p.muted));
            });
        });
    }

    /// Leaves the editor, asking first if there are unsaved changes.
    pub fn close_editor(&mut self, c: &mut Controller, then: Option<Page>) {
        if let Some(editor) = &self.editor {
            if editor.is_dirty(c) {
                let lang = c.lang();
                self.dialog = Some(Dialog::confirm(
                    tr(lang, Key::dialog_discard_title),
                    tr(lang, Key::dialog_discard_message),
                    tr(lang, Key::dialog_discard_confirm),
                    true,
                    DialogAction::DiscardEditor,
                    lang,
                ));
                if let Some(page) = then {
                    self.page = page;
                }
                return;
            }
        }
        if let Some(editor) = self.editor.take() {
            editor.discard(c);
        }
        if let Some(page) = then {
            self.page = page;
        }
    }

    fn run_dialog_action(&mut self, action: DialogAction, c: &mut Controller) {
        match action {
            DialogAction::None => {}
            DialogAction::DeleteScene(id) => {
                c.delete_scene(id);
            }
            DialogAction::ClearActivity => c.clear_activity(),
            DialogAction::ResetSettings => c.reset_settings(),
            DialogAction::DiscardEditor => {
                if let Some(editor) = self.editor.take() {
                    editor.discard(c);
                }
            }
        }
    }

    fn show_dialog(&mut self, ctx: &egui::Context, c: &mut Controller) {
        let Some(dialog) = &self.dialog else { return };
        let p = self.palette.clone();
        let screen = ctx.screen_rect();
        let mut result: Option<bool> = None;
        egui::Area::new(egui::Id::new("dialog-dim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0, Color32::from_black_alpha(if p.dark { 120 } else { 70 }));
            let _ = response;
        });
        egui::Area::new(egui::Id::new("dialog")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            widgets::card_frame(&p).fill(p.popup).show(ui, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(&dialog.title).size(19.0).family(semibold()));
                ui.add_space(4.0);
                ui.label(RichText::new(&dialog.message).color(p.muted));
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let confirm = if dialog.danger { widgets::danger_button(ui, &p, &dialog.confirm) } else { widgets::primary_button(ui, &p, &dialog.confirm) };
                    if confirm.clicked() {
                        result = Some(true);
                    }
                    if let Some(cancel) = &dialog.cancel {
                        if widgets::secondary_button(ui, &p, cancel).clicked() {
                            result = Some(false);
                        }
                    }
                });
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            result = Some(false);
        }
        if let Some(confirmed) = result {
            let dialog = self.dialog.take().unwrap();
            if confirmed {
                self.run_dialog_action(dialog.action, c);
            }
        }
    }

    fn frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame, c: &mut Controller) {
        if !self.window_known {
            if let Ok(handle) = frame.window_handle() {
                if let RawWindowHandle::Win32(h) = handle.as_raw() {
                    c.set_dashboard_window(h.hwnd.get());
                    self.window_known = true;
                }
            }
        }

        let key = (c.settings.theme, c.settings.accent_color.clone());
        if self.style_key.as_ref() != Some(&key) {
            self.palette = palette(key.0, &key.1);
            apply_style(ctx, &self.palette);
            self.style_key = Some(key);
        }
        paint_background(ctx, &self.palette);
        self.previews.refresh_clock();
        pages::poll_recorder(self, ctx, c);

        // Bring the window back to the front after a "Try it now" veil is lifted.
        let veiled = c.is_veiled();
        if self.last_veiled && !veiled && self.mode == DashboardMode::Onboarding {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        self.last_veiled = veiled;

        // Closing the window: keep running in the tray, or exit, as the user chose.
        if ctx.input(|i| i.viewport().close_requested()) && !c.exiting {
            if self.mode == DashboardMode::Onboarding {
                c.settings.onboarding_completed = true;
                c.sync_settings();
                c.show_dashboard_after_close();
            } else if c.settings.close_to_tray {
                c.notify_closed_to_tray();
            } else {
                c.request_exit();
            }
        }

        if self.mode == DashboardMode::Onboarding {
            if onboarding::show(self, ctx, c) {
                // Tour finished: continue straight into the dashboard in the same window.
                c.settings.onboarding_completed = true;
                c.sync_settings();
                self.mode = DashboardMode::Dashboard;
                ctx.send_viewport_cmd(egui::ViewportCommand::Title("ScreenVeil".into()));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1080.0, 740.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(860.0, 580.0)));
            }
            return;
        }

        let p = self.palette.clone();
        egui::SidePanel::left("nav")
            .exact_width(228.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 0)))
            .show(ctx, |ui| self.sidebar(ui, c));

        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 20, top: 22, bottom: 0 })).show(ctx, |ui| {
            if self.editor.is_some() {
                editor::show(self, ui, c);
            } else {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    match self.page {
                        Page::Home => pages::home(self, ui, c),
                        Page::Scenes => pages::scenes(self, ui, c),
                        Page::Covers => pages::covers(self, ui, c),
                        Page::Shortcuts => pages::shortcuts(self, ui, c),
                        Page::AutoVeil => pages::auto_veil(self, ui, c),
                        Page::Protection => pages::protection(self, ui, c),
                        Page::Appearance => pages::appearance(self, ui, c),
                        Page::Activity => pages::activity(self, ui, c),
                        Page::General => pages::general(self, ui, c),
                    }
                    ui.add_space(24.0);
                });
            }
        });
        self.show_dialog(ctx, c);
    }

    /// Shows the welcome tour inside the open window (the dashboard stays open behind it).
    pub fn start_onboarding(&mut self) {
        self.onboarding_step = 0;
        self.mode = DashboardMode::Onboarding;
    }

    pub fn palette(&self) -> &Palette {
        &self.palette
    }
}

impl eframe::App for Dashboard {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if crate::app::take_focus_request() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if crate::app::take_close_request() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let drawn = controller::with(|c| {
            self.frame(ctx, frame, c);
            c.sync_settings();
            if c.exiting {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        if drawn.is_none() {
            // The controller is busy handling a shortcut right now; draw again in a moment.
            egui::CentralPanel::default().show(ctx, |_| {});
            ctx.request_repaint_after(Duration::from_millis(30));
        }

        // Keep clocks in previews current, and poll background work.
        ctx.request_repaint_after(if self.protection.running || crate::win::keyhook::is_recording() { Duration::from_millis(100) } else { Duration::from_secs(20) });
    }
}
