//! The dashboard pages: Home, Privacy scenes, Cover areas, Shortcuts, Auto-Veil, Protection,
//! Appearance, Activity and General.

use std::collections::BTreeMap;
use std::time::Instant;

use chrono::Local;
use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use screenveil_core::i18n::{activity_scene_name, scene_name, tr, trf, Key};
use screenveil_core::*;
use uuid::Uuid;

use super::widgets::{self, card, key_caps, muted, page_header, section_title, setting_toggle};
use super::{editor, semibold, Dashboard, Dialog, DialogAction, Page, Palette};
use crate::controller::Controller;
use crate::win::capture::{self, CaptureSupport, ProtectionVerdict};
use crate::win::hotkeys::HotkeyStatus;
use crate::win::keyhook::{self, RecorderEvent};
use crate::win::monitors;

pub const ACCENT_COLORS: [&str; 12] =
    ["#E58FB8", "#F07AA8", "#D77FD0", "#B79CF2", "#9D7FE0", "#7FA8F0", "#6CC4D9", "#6CCB9A", "#F0A26B", "#E57A7A", AppTheme::BLACK_ACCENT, AppTheme::WHITE_ACCENT];

fn not_set(lang: Language) -> Vec<String> {
    vec![tr(lang, Key::not_set).to_string()]
}

fn displays(lang: Language, count: usize) -> String {
    widgets::plural(lang, count, Key::display_one, Key::display_many)
}

// ---------------------------------------------------------------------------------------- home

pub fn home(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    let veiled = c.is_veiled();
    let monitor_count = monitors::monitors().len();

    page_header(ui, &p, tr(lang, Key::home_title), tr(lang, Key::home_subtitle));

    if c.has_hotkey_problem() {
        let problems: Vec<&str> = HotkeyAction::ALL.iter().filter(|a| c.status(**a) == HotkeyStatus::Unavailable).map(|a| a.noun(lang)).collect();
        let joined = problems.join(tr(lang, Key::list_separator));
        egui::Frame::new()
            .fill(p.warning.gamma_multiply(0.15))
            .stroke(Stroke::new(1.0, p.warning.gamma_multiply(0.6)))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("⚠").size(18.0).color(p.warning));
                    ui.add(egui::Label::new(trf(lang, Key::home_shortcut_conflict, &[("shortcuts", &joined)])).wrap());
                    if widgets::link_button(ui, &p, tr(lang, Key::home_fix_shortcuts)).clicked() {
                        d.page = Page::Shortcuts;
                    }
                });
            });
        ui.add_space(6.0);
    }

    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            // The big veil button.
            let size = 172.0;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
            let hovered = response.hovered();
            let t = ui.ctx().animate_bool(response.id, hovered);
            let radius = size / 2.0 - 8.0 + 4.0 * t;
            let (a, b) = if veiled { (super::c32("#4B3A78"), super::c32("#2A1F45")) } else { (p.accent, p.accent2) };
            let painter = ui.painter();
            painter.circle_filled(rect.center(), radius + 10.0, a.gamma_multiply(0.18));
            gradient_circle(painter, rect.center(), radius, a, b);
            painter.text(rect.center() - egui::vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, if veiled { "👁" } else { "🔒" }, egui::FontId::proportional(30.0), Color32::WHITE);
            painter.text(
                rect.center() + egui::vec2(0.0, 22.0),
                egui::Align2::CENTER_CENTER,
                tr(lang, if veiled { Key::home_unveil } else { Key::home_veil }),
                egui::FontId::new(16.0, semibold()),
                Color32::WHITE,
            );
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                c.toggle(VeilTrigger::Dashboard);
            }

            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new(tr(lang, if veiled { Key::home_state_veiled } else { Key::home_state_visible })).size(22.0).family(semibold()));
                let detail = if veiled {
                    let scene = crate::overlay::scene().map(|s| scene_name(&s, lang)).unwrap_or_default();
                    trf(lang, Key::home_veiled_detail, &[("scene", &scene), ("displays", &displays(lang, crate::overlay::monitor_count()))])
                } else {
                    let target = if c.settings.cover_all_monitors { displays(lang, monitor_count) } else { tr(lang, Key::home_main_display).to_string() };
                    trf(lang, Key::home_ready, &[("target", &target), ("scene", &scene_name(c.active_scene(), lang))])
                };
                muted(ui, &p, &detail);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(lang, Key::home_veil_unveil_label)).color(p.muted));
                    key_caps(ui, &p, &c.settings.toggle_hotkey.map(|g| g.parts()).unwrap_or_else(|| not_set(lang)));
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if widgets::secondary_button(ui, &p, tr(lang, Key::home_panic_button)).clicked() {
                        c.panic();
                    }
                    key_caps(ui, &p, &c.settings.panic_hotkey.map(|g| g.parts()).unwrap_or_else(|| not_set(lang)));
                });
                muted(ui, &p, &trf(lang, Key::home_panic_hint, &[("scene", &scene_name(c.panic_scene(), lang))]));
            });
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(egui::vec2(288.0, 162.0), Sense::click());
            let active = c.active_scene().clone();
            d.previews.paint(ui, &active, rect, &p);
            if response.on_hover_text(tr(lang, Key::home_preview)).clicked() {
                c.preview(&active);
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                section_title(ui, tr(lang, Key::home_current_scene));
                muted(ui, &p, &active.summary(lang));
                ui.add_space(6.0);
                let mut selected = active.id;
                egui::ComboBox::from_id_salt("home-scene").selected_text(scene_name(&active, lang)).width(220.0).show_ui(ui, |ui| {
                    for scene in &c.scenes {
                        ui.selectable_value(&mut selected, scene.id, scene_name(scene, lang));
                    }
                });
                if selected != active.id {
                    c.set_active_scene(selected);
                }
                ui.add_space(6.0);
                if widgets::link_button(ui, &p, tr(lang, Key::home_manage_scenes)).clicked() {
                    d.page = Page::Scenes;
                }
            });
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 300.0).max(220.0));
                section_title(ui, tr(lang, Key::home_covers_title));
                let status = if !c.covers.is_empty() {
                    trf(lang, Key::home_covers_covered, &[("shortcut", &cover_shortcut_text(c))])
                } else {
                    tr(lang, Key::home_covers_idle).to_string()
                };
                muted(ui, &p, &status);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::secondary_button(ui, &p, tr(lang, Key::home_more)).clicked() {
                    d.page = Page::Covers;
                }
                let cover_label = tr(lang, if c.covers.is_empty() { Key::home_cover_add } else { Key::home_cover_another });
                if widgets::primary_button(ui, &p, cover_label).clicked() {
                    begin_cover_selection(ui, c);
                }
            });
        });
    });

    ui.add_space(6.0);
    ui.columns(3, |cols| {
        let triggers: Vec<String> = [
            c.settings.auto_veil_on_lock.then(|| tr(lang, Key::home_auto_lock).to_string()),
            c.settings.auto_veil_on_idle.then(|| trf(lang, Key::home_auto_idle, &[("mins", &c.settings.idle_minutes.to_string())])),
            c.settings.auto_veil_on_startup.then(|| tr(lang, Key::home_auto_startup).to_string()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let coverage = tr(lang, if c.settings.cover_all_monitors { Key::home_all_covered } else { Key::home_main_only });
        let auto_text = if triggers.is_empty() {
            tr(lang, Key::home_auto_veil_off).to_string()
        } else {
            trf(lang, Key::home_auto_veil_on, &[("triggers", &triggers.join(tr(lang, Key::list_comma)))])
        };
        let items = [
            ("🖥", tr(lang, Key::home_displays_title), trf(lang, Key::home_displays_detail, &[("displays", &displays(lang, monitor_count)), ("coverage", coverage)])),
            ("⏱", tr(lang, Key::home_auto_veil_title), auto_text),
            (
                "🛡",
                tr(lang, Key::home_protection_title),
                tr(lang, if c.settings.hide_app_from_capture { Key::home_protection_hidden } else { Key::home_protection_shown }).to_string(),
            ),
        ];
        for (col, (icon, title, text)) in cols.iter_mut().zip(items) {
            card(col, &p, |ui| {
                ui.label(RichText::new(format!("{icon}  {title}")).family(semibold()));
                muted(ui, &p, &text);
            });
        }
    });
}

fn gradient_circle(painter: &egui::Painter, center: egui::Pos2, radius: f32, a: Color32, b: Color32) {
    let mut mesh = egui::Mesh::default();
    let segments = 64;
    mesh.colored_vertex(center, a.lerp_to_gamma(b, 0.5));
    for i in 0..segments {
        let angle = i as f32 / segments as f32 * std::f32::consts::TAU;
        let dir = egui::vec2(angle.cos(), angle.sin());
        // Top-left → bottom-right gradient.
        let t = ((dir.x + dir.y) / 2.0_f32.sqrt() + 1.0) / 2.0;
        mesh.colored_vertex(center + dir * radius, a.lerp_to_gamma(b, t));
    }
    for i in 0..segments {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % segments);
    }
    painter.add(egui::Shape::mesh(mesh));
}

// -------------------------------------------------------------------------------------- scenes

enum SceneAction {
    Activate(Uuid),
    Preview(PrivacyScene),
    Edit(Uuid),
    Duplicate(Uuid),
    MakePanic(Uuid),
    Delete(Uuid),
}

pub fn scenes(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    ui.horizontal(|ui| {
        ui.vertical(|ui| page_header(ui, &p, tr(lang, Key::scenes_title), tr(lang, Key::scenes_subtitle)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::primary_button(ui, &p, tr(lang, Key::scenes_new)).clicked() {
                d.editor = Some(editor::Editor::new(None, lang));
            }
        });
    });

    let scenes = c.scenes.clone();
    let (active, panic) = (c.settings.active_scene_id, c.settings.panic_scene_id);
    let gap = 14.0;
    let width = ui.available_width();
    let columns = ((width + gap) / (250.0 + gap)).floor().max(1.0) as usize;
    let card_w = (width - gap * (columns as f32 - 1.0)) / columns as f32 - 2.0;
    let mut action = None;
    for row in scenes.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for scene in row {
                // Top-down: the row is horizontal, and a card must stack its picture, text and buttons.
                ui.allocate_ui_with_layout(egui::vec2(card_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    if let Some(a) = scene_card(d, ui, &p, scene, card_w, scene.id == active, scene.id == panic, lang) {
                        action = Some(a);
                    }
                });
            }
        });
        ui.add_space(gap - 10.0);
    }

    match action {
        Some(SceneAction::Activate(id)) => c.set_active_scene(id),
        Some(SceneAction::Preview(scene)) => c.preview(&scene),
        Some(SceneAction::Edit(id)) => {
            if let Some(scene) = c.scene(id) {
                d.editor = Some(editor::Editor::new(Some(scene.clone()), lang));
            }
        }
        Some(SceneAction::Duplicate(id)) => c.duplicate_scene(id),
        Some(SceneAction::MakePanic(id)) => {
            c.settings.panic_scene_id = id;
        }
        Some(SceneAction::Delete(id)) => {
            if let Some(scene) = c.scene(id).filter(|s| !s.is_built_in) {
                d.dialog = Some(Dialog::confirm(
                    &trf(lang, Key::scene_delete_title, &[("name", &scene_name(scene, lang))]),
                    tr(lang, Key::scene_delete_message),
                    tr(lang, Key::scene_delete_confirm),
                    true,
                    DialogAction::DeleteScene(id),
                    lang,
                ));
            }
        }
        None => {}
    }
}

fn scene_card(d: &mut Dashboard, ui: &mut egui::Ui, p: &Palette, scene: &PrivacyScene, width: f32, active: bool, panic: bool, lang: Language) -> Option<SceneAction> {
    let mut action = None;
    let frame = widgets::card_frame(p).inner_margin(egui::Margin::same(10)).stroke(Stroke::new(if active { 2.0 } else { 1.0 }, if active { p.accent } else { p.border }));
    frame.show(ui, |ui| {
        ui.set_width(width - 22.0);
        let preview_w = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(egui::vec2(preview_w, preview_w * 9.0 / 16.0), Sense::click());
        d.previews.paint(ui, scene, rect, p);
        if active {
            let badge = egui::Rect::from_min_size(rect.left_top() + egui::vec2(8.0, 8.0), egui::vec2(64.0, 22.0));
            ui.painter().rect_filled(badge, CornerRadius::same(11), p.accent);
            ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, tr(lang, Key::scene_active), egui::FontId::new(12.0, semibold()), Color32::WHITE);
        }
        if response.on_hover_text(tr(lang, Key::scene_use)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            action = Some(SceneAction::Activate(scene.id));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(scene_name(scene, lang)).size(15.0).family(semibold()));
            if panic {
                ui.label(RichText::new("⚡").color(p.warning)).on_hover_text(tr(lang, Key::scene_panic_badge_tip));
            }
        });
        muted(ui, p, &scene.summary(lang));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let small = |ui: &mut egui::Ui, text: &str, tip: &str| ui.add(egui::Button::new(RichText::new(text).size(13.0)).corner_radius(CornerRadius::same(10))).on_hover_text(tip);
            if small(ui, "👁", tr(lang, Key::scene_preview_tip)).clicked() {
                action = Some(SceneAction::Preview(scene.clone()));
            }
            if small(ui, tr(lang, Key::scene_edit), tr(lang, Key::scene_edit_tip)).clicked() {
                action = Some(SceneAction::Edit(scene.id));
            }
            if small(ui, "⧉", tr(lang, Key::scene_duplicate)).clicked() {
                action = Some(SceneAction::Duplicate(scene.id));
            }
            if !panic && small(ui, "⚡", tr(lang, Key::scene_make_panic_tip)).clicked() {
                action = Some(SceneAction::MakePanic(scene.id));
            }
            // The two built-in looks always stay; only your own variations can be deleted.
            if !scene.is_built_in && small(ui, "🗑", tr(lang, Key::scene_delete)).clicked() {
                action = Some(SceneAction::Delete(scene.id));
            }
        });
    });
    action
}

// --------------------------------------------------------------------------------- cover areas

/// Starts choosing a new cover area. The dashboard steps aside so the whole screen is reachable,
/// and comes back once the area is chosen (or the choice is cancelled).
fn begin_cover_selection(ui: &egui::Ui, c: &mut Controller) {
    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    c.add_cover_area();
}

/// The cover shortcut as text, e.g. "Ctrl + Alt + B".
fn cover_shortcut_text(c: &Controller) -> String {
    let lang = c.lang();
    c.settings.covers_hotkey.map(|g| g.to_string()).unwrap_or_else(|| tr(lang, Key::covers_fallback_shortcut).to_string())
}

pub fn covers(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    page_header(ui, &p, tr(lang, Key::covers_title), tr(lang, Key::covers_subtitle));
    let shortcut = cover_shortcut_text(c);

    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 260.0).max(220.0));
                if !c.covers.is_empty() {
                    let title = if c.covers.len() == 1 {
                        tr(lang, Key::covers_part_one).to_string()
                    } else {
                        trf(lang, Key::covers_part_many, &[("count", &c.covers.len().to_string())])
                    };
                    ui.label(RichText::new(title).size(16.0).family(semibold()));
                    muted(ui, &p, &trf(lang, Key::covers_covered_hint, &[("shortcut", &shortcut)]));
                } else {
                    ui.label(RichText::new(tr(lang, Key::covers_nothing)).size(16.0).family(semibold()));
                    muted(ui, &p, &trf(lang, Key::covers_idle_hint, &[("shortcut", &shortcut)]));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = tr(lang, if c.covers.is_empty() { Key::home_cover_add } else { Key::home_cover_another });
                if widgets::primary_button(ui, &p, label).clicked() {
                    begin_cover_selection(ui, c);
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(lang, Key::covers_shortcut_label)).color(p.muted));
            key_caps(ui, &p, &c.settings.covers_hotkey.map(|g| g.parts()).unwrap_or_else(|| not_set(lang)));
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.label(RichText::new(tr(lang, Key::covers_look_title)).size(15.0).family(semibold()));
        muted(ui, &p, tr(lang, Key::covers_look_desc));
        ui.horizontal(|ui| {
            for look in CoverLook::ALL {
                ui.selectable_value(&mut c.settings.cover_look, look, look.label(lang));
            }
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        section_title(ui, tr(lang, Key::covers_how_title));
        muted(ui, &p, &trf(lang, Key::covers_how_1, &[("shortcut", &shortcut)]));
        muted(ui, &p, tr(lang, Key::covers_how_2));
        muted(ui, &p, tr(lang, Key::covers_how_3));
        muted(ui, &p, tr(lang, Key::covers_how_4));
        muted(ui, &p, &trf(lang, Key::covers_how_5, &[("shortcut", &shortcut)]));
        muted(ui, &p, tr(lang, Key::covers_how_6));
        muted(ui, &p, tr(lang, Key::covers_how_7));
    });
}

// ----------------------------------------------------------------------------------- shortcuts

#[derive(Default)]
pub struct ShortcutsState {
    recording: Option<HotkeyAction>,
    partial: Option<HotkeyModifiers>,
    started: Option<Instant>,
    errors: BTreeMap<HotkeyAction, String>,
}

fn start_recording(state: &mut ShortcutsState, c: &mut Controller, action: HotkeyAction, ctx: &egui::Context) {
    stop_recording(state, c);
    c.suspend_hotkeys();
    keyhook::forget_earlier_presses();
    let lang = c.lang();
    if keyhook::start(ctx) {
        crate::log::info(&format!("Recording a new shortcut for '{}'.", action.name(Language::English)));
        state.recording = Some(action);
        state.partial = None;
        state.started = Some(Instant::now());
        state.errors.remove(&action);
    } else {
        c.apply_hotkeys();
        state.errors.insert(action, tr(lang, Key::shortcuts_record_failed).into());
    }
}

fn stop_recording(state: &mut ShortcutsState, c: &mut Controller) {
    if state.recording.take().is_some() {
        keyhook::stop();
        keyhook::take_events();
        state.partial = None;
        c.apply_hotkeys();
    }
}

/// Handles keys captured by the shortcut recorder. Runs every frame; recording stops if the user
/// leaves the page, switches to another window or waits too long.
pub fn poll_recorder(d: &mut Dashboard, ctx: &egui::Context, c: &mut Controller) {
    let lang = c.lang();
    let state = &mut d.shortcuts;
    let Some(action) = state.recording else { return };
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    let timed_out = state.started.is_some_and(|s| s.elapsed().as_secs() > 15);
    if d.page != Page::Shortcuts || d.editor.is_some() || !focused || timed_out {
        let why = if timed_out { "no keys within 15 s" } else if !focused { "the window lost focus" } else { "left the page" };
        crate::log::info(&format!("Stopped recording a shortcut: {why}."));
        stop_recording(state, c);
        return;
    }
    let mut events = keyhook::take_events();
    let from_hook = !events.is_empty();
    // The same keys as they reach the dashboard window itself. The keyboard hook normally swallows
    // them first (and is the only way to see the Windows key); if it gets nothing, this still works.
    if !from_hook {
        events.extend(keys_from_window(ctx));
        let held = keyhook::held_modifiers();
        if held.0 != 0 {
            state.partial = Some(held);
        }
    }
    for event in events {
        match event {
            RecorderEvent::Partial(m) => state.partial = Some(m),
            RecorderEvent::Cancelled => stop_recording(state, c),
            RecorderEvent::Cleared => {
                if action == HotkeyAction::Toggle {
                    state.errors.insert(action, tr(lang, Key::shortcuts_toggle_empty).into());
                } else if action == HotkeyAction::Covers {
                    state.errors.insert(action, tr(lang, Key::shortcuts_covers_empty).into());
                } else {
                    c.settings.set_hotkey(action, None);
                    state.errors.remove(&action);
                }
                stop_recording(state, c);
            }
            RecorderEvent::Finished(gesture) => {
                let error = gesture.validation_error().map(|key| tr(lang, key).to_string()).or_else(|| {
                    HotkeyAction::ALL
                        .iter()
                        .find(|other| **other != action && c.settings.hotkey(**other) == Some(gesture))
                        .map(|other| trf(lang, Key::shortcuts_already_used, &[("name", other.name(lang))]))
                });
                crate::log::info(&format!("Recorded {gesture} for '{}': {}.", action.name(Language::English), error.as_deref().unwrap_or("saved")));
                match error {
                    Some(e) => {
                        state.errors.insert(action, e);
                    }
                    None => {
                        c.settings.set_hotkey(action, Some(gesture));
                        state.errors.remove(&action);
                    }
                }
                stop_recording(state, c);
            }
        }
    }
}

/// Keys pressed while recording, read straight from Windows (see `keyhook::pressed_key`). Key
/// and text events are removed from egui's input so no button or text box acts on them.
fn keys_from_window(ctx: &egui::Context) -> Vec<RecorderEvent> {
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    let Some(vk) = keyhook::pressed_key() else { return Vec::new() };
    let held = keyhook::held_modifiers();
    crate::log::info("Shortcut keys read from the keyboard state (the keyboard hook saw nothing).");
    vec![if vk == 0x1B && held.0 == 0 {
        RecorderEvent::Cancelled
    } else if (vk == 0x08 || vk == 0x2E) && held.0 == 0 {
        RecorderEvent::Cleared
    } else {
        RecorderEvent::Finished(HotkeyGesture::new(held, vk))
    }]
}

pub fn shortcuts(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    ui.horizontal(|ui| {
        ui.vertical(|ui| page_header(ui, &p, tr(lang, Key::shortcuts_title), tr(lang, Key::shortcuts_subtitle)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::secondary_button(ui, &p, tr(lang, Key::shortcuts_restore)).clicked() {
                stop_recording(&mut d.shortcuts, c);
                c.settings.toggle_hotkey = Some(AppSettings::DEFAULT_TOGGLE_HOTKEY);
                c.settings.panic_hotkey = Some(AppSettings::DEFAULT_PANIC_HOTKEY);
                c.settings.next_scene_hotkey = Some(AppSettings::DEFAULT_NEXT_SCENE_HOTKEY);
                c.settings.covers_hotkey = Some(AppSettings::DEFAULT_COVERS_HOTKEY);
                c.settings.unveil_hotkey = None;
                d.shortcuts.errors.clear();
                c.sync_settings();
            }
        });
    });

    let rows = [
        (HotkeyAction::Toggle, tr(lang, Key::shortcuts_desc_toggle)),
        (HotkeyAction::Panic, tr(lang, Key::shortcuts_desc_panic)),
        (HotkeyAction::NextScene, tr(lang, Key::shortcuts_desc_next)),
        (HotkeyAction::Unveil, tr(lang, Key::shortcuts_desc_unveil)),
        (HotkeyAction::Covers, tr(lang, Key::shortcuts_desc_covers)),
    ];
    card(ui, &p, |ui| {
        for (i, (action, description)) in rows.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 330.0).max(180.0));
                    ui.label(RichText::new(action.name(lang)).size(15.0).family(semibold()));
                    muted(ui, &p, description);
                    let status = c.status(*action);
                    let (text, color) = match status {
                        HotkeyStatus::Active => (tr(lang, Key::shortcuts_status_active), p.success),
                        HotkeyStatus::Unavailable => (tr(lang, Key::shortcuts_status_unavailable), p.warning),
                        HotkeyStatus::Off => (tr(lang, Key::shortcuts_status_off), p.muted),
                    };
                    ui.label(RichText::new(text).size(12.5).color(color));
                    if let Some(error) = d.shortcuts.errors.get(action) {
                        ui.label(RichText::new(error).size(12.5).color(p.danger));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let recording = d.shortcuts.recording == Some(*action);
                    let response = recorder_box(ui, &p, *action, c.settings.hotkey(*action), recording, d.shortcuts.partial, lang);
                    if response.clicked() {
                        if recording {
                            stop_recording(&mut d.shortcuts, c);
                        } else {
                            start_recording(&mut d.shortcuts, c, *action, ui.ctx());
                        }
                    }
                });
            });
        }
    });
    ui.add_space(4.0);
    muted(ui, &p, tr(lang, Key::shortcuts_hint));
}

fn recorder_box(
    ui: &mut egui::Ui,
    p: &Palette,
    action: HotkeyAction,
    gesture: Option<HotkeyGesture>,
    recording: bool,
    partial: Option<HotkeyModifiers>,
    lang: Language,
) -> egui::Response {
    let id = egui::Id::new(("recorder", action as i32));
    // Hovered last frame? (The box is drawn before its click area exists.)
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let stroke = if recording {
        Stroke::new(2.0, p.accent)
    } else if hovered {
        Stroke::new(1.5, p.accent)
    } else {
        // `border` is translucent white, invisible on the white card; this box must look clickable.
        Stroke::new(1.5, p.toggle_off)
    };
    let frame = egui::Frame::new()
        .fill(if hovered && !recording { p.surface_hover } else { p.surface_strong })
        .stroke(stroke)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(12, 6));
    let inner = frame.show(ui, |ui| {
        ui.set_min_width(280.0);
        if recording {
            match partial.filter(|m| m.0 != 0) {
                Some(m) => {
                    let mut parts = modifier_parts(m);
                    parts.push("…".into());
                    key_caps(ui, p, &parts);
                }
                None => {
                    ui.label(RichText::new(tr(lang, Key::shortcuts_recorder_press)).color(p.accent));
                }
            }
        } else {
            match gesture {
                Some(g) => key_caps(ui, p, &g.parts()),
                None => {
                    ui.label(RichText::new(tr(lang, Key::not_set)).color(p.muted));
                }
            }
        }
    });
    ui.interact(inner.response.rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tr(lang, Key::shortcuts_recorder_tip))
}

// ----------------------------------------------------------------------------------- auto-veil

pub fn auto_veil(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    page_header(ui, &p, tr(lang, Key::auto_title), tr(lang, Key::auto_subtitle));
    let s = &mut c.settings;
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, tr(lang, Key::auto_lock_title), tr(lang, Key::auto_lock_desc), &mut s.auto_veil_on_lock);
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::auto_idle_title), tr(lang, Key::auto_idle_desc), &mut s.auto_veil_on_idle);
        ui.add_enabled_ui(s.auto_veil_on_idle, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::auto_after));
                widgets::slider(ui, &p, egui::Slider::new(&mut s.idle_minutes, 1..=60).suffix(tr(lang, Key::unit_min)));
            });
            setting_toggle(ui, &p, tr(lang, Key::auto_video_title), tr(lang, Key::auto_video_desc), &mut s.pause_auto_veil_during_video);
        });
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::auto_startup_title), tr(lang, Key::auto_startup_desc), &mut s.auto_veil_on_startup);
    });
    ui.add_space(6.0);
    section_title(ui, tr(lang, Key::auto_while_veiled));
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, tr(lang, Key::auto_all_displays_title), tr(lang, Key::auto_all_displays_desc), &mut s.cover_all_monitors);
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::auto_unveil_hint_title), tr(lang, Key::auto_unveil_hint_desc), &mut s.show_unveil_hint);
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::auto_double_click_title), tr(lang, Key::auto_double_click_desc), &mut s.double_click_to_unveil);
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::auto_hide_cursor_title), tr(lang, Key::auto_hide_cursor_desc), &mut s.hide_cursor_while_veiled);
    });
    ui.add_space(6.0);
    section_title(ui, tr(lang, Key::auto_panic_section));
    let scenes: Vec<(Uuid, String)> = c.scenes.iter().map(|s| (s.id, scene_name(s, lang))).collect();
    let current = scene_name(c.panic_scene(), lang);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 250.0).max(160.0));
                ui.label(RichText::new(tr(lang, Key::auto_panic_scene)).size(15.0).family(semibold()));
                muted(ui, &p, tr(lang, Key::auto_panic_desc));
            });
            egui::ComboBox::from_id_salt("panic-scene").selected_text(current).width(220.0).show_ui(ui, |ui| {
                for (id, name) in &scenes {
                    ui.selectable_value(&mut c.settings.panic_scene_id, *id, name);
                }
            });
        });
    });
}

// ---------------------------------------------------------------------------------- protection

#[derive(Default)]
pub struct ProtectionState {
    pub running: bool,
    result: Option<ProtectionView>,
}

struct ProtectionView {
    verdict: ProtectionVerdict,
    visible_before: f64,
    visible_after: f64,
    before: Option<egui::TextureHandle>,
    after: Option<egui::TextureHandle>,
}

pub fn protection(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    page_header(ui, &p, tr(lang, Key::protection_title), tr(lang, Key::protection_subtitle));

    if d.protection.running {
        if let Some(result) = capture::take_protection_result() {
            let texture = |name: &str, img: &Option<capture::CapturedPixels>| {
                img.as_ref().map(|img| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.to_rgba());
                    ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR)
                })
            };
            d.protection.result = Some(ProtectionView {
                verdict: result.verdict,
                visible_before: result.visible_before,
                visible_after: result.visible_after,
                before: texture("test-before", &result.before),
                after: texture("test-after", &result.after),
            });
            d.protection.running = false;
        } else if !capture::protection_test_running() {
            d.protection.running = false;
        }
    }

    card(ui, &p, |ui| {
        ui.label(RichText::new(tr(lang, Key::protection_people_title)).size(16.0).family(semibold()));
        muted(ui, &p, tr(lang, Key::protection_people_desc));
        ui.label(RichText::new(tr(lang, Key::protection_people_always)).color(p.success));
    });
    ui.add_space(6.0);
    let (badge, color, detail) = match capture::support() {
        CaptureSupport::Exclude => (tr(lang, Key::protection_badge_supported), p.success, tr(lang, Key::protection_detail_supported)),
        CaptureSupport::BlackOut => (tr(lang, Key::protection_badge_partial), p.warning, tr(lang, Key::protection_detail_partial)),
        CaptureSupport::None => (tr(lang, Key::protection_badge_unavailable), p.danger, tr(lang, Key::protection_detail_unavailable)),
    };
    card(ui, &p, |ui| {
        ui.label(RichText::new(tr(lang, Key::protection_shots_title)).size(16.0).family(semibold()));
        muted(ui, &p, tr(lang, Key::protection_shots_desc));
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::protection_hide_windows), detail, &mut c.settings.hide_app_from_capture);
        ui.label(RichText::new(badge).size(12.5).color(color));
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 190.0).max(160.0));
                ui.label(RichText::new(tr(lang, Key::protection_test_title)).size(15.0).family(semibold()));
                muted(ui, &p, tr(lang, Key::protection_test_desc));
            });
            ui.add_enabled_ui(!d.protection.running, |ui| {
                let label = if d.protection.running { tr(lang, Key::protection_testing) } else { tr(lang, Key::protection_run_test) };
                if widgets::primary_button(ui, &p, label).clicked() {
                    let (center, scale) = match crate::win::window_rect(c.dashboard_window) {
                        Some((l, t, r, b)) => (((l + r) / 2, (t + b) / 2), ui.ctx().pixels_per_point()),
                        None => ((400, 300), 1.0),
                    };
                    d.protection.result = None;
                    d.protection.running = capture::start_protection_test(center, scale);
                }
            });
        });
        if let Some(result) = &d.protection.result {
            ui.separator();
            let (title, text) = match result.verdict {
                ProtectionVerdict::Protected => (
                    tr(lang, Key::protection_protected_title).to_string(),
                    trf(
                        lang,
                        Key::protection_protected_desc,
                        &[("before", &format!("{:.0}", result.visible_before * 100.0)), ("after", &format!("{:.0}", result.visible_after * 100.0))],
                    ),
                ),
                ProtectionVerdict::NotProtected => (
                    tr(lang, Key::protection_not_protected_title).to_string(),
                    tr(lang, Key::protection_not_protected_desc).to_string(),
                ),
                ProtectionVerdict::Inconclusive => (
                    tr(lang, Key::protection_inconclusive_title).to_string(),
                    tr(lang, Key::protection_inconclusive_desc).to_string(),
                ),
            };
            ui.label(RichText::new(title).family(semibold()));
            muted(ui, &p, &text);
            ui.horizontal(|ui| {
                for (label, texture) in [(tr(lang, Key::protection_without), &result.before), (tr(lang, Key::protection_with), &result.after)] {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(label).size(12.5).color(p.muted));
                        if let Some(t) = texture {
                            ui.image(egui::load::SizedTexture::new(t.id(), egui::vec2(192.0, 108.0)));
                        }
                    });
                }
            });
        }
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        section_title(ui, tr(lang, Key::protection_limits_title));
        for key in [
            Key::protection_limit_1,
            Key::protection_limit_2,
            Key::protection_limit_3,
            Key::protection_limit_4,
            Key::protection_limit_5,
            Key::protection_limit_6,
        ] {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new("•").color(p.accent));
                muted(ui, &p, tr(lang, key));
            });
        }
    });
}

// ---------------------------------------------------------------------------------- appearance

pub fn appearance(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    page_header(ui, &p, tr(lang, Key::appearance_title), tr(lang, Key::appearance_subtitle));
    card(ui, &p, |ui| {
        section_title(ui, tr(lang, Key::appearance_theme));
        ui.horizontal_wrapped(|ui| {
            for theme in AppTheme::ALL {
                let tp = super::palette(theme, theme.suggested_accent().unwrap_or(&c.settings.accent_color));
                let selected = c.settings.theme == theme;
                let (rect, response) = ui.allocate_exact_size(egui::vec2(132.0, 92.0), Sense::click());
                let painter = ui.painter();
                painter.rect_filled(rect, CornerRadius::same(14), tp.bg1);
                painter.rect_filled(egui::Rect::from_min_max(rect.center_top(), rect.right_bottom()), CornerRadius { nw: 0, ne: 14, sw: 0, se: 14 }, tp.bg2);
                if theme.suggested_accent().is_some() {
                    // Neutral themes: show a card and their accent instead of pastel blobs.
                    painter.rect_filled(egui::Rect::from_min_size(rect.left_top() + egui::vec2(14.0, 18.0), egui::vec2(52.0, 26.0)), CornerRadius::same(7), tp.surface_strong);
                    painter.rect_stroke(egui::Rect::from_min_size(rect.left_top() + egui::vec2(14.0, 18.0), egui::vec2(52.0, 26.0)), CornerRadius::same(7), Stroke::new(1.0, tp.border), egui::StrokeKind::Inside);
                    painter.circle_filled(rect.left_top() + egui::vec2(82.0, 31.0), 9.0, tp.accent);
                } else {
                    painter.circle_filled(rect.left_top() + egui::vec2(28.0, 30.0), 12.0, tp.glow1);
                    painter.circle_filled(rect.left_top() + egui::vec2(48.0, 30.0), 12.0, tp.glow2);
                }
                painter.text(rect.left_bottom() + egui::vec2(12.0, -16.0), egui::Align2::LEFT_CENTER, theme.label(lang), egui::FontId::new(14.0, semibold()), tp.text);
                let stroke = if selected { Stroke::new(2.5, p.accent) } else { Stroke::new(1.0, p.border) };
                painter.rect_stroke(rect, CornerRadius::same(14), stroke, egui::StrokeKind::Inside);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && c.settings.theme != theme {
                    let old = c.settings.theme;
                    c.settings.theme = theme;
                    // Black and White bring their own accent; going back to a pastel theme restores
                    // the default pink if the accent was still the neutral one.
                    if let Some(accent) = theme.suggested_accent() {
                        c.settings.accent_color = accent.to_string();
                    } else if old.suggested_accent().is_some_and(|a| a.eq_ignore_ascii_case(&c.settings.accent_color)) {
                        c.settings.accent_color = AppSettings::default().accent_color;
                    }
                }
            }
        });
        ui.add_space(8.0);
        section_title(ui, tr(lang, Key::appearance_accent));
        widgets::color_picker(ui, &p, &mut c.settings.accent_color, &ACCENT_COLORS);
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 180.0).max(160.0));
                ui.label(RichText::new(tr(lang, Key::appearance_animations_title)).size(15.0).family(semibold()));
                muted(ui, &p, tr(lang, Key::appearance_animations_desc));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::toggle(ui, &p, &mut c.settings.animations_enabled);
                if widgets::secondary_button(ui, &p, tr(lang, Key::appearance_preview)).clicked() {
                    let scene = c.active_scene().clone();
                    c.sync_settings();
                    c.preview(&scene);
                }
            });
        });
        ui.separator();
        ui.label(RichText::new(tr(lang, Key::appearance_speed_title)).size(15.0).family(semibold()));
        muted(ui, &p, tr(lang, Key::appearance_speed_desc));
        ui.add_enabled_ui(c.settings.animations_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(lang, Key::appearance_quick)).color(p.muted));
                widgets::slider(ui, &p, egui::Slider::new(&mut c.settings.transition_milliseconds, 120..=700).show_value(false));
                ui.label(RichText::new(tr(lang, Key::appearance_graceful)).color(p.muted));
            });
        });
    });
}

// ------------------------------------------------------------------------------------ activity

pub fn activity(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    ui.horizontal(|ui| {
        ui.vertical(|ui| page_header(ui, &p, tr(lang, Key::activity_title), tr(lang, Key::activity_subtitle)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::secondary_button(ui, &p, tr(lang, Key::activity_clear)).clicked() && !c.activity.is_empty() {
                d.dialog = Some(Dialog::confirm(
                    tr(lang, Key::activity_clear_title),
                    tr(lang, Key::activity_clear_message),
                    tr(lang, Key::activity_clear_confirm),
                    true,
                    DialogAction::ClearActivity,
                    lang,
                ));
            }
        });
    });

    let today = Local::now().date_naive();
    let todays: Vec<&ActivityEntry> = c.activity.iter().filter(|a| a.started_at.with_timezone(&Local).date_naive() == today).collect();
    let time_today = todays.iter().fold(chrono::Duration::zero(), |sum, a| sum + a.duration());
    let week_ago = now() - chrono::Duration::days(7);
    let panics = c.activity.iter().filter(|a| a.trigger == VeilTrigger::Panic && a.started_at > week_ago).count();
    ui.columns(3, |cols| {
        for (col, (value, label)) in cols.iter_mut().zip([
            (todays.len().to_string(), tr(lang, Key::activity_stat_veils)),
            (widgets::format_duration(lang, time_today), tr(lang, Key::activity_stat_time)),
            (panics.to_string(), tr(lang, Key::activity_stat_panics)),
        ]) {
            card(col, &p, |ui| {
                ui.label(RichText::new(value).size(28.0).family(semibold()).color(p.accent));
                ui.label(RichText::new(label).color(p.muted));
            });
        }
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, tr(lang, Key::activity_keep_title), tr(lang, Key::activity_keep_desc), &mut c.settings.activity_log_enabled);
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        if c.activity.is_empty() {
            muted(ui, &p, tr(lang, Key::activity_empty));
            return;
        }
        const SHOWN: usize = 150;
        for (i, entry) in c.activity.iter().take(SHOWN).enumerate() {
            if i > 0 {
                ui.separator();
            }
            let start = entry.started_at.with_timezone(&Local);
            let range = match entry.ended_at {
                Some(end) => format!("{} – {}", widgets::format_when(lang, &start), end.with_timezone(&Local).format("%H:%M")),
                None => format!("{} – {}", widgets::format_when(lang, &start), tr(lang, Key::activity_now)),
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 120.0).max(160.0));
                    ui.label(RichText::new(activity_scene_name(&entry.scene_name, lang)).family(semibold()));
                    ui.label(RichText::new(format!("{range} · {}", entry.trigger.label(lang))).size(12.5).color(p.muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = if entry.is_active() { tr(lang, Key::activity_active).to_string() } else { widgets::format_duration(lang, entry.duration()) };
                    ui.label(RichText::new(text).color(if entry.is_active() { p.accent } else { p.text }));
                });
            });
        }
        if c.activity.len() > SHOWN {
            muted(ui, &p, &trf(lang, Key::activity_older, &[("count", &(c.activity.len() - SHOWN).to_string())]));
        }
    });
}

// ------------------------------------------------------------------------------------- general

pub fn general(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    page_header(ui, &p, tr(lang, Key::general_title), tr(lang, Key::general_subtitle));
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 230.0).max(200.0));
                ui.label(RichText::new(tr(lang, Key::general_language_title)).size(15.0).family(semibold()));
                muted(ui, &p, tr(lang, Key::general_language_desc));
            });
            egui::ComboBox::from_id_salt("language").selected_text(c.settings.language.label(lang)).width(190.0).show_ui(ui, |ui| {
                for option in [UiLanguage::System, UiLanguage::English, UiLanguage::Chinese] {
                    ui.selectable_value(&mut c.settings.language, option, option.label(lang));
                }
            });
        });
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, tr(lang, Key::general_startup_title), tr(lang, Key::general_startup_desc), &mut c.settings.start_with_windows);
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::general_tray_title), tr(lang, Key::general_tray_desc), &mut c.settings.close_to_tray);
        ui.separator();
        // Turning this off needs the same PIN or password, or anyone could switch it off here.
        let mut ask = c.settings.ask_password_to_exit;
        setting_toggle(ui, &p, tr(lang, Key::general_pin_title), tr(lang, Key::general_pin_desc), &mut ask);
        if ask != c.settings.ask_password_to_exit {
            if ask {
                c.settings.ask_password_to_exit = true;
            } else {
                c.request_turn_off_exit_protection();
            }
        }
        ui.separator();
        setting_toggle(ui, &p, tr(lang, Key::general_notifications_title), tr(lang, Key::general_notifications_desc), &mut c.settings.show_notifications);
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        section_title(ui, tr(lang, Key::general_data_title));
        muted(ui, &p, tr(lang, Key::general_data_desc));
        ui.label(RichText::new(c.store.root().display().to_string()).monospace());
        ui.horizontal(|ui| {
            if widgets::secondary_button(ui, &p, tr(lang, Key::general_open_folder)).clicked() {
                crate::win::system::open_folder(c.store.root());
            }
            if widgets::secondary_button(ui, &p, tr(lang, Key::general_replay_tour)).clicked() {
                d.start_onboarding();
            }
            if widgets::danger_button(ui, &p, tr(lang, Key::general_reset)).clicked() {
                d.dialog = Some(Dialog::confirm(
                    tr(lang, Key::general_reset_title),
                    tr(lang, Key::general_reset_message),
                    tr(lang, Key::general_reset_confirm),
                    true,
                    DialogAction::ResetSettings,
                    lang,
                ));
            }
        });
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            widgets::logo(ui, &p, 40.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("ScreenVeil").size(17.0).family(semibold()));
                muted(ui, &p, tr(lang, Key::tagline));
                ui.label(
                    RichText::new(trf(lang, Key::general_version, &[("version", env!("CARGO_PKG_VERSION"))]))
                        .size(12.5)
                        .color(p.muted),
                );
            });
        });
    });
}
