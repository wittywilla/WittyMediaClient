//! What the app does with the system around it: the card that says what plays and the keys that go with it, the screen
//! that stays awake, a phone turned on its side, picture in picture, the tray, starting with the computer, one window
//! however often it is started, and links and files the system opens the app with.
//!
//! There is one trait, [`System`], and one of it for each kind of system; what a system hasn't got is `false` from
//! [`Has`], so a screen offers only what works. Nothing outside this folder asks which system it runs on.

// This module is public on Vega, for the app that holds the library; these stay the crate's own.
pub(crate) mod conditions;
pub(crate) mod files;
#[cfg(any(all(target_os = "linux", not(vega)), test))]
pub(crate) mod lamps;
pub(crate) mod links;
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
mod network;
pub(crate) mod prefs;
#[cfg(vega)]
pub mod vega;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
mod apple;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
mod apple_now;
#[cfg(target_os = "tvos")]
mod apple_shelf;
#[cfg(target_os = "tvos")]
mod display;
#[cfg(target_os = "ios")]
mod airplay;
#[cfg(any(target_os = "ios", target_os = "visionos"))]
mod pip;
#[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
mod computer;
#[cfg(target_os = "macos")]
mod menubar;
#[cfg(any(target_os = "tvos", test))]
mod shelf_file;
#[cfg(target_vendor = "apple")]
pub(crate) mod surface;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(all(any(target_os = "linux", target_os = "freebsd"), not(vega)))]
#[path = "tray_unix.rs"]
mod tray;

use std::sync::atomic::{AtomicU8, Ordering};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use raw_window_handle::RawWindowHandle;
use witty_shell::Waker;

/// What plays, for the system's card about it.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")),
    allow(dead_code, reason = "some are shown by an iPhone's and a television's card alone")
)]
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
    /// A few words about it, and the album or book it is in.
    pub description: String,
    pub album: String,
    /// Its place in the queue, from 0, and how long the queue is.
    pub queue: Option<(u32, u32)>,
    /// Whether there is something before it to go to.
    pub previous: bool,
    /// A book or a podcast, steered by seconds.
    pub spoken: bool,
    /// A channel as it is sent: no length and no place.
    pub live: bool,
    pub game: bool,
    /// How far the skip buttons go, back and on, in seconds.
    pub skips: (f64, f64),
}

/// A film's frame rate and range, for a screen that can be set to them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub rate: f32,
    pub range: Range,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Range {
    #[default]
    Sdr,
    Pq,
    Hlg,
}

/// Whether this system has a call to set the screen to a film's frame rate and range.
pub const fn matches_display() -> bool {
    cfg!(any(target_os = "android", target_os = "tvos"))
}

/// Whether the last film's frame rate was taken by the screen, for "How this is playing".
static SCREEN: AtomicU8 = AtomicU8::new(0);

/// Two devices look for each other on this network, or no longer do. Android gives an app what is sent to every device
/// only while it asks for that.
pub fn nearby(on: bool) {
    #[cfg(target_os = "android")]
    android::nearby(on);
    #[cfg(not(target_os = "android"))]
    let _ = on;
}

pub fn screen_was_set(taken: Option<bool>) {
    SCREEN.store(taken.map_or(0, |taken| if taken { 1 } else { 2 }), Ordering::Relaxed);
}

/// What is said of the screen, plainly: whether it was set to the film, and when it can't be.
pub fn screen_words() -> &'static str {
    match SCREEN.load(Ordering::Relaxed) {
        _ if !matches_display() => "Its frame rate can't be set to the movie's on this device",
        1 => "Set to the movie's frame rate",
        2 => "It can't be set to the movie's frame rate, or the system's settings don't allow it",
        _ => "Not set to the movie's frame rate yet",
    }
}

/// The frame rate films have that is nearest what was counted, when one is near.
pub fn standard_rate(counted: f64) -> Option<f32> {
    [24000.0 / 1001.0, 24.0, 25.0, 30000.0 / 1001.0, 30.0, 50.0, 60000.0 / 1001.0, 60.0]
        .into_iter()
        .min_by(|a: &f64, b: &f64| (a - counted).abs().total_cmp(&(b - counted).abs()))
        .filter(|rate| (rate - counted).abs() < rate * 0.03)
        .map(|rate| rate as f32)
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
    /// At this speed.
    Speed(f64),
    /// Bring the window to the front.
    Front,
    Quit,
    /// A link or a file the app was opened with.
    Open(String),
    /// Picture in picture began, or ended.
    Small(bool),
    /// A call or an alarm took the sound, or gave it back.
    Interrupted(bool),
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
    /// What is on the clipboard goes into the field.
    Paste,
    /// The device is on another network than it was.
    Network,
    /// The system said whether notices are allowed: what the screen says of it is drawn again.
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "ios", target_os = "visionos")),
        allow(dead_code, reason = "only Apple's systems say it later")
    )]
    Notices,
}

/// What this system can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Has {
    pub tray: bool,
    /// Starting with the computer.
    pub starts: bool,
    /// Whether this app is one the person brings up to date themselves: not one from a store or a sandbox that does.
    pub updates: bool,
    /// A film in a small window of the system's own, when the app is left.
    pub small: bool,
    /// A screen that turns.
    pub turns: bool,
    /// An app that is left is out of sight, and may be stopped there.
    pub hides: bool,
    /// Rows of titles on the system's home screen.
    pub shelf: bool,
    /// A window whose title bar the app can draw itself.
    pub frame: bool,
    /// Live TV and games are told of too, as what plays.
    pub session: bool,
    /// Picture in picture can be asked for by a button, while the app is on screen.
    pub pip_button: bool,
    /// The system has a player of its own that can send a film to a television: AirPlay.
    pub airplay: bool,
}

pub trait System {
    fn has(&self) -> Has;

    /// The window is there.
    fn attach(&mut self, _window: RawWindowHandle) {}

    /// Says what plays, or that nothing does.
    fn now(&mut self, _now: Option<&Now>) {}

    /// Keeps the device awake, and its screen on when `screen`.
    fn awake(&mut self, _on: bool, _screen: bool) {}

    /// Takes a phone's status and navigation bars away, or puts them back. A swipe shows them for a moment.
    fn bars_hidden(&mut self, _on: bool) {}

    /// The colour, as `0xRRGGBB`, the app draws under the system's bars, so their icons show on it.
    fn bars_over(&mut self, _colour: u32) {}

    /// Holds a phone on its side, or lets it turn as it is held.
    fn sideways(&mut self, _on: bool) {}

    /// Whether a film may go on in a small window when the app is left, and the shape of its picture.
    fn small_when_left(&mut self, _shape: Option<(u32, u32)>) {}

    /// Whether the app went out of sight because the screen was switched off or locked, not because it was left.
    fn screen_off(&self) -> bool {
        false
    }

    /// Whether the film will be in a small window of the system's once the app is left, so it goes on.
    fn goes_small(&self) -> bool {
        false
    }

    /// Whether the system wants each picture of the film, for a small window of its own that the app feeds.
    fn wants_pictures(&self) -> bool {
        false
    }

    fn picture(&mut self, _picture: &witty_paint::Video<'_>) {}

    /// The subtitles' words the app draws over the film, for the small window's pictures.
    fn picture_words(&mut self, _words: &[String]) {}

    /// Puts the film in the small window now. `false` where that can't be asked.
    fn start_small(&mut self) -> bool {
        false
    }

    /// Puts the system's player over the app, going on from `at` seconds. `false` where there is none.
    fn air(&mut self, _url: &str, _at: f64, _muted: bool) -> bool {
        false
    }

    /// Once the system's player has been closed: the second it had reached.
    fn aired(&mut self) -> Option<f64> {
        None
    }

    /// Asks for a little more time once the app is left, while something is being fetched, or gives it back.
    fn holds(&mut self, _on: bool) {}

    /// How many times a second the screen draws now, where that is known.
    fn screen_rate(&self) -> Option<f64> {
        None
    }

    /// Sets the screen to a film's frame rate and range, or back with nothing. `false` where it can't.
    fn match_display(&mut self, _format: Option<Format>) -> bool {
        false
    }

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

    /// What is being downloaded (title, hundredths done), or `None` for nothing: a system that stops apps left
    /// behind is asked to keep this one, and shows it quietly.
    fn fetching(&mut self, _what: Option<(String, Option<u8>)>) {}

    /// What is still to be fetched or looked after, for a system that carries on with the app closed.
    fn fetch_later(&mut self, _plan: crate::downloads::Plan) {}

    /// Where the pictures named in the rows are, for a system that has to copy them.
    fn shelf_pictures(&mut self, _folder: &std::path::Path) {}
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
    /// The shape of the picture: `poster`, `wide` or `square`.
    pub shape: String,
    /// Where choosing it goes, when that isn't `link`, and where the Play button goes. Empty when not said.
    pub display: String,
    pub play: String,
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

/// This system's.
pub fn open(waker: &Waker) -> Box<dyn System> {
    Inbox::shared().wakes(waker);
    crate::notes::system::listen();
    witty_shell::on_open(|link| Inbox::shared().put(Heard::Open(link)));
    #[cfg(all(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"), not(vega)))]
    {
        network::watch();
        return Box::new(computer::Computer::new());
    }
    #[cfg(target_os = "android")]
    return Box::new(android::Phone::default());
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    return Box::new(apple::Phone::default());
    #[cfg(vega)]
    return Box::new(vega::Television);
}
