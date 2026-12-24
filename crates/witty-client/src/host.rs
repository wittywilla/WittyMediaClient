//! Starts the app inside a program that shows it in its own way, such as a headset's (`witty-xr`).

use std::path::PathBuf;

use witty_shell::Waker;

use crate::{Client, built, diagnostics, engine};

/// The version, as `--version` says it.
pub const VERSION: &str = built::VERSION;

/// The folder the app keeps its things in on this computer.
#[cfg(not(target_os = "android"))]
pub fn folder() -> Option<PathBuf> {
    crate::keep::folder()
}

/// Begins to keep the log and what is known of a crash in the app's folder.
pub fn begin(folder: Option<&std::path::Path>) {
    diagnostics::start(folder);
}

/// Writes what the log still has.
pub fn end() {
    diagnostics::flush();
}

/// The app, with the engine and the sounds of this device.
pub fn make(waker: &Waker, folder: Option<PathBuf>) -> Client {
    let mut client = Client::new(waker, crate::engine(), folder);
    client.set_player_maker(crate::engine);
    client.set_sound(witty_sound::Sound::new());
    client
}

/// The app with nothing to be heard, for looking at it.
pub fn silent(waker: &Waker, folder: Option<PathBuf>) -> Client {
    fn engine() -> Result<Box<dyn engine::Engine>, String> {
        Ok(Box::new(engine::Wmp::new(witty_player::Player::silent())))
    }
    let mut client = Client::new(waker, engine(), folder);
    client.set_player_maker(engine);
    client
}
