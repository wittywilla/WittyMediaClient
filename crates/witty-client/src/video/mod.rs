//! The video controls that are drawn and decided by the client: what is kept about how a viewer likes to watch, the
//! settings pages, quality, skipping, content filters, scenes, "How this is playing", and the keys.
//!
//! None of it decodes anything. What it needs from whatever plays is [`crate::engine::Engine`]: one snapshot to read and
//! a few commands; what an engine can't do yet it says in `Engine::features`, and the choices are kept to apply when it
//! can. See "Video controls" in docs/RUST-REBUILD.md.

// TEMPORARY while the controls are being wired in.
#![allow(dead_code)]

pub mod filters;
pub mod info;
pub mod pages;
pub mod quality;
pub mod segments;
pub mod shortcuts;
pub mod viewing;

use std::time::{Duration, Instant};

use witty_client_api::types::{Playback, PlaybackMethod, Stereo3d};

use self::filters::{Effect, Filterer};
use self::quality::{Guard, Quality};
use self::segments::{Decision, Prompt, Skipper};
use self::viewing::{Kept, Picture, Scope};
use crate::engine::{Fit, ThreeD};

/// How the server is sending a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Direct,
    Remux,
    Transcode,
    /// A kind of playing a newer server has.
    Other,
}

impl Method {
    pub const fn words(self) -> &'static str {
        match self {
            Self::Direct => "Direct play: the file is sent as it is",
            Self::Remux => "Rewrapped: the picture is sent as it is, in a new wrapper",
            Self::Transcode => "Converted by the server",
            Self::Other => "Another way the server has",
        }
    }
}

/// A named place in the film.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub start: f64,
    pub end: f64,
    pub title: Option<String>,
}

impl Scene {
    pub fn words(&self, at: usize) -> String {
        match self.title.as_deref().map(str::trim).filter(|title| !title.is_empty()) {
            Some(title) => title.to_owned(),
            None => format!("Scene {}", at + 1),
        }
    }
}

/// What the server said about this playing.
#[derive(Clone, Debug, PartialEq)]
pub struct Served {
    pub method: Method,
    /// `(code, words)`.
    pub reasons: Vec<(String, String)>,
    pub route: Option<String>,
    pub stereo3d: Option<Stereo3d>,
    /// The shape the file says, such as `16:9`.
    pub aspect: Option<String>,
    pub scenes: Vec<Scene>,
    /// Where what plays next may be offered from, in seconds: the start of the credits.
    pub next_at: Option<f64>,
    /// Whether this is a copy on this device.
    pub local: bool,
}

impl Served {
    pub fn of(playback: &Playback) -> Self {
        let mut scenes: Vec<Scene> = playback
            .chapters
            .iter()
            .filter(|chapter| chapter.start_ms >= 0 && chapter.end_ms > chapter.start_ms)
            .map(|chapter| Scene {
                start: chapter.start_ms as f64 / 1000.0,
                end: chapter.end_ms as f64 / 1000.0,
                title: chapter.title.clone(),
            })
            .collect();
        scenes.sort_by(|a, b| a.start.total_cmp(&b.start));
        Self {
            method: match playback.method {
                PlaybackMethod::Direct => Method::Direct,
                PlaybackMethod::Remux => Method::Remux,
                PlaybackMethod::Transcode => Method::Transcode,
                PlaybackMethod::Unknown => Method::Other,
            },
            reasons: playback.reasons.iter().map(|why| (why.code.clone(), why.detail.clone())).collect(),
            route: playback.route.clone(),
            stereo3d: playback.stereo3d,
            aspect: playback.aspect_ratio.clone(),
            scenes,
            next_at: playback.next.as_ref().and_then(|next| next.show_at_ms).map(|at| at as f64 / 1000.0),
            local: false,
        }
    }

    /// The scene a place is in.
    pub fn scene_at(&self, position: f64) -> Option<usize> {
        self.scenes.iter().rposition(|scene| scene.start <= position + 0.001)
    }
}

/// What the player is asked to look like, kept to send again when it is not the same as what was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    pub picture: Picture,
}

/// Everything the client keeps about one playing of a video, beside the engine's own state.
#[derive(Clone, Debug)]
pub struct Session {
    pub served: Served,
    pub skipper: Skipper,
    pub filterer: Filterer,
    pub guard: Guard,
    /// The page of the settings sheet that is open, and which titles a choice made there is for.
    pub page: pages::Page,
    pub scope: Scope,
    /// What is on screen about skipping: the button, and what the filters just did.
    pub prompt: Option<Prompt>,
    pub note: Option<(String, Instant)>,
    /// Sound is off for a scene the filters mute.
    pub muted: bool,
    /// The on-screen remote is up.
    pub remote: bool,
    /// Playing in the corner of the page.
    pub corner: bool,
    /// What the engine was last asked to look like.
    pub sent: Option<Picture>,
    /// The request this playing was made with: quality, and whether one eye of a 3D picture.
    pub asked: Request,
}

/// What a playing is asked for from the server, and so what a change of means asking again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub quality: Quality,
    pub flatten: bool,
}

/// How long what the filters say stays on the screen.
const NOTE_STAYS: Duration = Duration::from_secs(4);

impl Session {
    pub fn open(playback: &Playback, kept: &Kept, item: &str, local: bool) -> Self {
        let mut served = Served::of(playback);
        served.local = local;
        let mine = kept.of(item);
        Self {
            served,
            skipper: Skipper::new(segments::convert(&playback.segments)),
            filterer: Filterer::new(filters::convert(playback.filters.as_deref())),
            guard: Guard::new(mine.quality),
            page: pages::Page::Menu,
            scope: Scope::Everything,
            prompt: None,
            note: None,
            muted: false,
            remote: false,
            corner: false,
            sent: None,
            asked: Self::request(mine),
        }
    }

    /// What asking for a title this way means.
    pub const fn request(picture: Picture) -> Request {
        Request { quality: picture.quality, flatten: matches!(picture.three_d, ThreeD::Flat) }
    }

    /// Whether choices made now need the playback asked for again, and what to ask for.
    pub fn replay(&self, picture: Picture) -> Option<Request> {
        let wanted = Self::request(picture);
        (wanted != self.asked).then_some(wanted)
    }

    /// What the engine is to be told about the picture, when it isn't what it was last told.
    pub fn picture_to_send(&mut self, picture: Picture) -> Option<Picture> {
        (self.sent != Some(picture)).then(|| {
            self.sent = Some(picture);
            picture
        })
    }

    /// Looks at the film's place, and says what to do about it. `playing` is whether it is going.
    pub fn look(&mut self, position: f64, playing: bool, kept: &Kept, now: Instant) -> Looked {
        let mut looked = Looked::default();
        if self.note.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.note = None;
        }
        self.skipper.expire(now);
        match self.skipper.decide(position, playing, &kept.skips) {
            Decision::Nothing => self.prompt = None,
            Decision::Prompt(prompt) => self.prompt = Some(prompt),
            Decision::Jump(prompt) => {
                self.skipper.skipped(&prompt, position, now);
                looked.jump = Some(prompt.to);
                self.prompt = None;
            }
        }
        let Effect { mute, skip_to, note } = self.filterer.at(position, &kept.filters);
        if let Some(to) = skip_to.filter(|to| *to > position) {
            looked.jump = Some(looked.jump.map_or(to, |jump| jump.max(to)));
        }
        if note.is_some() {
            self.note = note.map(|words| (words, now + NOTE_STAYS));
        }
        looked.mute = (mute != self.muted).then_some(mute);
        self.muted = mute;
        looked
    }

    /// How long until this needs looking at again, from where the film is.
    pub fn next_moment(&self, position: f64, speed: f64, now: Instant, kept: &Kept) -> Option<Duration> {
        let note = self.note.as_ref().map(|(_, until)| until.saturating_duration_since(now));
        [
            self.skipper.next_moment(position, speed, now, &kept.skips),
            self.filterer.next_moment(position, speed, &kept.filters),
            note,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// This is the playing a replay asked for: what it was asked at is what the guard is at now.
    pub fn resume_at(&mut self, quality: Quality, at: f64) {
        self.guard = Guard::lowered(self.guard.chosen(), quality, at);
        self.asked.quality = quality;
    }

    /// The stretches the title marks, as parts of the way, for the seek bar.
    pub fn spans(&self, duration: f64) -> Vec<(f32, f32)> {
        if duration <= 0.0 {
            return Vec::new();
        }
        let part = |at: f64| (at / duration).clamp(0.0, 1.0) as f32;
        self.skipper.segs().iter().map(|seg| (part(seg.start), part(seg.end))).collect()
    }

    /// The scene a place is in, in words.
    pub fn scene_words(&self, position: f64) -> Option<String> {
        self.served.scene_at(position).and_then(|at| self.served.scenes.get(at).map(|scene| scene.words(at)))
    }

    /// The seek bar's marks: the scenes' starts, as a part of the way, and the marked stretches.
    pub fn marks(&self, duration: f64) -> Vec<f32> {
        if duration <= 0.0 {
            return Vec::new();
        }
        self.served.scenes.iter().skip(1).map(|scene| (scene.start / duration).clamp(0.0, 1.0) as f32).collect()
    }
}

/// What looking at the film's place asks to be done.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looked {
    /// Go to this second.
    pub jump: Option<f64>,
    /// Sound goes off (`true`) or comes back (`false`).
    pub mute: Option<bool>,
}

#[cfg(test)]
impl Session {
    /// A playing with nothing marked, for tests of what is around it.
    pub fn plain() -> Self {
        Self {
            served: Served {
                method: Method::Direct,
                reasons: Vec::new(),
                route: None,
                stereo3d: None,
                aspect: None,
                scenes: Vec::new(),
                next_at: None,
                local: false,
            },
            skipper: Skipper::default(),
            filterer: Filterer::new(Vec::new()),
            guard: Guard::new(Quality::Auto),
            page: pages::Page::Menu,
            scope: Scope::Everything,
            prompt: None,
            note: None,
            muted: false,
            remote: false,
            corner: false,
            sent: None,
            asked: Request { quality: Quality::Auto, flatten: false },
        }
    }
}

/// The next fit: for the key that goes round them.
pub const fn next_fit(fit: Fit) -> Fit {
    match fit {
        Fit::Whole => Fit::Fill,
        Fit::Fill => Fit::Stretch,
        Fit::Stretch => Fit::Whole,
    }
}

/// The next zoom step.
pub fn next_zoom(zoom: u16) -> u16 {
    let at = viewing::ZOOMS.iter().position(|step| *step >= zoom).unwrap_or(0);
    viewing::ZOOMS[(at + 1) % viewing::ZOOMS.len()]
}

#[cfg(test)]
mod tests;
