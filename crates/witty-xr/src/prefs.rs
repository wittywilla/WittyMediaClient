//! What is kept for the headset alone, in `headset.json` in the app's folder.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::rooms::Kind;

/// How wide the app's panel is to start with, in degrees: 1400 mm round a circle a metre away.
pub const PANEL_WIDE: f32 = 80.214_09;

/// Where the person is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// One of the rooms.
    #[default]
    Room,
    /// The real room, where the headset can show it.
    Real,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub place: Place,
    pub room: Kind,
    /// The room's own light while nothing plays, from 0 to 1.
    pub lamps: f32,
    /// The light the film throws on the walls.
    pub glow: bool,
    /// How wide the cinema's screen is, in degrees of sight.
    pub screen: f32,
    /// How far away it stands, in metres.
    pub distance: f32,
    /// How far it is bent: 0 is flat, 1 is all around the seat.
    pub curve: f32,
    /// Which seat: 0 is the middle row, below 0 nearer.
    pub seat: i32,
    /// How wide the app's panel is, in degrees, and how far away in metres.
    #[serde(rename = "panel_wide")]
    pub panel: f32,
    pub panel_distance: f32,
    /// How far in front of the screen the subtitles and controls stand, in parts of the way to the person (0 to 0.5).
    pub words_depth: f32,
    /// The main hand is the left.
    pub left_handed: bool,
    /// How much the view closes in while something is carried, from 0 to 1.
    pub vignette: f32,
    /// The visualizer's calm mode. On until the person turns it off.
    pub calm: bool,
    /// The visualizer's light is all around, and not only on its panel.
    pub around: bool,
    /// Words and buttons larger than usual: 1 is usual.
    pub text: f32,
    /// A small buzz in the hand on what the ray comes to.
    pub buzz: bool,
    /// The card that explains the controls has been read.
    pub met: bool,
    /// The pointer is where the person looks, and a pinch chooses it (`gaze.rs`).
    pub look_to_point: bool,
    /// The display's rate, or as fast as it goes when `None`.
    pub rate: Option<u32>,
    /// The television that stands in the room.
    pub tv: crate::tv::Choice,
    /// The game console beside it, by its file's name. `None`: there is none.
    pub console: Option<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            place: Place::Room,
            room: Kind::Theatre,
            lamps: 0.35,
            glow: true,
            screen: 62.0,
            distance: 7.0,
            curve: 0.25,
            seat: 0,
            panel: PANEL_WIDE,
            panel_distance: 1.9,
            words_depth: 0.12,
            left_handed: false,
            vignette: 0.6,
            calm: true,
            around: true,
            text: 1.0,
            buzz: true,
            met: false,
            look_to_point: false,
            rate: None,
            tv: crate::tv::Choice::default(),
            console: None,
        }
    }
}

const FILE: &str = "headset.json";

impl Prefs {
    /// Whether a television can stand where the person is: anywhere but the theatre, which has its own screen and
    /// nothing else.
    pub fn takes_tv(&self) -> bool {
        self.place == Place::Real || self.room != Kind::Theatre
    }

    /// What was kept, with every number inside what works.
    pub fn load(folder: Option<&Path>) -> Self {
        let kept = folder.and_then(|folder| std::fs::read(folder.join(FILE)).ok());
        kept.and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok()).unwrap_or_default().within()
    }

    pub fn save(&self, folder: Option<&Path>) {
        let Some(folder) = folder else { return };
        let written = serde_json::to_vec_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(folder.join(FILE), bytes));
        if let Err(error) = written {
            log::warn!("The headset's settings couldn't be kept: {error}");
        }
    }

    pub fn within(mut self) -> Self {
        let usual = Self::default();
        let keep = |value: &mut f32, least: f32, most: f32, usual: f32| {
            *value = if value.is_finite() { value.clamp(least, most) } else { usual };
        };
        keep(&mut self.lamps, 0.0, 1.0, usual.lamps);
        keep(&mut self.screen, 30.0, 110.0, usual.screen);
        keep(&mut self.distance, 2.0, 20.0, usual.distance);
        keep(&mut self.curve, 0.0, 1.0, usual.curve);
        self.seat = self.seat.clamp(-2, 2);
        keep(&mut self.panel, 35.0, 100.0, usual.panel);
        keep(&mut self.panel_distance, 0.6, 5.0, usual.panel_distance);
        keep(&mut self.words_depth, 0.0, 0.5, usual.words_depth);
        keep(&mut self.vignette, 0.0, 1.0, usual.vignette);
        keep(&mut self.text, 0.8, 1.8, usual.text);
        self.tv = std::mem::take(&mut self.tv).within();
        self
    }
}
