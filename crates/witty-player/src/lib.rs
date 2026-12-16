//! One interface for playing, whichever engine does it. See docs/RUST-REBUILD.md, "Video and audio".
//!
//! Apple's AVPlayer and Android's MediaPlayer are built. libmpv isn't yet, and [`new`] says so there.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_vendor = "apple")]
mod apple;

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
}

/// This system's player.
#[cfg(not(target_os = "android"))]
pub fn new() -> Result<Box<dyn Player>, String> {
    #[cfg(target_vendor = "apple")]
    return apple::Apple::new().map(|player| Box::new(player) as Box<dyn Player>);
    #[cfg(not(target_vendor = "apple"))]
    Err("This version of the app can't play video here yet.".into())
}

/// This system's player.
#[cfg(target_os = "android")]
pub fn new(app: android_activity::AndroidApp) -> Box<dyn Player> {
    Box::new(android::Android::new(app))
}
