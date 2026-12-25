//! How music, books and podcasts sound.
//!
//! The one engine's FFmpeg decodes and its sound output plays (`wmp-media`); this is what is between the two for
//! something that is only heard: one title into the next without a gap or fading over each other, songs at one level,
//! the equalizer, the speed and the key, the voice turned down, and a song's separate parts played in step for karaoke.
//!
//! [`Sound`] is a handle that can be cloned. Nothing here runs, and no sound device is open, until something is played.

mod dsp;
mod feed;
mod mix;
mod tempo;
mod unvoice;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_player::{Snapshot, State, Status};
use wmp_media::{AudioOutput, NullSink};

pub use dsp::{BANDS, Equalizer, Voice};
use feed::lock;
pub use feed::{Loudness, Source};
use mix::{Mixer, Order, Shared, TURN};

/// The slowest and the fastest it plays.
pub const SPEEDS: (f64, f64) = (0.5, 3.5);

/// How songs are brought to one level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leveling {
    #[default]
    Off,
    /// Each song as loud as the others.
    Track,
    /// Each album as loud as the others, with its songs as they were meant to be to each other.
    Album,
}

/// Everything about how it sounds, given whole each time any of it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub equalizer: Option<Equalizer>,
    pub leveling: Leveling,
    pub speed: f64,
    /// Semitones up or down.
    pub key: f64,
    /// How much of the voice is taken out of a song that has no separate parts, from 0 to 1.
    pub voice_cut: f32,
    /// How loud each of a song's parts is, by its name. A part that isn't here is as loud as it is.
    pub parts: BTreeMap<String, f32>,
    pub voice: Voice,
    /// From 1 to 0 as the sleep timer runs out.
    pub dim: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            equalizer: None,
            leveling: Leveling::Off,
            speed: 1.0,
            key: 0.0,
            voice_cut: 0.0,
            parts: BTreeMap::new(),
            voice: Voice::default(),
            dim: 1.0,
        }
    }
}

/// What is in one of a song's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Voice,
    Music,
    /// All of the song.
    Whole,
}

/// One of a song's parts.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub role: Role,
    pub source: Source,
}

/// How a song's parts are doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Parts {
    /// The song is played whole.
    #[default]
    Whole,
    /// They are being fetched, while the song goes on.
    Coming,
    Playing,
    /// They couldn't be played, so the song is played whole.
    Failed(String),
}

/// What is heard, as pairs of samples, with the rate and how many pairs are still to be heard before them.
pub type Listener = Arc<dyn Fn(&[i16], u32, u32) + Send + Sync>;

struct Held {
    mixer: Option<Mixer>,
    settings: Settings,
    volume: f64,
    muted: bool,
    paused: bool,
    listener: Option<Listener>,
    turn: u64,
}

struct Inner {
    heard: bool,
    /// Counts the short sounds: a new one ends the one before it.
    short: AtomicU64,
    held: Mutex<Held>,
    wake: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>,
    measures: mix::Measures,
}

/// One channel at one rate as pairs of samples at another.
fn at_rate(samples: &[f32], from: u32, to: u32) -> Vec<i16> {
    let step = f64::from(from) / f64::from(to.max(1));
    let count = (samples.len() as f64 / step) as usize;
    (0..count)
        .flat_map(|k| {
            let at = k as f64 * step;
            let (low, share) = (at as usize, at.fract() as f32);
            let one = |k: usize| samples.get(k).copied().unwrap_or(0.0);
            let value = one(low) + (one(low + 1) - one(low)) * share;
            [(value.clamp(-1.0, 1.0) * 32_767.0) as i16; 2]
        })
        .collect()
}

#[derive(Clone)]
pub struct Sound(Arc<Inner>);

impl Default for Sound {
    fn default() -> Self {
        Self::new()
    }
}

impl Sound {
    pub fn new() -> Self {
        Self::made(true)
    }

    /// One that is never heard.
    pub fn silent() -> Self {
        Self::made(false)
    }

    fn made(heard: bool) -> Self {
        let held = Held {
            mixer: None,
            settings: Settings::default(),
            volume: 1.0,
            muted: false,
            paused: false,
            listener: None,
            turn: 0,
        };
        Self(Arc::new(Inner {
            heard,
            short: AtomicU64::new(0),
            held: Mutex::new(held),
            wake: Arc::default(),
            measures: Arc::default(),
        }))
    }

    /// What wakes the window, from any thread, when there is something new to read.
    pub fn wake_with(&self, wake: Box<dyn Fn() + Send + Sync>) {
        *lock(&self.0.wake) = Some(Arc::from(wake));
    }

    /// Plays a short sound (one channel, `rate` samples a second) beside whatever plays, on a thread of its own, where it is
    /// made too. `volume` is from 0 to 1. Nothing is even opened when nothing would be heard.
    pub fn short(&self, rate: u32, volume: f64, samples: impl FnOnce() -> Vec<f32> + Send + 'static) {
        let turn = self.0.short.fetch_add(1, Ordering::AcqRel) + 1;
        if !self.0.heard || volume <= 0.0 || rate == 0 || lock(&self.0.held).muted {
            return;
        }
        let inner = self.0.clone();
        std::thread::spawn(move || {
            let samples = samples();
            if samples.is_empty() {
                return;
            }
            let out = match wmp_media::AudioOutput::device() {
                Ok(out) => out,
                Err(error) => return log::warn!("A short sound couldn't be played: {error}"),
            };
            out.set_volume(volume.min(1.0));
            out.chime(&at_rate(&samples, rate, out.sample_rate()));
            let long = Duration::from_secs_f64(samples.len() as f64 / f64::from(rate) + 0.25);
            let start = Instant::now();
            let step = Duration::from_millis(40);
            while start.elapsed() < long && inner.short.load(Ordering::Acquire) == turn && !lock(&inner.held).muted {
                std::thread::sleep(step);
            }
            out.stop();
        });
    }

    /// Plays this instead of whatever plays. Gives back its turn, which [`Sound::turn`] says while it is heard.
    pub fn open(&self, source: Source, start: f64) -> Result<u64, String> {
        let mut held = lock(&self.0.held);
        held.turn += 1;
        let turn = held.turn;
        held.paused = false;
        if held.mixer.is_none() {
            let out = if self.0.heard {
                AudioOutput::device().unwrap_or_else(|error| {
                    log::warn!("No sound: {error}");
                    NullSink::new()
                })
            } else {
                NullSink::new()
            };
            out.set_volume(if held.muted { 0.0 } else { held.volume });
            let mixer = Mixer::start(
                out,
                held.settings.clone(),
                held.listener.clone(),
                self.0.wake.clone(),
                self.0.measures.clone(),
            )?;
            held.mixer = Some(mixer);
        }
        if let Some(mixer) = &held.mixer {
            mixer.order(Order::Open { source, start: start.max(0.0), turn });
            mixer.pause(false);
        }
        Ok(turn)
    }

    /// Gets the next title ready, to follow the one that plays without a gap, or over its end for `fade` seconds.
    /// Gives back its turn. `None` takes back what was got ready.
    pub fn prepare(&self, next: Option<(Source, f64)>) -> Option<u64> {
        let mut held = lock(&self.0.held);
        held.mixer.as_ref()?;
        let next = next.map(|(source, fade)| {
            held.turn += 1;
            (source, fade.max(0.0), held.turn)
        });
        let turn = next.as_ref().map(|next| next.2);
        if let Some(mixer) = &held.mixer {
            mixer.order(Order::Next(next));
        }
        turn
    }

    /// The turn of the title that is heard now.
    pub fn turn(&self) -> u64 {
        lock(&self.0.held).mixer.as_ref().map_or(0, |mixer| mixer.shared.place().0)
    }

    /// How loud the title of this turn was measured to be before. It counts when its file says nothing.
    pub fn level_by(&self, turn: u64, loudness: Loudness) {
        if let Some(mixer) = &lock(&self.0.held).mixer {
            mixer.order(Order::Level(turn, loudness));
        }
    }

    /// The titles that were measured since this was last asked, by their turn.
    pub fn measured(&self) -> Vec<(u64, Loudness)> {
        std::mem::take(&mut *lock(&self.0.measures))
    }

    /// Plays the title from its parts, or whole again with `None`. The change is made in step, without a stop.
    pub fn parts(&self, parts: Option<Vec<Part>>) {
        if let Some(mixer) = &lock(&self.0.held).mixer {
            mixer.order(Order::Parts(parts));
        }
    }

    pub fn parts_now(&self) -> Parts {
        lock(&self.0.held).mixer.as_ref().map_or(Parts::Whole, |mixer| lock(&mixer.shared.seen).parts.clone())
    }

    /// Whether the recording is the same in both channels, so that the voice can't be taken out. `None` until enough
    /// of it was heard.
    pub fn is_mono(&self) -> Option<bool> {
        lock(&self.0.held).mixer.as_ref().and_then(|mixer| lock(&mixer.shared.seen).mono)
    }

    pub fn stop(&self) {
        let mixer = lock(&self.0.held).mixer.take();
        if let Some(mixer) = mixer {
            // On a thread of its own, so that the window never waits for a sound device that is slow to close.
            let _ = std::thread::Builder::new().name("witty-hush".into()).spawn(move || drop(mixer));
        }
    }

    pub fn play(&self) {
        self.pause_to(false);
    }

    pub fn pause(&self) {
        self.pause_to(true);
    }

    fn pause_to(&self, paused: bool) {
        let mut held = lock(&self.0.held);
        held.paused = paused;
        if let Some(mixer) = &held.mixer {
            mixer.pause(paused);
        }
    }

    pub fn seek(&self, seconds: f64) {
        if let Some(mixer) = &lock(&self.0.held).mixer {
            mixer.order(Order::Seek(seconds.max(0.0)));
        }
    }

    pub fn mute(&self, muted: bool) {
        lock(&self.0.held).muted = muted;
        self.loud();
    }

    pub fn volume(&self) -> f64 {
        lock(&self.0.held).volume
    }

    /// From 0 to 1.
    pub fn set_volume(&self, volume: f64) {
        lock(&self.0.held).volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        self.loud();
    }

    fn loud(&self) {
        let held = lock(&self.0.held);
        if let Some(mixer) = &held.mixer {
            mixer.shared.out.set_volume(if held.muted { 0.0 } else { held.volume });
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.0.held).settings.clone()
    }

    pub fn change(&self, change: impl FnOnce(&mut Settings)) {
        let mut held = lock(&self.0.held);
        change(&mut held.settings);
        let settings = &mut held.settings;
        settings.speed = if settings.speed.is_finite() { settings.speed.clamp(SPEEDS.0, SPEEDS.1) } else { 1.0 };
        settings.key = if settings.key.is_finite() { settings.key.clamp(-12.0, 12.0) } else { 0.0 };
        if let Some(mixer) = &held.mixer {
            mixer.settings(held.settings.clone());
        }
    }

    /// Who hears what is played, such as the visualizer.
    pub fn listen(&self, listener: Option<Listener>) {
        let mut held = lock(&self.0.held);
        held.listener = listener;
        if let Some(mixer) = &held.mixer {
            mixer.listen(held.listener.clone());
        }
    }

    pub fn status(&self) -> Status {
        let held = lock(&self.0.held);
        let Some(mixer) = &held.mixer else { return Status::default() };
        let (turn, position, heard) = mixer.shared.place();
        let seen = lock(&mixer.shared.seen);
        let state = match () {
            () if seen.error.is_some() => State::Failed,
            () if seen.ended => State::Ended,
            () if held.paused => State::Paused,
            () if !heard => State::Loading,
            () => State::Playing,
        };
        let duration = seen.about(turn).and_then(|about| about.duration);
        Status { position: duration.map_or(position, |duration| position.min(duration)), duration, state }
    }

    pub fn snapshot(&self) -> Snapshot {
        let status = self.status();
        let held = lock(&self.0.held);
        let speed = held.settings.speed;
        let Some(mixer) = &held.mixer else { return Snapshot { speed, ..Snapshot::default() } };
        let (turn, ..) = mixer.shared.place();
        let seen = lock(&mixer.shared.seen);
        Snapshot {
            position: status.position,
            duration: status.duration,
            buffered: seen.buffered,
            state: status.state,
            speed,
            chapters: seen.about(turn).map(|about| about.chapters.clone()).unwrap_or_default(),
            stalled: seen.starved && status.state == State::Playing,
            stalls: seen.stalls,
            error: seen.error.clone(),
            ..Snapshot::default()
        }
    }
}

/// Where a title's times begin on the output's clock, so that one number says which title is heard and where.
fn on_clock(turn: u64, at: f64) -> f64 {
    turn as f64 * TURN + at
}

impl Shared {
    /// The turn that is heard, where in it, and whether anything of it was heard since it was last sent somewhere.
    pub(crate) fn place(&self) -> (u64, f64, bool) {
        let clock = self.out.position_sec();
        let mut seen = lock(&self.seen);
        if clock < 0.0 {
            return (seen.asked.0, seen.asked.1, false);
        }
        let mut turn = (clock / TURN).floor();
        let mut at = clock - turn * TURN;
        // Just before a title's first sample, by the output's own delay.
        if at > TURN * 0.9 {
            (turn, at) = (turn + 1.0, 0.0);
        }
        let turn = turn as u64;
        // What was heard before isn't needed any more.
        seen.titles.retain(|title| title.turn >= turn);
        seen.asked = (turn, at);
        (turn, at, true)
    }
}
