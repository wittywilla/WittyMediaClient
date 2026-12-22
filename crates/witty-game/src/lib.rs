//! A game that runs on the server, played here.
//!
//! The games module sends the picture (H.264, or a JPEG a frame) and the sound (Opus), over WebRTC or a WebSocket, and
//! takes what the player presses the same way (its docs/WITTYPLAY-STREAMING.md). A [`Stream`] is one connection to one
//! game: a thread of its own sleeps until the network or the player does something, a second one turns packets into
//! pictures, and only the newest picture is kept, because a game is never behind on purpose.

mod decode;
pub mod input;
mod rtc;
mod socket;
mod sound;
mod stream;

pub use decode::Picture;
pub use input::{Buttons, Pad, Pointer};
pub use rtc::Exchange;
pub use socket::Address;
pub use stream::{Loss, Start, Stats, Stream, Told, Way};
