//! Hosts a module's own view in the system's web view.
//!
//! A module's web view (a book reader, a photo timeline, a game) is a static web app that runs in a sandboxed frame with
//! no token and no way out of its own files. It asks the app around it through the view bridge, WittyModule's
//! `schemas/7/view-bridge.json`, and the app makes the call as the person looking. This crate is the app's side:
//!
//! - [`wire`] reads and checks every message against the schema;
//! - [`session`] answers what the host answers itself (who is looking, the look, what the view keeps on this device),
//!   and hands on what is the server's or the app's;
//! - [`serve`] and [`runtime`] serve the view's files under its content rules and run the calls on threads of their own;
//! - [`page`] is the page that holds the frame and relays the bridge's `MessagePort`;
//! - [`WebHost`] puts it all in a web view that is a child of the app's window.

#[cfg(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"))]
mod pads;
pub mod page;
pub mod runtime;
pub mod serve;
pub mod session;
pub mod wire;

#[cfg(not(any(target_os = "tvos", target_os = "android")))]
mod native;
#[cfg(any(target_os = "tvos", target_os = "android"))]
mod none;

#[cfg(not(any(target_os = "tvos", target_os = "android")))]
pub use native::WebHost;
#[cfg(any(target_os = "tvos", target_os = "android"))]
pub use none::WebHost;

pub use raw_window_handle::RawWindowHandle;
pub use runtime::{Backend, Display, Event, Open, Waker};
pub use session::{Control, Device, Effect, Params, Person, Reply, Theme, Tokens, Wants, is_binary_type};
pub use wire::Problem;

/// Where a view goes in the window: points from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Whether this system has a web view a module's view can be shown in. Apple TV has none; Android's needs an activity of
/// its own, which the app's window doesn't have yet.
pub const SUPPORTED: bool = cfg!(not(any(target_os = "tvos", target_os = "android")));

impl Theme {
    /// The page's background as the web view's own, behind a page that hasn't drawn yet.
    pub fn surface_rgba(&self) -> (u8, u8, u8, u8) {
        let hex = self.tokens.surface.strip_prefix('#').unwrap_or_default();
        let byte = |at: usize| hex.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (byte(0), byte(2), byte(4)) {
            (Some(r), Some(g), Some(b)) => (r, g, b, byte(6).unwrap_or(255)),
            _ => (0, 0, 0, 255),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_of_a_page_is_the_surface() {
        let mut theme = Theme { dark: true, tokens: runtime::fake::tokens() };
        theme.tokens.surface = "#102030".into();
        assert_eq!(theme.surface_rgba(), (0x10, 0x20, 0x30, 255));
        theme.tokens.surface = "rgb(1 2 3)".into();
        assert_eq!(theme.surface_rgba(), (0, 0, 0, 255));
    }
}
