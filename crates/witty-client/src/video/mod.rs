//! The video controls that are drawn and decided by the client: what is kept about how a viewer likes to watch, the
//! settings pages, quality, skipping, content filters, scenes, "How this is playing", and the keys.
//!
//! None of it decodes anything. What it needs from whatever plays is [`crate::engine::Engine`]: one snapshot to read and
//! a few commands; what an engine can't do yet it says in `Engine::features`, and the choices are kept to apply when it
//! can. See "Video controls" in docs/RUST-REBUILD.md.

pub mod around;
pub mod equalizer;
pub mod filters;
pub mod info;
pub mod limit;
pub mod mend;
pub mod pace;
pub mod pages;
pub mod quality;
pub mod segments;
pub mod shortcuts;
pub mod sidecar;
pub mod sleep;
pub mod viewing;

use std::time::{Duration, Instant};

use witty_client_api::types::{Playback, PlaybackMethod, Stereo3d};

use self::filters::{Effect, Filterer, Rules};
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
    /// The number of its picture on the server, when there is one.
    pub picture: Option<String>,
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
    /// The sound and the subtitles the server chose, by its numbers.
    pub audio: Option<i32>,
    pub subtitles: Option<i32>,
    /// The file as it lies in the library, which may not be what arrives.
    pub source: Option<witty_client_api::types::PlaybackSource>,
    /// The sizes the server can convert this title to, as (lines, kbit/s). Empty when it says none.
    pub ladder: Vec<(u32, u32)>,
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
                picture: chapter.picture.clone(),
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
            audio: playback.audio_track,
            subtitles: playback.subtitle_track,
            source: playback.source.clone(),
            ladder: playback
                .ladder
                .iter()
                .flatten()
                .filter_map(|rung| Some((u32::try_from(rung.height).ok()?, u32::try_from(rung.bitrate_kbps).ok()?)))
                .collect(),
        }
    }

    /// The scene a place is in.
    pub fn scene_at(&self, position: f64) -> Option<usize> {
        self.scenes.iter().rposition(|scene| scene.start <= position + 0.001)
    }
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
    /// Sound is off for a part the filters mute or skip.
    pub muted: bool,
    /// The picture is away for a part the filters skip, until the player has left it.
    pub hidden: bool,
    /// The kinds of content the filters warn of here, in words.
    pub warning: Option<String>,
    /// Where the player was last sent, which it may not have got to yet.
    pub sent_to: Option<Sent>,
    /// Where the filters last sent it, and when: it isn't asked again at once.
    pub filtered_to: Option<(f64, Instant)>,
    /// When what the filters do is next to be looked at.
    pub filter_at: Option<Instant>,
    /// Whether whoever watches may choose the filters: not a child, nor a guest.
    pub chooses: bool,
    /// The on-screen remote is up.
    pub remote: bool,
    /// Playing in the corner of the page.
    pub corner: bool,
    /// What the engine was last asked to look like.
    pub sent: Option<Picture>,
    /// Subtitles the client reads itself: whose they are, and the lines once they came.
    pub beside: Option<Beside>,
    /// The subtitles inside the film as they showed, each with the place it came at, to show them later than that.
    pub heard: std::collections::VecDeque<(f64, Vec<String>)>,
    /// What is looked for in the subtitles.
    pub find: String,
    /// What the server says of its work on this title, and whether it keeps up.
    pub work: Option<witty_client_api::types::PlaybackWork>,
    /// Why it stopped, while it is being started again or waits for the person.
    pub trouble: Option<Trouble>,
    /// Waiting for data now, and since when.
    pub waiting: Option<Instant>,
    /// When the server last said that it is converting this.
    pub making: Option<Instant>,
    /// What is waited for is still being converted.
    pub preparing: bool,
    /// Whether a picture has come.
    pub blank: mend::Blank,
    /// It came to its end, and stays on the screen with what to watch next.
    pub over: Option<Over>,
    /// Something else to watch, offered near the end of a title with nothing after it, and whether it was asked for.
    pub suggest: Option<Over>,
    pub suggested: bool,
    /// Where the knob of the seek bar is held, in seconds.
    pub held: Option<f64>,
    /// The film was playing when the scenes were opened, so it goes on when one is chosen or they are closed.
    pub paused_for_scenes: bool,
    /// How long the controls stay when nobody uses them.
    pub stay: Duration,
    /// The last place it was seen playing at, which a player that failed no longer knows.
    pub place: f64,
    /// Whether it is on a screen that turns.
    pub turns: bool,
    /// Whether picture in picture can be asked for by a button.
    pub pip: bool,
    /// The film can be handed to the system's player, for AirPlay.
    pub airplay: bool,
    /// The request this playing was made with: quality, and whether one eye of a 3D picture.
    pub asked: Request,
}

/// Subtitles beside the film.
#[derive(Clone, Debug)]
pub struct Beside {
    /// The server's number of the track.
    pub track: i32,
    /// `None` until they came.
    pub lines: Option<std::sync::Arc<sidecar::Lines>>,
}

/// A title that stopped by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub cause: mend::Cause,
    /// What the player or the server said, for the log's reader.
    pub detail: Option<String>,
    /// It is being started again by itself; otherwise the person is asked.
    pub trying: bool,
}

/// A title that ended with nothing after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Over {
    /// Why these are offered: "Because you watched…", or nothing.
    pub because: String,
    /// The number, title and picture of each.
    pub next: Vec<Offered>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offered {
    pub item: String,
    pub title: String,
    pub line: Option<String>,
    pub picture: Option<String>,
}

/// What a playing is asked for from the server, and so what a change of means asking again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub quality: Quality,
    pub flatten: bool,
    /// The server's numbers of the sound and the subtitles, when they were chosen and only it can switch to them.
    pub audio: Option<i32>,
    pub subtitles: Option<i32>,
    pub streaming: viewing::Streaming,
    /// Whether to time the connection first.
    pub measure: bool,
    /// Convert it whatever this device could play: it couldn't be played as it was.
    pub transcode: bool,
}

/// What plays next is offered this long before the end, where the server names no place for it.
pub const OFFER_BEFORE_END: f64 = 30.0;

/// How long the controls stay when nobody uses them, unless something else was chosen.
#[cfg(test)]
const CONTROLS_STAY: Duration = Duration::from_secs(4);

const SKIPPED: &str = "Part skipped";
const MUTED: &str = "Part muted";

/// How long a player that was sent somewhere may take to get there.
const ON_ITS_WAY: Duration = Duration::from_secs(10);
/// How long the filters wait before they send it to the same place again.
const SENT_AGAIN: Duration = Duration::from_secs(2);
/// How soon to look again while it is on its way.
const CLOSE: Duration = Duration::from_millis(100);

/// How long what the filters say stays on the screen.
const NOTE_STAYS: Duration = Duration::from_secs(4);

impl Session {
    /// `rules`: the profile's content filters.
    pub fn open(playback: &Playback, kept: &Kept, item: &str, local: bool, rules: Rules) -> Self {
        let mut served = Served::of(playback);
        served.local = local;
        let mine = kept.of(item);
        Self {
            served,
            skipper: Skipper::new(segments::convert(&playback.segments)),
            filterer: Filterer::new(filters::convert(playback.filters.as_deref()), rules),
            guard: Guard::new(mine.quality),
            page: pages::Page::Menu,
            scope: Scope::Everything,
            prompt: None,
            note: None,
            muted: false,
            hidden: false,
            warning: None,
            sent_to: None,
            filtered_to: None,
            filter_at: None,
            chooses: false,
            remote: false,
            corner: false,
            sent: None,
            beside: None,
            heard: std::collections::VecDeque::new(),
            find: String::new(),
            work: None,
            trouble: None,
            waiting: None,
            making: None,
            preparing: false,
            blank: mend::Blank::default(),
            over: None,
            suggest: None,
            suggested: false,
            held: None,
            paused_for_scenes: false,
            stay: mine.stay(),
            place: playback.position_ms as f64 / 1000.0,
            turns: false,
            pip: false,
            airplay: false,
            asked: Self::request(mine, kept),
        }
    }

    /// What asking for a title this way means.
    pub const fn request(picture: Picture, kept: &Kept) -> Request {
        Request {
            quality: picture.quality,
            flatten: matches!(picture.three_d, ThreeD::Flat),
            audio: None,
            subtitles: None,
            streaming: kept.streaming,
            measure: kept.measure,
            transcode: false,
        }
    }

    /// Whether choices made now need the playback asked for again, and what to ask for.
    pub fn replay(&self, picture: Picture, kept: &Kept) -> Option<Request> {
        let wanted =
            Request { audio: self.asked.audio, subtitles: self.asked.subtitles, ..Self::request(picture, kept) };
        // Timing the connection is for the next title.
        let wanted = Request { measure: self.asked.measure, transcode: self.asked.transcode, ..wanted };
        (wanted != self.asked).then_some(wanted)
    }

    /// What the engine is to be told about the picture, when it isn't what it was last told.
    pub fn picture_to_send(&mut self, picture: Picture) -> Option<Picture> {
        (self.sent != Some(picture)).then(|| {
            self.sent = Some(picture);
            picture
        })
    }

    /// The subtitles' words to show at a place: those that come beside the film, or those inside it, `delay`
    /// milliseconds later. Those inside can't be had before their time.
    pub fn said(&mut self, inside: Vec<String>, position: f64, delay: i32) -> Vec<String> {
        if let Some(beside) = &self.beside {
            return beside.lines.as_ref().map(|lines| lines.at(position, i64::from(delay))).unwrap_or_default();
        }
        if delay <= 0 {
            self.heard.clear();
            return inside;
        }
        // Someone went back, or far on.
        if self.heard.back().is_some_and(|(at, _)| position < *at || position > at + 60.0) {
            self.heard.clear();
        }
        if self.heard.back().is_none_or(|(_, words)| *words != inside) {
            self.heard.push_back((position, inside));
        }
        let then = position - f64::from(delay) / 1000.0;
        while self.heard.get(1).is_some_and(|(at, _)| *at <= then) {
            self.heard.pop_front();
        }
        self.heard.front().filter(|(at, _)| *at <= then).map(|(_, words)| words.clone()).unwrap_or_default()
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
        looked
    }

    /// The player was sent to a place. Until it is there, what the filters do there is done already.
    pub fn sent(&mut self, from: f64, to: f64, now: Instant) {
        self.sent_to = Some(Sent { from, to, at: now });
        self.filter_at = Some(now);
    }

    /// What the filters do at a place, and at the one the player is on its way to.
    fn effect(&mut self, position: f64, speed: f64, now: Instant) -> Effect {
        let mut effect = self.filterer.at(position, speed);
        self.sent_to.take_if(|sent| {
            (sent.to - 1.0..=sent.to + 3.0).contains(&position)
                || now.saturating_duration_since(sent.at) > ON_ITS_WAY
        });
        if let Some(sent) = self.sent_to {
            let there = self.filterer.at(sent.to, speed);
            effect.mute |= there.mute;
            effect.hide |= there.hide;
            // What it is leaving isn't jumped out of; somewhere else it came to by itself is.
            let played = now.saturating_duration_since(sent.at).as_secs_f64() * speed;
            let leaving = (sent.from - 1.0..=sent.from + played + 1.0).contains(&position);
            effect.skip_to = there.skip_to.or(effect.skip_to.filter(|_| !leaving));
        }
        effect
    }

    /// Looks at what the content filters do at the player's place, and sets when to look next. `state`: whether it can
    /// be sent on now, and is going.
    pub fn filter(
        &mut self,
        position: f64,
        speed: f64,
        duration: Option<f64>,
        (ready, going): (bool, bool),
        now: Instant,
    ) -> Filtered {
        let effect = self.effect(position, speed, now);
        let mut filtered = Filtered {
            mute: (effect.mute != self.muted).then_some(effect.mute),
            changed: effect.hide != self.hidden,
            ..Filtered::default()
        };
        (self.muted, self.hidden) = (effect.mute, effect.hide);
        if self.note.take_if(|(_, until)| *until <= now).is_some() {
            filtered.changed = true;
        }
        let warning = effect.warning();
        if warning != self.warning {
            (filtered.said, filtered.changed) = (warning.clone(), true);
            self.warning = warning;
        }
        // Never what was there: only that something was.
        if effect.mute && !effect.hide && filtered.mute == Some(true) {
            filtered.said = Some(MUTED.to_owned());
        }
        if let Some(to) = effect.skip_to.filter(|_| ready).map(|to| filters::whole(to, duration)) {
            let again = self
                .filtered_to
                .is_some_and(|(last, at)| last == to && now.saturating_duration_since(at) < SENT_AGAIN);
            if !again {
                self.filtered_to = Some((to, now));
                self.sent(position, to, now);
                filtered.jump = Some(to);
                filtered.said = Some(SKIPPED.to_owned());
            }
        }
        if let Some(words) = filtered.said.as_ref().filter(|words| [SKIPPED, MUTED].contains(&words.as_str())) {
            self.note = Some((words.clone(), now + NOTE_STAYS));
            filtered.changed = true;
        }
        let next = self.filterer.next_moment(position, speed).filter(|_| going);
        // On its way, or still in a part it was sent out of.
        let close = (self.sent_to.is_some() || ready && effect.skip_to.is_some()).then_some(CLOSE);
        let note = self.note.as_ref().map(|(_, until)| until.saturating_duration_since(now));
        self.filter_at = [next, close, note].into_iter().flatten().min().map(|wait| now + wait);
        filtered
    }

    /// Whether the picture at a place is one the filters skip.
    pub fn hides(&self, position: f64) -> bool {
        self.hidden || self.filterer.hidden(position)
    }

    /// What the filters did, or what they warn of.
    pub fn noted(&self) -> Option<&str> {
        self.note.as_ref().map(|(words, _)| words.as_str()).or(self.warning.as_deref())
    }

    /// How long until this needs looking at again, from where the film is.
    pub fn next_moment(&self, position: f64, speed: f64, now: Instant, kept: &Kept) -> Option<Duration> {
        let note = self.note.as_ref().map(|(_, until)| until.saturating_duration_since(now));
        [
            self.skipper.next_moment(position, speed, now, &kept.skips),
            note,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// This is the playing a replay asked for: what it was asked at is what the guard is at now.
    pub fn resume_at(&mut self, want: Request, at: f64) {
        self.guard = Guard::lowered(self.guard.chosen(), want.quality, at);
        self.asked = want;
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
}

/// A place the player was sent to.
#[derive(Clone, Copy, Debug)]
pub struct Sent {
    from: f64,
    to: f64,
    at: Instant,
}

/// What the content filters ask to be done.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filtered {
    /// Go to this second.
    pub jump: Option<f64>,
    /// Sound goes off (`true`) or comes back (`false`).
    pub mute: Option<bool>,
    /// What to say to a screen reader.
    pub said: Option<String>,
    /// What is on the screen changes.
    pub changed: bool,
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
                audio: None,
                subtitles: None,
                source: None,
                ladder: Vec::new(),
            },
            skipper: Skipper::default(),
            filterer: Filterer::default(),
            guard: Guard::new(Quality::Auto),
            page: pages::Page::Menu,
            scope: Scope::Everything,
            prompt: None,
            note: None,
            muted: false,
            hidden: false,
            warning: None,
            sent_to: None,
            filtered_to: None,
            filter_at: None,
            chooses: false,
            remote: false,
            corner: false,
            sent: None,
            beside: None,
            heard: std::collections::VecDeque::new(),
            find: String::new(),
            work: None,
            trouble: None,
            waiting: None,
            making: None,
            preparing: false,
            blank: mend::Blank::default(),
            over: None,
            suggest: None,
            suggested: false,
            held: None,
            paused_for_scenes: false,
            stay: CONTROLS_STAY,
            place: 0.0,
            turns: false,
            pip: false,
            airplay: false,
            asked: Self::request(Picture::default(), &Kept::default()),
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
    viewing::ZOOMS.iter().copied().find(|step| *step > zoom).unwrap_or(viewing::ZOOMS[0])
}

#[cfg(test)]
mod tests;
