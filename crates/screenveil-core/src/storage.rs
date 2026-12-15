//! Everything ScreenVeil remembers lives in one local folder (by default `%APPDATA%\ScreenVeil`).
//! Nothing is uploaded anywhere.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use uuid::Uuid;

use crate::models::{ActivityEntry, AppSettings, PrivacyScene};

pub const MAX_ACTIVITY_ENTRIES: usize = 500;

#[derive(Debug, Clone)]
pub struct AppDataStore {
    root: PathBuf,
}

impl AppDataStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `%APPDATA%\ScreenVeil`, or `SCREENVEIL_DATA_DIR` when set (useful for testing).
    pub fn default_root() -> PathBuf {
        if let Some(dir) = std::env::var_os("SCREENVEIL_DATA_DIR").filter(|d| !d.is_empty()) {
            return PathBuf::from(dir);
        }
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("ScreenVeil")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn scenes_path(&self) -> PathBuf {
        self.root.join("scenes.json")
    }

    pub fn activity_path(&self) -> PathBuf {
        self.root.join("activity.json")
    }

    pub fn images_dir(&self) -> PathBuf {
        self.root.join("images")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn load_settings(&self) -> AppSettings {
        let mut settings: AppSettings = load_or_default(&self.settings_path(), AppSettings::default);
        settings.sanitize();
        settings
    }

    pub fn load_scenes(&self) -> Vec<PrivacyScene> {
        let mut scenes: Vec<PrivacyScene> = load_or_default(&self.scenes_path(), Vec::new);
        scenes.iter_mut().for_each(PrivacyScene::sanitize);
        scenes
    }

    pub fn load_activity(&self) -> Vec<ActivityEntry> {
        let mut entries: Vec<ActivityEntry> = load_or_default(&self.activity_path(), Vec::new);
        // A session that never ended means the app was closed unexpectedly; close it off.
        for entry in entries.iter_mut().filter(|e| e.ended_at.is_none()) {
            entry.ended_at = Some(entry.started_at);
        }
        entries.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        entries.truncate(MAX_ACTIVITY_ENTRIES);
        entries
    }

    pub fn save_settings(&self, settings: &AppSettings) -> io::Result<()> {
        save(&self.settings_path(), settings)
    }

    pub fn save_scenes(&self, scenes: &[PrivacyScene]) -> io::Result<()> {
        save(&self.scenes_path(), &scenes)
    }

    pub fn save_activity(&self, entries: &[ActivityEntry]) -> io::Result<()> {
        save(&self.activity_path(), &entries[..entries.len().min(MAX_ACTIVITY_ENTRIES)])
    }

    /// Copies a picture into ScreenVeil's own folder so scenes keep working if the original moves.
    pub fn import_image(&self, source: &Path) -> io::Result<PathBuf> {
        let dir = self.images_dir();
        fs::create_dir_all(&dir)?;
        let extension = source.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let destination = dir.join(format!("{}{}", Uuid::new_v4().simple(), extension));
        fs::copy(source, &destination)?;
        Ok(destination)
    }

    /// True when `path` is a picture that ScreenVeil imported itself.
    pub fn is_managed_image(&self, path: Option<&str>) -> bool {
        let Some(path) = path.filter(|p| !p.trim().is_empty()) else {
            return false;
        };
        let full = absolute(Path::new(path));
        let images = absolute(&self.images_dir());
        let (full, images) = (full.to_string_lossy().to_lowercase(), images.to_string_lossy().to_lowercase());
        let images = format!("{}{}", images.trim_end_matches(['\\', '/']), std::path::MAIN_SEPARATOR);
        full.starts_with(&images)
    }
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Loads `path`. A missing file returns the fallback; a corrupt file is renamed to `*.corrupt-*`
/// (so nothing is silently lost) and the fallback is returned.
pub fn load_or_default<T: DeserializeOwned>(path: &Path, fallback: impl FnOnce() -> T) -> T {
    let text = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return fallback(),
    };
    // Files written by the original app may start with a UTF-8 byte order mark.
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
    match serde_json::from_slice::<Option<T>>(text) {
        Ok(Some(value)) => value,
        Ok(None) => fallback(),
        Err(_) => {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let backup = PathBuf::from(format!("{}.corrupt-{stamp}", path.display()));
            // If this fails, leave the file in place; it is overwritten on the next save.
            let _ = fs::rename(path, &backup);
            fallback()
        }
    }
}

/// Writes to a temporary file first, then swaps it in, so a crash never leaves half a file.
pub fn save<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    let temp = PathBuf::from(format!("{}.tmp", path.display()));
    fs::write(&temp, json)?;
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;
    use crate::scenes::defaults;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("screenveil-tests-{}", Uuid::new_v4().simple()));
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_files_load_defaults() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        assert_eq!(store.load_settings().toggle_hotkey, Some(AppSettings::DEFAULT_TOGGLE_HOTKEY));
        assert!(store.load_scenes().is_empty());
        assert!(store.load_activity().is_empty());
    }

    #[test]
    fn settings_round_trip() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        let settings = AppSettings {
            theme: AppTheme::Midnight,
            accent_color: "#B79CF2".into(),
            idle_minutes: 12,
            auto_veil_on_idle: true,
            toggle_hotkey: Some(HotkeyGesture::new(HotkeyModifiers::WINDOWS | HotkeyModifiers::SHIFT, 'P' as u32)),
            unveil_hotkey: None,
            onboarding_completed: true,
            ..Default::default()
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings(), settings);
        assert!(!PathBuf::from(format!("{}.tmp", store.settings_path().display())).exists());
    }

    #[test]
    fn scenes_round_trip() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        let mut scenes = defaults::create();
        scenes[0].message = "Custom message ✨".into();
        store.save_scenes(&scenes).unwrap();
        assert_eq!(store.load_scenes(), scenes);
        // Kept human-readable, not \u-escaped.
        assert!(fs::read_to_string(store.scenes_path()).unwrap().contains("✨"));
    }

    #[test]
    fn corrupt_files_are_backed_up_and_replaced_by_defaults() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(store.settings_path(), "{ this is not json").unwrap();
        assert_eq!(store.load_settings().toggle_hotkey, Some(AppSettings::DEFAULT_TOGGLE_HOTKEY));
        assert!(!store.settings_path().exists());
        let backups = fs::read_dir(&dir.0)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("settings.json.corrupt-"))
            .count();
        assert_eq!(backups, 1);
    }

    #[test]
    fn reads_files_with_a_byte_order_mark() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(store.settings_path(), "\u{FEFF}{\"Theme\":\"Cream\"}").unwrap();
        assert_eq!(store.load_settings().theme, AppTheme::Cream);
    }

    #[test]
    fn unfinished_sessions_are_closed_on_load() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        let entry = ActivityEntry::start("Midnight", VeilTrigger::Panic);
        store.save_activity(&[entry.clone()]).unwrap();
        let loaded = store.load_activity();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].ended_at, Some(entry.started_at));
        assert!(!loaded[0].is_active());
        assert_eq!(loaded[0].trigger, VeilTrigger::Panic);
    }

    #[test]
    fn activity_is_capped_and_newest_first() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        let now = now();
        let mut entries: Vec<ActivityEntry> = (0..MAX_ACTIVITY_ENTRIES as i64 + 50)
            .map(|i| {
                let started = now - chrono::Duration::minutes(i);
                ActivityEntry { started_at: started, ended_at: Some(started + chrono::Duration::seconds(30)), ..ActivityEntry::start("", VeilTrigger::Shortcut) }
            })
            .collect();
        entries.reverse(); // oldest first on disk
        save(&store.activity_path(), &entries).unwrap();
        let loaded = store.load_activity();
        assert_eq!(loaded.len(), MAX_ACTIVITY_ENTRIES);
        assert_eq!(loaded[0].started_at, now);
    }

    #[test]
    fn imported_images_are_copied_into_the_data_folder() {
        let dir = TempDir::new();
        let store = AppDataStore::new(&dir.0);
        let source = std::env::temp_dir().join(format!("sv-{}.png", Uuid::new_v4().simple()));
        fs::write(&source, [1, 2, 3]).unwrap();
        let copy = store.import_image(&source).unwrap();
        fs::remove_file(&source).unwrap();
        assert!(copy.exists());
        assert!(store.is_managed_image(copy.to_str()));
        assert!(!store.is_managed_image(source.to_str()));
        assert!(!store.is_managed_image(None));
        assert_eq!(copy.extension().unwrap(), "png");
    }
}
