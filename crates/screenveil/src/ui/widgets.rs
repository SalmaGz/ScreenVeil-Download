//! Small custom widgets in ScreenVeil's soft, pastel style.

use chrono::{DateTime, Datelike, Local, Timelike};
use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use screenveil_core::{i18n, Key, Language};

use super::{semibold, Palette};

pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(egui::Margin::same(20))
        .shadow(egui::Shadow { offset: [0, 4], blur: 22, spread: 0, color: p.shadow })
}

/// A rounded card that fills the available width.
pub fn card<R>(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_frame(p)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn page_header(ui: &mut egui::Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(28.0).family(semibold()));
    ui.label(RichText::new(subtitle).color(p.muted));
    ui.add_space(10.0);
}

pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(16.5).family(semibold()));
}

pub fn muted(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap())
}

/// An iOS-style on/off switch.
pub fn toggle(ui: &mut egui::Ui, p: &Palette, on: &mut bool) -> egui::Response {
    let size = egui::vec2(44.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool(response.id, *on);
    let fill = p.toggle_off.lerp_to_gamma(p.accent, t);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), fill);
    let knob_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    painter.circle_filled(egui::pos2(knob_x, rect.center().y + 0.6), 9.0, Color32::from_black_alpha(30));
    painter.circle_filled(egui::pos2(knob_x, rect.center().y), 9.0, Color32::WHITE);
    response
}

/// A settings row: title and description on the left, a switch on the right. Returns true if changed.
pub fn setting_toggle(ui: &mut egui::Ui, p: &Palette, title: &str, description: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let text_width = (ui.available_width() - 70.0).max(120.0);
        ui.vertical(|ui| {
            ui.set_width(text_width);
            ui.label(RichText::new(title).size(15.0).family(semibold()));
            if !description.is_empty() {
                muted(ui, p, description);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = toggle(ui, p, value).changed();
        });
    });
    changed
}

fn button(ui: &mut egui::Ui, text: &str, fill: Color32, text_color: Color32, stroke: Stroke) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(text_color).family(semibold()))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(18))
            .min_size(egui::vec2(0.0, 34.0)),
    )
}

pub fn primary_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    button(ui, text, p.accent, Color32::WHITE, Stroke::NONE)
}

pub fn secondary_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    button(ui, text, p.surface_strong, p.text, Stroke::new(1.0, p.border))
}

pub fn danger_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    button(ui, text, p.danger, Color32::WHITE, Stroke::NONE)
}

/// A small text-only button.
pub fn link_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(p.accent).family(semibold())).frame(false))
}

pub fn nav_item(ui: &mut egui::Ui, p: &Palette, icon: &str, label: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(12), p.surface_strong);
        painter.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 10.0), egui::vec2(3.5, 20.0)), CornerRadius::same(2), p.accent);
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(12), p.surface_hover);
    }
    let color = if selected { p.text } else { p.text.gamma_multiply(0.85) };
    painter.text(rect.left_center() + egui::vec2(16.0, 0.0), egui::Align2::LEFT_CENTER, icon, egui::FontId::proportional(16.0), if selected { p.accent } else { p.muted });
    let family = if selected { semibold() } else { egui::FontFamily::Proportional };
    painter.text(rect.left_center() + egui::vec2(44.0, 0.0), egui::Align2::LEFT_CENTER, label, egui::FontId::new(14.5, family), color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Keyboard key captions like  [Ctrl] [Alt] [H].
pub fn key_caps(ui: &mut egui::Ui, p: &Palette, parts: &[String]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        // Inside a right-to-left row each item lands left of the previous one, so add the keys in
        // reverse to keep reading "Ctrl + Alt + H".
        let mut items: Vec<Option<&String>> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                items.push(None);
            }
            items.push(Some(part));
        }
        if ui.layout().prefer_right_to_left() {
            items.reverse();
        }
        for item in items {
            match item {
                None => {
                    ui.label(RichText::new("+").color(p.muted));
                }
                Some(part) => {
                    egui::Frame::new()
                        .fill(p.surface_strong)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(part).family(semibold()));
                        });
                }
            }
        }
    });
}

/// A slider with a visible track: lavender rail, accent fill up to the handle.
pub fn slider(ui: &mut egui::Ui, p: &Palette, slider: egui::Slider<'_>) -> egui::Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.selection.bg_fill = p.accent;
        for state in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active] {
            state.bg_fill = p.toggle_off;
            state.fg_stroke = Stroke::new(2.0, p.accent);
        }
        ui.add(slider.trailing_fill(true))
    })
    .inner
}

/// A colored swatch picker with a free-form hex field. Returns true if the color changed.
pub fn color_picker(ui: &mut egui::Ui, p: &Palette, value: &mut String, palette_hex: &[&str]) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for hex in palette_hex {
            let c = super::c32(hex);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
            let selected = value.eq_ignore_ascii_case(hex);
            ui.painter().circle_filled(rect.center(), 11.0, c);
            ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(1.0, p.border));
            if selected {
                ui.painter().circle_stroke(rect.center(), 13.0, Stroke::new(2.0, p.accent));
            }
            if response.on_hover_text(*hex).clicked() {
                *value = hex.to_string();
                changed = true;
            }
        }
        let current = screenveil_core::Rgba::parse(value).unwrap_or(screenveil_core::Rgba::rgb(0, 0, 0));
        let mut color = super::rgba32(current.with_alpha(255));
        if ui.color_edit_button_srgba(&mut color).changed() {
            *value = screenveil_core::Rgba::rgb(color.r(), color.g(), color.b()).to_hex();
            changed = true;
        }
        let mut text = value.clone();
        if ui.add(egui::TextEdit::singleline(&mut text).desired_width(80.0)).changed() {
            if let Some(c) = screenveil_core::Rgba::parse(&text) {
                *value = c.to_hex();
                changed = true;
            }
        }
    });
    changed
}

/// The ScreenVeil mark: a soft rounded square with a little curtain.
pub fn logo(ui: &mut egui::Ui, p: &Palette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((size * 0.3) as u8), p.accent);
    let inner = rect.shrink(size * 0.22);
    painter.rect_filled(egui::Rect::from_min_max(inner.min, egui::pos2(inner.center().x - 1.0, inner.max.y)), CornerRadius::same(3), Color32::from_white_alpha(230));
    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(inner.center().x + 1.0, inner.min.y), inner.max), CornerRadius::same(3), Color32::from_white_alpha(170));
}

pub fn plural(lang: Language, count: usize, one: Key, many: Key) -> String {
    i18n::plural(lang, count, one, many)
}

pub fn format_duration(lang: Language, d: chrono::Duration) -> String {
    let secs = d.num_seconds().max(0);
    if secs < 60 {
        i18n::trf(lang, Key::duration_secs, &[("secs", &secs.to_string())])
    } else if secs < 3600 {
        i18n::trf(lang, Key::duration_mins, &[("mins", &(secs / 60).to_string())])
    } else {
        i18n::trf(lang, Key::duration_hm, &[("hours", &(secs / 3600).to_string()), ("mins", &format!("{:02}", (secs % 3600) / 60))])
    }
}

/// A short date and time for the activity list, in the language's own order.
pub fn format_when(lang: Language, when: &DateTime<Local>) -> String {
    match lang {
        Language::English => when.format("%a %d %b, %H:%M").to_string(),
        Language::Chinese => format!("{}月{}日 {:02}:{:02}", when.month(), when.day(), when.hour(), when.minute()),
    }
}
