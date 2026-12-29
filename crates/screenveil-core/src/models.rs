//! Settings, scenes, shortcuts and activity. The JSON layout matches the files written by the
//! original C# version, so existing users keep their settings, scenes and history.

use std::fmt;

use chrono::{DateTime, FixedOffset, Local};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

use crate::i18n::{tr, trf, Key, Language, UiLanguage};
use crate::scenes::defaults;

// ------------------------------------------------------------------------------------------ enums

/// How a privacy scene paints the veil.
///
/// ScreenVeil offers two looks: a blur of the screen and the laptop's own wallpaper. The other
/// variants only exist so scene files written by older versions still load; such scenes are
/// removed when the library is normalized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SceneStyle {
    /// A blurred, frozen snapshot of the screen underneath.
    #[default]
    Blur,
    /// Legacy (no longer offered).
    Solid,
    /// Legacy (no longer offered).
    Gradient,
    /// Legacy (no longer offered).
    Image,
    /// The laptop's own Windows wallpaper with a calm, empty taskbar.
    Desktop,
}

impl SceneStyle {
    /// The looks offered in the dashboard.
    pub const ALL: [SceneStyle; 2] = [Self::Blur, Self::Desktop];

    pub fn is_supported(self) -> bool {
        Self::ALL.contains(&self)
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Blur => tr(lang, Key::scene_style_blur),
            Self::Solid => tr(lang, Key::scene_style_solid),
            Self::Gradient => tr(lang, Key::scene_style_gradient),
            Self::Image => tr(lang, Key::scene_style_image),
            Self::Desktop => tr(lang, Key::scene_style_desktop),
        }
    }
}

/// What a cover area shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum CoverLook {
    /// A soft blur of what is underneath (taken when the cover appears, kept only in memory).
    #[default]
    Blur,
    /// The matching part of the laptop's wallpaper.
    Wallpaper,
}

impl CoverLook {
    pub const ALL: [CoverLook; 2] = [Self::Blur, Self::Wallpaper];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Blur => tr(lang, Key::cover_look_blur),
            Self::Wallpaper => tr(lang, Key::cover_look_wallpaper),
        }
    }
}

/// A part of the screen that stays covered while the rest of the PC is used normally.
/// Coordinates are physical screen pixels (virtual desktop, so any monitor).
///
/// A cover exists only while it's on screen: it is never saved, so every new cover is a freshly
/// chosen area.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverArea {
    pub id: Uuid,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub look: CoverLook,
    /// The window this cover follows, if it isn't a fixed part of the screen.
    pub window: Option<isize>,
}

impl CoverArea {
    pub const MIN_SIZE: i32 = 24;

    pub fn new(x: i32, y: i32, width: i32, height: i32, look: CoverLook) -> Self {
        let mut area = Self { id: Uuid::new_v4(), x, y, width, height, look, window: None };
        area.sanitize();
        area
    }

    /// A cover that stays over a window. Always a blur: a piece of wallpaper moving over other windows
    /// would stand out.
    pub fn following(window: isize, x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { window: Some(window), ..Self::new(x, y, width, height, CoverLook::Blur) }
    }

    /// Keeps the area a usable size.
    pub fn sanitize(&mut self) {
        self.width = self.width.max(Self::MIN_SIZE);
        self.height = self.height.max(Self::MIN_SIZE);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BlurLevel {
    Slight,
    Medium,
    #[default]
    Strong,
    /// Practically opaque: only a faint hint of color remains.
    Complete,
}

impl BlurLevel {
    pub const ALL: [BlurLevel; 4] = [Self::Slight, Self::Medium, Self::Strong, Self::Complete];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Slight => tr(lang, Key::blur_slight),
            Self::Medium => tr(lang, Key::blur_medium),
            Self::Strong => tr(lang, Key::blur_strong),
            Self::Complete => tr(lang, Key::blur_complete),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SceneDecoration {
    #[default]
    None,
    Clouds,
    Stars,
    Sparkles,
    Notebook,
    Document,
}

impl SceneDecoration {
    pub const ALL: [SceneDecoration; 6] = [Self::None, Self::Clouds, Self::Stars, Self::Sparkles, Self::Notebook, Self::Document];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::None => tr(lang, Key::decoration_none),
            Self::Clouds => tr(lang, Key::decoration_clouds),
            Self::Stars => tr(lang, Key::decoration_stars),
            Self::Sparkles => tr(lang, Key::decoration_sparkles),
            Self::Notebook => tr(lang, Key::decoration_notebook),
            Self::Document => tr(lang, Key::decoration_document),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SceneTransition {
    Instant,
    #[default]
    Fade,
    Curtain,
    Bloom,
}

impl SceneTransition {
    pub const ALL: [SceneTransition; 4] = [Self::Instant, Self::Fade, Self::Curtain, Self::Bloom];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Instant => tr(lang, Key::transition_instant),
            Self::Fade => tr(lang, Key::transition_fade),
            Self::Curtain => tr(lang, Key::transition_curtain),
            Self::Bloom => tr(lang, Key::transition_bloom),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ImageFit {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
}

impl ImageFit {
    pub const ALL: [ImageFit; 4] = [Self::Fill, Self::Fit, Self::Stretch, Self::Center];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    Blush,
    Lavender,
    Cream,
    Midnight,
    /// Near-black and neutral, with no pastel tint.
    Black,
    /// Pure white and neutral, with no pastel tint.
    White,
}

impl AppTheme {
    pub const ALL: [AppTheme; 6] = [Self::Blush, Self::Lavender, Self::Cream, Self::Midnight, Self::Black, Self::White];

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Midnight | Self::Black)
    }

    /// The neutral themes come with their own accent color (pastel pink would look out of place).
    pub fn suggested_accent(self) -> Option<&'static str> {
        match self {
            Self::Black => Some(Self::BLACK_ACCENT),
            Self::White => Some(Self::WHITE_ACCENT),
            _ => None,
        }
    }

    pub const BLACK_ACCENT: &'static str = "#4F8CFF";
    pub const WHITE_ACCENT: &'static str = "#2F3542";

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Blush => tr(lang, Key::theme_blush),
            Self::Lavender => tr(lang, Key::theme_lavender),
            Self::Cream => tr(lang, Key::theme_cream),
            Self::Midnight => tr(lang, Key::theme_midnight),
            Self::Black => tr(lang, Key::theme_black),
            Self::White => tr(lang, Key::theme_white),
        }
    }
}

/// What caused a veil to appear. Recorded (locally) in the activity history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum VeilTrigger {
    #[default]
    Shortcut,
    Dashboard,
    Tray,
    Panic,
    WindowsLock,
    Idle,
    Startup,
    /// The displays changed while part of the screen was covered.
    DisplayChange,
    Preview,
}

impl VeilTrigger {
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Shortcut => tr(lang, Key::trigger_shortcut),
            Self::Dashboard => tr(lang, Key::trigger_dashboard),
            Self::Tray => tr(lang, Key::trigger_tray),
            Self::Panic => tr(lang, Key::trigger_panic),
            Self::WindowsLock => tr(lang, Key::trigger_windows_lock),
            Self::Idle => tr(lang, Key::trigger_idle),
            Self::Startup => tr(lang, Key::trigger_startup),
            Self::DisplayChange => tr(lang, Key::trigger_display_change),
            Self::Preview => tr(lang, Key::trigger_preview),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HotkeyAction {
    Toggle = 1,
    Panic = 2,
    NextScene = 3,
    Unveil = 4,
    Covers = 5,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 5] = [Self::Toggle, Self::Panic, Self::NextScene, Self::Unveil, Self::Covers];

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|a| *a as i32 == id)
    }

    pub fn name(self, lang: Language) -> &'static str {
        match self {
            Self::Toggle => tr(lang, Key::hotkey_toggle_name),
            Self::Panic => tr(lang, Key::hotkey_panic_name),
            Self::NextScene => tr(lang, Key::hotkey_next_name),
            Self::Unveil => tr(lang, Key::hotkey_unveil_name),
            Self::Covers => tr(lang, Key::hotkey_covers_name),
        }
    }

    /// Short description used inside sentences ("your veil shortcut").
    pub fn noun(self, lang: Language) -> &'static str {
        match self {
            Self::Toggle => tr(lang, Key::hotkey_toggle_noun),
            Self::Panic => tr(lang, Key::hotkey_panic_noun),
            Self::NextScene => tr(lang, Key::hotkey_next_noun),
            Self::Unveil => tr(lang, Key::hotkey_unveil_noun),
            Self::Covers => tr(lang, Key::hotkey_covers_noun),
        }
    }
}

// ------------------------------------------------------------------------------------ virtual keys

/// Names for the Win32 virtual-key codes that ScreenVeil accepts in shortcuts.
pub mod virtual_keys {
    const MODIFIERS: [u32; 11] = [0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];

    pub fn name(vk: u32) -> Option<String> {
        let s = match vk {
            0x41..=0x5A | 0x30..=0x39 => return Some(char::from_u32(vk)?.to_string()),
            0x70..=0x87 => return Some(format!("F{}", vk - 0x6F)),
            0x60..=0x69 => return Some(format!("Num{}", vk - 0x60)),
            0x20 => "Space",
            0x0D => "Enter",
            0x08 => "Backspace",
            0x09 => "Tab",
            0x1B => "Esc",
            0x2D => "Insert",
            0x2E => "Delete",
            0x24 => "Home",
            0x23 => "End",
            0x21 => "PageUp",
            0x22 => "PageDown",
            0x25 => "Left",
            0x26 => "Up",
            0x27 => "Right",
            0x28 => "Down",
            0x13 => "Pause",
            0x91 => "ScrollLock",
            0x2C => "PrintScreen",
            0x6A => "NumMultiply",
            0x6B => "NumAdd",
            0x6D => "NumSubtract",
            0x6E => "NumDecimal",
            0x6F => "NumDivide",
            0xBA => ";",
            0xBB => "=",
            0xBC => ",",
            0xBD => "-",
            0xBE => ".",
            0xBF => "/",
            0xC0 => "`",
            0xDB => "[",
            0xDC => "\\",
            0xDD => "]",
            0xDE => "'",
            0xE2 => "OEM102",
            _ => return None,
        };
        Some(s.to_string())
    }

    pub fn display_name(vk: u32) -> String {
        name(vk).unwrap_or_else(|| format!("Key {vk}"))
    }

    pub fn is_known(vk: u32) -> bool {
        name(vk).is_some()
    }

    pub fn is_modifier(vk: u32) -> bool {
        MODIFIERS.contains(&vk)
    }

    /// Which modifier a modifier key stands for (left, right and generic codes alike).
    pub fn modifier_flag(vk: u32) -> super::HotkeyModifiers {
        use super::HotkeyModifiers as M;
        match vk {
            0x11 | 0xA2 | 0xA3 => M::CONTROL,
            0x12 | 0xA4 | 0xA5 => M::ALT,
            0x10 | 0xA0 | 0xA1 => M::SHIFT,
            0x5B | 0x5C => M::WINDOWS,
            _ => M::NONE,
        }
    }

    /// Tracks which modifiers are held from the key events themselves. Needed when a keyboard hook
    /// swallows the modifier presses: Windows then never marks them as down, so asking Windows
    /// (`GetAsyncKeyState`) would report no modifiers at all.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct ModifierTracker {
        held: super::HotkeyModifiers,
    }

    impl ModifierTracker {
        pub const fn new() -> Self {
            Self { held: super::HotkeyModifiers::NONE }
        }

        /// Records a modifier going down or up. Other keys are ignored.
        pub fn key(&mut self, vk: u32, down: bool) {
            let flag = modifier_flag(vk);
            if down {
                self.held |= flag;
            } else {
                self.held = super::HotkeyModifiers(self.held.0 & !flag.0);
            }
        }

        pub fn held(&self) -> super::HotkeyModifiers {
            self.held
        }
    }

    /// Keys that are safe to use without Ctrl/Alt/Win because they are rarely typed.
    pub fn is_standalone_allowed(vk: u32) -> bool {
        matches!(vk, 0x7C..=0x87 | 0x13 | 0x91)
    }

    pub fn parse(text: &str) -> Option<u32> {
        let text = text.trim();
        (0u32..=0xFF).find(|&vk| name(vk).is_some_and(|n| n.eq_ignore_ascii_case(text)))
    }
}

// ---------------------------------------------------------------------------------------- hotkeys

/// Modifier flags. Values intentionally match the Win32 `MOD_*` constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HotkeyModifiers(pub u32);

impl HotkeyModifiers {
    pub const NONE: Self = Self(0);
    pub const ALT: Self = Self(0x1);
    pub const CONTROL: Self = Self(0x2);
    pub const SHIFT: Self = Self(0x4);
    pub const WINDOWS: Self = Self(0x8);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0 && other.0 != 0
    }
}

impl std::ops::BitOr for HotkeyModifiers {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for HotkeyModifiers {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// A global keyboard shortcut such as "Ctrl + Alt + H".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotkeyGesture {
    pub modifiers: HotkeyModifiers,
    pub virtual_key: u32,
}

impl HotkeyGesture {
    pub const fn new(modifiers: HotkeyModifiers, virtual_key: u32) -> Self {
        Self { modifiers, virtual_key }
    }

    /// Individual key captions, in display order (e.g. `["Ctrl", "Alt", "H"]`).
    pub fn parts(&self) -> Vec<String> {
        let mut parts = modifier_parts(self.modifiers);
        parts.push(virtual_keys::display_name(self.virtual_key));
        parts
    }

    /// Returns a friendly error when the gesture would be unusable or would block normal typing.
    pub fn validation_error(&self) -> Option<Key> {
        if !virtual_keys::is_known(self.virtual_key) {
            return Some(Key::hotkey_err_unsupported);
        }
        if virtual_keys::is_modifier(self.virtual_key) {
            return Some(Key::hotkey_err_modifier);
        }
        let strong = self.modifiers.0 & (HotkeyModifiers::CONTROL.0 | HotkeyModifiers::ALT.0 | HotkeyModifiers::WINDOWS.0) != 0;
        if !strong && !virtual_keys::is_standalone_allowed(self.virtual_key) {
            return Some(Key::hotkey_err_weak);
        }
        None
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut modifiers = HotkeyModifiers::NONE;
        let mut key = None;
        let mut any = false;
        for raw in text.split('+').map(str::trim).filter(|s| !s.is_empty()) {
            any = true;
            match raw.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => modifiers |= HotkeyModifiers::CONTROL,
                "alt" => modifiers |= HotkeyModifiers::ALT,
                "shift" => modifiers |= HotkeyModifiers::SHIFT,
                "win" | "windows" | "meta" => modifiers |= HotkeyModifiers::WINDOWS,
                _ => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(virtual_keys::parse(raw)?);
                }
            }
        }
        if !any {
            return None;
        }
        Some(Self::new(modifiers, key?))
    }
}

/// Captions for the modifier keys alone (used while a shortcut is being recorded).
pub fn modifier_parts(modifiers: HotkeyModifiers) -> Vec<String> {
    let mut parts = Vec::with_capacity(5);
    if modifiers.contains(HotkeyModifiers::CONTROL) {
        parts.push("Ctrl".to_string());
    }
    if modifiers.contains(HotkeyModifiers::ALT) {
        parts.push("Alt".to_string());
    }
    if modifiers.contains(HotkeyModifiers::SHIFT) {
        parts.push("Shift".to_string());
    }
    if modifiers.contains(HotkeyModifiers::WINDOWS) {
        parts.push("Win".to_string());
    }
    parts
}

impl fmt::Display for HotkeyGesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.parts().join(" + "))
    }
}

impl Serialize for HotkeyGesture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

/// Reads an optional shortcut. Like the original app, text that isn't a valid shortcut becomes "not set"
/// instead of making the whole settings file unreadable.
fn lenient_hotkey<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<HotkeyGesture>, D::Error> {
    let text: Option<String> = Option::deserialize(deserializer)?;
    Ok(text.and_then(|t| HotkeyGesture::parse(&t)))
}

// --------------------------------------------------------------------------------------- settings

/// All user preferences. Stored locally as JSON; never sent anywhere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub schema_version: i32,
    pub active_scene_id: Uuid,
    pub panic_scene_id: Uuid,
    #[serde(deserialize_with = "lenient_hotkey")]
    pub toggle_hotkey: Option<HotkeyGesture>,
    #[serde(deserialize_with = "lenient_hotkey")]
    pub panic_hotkey: Option<HotkeyGesture>,
    #[serde(deserialize_with = "lenient_hotkey")]
    pub next_scene_hotkey: Option<HotkeyGesture>,
    /// Optional shortcut that only removes the veil (never shows it).
    #[serde(deserialize_with = "lenient_hotkey")]
    pub unveil_hotkey: Option<HotkeyGesture>,
    /// Covers a freshly chosen part of the screen, or removes the cover. The only way to remove one.
    #[serde(deserialize_with = "lenient_hotkey")]
    pub covers_hotkey: Option<HotkeyGesture>,
    /// How new covers look.
    pub cover_look: CoverLook,
    pub cover_all_monitors: bool,
    pub show_unveil_hint: bool,
    pub double_click_to_unveil: bool,
    pub hide_cursor_while_veiled: bool,
    pub auto_veil_on_lock: bool,
    pub auto_veil_on_idle: bool,
    pub idle_minutes: i32,
    /// Don't count time as "away" while a video (or a full-screen app or presentation) keeps the
    /// screen on: watching isn't stepping away.
    pub pause_auto_veil_during_video: bool,
    /// Veil immediately when ScreenVeil starts together with Windows.
    pub auto_veil_on_startup: bool,
    /// Exclude ScreenVeil's own windows (dashboard) from supported screen capture.
    pub hide_app_from_capture: bool,
    pub activity_log_enabled: bool,
    pub theme: AppTheme,
    pub accent_color: String,
    /// Interface language; missing in older files and then follows Windows.
    pub language: UiLanguage,
    pub animations_enabled: bool,
    pub transition_milliseconds: i32,
    pub start_with_windows: bool,
    pub close_to_tray: bool,
    /// Ask for the Windows PIN/password (Windows Hello) before ScreenVeil can be closed.
    pub ask_password_to_exit: bool,
    pub show_notifications: bool,
    pub onboarding_completed: bool,
    pub tray_tip_shown: bool,
}

impl AppSettings {
    pub const DEFAULT_TOGGLE_HOTKEY: HotkeyGesture = HotkeyGesture::new(HotkeyModifiers(0x2 | 0x1), 'H' as u32);
    // Ctrl+Alt+Space is avoided on purpose: popular launchers and assistants already claim it.
    pub const DEFAULT_PANIC_HOTKEY: HotkeyGesture = HotkeyGesture::new(HotkeyModifiers(0x2 | 0x1), 'P' as u32);
    pub const DEFAULT_NEXT_SCENE_HOTKEY: HotkeyGesture = HotkeyGesture::new(HotkeyModifiers(0x2 | 0x1), 'N' as u32);
    pub const DEFAULT_COVERS_HOTKEY: HotkeyGesture = HotkeyGesture::new(HotkeyModifiers(0x2 | 0x1), 'B' as u32);

    pub const IDLE_MINUTES_RANGE: std::ops::RangeInclusive<i32> = 1..=120;
    pub const TRANSITION_RANGE: std::ops::RangeInclusive<i32> = 100..=1000;

    /// Clamps values that may have been hand-edited into something sensible.
    pub fn sanitize(&mut self) {
        self.idle_minutes = self.idle_minutes.clamp(*Self::IDLE_MINUTES_RANGE.start(), *Self::IDLE_MINUTES_RANGE.end());
        self.transition_milliseconds =
            self.transition_milliseconds.clamp(*Self::TRANSITION_RANGE.start(), *Self::TRANSITION_RANGE.end());
    }

    pub fn hotkey(&self, action: HotkeyAction) -> Option<HotkeyGesture> {
        match action {
            HotkeyAction::Toggle => self.toggle_hotkey,
            HotkeyAction::Panic => self.panic_hotkey,
            HotkeyAction::NextScene => self.next_scene_hotkey,
            HotkeyAction::Unveil => self.unveil_hotkey,
            HotkeyAction::Covers => self.covers_hotkey,
        }
    }

    pub fn set_hotkey(&mut self, action: HotkeyAction, gesture: Option<HotkeyGesture>) {
        match action {
            HotkeyAction::Toggle => self.toggle_hotkey = gesture,
            HotkeyAction::Panic => self.panic_hotkey = gesture,
            HotkeyAction::NextScene => self.next_scene_hotkey = gesture,
            HotkeyAction::Unveil => self.unveil_hotkey = gesture,
            HotkeyAction::Covers => self.covers_hotkey = gesture,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            active_scene_id: defaults::FROSTED_GLASS_ID,
            panic_scene_id: defaults::DESKTOP_DISGUISE_ID,
            toggle_hotkey: Some(Self::DEFAULT_TOGGLE_HOTKEY),
            panic_hotkey: Some(Self::DEFAULT_PANIC_HOTKEY),
            next_scene_hotkey: Some(Self::DEFAULT_NEXT_SCENE_HOTKEY),
            unveil_hotkey: None,
            covers_hotkey: Some(Self::DEFAULT_COVERS_HOTKEY),
            cover_look: CoverLook::Blur,
            cover_all_monitors: true,
            show_unveil_hint: true,
            double_click_to_unveil: false,
            hide_cursor_while_veiled: false,
            auto_veil_on_lock: false,
            auto_veil_on_idle: false,
            idle_minutes: 5,
            pause_auto_veil_during_video: true,
            auto_veil_on_startup: false,
            hide_app_from_capture: false,
            activity_log_enabled: true,
            theme: AppTheme::Blush,
            accent_color: "#E58FB8".to_string(),
            language: UiLanguage::System,
            animations_enabled: true,
            transition_milliseconds: 280,
            start_with_windows: false,
            close_to_tray: true,
            ask_password_to_exit: true,
            show_notifications: true,
            onboarding_completed: false,
            tray_tip_shown: false,
        }
    }
}

/// How long the user counts as away for Auto-Veil: the time without keyboard or mouse input, but
/// never longer than the time since a video last kept the screen on (watching isn't being away).
pub fn time_away(since_last_input: std::time::Duration, since_screen_kept_on: Option<std::time::Duration>) -> std::time::Duration {
    match since_screen_kept_on {
        Some(since_video) => since_last_input.min(since_video),
        None => since_last_input,
    }
}

// ----------------------------------------------------------------------------------------- scenes

/// A saved look for the privacy veil.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PrivacyScene {
    pub id: Uuid,
    pub name: String,
    pub style: SceneStyle,
    pub blur_level: BlurLevel,
    /// Main color: the solid color, the gradient start, or the tint for blur/image scenes.
    pub primary_color: String,
    /// Gradient end color, also used as the accent color for decorations.
    pub secondary_color: String,
    pub gradient_angle: f64,
    /// How strongly the primary color tints blur and image scenes (0–1).
    pub tint_opacity: f64,
    pub image_path: Option<String>,
    pub image_fit: ImageFit,
    pub decoration: SceneDecoration,
    pub message: String,
    pub sub_message: String,
    pub text_color: String,
    pub show_clock: bool,
    pub transition: SceneTransition,
    pub is_built_in: bool,
}

impl Default for PrivacyScene {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "New scene".to_string(),
            style: SceneStyle::Blur,
            blur_level: BlurLevel::Strong,
            primary_color: "#FDE2EC".to_string(),
            secondary_color: "#D9CCF7".to_string(),
            gradient_angle: 135.0,
            tint_opacity: 0.25,
            image_path: None,
            image_fit: ImageFit::Fill,
            decoration: SceneDecoration::None,
            message: String::new(),
            sub_message: String::new(),
            text_color: "#5B4B8A".to_string(),
            show_clock: false,
            transition: SceneTransition::Fade,
            is_built_in: false,
        }
    }
}

impl PrivacyScene {
    /// Keeps angles in 0–360 and opacity in 0–1, replacing non-finite numbers.
    pub fn sanitize(&mut self) {
        self.gradient_angle = if self.gradient_angle.is_finite() { self.gradient_angle.rem_euclid(360.0) } else { 0.0 };
        self.tint_opacity = if self.tint_opacity.is_finite() { self.tint_opacity.clamp(0.0, 1.0) } else { 0.0 };
    }

    /// Short human-readable description, e.g. "Gradient · Clouds · Fade".
    pub fn summary(&self, lang: Language) -> String {
        let mut look = match self.style {
            SceneStyle::Blur => trf(lang, Key::summary_blur, &[("level", self.blur_level.label(lang))]),
            _ => self.style.label(lang).to_string(),
        };
        if self.decoration != SceneDecoration::None && self.style != SceneStyle::Desktop {
            look.push_str(" · ");
            look.push_str(self.decoration.label(lang));
        }
        format!("{look} · {}", self.transition.label(lang))
    }

    /// Copies every visual setting from `other`, keeping this scene's identity.
    pub fn copy_look_from(&mut self, other: &PrivacyScene) {
        let (id, built_in) = (self.id, self.is_built_in);
        *self = other.clone();
        self.id = id;
        self.is_built_in = built_in;
    }

    /// A new, user-owned scene based on this one.
    pub fn duplicate(&self, lang: Language) -> PrivacyScene {
        let name = trf(lang, Key::scene_copy_name, &[("name", &self.name)]);
        PrivacyScene { id: Uuid::new_v4(), is_built_in: false, name, ..self.clone() }
    }
}

// --------------------------------------------------------------------------------------- activity

/// One privacy session. Kept only on this PC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ActivityEntry {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub started_at: DateTime<FixedOffset>,
    #[serde(default)]
    pub ended_at: Option<DateTime<FixedOffset>>,
    #[serde(default)]
    pub scene_name: String,
    #[serde(default)]
    pub trigger: VeilTrigger,
}

impl ActivityEntry {
    pub fn start(scene_name: &str, trigger: VeilTrigger) -> Self {
        Self { id: Uuid::new_v4(), started_at: now(), ended_at: None, scene_name: scene_name.to_string(), trigger }
    }

    pub fn is_active(&self) -> bool {
        self.ended_at.is_none()
    }

    pub fn duration(&self) -> chrono::Duration {
        (self.ended_at.unwrap_or_else(now) - self.started_at).max(chrono::Duration::zero())
    }
}

/// The current local time with its UTC offset (what the activity history records).
pub fn now() -> DateTime<FixedOffset> {
    Local::now().fixed_offset()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watching_a_video_isnt_being_away() {
        use std::time::Duration as D;
        // No video: away for as long as there was no input.
        assert_eq!(time_away(D::from_secs(600), None), D::from_secs(600));
        // A video kept the screen on until 20 s ago: away for only 20 s.
        assert_eq!(time_away(D::from_secs(600), Some(D::from_secs(20))), D::from_secs(20));
        // Input more recent than the video still counts.
        assert_eq!(time_away(D::from_secs(5), Some(D::from_secs(20))), D::from_secs(5));
    }

    #[test]
    fn the_video_pause_is_on_by_default_and_for_older_settings() {
        assert!(AppSettings::default().pause_auto_veil_during_video);
        let older: AppSettings = serde_json::from_str(r#"{"AutoVeilOnIdle": true, "IdleMinutes": 5}"#).unwrap();
        assert!(older.pause_auto_veil_during_video);
    }

    fn g(m: HotkeyModifiers, vk: u32) -> HotkeyGesture {
        HotkeyGesture::new(m, vk)
    }

    #[test]
    fn neutral_themes_have_their_own_accent() {
        assert_eq!(AppTheme::ALL.len(), 6);
        assert!(AppTheme::Black.is_dark() && AppTheme::Midnight.is_dark());
        assert!(!AppTheme::White.is_dark() && !AppTheme::Blush.is_dark());
        assert_eq!(AppTheme::Black.suggested_accent(), Some(AppTheme::BLACK_ACCENT));
        assert_eq!(AppTheme::White.suggested_accent(), Some(AppTheme::WHITE_ACCENT));
        assert_eq!(AppTheme::Lavender.suggested_accent(), None);
        // The choice is saved by name, like the other themes.
        assert_eq!(serde_json::to_string(&AppTheme::Black).unwrap(), "\"Black\"");
        assert_eq!(serde_json::from_str::<AppTheme>("\"White\"").unwrap(), AppTheme::White);
    }

    #[test]
    fn recorder_tracks_modifiers_it_swallows() {
        use virtual_keys::ModifierTracker;
        let mut t = ModifierTracker::default();
        // Ctrl (left) and Alt (right) go down, as the recorder sees them before swallowing.
        t.key(0xA2, true);
        t.key(0xA5, true);
        assert_eq!(t.held(), HotkeyModifiers::CONTROL | HotkeyModifiers::ALT);
        t.key('K' as u32, true);
        assert_eq!(t.held(), HotkeyModifiers::CONTROL | HotkeyModifiers::ALT, "other keys don't change modifiers");
        t.key(0xA2, false);
        assert_eq!(t.held(), HotkeyModifiers::ALT);
        t.key(0x5B, true);
        t.key(0xA0, true);
        assert_eq!(t.held(), HotkeyModifiers::ALT | HotkeyModifiers::WINDOWS | HotkeyModifiers::SHIFT);
        t.key(0x12, false);
        t.key(0x5B, false);
        t.key(0x10, false);
        assert_eq!(t.held(), HotkeyModifiers::NONE);
    }

    #[test]
    fn parses_common_shortcuts() {
        let cases = [
            ("Ctrl+Alt+H", HotkeyModifiers::CONTROL | HotkeyModifiers::ALT, 'H' as u32),
            ("ctrl + alt + space", HotkeyModifiers::CONTROL | HotkeyModifiers::ALT, 0x20),
            ("Win+Shift+F9", HotkeyModifiers::WINDOWS | HotkeyModifiers::SHIFT, 0x78),
            ("Control+Num5", HotkeyModifiers::CONTROL, 0x65),
            ("F13", HotkeyModifiers::NONE, 0x7C),
        ];
        for (text, m, vk) in cases {
            assert_eq!(HotkeyGesture::parse(text), Some(g(m, vk)), "{text}");
        }
    }

    #[test]
    fn rejects_invalid_text() {
        for text in ["", "Ctrl+Alt", "Ctrl+A+B", "Ctrl+Banana", " + "] {
            assert_eq!(HotkeyGesture::parse(text), None, "{text}");
        }
    }

    #[test]
    fn formats_in_a_stable_order() {
        let gesture = g(HotkeyModifiers::SHIFT | HotkeyModifiers::WINDOWS | HotkeyModifiers::CONTROL | HotkeyModifiers::ALT, 'K' as u32);
        assert_eq!(gesture.to_string(), "Ctrl + Alt + Shift + Win + K");
    }

    #[test]
    fn round_trips_through_its_own_text() {
        for vk in (0u32..=0xFF).filter(|vk| virtual_keys::is_known(*vk)) {
            let gesture = g(HotkeyModifiers::CONTROL | HotkeyModifiers::ALT, vk);
            assert_eq!(HotkeyGesture::parse(&gesture.to_string()), Some(gesture), "vk {vk:#x}");
        }
    }

    #[test]
    fn requires_a_strong_modifier_for_letters() {
        assert!(g(HotkeyModifiers::NONE, 'H' as u32).validation_error().is_some());
        assert!(g(HotkeyModifiers::SHIFT, 'H' as u32).validation_error().is_some());
        assert!(g(HotkeyModifiers::CONTROL, 'H' as u32).validation_error().is_none());
    }

    #[test]
    fn allows_rarely_typed_keys_on_their_own() {
        assert!(g(HotkeyModifiers::NONE, 0x7C).validation_error().is_none());
        assert!(g(HotkeyModifiers::NONE, 0x13).validation_error().is_none());
    }

    #[test]
    fn rejects_modifier_only_gestures() {
        assert!(g(HotkeyModifiers::CONTROL, 0x11).validation_error().is_some());
    }

    #[test]
    fn serializes_as_readable_text() {
        let settings = AppSettings::default();
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"ToggleHotkey\":\"Ctrl + Alt + H\""), "{json}");
        assert!(json.contains("\"UnveilHotkey\":null"));
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, settings);
        assert!(json.contains("\"Language\":\"System\""), "{json}");
        assert_eq!(back.language, UiLanguage::System);
    }

    #[test]
    fn invalid_shortcut_text_becomes_not_set() {
        let s: AppSettings = serde_json::from_str(r#"{"ToggleHotkey":"Ctrl+Banana","Theme":"Midnight"}"#).unwrap();
        assert_eq!(s.toggle_hotkey, None);
        assert_eq!(s.theme, AppTheme::Midnight);
        // Fields that are missing keep their defaults.
        assert_eq!(s.panic_hotkey, Some(AppSettings::DEFAULT_PANIC_HOTKEY));
        assert_eq!(s.language, UiLanguage::System);
    }

    #[test]
    fn reads_files_written_by_the_csharp_version() {
        let json = r##"{
          "SchemaVersion": 1,
          "ActiveSceneId": "6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0002",
          "ToggleHotkey": "Ctrl + Shift + K",
          "IdleMinutes": 500,
          "AccentColor": "#B79CF2",
          "Theme": "Lavender"
        }"##;
        let mut s: AppSettings = serde_json::from_str(json).unwrap();
        s.sanitize();
        assert_eq!(s.active_scene_id, defaults::MIDNIGHT_ID);
        assert_eq!(s.toggle_hotkey, Some(g(HotkeyModifiers::CONTROL | HotkeyModifiers::SHIFT, 'K' as u32)));
        assert_eq!(s.idle_minutes, 120);

        let entry: ActivityEntry = serde_json::from_str(
            r#"{"Id":"0b0a6c3e-35a3-4f43-9a51-6a0a9f0f8b11","StartedAt":"2026-11-12T16:31:21.1234567+01:00","EndedAt":null,"SceneName":"Midnight","Trigger":"Panic"}"#,
        )
        .unwrap();
        assert!(entry.is_active());
        assert_eq!(entry.trigger, VeilTrigger::Panic);
    }

    #[test]
    fn default_shortcuts_are_valid_and_distinct() {
        let all = [
            AppSettings::DEFAULT_TOGGLE_HOTKEY,
            AppSettings::DEFAULT_PANIC_HOTKEY,
            AppSettings::DEFAULT_NEXT_SCENE_HOTKEY,
            AppSettings::DEFAULT_COVERS_HOTKEY,
        ];
        for gesture in all {
            assert!(gesture.validation_error().is_none());
        }
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn covers_stay_usable_and_may_sit_on_any_monitor() {
        let area = CoverArea::new(-1200, 40, 5, 300, CoverLook::Wallpaper);
        assert_eq!(area.width, CoverArea::MIN_SIZE, "tiny areas are enlarged");
        assert_eq!(area.x, -1200, "areas may sit on a monitor left of the main one");
        assert_eq!(area.look, CoverLook::Wallpaper);
    }

    #[test]
    fn covers_are_never_saved_and_old_saved_ones_are_ignored() {
        let json = serde_json::to_string(&AppSettings::default()).unwrap();
        assert!(!json.contains("CoverAreas"), "{json}");
        assert!(json.contains("\"CoverLook\":\"Blur\""), "{json}");

        // Settings from the earlier build, which remembered covers, still load (without them).
        let old = r#"{"Theme":"Cream","CoverAreas":[{"Id":"6f1c2b9e-0a51-4d0e-9b52-1c3a7f2d0001","X":1,"Y":2,"Width":300,"Height":200,"Look":"Blur","Enabled":true}],"CoversVisible":false}"#;
        let s: AppSettings = serde_json::from_str(old).unwrap();
        assert_eq!(s.theme, AppTheme::Cream);
        assert_eq!(s.cover_look, CoverLook::Blur);
        assert_eq!(s.covers_hotkey, Some(AppSettings::DEFAULT_COVERS_HOTKEY));
        assert!(s.ask_password_to_exit, "older settings get the exit protection turned on");
    }

    #[test]
    fn values_are_clamped() {
        let mut scene = PrivacyScene { gradient_angle: -30.0, tint_opacity: 4.0, ..Default::default() };
        scene.sanitize();
        assert_eq!(scene.gradient_angle, 330.0);
        assert_eq!(scene.tint_opacity, 1.0);
        let mut settings = AppSettings { idle_minutes: 0, transition_milliseconds: 5000, ..Default::default() };
        settings.sanitize();
        assert_eq!(settings.idle_minutes, 1);
        assert_eq!(settings.transition_milliseconds, 1000);
    }

    #[test]
    fn duplicate_creates_an_independent_user_scene() {
        let original = defaults::create().remove(0);
        let copy = original.duplicate(Language::English);
        assert_ne!(copy.id, original.id);
        assert!(!copy.is_built_in);
        assert_eq!(copy.name, "Frosted Glass (copy)");
        assert_eq!(copy.style, original.style);
        let chinese = original.duplicate(Language::Chinese);
        assert_eq!(chinese.name, "Frosted Glass（副本）");
    }

    #[test]
    fn summary_describes_the_look() {
        let mut scene = PrivacyScene { style: SceneStyle::Gradient, decoration: SceneDecoration::Clouds, ..Default::default() };
        assert_eq!(scene.summary(Language::English), "Gradient · Clouds · Fade");
        assert_eq!(scene.summary(Language::Chinese), "渐变 · 云朵 · 淡入淡出");
        scene.style = SceneStyle::Blur;
        scene.blur_level = BlurLevel::Medium;
        assert_eq!(scene.summary(Language::English), "Medium blur · Clouds · Fade");
        assert_eq!(scene.summary(Language::Chinese), "模糊（中等） · 云朵 · 淡入淡出");
    }
}
