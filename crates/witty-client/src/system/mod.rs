//! What the app does with the system around it: the card that says what plays and the keys that go with it, the screen
//! that stays awake, a phone turned on its side, picture in picture, the tray, starting with the computer, one window
//! however often it is started, and links and files the system opens the app with.
//!
//! There is one trait, [`System`], and one of it for each kind of system; what a system hasn't got is `false` from
//! [`Has`], so a screen offers only what works. Nothing outside this folder asks which system it runs on.

pub mod files;
pub mod links;
pub mod prefs;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod apple;
#[cfg(target_os = "tvos")]
mod apple_now;
#[cfg(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"))]
mod computer;
#[cfg(target_os = "macos")]
mod menubar;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
#[path = "tray_unix.rs"]
mod tray;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use raw_window_handle::RawWindowHandle;
use witty_shell::Waker;

/// What plays, for the system's card about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub title: String,
    pub line: String,
    /// A file with its picture, once there is one.
    pub picture: Option<PathBuf>,
    pub duration: Option<f64>,
    pub position: f64,
    pub speed: f64,
    pub playing: bool,
    /// Whether there is something after it to go to.
    pub next: bool,
    /// It has a picture that moves.
    pub film: bool,
}

/// What the system said.
#[cfg_attr(not(target_os = "android"), allow(dead_code, reason = "some are heard on a phone alone"))]
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    PlayPause,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    /// To this second.
    Seek(f64),
    /// By this many seconds. `None` in size: as far as the buttons go.
    Step(f64),
    Back,
    On,
    /// Bring the window to the front.
    Front,
    Quit,
    /// A link or a file the app was opened with.
    Open(String),
    /// Picture in picture began, or ended.
    Small(bool),
    /// The Guide key of a television's remote.
    Guide,
    /// Larger words, smaller, or 0 for the size the system has.
    Words(i8),
    /// The whole screen, or the window again.
    Full,
    /// A place in the app.
    Go(&'static str),
    /// The list of servers to choose from.
    Servers,
}

/// What this system can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Has {
    pub tray: bool,
    /// Starting with the computer.
    pub starts: bool,
    /// A film in a small window of the system's own, when the app is left.
    pub small: bool,
    /// A screen that turns.
    pub turns: bool,
    /// An app that is left is out of sight, and may be stopped there.
    pub hides: bool,
    /// Rows of titles on the system's home screen.
    pub shelf: bool,
}

pub trait System {
    fn has(&self) -> Has;

    /// The window is there.
    fn attach(&mut self, _window: RawWindowHandle) {}

    /// Says what plays, or that nothing does.
    fn now(&mut self, _now: Option<&Now>) {}

    /// Keeps the device awake, and its screen on when `screen`.
    fn awake(&mut self, _on: bool, _screen: bool) {}

    /// Holds a phone on its side, or lets it turn as it is held.
    fn sideways(&mut self, _on: bool) {}

    /// Whether a film may go on in a small window when the app is left, and the shape of its picture.
    fn small_when_left(&mut self, _shape: Option<(u32, u32)>) {}

    /// Shows an icon in the tray, or takes it away. Whether it is there now.
    fn tray(&mut self, _on: bool) -> bool {
        false
    }

    fn starts(&self) -> bool {
        false
    }

    /// Starts the app with the computer, or doesn't any more.
    fn set_starts(&mut self, _on: bool) -> Result<(), String> {
        Err("This device starts no apps by itself.".into())
    }

    /// The titles for the system's home screen: carry on watching, and what is new. Empty rows clear them.
    fn shelf(&mut self, _rows: &[Shelf]) {}
}

/// A row of titles for a television's home screen.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    /// `continue` for titles someone is in the middle of.
    pub kind: String,
    pub title: String,
    pub items: Vec<ShelfItem>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub id: String,
    pub title: String,
    pub line: String,
    /// An address of its picture that needs no sign-in, or a file.
    pub picture: String,
    pub link: String,
    pub position_ms: i64,
    pub duration_ms: i64,
}

/// What the system says, from whichever thread it says it on, until the app takes it.
#[derive(Clone, Default)]
pub struct Inbox(Arc<Mutex<Vec<Heard>>>, Arc<Mutex<Option<Waker>>>);

impl Inbox {
    /// The app's one. Links may arrive before there is a window, and from code the system calls by name.
    pub fn shared() -> &'static Self {
        static INBOX: std::sync::OnceLock<Inbox> = std::sync::OnceLock::new();
        INBOX.get_or_init(Self::default)
    }

    pub fn wakes(&self, waker: &Waker) {
        *self.1.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker.clone());
    }

    pub fn put(&self, heard: Heard) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(heard);
        if let Some(waker) = self.1.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            waker.wake();
        }
    }

    pub fn take(&self) -> Vec<Heard> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The app was started again while it runs, with these links and files or with none.
#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "tvos")))]
pub fn started_again(opened: Vec<String>) {
    Inbox::shared().put(Heard::Front);
    opened.into_iter().for_each(|one| Inbox::shared().put(Heard::Open(one)));
}

/// This system's.
pub fn open(waker: &Waker) -> Box<dyn System> {
    Inbox::shared().wakes(waker);
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos"))]
    witty_shell::on_open(|link| Inbox::shared().put(Heard::Open(link)));
    #[cfg(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"))]
    return Box::new(computer::Computer::new());
    #[cfg(target_os = "android")]
    return Box::new(android::Phone::default());
    #[cfg(any(target_os = "ios", target_os = "tvos"))]
    return Box::new(apple::Phone::default());
}
