//! Writes unexpected errors to a small local log file to help with troubleshooting. Never uploaded.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_BYTES: u64 = 1024 * 1024;

static PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn init(directory: &Path) {
    if fs::create_dir_all(directory).is_ok() {
        if let Ok(mut path) = PATH.lock() {
            *path = Some(directory.join("screenveil.log"));
        }
    }
}

pub fn path() -> Option<PathBuf> {
    PATH.lock().ok().and_then(|p| p.clone())
}

pub fn info(message: &str) {
    write("INFO", message);
}

pub fn error(context: &str, detail: &str) {
    write("ERROR", &format!("{context}: {detail}"));
}

fn write(level: &str, message: &str) {
    // Logging must never crash the app.
    let Ok(guard) = PATH.lock() else { return };
    let Some(path) = guard.as_ref() else { return };
    if fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = fs::rename(path, path.with_extension("log.old"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] {level} {message}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}
