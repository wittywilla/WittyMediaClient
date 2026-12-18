//! One interface for playing, whichever engine does it. See docs/RUST-REBUILD.md, "Video and audio".
//!
//! Apple's AVPlayer and Android's MediaPlayer are built. Everywhere else, which is Windows, Linux and FreeBSD, libmpv
//! plays, and draws each picture into memory for the window to put under the controls.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_vendor = "apple")]
mod apple;
// Apple has AVPlayer, so there it's only built to be tested.
#[cfg(any(all(not(target_os = "android"), not(target_vendor = "apple")), all(test, target_vendor = "apple")))]
mod mpv;

use std::sync::Arc;

use raw_window_handle::RawWindowHandle;
use witty_visualizer_core::tap::SampleTap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    /// In seconds, from the start of what was opened.
    pub position: f64,
    /// `None` until it's known, and for something live.
    pub duration: Option<f64>,
    pub state: State,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Loading,
    Playing,
    Paused,
    Ended,
    Failed,
}

/// Which tracks of a film are meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Subtitles,
}

/// One track an engine found in what it opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    /// What to give [`Player::select`]. Only the engine knows what it means.
    pub id: i64,
    /// A language tag as the file has it, such as `en` or `eng`.
    pub language: Option<String>,
    pub title: Option<String>,
    pub selected: bool,
}

/// A named place in the film, as the file marks it.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub title: Option<String>,
    /// In seconds.
    pub start: f64,
}

/// The slowest and the fastest the controls offer.
pub const SPEEDS: (f64, f64) = (0.5, 2.0);

/// A speed held within [`SPEEDS`], and normal for what isn't a number.
pub fn within(speed: f64) -> f64 {
    if speed.is_finite() { speed.clamp(SPEEDS.0, SPEEDS.1) } else { 1.0 }
}

/// A picture an engine drew into memory, for the window to draw.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub width: u32,
    pub height: u32,
    /// 8-bit RGBA, rows one after the other with no gaps, and always opaque.
    pub pixels: &'a [u8],
    /// Changes whenever the picture does, so the window knows when to send it to the GPU again.
    pub serial: u64,
}

/// Used from the window's thread only.
pub trait Player {
    /// Puts the picture under everything the window draws.
    fn attach(&mut self, window: RawWindowHandle);

    /// Opens an address and plays it from `start` seconds.
    fn open(&mut self, url: &str, start: f64) -> Result<(), String>;

    /// Where in the window the picture goes: x, y, width and height, in points of `scale` pixels.
    fn place(&mut self, x: f64, y: f64, width: f64, height: f64, scale: f64);

    fn play(&mut self);
    fn pause(&mut self);
    fn seek(&mut self, seconds: f64);
    fn mute(&mut self, muted: bool);

    /// Moves by a number of seconds, back when it's negative, and stays inside the film.
    fn step(&mut self, by: f64) {
        let status = self.status();
        let end = status.duration.unwrap_or(f64::MAX);
        self.seek((status.position + by).clamp(0.0, end));
    }

    /// The tracks of one kind, which an engine knows once what it opened has loaded. Empty until then, and for an engine
    /// that can't say.
    fn tracks(&self, _kind: Kind) -> Vec<Track> {
        Vec::new()
    }

    /// Chooses a track of the engine's, or `None` for no subtitles, or for the film's own choice of sound.
    fn select(&mut self, _kind: Kind, _track: Option<i64>) {}

    /// 1 is normal. Kept for the next thing opened, and held within [`SPEEDS`].
    fn speed(&self) -> f64 {
        1.0
    }

    fn set_speed(&mut self, _speed: f64) {}

    /// From 0 to 1, apart from [`Player::mute`].
    fn volume(&self) -> f64 {
        1.0
    }

    fn set_volume(&mut self, _volume: f64) {}

    /// The marked places of what's open. Empty when there are none, or the engine can't say.
    fn chapters(&self) -> Vec<Chapter> {
        Vec::new()
    }

    /// Asks the engine to copy what it plays into a tap, for the visualizer: interleaved 16-bit stereo, written from the
    /// audio thread, which costs one atomic read while the tap is off. Returns whether the engine does. None does yet:
    /// libmpv has no way to hand over what it decodes, and AVPlayer's and Android's taps are not built, so the
    /// visualizer shows its pattern and says so.
    fn tap(&mut self, _tap: Arc<SampleTap>) -> bool {
        false
    }

    /// Ends playback and takes the picture away.
    fn stop(&mut self);

    fn status(&self) -> Status;

    /// Called once, with what wakes the window from any thread. An engine that draws into memory calls it each time
    /// there's a new picture or something to read from [`Player::status`]. The others have no use for it.
    fn wake_with(&mut self, _wake: Box<dyn Fn() + Send + Sync>) {}

    /// Whether a new picture is waiting, so the window should draw. Costs nothing, and is only asked from the window.
    fn waiting(&self) -> bool {
        false
    }

    /// The newest picture, at the size [`Player::place`] gave, when this engine draws into memory. The others show
    /// their picture under the window themselves, and return `None`.
    fn frame(&mut self) -> Option<Frame<'_>> {
        None
    }
}

/// This system's player.
#[cfg(not(target_os = "android"))]
pub fn new() -> Result<Box<dyn Player>, String> {
    #[cfg(target_vendor = "apple")]
    return apple::Apple::new().map(|player| Box::new(player) as Box<dyn Player>);
    #[cfg(not(target_vendor = "apple"))]
    return mpv::Mpv::new().map(|player| Box::new(player) as Box<dyn Player>);
}

/// This system's player.
#[cfg(target_os = "android")]
pub fn new(app: android_activity::AndroidApp) -> Box<dyn Player> {
    Box::new(android::Android::new(app))
}
