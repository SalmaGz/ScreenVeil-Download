//! Create or edit a privacy scene with a live preview. Edits apply to a draft until saved.
//!
//! Two looks are offered: a blur of the screen, or the laptop's own wallpaper.

use eframe::egui::{self, RichText, Sense};
use screenveil_core::i18n::{scene_name, tr, Key};
use screenveil_core::scenes::defaults::message_suggestions;
use screenveil_core::*;

use super::widgets::{self, card, muted, section_title};
use super::{semibold, Dashboard};
use crate::controller::Controller;

const SWATCHES: [&str; 21] = [
    "#FFFFFF", "#FFF8EE", "#FDE2EC", "#F9D5E5", "#F4B6D2", "#E58FB8", "#F3ECFF", "#CDB4F6", "#B79CF2", "#9D7FE0", "#D6E6FB", "#BDE0FE", "#C9F0DD", "#FFE5B4",
    "#E9E4DC", "#5B4B8A", "#3E2C6B", "#2A1F45", "#1B1433", "#3A3A3A", "#000000",
];

pub struct Editor {
    original: Option<PrivacyScene>,
    template: PrivacyScene,
    pub draft: PrivacyScene,
}

impl Editor {
    pub fn new(original: Option<PrivacyScene>, lang: Language) -> Self {
        let draft = original.clone().unwrap_or_else(|| PrivacyScene {
            name: tr(lang, Key::scene_my_name).into(),
            style: SceneStyle::Blur,
            blur_level: BlurLevel::Strong,
            primary_color: "#F6EEFF".into(),
            tint_opacity: 0.35,
            message: tr(lang, Key::message_brb).into(),
            text_color: "#4A3B73".into(),
            ..Default::default()
        });
        Self { template: draft.clone(), original, draft }
    }

    pub fn is_dirty(&self, _c: &Controller) -> bool {
        self.draft != self.template
    }

    /// Leaves without saving: lifts a running preview of the draft.
    pub fn discard(self, c: &mut Controller) {
        self.stop_preview(c);
    }

    fn stop_preview(&self, c: &mut Controller) {
        if c.previewing && crate::overlay::scene().is_some_and(|s| s.id == self.draft.id) {
            c.unveil();
        }
    }

    fn save(mut self, c: &mut Controller) {
        self.stop_preview(c);
        let name = self.draft.name.trim();
        self.draft.name = if name.is_empty() { tr(c.lang(), Key::scene_my_name).to_string() } else { name.to_string() };
        if self.original.is_none() {
            self.draft.is_built_in = false;
            c.add_scene(self.draft.clone());
        } else {
            c.update_scene(&self.draft);
        }
    }
}

fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.label(RichText::new(label).family(semibold()));
    add(ui);
}

pub fn show(d: &mut Dashboard, ui: &mut egui::Ui, c: &mut Controller) {
    let p = d.palette().clone();
    let lang = c.lang();
    let Some(editor) = d.editor.as_mut() else { return };
    let title = match &editor.original {
        Some(o) => i18n::trf(lang, Key::editor_title, &[("name", &scene_name(o, lang))]),
        None => tr(lang, Key::scene_new_name).to_string(),
    };
    let mut close = false;
    let mut save = false;

    ui.horizontal(|ui| {
        if widgets::link_button(ui, &p, tr(lang, Key::editor_back)).clicked() {
            close = true;
        }
        ui.label(RichText::new(title).size(26.0).family(semibold()));
    });
    ui.add_space(6.0);

    let total = ui.available_width();
    let form_w = (total * 0.52).max(340.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(form_w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("editor-form").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(form_w - 16.0);
                let s = &mut editor.draft;
                card(ui, &p, |ui| {
                    field(ui, tr(lang, Key::editor_name), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(f32::INFINITY).char_limit(60));
                    });
                    field(ui, tr(lang, Key::editor_look), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for style in SceneStyle::ALL {
                                ui.selectable_value(&mut s.style, style, style.label(lang));
                            }
                        });
                    });
                    match s.style {
                        SceneStyle::Desktop => {
                            muted(ui, &p, tr(lang, Key::editor_desktop_desc));
                        }
                        _ => {
                            field(ui, tr(lang, Key::editor_blur_strength), |ui| {
                                ui.horizontal(|ui| {
                                    for level in BlurLevel::ALL {
                                        ui.selectable_value(&mut s.blur_level, level, level.label(lang));
                                    }
                                });
                                muted(ui, &p, tr(lang, Key::editor_blur_desc));
                            });
                            field(ui, tr(lang, Key::editor_tint_color), |ui| {
                                widgets::color_picker(ui, &p, &mut s.primary_color, &SWATCHES);
                            });
                            field(ui, tr(lang, Key::editor_tint_strength), |ui| {
                                widgets::slider(ui, &p, egui::Slider::new(&mut s.tint_opacity, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
                            });
                        }
                    }
                });
                ui.add_space(6.0);

                card(ui, &p, |ui| {
                    section_title(ui, tr(lang, Key::editor_message_section));
                    field(ui, tr(lang, Key::editor_message_label), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut s.message).desired_width(f32::INFINITY).char_limit(120).hint_text(tr(lang, Key::editor_message_hint)));
                        ui.horizontal_wrapped(|ui| {
                            for suggestion in message_suggestions(lang) {
                                if ui.add(egui::Button::new(RichText::new(suggestion).size(12.5)).corner_radius(egui::CornerRadius::same(12))).clicked() {
                                    s.message = suggestion.to_string();
                                }
                            }
                        });
                    });
                    field(ui, tr(lang, Key::editor_second_line), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut s.sub_message).desired_width(f32::INFINITY).char_limit(160).hint_text(tr(lang, Key::editor_optional)));
                    });
                    field(ui, tr(lang, Key::editor_text_color), |ui| {
                        widgets::color_picker(ui, &p, &mut s.text_color, &SWATCHES);
                    });
                    ui.add_space(4.0);
                    widgets::setting_toggle(ui, &p, tr(lang, Key::editor_show_clock), "", &mut s.show_clock);
                });
                ui.add_space(6.0);
                card(ui, &p, |ui| {
                    section_title(ui, tr(lang, Key::editor_transition));
                    ui.horizontal_wrapped(|ui| {
                        for t in SceneTransition::ALL {
                            ui.selectable_value(&mut s.transition, t, t.label(lang));
                        }
                    });
                    muted(ui, &p, tr(lang, Key::editor_transition_desc));
                });
                ui.add_space(16.0);
            });
        });

        ui.add_space(12.0);
        ui.vertical(|ui| {
            let width = ui.available_width().min(560.0);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, width * 9.0 / 16.0), Sense::click());
            d.previews.paint(ui, &editor.draft, rect, &p);
            if response.on_hover_text(tr(lang, Key::editor_preview)).clicked() {
                c.preview(&editor.draft);
            }
            ui.label(RichText::new(tr(lang, Key::editor_live_preview)).size(12.5).color(p.muted));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, &p, tr(lang, Key::editor_save)).clicked() {
                    save = true;
                }
                if widgets::secondary_button(ui, &p, tr(lang, Key::editor_preview)).clicked() {
                    c.preview(&editor.draft);
                }
                if widgets::secondary_button(ui, &p, tr(lang, Key::dialog_cancel)).clicked() {
                    close = true;
                }
            });
        });
    });

    editor.draft.sanitize();
    if save {
        if let Some(editor) = d.editor.take() {
            editor.save(c);
        }
    } else if close {
        d.close_editor(c, None);
    }
}
