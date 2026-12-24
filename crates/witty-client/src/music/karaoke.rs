//! Karaoke: what the server says about a song's separate parts, how loud each plays for where the sliders are, and what
//! is said about it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use witty_sound::Role;

/// How quiet the singer is as a guide to sing along to.
pub const GUIDE: f32 = 0.2;
pub const NO_WORDS: &str = "Karaoke isn't available for this song.";
pub const BROKEN: &str = "The karaoke version couldn't be played, so this is the normal track.";
pub const MONO: &str = "This recording is close to mono, so there's no way to separate the voice from it.";
/// The voice taken out of the middle of the mix, when there are no parts.
pub const CUTS: [(f32, &str); 3] = [(0.0, "Voice on"), (0.6, "Voice lower"), (1.0, "Voice lowest")];

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stem {
    pub name: String,
    pub role: String,
    pub mime: String,
}

/// One way of taking the voice out, as the server names it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Way {
    pub id: String,
    pub name: String,
    pub available: bool,
    /// Why it can't be chosen.
    pub reason: String,
}

/// The server's answer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Status {
    pub state: String,
    pub quality: String,
    pub mix: String,
    pub stems: Vec<Stem>,
    pub version: String,
    pub improving: bool,
    pub progress: Option<f64>,
    pub can_improve: bool,
    pub message: String,
    pub poll_seconds: f64,
    /// Every way there is, in the server's order, and the one this answer is about.
    pub ways: Vec<Way>,
    pub way: String,
}

impl Status {
    fn blends(&self) -> bool {
        self.mix == "blend"
    }

    /// The parts that are played. A quick version is the whole song and the music alone, one over the other.
    pub fn played(&self) -> Vec<(&Stem, Role)> {
        self.stems
            .iter()
            .filter_map(|stem| match stem.role.as_str() {
                "full" if self.blends() => Some((stem, Role::Whole)),
                "full" => None,
                "vocals" if !self.blends() => Some((stem, Role::Voice)),
                "vocals" => None,
                _ => Some((stem, Role::Music)),
            })
            .collect()
    }

    pub fn is_ready(&self) -> bool {
        let played = self.played();
        let has = |role| played.iter().any(|(_, each)| *each == role);
        self.state == "ready" && has(Role::Music) && has(if self.blends() { Role::Whole } else { Role::Voice })
    }

    /// How loud each part is.
    pub fn gains(&self, levels: &Levels) -> BTreeMap<String, f32> {
        let voice = if levels.sing { 0.0 } else { levels.voice };
        self.played()
            .into_iter()
            .map(|(stem, role)| {
                let gain = match role {
                    Role::Voice => voice,
                    Role::Whole => voice,
                    // Under the whole song only what the song itself doesn't already bring.
                    Role::Music if self.blends() => (levels.music - voice).max(0.0),
                    Role::Music => levels.music,
                };
                (stem.name.clone(), gain * levels.track)
            })
            .collect()
    }

    pub fn words(&self) -> String {
        let of = |words: &str| match self.progress {
            Some(done) if done >= 0.0 => format!("{words} {}%", done.min(100.0).round()),
            _ => words.to_owned(),
        };
        match self.state.as_str() {
            "preparing" => of("Preparing karaoke…"),
            "ready" if self.improving => of("Preparing a better version…"),
            "ready" if self.quality == "approximate" => "Quick version".to_owned(),
            "ready" => "Separated".to_owned(),
            _ if self.message.is_empty() => NO_WORDS.to_owned(),
            _ => self.message.clone(),
        }
    }
}

/// Where the sliders are, kept on this device but for `sing`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Levels {
    pub voice: f32,
    pub music: f32,
    pub track: f32,
    /// The singer is silent, for someone else to sing.
    #[serde(skip)]
    pub sing: bool,
}

impl Default for Levels {
    fn default() -> Self {
        Self { voice: 1.0, music: 1.0, track: 1.0, sing: true }
    }
}

impl Levels {
    pub fn sane(self) -> Self {
        let held = |level: f32| if level.is_finite() { level.clamp(0.0, 1.0) } else { 1.0 };
        Self { voice: held(self.voice), music: held(self.music), track: held(self.track), sing: true }
    }

    pub fn guided(&self) -> bool {
        !self.sing && self.voice > 0.0
    }

    /// Singing alone, or with the singer quiet behind.
    pub fn toggle_guide(&mut self) {
        if self.guided() {
            self.sing = true;
        } else {
            (self.sing, self.voice) = (false, GUIDE);
        }
    }
}

/// Up or down by a twentieth.
pub fn stepped(level: f32, by: i32) -> f32 {
    (((level * 20.0).round() + by as f32) / 20.0).clamp(0.0, 1.0)
}

pub fn percent(level: f32) -> String {
    format!("{}%", (level * 100.0).round())
}

pub fn key_words(semitones: i32) -> String {
    if semitones == 0 { "As recorded".to_owned() } else { format!("{semitones:+}") }
}
