//! Starts the app inside a program that shows it in its own way, such as a headset's (`witty-xr`).

use std::path::PathBuf;

use witty_shell::Waker;

use crate::{Client, built, diagnostics, engine};

/// The app is in a headset: it has no camera to give, and nobody's phone can see what it shows.
pub(crate) static HEADSET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a headset's host started the app.
pub(crate) fn in_headset() -> bool {
    HEADSET.load(std::sync::atomic::Ordering::Relaxed)
}

/// The version, as `--version` says it.
pub const VERSION: &str = built::VERSION;

/// The folder the app keeps its things in on this computer.
#[cfg(not(any(target_os = "android", vega)))]
pub fn folder() -> Option<PathBuf> {
    crate::keep::folder()
}

/// The app starts its own program again as a helper that records its crashes. A host's `main` calls this before anything
/// else and ends when it says `true`: it was that helper. A host that doesn't would start itself over and over, so
/// [`begin`] ends such a program.
#[cfg(all(any(windows, target_os = "macos", target_os = "linux"), not(vega)))]
#[must_use]
pub fn was_helper() -> bool {
    ASKED.store(true, std::sync::atomic::Ordering::Relaxed);
    diagnostics::crash::native::run_if_monitor()
}

#[cfg(all(any(windows, target_os = "macos", target_os = "linux"), not(vega)))]
static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Begins to keep the log and what is known of a crash in the app's folder.
pub fn begin(folder: Option<&std::path::Path>) {
    #[cfg(all(any(windows, target_os = "macos", target_os = "linux"), not(vega)))]
    assert!(ASKED.load(std::sync::atomic::Ordering::Relaxed), "main has to call host::was_helper first");
    diagnostics::start(folder);
}

/// Writes what the log still has.
pub fn end() {
    diagnostics::flush();
}

/// The app, with the engine and the sounds of this device.
pub fn make(waker: &Waker, folder: Option<PathBuf>) -> Client {
    HEADSET.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut client = Client::new(waker, crate::engine(), folder);
    client.set_player_maker(crate::engine);
    client.set_sound(witty_sound::Sound::new());
    client
}

/// The app with nothing to be heard, for looking at it.
pub fn silent(waker: &Waker, folder: Option<PathBuf>) -> Client {
    HEADSET.store(true, std::sync::atomic::Ordering::Relaxed);
    fn engine() -> Result<Box<dyn engine::Engine>, String> {
        Ok(Box::new(engine::Wmp::new(witty_player::Player::silent())))
    }
    let mut client = Client::new(waker, engine(), folder);
    client.set_player_maker(engine);
    client.set_sound(witty_sound::Sound::silent());
    client
}
