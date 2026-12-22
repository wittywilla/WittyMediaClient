//! How it sounds: the equalizer, levels, one title into the next, and the speed. Kept on this device.

use serde::{Deserialize, Serialize};
use witty_sound::{Equalizer, Leveling};

use super::number;

/// A preset of the equalizer: what it is kept as, its name, and each band's decibels.
pub const PRESETS: [(&str, &str, [f32; 10]); 10] = [
    ("flat", "Flat", [0.0; 10]),
    ("bass", "More bass", [6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("treble", "More treble", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 5.0, 6.0]),
    ("vocal", "Clear voices", [-2.0, -2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0]),
    ("rock", "Rock", [4.0, 3.0, 1.0, -1.0, -1.0, 0.0, 2.0, 3.0, 4.0, 4.0]),
    ("pop", "Pop", [-1.0, 0.0, 2.0, 3.0, 3.0, 1.0, 0.0, 0.0, 1.0, 1.0]),
    ("classical", "Classical", [3.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0]),
    ("jazz", "Jazz", [3.0, 2.0, 1.0, 1.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0]),
    ("night", "Quiet room", [-4.0, -3.0, -1.0, 0.0, 1.0, 2.0, 1.0, 0.0, -2.0, -3.0]),
    ("speech", "Speech", [-6.0, -4.0, -2.0, 1.0, 3.0, 4.0, 3.0, 2.0, 0.0, -3.0]),
];
/// What is chosen once a band was moved by hand.
pub const OWN: &str = "custom";

/// Seconds one song fades over the next.
pub const FADES: [f64; 6] = [0.0, 2.0, 4.0, 6.0, 8.0, 12.0];
/// How fast it can play.
pub const SPEEDS: [f64; 13] = [0.25, 0.5, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];

pub fn hertz(frequency: f32) -> String {
    if frequency >= 1000.0 { format!("{} kHz", number(f64::from(frequency) / 1000.0)) } else { format!("{frequency} Hz") }
}

pub fn decibels(gain: f32) -> String {
    format!("{}{} dB", if gain > 0.0 { "+" } else { "" }, number(f64::from(gain)))
}

pub fn fade_words(seconds: f64) -> String {
    if seconds > 0.0 { format!("{} seconds", number(seconds)) } else { "Off".to_owned() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[default]
    Off,
    Track,
    Album,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Off, Self::Track, Self::Album];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Track => "Each song the same",
            Self::Album => "Keep each album's balance",
        }
    }

    pub const fn wanted(self) -> Leveling {
        match self {
            Self::Off => Leveling::Off,
            Self::Track => Leveling::Track,
            Self::Album => Leveling::Album,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sound {
    pub volume: f64,
    pub eq_on: bool,
    pub eq_preset: String,
    pub eq_gains: [f32; 10],
    pub preamp: f32,
    pub level: Level,
    pub gapless: bool,
    pub crossfade: f64,
    /// Crossfade between the songs of one album too.
    pub crossfade_albums: bool,
    /// Music's speed, and books' and podcasts', which are kept apart.
    pub music_speed: f64,
    pub book_speed: f64,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            volume: 1.0,
            eq_on: false,
            eq_preset: "flat".to_owned(),
            eq_gains: [0.0; 10],
            preamp: 0.0,
            level: Level::Off,
            gapless: true,
            crossfade: 0.0,
            crossfade_albums: false,
            music_speed: 1.0,
            book_speed: 1.0,
        }
    }
}

impl Sound {
    /// Whatever was kept, held to what the controls can do.
    pub fn sane(mut self) -> Self {
        let held = |value: f64, low: f64, high: f64, usual: f64| {
            if value.is_finite() { value.clamp(low, high) } else { usual }
        };
        self.volume = held(self.volume, 0.0, 1.0, 1.0);
        self.crossfade = held(self.crossfade, 0.0, 12.0, 0.0);
        self.music_speed = held(self.music_speed, 0.25, 4.0, 1.0);
        self.book_speed = held(self.book_speed, 0.25, 4.0, 1.0);
        self.preamp = held(f64::from(self.preamp), -12.0, 12.0, 0.0) as f32;
        for gain in &mut self.eq_gains {
            *gain = held(f64::from(*gain), -12.0, 12.0, 0.0) as f32;
        }
        self
    }

    pub fn preset(&mut self, id: &str) {
        if let Some((id, _, gains)) = PRESETS.iter().find(|preset| preset.0 == id) {
            (self.eq_preset, self.eq_gains, self.eq_on) = ((*id).to_owned(), *gains, true);
        }
    }

    /// A band moved by hand.
    pub fn band(&mut self, at: usize, by: f32) {
        if let Some(gain) = self.eq_gains.get_mut(at) {
            *gain = (*gain + by).clamp(-12.0, 12.0);
            (self.eq_preset, self.eq_on) = (OWN.to_owned(), true);
        }
    }

    pub fn preset_name(&self) -> &'static str {
        PRESETS.iter().find(|preset| preset.0 == self.eq_preset).map_or("Your own", |preset| preset.1)
    }

    pub fn equalizer(&self) -> Option<Equalizer> {
        self.eq_on.then_some(Equalizer { gains: self.eq_gains, preamp: self.preamp })
    }

    /// Seconds to fade from one title to the next: none between two songs of one album, unless that is wanted.
    pub fn fade(&self, same_album: bool) -> f64 {
        if same_album && !self.crossfade_albums { 0.0 } else { self.crossfade }
    }

    pub fn speed(&self, spoken: bool) -> f64 {
        if spoken { self.book_speed } else { self.music_speed }
    }
}
