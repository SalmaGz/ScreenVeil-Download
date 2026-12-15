//! Switches Windows animations off while the veil or a cover is up, and back on afterwards.
//!
//! A touchpad swipe opens Task View without any key press, and no app is allowed to block it, so
//! ScreenVeil can only close it once it appears. With animations on, Windows takes about 400 ms to
//! fade Task View out after it's closed; with them off it's gone in about 30 ms. So while
//! protecting the screen, ScreenVeil turns "Animation effects" off (only if it was on) and restores
//! it when the veil and cover are gone.
//!
//! The change is made for the current sign-in only (never saved), and a note is written first, so
//! if ScreenVeil is ended mid-way it turns animations back on at its next start.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPIF_SENDCHANGE, SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION};

static NOTE: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Whether ScreenVeil should be keeping animations off right now.
static WANT_QUIET: AtomicBool = AtomicBool::new(false);
/// Serializes changes and remembers whether ScreenVeil is the one that turned animations off.
static TURNED_OFF: Mutex<bool> = Mutex::new(false);

/// Remembers where the restore note lives, and turns animations back on if a previous run was
/// ended while it had them off.
pub fn init(root: &Path) {
    let note = root.join("restore-animations.txt");
    if note.exists() {
        set_animations(true);
        let _ = std::fs::remove_file(&note);
        crate::log::info("Turned Windows animations back on (ScreenVeil had switched them off when it last closed).");
    }
    if let Ok(mut n) = NOTE.lock() {
        *n = Some(note);
    }
}

fn animations_on() -> bool {
    let mut on: i32 = 1;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
    on != 0
}

fn set_animations(on: bool) -> bool {
    // For this parameter the new value is passed in place of the pointer.
    unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, on as usize as *mut _, SPIF_SENDCHANGE) != 0 }
}

fn note_path() -> Option<PathBuf> {
    NOTE.lock().ok().and_then(|n| n.clone())
}

/// Makes the animation setting match what's wanted right now. Safe to call repeatedly and from
/// several threads: it always applies the latest wish.
fn apply() {
    let Ok(mut turned_off) = TURNED_OFF.lock() else { return };
    let want_quiet = WANT_QUIET.load(Ordering::SeqCst);
    if want_quiet && !*turned_off && animations_on() {
        // Write the note first, so a crash right after still gets animations back.
        if let Some(note) = note_path() {
            let _ = std::fs::write(&note, "ScreenVeil switched Windows animations off; it turns them back on at its next start.\r\n");
        }
        if set_animations(false) {
            *turned_off = true;
            crate::log::info("Windows animations off while protecting the screen (so Task View disappears at once).");
        } else if let Some(note) = note_path() {
            let _ = std::fs::remove_file(note);
        }
    } else if !want_quiet && *turned_off {
        set_animations(true);
        *turned_off = false;
        if let Some(note) = note_path() {
            let _ = std::fs::remove_file(note);
        }
        crate::log::info("Windows animations back on.");
    }
}

/// Asks for animations off (`true`) or restored (`false`). The change happens on a short-lived
/// thread, because Windows tells every open window about it, which can take a moment.
pub fn set(quiet: bool) {
    if WANT_QUIET.swap(quiet, Ordering::SeqCst) == quiet {
        return;
    }
    let _ = std::thread::Builder::new().name("screenveil-animations".into()).spawn(apply);
}

/// Restores animations right away (used when ScreenVeil exits).
pub fn restore_now() {
    WANT_QUIET.store(false, Ordering::SeqCst);
    apply();
}
