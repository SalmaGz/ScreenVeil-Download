//! Platform-neutral ScreenVeil logic. Everything here is unit-tested and has no Windows dependency.

pub mod color;
pub mod i18n;
pub mod imaging;
pub mod models;
pub mod scenes;
pub mod storage;
pub mod veil_guard;

pub use color::Rgba;
pub use i18n::{Key, Language, UiLanguage};
pub use models::*;
