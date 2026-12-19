//! What the controls need from whatever plays: one snapshot to read and a few commands. Nothing here decodes anything.
//!
//! The controls are written against [`Engine`] only. Today it is [`Today`], which wraps the `witty_player::Player` of
//! each system. The one shared player (`wmp-media`) hands out the same things as a state snapshot with a change counter,
//! so moving to it is one new implementation of this trait and no change in the controls. What the engine can't do yet
//! is said by [`Engine::features`], and the controls still keep what was chosen (see "Video controls" in
//! docs/RUST-REBUILD.md), so that it applies the moment an engine can.

use witty_player::{Chapter, Kind, Player, State, Track};

/// How the picture sits in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// All of the picture, with bars where it doesn't reach.
    #[default]
    Whole,
    /// The window full, and the edges of the picture cut off.
    Fill,
    /// The window full and the picture pulled to its shape.
    Stretch,
}

/// The shape the picture is drawn in, when it isn't the shape the file says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aspect {
    /// As the file says.
    #[default]
    Auto,
    /// 4:3.
    Square,
    /// 16:9.
    Wide,
    /// 21:9.
    Cinema,
}

impl Aspect {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Square, Self::Wide, Self::Cinema];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Auto => "As the file says",
            Self::Square => "4:3",
            Self::Wide => "16:9",
            Self::Cinema => "21:9",
        }
    }
}

/// What an engine is asked to do with the picture. Zoom is a percentage: 100 is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub fit: Fit,
    pub zoom: u16,
    pub aspect: Aspect,
}

/// How subtitles are drawn when the engine draws them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleSize {
    Small,
    #[default]
    Normal,
    Large,
    Huge,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleStyle {
    Plain,
    #[default]
    Outline,
    Shadow,
    /// On a dark box.
    Box,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleColor {
    #[default]
    White,
    Yellow,
    Cyan,
    Green,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SubtitleLook {
    pub size: SubtitleSize,
    pub style: SubtitleStyle,
    pub color: SubtitleColor,
}

/// How a stored 3D picture is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThreeD {
    /// As it is stored.
    #[default]
    Stored,
    /// One eye of a side by side picture.
    SideBySide,
    /// One eye of an over-under picture.
    OverUnder,
    /// Both eyes, red and cyan.
    Anaglyph,
    /// One eye, made by the server (`flatten3d`): the one way that needs nothing of the engine.
    Flat,
}

impl ThreeD {
    pub const ALL: [Self; 5] = [Self::Stored, Self::SideBySide, Self::OverUnder, Self::Anaglyph, Self::Flat];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Stored => "As it is stored",
            Self::SideBySide => "One eye of a side by side picture",
            Self::OverUnder => "One eye of an over-under picture",
            Self::Anaglyph => "Both eyes, red and cyan",
            Self::Flat => "One eye, made by the server",
        }
    }
}

/// A key of a disc's menu, for the on-screen remote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscKey {
    TopMenu,
    Menu,
    Return,
    Up,
    Down,
    Left,
    Right,
    Ok,
    Angle,
}

/// What an engine can do beyond playing, pausing and seeking. The controls offer all of it; what an engine can't do
/// is drawn as not available, and what was chosen is applied when it can.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Features {
    pub picture: bool,
    pub subtitle_look: bool,
    pub three_d: bool,
    pub disc_menu: bool,
    pub buffered: bool,
}

/// What the engine says about the film right now.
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
    /// How many times the picture stopped to wait for data since it opened.
    pub stalls: u32,
}

pub trait Engine {
    fn features(&self) -> Features;
    fn snapshot(&self) -> Snapshot;
    /// Whether something that [`Engine::snapshot`] holds changed since this was last read. An engine that can't tell
    /// says `true`.
    fn changed(&mut self) -> bool {
        true
    }
    fn play(&mut self);
    fn pause(&mut self);
    fn seek(&mut self, seconds: f64);
    fn set_speed(&mut self, speed: f64);
    fn set_volume(&mut self, volume: f64);
    fn volume(&self) -> f64;
    fn mute(&mut self, muted: bool);
    fn select(&mut self, kind: Kind, track: Option<i64>);
    /// Each of these says whether the engine did it.
    fn set_picture(&mut self, _picture: Picture) -> bool {
        false
    }
    fn set_subtitle_look(&mut self, _look: SubtitleLook) -> bool {
        false
    }
    fn set_three_d(&mut self, _mode: ThreeD) -> bool {
        false
    }
    fn disc_key(&mut self, _key: DiscKey) -> bool {
        false
    }
}

/// The player of today's playback path, as an [`Engine`].
pub struct Today<'a>(pub &'a mut dyn Player);

impl Engine for Today<'_> {
    fn features(&self) -> Features {
        Features::default()
    }

    fn snapshot(&self) -> Snapshot {
        let status = self.0.status();
        Snapshot {
            position: status.position,
            duration: status.duration,
            state: status.state,
            speed: self.0.speed(),
            audio: self.0.tracks(Kind::Audio),
            subtitles: self.0.tracks(Kind::Subtitles),
            chapters: self.0.chapters(),
            ..Snapshot::default()
        }
    }

    fn play(&mut self) {
        self.0.play();
    }

    fn pause(&mut self) {
        self.0.pause();
    }

    fn seek(&mut self, seconds: f64) {
        self.0.seek(seconds);
    }

    fn set_speed(&mut self, speed: f64) {
        self.0.set_speed(speed);
    }

    fn set_volume(&mut self, volume: f64) {
        self.0.set_volume(volume);
    }

    fn volume(&self) -> f64 {
        self.0.volume()
    }

    fn mute(&mut self, muted: bool) {
        self.0.mute(muted);
    }

    fn select(&mut self, kind: Kind, track: Option<i64>) {
        self.0.select(kind, track);
    }
}
