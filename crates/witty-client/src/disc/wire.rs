//! What a disc module answers and takes, as far as this player reads it. The contract is WittyDisc's
//! `disc-playback.openapi.json`; what is left out of an answer has its plain default here.

use serde::{Deserialize, Serialize};

/// What the player shows right now.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Presentation {
    /// `menu`, `title` or `stop`.
    pub kind: Kind,
    /// Counts presentations, so a new one is told from a repeat.
    pub serial: i64,
    /// Why, for a stop.
    pub reason: String,
    pub media: Option<Media>,
    pub menu: Option<Menu>,
    pub title: Option<Title>,
    /// The disc's own clock runs: a `tick` is sent once it is over.
    pub timer_sec: f64,
    /// A button of the disc held the picture, or let it go on.
    pub pause: Option<bool>,
    pub bdj: Option<Bdj>,
    /// The song beside the picture: its stream is [`Answer::music`], and this says whether it starts over at its end.
    pub music: Option<Media>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Menu,
    Title,
    #[default]
    #[serde(other)]
    Stop,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Media {
    /// `clip` or `none`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Names the clip's stream.
    pub token: String,
    #[serde(rename = "loop")]
    pub looping: bool,
    pub duration_sec: f64,
    /// How long the last picture is held after the clip; below zero until the viewer acts.
    pub still_sec: f64,
    /// Where the stream begins, when that isn't where the title was asked to start.
    pub start_at: Option<f64>,
}

impl Media {
    pub fn is_clip(&self) -> bool {
        self.kind == "clip"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Menu {
    pub width: f64,
    pub height: f64,
    pub aspect: String,
    pub buttons: Vec<Button>,
    pub selected: i64,
    /// Names its pictures.
    pub art: i64,
    pub has_overlay: bool,
    pub has_highlights: bool,
    pub buttons_from_sec: f64,
    pub buttons_until_sec: f64,
    /// The button the disc presses by itself, `action_at_sec` into the clip. 0: none.
    pub forced_action: i64,
    pub action_at_sec: f64,
    pub in_title: bool,
    /// Called up over a film, and put away again.
    pub popup: bool,
    pub closed: bool,
    pub user_timeout_sec: f64,
    /// A page's opening: how long each of its pictures shows, in seconds.
    pub in_effect: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Button {
    pub n: i64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub up: i64,
    pub down: i64,
    pub left: i64,
    pub right: i64,
    /// Pressed as soon as it is reached.
    pub auto: bool,
    pub lit: bool,
    pub frames: i64,
    pub fps: f64,
    /// The number key that presses it, when that isn't its own number.
    pub num: i64,
    /// One more than the sound's number; 0 is silent.
    pub sound_select: i64,
    pub sound_press: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Title {
    pub ttn: i64,
    pub duration_sec: f64,
    pub start_sec: f64,
    pub chapters: Vec<f64>,
    pub audio: Vec<Track>,
    pub subtitles: Vec<Track>,
    pub audio_stream: i64,
    /// Below zero: off.
    pub subtitle_stream: i64,
    pub frame_w: f64,
    pub frame_h: f64,
    pub aspect: String,
    /// The stream whose forced captions show with subtitles off. Below zero: none.
    pub forced_stream: i64,
    pub angle: i64,
    pub angles: i64,
    /// What the disc forbids here: seek, chapter, skip, pause, audio, subtitle, angle.
    pub locks: Vec<String>,
}

impl Default for Title {
    fn default() -> Self {
        Self {
            ttn: 0,
            duration_sec: 0.0,
            start_sec: 0.0,
            chapters: Vec::new(),
            audio: Vec::new(),
            subtitles: Vec::new(),
            audio_stream: 0,
            subtitle_stream: -1,
            frame_w: 0.0,
            frame_h: 0.0,
            aspect: String::new(),
            forced_stream: -1,
            angle: 1,
            angles: 1,
            locks: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub n: i64,
    pub language: String,
    pub codec: String,
    pub channels: i64,
    pub purpose: String,
}

/// A Blu-ray's own programs are on screen.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Bdj {
    /// Where they put the film on a frame of 1920 by 1080: x, y, width, height. Empty is all of it.
    pub video: Vec<f64>,
    pub pointer: bool,
    /// The disc's own key that may pass the short clip playing, `next` or `menu`, where its rules allow one.
    pub skip: Option<String>,
}

/// What the disc's programs did since they were last asked.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Poll {
    pub change: i64,
    pub frame: bool,
    pub presentation: Option<Presentation>,
    pub sounds: Vec<i64>,
    pub pause: Option<bool>,
    pub seek: Option<f64>,
    pub gone: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Info {
    /// `dvd` or `bluray`.
    pub kind: String,
    pub label: String,
    pub main_title: Option<i64>,
    pub titles: Vec<TitleInfo>,
    /// Plain things the viewer should know, such as a menu this can't show.
    pub notes: Vec<String>,
    pub has_menus: bool,
    #[serde(rename = "stereo3d")]
    pub stereo_3d: bool,
}

impl Info {
    /// What this kind of disc is called.
    pub fn disc(&self) -> &'static str {
        if self.is_bluray() { "Blu-ray" } else { "DVD" }
    }

    pub fn is_bluray(&self) -> bool {
        self.kind.starts_with("bluray")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TitleInfo {
    pub n: i64,
    pub main: bool,
}

/// A stream the module makes. The token names it: the same token is the same stream.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stream {
    pub url: String,
    pub token: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    pub session_id: String,
    pub presentation: Presentation,
    pub stream: Option<Stream>,
    pub info: Option<Info>,
    pub chapter_names: Option<Vec<String>>,
    pub music: Option<Stream>,
}

/// One subtitle, at its place on the title's frame.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SubEvent {
    pub start: f64,
    pub end: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub forced: bool,
    pub pic: String,
    pub text: String,
    pub color: String,
    pub size: f64,
    pub halign: i64,
    pub valign: i64,
    pub bold: bool,
    pub italic: bool,
    pub outline: String,
}

/// How a disc is started.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum Start {
    Menu {
        menu: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        vts: Option<i64>,
    },
    Title {
        ttn: i64,
        #[serde(skip_serializing_if = "Option::is_none")]
        chapter: Option<i64>,
    },
    From {
        ttn: i64,
        chapter: i64,
        sec: f64,
    },
    Item {
        ttn: i64,
        item: i64,
    },
}

impl Start {
    pub fn root_menu() -> Self {
        Self::Menu { menu: "root".into(), vts: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Open {
    pub start: Start,
    pub wide: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<i64>,
    /// The viewer turned the disc's locks off, so the module doesn't hold to them either.
    pub ignore_locks: bool,
}

/// What the viewer, or the player for them, did.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum Act {
    Press { button: i64, position_sec: f64 },
    Select { button: i64 },
    Key { key: String, position_sec: f64 },
    Ended,
    Title { ttn: i64 },
    Menu { menu: String, position_sec: f64 },
    Resume,
    Chapter { chapter: i64 },
    Audio { stream: i64, position_sec: f64 },
    Subtitle { stream: i64, on: bool },
    Angle { stream: i64, position_sec: f64 },
    Tick { position_sec: f64 },
    Pointer { x: i64, y: i64 },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_an_answer_leaves_out_has_its_plain_default() {
        let answer: Answer = serde_json::from_value(json!({
            "sessionId": "s1",
            "presentation": {"kind": "title", "serial": 4, "title": {"ttn": 0, "durationSec": 60.5},
                "media": {"type": "clip", "token": "t", "loop": false, "durationSec": 60.5, "stillSec": 0}}
        }))
        .unwrap();
        let title = answer.presentation.title.unwrap();
        assert_eq!((title.ttn, title.subtitle_stream, title.forced_stream, title.angles), (0, -1, -1, 1));
        assert!(answer.presentation.media.unwrap().is_clip());
        assert_eq!((answer.stream, answer.music), (None, None));
        let odd: Presentation = serde_json::from_value(json!({"kind": "something new"})).unwrap();
        assert_eq!(odd.kind, Kind::Stop);
    }

    #[test]
    fn what_is_sent_is_as_the_contract_has_it() {
        let sent = |act: &Act| serde_json::to_value(act).unwrap();
        assert_eq!(
            sent(&Act::Press { button: 3, position_sec: 1.5 }),
            json!({"type": "press", "button": 3, "positionSec": 1.5})
        );
        assert_eq!(sent(&Act::Ended), json!({"type": "ended"}));
        assert_eq!(
            sent(&Act::Subtitle { stream: 0, on: false }),
            json!({"type": "subtitle", "stream": 0, "on": false})
        );
        let start = |start: &Start| serde_json::to_value(start).unwrap();
        assert_eq!(start(&Start::root_menu()), json!({"mode": "menu", "menu": "root"}));
        assert_eq!(
            start(&Start::From { ttn: 1, chapter: 2, sec: 90.5 }),
            json!({"mode": "from", "ttn": 1, "chapter": 2, "sec": 90.5})
        );
    }
}
