//! Which keys to hold back while the veil or a cover is up.
//!
//! Windows' own switchers (Task View, Alt+Tab) are drawn by the shell above every app and show
//! live pictures of every window, including what the veil or a cover hides. So while either is up,
//! ScreenVeil swallows the shortcuts that open them, and closes a switcher at once if one opens
//! some other way (a touchpad swipe). ScreenVeil's own shortcuts always get through.

use crate::models::{virtual_keys, HotkeyGesture, HotkeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Block,
}

/// How strict the guard is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardMode {
    Off,
    /// A cover is showing and the rest of the screen is in use: only the switchers that show
    /// window previews are blocked (Win+Tab, Alt+Tab, Win+T). Start, Win+E and the rest still work.
    Cover,
    /// The whole screen is veiled: switchers, Start, virtual desktops and every Windows-key
    /// shortcut except Win+L are blocked.
    Veil,
}

impl GuardMode {
    pub fn as_u8(self) -> u8 {
        match self {
            GuardMode::Off => 0,
            GuardMode::Cover => 1,
            GuardMode::Veil => 2,
        }
    }

    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => GuardMode::Cover,
            2 => GuardMode::Veil,
            _ => GuardMode::Off,
        }
    }
}

const VK_TAB: u32 = 0x09;
const VK_ESCAPE: u32 = 0x1B;
const VK_L: u32 = 0x4C;
const VK_T: u32 = 0x54;

/// Decides what happens to a non-modifier key press, given the modifiers held at that moment and
/// ScreenVeil's own shortcuts.
pub fn judge(mode: GuardMode, vk: u32, held: HotkeyModifiers, own_shortcuts: &[HotkeyGesture]) -> Verdict {
    if mode == GuardMode::Off || virtual_keys::is_modifier(vk) || own_shortcuts.contains(&HotkeyGesture::new(held, vk)) {
        return Verdict::Pass;
    }
    let win = held.contains(HotkeyModifiers::WINDOWS);
    let alt = held.contains(HotkeyModifiers::ALT);
    let ctrl = held.contains(HotkeyModifiers::CONTROL);
    let shift = held.contains(HotkeyModifiers::SHIFT);

    // Previews of every window: Task View (Win+Tab), Alt+Tab / Alt+Shift+Tab / Ctrl+Alt+Tab, and
    // Win+T (taskbar thumbnails). Blocked whenever the guard is on.
    if (vk == VK_TAB && (win || alt)) || (win && vk == VK_T) {
        return Verdict::Block;
    }
    if mode == GuardMode::Cover {
        return Verdict::Pass;
    }
    if win {
        // Win+Ctrl+arrows (desktops), Win+D, Win+number, ... Win+L still locks the PC.
        return if vk == VK_L && held == HotkeyModifiers::WINDOWS { Verdict::Pass } else { Verdict::Block };
    }
    if alt && vk == VK_ESCAPE {
        return Verdict::Block;
    }
    if ctrl && !shift && vk == VK_ESCAPE {
        // Ctrl+Esc opens Start. (Ctrl+Shift+Esc, Task Manager, stays available as the last resort.)
        return Verdict::Block;
    }
    Verdict::Pass
}

/// Window classes of Windows' switchers, which ScreenVeil closes if one opens anyway.
/// `ForegroundStaging` only appears while Windows hands focus to a switcher; it's watched only
/// while veiled, since it can also show up during ordinary app switching.
pub fn is_switcher_class(mode: GuardMode, class: &str) -> bool {
    match class {
        "MultitaskingViewFrame" | "TaskSwitcherWnd" | "XamlExplorerHostIslandWindow" => mode != GuardMode::Off,
        "ForegroundStaging" => mode == GuardMode::Veil,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL_ALT: HotkeyModifiers = HotkeyModifiers(0x1 | 0x2);
    const WIN: HotkeyModifiers = HotkeyModifiers::WINDOWS;
    const ALT: HotkeyModifiers = HotkeyModifiers::ALT;
    const CTRL: HotkeyModifiers = HotkeyModifiers::CONTROL;
    const SHIFT: HotkeyModifiers = HotkeyModifiers::SHIFT;
    use GuardMode::*;

    fn own() -> Vec<HotkeyGesture> {
        vec![HotkeyGesture::new(CTRL_ALT, 'H' as u32), HotkeyGesture::new(CTRL_ALT, 'B' as u32), HotkeyGesture::new(WIN | ALT, 'V' as u32)]
    }

    #[test]
    fn switchers_and_start_are_blocked_while_veiled() {
        let own = own();
        assert_eq!(judge(Veil, VK_TAB, WIN, &own), Verdict::Block, "Win+Tab opens Task View");
        assert_eq!(judge(Veil, VK_TAB, WIN | CTRL, &own), Verdict::Block);
        assert_eq!(judge(Veil, VK_TAB, ALT, &own), Verdict::Block, "Alt+Tab");
        assert_eq!(judge(Veil, VK_TAB, ALT | SHIFT, &own), Verdict::Block);
        assert_eq!(judge(Veil, VK_TAB, CTRL_ALT, &own), Verdict::Block, "Ctrl+Alt+Tab");
        assert_eq!(judge(Veil, VK_ESCAPE, ALT, &own), Verdict::Block, "Alt+Esc");
        assert_eq!(judge(Veil, VK_ESCAPE, CTRL, &own), Verdict::Block, "Ctrl+Esc opens Start");
        assert_eq!(judge(Veil, 0x27, WIN | CTRL, &own), Verdict::Block, "Win+Ctrl+Right switches desktop");
        assert_eq!(judge(Veil, 'D' as u32, WIN, &own), Verdict::Block, "Win+D");
        assert_eq!(judge(Veil, '1' as u32, WIN, &own), Verdict::Block, "Win+1");
        assert_eq!(judge(Veil, VK_T, WIN, &own), Verdict::Block, "Win+T shows taskbar previews");
    }

    #[test]
    fn covers_block_only_the_switchers_that_show_window_previews() {
        let own = own();
        assert_eq!(judge(Cover, VK_TAB, WIN, &own), Verdict::Block, "Win+Tab");
        assert_eq!(judge(Cover, VK_TAB, ALT, &own), Verdict::Block, "Alt+Tab");
        assert_eq!(judge(Cover, VK_TAB, ALT | SHIFT, &own), Verdict::Block);
        assert_eq!(judge(Cover, VK_TAB, CTRL_ALT, &own), Verdict::Block);
        assert_eq!(judge(Cover, VK_T, WIN, &own), Verdict::Block, "Win+T");
        // Everything else keeps working while you use the rest of the screen.
        assert_eq!(judge(Cover, 'E' as u32, WIN, &own), Verdict::Pass, "Win+E");
        assert_eq!(judge(Cover, 'S' as u32, WIN, &own), Verdict::Pass, "Win+S");
        assert_eq!(judge(Cover, VK_ESCAPE, CTRL, &own), Verdict::Pass, "Ctrl+Esc");
        assert_eq!(judge(Cover, VK_ESCAPE, ALT, &own), Verdict::Pass, "Alt+Esc has no previews");
        assert_eq!(judge(Cover, 'C' as u32, CTRL, &own), Verdict::Pass, "Ctrl+C");
        assert_eq!(judge(Cover, VK_TAB, CTRL, &own), Verdict::Pass, "Ctrl+Tab switches browser tabs");
        assert_eq!(judge(Cover, 'B' as u32, CTRL_ALT, &own), Verdict::Pass, "the cover shortcut");
    }

    #[test]
    fn screenveil_shortcuts_lock_and_typing_still_work() {
        let own = own();
        assert_eq!(judge(Veil, 'H' as u32, CTRL_ALT, &own), Verdict::Pass, "the unveil shortcut must always work");
        assert_eq!(judge(Veil, 'B' as u32, CTRL_ALT, &own), Verdict::Pass);
        assert_eq!(judge(Veil, 'V' as u32, WIN | ALT, &own), Verdict::Pass, "custom shortcuts with Win still work");
        assert_eq!(judge(Veil, VK_L, WIN, &own), Verdict::Pass, "Win+L locks the PC");
        assert_eq!(judge(Veil, VK_ESCAPE, CTRL | SHIFT, &own), Verdict::Pass, "Task Manager stays reachable");
        assert_eq!(judge(Veil, VK_TAB, HotkeyModifiers::NONE, &own), Verdict::Pass);
        assert_eq!(judge(Veil, 'A' as u32, HotkeyModifiers::NONE, &own), Verdict::Pass);
        assert_eq!(judge(Veil, 0xA4, ALT, &own), Verdict::Pass, "modifier keys themselves pass");
        assert_eq!(judge(Off, VK_TAB, WIN, &own), Verdict::Pass, "nothing is blocked when the guard is off");
    }

    #[test]
    fn recognizes_task_view_and_alt_tab_windows() {
        for class in ["MultitaskingViewFrame", "TaskSwitcherWnd", "XamlExplorerHostIslandWindow"] {
            assert!(is_switcher_class(Veil, class), "{class}");
            assert!(is_switcher_class(Cover, class), "{class}");
            assert!(!is_switcher_class(Off, class), "{class}");
        }
        assert!(is_switcher_class(Veil, "ForegroundStaging"));
        assert!(!is_switcher_class(Cover, "ForegroundStaging"), "it also appears during normal app switching");
        for class in ["ScreenVeil.Veil", "Shell_TrayWnd", "Notepad", ""] {
            assert!(!is_switcher_class(Veil, class), "{class}");
        }
    }

    #[test]
    fn modes_round_trip() {
        for mode in [Off, Cover, Veil] {
            assert_eq!(GuardMode::from_u8(mode.as_u8()), mode);
        }
    }
}
