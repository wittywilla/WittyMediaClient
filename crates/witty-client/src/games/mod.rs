//! Playing a game in the app itself, the same way on every device: the module runs it on the server and sends its picture
//! and sound (`witty_game`), and what is pressed here goes back. Where a device has a web view the module's own view does
//! this; an Apple TV and other televisions have none.

pub mod keys;
pub mod link;
pub mod menu;
pub mod moonlight;
pub mod pc;
pub mod play;
pub mod shelf;
pub mod touch;
pub mod wire;
pub mod words;
