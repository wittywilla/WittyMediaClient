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

/// How the person uses the headset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Posture {
    #[default]
    Sitting,
    /// The rooms are lower, so that one stands on their floor.
    Standing,
    /// Everything is turned towards where they look: up, or to the side.
    Lying,
}

/// How much higher the eyes are standing than on a seat, in metres, where the headset can't tell.
const STANDS: f32 = 0.45;
/// How far down and up the panel can be, in degrees.
pub const HEIGHTS: (f32, f32) = (-55.0, 65.0);
/// How long a look can take to choose, in seconds.
pub const DWELLS: [f32; 3] = [1.0, 1.5, 2.0];
/// How far one flick of the stick can turn the person, in degrees.
pub const TURNS: [u32; 2] = [30, 45];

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
    /// How high its middle is over the eyes, and how far its top tips towards the person, in degrees.
    pub panel_height: f32,
    pub panel_tilt: f32,
    pub posture: Posture,
    /// How much higher the eyes are than on a seat, as it was found while they stood.
    pub stands: f32,
    /// How much light the real room has, from 0 to 1.
    pub real_light: f32,
    /// How far a flick of the stick turns the person, in degrees. 0: it doesn't.
    pub turns: u32,
    /// How long a look takes to choose, in seconds. 0: looking alone chooses nothing.
    pub dwell: f32,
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
            // A little under the eyes, where a neck rests.
            panel_height: -4.0,
            panel_tilt: 0.0,
            posture: Posture::Sitting,
            stands: STANDS,
            real_light: 1.0,
            turns: 0,
            dwell: 0.0,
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

    /// How much lower the room is than for somebody on a seat.
    pub fn lower(&self) -> f32 {
        if self.posture == Posture::Standing { self.stands } else { 0.0 }
    }

    /// Looking alone chooses.
    pub fn dwells(&self) -> bool {
        self.look_to_point && self.dwell > 0.0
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
        keep(&mut self.panel_height, HEIGHTS.0, HEIGHTS.1, usual.panel_height);
        keep(&mut self.panel_tilt, -30.0, 30.0, usual.panel_tilt);
        keep(&mut self.stands, 0.0, 0.9, usual.stands);
        // Never all dark: what stands in the way has to be seen.
        keep(&mut self.real_light, 0.2, 1.0, usual.real_light);
        if !TURNS.contains(&self.turns) {
            self.turns = usual.turns;
        }
        if !DWELLS.contains(&self.dwell) {
            self.dwell = usual.dwell;
        }
        keep(&mut self.words_depth, 0.0, 0.5, usual.words_depth);
        keep(&mut self.vignette, 0.0, 1.0, usual.vignette);
        keep(&mut self.text, 0.8, 1.8, usual.text);
        self.tv = std::mem::take(&mut self.tv).within();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_makes_it_comfortable_is_there_again() {
        let folder = std::env::temp_dir().join(format!("witty-xr-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder of its own");
        let prefs = Prefs {
            panel: 60.0,
            panel_distance: 1.2,
            panel_height: 20.0,
            panel_tilt: -10.0,
            posture: Posture::Lying,
            real_light: 0.5,
            turns: 45,
            look_to_point: true,
            dwell: 1.5,
            left_handed: true,
            ..Prefs::default()
        };
        prefs.save(Some(&folder));
        assert_eq!(Prefs::load(Some(&folder)), prefs);
        // Numbers that make no sense, as in a file somebody wrote, are the usual ones.
        std::fs::write(folder.join(FILE), r#"{"turns": 7, "dwell": 0.01, "real_light": 0, "panel_tilt": 900}"#)
            .unwrap();
        let kept = Prefs::load(Some(&folder));
        assert_eq!((kept.turns, kept.dwell, kept.real_light, kept.panel_tilt), (0, 0.0, 0.2, 30.0));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn calm_comes_first_and_nothing_moves_by_itself() {
        let prefs = Prefs::default();
        assert!(prefs.calm && prefs.turns == 0 && !prefs.dwells());
    }
}
