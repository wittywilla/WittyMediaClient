//! Content a title marks (strong language, frightening scenes...), and what this viewer wants done with it: the
//! title says what each stretch is and suggests an action, the viewer's own choices decide. The client does the muting
//! and the skipping; the server only says where.
//!
//! Like segments, nothing here looks at a clock: [`Filterer::at`] is given the place, [`Filterer::next_moment`] says when
//! to ask again.

use std::collections::BTreeSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use witty_client_api::types::PlaybackFilter;

/// What can be done about a stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Mute,
    Skip,
    /// Only a note on the screen.
    Warn,
}

/// One marked stretch, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub category: String,
    /// 1 mild, 2 moderate, 3 strong; 0 not said, which counts as strong.
    pub severity: u8,
    pub start: f64,
    pub end: f64,
    pub says: Act,
    pub label: Option<String>,
}

/// What the viewer makes of all the actions the title suggests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Force {
    /// Each as the title says.
    #[default]
    AsTitle,
    Mute,
    Skip,
    Warn,
}

impl Force {
    pub const ALL: [Self; 4] = [Self::AsTitle, Self::Mute, Self::Skip, Self::Warn];

    pub const fn words(self) -> &'static str {
        match self {
            Self::AsTitle => "As the title says",
            Self::Mute => "Always mute the sound",
            Self::Skip => "Always skip the scene",
            Self::Warn => "Only tell me",
        }
    }
}

/// What this viewer chose. Off until it is turned on: a viewer who never asked for filters sees none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub on: bool,
    /// The mildest that is acted on, 1 to 3.
    pub from: u8,
    pub force: Force,
    /// Categories turned off by name.
    pub except: BTreeSet<String>,
}

impl Default for Choice {
    fn default() -> Self {
        Self { on: false, from: 1, force: Force::AsTitle, except: BTreeSet::new() }
    }
}

impl Choice {
    pub fn severity_words(from: u8) -> &'static str {
        match from {
            3 => "Strong only",
            2 => "Moderate and strong",
            _ => "Everything marked",
        }
    }

    fn acts_on(&self, hit: &Hit) -> bool {
        // Not said counts as strong.
        let severity = if hit.severity == 0 { 3 } else { hit.severity.min(3) };
        self.on && !self.except.contains(&hit.category) && severity >= self.from
    }

    fn act(&self, hit: &Hit) -> Act {
        match self.force {
            Force::AsTitle => hit.says,
            Force::Mute => Act::Mute,
            Force::Skip => Act::Skip,
            Force::Warn => Act::Warn,
        }
    }
}

pub fn convert(served: Option<&[PlaybackFilter]>) -> Vec<Hit> {
    let mut out: Vec<Hit> = served
        .unwrap_or_default()
        .iter()
        .filter(|hit| hit.start_ms >= 0 && hit.end_ms > hit.start_ms)
        .map(|hit| Hit {
            category: hit.category.trim().to_lowercase(),
            severity: hit.severity.clamp(0, 3) as u8,
            start: hit.start_ms as f64 / 1000.0,
            end: hit.end_ms as f64 / 1000.0,
            says: match hit.action.as_str() {
                "skip" => Act::Skip,
                "mute" => Act::Mute,
                _ => Act::Warn,
            },
            label: hit.label.clone(),
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// What to do at one place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    pub mute: bool,
    /// Where to go to, when the place is in a scene that is skipped.
    pub skip_to: Option<f64>,
    /// What to say on the screen, when there is something to.
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Filterer {
    hits: Vec<Hit>,
}

impl Filterer {
    pub const fn new(hits: Vec<Hit>) -> Self {
        Self { hits }
    }

    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }

    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    /// The categories the title marks, each once, for the viewer to turn off.
    pub fn categories(&self) -> Vec<String> {
        let mut seen: Vec<String> = self.hits.iter().map(|hit| hit.category.clone()).collect();
        seen.sort();
        seen.dedup();
        seen
    }

    pub fn at(&self, position: f64, choice: &Choice) -> Effect {
        let mut effect = Effect::default();
        let mut skip_to: Option<f64> = None;
        let mut named: Option<&Hit> = None;
        for hit in self.hits.iter().filter(|hit| hit.start <= position && position < hit.end && choice.acts_on(hit)) {
            named.get_or_insert(hit);
            match choice.act(hit) {
                Act::Mute => effect.mute = true,
                Act::Skip => skip_to = Some(skip_to.map_or(hit.end, |to| to.max(hit.end))),
                Act::Warn => {}
            }
        }
        // A scene that ends where another skipped one begins goes on to the end of that one too.
        while let Some(to) = skip_to {
            let more = self
                .hits
                .iter()
                .filter(|hit| choice.acts_on(hit) && choice.act(hit) == Act::Skip && hit.start <= to && hit.end > to)
                .map(|hit| hit.end)
                .max_by(f64::total_cmp);
            match more {
                Some(end) if end > to => skip_to = Some(end),
                _ => break,
            }
        }
        effect.skip_to = skip_to;
        if let Some(hit) = named {
            let what = hit.label.as_deref().filter(|label| !label.trim().is_empty()).unwrap_or(&hit.category);
            effect.note = Some(match (skip_to.is_some(), effect.mute) {
                (true, _) => format!("Skipping a scene: {what}"),
                (false, true) => format!("Sound off for a moment: {what}"),
                (false, false) => format!("Marked: {what}"),
            });
        }
        effect
    }

    /// How long until the place is next at an edge of a stretch that is acted on, in the film's time made real by the
    /// speed. `None` when no more edges are coming.
    pub fn next_moment(&self, position: f64, speed: f64, choice: &Choice) -> Option<Duration> {
        self.hits
            .iter()
            .filter(|hit| choice.acts_on(hit))
            .flat_map(|hit| [hit.start, hit.end])
            .filter(|at| *at > position)
            .min_by(f64::total_cmp)
            .map(|at| Duration::from_secs_f64(((at - position) / speed.max(0.1)).min(86_400.0) + 0.02))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served(category: &str, severity: i32, start_ms: i64, end_ms: i64, action: &str) -> PlaybackFilter {
        PlaybackFilter {
            category: category.into(),
            severity,
            start_ms,
            end_ms,
            action: action.into(),
            label: None,
        }
    }

    fn filterer() -> Filterer {
        Filterer::new(convert(Some(&[
            served("Language", 2, 10_000, 12_000, "mute"),
            served("violence", 3, 20_000, 30_000, "skip"),
            served("violence", 1, 30_000, 35_000, "skip"),
            served("fright", 1, 40_000, 41_000, "warn"),
        ])))
    }

    fn on() -> Choice {
        Choice { on: true, ..Choice::default() }
    }

    #[test]
    fn nothing_happens_until_the_viewer_turns_filters_on() {
        let filters = filterer();
        assert_eq!(filters.at(11.0, &Choice::default()), Effect::default());
        assert_eq!(filters.next_moment(0.0, 1.0, &Choice::default()), None);
        assert_eq!(filters.categories(), ["fright", "language", "violence"]);
    }

    #[test]
    fn the_title_suggests_and_the_viewer_decides() {
        let filters = filterer();
        let effect = filters.at(11.0, &on());
        assert!(effect.mute && effect.skip_to.is_none());
        assert_eq!(effect.note.as_deref(), Some("Sound off for a moment: language"));
        // A skipped scene runs on into the one that follows it that is skipped too.
        let effect = filters.at(21.0, &on());
        assert_eq!(effect.skip_to, Some(35.0));
        assert!(!effect.mute);
        // Only a note.
        let effect = filters.at(40.5, &on());
        assert_eq!((effect.mute, effect.skip_to), (false, None));
        assert_eq!(effect.note.as_deref(), Some("Marked: fright"));
        // The viewer's word over the title's.
        let always_mute = Choice { force: Force::Mute, ..on() };
        assert!(filters.at(21.0, &always_mute).mute);
        assert_eq!(filters.at(21.0, &always_mute).skip_to, None);
        let always_skip = Choice { force: Force::Skip, ..on() };
        assert_eq!(filters.at(11.0, &always_skip).skip_to, Some(12.0));
    }

    #[test]
    fn mildness_and_categories_are_the_viewers_to_choose() {
        let filters = filterer();
        let strong = Choice { from: 3, ..on() };
        assert_eq!(filters.at(11.0, &strong), Effect::default());
        assert_eq!(filters.at(21.0, &strong).skip_to, Some(30.0));
        let mut except = on();
        except.except.insert("violence".into());
        assert_eq!(filters.at(21.0, &except), Effect::default());
        assert!(filters.at(11.0, &except).mute);
    }

    #[test]
    fn the_next_moment_is_the_next_edge_of_what_is_acted_on() {
        let filters = filterer();
        let wait = filters.next_moment(5.0, 1.0, &on()).unwrap();
        assert!((wait.as_secs_f64() - 5.02).abs() < 0.01, "{wait:?}");
        let strong = Choice { from: 3, ..on() };
        let wait = filters.next_moment(5.0, 2.0, &strong).unwrap();
        assert!((wait.as_secs_f64() - 7.52).abs() < 0.01, "{wait:?}");
        assert_eq!(filters.next_moment(41.0, 1.0, &on()), None);
    }
}
