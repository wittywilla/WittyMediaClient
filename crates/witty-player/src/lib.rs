//! The client's side of the one engine. See docs/RUST-REBUILD.md, "Video and audio".
//!
//! WittyMediaPlayer's `wmp-media` plays on every platform: FFmpeg decodes, its own sound output plays, and each picture
//! comes back as YUV planes or RGBA for the client to draw under its controls. What this crate adds is what a player of
//! files on one computer doesn't need: reading what the server sends ([`remote`]: a file by `Range` requests, and the
//! server's HLS by its playlist), and the little the client reads back, in the client's own words ([`Snapshot`]).

pub mod remote;
pub mod way;

mod live;
mod player;

pub use live::{LiveStart, LiveWindow};
pub use player::{Cue, Player, Stats, hand, handed_bytes};
pub use remote::{UNPLAYABLE, unplayable};
pub use wmp_media::renderer::Film;
pub use wmp_media::{
    EQ_BANDS, EQ_MAX_DB, EQ_PRESETS, Equalizer, Hdr, Matrix, Pixels, Planes, Primaries, SOUND_MAX_SPEED, SubtitleImage,
    Transfer, VideoFrame,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    /// In seconds, from the start of the title.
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

/// One track the engine found in what it opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    /// What to choose it by. Only the engine knows what it means.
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

/// What the engine says about the film right now, in one value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub position: f64,
    pub duration: Option<f64>,
    /// How far ahead is loaded, in seconds from the start, when the engine knows.
    pub buffered: Option<f64>,
    pub state: State,
    pub speed: f64,
    pub audio: Vec<Track>,
    pub subtitles: Vec<Track>,
    pub chapters: Vec<Chapter>,
    /// Waiting for data now: the controls show that it is.
    pub stalled: bool,
    /// How many times the picture stopped to wait for data since it opened.
    pub stalls: u32,
    /// Why it failed, when it did.
    pub error: Option<String>,
}

/// The slowest and the fastest the controls offer.
pub const SPEEDS: (f64, f64) = (wmp_media::MIN_SPEED, wmp_media::MAX_SPEED);

/// A speed held within [`SPEEDS`], and normal for what isn't a number.
pub fn within(speed: f64) -> f64 {
    if speed.is_finite() { speed.clamp(SPEEDS.0, SPEEDS.1) } else { 1.0 }
}
