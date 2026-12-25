//! What someone likes while watching, kept between starts beside the sign-in, in a file of its own: the language of the
//! sound and of the subtitles, how fast, and how far the buttons step. The same on every film, and only on this device.

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE: &str = "playing.json";

/// What happens to subtitles when a film starts.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Subtitles {
    /// Nothing was ever chosen, so the server's own choice stands.
    #[default]
    Server,
    Off,
    Language(String),
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Habits {
    pub audio: Option<String>,
    pub subtitles: Subtitles,
    pub speed: f64,
    /// Seconds the back button goes, and the forward one.
    pub back: f64,
    pub forward: f64,
    /// The languages chosen lately, the last one first.
    pub recent_audio: Vec<String>,
    pub recent_subtitles: Vec<String>,
    /// What was chosen for a series, which holds for all its episodes; the one chosen last first.
    pub shows: Vec<Show>,
}

/// The sound and subtitles someone chose while watching a series.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Show {
    pub id: String,
    pub audio: Option<String>,
    pub subtitles: Subtitles,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            audio: None,
            subtitles: Subtitles::Server,
            speed: 1.0,
            back: 10.0,
            forward: 30.0,
            recent_audio: Vec::new(),
            recent_subtitles: Vec::new(),
            shows: Vec::new(),
        }
    }
}

/// How many languages are remembered.
const RECENT: usize = 5;

/// How many series are remembered.
const SHOWS: usize = 200;

/// Puts a language that was just chosen at the head of the ones chosen lately.
pub fn used(recent: &mut Vec<String>, language: &str) {
    recent.retain(|one| !crate::languages::same(one, language));
    recent.insert(0, language.to_owned());
    recent.truncate(RECENT);
}

impl Habits {
    /// The sound and subtitles wanted for a title: its series' where one was chosen, else what was chosen last.
    pub fn wanted(&self, series: Option<&str>) -> (Option<&str>, &Subtitles) {
        let kept = series.and_then(|id| self.shows.iter().find(|show| show.id == id));
        let audio = kept.and_then(|show| show.audio.as_deref()).or(self.audio.as_deref());
        let subtitles = kept.map(|show| &show.subtitles).filter(|chosen| **chosen != Subtitles::Server);
        (audio, subtitles.unwrap_or(&self.subtitles))
    }

    /// Something was chosen while watching an episode: kept for its series, at the head of the list.
    pub fn chose(&mut self, series: &str, change: impl FnOnce(&mut Show)) {
        let at = self.shows.iter().position(|show| show.id == series);
        let mut show = at.map_or_else(|| Show { id: series.to_owned(), ..Show::default() }, |at| self.shows.remove(at));
        change(&mut show);
        self.shows.insert(0, show);
        self.shows.truncate(SHOWS);
    }

    /// Whatever the file said, held to what the controls can do.
    fn sane(mut self) -> Self {
        let held =
            |seconds: f64, normal: f64| if seconds.is_finite() { seconds.clamp(1.0, 600.0).round() } else { normal };
        self.speed = witty_player::within(self.speed);
        (self.back, self.forward) = (held(self.back, 10.0), held(self.forward, 30.0));
        self
    }
}

/// What was kept, or the usual for what wasn't or can't be read.
pub fn load(folder: &Path) -> Habits {
    let Ok(bytes) = std::fs::read(folder.join(FILE)) else { return Habits::default() };
    match serde_json::from_slice::<Habits>(&bytes) {
        Ok(habits) => habits.sane(),
        Err(error) => {
            log::warn!("The kept viewing choices can't be read: {error}");
            Habits::default()
        }
    }
}

pub fn save(folder: &Path, habits: &Habits) {
    if let Err(error) = write(folder, habits) {
        log::warn!("The viewing choices weren't kept: {error}");
    }
}

fn write(folder: &Path, habits: &Habits) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    // Whole beside it, then moved over, as the sign-in is.
    let part = folder.join(format!("{FILE}.part"));
    let mut file = std::fs::File::create(&part)?;
    file.write_all(&serde_json::to_vec(habits)?)?;
    file.sync_all()?;
    std::fs::rename(part, folder.join(FILE))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_series_keeps_its_own_choice_and_others_take_the_last_one() {
        let mut habits = super::Habits::default();
        habits.subtitles = super::Subtitles::Off;
        habits.chose("show", |show| show.subtitles = super::Subtitles::Language("en".into()));
        assert_eq!(habits.wanted(Some("show")).1, &super::Subtitles::Language("en".into()));
        assert_eq!(habits.wanted(Some("other")).1, &super::Subtitles::Off);
        assert_eq!(habits.wanted(None).1, &super::Subtitles::Off);
    }

    use super::*;

    #[test]
    fn keeps_what_was_chosen_and_holds_the_rest_to_range() {
        let folder = std::env::temp_dir().join(format!("witty-habits-test-{}", std::process::id()));
        assert_eq!(load(&folder), Habits::default());
        let habits = Habits {
            audio: Some("fr".into()),
            subtitles: Subtitles::Language("en".into()),
            speed: 1.5,
            recent_audio: vec!["fr".into()],
            recent_subtitles: Vec::new(),
            back: 5.0,
            forward: 45.0,
            shows: Vec::new(),
        };
        save(&folder, &habits);
        assert_eq!(load(&folder), habits);

        // A file someone edited badly, or from another version: what's missing is the usual, and nothing breaks.
        std::fs::write(folder.join(FILE), br#"{"speed": 40, "back": -3, "subtitles": "off"}"#).unwrap();
        let loaded = load(&folder);
        assert_eq!((loaded.speed, loaded.back, loaded.forward), (16.0, 1.0, 30.0));
        assert_eq!(loaded.subtitles, Subtitles::Off);
        std::fs::write(folder.join(FILE), b"not json").unwrap();
        assert_eq!(load(&folder), Habits::default());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
