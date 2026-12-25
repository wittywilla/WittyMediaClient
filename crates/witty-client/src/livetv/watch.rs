//! One channel being watched: what was asked for, where the picture is on the schedule's clock, and what the controls
//! are to show. The stream has a clock of its own; a programme started over runs that much later than it was on.

use crate::video::mend::Blank;
use std::time::{Duration, Instant};

use super::guard::{Auto, Still};
use super::{
    Allowed, Channel, Programme, Recording, Refusal, Reminder, Span, Timeline, Tuned, behind, seconds,
};
use crate::engine::{LiveWindow, State, Status};

/// How long the controls stay after the last key, and the words about a channel after it was changed.
pub const CONTROLS: Duration = Duration::from_secs(4);
pub const BANNER: Duration = Duration::from_secs(3);
/// A time this near to now is live: the picture itself is about this far behind.
pub const EDGE: f64 = 20.0;
/// How long a channel has to show its first picture.
pub const STARTS: Duration = Duration::from_secs(45);
/// Two presses of Play/Pause this close together go back to live.
pub const TWICE: Duration = Duration::from_millis(400);
/// How long the past of a stream that is let go of keeps being tuned, before its end is reached by surprise.
const BEFORE_END: f64 = 15.0;

/// Which part of a channel is watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Now,
    /// From a moment on, up to an end when only one programme was asked for.
    Past { from: i64, to: Option<i64> },
}

impl When {
    pub const fn past(self) -> bool {
        matches!(self, Self::Past { .. })
    }
}

/// Where the picture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Full,
    /// Small, over the pages, with its sound.
    Corner,
    /// In the guide's own box.
    Preview,
}

/// What is open over the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// The channels, and what is on each now and next.
    Channels,
    /// A few channels at the foot of the picture, with what is on now, next and later.
    Mini,
    /// The channels watched lately.
    Recent,
    /// More about the programme.
    Info,
    Record,
    /// What the sound, the subtitles and the quality are set to.
    Settings,
    Audio,
    Subtitles,
    Quality,
}

/// The quality that is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Auto,
    /// No taller than this.
    Height(i64),
}

impl Wish {
    pub const ALL: [Self; 5] =
        [Self::Auto, Self::Height(1080), Self::Height(720), Self::Height(540), Self::Height(360)];

    pub fn words(self) -> String {
        match self {
            Self::Auto => "Automatic".into(),
            Self::Height(height) => format!("{height}p"),
        }
    }
}

pub struct Watch {
    pub key: String,
    pub when: When,
    pub place: Place,
    /// Counts what was asked of the server, so that an answer to an older question changes nothing.
    pub serial: u64,
    /// When it was asked for, while no answer has come.
    pub asked: Option<Instant>,
    pub tuned: Option<Box<Tuned>>,
    pub refusal: Option<Refusal>,
    /// The choice of quality the stream was asked for with: leaving it has to name it.
    pub choice: String,
    pub wish: Wish,
    pub auto: Auto,
    pub still: Still,
    pub status: Status,
    pub window: Option<LiveWindow>,
    /// The picture has moved since the channel was opened.
    pub started: bool,
    /// Whether the opened stream has shown a picture yet.
    pub blank: Blank,
    /// How much later the stream's clock is than the schedule's. Known once the stream is open.
    pub lag: Option<f64>,
    /// How far the server's clock is ahead of this device's.
    pub skew: f64,
    /// Where to go once it is open, on the schedule's clock.
    pub wanted: Option<f64>,
    pub controls_until: Option<Instant>,
    pub banner_until: Option<Instant>,
    /// The channel is asked for then: each press of channel up and down puts it off.
    pub tune_at: Option<Instant>,
    pub panel: Option<Panel>,
    pub scrolled: Option<f32>,
    /// The panel was just opened, so what the last scene had is another's.
    pub fresh: bool,
    pub captions: Vec<String>,
    /// When it was last looked at, and when to look again.
    pub next_tick: Instant,
    pub paused_at: Option<Instant>,
    /// Tries to open it again by itself since it last played.
    pub retries: u32,
    /// The watching of a library title was told to the server at this moment.
    pub told: Option<Instant>,
}

impl Watch {
    pub fn new(key: &str, when: When, place: Place, wish: Wish, settled: Option<i64>) -> Self {
        let now = Instant::now();
        let auto = Auto::new(settled, now);
        let choice = match wish {
            Wish::Auto => auto.choice(),
            Wish::Height(height) => super::guard::choice(height),
        };
        Self {
            key: key.to_owned(),
            when,
            place,
            serial: 0,
            asked: None,
            tuned: None,
            refusal: None,
            choice,
            wish,
            auto,
            still: Still::default(),
            status: Status::default(),
            window: None,
            started: false,
            blank: Blank::default(),
            lag: None,
            skew: 0.0,
            wanted: None,
            controls_until: Some(now + CONTROLS),
            banner_until: Some(now + BANNER),
            tune_at: None,
            panel: None,
            scrolled: None,
            fresh: true,
            captions: Vec::new(),
            next_tick: now,
            paused_at: None,
            retries: 0,
            told: None,
        }
    }

    /// Now, by the server's clock.
    pub fn server_now(&self) -> f64 {
        seconds() + self.skew
    }

    /// The server's answer: where it plays. The clocks are set by it.
    pub fn take(&mut self, tuned: Tuned) {
        self.skew = if tuned.server_time > 0 { tuned.server_time as f64 - seconds() } else { 0.0 };
        (self.asked, self.refusal, self.started, self.window) = (None, None, false, None);
        self.blank = Blank::default();
        // What is live is on the schedule's clock already.
        self.lag = (!self.when.past()).then_some(0.0);
        self.tuned = Some(Box::new(tuned));
    }

    /// Learns where the stream begins, the first time that is known: that is the moment that was asked for.
    pub fn learn(&mut self, window: Option<LiveWindow>) {
        self.window = window;
        if let (None, Some(window), When::Past { from, .. }) = (self.lag, window, self.when)
            && window.start > 0.0
        {
            let from = self.timeline().map_or(from, |timeline| if timeline.from > 0 { timeline.from } else { from });
            self.lag = Some(window.start - from as f64);
        }
    }

    /// Where the picture is, on the schedule's clock.
    pub fn at(&self) -> f64 {
        if self.status.position <= 0.0 || self.lag.is_none() {
            return match self.when {
                When::Now => self.server_now(),
                When::Past { from, .. } => from as f64,
            };
        }
        self.status.position - self.lag.unwrap_or(0.0)
    }

    /// The stream's time for a moment of the schedule.
    pub fn stream(&self, at: f64) -> f64 {
        at + self.lag.unwrap_or(0.0)
    }

    /// What of the schedule can be gone to without asking the server.
    pub fn kept(&self) -> Option<(f64, f64)> {
        let (window, lag) = (self.window?, self.lag?);
        (window.end > window.start).then_some((window.start - lag, window.end - lag))
    }

    /// How far behind now the picture is.
    pub fn late(&self) -> f64 {
        match (self.when, self.kept()) {
            (When::Now, Some((_, end))) => (end - self.at()).max(0.0),
            (When::Now, None) => 0.0,
            (When::Past { .. }, _) => (self.server_now() - self.at()).max(0.0),
        }
    }

    pub fn behind(&self) -> Option<String> {
        behind(self.late())
    }

    pub fn timeline(&self) -> Option<&Timeline> {
        self.tuned.as_ref().and_then(|tuned| tuned.timeline.as_ref())
    }

    /// The programme the picture is in: by the channel's schedule, or by what the server said when it was tuned to.
    pub fn programme<'a>(&'a self, channel: Option<&'a Channel>) -> Option<&'a Programme> {
        let at = self.at();
        let said = self.tuned.as_ref().and_then(|tuned| tuned.now.as_ref());
        said.filter(|programme| programme.on_at(at)).or_else(|| channel?.on_at(at)).or(said)
    }

    pub fn next<'a>(&'a self, channel: Option<&'a Channel>) -> Option<&'a Programme> {
        let at = self.at();
        let end = self.programme(channel).map_or(at, |programme| programme.end as f64 - 1.0).max(at);
        let said = self.tuned.as_ref().and_then(|tuned| tuned.next.as_ref());
        said.filter(|next| next.start as f64 > at).or_else(|| channel?.after(end))
    }

    /// The break the picture is in, when it is one that can be passed over: only what was on before has an end to go to.
    pub fn break_now(&self) -> Option<Span> {
        let at = self.at();
        let found = self
            .timeline()?
            .breaks
            .iter()
            .copied()
            .find(|span| span.start as f64 <= at && at < span.end as f64 - 1.0)?;
        ((found.end as f64) < self.server_now() - EDGE).then_some(found)
    }

    /// Whether the channel can go back to the start of what is on: it keeps its past, or enough of it is here.
    pub fn starts_over(&self) -> bool {
        self.tuned.as_ref().is_some_and(|tuned| tuned.start_over)
    }

    /// What is said between programmes: that the channel is back soon, and what with. `None` while something is on.
    pub fn between(&self) -> Option<String> {
        let tuned = self.tuned.as_ref().filter(|_| !self.when.past())?;
        let at = self.at();
        let next = tuned.next.as_ref().filter(|next| next.start as f64 > at)?;
        let slate = tuned
            .screens
            .iter()
            .any(|part| part.screen == "slate" && part.start as f64 <= at && at < part.end as f64);
        let nothing = tuned.kind == "library" && tuned.now.as_ref().is_none_or(|now| !now.on_at(at));
        let when = super::wall(next.start).map(|when| format!(" at {when}")).unwrap_or_default();
        (slate || nothing).then(|| format!("We'll be right back. Next: {}{when}", next.title))
    }

    /// The words about what is next, while they are up.
    pub fn up_next(&self) -> bool {
        let Some(up) = self.tuned.as_ref().and_then(|tuned| tuned.up_next.as_ref()) else { return false };
        let at = self.at();
        // Not over a picture that says it already.
        !up.squeezed(at) && up.at.iter().any(|from| *from as f64 <= at && at < (from + up.sec) as f64)
    }

    /// The channel's logo over the picture is up now.
    pub fn bug(&self) -> bool {
        let Some(tuned) = &self.tuned else { return false };
        let Some(bug) = tuned.bug.as_ref().filter(|bug| bug.on) else { return false };
        let at = self.at();
        let screen = tuned
            .screens
            .iter()
            .find(|part| part.start as f64 <= at && at < part.end as f64)
            .map(|part| part.screen.as_str());
        match screen {
            Some("commercial" | "bumper") if bug.always => false,
            _ if bug.always => true,
            Some(screen) => bug.over.iter().any(|over| over == screen),
            None => false,
        }
    }

    /// The controls are up: while they are wanted, and while nothing plays.
    pub fn controls(&self) -> bool {
        self.place == Place::Full
            && self.panel.is_none()
            && self.refusal.is_none()
            && (self.controls_until.is_some() || self.status.state == State::Paused)
    }

    /// Puts the banner up for this many seconds, or until it is dismissed (0).
    pub fn banner(&mut self, seconds: i64) {
        let stays = u64::try_from(seconds).ok().filter(|seconds| *seconds > 0).unwrap_or(86_400);
        self.banner_until = Some(Instant::now() + Duration::from_secs(stays));
    }

    pub fn show(&mut self) {
        self.controls_until = Some(Instant::now() + CONTROLS);
    }

    /// The stream runs out before long, and has to be asked for again.
    pub fn runs_out(&self) -> bool {
        self.tuned.as_ref().is_some_and(|tuned| {
            tuned.until > 0 && tuned.until as f64 - self.server_now() < BEFORE_END && !self.when.past()
        })
    }

    /// Still on its way after too long.
    pub fn too_late(&self, now: Instant) -> bool {
        !self.started && self.refusal.is_none() && self.asked.is_some_and(|asked| now.duration_since(asked) > STARTS)
    }

    /// When to look at it next: often while something moves on the screen, rarely when nothing does.
    pub fn due(&self, now: Instant) -> Instant {
        let ends = [self.controls_until, self.banner_until].into_iter().flatten().min();
        let every = if self.refusal.is_some() {
            Duration::from_secs(3600)
        } else if self.place == Place::Full && !self.started {
            Duration::from_millis(500)
        } else {
            Duration::from_secs(1)
        };
        (now + every).min(ends.unwrap_or(now + every)).max(now + Duration::from_millis(100))
    }
}

/// What the app has of live TV, beside the channel that is on.
pub struct Tv {
    /// This player's name with the server, the same for as long as the app runs.
    pub viewer: String,
    pub watch: Option<Box<Watch>>,
    /// Counts the questions asked, so that a late answer is known for one.
    pub serial: u64,
    /// What this profile may watch, and since when that is known. None: nothing is, so nothing plays.
    pub allowed: Option<Allowed>,
    pub asking: bool,
    /// What was to be watched when that wasn't known yet.
    pub wanted: Option<(String, When, Place)>,
    /// The channels of the set that was chosen, and what is on each for the next hours.
    pub channels: Vec<Channel>,
    pub listed: Option<Instant>,
    pub listing: bool,
    /// The server has been asked which set this person chose, since the channels panel was last opened.
    pub set_asked: bool,
    pub list_problem: Option<String>,
    pub sets: Vec<(String, String)>,
    /// The sets are shown in place of the channels.
    pub picking: bool,
    /// The channel watched before this one.
    pub last: Option<String>,
    /// Any channel is wanted, once it is known which there are.
    pub first: bool,
    /// Channel up and down were pressed, so the next one opened waits for the pressing to stop.
    pub zapping: bool,
    /// The guide is on its way with the channel going on for its box.
    pub to_guide: Option<Instant>,
    /// How far the wheel or a finger has gone towards the next channel, and whether this touch has already changed it.
    pub rolled: f32,
    pub swiped: bool,
    pub rolled_at: Option<Instant>,
    /// The number being typed, and when the last of it was.
    pub typed: String,
    pub typed_at: Option<Instant>,
    pub recordings: Vec<Recording>,
    pub options: Options,
    pub reminders: Vec<Reminder>,
    /// The person's settings of the TV module, for the look of what the app draws.
    pub own: serde_json::Map<String, serde_json::Value>,
    /// What was typed to find a channel in the list over the picture.
    pub find: String,
    /// The TV module's settings are open: what they change is read again when they close.
    pub settings_open: bool,
    /// Nothing of the app is seen.
    pub hidden: bool,
    pub reminded: Option<Instant>,
    pub dismissed: std::collections::HashSet<i64>,
    /// The reminder on the screen.
    pub card: Option<Reminder>,
    pub hushed: bool,
    /// The channel the highlight in the guide is on, and since when.
    pub over: Option<(String, Instant)>,
    /// Where focus goes in the guide once it shows other times: the channel, the time, and the time the guide began at
    /// before.
    pub land: Option<Land>,
    pub minute: Option<Instant>,
    /// The buttons the app put on the guide, in order.
    pub nodes: Vec<witty_scene::NodeId>,
    /// The tools the guide's page has, offered from its menu.
    pub tools: Vec<(String, witty_page::Deed)>,
    /// What has focus.
    pub focused: Option<witty_scene::NodeId>,
    /// The channel stopped because the app went out of sight, and is to come back with it.
    pub away: bool,
    pub paused: Option<Instant>,
    /// The timeline was asked for of the programme that starts then.
    pub timed: i64,
}

/// Where the highlight goes when the guide has moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Land {
    pub channel: String,
    pub at: i64,
    /// Where the guide began when it was asked to move. None: it goes there as soon as there is a guide.
    pub from: Option<i64>,
}

/// How a programme is to be recorded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub early: i64,
    pub late: i64,
    pub keep: i64,
    pub new_only: bool,
    pub any_channel: bool,
}

pub const PADDING: [i64; 8] = [0, 1, 2, 5, 10, 15, 30, 60];
pub const KEEP: [i64; 7] = [0, 1, 2, 3, 5, 10, 20];

/// The choice after this one, round to the first.
pub fn next_of(choices: &[i64], now: i64) -> i64 {
    let at = choices.iter().position(|choice| *choice == now).map_or(0, |at| (at + 1) % choices.len());
    choices[at]
}

impl Tv {
    pub fn new() -> Self {
        // Only this run of the app has to be told from others, so the time and the process say enough.
        let viewer = format!("app-{:x}-{:x}", std::process::id(), (seconds() * 1000.0) as u64);
        Self {
            viewer,
            watch: None,
            serial: 0,
            allowed: None,
            asking: false,
            wanted: None,
            channels: Vec::new(),
            listed: None,
            listing: false,
            first: false,
            set_asked: false,
            list_problem: None,
            sets: Vec::new(),
            picking: false,
            last: None,
            zapping: false,
            to_guide: None,
            rolled: 0.0,
            swiped: false,
            rolled_at: None,
            typed: String::new(),
            typed_at: None,
            recordings: Vec::new(),
            options: Options::default(),
            reminders: Vec::new(),
            own: serde_json::Map::new(),
            find: String::new(),
            settings_open: false,
            hidden: false,
            reminded: None,
            dismissed: std::collections::HashSet::new(),
            card: None,
            hushed: false,
            over: None,
            land: None,
            minute: None,
            nodes: Vec::new(),
            tools: Vec::new(),
            focused: None,
            away: false,
            paused: None,
            timed: 0,
        }
    }

    pub fn channel(&self, key: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.key == key)
    }

    pub fn place(&self) -> Option<Place> {
        self.watch.as_ref().map(|watch| watch.place)
    }

    /// The recording there is, or will be, of what is on.
    pub fn recording(&self) -> Option<&Recording> {
        let watch = self.watch.as_ref()?;
        let now = watch.programme(self.channel(&watch.key))?;
        self.recordings.iter().find(|recording| recording.covers(&watch.key, now))
    }

    /// The reminder of what comes next on the channel that is on.
    pub fn reminder(&self) -> Option<&Reminder> {
        let watch = self.watch.as_ref()?;
        let next = watch.next(self.channel(&watch.key))?;
        self.reminders.iter().find(|one| one.channel == watch.key && one.start == next.start)
    }

    /// The reminder to show now: from a minute before the programme starts until it is over, or an hour after it began
    /// where its end isn't known.
    pub fn due(&self, now: f64) -> Option<&Reminder> {
        self.reminders.iter().find(|one| {
            let end = if one.end > one.start { one.end } else { one.start + 3600 };
            !self.dismissed.contains(&one.id) && one.start as f64 - 60.0 <= now && now < end as f64
        })
    }
}
