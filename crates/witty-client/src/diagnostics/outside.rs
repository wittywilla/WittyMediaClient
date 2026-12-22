//! What the app asks of the system outside it: the clipboard, the share sheet, the file manager. A trait so that a test
//! hears of the asking and the person's own clipboard is left alone.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// The system's part of diagnostics.
pub trait Outside: Send + Sync {
    /// Whether words can be put on the clipboard here.
    fn can_copy(&self) -> bool;
    /// Whether the system has a share sheet.
    fn can_share(&self) -> bool;
    /// Whether a folder can be shown in the file manager.
    fn can_show_folder(&self) -> bool;
    fn copy(&self, words: &str) -> Result<(), String>;
    fn share(&self, title: &str, words: &str) -> Result<(), String>;
    fn show_folder(&self, folder: &Path) -> Result<(), String>;
}

/// The system itself, through `witty_shell::system`.
struct System;

impl Outside for System {
    fn can_copy(&self) -> bool {
        witty_shell::system::can_copy()
    }

    fn can_share(&self) -> bool {
        witty_shell::system::can_share()
    }

    fn can_show_folder(&self) -> bool {
        witty_shell::system::can_show_folder()
    }

    fn copy(&self, words: &str) -> Result<(), String> {
        witty_shell::system::copy(words)
    }

    fn share(&self, title: &str, words: &str) -> Result<(), String> {
        witty_shell::system::share(title, words)
    }

    fn show_folder(&self, folder: &Path) -> Result<(), String> {
        witty_shell::system::show_folder(folder)
    }
}

type Held = Mutex<Option<&'static dyn Outside>>;

fn held() -> &'static Held {
    static HELD: OnceLock<Held> = OnceLock::new();
    HELD.get_or_init(|| Mutex::new(None))
}

/// Uses this for everything the system would do. For tests: they hear what was asked and the system is left alone.
pub fn replace(outside: &'static dyn Outside) {
    *held().lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(outside);
}

/// What does the asking: the system, unless a test put something in its place.
pub fn get() -> &'static dyn Outside {
    static SYSTEM: System = System;
    held().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).unwrap_or(&SYSTEM)
}
