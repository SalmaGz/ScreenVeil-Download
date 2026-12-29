//! Built-in scenes and the rules that keep the scene library and settings consistent.
//!
//! ScreenVeil offers two looks: a blur of the screen and the laptop's own wallpaper.

use std::collections::HashSet;

use uuid::Uuid;

use crate::models::{AppSettings, PrivacyScene};

/// The scenes every ScreenVeil installation has.
pub mod defaults {
    use uuid::{uuid, Uuid};

    use crate::i18n::{tr, Key, Language};
    use crate::models::*;

    pub const FROSTED_GLASS_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0005");
    pub const DESKTOP_DISGUISE_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0007");

    // Scenes from earlier versions (decorative looks that are no longer offered). Kept so old
    // settings files can be recognised and migrated.
    pub const CLOUDY_DAY_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0001");
    pub const MIDNIGHT_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0002");
    pub const STUDY_MODE_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0003");
    pub const DO_NOT_DISTURB_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0004");
    pub const WORKSPACE_ID: Uuid = uuid!("6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0006");

    pub fn message_suggestions(lang: Language) -> [&'static str; 5] {
        [Key::message_break, Key::message_focus, Key::message_nothing, Key::message_brb, Key::message_dnd].map(|key| tr(lang, key))
    }

    fn s(text: &str) -> String {
        text.to_string()
    }

    pub fn create() -> Vec<PrivacyScene> {
        vec![
            PrivacyScene {
                id: FROSTED_GLASS_ID,
                name: s("Frosted Glass"),
                style: SceneStyle::Blur,
                blur_level: BlurLevel::Strong,
                primary_color: s("#F6EEFF"),
                secondary_color: s("#FBE4EF"),
                tint_opacity: 0.35,
                text_color: s("#4A3B73"),
                transition: SceneTransition::Fade,
                is_built_in: true,
                ..Default::default()
            },
            PrivacyScene {
                id: DESKTOP_DISGUISE_ID,
                name: s("Laptop Wallpaper"),
                style: SceneStyle::Desktop,
                primary_color: s("#2D5DA8"),
                secondary_color: s("#7FB0E8"),
                text_color: s("#FFFFFF"),
                transition: SceneTransition::Instant,
                is_built_in: true,
                ..Default::default()
            },
        ]
    }
}

/// Keeps the library to the supported looks, makes sure both built-in scenes exist, that
/// identifiers are unique, and that the active and panic scenes point at scenes that exist.
pub fn normalize(settings: &mut AppSettings, scenes: &mut Vec<PrivacyScene>) {
    // Scenes using looks that are no longer offered (gradients, pictures, decorations) are dropped.
    scenes.retain(|s| s.style.is_supported());
    restore_missing_defaults(scenes);

    let mut seen = HashSet::new();
    for scene in scenes.iter_mut() {
        if scene.id.is_nil() || !seen.insert(scene.id) {
            scene.id = Uuid::new_v4();
            seen.insert(scene.id);
        }
        if scene.name.trim().is_empty() {
            scene.name = "Untitled scene".to_string();
        }
        scene.sanitize();
    }

    if !scenes.iter().any(|s| s.id == settings.active_scene_id) {
        settings.active_scene_id = defaults::FROSTED_GLASS_ID;
    }
    if !scenes.iter().any(|s| s.id == settings.panic_scene_id) {
        // The wallpaper scene needs no screen snapshot, so it appears the fastest.
        settings.panic_scene_id = defaults::DESKTOP_DISGUISE_ID;
    }
}

/// The scene after `current`, wrapping around.
pub fn next(scenes: &[PrivacyScene], current: Uuid) -> Option<&PrivacyScene> {
    if scenes.is_empty() {
        return None;
    }
    let index = scenes.iter().position(|s| s.id == current).map(|i| i as isize).unwrap_or(-1);
    scenes.get(((index + 1) as usize) % scenes.len())
}

/// Adds back any built-in scenes that are missing. Returns how many were restored.
pub fn restore_missing_defaults(scenes: &mut Vec<PrivacyScene>) -> usize {
    let mut restored = 0;
    for (position, scene) in defaults::create().into_iter().enumerate() {
        if !scenes.iter().any(|s| s.id == scene.id) {
            scenes.insert(position.min(scenes.len()), scene);
            restored += 1;
        }
    }
    restored
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;

    #[test]
    fn default_scenes_have_unique_stable_ids() {
        let a = defaults::create();
        let b = defaults::create();
        let ids: HashSet<_> = a.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), a.len());
        assert_eq!(a.iter().map(|s| s.id).collect::<Vec<_>>(), b.iter().map(|s| s.id).collect::<Vec<_>>());
        assert!(a.iter().all(|s| s.is_built_in));
    }

    #[test]
    fn only_blur_and_laptop_wallpaper_are_offered() {
        let scenes = defaults::create();
        let styles: Vec<_> = scenes.iter().map(|s| s.style).collect();
        assert_eq!(styles, vec![SceneStyle::Blur, SceneStyle::Desktop]);
        assert!(scenes.iter().all(|s| s.decoration == SceneDecoration::None));
        assert_eq!(SceneStyle::ALL.to_vec(), styles);
    }

    #[test]
    fn default_settings_point_at_default_scenes() {
        let settings = AppSettings::default();
        let scenes = defaults::create();
        assert!(scenes.iter().any(|s| s.id == settings.active_scene_id));
        assert!(scenes.iter().any(|s| s.id == settings.panic_scene_id));
    }

    #[test]
    fn normalize_fills_an_empty_library() {
        let mut settings = AppSettings::default();
        let mut scenes = Vec::new();
        normalize(&mut settings, &mut scenes);
        assert_eq!(scenes.len(), 2);
    }

    #[test]
    fn normalize_drops_retired_looks_and_repairs_references() {
        // A library written by an older version: decorative scenes, the active one among them.
        let mut settings = AppSettings { active_scene_id: defaults::CLOUDY_DAY_ID, panic_scene_id: defaults::DO_NOT_DISTURB_ID, ..Default::default() };
        let mut scenes = vec![
            PrivacyScene { id: defaults::CLOUDY_DAY_ID, name: "Cloudy Day".into(), style: SceneStyle::Gradient, ..Default::default() },
            PrivacyScene { id: defaults::DO_NOT_DISTURB_ID, name: "Do Not Disturb".into(), style: SceneStyle::Solid, ..Default::default() },
            PrivacyScene { name: "My picture".into(), style: SceneStyle::Image, ..Default::default() },
            PrivacyScene { name: "Soft blur".into(), style: SceneStyle::Blur, blur_level: BlurLevel::Slight, ..Default::default() },
        ];
        normalize(&mut settings, &mut scenes);
        assert!(scenes.iter().all(|s| s.style.is_supported()));
        assert!(scenes.iter().any(|s| s.name == "Soft blur"), "the user's own blur scene is kept");
        assert!(scenes.iter().any(|s| s.id == defaults::FROSTED_GLASS_ID));
        assert!(scenes.iter().any(|s| s.id == defaults::DESKTOP_DISGUISE_ID));
        assert_eq!(settings.active_scene_id, defaults::FROSTED_GLASS_ID);
        assert_eq!(settings.panic_scene_id, defaults::DESKTOP_DISGUISE_ID);
    }

    #[test]
    fn normalize_repairs_duplicate_ids_and_blank_names() {
        let mut settings = AppSettings::default();
        let shared = Uuid::new_v4();
        let mut scenes = vec![
            PrivacyScene { id: shared, name: "A".into(), ..Default::default() },
            PrivacyScene { id: shared, name: "  ".into(), ..Default::default() },
            PrivacyScene { id: Uuid::nil(), name: "C".into(), ..Default::default() },
        ];
        normalize(&mut settings, &mut scenes);
        let ids: HashSet<_> = scenes.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), scenes.len());
        assert!(!ids.contains(&Uuid::nil()));
        assert!(scenes.iter().any(|s| s.name == "Untitled scene"));
    }

    #[test]
    fn next_wraps_around() {
        let scenes = defaults::create();
        assert_eq!(next(&scenes, scenes[0].id).unwrap().id, scenes[1].id);
        assert_eq!(next(&scenes, scenes.last().unwrap().id).unwrap().id, scenes[0].id);
        assert_eq!(next(&scenes, Uuid::new_v4()).unwrap().id, scenes[0].id);
        assert!(next(&[], Uuid::new_v4()).is_none());
    }

    #[test]
    fn restore_adds_back_only_missing_defaults() {
        let mut scenes = vec![PrivacyScene { name: "Mine".into(), ..Default::default() }];
        assert_eq!(restore_missing_defaults(&mut scenes), 2);
        assert_eq!(restore_missing_defaults(&mut scenes), 0);
        assert_eq!(scenes.len(), 3);
        assert_eq!(scenes[0].id, defaults::FROSTED_GLASS_ID, "built-ins come first");
    }
}
