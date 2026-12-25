//! The thread between the decoders and the sound output. It makes sound a little ahead of what is heard, sleeps in
//! between, and sleeps for good while nothing plays.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use ebur128::{EbuR128, Mode};
use wmp_media::AudioOutput;

use crate::dsp::{Eq, Limiter, MonoCheck, MusicChain, VoiceChain, from_db};
use crate::feed::{About, Feed, Loudness, Took, lock};
use crate::tempo::Tempo;
use crate::unvoice::{Timed, Unvoice};
use crate::{Leveling, Listener, Part, Parts, Role, Settings, Source, on_clock};

/// Each title has this many seconds of the output's clock to itself, so its times say which title it is.
pub(crate) const TURN: f64 = 1e6;
/// How far ahead of what is heard sound is made, in seconds. A change of the settings is heard this much later.
const AHEAD: f64 = 0.3;
/// Frames made at a time.
const BLOCK: usize = 1024;
/// Seconds of a title kept decoded, and of a part when there are several.
const KEPT: f64 = 10.0;
const KEPT_PART: f64 = 4.0;
/// How far on the change to or from a song's parts is made, to give them time to come.
const LATER: f64 = 1.5;

pub(crate) enum Order {
    Open {
        source: Source,
        start: f64,
        turn: u64,
    },
    Next(Option<(Source, f64, u64)>),
    Seek(f64),
    Parts(Option<Vec<Part>>),
    /// How loud a title is, as it was measured before, for one whose file doesn't say.
    Level(u64, Loudness),
}

/// The level ReplayGain brings songs to, in LUFS.
const REFERENCE: f64 = -18.0;
/// How much of a title has to be heard for its measure to be worth keeping: this share, or this long when its length
/// isn't known.
const HEARD: f64 = 0.6;
const HEARD_SECONDS: f64 = 120.0;

/// Titles that were measured while they played, by their turn, until the app takes them.
pub(crate) type Measures = Arc<Mutex<Vec<(u64, Loudness)>>>;

struct Meter {
    meter: EbuR128,
    frames: u64,
    rate: u32,
    duration: Option<f64>,
}

impl Meter {
    fn new(rate: u32, duration: Option<f64>) -> Option<Self> {
        let meter = EbuR128::new(2, rate, Mode::I | Mode::SAMPLE_PEAK).ok()?;
        Some(Self { meter, frames: 0, rate, duration })
    }

    fn hear(&mut self, sound: &[f32]) {
        if self.meter.add_frames_f32(sound).is_ok() {
            self.frames += sound.len() as u64 / 2;
        }
    }

    /// What it came to, when enough was heard.
    fn measured(&self) -> Option<Loudness> {
        let seconds = self.frames as f64 / f64::from(self.rate.max(1));
        let enough = self.duration.map_or(HEARD_SECONDS, |all| all * HEARD);
        let loud = self.meter.loudness_global().ok().filter(|loud| loud.is_finite() && *loud > -70.0)?;
        let peak = (0..2).filter_map(|side| self.meter.sample_peak(side).ok()).fold(0.0_f64, f64::max);
        (seconds >= enough).then(|| Loudness {
            track_db: Some((REFERENCE - loud) as f32),
            track_peak: Some(peak as f32),
            ..Loudness::default()
        })
    }
}

pub(crate) struct Title {
    pub turn: u64,
    pub about: About,
}

/// What the window reads.
#[derive(Default)]
pub(crate) struct Seen {
    /// What was asked for last, or heard last: the turn, and where in it.
    pub asked: (u64, f64),
    /// The titles being made into sound, the one that is heard first.
    pub titles: Vec<Title>,
    pub ended: bool,
    pub error: Option<String>,
    pub buffered: Option<f64>,
    pub starved: bool,
    pub stalls: u32,
    pub parts: Parts,
    pub mono: Option<bool>,
}

impl Seen {
    pub fn about(&self, turn: u64) -> Option<&About> {
        self.titles.iter().find(|title| title.turn == turn).map(|title| &title.about)
    }
}

pub(crate) struct Shared {
    pub out: Arc<AudioOutput>,
    pub seen: Mutex<Seen>,
    generation: AtomicU64,
}

#[derive(Default)]
struct Desk {
    orders: Vec<Order>,
    settings: Option<Settings>,
    listener: Option<Option<Listener>>,
    paused: bool,
    stop: bool,
}

type Bell = Arc<(Mutex<Desk>, Condvar)>;
type Wake = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;

/// The thread, for as long as something is open.
pub(crate) struct Mixer {
    pub shared: Arc<Shared>,
    desk: Bell,
}

impl Mixer {
    pub fn start(
        out: Arc<AudioOutput>,
        settings: Settings,
        listener: Option<Listener>,
        wake: Wake,
        measures: Measures,
    ) -> Result<Self, String> {
        let shared = Arc::new(Shared { out, seen: Mutex::default(), generation: AtomicU64::new(0) });
        let desk: Bell = Arc::default();
        let bench = Bench {
            rate: shared.out.sample_rate(),
            shared: shared.clone(),
            settings,
            listener,
            wake,
            now: None,
            next: None,
            leaving: None,
            change: None,
            unvoice: Unvoice::new(shared.out.sample_rate()),
            eq: None,
            voice: None,
            music: None,
            limiter: Limiter::new(shared.out.sample_rate()),
            tempo: None,
            mono: MonoCheck::default(),
            dim: 1.0,
            never: AtomicBool::new(false),
            measures,
            block: Vec::new(),
            other: Vec::new(),
            sent: Vec::new(),
        };
        let own = desk.clone();
        std::thread::Builder::new()
            .name("witty-mix".into())
            .spawn(move || bench.run(&own))
            .map_err(|error| format!("The sound couldn't be started: {error}."))?;
        Ok(Self { shared, desk })
    }

    pub fn order(&self, order: Order) {
        let place = match &order {
            Order::Open { start, turn, .. } => Some((*turn, *start)),
            Order::Seek(to) => Some((self.shared.place().0, *to)),
            _ => None,
        };
        let mut desk = lock(&self.desk.0);
        if let Some(place) = place {
            // What was made for the old place is dropped now, so that the clock can't still say it.
            let generation = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
            self.shared.out.clear(generation);
            let mut seen = lock(&self.shared.seen);
            seen.asked = place;
            seen.ended = false;
            seen.error = None;
            seen.starved = false;
        }
        if matches!(order, Order::Open { .. }) {
            desk.orders.clear();
            *lock(&self.shared.seen) = Seen { asked: place.unwrap_or_default(), ..Seen::default() };
        }
        desk.orders.push(order);
        self.desk.1.notify_all();
    }

    pub fn pause(&self, paused: bool) {
        self.shared.out.set_paused(paused);
        lock(&self.desk.0).paused = paused;
        self.desk.1.notify_all();
    }

    pub fn settings(&self, settings: Settings) {
        lock(&self.desk.0).settings = Some(settings);
        self.desk.1.notify_all();
    }

    pub fn listen(&self, listener: Option<Listener>) {
        lock(&self.desk.0).listener = Some(listener);
        self.desk.1.notify_all();
    }
}

impl Drop for Mixer {
    fn drop(&mut self) {
        lock(&self.desk.0).stop = true;
        self.desk.1.notify_all();
        self.shared.out.stop();
    }
}

/// One part of a title, or all of it.
struct Track {
    name: String,
    role: Role,
    feed: Feed,
    /// How loud it was at the end of the last block, so that a change doesn't click.
    level: f32,
}

/// One title.
struct Deck {
    turn: u64,
    source: Source,
    tracks: Vec<Track>,
    /// The place of the next frame, in seconds.
    at: f64,
    fade: f64,
    told: bool,
    /// How loud it was found to be before.
    known: Option<Loudness>,
    meter: Option<Meter>,
    measures: Measures,
}

impl Deck {
    fn new(source: Source, start: f64, fade: f64, turn: u64, rate: u32, measures: Measures) -> Self {
        let feed = Feed::new(source.clone(), start, rate, KEPT);
        let track = Track { name: String::new(), role: Role::Whole, feed, level: 1.0 };
        Self { turn, source, tracks: vec![track], at: start, fade, told: false, known: None, meter: None, measures }
    }

    /// What the file says of its loudness, or else what was measured before.
    fn loudness(&self) -> Option<Loudness> {
        let said = self.tracks.first().and_then(|track| track.feed.about())?.loudness;
        if said.track_db.is_none() && said.album_db.is_none() {
            return Some(self.known.unwrap_or(said));
        }
        Some(said)
    }

    fn is_ready(&self) -> bool {
        self.tracks.iter().all(|track| track.feed.is_ready())
    }

    fn error(&self) -> Option<String> {
        self.tracks.iter().find_map(|track| track.feed.error())
    }

    /// Frames every part has, and whether the title ends after them.
    fn waiting(&self) -> (usize, bool) {
        let each = self.tracks.iter().map(|track| track.feed.waiting());
        // Parts can be a few samples longer or shorter than each other: it ends with the first that does.
        each.fold((usize::MAX, false), |(least, ended), (frames, end)| match frames.cmp(&least) {
            std::cmp::Ordering::Less => (frames, end),
            std::cmp::Ordering::Equal => (least, ended || end),
            std::cmp::Ordering::Greater => (least, ended),
        })
    }
}

/// However a title goes, what was measured of it is kept.
impl Drop for Deck {
    fn drop(&mut self) {
        if let Some(loudness) = self.meter.as_ref().and_then(Meter::measured) {
            lock(&self.measures).push((self.turn, loudness));
        }
    }
}

/// A title on its way out, under the one that follows it.
struct Leaving {
    deck: Deck,
    frames: usize,
    done: usize,
}

/// The change to other parts of the same title, made when it gets to `at`.
struct Change {
    tracks: Vec<Track>,
    at: f64,
    parts: bool,
}

struct Bench {
    rate: u32,
    shared: Arc<Shared>,
    settings: Settings,
    listener: Option<Listener>,
    wake: Wake,
    now: Option<Deck>,
    next: Option<Deck>,
    leaving: Option<Leaving>,
    change: Option<Change>,
    unvoice: Unvoice,
    eq: Option<Eq>,
    voice: Option<VoiceChain>,
    music: Option<MusicChain>,
    limiter: Limiter,
    tempo: Option<Tempo>,
    mono: MonoCheck,
    dim: f32,
    never: AtomicBool,
    measures: Measures,
    block: Vec<f32>,
    other: Vec<f32>,
    sent: Vec<i16>,
}

/// What a round did.
enum Did {
    Made,
    /// Nothing to do for this long, or until an order comes.
    Rest(Duration),
    /// Nothing to do until an order comes.
    Idle,
}

impl Bench {
    fn run(mut self, desk: &Bell) {
        let mut idle = true;
        let mut rest = None;
        loop {
            let mut held = lock(&desk.0);
            loop {
                let asked = held.stop || !held.orders.is_empty() || held.settings.is_some() || held.listener.is_some();
                if asked || (!held.paused && !idle && rest.is_none()) {
                    break;
                }
                held = match rest.take().filter(|_| !held.paused && !idle) {
                    Some(rest) => desk.1.wait_timeout(held, rest).unwrap_or_else(PoisonError::into_inner).0,
                    None => desk.1.wait(held).unwrap_or_else(PoisonError::into_inner),
                };
            }
            if held.stop {
                return;
            }
            let orders = std::mem::take(&mut held.orders);
            if let Some(settings) = held.settings.take() {
                self.settings = settings;
            }
            if let Some(listener) = held.listener.take() {
                self.listener = listener;
            }
            let paused = held.paused;
            // Read with the desk held, so that it belongs to the orders just taken.
            let generation = self.shared.generation.load(Ordering::Acquire);
            drop(held);
            idle &= orders.is_empty();
            for order in orders {
                self.take(order);
            }
            if paused || idle {
                continue;
            }
            match self.round(generation) {
                Did::Made => rest = None,
                Did::Rest(time) => rest = Some(time),
                Did::Idle => idle = true,
            }
        }
    }

    fn told(&self) {
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Open { source, start, turn } => {
                self.now = Some(Deck::new(source, start, 0.0, turn, self.rate, self.measures.clone()));
                (self.next, self.leaving, self.change, self.tempo) = (None, None, None, None);
                self.unvoice.reset();
                self.mono = MonoCheck::default();
            }
            Order::Next(next) => {
                self.next = next
                    .map(|(source, fade, turn)| Deck::new(source, 0.0, fade, turn, self.rate, self.measures.clone()));
            }
            Order::Seek(to) => {
                (self.leaving, self.tempo) = (None, None);
                self.unvoice.reset();
                let Some(now) = &mut self.now else { return };
                let mut seen = lock(&self.shared.seen);
                // The end of one title can be heard while the next is being made already: that one starts then.
                let to = if seen.asked.0 == now.turn { to } else { 0.0 };
                seen.asked = (now.turn, to);
                drop(seen);
                now.at = to;
                for track in &now.tracks {
                    track.feed.seek(to);
                }
                if let Some(change) = &mut self.change {
                    change.at = to + LATER;
                    for track in &change.tracks {
                        track.feed.seek(change.at);
                    }
                }
            }
            Order::Level(turn, loudness) => {
                for deck in self.now.iter_mut().chain(&mut self.next).filter(|deck| deck.turn == turn) {
                    deck.known = Some(loudness);
                }
            }
            Order::Parts(parts) => {
                let Some(now) = &self.now else { return };
                let whole = now.tracks.iter().all(|track| track.name.is_empty());
                if parts.is_none() && whole {
                    self.change = None;
                    lock(&self.shared.seen).parts = Parts::Whole;
                    return;
                }
                let at = now.at + LATER;
                let fresh = |name: String, role, source, kept| Track {
                    level: self.level(&name),
                    feed: Feed::new(source, at, self.rate, kept),
                    name,
                    role,
                };
                let playing = parts.is_some();
                let tracks = match parts {
                    Some(parts) => {
                        parts.into_iter().map(|part| fresh(part.name, part.role, part.source, KEPT_PART)).collect()
                    }
                    None => vec![fresh(String::new(), Role::Whole, now.source.clone(), KEPT)],
                };
                self.change = Some(Change { tracks, at, parts: playing });
                if playing {
                    lock(&self.shared.seen).parts = Parts::Coming;
                }
            }
        }
    }

    fn level(&self, name: &str) -> f32 {
        if name.is_empty() { 1.0 } else { self.settings.parts.get(name).copied().unwrap_or(1.0) }
    }

    /// How much a title is turned up or down to be as loud as the others, never so far that it clips.
    fn gain(&self, loudness: Option<Loudness>) -> f32 {
        let Some(loudness) = loudness else { return 1.0 };
        let (db, peak) = match self.settings.leveling {
            Leveling::Off => return 1.0,
            Leveling::Track => (loudness.track_db.or(loudness.album_db), loudness.track_peak.or(loudness.album_peak)),
            Leveling::Album => (loudness.album_db.or(loudness.track_db), loudness.album_peak.or(loudness.track_peak)),
        };
        let gain = from_db(db.unwrap_or(0.0).clamp(-30.0, 12.0));
        peak.filter(|peak| *peak > 0.0).map_or(gain, |peak| gain.min(1.0 / peak))
    }

    /// Tells the window what a title is, the first time it is known.
    fn tell(&mut self) {
        let mut fresh = false;
        for deck in self.now.iter_mut().filter(|deck| !deck.told) {
            if let Some(about) = deck.tracks.first().and_then(|track| track.feed.about()) {
                deck.told = true;
                fresh = true;
                lock(&self.shared.seen).titles.push(Title { turn: deck.turn, about });
            }
        }
        if fresh {
            self.told();
        }
    }

    /// Moves on to the title that was got ready.
    fn turn(&mut self) {
        if let Some(next) = self.next.take() {
            self.now = Some(next);
            self.change = None;
            self.mono = MonoCheck::default();
            {
                let mut seen = lock(&self.shared.seen);
                seen.parts = Parts::Whole;
                seen.mono = None;
            }
            self.tell();
        }
    }

    fn fail(&mut self, error: String) -> Did {
        lock(&self.shared.seen).error = Some(error);
        self.now = None;
        self.told();
        Did::Idle
    }

    fn round(&mut self, generation: u64) -> Did {
        let queued = self.shared.out.queued_sec();
        if queued > AHEAD {
            return Did::Rest(Duration::from_secs_f64(queued - AHEAD + 0.03));
        }
        self.tell();
        if self.next.as_ref().is_some_and(|next| next.error().is_some()) {
            // It is tried again, and its trouble said, when it is played by itself.
            self.next = None;
        }
        self.settle_change();
        let Some(now) = &self.now else { return Did::Idle };
        let turn = now.turn;
        let about = now.tracks.first().and_then(|track| track.feed.about());
        let gain = self.gain(now.loudness());

        // The next one comes in over the end of this one.
        let left = about.as_ref().and_then(|about| about.duration).map(|duration| duration - now.at);
        if let (Some(left), Some(next)) = (left, &self.next)
            && next.fade > 0.0
            && left <= next.fade
            && left > 0.2
            && now.at > 1.0
            && next.is_ready()
        {
            let frames = (left * f64::from(self.rate)) as usize;
            if let Some(deck) = self.now.take() {
                self.leaving = Some(Leaving { deck, frames, done: 0 });
            }
            self.turn();
            return Did::Made;
        }

        let (frames, ends) = now.waiting();
        if frames == 0 {
            if ends {
                return self.over(generation, queued);
            }
            // Only waiting while something was heard already counts as stopping.
            if queued <= 0.02 {
                let mut seen = lock(&self.shared.seen);
                if !std::mem::replace(&mut seen.starved, true) {
                    seen.stalls += 1;
                    drop(seen);
                    self.told();
                }
            }
            if let Some(track) = now.tracks.iter().find(|track| track.feed.waiting().0 == 0) {
                track.feed.wait();
            }
            return Did::Rest(Duration::from_millis(5));
        }
        // After it ran dry a little is let come, so that it doesn't stop again at once.
        {
            let mut seen = lock(&self.shared.seen);
            if seen.starved {
                if !now.is_ready() {
                    return Did::Rest(Duration::from_millis(30));
                }
                seen.starved = false;
            }
        }
        let mut n = frames.min(BLOCK);
        if let Some(change) = &self.change {
            let to_go = ((change.at - now.at) * f64::from(self.rate)).round();
            if to_go >= 1.0 {
                n = n.min(to_go as usize);
            }
        }
        let at = now.at;
        let mut block = std::mem::take(&mut self.block);
        block.clear();
        block.resize(n * 2, 0.0);
        if let Some(mut now) = self.now.take() {
            self.draw(&mut now, &mut block, n, gain);
            let (waiting, _) = now.waiting();
            lock(&self.shared.seen).buffered = Some(now.at + waiting as f64 / f64::from(self.rate));
            self.now = Some(now);
        }
        self.fade(&mut block, n);
        let ready = self.unvoice.push(block, on_clock(turn, at), self.settings.voice_cut.clamp(0.0, 1.0));
        self.put(ready, generation);
        Did::Made
    }

    /// Changes the parts once the new ones have come and the title is where they start.
    fn settle_change(&mut self) {
        let (Some(change), Some(now)) = (&mut self.change, &mut self.now) else { return };
        if let Some(error) = change.tracks.iter().find_map(|track| track.feed.error()) {
            log::warn!("A song's parts can't be played: {error}");
            self.change = None;
            lock(&self.shared.seen).parts = Parts::Failed(error);
            self.told();
            return;
        }
        let to_go = change.at - now.at;
        if to_go * f64::from(self.rate) >= 0.5 {
            return;
        }
        if !change.tracks.iter().all(|track| track.feed.is_ready()) {
            // Not in time: they are wanted a little further on instead.
            change.at = now.at + LATER * 2.0;
            for track in &change.tracks {
                track.feed.seek(change.at);
            }
            return;
        }
        now.tracks = std::mem::take(&mut change.tracks);
        lock(&self.shared.seen).parts = if change.parts { Parts::Playing } else { Parts::Whole };
        self.change = None;
        self.told();
    }

    /// Adds a title's next frames to a block.
    fn draw(&mut self, deck: &mut Deck, block: &mut [f32], n: usize, gain: f32) {
        let several = deck.tracks.iter().any(|track| track.role == Role::Voice);
        // A file that says nothing of its loudness is measured while it plays, for the next time.
        if deck.meter.is_none()
            && self.settings.leveling != Leveling::Off
            && deck.known.is_none()
            && let Some(about) = deck.tracks.first().and_then(|track| track.feed.about())
            && about.loudness.track_db.is_none()
            && about.loudness.album_db.is_none()
        {
            deck.meter = Meter::new(self.rate, about.duration);
        }
        for track in &mut deck.tracks {
            let mut sound = std::mem::take(&mut self.other);
            sound.clear();
            if let Took::Frames(got) = track.feed.take(n, &mut sound) {
                if let Some(meter) = deck.meter.as_mut().filter(|_| track.name.is_empty()) {
                    meter.hear(&sound);
                }
                match track.role {
                    Role::Voice => {
                        if self.voice.as_ref().is_none_or(|chain| !chain.is(&self.settings.voice)) {
                            self.voice = Some(VoiceChain::new(self.settings.voice, self.rate));
                        }
                        if let Some(chain) = &mut self.voice {
                            chain.run(&mut sound);
                        }
                    }
                    Role::Music if several => {
                        if self.music.as_ref().is_none_or(|chain| !chain.is(&self.settings.voice)) {
                            self.music = Some(MusicChain::new(self.settings.voice, self.rate));
                        }
                        if let Some(chain) = &mut self.music {
                            chain.run(&mut sound);
                        }
                    }
                    Role::Music | Role::Whole => {}
                }
                let to = self.settings.parts.get(&track.name).copied().unwrap_or(1.0);
                let to = if track.name.is_empty() { 1.0 } else { to };
                let step = (to - track.level) / got.max(1) as f32;
                for (into, from) in block.chunks_exact_mut(2).zip(sound.chunks_exact(2)) {
                    track.level += step;
                    into[0] += from[0] * track.level * gain;
                    into[1] += from[1] * track.level * gain;
                }
                track.level = to;
            }
            self.other = sound;
        }
        deck.at += n as f64 / f64::from(self.rate);
        if deck.tracks.iter().all(|track| track.role == Role::Whole) && self.mono.is_mono(self.rate).is_none() {
            self.mono.hear(block);
            if let Some(mono) = self.mono.is_mono(self.rate) {
                lock(&self.shared.seen).mono = Some(mono);
                self.told();
            }
        }
    }

    /// Lets the title before go on under this one, as loud together as either alone.
    fn fade(&mut self, block: &mut [f32], n: usize) {
        let Some(mut leaving) = self.leaving.take() else { return };
        let gain = self.gain(leaving.deck.loudness());
        let mut old = vec![0.0f32; n * 2];
        for track in &mut leaving.deck.tracks {
            let mut sound = Vec::new();
            track.feed.take(n, &mut sound);
            let level = self.level(&track.name);
            for (into, from) in old.iter_mut().zip(&sound) {
                *into += from * level * gain;
            }
        }
        for (index, (frame, old)) in block.chunks_exact_mut(2).zip(old.chunks_exact(2)).enumerate() {
            let through = ((leaving.done + index) as f32 / leaving.frames.max(1) as f32).min(1.0);
            let (coming, going) = (through * std::f32::consts::FRAC_PI_2).sin_cos();
            frame[0] = frame[0] * coming + old[0] * going;
            frame[1] = frame[1] * coming + old[1] * going;
        }
        leaving.done += n;
        if leaving.done < leaving.frames {
            self.leaving = Some(leaving);
        }
    }

    /// Shapes what is ready and sends it on. A buffer is kept for the next block.
    fn put(&mut self, ready: Timed, generation: u64) {
        for (mut sound, at) in ready {
            self.shape(&mut sound);
            self.send(&sound, at, generation);
            self.block = sound;
        }
    }

    fn shape(&mut self, block: &mut [f32]) {
        match &self.settings.equalizer {
            Some(set) => {
                if self.eq.as_ref().is_none_or(|eq| !eq.is(set)) {
                    self.eq = Some(Eq::new(*set, self.rate));
                }
                if let Some(eq) = &mut self.eq {
                    eq.run(block);
                }
            }
            None => self.eq = None,
        }
        self.limiter.run(block);
        let to = self.settings.dim.clamp(0.0, 1.0);
        if to < 1.0 || self.dim < 1.0 {
            let step = (to - self.dim) / (block.len() / 2).max(1) as f32;
            for frame in block.chunks_exact_mut(2) {
                self.dim += step;
                frame[0] *= self.dim;
                frame[1] *= self.dim;
            }
            self.dim = to;
        }
    }

    /// Sends a block on, through the speed and the key when either isn't as recorded.
    fn send(&mut self, block: &[f32], at: f64, generation: u64) {
        let (speed, key) = (self.settings.speed, self.settings.key);
        let plain = (speed - 1.0).abs() < 1e-3 && key.abs() < 1e-3;
        if self.tempo.as_ref().is_some_and(|tempo| tempo.speed != speed || tempo.key != key) {
            self.finish(generation);
        }
        if !plain && self.tempo.is_none() {
            self.tempo = Tempo::new(speed, key, self.rate);
        }
        match &mut self.tempo {
            Some(tempo) => {
                for (sound, at) in tempo.push(block, at) {
                    self.write(&sound, at, speed, generation);
                }
            }
            None => self.write(block, at, 1.0, generation),
        }
    }

    /// What the change of speed still holds.
    fn finish(&mut self, generation: u64) {
        if let Some(mut tempo) = self.tempo.take() {
            for (sound, at) in tempo.finish() {
                self.write(&sound, at, tempo.speed, generation);
            }
        }
    }

    fn write(&mut self, sound: &[f32], at: f64, speed: f64, generation: u64) {
        let whole = |sample: f32| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        if let Some(listener) = &self.listener {
            let pairs: Vec<i16> = sound.iter().map(|sample| whole(*sample)).collect();
            listener(&pairs, self.rate, (self.shared.out.queued_sec() * f64::from(self.rate)) as u32);
        }
        let channels = self.shared.out.channels();
        self.sent.clear();
        for frame in sound.chunks_exact(2) {
            self.sent.extend([whole(frame[0]), whole(frame[1])]);
            self.sent.extend(std::iter::repeat_n(0, channels - 2));
        }
        self.shared.out.write_at_speed(&self.sent, at, speed, generation, &self.never);
    }

    /// The title that plays has no more sound: the next one follows at once, or it is the end.
    fn over(&mut self, generation: u64, queued: f64) -> Did {
        if let Some(error) = self.now.as_ref().and_then(Deck::error) {
            let parts = self.now.as_ref().is_some_and(|now| now.tracks.iter().any(|track| !track.name.is_empty()));
            if !parts {
                return self.fail(error);
            }
            // A part that breaks doesn't take the song with it.
            self.take(Order::Parts(None));
            lock(&self.shared.seen).parts = Parts::Failed(error);
            if let (Some(change), Some(now)) = (&mut self.change, &mut self.now) {
                now.tracks = std::mem::take(&mut change.tracks);
                now.at = change.at;
            }
            self.change = None;
            self.told();
            return Did::Made;
        }
        if let Some(next) = &self.next {
            if next.is_ready() {
                self.turn();
                return Did::Made;
            }
            return Did::Rest(Duration::from_millis(20));
        }
        let held = self.unvoice.finish();
        self.put(held, generation);
        self.finish(generation);
        if queued > 0.0 {
            return Did::Rest(Duration::from_secs_f64(queued + 0.02));
        }
        // It may have been given more to do just now, in which case what is over isn't this.
        if self.shared.generation.load(Ordering::Acquire) == generation {
            lock(&self.shared.seen).ended = true;
        }
        self.told();
        Did::Idle
    }
}
