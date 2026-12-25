//! What the controls need from whatever plays: one trait, [`Engine`], with a snapshot to read and a few commands.
//!
//! The one engine is WittyMediaPlayer's `wmp-media` ([`Wmp`], over `witty_player::Player`) on every platform. It hands
//! each picture to the client, which draws it under its controls, so how the picture sits (fit, zoom, shape, one eye of
//! a 3D picture) and how subtitles look are the client's to draw, the same everywhere. Tests give the app an engine of
//! their own that plays nothing. What an engine can't do is said by [`Engine::features`], and the controls keep what
//! was chosen (see "Video controls" in docs/RUST-REBUILD.md).

use witty_paint::Video;
pub use witty_player::{Chapter, Kind, LiveStart, LiveWindow, Snapshot, State, Status, Track};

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

/// Words or a picture the film's subtitles show now.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    Words(String),
    /// 8-bit RGBA, straight alpha, and where it goes in parts of the picture: x, y, width and height.
    Picture {
        width: u32,
        height: u32,
        rgba: std::sync::Arc<Vec<u8>>,
        rect: [f32; 4],
        id: u64,
    },
}

/// What a playing has done, for "How this is playing".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub shown: i64,
    pub dropped: i64,
    pub width: u32,
    pub height: u32,
    pub video_codec: String,
    pub audio_codec: String,
    /// Decoded by the graphics hardware.
    pub hardware: bool,
    /// Why it isn't, when it was asked for.
    pub hardware_note: String,
}

/// Everything the app asks of what plays. Used from the window's thread only.
pub trait Engine {
    fn features(&self) -> Features {
        Features::default()
    }

    /// Opens an address (`file://` for a copy on this device) and plays it from `start` seconds.
    fn open(&mut self, url: &str, start: f64) -> Result<(), String>;

    /// Opens a live channel, whose times are its own clock's. See [`Engine::live`].
    fn open_live(&mut self, _url: &str, _from: LiveStart) -> Result<(), String> {
        Err("This device can't play a live channel.".into())
    }

    /// The server signed in to and the sign-in, for the streams it only gives to someone signed in.
    fn sign_in(&mut self, _sign_in: Option<(&str, &str)>) {}

    /// What of the live channel is kept, to go back in. `None` when nothing live plays, or it hasn't started.
    fn live(&self) -> Option<LiveWindow> {
        None
    }

    /// Ends playback and lets go of the picture.
    fn stop(&mut self);

    /// Whether anyone can see the picture. While nobody can, it isn't decoded and the sound goes on.
    fn seen(&mut self, _seen: bool) {}

    /// Where it is: cheap, read on every look.
    fn status(&self) -> Status;

    /// Everything the controls show.
    fn snapshot(&self) -> Snapshot {
        let status = self.status();
        Snapshot {
            position: status.position,
            duration: status.duration,
            state: status.state,
            speed: self.speed(),
            audio: self.tracks(Kind::Audio),
            subtitles: self.tracks(Kind::Subtitles),
            chapters: self.chapters(),
            ..Snapshot::default()
        }
    }

    /// Whether something that [`Engine::snapshot`] holds changed since this was last asked. An engine that can't tell
    /// says `true`.
    fn changed(&mut self) -> bool {
        true
    }

    fn play(&mut self);
    fn pause(&mut self);
    fn seek(&mut self, seconds: f64);
    fn mute(&mut self, muted: bool);

    /// Pauses, and moves one picture on, or back.
    fn step_frame(&mut self, _forward: bool) {}

    /// Moves by a number of seconds, back when it's negative, and stays inside the film.
    fn step(&mut self, by: f64) {
        let status = self.status();
        let end = status.duration.unwrap_or(f64::MAX);
        self.seek((status.position + by).clamp(0.0, end));
    }

    /// The tracks of one kind, once what was opened has loaded.
    fn tracks(&self, _kind: Kind) -> Vec<Track> {
        Vec::new()
    }

    /// Chooses a track, or `None` for no subtitles, or for the film's own choice of sound.
    fn select(&mut self, _kind: Kind, _track: Option<i64>) {}

    /// 1 is normal. Kept for the next thing opened.
    fn speed(&self) -> f64 {
        1.0
    }

    fn set_speed(&mut self, _speed: f64) {}

    /// The equaliser on a film's sound, or `None` for the sound as it is.
    fn set_equalizer(&mut self, _equalizer: Option<witty_player::Equalizer>) {}

    /// From 0 to 1, apart from [`Engine::mute`].
    fn volume(&self) -> f64 {
        1.0
    }

    fn set_volume(&mut self, _volume: f64) {}

    fn chapters(&self) -> Vec<Chapter> {
        Vec::new()
    }

    /// Called once, with what wakes the window from any thread: on a new picture, and when the snapshot changed.
    fn wake_with(&mut self, _wake: Box<dyn Fn() + Send + Sync>) {}

    /// Whether a new picture is waiting, so the window should draw. Costs nothing.
    fn waiting(&self) -> bool {
        false
    }

    /// The newest picture, placed as the viewer asked.
    fn frame(&mut self) -> Option<Video<'_>> {
        None
    }

    /// The subtitles to show now.
    fn cues(&self) -> Vec<Cue> {
        Vec::new()
    }

    fn stats(&self) -> Option<Stats> {
        None
    }

    /// The range of the picture that was last handed over.
    fn range(&self) -> crate::system::Range {
        crate::system::Range::Sdr
    }

    /// Each of these says whether the engine does it.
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

mod wmp;
pub use wmp::Wmp;
mod sound;
pub use sound::Heard;
