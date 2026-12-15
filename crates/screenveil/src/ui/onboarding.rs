//! A short, friendly four-step welcome tour shown on first launch (and from General).

use eframe::egui::{self, Color32, RichText, Sense};
use screenveil_core::VeilTrigger;

use super::widgets::{self, key_caps, muted};
use super::{semibold, Dashboard};
use crate::controller::Controller;

const STEPS: usize = 4;

/// Draws the tour. Returns true when the user finished it.
pub fn show(d: &mut Dashboard, ctx: &egui::Context, c: &mut Controller) -> bool {
    let p = d.palette().clone();
    let mut finished = false;
    egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin::same(36))).show(ctx, |ui| {
        let step = d.onboarding_step.min(STEPS - 1);
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 64.0).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(560.0);
                widgets::logo(ui, &p, 56.0);
                ui.add_space(10.0);
                match step {
                    0 => {
                        ui.label(RichText::new("Welcome to ScreenVeil").size(30.0).family(semibold()));
                        ui.label(RichText::new("Your screen. Your space. Your privacy.").size(16.0).color(p.accent));
                        ui.add_space(10.0);
                        muted(ui, &p, "ScreenVeil is a little digital curtain. Whenever people are around — in a library, a café or a shared room — close it with one shortcut, and open it again just as fast. Your apps keep running underneath.");
                    }
                    1 => {
                        ui.label(RichText::new("One shortcut, anywhere").size(26.0).family(semibold()));
                        muted(ui, &p, "Press this combination in any app to veil every display. Press it again to come back. You can change it later in Shortcuts.");
                        ui.add_space(12.0);
                        key_caps(ui, &p, &c.settings.toggle_hotkey.map(|g| g.parts()).unwrap_or_else(|| vec!["Not set".into()]));
                        ui.add_space(12.0);
                        if widgets::primary_button(ui, &p, "Try it now").clicked() {
                            c.veil(VeilTrigger::Preview, None);
                        }
                        if let Some(g) = c.settings.toggle_hotkey {
                            muted(ui, &p, &format!("Then press {g} to unveil."));
                        }
                    }
                    2 => {
                        ui.label(RichText::new("Pick your privacy scene").size(26.0).family(semibold()));
                        muted(ui, &p, "This is what people will see. Create your own with pictures, colors and messages anytime.");
                        ui.add_space(10.0);
                        let scenes: Vec<_> = c.scenes.iter().take(6).cloned().collect();
                        let active = c.settings.active_scene_id;
                        for row in scenes.chunks(3) {
                            ui.horizontal(|ui| {
                                for scene in row {
                                    ui.vertical(|ui| {
                                        let (rect, response) = ui.allocate_exact_size(egui::vec2(168.0, 94.5), Sense::click());
                                        d.previews.paint(ui, scene, rect, &p);
                                        if scene.id == active {
                                            ui.painter().circle_filled(rect.right_top() + egui::vec2(-14.0, 14.0), 9.0, p.accent);
                                            ui.painter().text(rect.right_top() + egui::vec2(-14.0, 14.0), egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(11.0), Color32::WHITE);
                                        }
                                        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                            c.set_active_scene(scene.id);
                                        }
                                        ui.label(RichText::new(&scene.name).size(13.0));
                                    });
                                }
                            });
                        }
                    }
                    _ => {
                        ui.label(RichText::new("You're all set").size(26.0).family(semibold()));
                        muted(ui, &p, "In a hurry? The panic shortcut veils instantly, without any animation:");
                        key_caps(ui, &p, &c.settings.panic_hotkey.map(|g| g.parts()).unwrap_or_else(|| vec!["Not set".into()]));
                        ui.add_space(10.0);
                        widgets::card(ui, &p, |ui| {
                            ui.label(RichText::new("Our privacy promise").family(semibold()));
                            muted(ui, &p, "ScreenVeil works fully offline. No account, no tracking, no cloud. It never records your screen.");
                        });
                        ui.add_space(6.0);
                        widgets::card(ui, &p, |ui| {
                            widgets::setting_toggle(ui, &p, "Start with Windows", "Your shortcut is always ready.", &mut c.settings.start_with_windows);
                            ui.separator();
                            widgets::setting_toggle(ui, &p, "Keep running in the tray", "Closing the window won't stop ScreenVeil.", &mut c.settings.close_to_tray);
                        });
                    }
                }
            });
        });

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.horizontal(|ui| {
                let full = ui.available_width();
                ui.add_space(4.0);
                if step > 0 {
                    if widgets::secondary_button(ui, &p, "Back").clicked() {
                        d.onboarding_step = step - 1;
                    }
                } else {
                    ui.add_space(70.0);
                }
                // Progress dots.
                let dots_w = 22.0 + 8.0 * (STEPS as f32 - 1.0) + 8.0 * (STEPS as f32 - 1.0);
                ui.add_space(((full - dots_w) / 2.0 - 120.0).max(8.0));
                let (rect, _) = ui.allocate_exact_size(egui::vec2(dots_w, 10.0), Sense::hover());
                let mut x = rect.left();
                for i in 0..STEPS {
                    let w = if i == step { 22.0 } else { 8.0 };
                    let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, 8.0));
                    ui.painter().rect_filled(r, egui::CornerRadius::same(4), if i == step { p.accent } else { p.toggle_off });
                    x += w + 8.0;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let last = step == STEPS - 1;
                    if widgets::primary_button(ui, &p, if last { "Start using ScreenVeil" } else { "Next" }).clicked() {
                        if last {
                            finished = true;
                        } else {
                            d.onboarding_step = step + 1;
                        }
                    }
                });
            });
        });
    });
    finished
}
