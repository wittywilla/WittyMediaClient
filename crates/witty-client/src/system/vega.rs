//! Vega OS, on Amazon's Fire TV. The app that holds this library talks to the platform, and is told here what the
//! system should know. What the system asks of the app comes in through [`Inbox::shared`](super::Inbox::shared).

use std::sync::OnceLock;

use super::{Has, Now, System};

/// What the app that holds this library does on the platform.
pub trait Vega: Send + Sync {
    /// Says what plays, or that nothing does.
    fn playing(&self, now: Option<&Now>);
    /// Keeps the device awake, and its screen on when `screen`.
    fn awake(&self, on: bool, screen: bool);
}

static PLATFORM: OnceLock<Box<dyn Vega>> = OnceLock::new();

/// Gives the platform, once, before the app starts. A second one is not taken.
pub fn set(platform: Box<dyn Vega>) {
    drop(PLATFORM.set(platform));
}

/// A television with a remote.
pub struct Television;

impl System for Television {
    fn has(&self) -> Has {
        Has { hides: true, ..Has::default() }
    }

    fn now(&mut self, now: Option<&Now>) {
        if let Some(platform) = PLATFORM.get() {
            platform.playing(now);
        }
    }

    fn awake(&mut self, on: bool, screen: bool) {
        if let Some(platform) = PLATFORM.get() {
            platform.awake(on, screen);
        }
    }
}
