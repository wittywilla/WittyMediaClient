//! The marked stretches of a title (intro, recap, credits...) and what the viewer wants done with each: a button to
//! skip it, skipping by itself, or only a mark on the seek bar.
//!
//! Nothing here looks at a clock. The app asks [`Skipper::decide`] where the film is, and [`Skipper::next_moment`] when
//! it needs to look again, so that a film that is playing with nothing to do is not looked at (idle stays at zero).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use witty_client_api::types::{PlaybackSegment, SegmentAction, SegmentKind};

/// What a stretch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Intro,
    Recap,
    Credits,
    Preview,
    Commercial,
    Postcredits,
    Custom,
}

impl Kind {
    pub const ALL: [Self; 7] =
        [Self::Intro, Self::Recap, Self::Credits, Self::Preview, Self::Commercial, Self::Postcredits, Self::Custom];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Recap => "recap",
            Self::Credits => "credits",
            Self::Preview => "preview",
            Self::Commercial => "commercial",
            Self::Postcredits => "postcredits",
            Self::Custom => "custom",
        }
    }

    /// The kind in words, as a name for what is skipped.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Recap => "recap",
            Self::Credits => "credits",
            Self::Preview => "preview",
            Self::Commercial => "ad break",
            Self::Postcredits => "extra scene",
            Self::Custom => "section",
        }
    }

    const fn from_served(kind: SegmentKind) -> Self {
        match kind {
            SegmentKind::Intro => Self::Intro,
            SegmentKind::Recap => Self::Recap,
            SegmentKind::Credits => Self::Credits,
            SegmentKind::Preview => Self::Preview,
            SegmentKind::Commercial => Self::Commercial,
            SegmentKind::Postcredits => Self::Postcredits,
            SegmentKind::Custom | SegmentKind::Unknown => Self::Custom,
        }
    }
}

/// What the title says is done with a stretch, or what the viewer made of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// A button to skip it, while it plays.
    Button,
    /// Skipped as it begins.
    Auto,
    /// Only marked on the seek bar.
    Mark,
}

/// The viewer's choice for a kind of stretch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Skip {
    /// What the title says.
    #[default]
    AsTitle,
    Button,
    Auto,
    /// Only the mark, whatever the title says.
    Off,
}

impl Skip {
    pub const ALL: [Self; 4] = [Self::AsTitle, Self::Button, Self::Auto, Self::Off];

    pub const fn words(self) -> &'static str {
        match self {
            Self::AsTitle => "As the title says",
            Self::Button => "Show a button",
            Self::Auto => "Skip by itself",
            Self::Off => "Don't skip",
        }
    }
}

/// The viewer's choices, by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skips(BTreeMap<String, Skip>);

impl Skips {
    pub fn get(&self, kind: Kind) -> Skip {
        self.0.get(kind.key()).copied().unwrap_or_default()
    }

    pub fn set(&mut self, kind: Kind, skip: Skip) {
        if skip == Skip::AsTitle {
            self.0.remove(kind.key());
        } else {
            self.0.insert(kind.key().to_owned(), skip);
        }
    }
}

/// One marked stretch, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub kind: Kind,
    pub start: f64,
    pub end: f64,
    pub says: How,
    pub label: Option<String>,
}

impl Seg {
    /// What is done with it, the title's word and the viewer's together.
    pub fn how(&self, choice: Skip) -> How {
        match choice {
            Skip::AsTitle => self.says,
            Skip::Button => How::Button,
            Skip::Auto => How::Auto,
            Skip::Off => How::Mark,
        }
    }

    /// The words of the button.
    pub fn button(&self) -> String {
        match self.label.as_deref().map(str::trim).filter(|label| !label.is_empty()) {
            Some(label) if self.kind == Kind::Custom => format!("Skip {label}"),
            _ => format!("Skip {}", self.kind.name()),
        }
    }
}

/// What the server said, in seconds and in order. A stretch that ends before it begins is left out.
pub fn convert(served: &[PlaybackSegment]) -> Vec<Seg> {
    let mut out: Vec<Seg> = served
        .iter()
        .filter(|seg| seg.start_ms >= 0 && seg.end_ms > seg.start_ms)
        .map(|seg| Seg {
            kind: Kind::from_served(seg.kind),
            start: seg.start_ms as f64 / 1000.0,
            end: seg.end_ms as f64 / 1000.0,
            says: match seg.action {
                Some(SegmentAction::Auto) => How::Auto,
                Some(SegmentAction::Mark) => How::Mark,
                Some(SegmentAction::Button | SegmentAction::Unknown) | None => How::Button,
            },
            label: seg.label.clone(),
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// How long after a stretch begins it is still skipped by itself. Past that, someone went into it on purpose.
const AUTO_WINDOW: f64 = 3.0;
/// The end of a stretch isn't worth a button this close to it.
const END_SLACK: f64 = 0.75;
/// How long "Skipped. Undo" stays.
pub const UNDO_STAYS: Duration = Duration::from_secs(8);

/// What was just skipped, and where to go back to.
#[derive(Clone, Debug, PartialEq)]
pub struct Undo {
    pub words: String,
    pub from: f64,
    pub until: Instant,
}

/// The button on show.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub index: usize,
    pub words: String,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    Nothing,
    Prompt(Prompt),
    /// Skip it now.
    Jump(Prompt),
}

#[derive(Clone, Debug, Default)]
pub struct Skipper {
    segs: Vec<Seg>,
    /// Which were skipped by itself or by hand once, so that going back into one is the viewer's own business.
    handled: Vec<bool>,
    undo: Option<Undo>,
}

impl Skipper {
    pub fn new(segs: Vec<Seg>) -> Self {
        let handled = vec![false; segs.len()];
        Self { segs, handled, undo: None }
    }

    pub fn segs(&self) -> &[Seg] {
        &self.segs
    }

    pub fn is_empty(&self) -> bool {
        self.segs.is_empty()
    }

    /// The stretch the film is in.
    pub fn at(&self, position: f64) -> Option<&Seg> {
        self.segs.iter().find(|seg| seg.start <= position && position < seg.end)
    }

    /// What to do at this place. `playing` is false while paused or loading: nothing is skipped by itself then.
    pub fn decide(&mut self, position: f64, playing: bool, skips: &Skips) -> Decision {
        let found = self.segs.iter().enumerate().find(|(_, seg)| {
            seg.start <= position && position < seg.end - END_SLACK && seg.how(skips.get(seg.kind)) != How::Mark
        });
        let Some((index, seg)) = found else { return Decision::Nothing };
        let prompt = Prompt { index, words: seg.button(), to: seg.end };
        let auto = seg.how(skips.get(seg.kind)) == How::Auto;
        if auto && playing && !self.handled[index] && position - seg.start <= AUTO_WINDOW {
            Decision::Jump(prompt)
        } else {
            Decision::Prompt(prompt)
        }
    }

    /// A stretch was skipped, by itself or by a press: it can be undone for a while.
    pub fn skipped(&mut self, prompt: &Prompt, from: f64, now: Instant) {
        if let Some(done) = self.handled.get_mut(prompt.index) {
            *done = true;
        }
        let words = prompt.words.strip_prefix("Skip ").unwrap_or(&prompt.words);
        self.undo = Some(Undo { words: format!("Skipped {words}"), from, until: now + UNDO_STAYS });
    }

    pub const fn undoing(&self) -> Option<&Undo> {
        self.undo.as_ref()
    }

    /// Takes the undo, and says where to go back to.
    pub fn undo(&mut self) -> Option<f64> {
        self.undo.take().map(|undo| undo.from)
    }

    /// Drops an undo that has stayed long enough. `true` when it did.
    pub fn expire(&mut self, now: Instant) -> bool {
        let over = self.undo.as_ref().is_some_and(|undo| undo.until <= now);
        if over {
            self.undo = None;
        }
        over
    }

    /// When to look at the film again for this, from where it is: the next time a stretch begins or ends, and when the
    /// undo goes. `None` when nothing is coming.
    pub fn next_moment(&self, position: f64, speed: f64, now: Instant, skips: &Skips) -> Option<Duration> {
        let boundary = self
            .segs
            .iter()
            .filter(|seg| seg.how(skips.get(seg.kind)) != How::Mark)
            .flat_map(|seg| [seg.start, seg.end - END_SLACK])
            .filter(|at| *at > position)
            .min_by(f64::total_cmp)
            .map(|at| Duration::from_secs_f64(((at - position) / speed.max(0.1)).min(86_400.0) + 0.05));
        let undo = self.undo.as_ref().map(|undo| undo.until.saturating_duration_since(now));
        [boundary, undo].into_iter().flatten().min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served(kind: SegmentKind, start_ms: i64, end_ms: i64, action: Option<SegmentAction>) -> PlaybackSegment {
        PlaybackSegment { kind, start_ms, end_ms, action, source: None, label: None }
    }

    fn skipper() -> Skipper {
        Skipper::new(convert(&[
            served(SegmentKind::Credits, 100_000, 120_000, Some(SegmentAction::Button)),
            served(SegmentKind::Intro, 10_000, 30_000, Some(SegmentAction::Auto)),
            served(SegmentKind::Recap, 0, 10_000, Some(SegmentAction::Mark)),
            served(SegmentKind::Preview, 50_000, 50_000, None),
        ]))
    }

    #[test]
    fn what_the_server_says_is_in_seconds_and_in_order_and_what_makes_no_sense_is_left_out() {
        let skipper = skipper();
        let kinds: Vec<_> = skipper.segs().iter().map(|seg| seg.kind).collect();
        assert_eq!(kinds, [Kind::Recap, Kind::Intro, Kind::Credits]);
        assert_eq!(skipper.segs()[1].end, 30.0);
        assert_eq!(skipper.at(15.0).map(|seg| seg.kind), Some(Kind::Intro));
        assert_eq!(skipper.at(40.0), None);
    }

    #[test]
    fn a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say() {
        let mut skipper = skipper();
        let skips = Skips::default();
        // A recap marked only is nothing to press.
        assert_eq!(skipper.decide(5.0, true, &skips), Decision::Nothing);
        // An intro the title skips by itself, as it begins.
        let jump = skipper.decide(10.5, true, &skips);
        assert!(
            matches!(&jump, Decision::Jump(prompt) if prompt.to == 30.0 && prompt.words == "Skip intro"),
            "{jump:?}"
        );
        // Paused, it only offers.
        assert!(matches!(skipper.decide(10.5, false, &skips), Decision::Prompt(_)));
        // Someone who went into the middle of it is offered the button.
        assert!(matches!(skipper.decide(20.0, true, &skips), Decision::Prompt(_)));
        // The viewer's word wins.
        let mut mine = Skips::default();
        mine.set(Kind::Intro, Skip::Off);
        assert_eq!(skipper.decide(10.5, true, &mine), Decision::Nothing);
        mine.set(Kind::Recap, Skip::Button);
        assert!(matches!(skipper.decide(5.0, true, &mine), Decision::Prompt(_)));
        mine.set(Kind::Credits, Skip::Auto);
        assert!(matches!(skipper.decide(100.5, true, &mine), Decision::Jump(_)));
    }

    #[test]
    fn a_skip_can_be_undone_for_a_while_and_is_not_made_again_by_itself() {
        let mut skipper = skipper();
        let skips = Skips::default();
        let now = Instant::now();
        let Decision::Jump(prompt) = skipper.decide(10.5, true, &skips) else { panic!("no jump") };
        skipper.skipped(&prompt, 10.5, now);
        assert_eq!(skipper.undoing().map(|undo| undo.words.as_str()), Some("Skipped intro"));
        assert_eq!(skipper.undo(), Some(10.5));
        assert_eq!(skipper.undo(), None);
        // Back where it was: a button, not another jump.
        assert!(matches!(skipper.decide(10.6, true, &skips), Decision::Prompt(_)));
        // It goes by itself.
        skipper.skipped(&prompt, 10.5, now);
        assert!(!skipper.expire(now + Duration::from_secs(1)));
        assert!(skipper.expire(now + UNDO_STAYS));
        assert!(skipper.undoing().is_none());
    }

    #[test]
    fn the_next_moment_is_the_next_edge_in_the_films_own_time_and_nothing_when_nothing_is_coming() {
        let skipper = skipper();
        let skips = Skips::default();
        let now = Instant::now();
        // Before the intro (the recap is a mark): 4 seconds at double speed is 2 seconds.
        let wait = skipper.next_moment(6.0, 2.0, now, &skips).unwrap();
        assert!((wait.as_secs_f64() - 2.05).abs() < 0.01, "{wait:?}");
        // Past the last edge.
        assert_eq!(skipper.next_moment(119.5, 1.0, now, &skips), None);
        // With every stretch only a mark there is nothing to wait for.
        let mut off = Skips::default();
        for kind in Kind::ALL {
            off.set(kind, Skip::Off);
        }
        assert_eq!(skipper.next_moment(0.0, 1.0, now, &off), None);
    }

    #[test]
    fn a_custom_stretch_is_named_by_its_label() {
        let mut served = served(SegmentKind::Custom, 1_000, 5_000, None);
        served.label = Some("the long dream".into());
        let segs = convert(&[served]);
        assert_eq!(segs[0].button(), "Skip the long dream");
    }
}
