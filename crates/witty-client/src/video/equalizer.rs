//! A film's equaliser as it is kept on this device: on or off, ten bands and the preamp.

use serde::{Deserialize, Serialize};
use witty_player::{EQ_BANDS, EQ_MAX_DB, Equalizer};

use crate::music::sound::{OWN, PRESETS, decibels, hertz};
use crate::screens::equalizer::View;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilmSound {
    pub on: bool,
    pub preset: String,
    pub gains: [f32; 10],
    pub preamp: f32,
}

impl Default for FilmSound {
    fn default() -> Self {
        Self { on: false, preset: "flat".to_owned(), gains: [0.0; 10], preamp: 0.0 }
    }
}

impl FilmSound {
    /// A preset chosen, which switches it on.
    pub fn preset(&mut self, at: usize) {
        if let Some((id, _, gains)) = PRESETS.get(at) {
            (self.preset, self.gains, self.on) = ((*id).to_owned(), *gains, true);
        }
    }

    /// A band moved by hand.
    pub fn band(&mut self, at: usize, by: f32) {
        if let Some(gain) = self.gains.get_mut(at) {
            *gain = (*gain + by).clamp(-EQ_MAX_DB, EQ_MAX_DB);
            (self.preset, self.on) = (OWN.to_owned(), true);
        }
    }

    /// The preamp moved by hand.
    pub fn turn(&mut self, by: f32) {
        (self.preamp, self.on) = ((self.preamp + by).clamp(-EQ_MAX_DB, EQ_MAX_DB), true);
    }

    fn chosen(&self) -> Option<usize> {
        PRESETS.iter().position(|preset| preset.0 == self.preset)
    }

    pub fn preset_name(&self) -> &'static str {
        self.chosen().map_or("My own", |at| PRESETS[at].1)
    }

    pub fn band_words(&self, at: usize) -> String {
        EQ_BANDS
            .get(at)
            .zip(self.gains.get(at))
            .map_or_else(String::new, |(band, gain)| format!("{} {}", hertz(*band), decibels(*gain)))
    }

    pub fn preamp_words(&self) -> String {
        format!("Overall level {}", decibels(self.preamp))
    }

    /// What the player is to do with the sound.
    pub fn wanted(&self) -> Option<Equalizer> {
        self.on.then_some(Equalizer { gains: self.gains, preamp: self.preamp })
    }

    pub fn view(&self) -> View {
        View { on: self.on, preset: self.chosen(), gains: self.gains, preamp: self.preamp }
    }
}
