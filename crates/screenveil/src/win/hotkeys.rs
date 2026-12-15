//! System-wide shortcuts via `RegisterHotKey` on ScreenVeil's hidden controller window.

use std::collections::BTreeMap;

use screenveil_core::{HotkeyAction, HotkeyGesture};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};

use super::{hwnd, Hwnd};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyStatus {
    Off,
    Active,
    /// Windows refused the registration — usually another app already owns the shortcut.
    Unavailable,
}

pub struct HotkeyService {
    window: Hwnd,
    registered: Vec<i32>,
}

impl HotkeyService {
    pub fn new(window: Hwnd) -> Self {
        Self { window, registered: Vec::new() }
    }

    pub fn apply(&mut self, gestures: &[(HotkeyAction, Option<HotkeyGesture>)]) -> BTreeMap<HotkeyAction, HotkeyStatus> {
        self.unregister_all();
        let mut result = BTreeMap::new();
        for &(action, gesture) in gestures {
            let status = match gesture {
                Some(g) if g.validation_error().is_none() => {
                    let id = action as i32;
                    let ok = unsafe { RegisterHotKey(hwnd(self.window), id, g.modifiers.0 | MOD_NOREPEAT, g.virtual_key) != 0 };
                    if ok {
                        self.registered.push(id);
                        HotkeyStatus::Active
                    } else {
                        HotkeyStatus::Unavailable
                    }
                }
                _ => HotkeyStatus::Off,
            };
            result.insert(action, status);
        }
        result
    }

    pub fn unregister_all(&mut self) {
        for id in self.registered.drain(..) {
            unsafe {
                UnregisterHotKey(hwnd(self.window), id);
            }
        }
    }
}

impl Drop for HotkeyService {
    fn drop(&mut self) {
        self.unregister_all();
    }
}
