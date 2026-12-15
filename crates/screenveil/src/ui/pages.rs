//! The dashboard pages: Home, Privacy scenes, Cover areas, Shortcuts, Auto-Veil, Protection,
//! Appearance, Activity and General.

use std::collections::BTreeMap;
use std::time::Instant;

use chrono::Local;
use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use screenveil_core::*;
use uuid::Uuid;

use super::widgets::{self, card, key_caps, muted, page_header, plural, section_title, setting_toggle};
use super::{editor, semibold, Dashboard, Dialog, DialogAction, Page, Palette};
use crate::controller::Controller;
use crate::win::capture::{self, CaptureSupport, ProtectionVerdict};
use crate::win::hotkeys::HotkeyStatus;
use crate::win::keyhook::{self, RecorderEvent};
use crate::win::monitors;

pub const ACCENT_COLORS: [&str; 12] =
    ["#E58FB8", "#F07AA8", "#D77FD0", "#B79CF2", "#9D7FE0", "#7FA8F0", "#6CC4D9", "#6CCB9A", "#F0A26B", "#E57A7A", AppTheme::BLACK_ACCENT, AppTheme::WHITE_ACCENT];

fn not_set() -> Vec<String> {
    vec!["Not set".to_string()]
}

// ---------------------------------------------------------------------------------------- home

pub fn home(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let veiled = c.is_veiled();
    let monitor_count = monitors::monitors().len();

    page_header(ui, &p, "Home", "Your privacy curtain, one shortcut away.");

    if c.has_hotkey_problem() {
        let problems: Vec<&str> = HotkeyAction::ALL.iter().filter(|a| c.status(**a) == HotkeyStatus::Unavailable).map(|a| a.noun()).collect();
        egui::Frame::new()
            .fill(p.warning.gamma_multiply(0.15))
            .stroke(Stroke::new(1.0, p.warning.gamma_multiply(0.6)))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("⚠").size(18.0).color(p.warning));
                    ui.add(egui::Label::new(format!("Another app is already using your {} shortcut. Pick a different combination.", problems.join(" and "))).wrap());
                    if widgets::link_button(ui, &p, "Fix shortcuts").clicked() {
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
            painter.text(rect.center() + egui::vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, if veiled { "Unveil" } else { "Veil my screen" }, egui::FontId::new(16.0, semibold()), Color32::WHITE);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                c.toggle(VeilTrigger::Dashboard);
            }

            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new(if veiled { "Your screen is veiled" } else { "Your screen is visible" }).size(22.0).family(semibold()));
                let detail = if veiled {
                    format!("{} · {}", crate::overlay::scene().map(|s| s.name).unwrap_or_default(), plural(crate::overlay::monitor_count(), "display"))
                } else {
                    format!(
                        "Ready to veil {} with “{}”",
                        if c.settings.cover_all_monitors { plural(monitor_count, "display") } else { "your main display".to_string() },
                        c.active_scene().name
                    )
                };
                muted(ui, &p, &detail);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Veil / unveil").color(p.muted));
                    key_caps(ui, &p, &c.settings.toggle_hotkey.map(|g| g.parts()).unwrap_or_else(not_set));
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if widgets::secondary_button(ui, &p, "⚡ Panic veil").clicked() {
                        c.panic();
                    }
                    key_caps(ui, &p, &c.settings.panic_hotkey.map(|g| g.parts()).unwrap_or_else(not_set));
                });
                muted(ui, &p, &format!("Instantly shows “{}”, no animation.", c.panic_scene().name));
            });
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(egui::vec2(288.0, 162.0), Sense::click());
            let active = c.active_scene().clone();
            d.previews.paint(ui, &active, rect, &p);
            if response.on_hover_text("Preview full screen").clicked() {
                c.preview(&active);
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                section_title(ui, "Current scene");
                muted(ui, &p, &active.summary());
                ui.add_space(6.0);
                let mut selected = active.id;
                egui::ComboBox::from_id_salt("home-scene").selected_text(active.name.clone()).width(220.0).show_ui(ui, |ui| {
                    for scene in &c.scenes {
                        ui.selectable_value(&mut selected, scene.id, scene.name.clone());
                    }
                });
                if selected != active.id {
                    c.set_active_scene(selected);
                }
                ui.add_space(6.0);
                if widgets::link_button(ui, &p, "Manage scenes →").clicked() {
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
                section_title(ui, "Cover areas");
                let status = if !c.covers.is_empty() {
                    format!("Part of your screen is covered. Press {} to uncover it.", cover_shortcut_text(c))
                } else {
                    "Hide just part of the screen and keep working with the rest.".to_string()
                };
                muted(ui, &p, &status);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::secondary_button(ui, &p, "More").clicked() {
                    d.page = Page::Covers;
                }
                if widgets::primary_button(ui, &p, if c.covers.is_empty() { "+ Cover an area" } else { "+ Cover another" }).clicked() {
                    begin_cover_selection(ui, c);
                }
            });
        });
    });

    ui.add_space(6.0);
    ui.columns(3, |cols| {
        let triggers: Vec<String> = [
            c.settings.auto_veil_on_lock.then(|| "on lock".to_string()),
            c.settings.auto_veil_on_idle.then(|| format!("after {} min idle", c.settings.idle_minutes)),
            c.settings.auto_veil_on_startup.then(|| "at startup".to_string()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let items = [
            ("🖥", "Displays", format!("{} connected · {}", plural(monitor_count, "display"), if c.settings.cover_all_monitors { "all covered" } else { "main display only" })),
            ("⏱", "Auto-Veil", if triggers.is_empty() { "Auto-Veil is off".to_string() } else { format!("Auto-Veil {}", triggers.join(", ")) }),
            (
                "🛡",
                "Protection",
                if c.settings.hide_app_from_capture { "ScreenVeil's windows are hidden from captures".to_string() } else { "Veil shows in full-screen captures".to_string() },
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
    ui.horizontal(|ui| {
        ui.vertical(|ui| page_header(ui, &p, "Privacy scenes", "What people see while your screen is veiled: a soft blur, or your laptop's own wallpaper."));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::primary_button(ui, &p, "+ New scene").clicked() {
                d.editor = Some(editor::Editor::new(None));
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
                    if let Some(a) = scene_card(d, ui, &p, scene, card_w, scene.id == active, scene.id == panic) {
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
                d.editor = Some(editor::Editor::new(Some(scene.clone())));
            }
        }
        Some(SceneAction::Duplicate(id)) => c.duplicate_scene(id),
        Some(SceneAction::MakePanic(id)) => {
            c.settings.panic_scene_id = id;
        }
        Some(SceneAction::Delete(id)) => {
            if let Some(scene) = c.scene(id).filter(|s| !s.is_built_in) {
                d.dialog = Some(Dialog::confirm(
                    &format!("Delete “{}”?", scene.name),
                    "This scene will be removed from ScreenVeil.",
                    "Delete",
                    true,
                    DialogAction::DeleteScene(id),
                ));
            }
        }
        None => {}
    }
}

fn scene_card(d: &mut Dashboard, ui: &mut egui::Ui, p: &Palette, scene: &PrivacyScene, width: f32, active: bool, panic: bool) -> Option<SceneAction> {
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
            ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, "Active", egui::FontId::new(12.0, semibold()), Color32::WHITE);
        }
        if response.on_hover_text("Use this scene").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            action = Some(SceneAction::Activate(scene.id));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(&scene.name).size(15.0).family(semibold()));
            if panic {
                ui.label(RichText::new("⚡").color(p.warning)).on_hover_text("Used by the panic shortcut");
            }
        });
        muted(ui, p, &scene.summary());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let small = |ui: &mut egui::Ui, text: &str, tip: &str| ui.add(egui::Button::new(RichText::new(text).size(13.0)).corner_radius(CornerRadius::same(10))).on_hover_text(tip);
            if small(ui, "👁", "Preview full screen").clicked() {
                action = Some(SceneAction::Preview(scene.clone()));
            }
            if small(ui, "Edit", "Edit this scene").clicked() {
                action = Some(SceneAction::Edit(scene.id));
            }
            if small(ui, "⧉", "Duplicate").clicked() {
                action = Some(SceneAction::Duplicate(scene.id));
            }
            if !panic && small(ui, "⚡", "Use for the panic shortcut").clicked() {
                action = Some(SceneAction::MakePanic(scene.id));
            }
            // The two built-in looks always stay; only your own variations can be deleted.
            if !scene.is_built_in && small(ui, "🗑", "Delete").clicked() {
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
    c.settings.covers_hotkey.map(|g| g.to_string()).unwrap_or_else(|| "your cover shortcut".to_string())
}

pub fn covers(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    page_header(ui, &p, "Cover areas", "Hide one part of your screen (a chat, an email, a document) and keep working with the rest.");
    let shortcut = cover_shortcut_text(c);

    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 260.0).max(220.0));
                if !c.covers.is_empty() {
                    ui.label(RichText::new(if c.covers.len() == 1 { "Part of your screen is covered".to_string() } else { format!("{} parts of your screen are covered", c.covers.len()) }).size(16.0).family(semibold()));
                    muted(ui, &p, &format!("Press {shortcut} to uncover everything. Nothing else can remove a cover, not even a click. You can also cover another part."));
                } else {
                    ui.label(RichText::new("Nothing is covered").size(16.0).family(semibold()));
                    muted(ui, &p, &format!("Press {shortcut} (or click the button), then drag over the part of the screen you want to hide: any place, any size, on any monitor."));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::primary_button(ui, &p, if c.covers.is_empty() { "+ Cover an area" } else { "+ Cover another" }).clicked() {
                    begin_cover_selection(ui, c);
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Shortcut").color(p.muted));
            key_caps(ui, &p, &c.settings.covers_hotkey.map(|g| g.parts()).unwrap_or_else(not_set));
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.label(RichText::new("Look of new covers").size(15.0).family(semibold()));
        muted(ui, &p, "Blur shows a soft, unreadable version of what's underneath. Laptop wallpaper shows that part of your wallpaper, so it looks like empty desktop. A cover that follows a window is always a blur.");
        ui.horizontal(|ui| {
            for look in CoverLook::ALL {
                ui.selectable_value(&mut c.settings.cover_look, look, look.label());
            }
        });
    });

    ui.add_space(6.0);
    card(ui, &p, |ui| {
        section_title(ui, "How it works");
        muted(ui, &p, &format!("• Press {shortcut} and drag over the part you want hidden. Esc cancels."));
        muted(ui, &p, "• The cover is locked: it can't be moved, resized, clicked or closed, so nobody else can lift it either.");
        muted(ui, &p, "• Click a window instead of dragging to cover that window. The cover moves, resizes and minimizes with it.");
        muted(ui, &p, "• Need more than one? Use “+ Cover another” here, or the tray menu.");
        muted(ui, &p, &format!("• Press {shortcut} again to uncover everything. The next press lets you choose a new part; old covers never come back."));
        muted(ui, &p, "• Covers never take your keyboard, so keep typing in the app you're using.");
        muted(ui, &p, "• Covers show in screenshots and full-screen shares too. Sharing a single app window bypasses them, just like the full veil.");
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
    if keyhook::start(ctx) {
        crate::log::info(&format!("Recording a new shortcut for '{}'.", action.name()));
        state.recording = Some(action);
        state.partial = None;
        state.started = Some(Instant::now());
        state.errors.remove(&action);
    } else {
        c.apply_hotkeys();
        state.errors.insert(action, "ScreenVeil couldn't listen to the keyboard. Please try again.".into());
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
                    state.errors.insert(action, "The veil shortcut can't be empty.".into());
                } else if action == HotkeyAction::Covers {
                    state.errors.insert(action, "The cover shortcut can't be empty: it's the only way to remove a cover.".into());
                } else {
                    c.settings.set_hotkey(action, None);
                    state.errors.remove(&action);
                }
                stop_recording(state, c);
            }
            RecorderEvent::Finished(gesture) => {
                let error = gesture.validation_error().map(str::to_string).or_else(|| {
                    HotkeyAction::ALL
                        .iter()
                        .find(|other| **other != action && c.settings.hotkey(**other) == Some(gesture))
                        .map(|other| format!("Already used for “{}”.", other.name()))
                });
                crate::log::info(&format!("Recorded {gesture} for '{}': {}.", action.name(), error.as_deref().unwrap_or("saved")));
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
    ui.horizontal(|ui| {
        ui.vertical(|ui| page_header(ui, &p, "Shortcuts", "Work in any app, even while ScreenVeil is in the tray."));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::secondary_button(ui, &p, "Restore defaults").clicked() {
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
        (HotkeyAction::Toggle, "Veils every display, and unveils when pressed again."),
        (HotkeyAction::Panic, "Shows your panic scene instantly, with no animation."),
        (HotkeyAction::NextScene, "Switches to the next scene, even while veiled."),
        (HotkeyAction::Unveil, "Optional. Only lifts the veil, never shows it."),
        (HotkeyAction::Covers, "Covers a part of the screen you choose. Press again to remove every cover; this is the only way to remove them."),
    ];
    card(ui, &p, |ui| {
        for (i, (action, description)) in rows.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 330.0).max(180.0));
                    ui.label(RichText::new(action.name()).size(15.0).family(semibold()));
                    muted(ui, &p, description);
                    let status = c.status(*action);
                    let (text, color) = match status {
                        HotkeyStatus::Active => ("● Active", p.success),
                        HotkeyStatus::Unavailable => ("● In use by another app", p.warning),
                        HotkeyStatus::Off => ("○ Off", p.muted),
                    };
                    ui.label(RichText::new(text).size(12.5).color(color));
                    if let Some(error) = d.shortcuts.errors.get(action) {
                        ui.label(RichText::new(error).size(12.5).color(p.danger));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let recording = d.shortcuts.recording == Some(*action);
                    let response = recorder_box(ui, &p, *action, c.settings.hotkey(*action), recording, d.shortcuts.partial);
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
    muted(ui, &p, "Click a box and press a new combination. Esc cancels; Backspace clears an optional shortcut.");
}

fn recorder_box(ui: &mut egui::Ui, p: &Palette, action: HotkeyAction, gesture: Option<HotkeyGesture>, recording: bool, partial: Option<HotkeyModifiers>) -> egui::Response {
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
                    ui.label(RichText::new("Press your shortcut…").color(p.accent));
                }
            }
        } else {
            match gesture {
                Some(g) => key_caps(ui, p, &g.parts()),
                None => {
                    ui.label(RichText::new("Not set").color(p.muted));
                }
            }
        }
    });
    ui.interact(inner.response.rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click, then press the new keys")
}

// ----------------------------------------------------------------------------------- auto-veil

pub fn auto_veil(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    page_header(ui, &p, "Auto-Veil", "Let ScreenVeil close the curtain for you. Every automatic veil shows a notification and is listed in Activity.");
    let s = &mut c.settings;
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, "Veil when Windows locks", "When you come back and sign in, your screen stays veiled until you lift it.", &mut s.auto_veil_on_lock);
        ui.separator();
        setting_toggle(ui, &p, "Veil when I step away", "Veils your screen after a period without mouse or keyboard activity.", &mut s.auto_veil_on_idle);
        ui.add_enabled_ui(s.auto_veil_on_idle, |ui| {
            ui.horizontal(|ui| {
                ui.label("After");
                widgets::slider(ui, &p, egui::Slider::new(&mut s.idle_minutes, 1..=60).suffix(" min"));
            });
            setting_toggle(
                ui,
                &p,
                "Not while I'm watching a video",
                "Waits while a video or a full-screen app keeps your screen on (YouTube, Netflix, VLC, presentations), and starts counting once it stops. Turn this off if an app always keeps your screen on and Auto-Veil never starts.",
                &mut s.pause_auto_veil_during_video,
            );
        });
        ui.separator();
        setting_toggle(
            ui,
            &p,
            "Start a privacy session when Windows starts",
            "If ScreenVeil starts with Windows, your screen begins veiled. (Turn on “Start with Windows” in General.)",
            &mut s.auto_veil_on_startup,
        );
    });
    ui.add_space(6.0);
    section_title(ui, "While veiled");
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, "Cover all displays", "Turn off to veil only your main display.", &mut s.cover_all_monitors);
        ui.separator();
        setting_toggle(ui, &p, "Show a gentle unveil reminder", "A small hint with your shortcut fades away after a few seconds.", &mut s.show_unveil_hint);
        ui.separator();
        setting_toggle(ui, &p, "Double-click to unveil", "Convenient, but anyone at your computer could do it too.", &mut s.double_click_to_unveil);
        ui.separator();
        setting_toggle(ui, &p, "Hide the mouse pointer", "Makes disguise scenes look even more natural.", &mut s.hide_cursor_while_veiled);
    });
    ui.add_space(6.0);
    section_title(ui, "Panic button");
    let scenes: Vec<(Uuid, String)> = c.scenes.iter().map(|s| (s.id, s.name.clone())).collect();
    let current = c.panic_scene().name.clone();
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 250.0).max(160.0));
                ui.label(RichText::new("Panic scene").size(15.0).family(semibold()));
                muted(ui, &p, "Shown instantly — without any animation — when you press the panic shortcut.");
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
    page_header(ui, &p, "Protection", "What ScreenVeil can protect — and, honestly, what it can't.");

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
        ui.label(RichText::new("👥  People around you").size(16.0).family(semibold()));
        muted(ui, &p, "The veil covers your displays, so anyone glancing at your screen in a library, café or shared room sees your scene instead of your content. Your apps keep running underneath.");
        ui.label(RichText::new("● Always active while veiled").color(p.success));
    });
    ui.add_space(6.0);
    let (badge, color, detail) = match capture::support() {
        CaptureSupport::Exclude => (
            "● Supported on this PC",
            p.success,
            "Your dashboard won't appear in screenshots, recordings or screen shares made with supported tools (Snipping Tool, Print Screen, most meeting apps).",
        ),
        CaptureSupport::BlackOut => ("● Partially supported (older Windows)", p.warning, "On this version of Windows, ScreenVeil's window appears as a black box in supported captures instead of disappearing."),
        CaptureSupport::None => ("● Not available on this PC", p.danger, "This version of Windows doesn't offer capture exclusion. The veil itself still works normally."),
    };
    card(ui, &p, |ui| {
        ui.label(RichText::new("📷  Screenshots & screen sharing").size(16.0).family(semibold()));
        muted(ui, &p, "While veiled, a screenshot or a share of your whole display shows the veil. Separately, ScreenVeil can hide its own window from supported capture tools.");
        ui.separator();
        setting_toggle(ui, &p, "Hide ScreenVeil's windows from screen capture", detail, &mut c.settings.hide_app_from_capture);
        ui.label(RichText::new(badge).size(12.5).color(color));
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 190.0).max(160.0));
                ui.label(RichText::new("Test capture protection on this PC").size(15.0).family(semibold()));
                muted(ui, &p, "Shows a pink test card for a moment, captures it the way screenshot tools do, then captures it again with protection on.");
            });
            ui.add_enabled_ui(!d.protection.running, |ui| {
                if widgets::primary_button(ui, &p, if d.protection.running { "Testing…" } else { "Run capture test" }).clicked() {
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
                    "✓ Capture protection works on this PC".to_string(),
                    format!(
                        "The test card was visible to a normal capture ({:.0} %) and hidden once protected ({:.0} % visible).",
                        result.visible_before * 100.0,
                        result.visible_after * 100.0
                    ),
                ),
                ProtectionVerdict::NotProtected => (
                    "✗ Capture protection isn't effective here".to_string(),
                    "The protected test card was still captured. Your Windows version or a display driver may not support it. The veil itself still works.".to_string(),
                ),
                ProtectionVerdict::Inconclusive => (
                    "? The test was inconclusive".to_string(),
                    "Something covered the test card while it was being captured. Make sure nothing is on top of the dashboard and try again.".to_string(),
                ),
            };
            ui.label(RichText::new(title).family(semibold()));
            muted(ui, &p, &text);
            ui.horizontal(|ui| {
                for (label, texture) in [("Without protection", &result.before), ("With protection", &result.after)] {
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
        section_title(ui, "Limitations — please read");
        for line in [
            "It cannot stop cameras. Phones, webcams pointed at the screen, capture cards and external recorders see whatever the monitor shows.",
            "Sharing a single window bypasses the veil. Share your whole screen, or stop sharing, when you need privacy.",
            "Capture exclusion only covers ScreenVeil's own window, and only for tools that respect Windows' display-affinity setting.",
            "Windows' own shell UI (Start, Search, notifications, Ctrl+Alt+Del) can appear above the veil when you open it yourself.",
            "Apps running as administrator or exclusive-full-screen games may draw above a normal app's veil.",
            "It's a privacy curtain, not a lock. Use Win + L to truly lock your PC.",
        ] {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new("•").color(p.accent));
                muted(ui, &p, line);
            });
        }
    });
}

// ---------------------------------------------------------------------------------- appearance

pub fn appearance(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    page_header(ui, &p, "Appearance", "Make ScreenVeil feel like yours.");
    card(ui, &p, |ui| {
        section_title(ui, "Theme");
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
                painter.text(rect.left_bottom() + egui::vec2(12.0, -16.0), egui::Align2::LEFT_CENTER, format!("{theme:?}"), egui::FontId::new(14.0, semibold()), tp.text);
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
        section_title(ui, "Accent color");
        widgets::color_picker(ui, &p, &mut c.settings.accent_color, &ACCENT_COLORS);
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 180.0).max(160.0));
                ui.label(RichText::new("Animations & transitions").size(15.0).family(semibold()));
                muted(ui, &p, "Fades, curtains and twinkling stars. Turn off for the snappiest, calmest experience.");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::toggle(ui, &p, &mut c.settings.animations_enabled);
                if widgets::secondary_button(ui, &p, "Preview").clicked() {
                    let scene = c.active_scene().clone();
                    c.sync_settings();
                    c.preview(&scene);
                }
            });
        });
        ui.separator();
        ui.label(RichText::new("Transition speed").size(15.0).family(semibold()));
        muted(ui, &p, "How long the veil takes to appear. The panic veil is always instant.");
        ui.add_enabled_ui(c.settings.animations_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Quick").color(p.muted));
                widgets::slider(ui, &p, egui::Slider::new(&mut c.settings.transition_milliseconds, 120..=700).show_value(false));
                ui.label(RichText::new("Graceful").color(p.muted));
            });
        });
    });
}

// ------------------------------------------------------------------------------------ activity

pub fn activity(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    ui.horizontal(|ui| {
        ui.vertical(|ui| page_header(ui, &p, "Activity", "Your recent privacy sessions. This list never leaves this PC."));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::secondary_button(ui, &p, "Clear history").clicked() && !c.activity.is_empty() {
                d.dialog = Some(Dialog::confirm("Clear activity history?", "All recorded sessions will be permanently removed from this PC.", "Clear", true, DialogAction::ClearActivity));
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
            (todays.len().to_string(), "Veils today"),
            (widgets::format_duration(time_today), "Time veiled today"),
            (panics.to_string(), "Panic veils (7 days)"),
        ]) {
            card(col, &p, |ui| {
                ui.label(RichText::new(value).size(28.0).family(semibold()).color(p.accent));
                ui.label(RichText::new(label).color(p.muted));
            });
        }
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, "Keep an activity history", "Records when the veil was shown and lifted — never what was on your screen.", &mut c.settings.activity_log_enabled);
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        if c.activity.is_empty() {
            muted(ui, &p, "No sessions yet. Veil your screen and it will show up here.");
            return;
        }
        const SHOWN: usize = 150;
        for (i, entry) in c.activity.iter().take(SHOWN).enumerate() {
            if i > 0 {
                ui.separator();
            }
            let start = entry.started_at.with_timezone(&Local);
            let range = match entry.ended_at {
                Some(end) => format!("{} – {}", start.format("%a %d %b, %H:%M"), end.with_timezone(&Local).format("%H:%M")),
                None => format!("{} – now", start.format("%a %d %b, %H:%M")),
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 120.0).max(160.0));
                    ui.label(RichText::new(&entry.scene_name).family(semibold()));
                    ui.label(RichText::new(format!("{range} · {}", entry.trigger.label())).size(12.5).color(p.muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = if entry.is_active() { "Active".to_string() } else { widgets::format_duration(entry.duration()) };
                    ui.label(RichText::new(text).color(if entry.is_active() { p.accent } else { p.text }));
                });
            });
        }
        if c.activity.len() > SHOWN {
            muted(ui, &p, &format!("…and {} older sessions.", c.activity.len() - SHOWN));
        }
    });
}

// ------------------------------------------------------------------------------------- general

pub fn general(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    page_header(ui, &p, "General", "Startup, tray and your data.");
    card(ui, &p, |ui| {
        setting_toggle(ui, &p, "Start with Windows", "ScreenVeil starts quietly in the tray when you sign in, so your shortcut is always ready.", &mut c.settings.start_with_windows);
        ui.separator();
        setting_toggle(ui, &p, "Keep running in the tray when I close this window", "Turn off to exit ScreenVeil completely when the dashboard is closed.", &mut c.settings.close_to_tray);
        ui.separator();
        // Turning this off needs the same PIN or password, or anyone could switch it off here.
        let mut ask = c.settings.ask_password_to_exit;
        setting_toggle(
            ui,
            &p,
            "Ask for my Windows PIN or password to close ScreenVeil",
            "Nobody else can quit ScreenVeil from the tray. Uses Windows Hello (PIN, fingerprint or face), or your Windows password if Hello isn't set up.",
            &mut ask,
        );
        if ask != c.settings.ask_password_to_exit {
            if ask {
                c.settings.ask_password_to_exit = true;
            } else {
                c.request_turn_off_exit_protection();
            }
        }
        ui.separator();
        setting_toggle(ui, &p, "Notifications", "Small reminders, e.g. when Auto-Veil turns on.", &mut c.settings.show_notifications);
    });
    ui.add_space(6.0);
    card(ui, &p, |ui| {
        section_title(ui, "Your data stays here");
        muted(ui, &p, "ScreenVeil works fully offline. No account, no tracking, no cloud. Your settings, scenes and history are saved only in this folder:");
        ui.label(RichText::new(c.store.root().display().to_string()).monospace());
        ui.horizontal(|ui| {
            if widgets::secondary_button(ui, &p, "Open folder").clicked() {
                crate::win::system::open_folder(c.store.root());
            }
            if widgets::secondary_button(ui, &p, "Replay welcome tour").clicked() {
                d.start_onboarding();
            }
            if widgets::danger_button(ui, &p, "Reset settings").clicked() {
                d.dialog = Some(Dialog::confirm(
                    "Reset all settings?",
                    "Shortcuts, theme, Auto-Veil and other preferences go back to their defaults. Your scenes and activity history are kept.",
                    "Reset",
                    true,
                    DialogAction::ResetSettings,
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
                muted(ui, &p, "Your screen. Your space. Your privacy.");
                ui.label(RichText::new(format!("Version {} · Windows 10 & 11", env!("CARGO_PKG_VERSION"))).size(12.5).color(p.muted));
            });
        });
    });
}
