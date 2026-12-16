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

use raw_window_handle::RawWindowHandle;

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
