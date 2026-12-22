//! The quality ladder: the sizes a viewer can ask the server for, and the guard that goes down it by itself when the
//! picture keeps stopping.
//!
//! A choice is the short string of the server's contract (`h720-b4000` is at most 720 lines and 4000 kbit/s). Asking
//! for another one is asking for the playback again, at the place the film has got to (see `Client::replay`).

use serde::{Deserialize, Serialize};

/// What the viewer asks the server for, best first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// The server's own choice for this profile, and where the device is.
    #[default]
    Auto,
    /// No limit of the viewer's own.
    Original,
    P1080,
    P720,
    P480,
    P360,
    P240,
}

impl Quality {
    pub const ALL: [Self; 7] =
        [Self::Auto, Self::Original, Self::P1080, Self::P720, Self::P480, Self::P360, Self::P240];

    /// What `PlaybackRequest.quality` says. `None` is Auto, which is left out.
    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Original => Some("original"),
            Self::P1080 => Some("h1080-b8000"),
            Self::P720 => Some("h720-b4000"),
            Self::P480 => Some("h480-b2000"),
            Self::P360 => Some("h360-b1000"),
            Self::P240 => Some("h240-b500"),
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Original => "Original",
            Self::P1080 => "1080p · 8 Mbit/s",
            Self::P720 => "720p · 4 Mbit/s",
            Self::P480 => "480p · 2 Mbit/s",
            Self::P360 => "360p · 1 Mbit/s",
            Self::P240 => "240p · 0.5 Mbit/s",
        }
    }

    /// The most lines of a size; nothing for Auto and Original.
    pub fn height(self) -> Option<u32> {
        self.code()?.strip_prefix('h')?.split_once("-b")?.0.parse().ok()
    }

    /// Whether to offer it for a title with this ladder. All are offered when the server says none.
    pub fn offered(self, ladder: &[(u32, u32)]) -> bool {
        ladder.is_empty() || self.height().is_none_or(|lines| ladder.iter().any(|rung| rung.0 == lines))
    }

    /// The next size down, or `None` at the bottom. Auto and Original go down from the top of the ladder.
    pub const fn lower(self) -> Option<Self> {
        match self {
            Self::Auto | Self::Original => Some(Self::P1080),
            Self::P1080 => Some(Self::P720),
            Self::P720 => Some(Self::P480),
            Self::P480 => Some(Self::P360),
            Self::P360 => Some(Self::P240),
            Self::P240 => None,
        }
    }

    /// The next size up, or `None` at the top.
    pub const fn higher(self) -> Option<Self> {
        match self {
            Self::Auto | Self::Original | Self::P1080 => None,
            Self::P720 => Some(Self::P1080),
            Self::P480 => Some(Self::P720),
            Self::P360 => Some(Self::P480),
            Self::P240 => Some(Self::P360),
        }
    }

    /// Where on the ladder, 0 for the top: for comparing a size with the one the viewer chose.
    const fn rank(self) -> u8 {
        match self {
            Self::Auto | Self::Original => 0,
            Self::P1080 => 1,
            Self::P720 => 2,
            Self::P480 => 3,
            Self::P360 => 4,
            Self::P240 => 5,
        }
    }
}

/// How the guard goes down and up the ladder.
const STALLS_TO_DROP: usize = 2;
/// The stalls that count are those within this many seconds of each other.
const STALL_WINDOW: f64 = 60.0;
/// How long a size has to hold without a stall before the guard tries one size up again.
const TRY_UP_AFTER: f64 = 300.0;
/// A stall this soon after going up puts it back down for good.
const UP_FAILS_WITHIN: f64 = 90.0;

/// What the guard wants done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Hold,
    /// Ask for this size.
    To(Quality),
}

/// Watches how often the picture stopped to wait for data, and goes down a size when that keeps happening, and up again
/// after a long good stretch (once: a stall right after going up ends the trying).
#[derive(Clone, Debug)]
pub struct Guard {
    /// What the viewer chose, which the guard never goes above.
    chosen: Quality,
    /// What is asked for now.
    now: Quality,
    /// Stalls the engine had counted when last looked at.
    seen: u32,
    /// When the recent stalls were, in seconds of the film.
    recent: Vec<f64>,
    /// When the size last changed.
    changed_at: f64,
    /// Whether the last change was going up, and so a stall soon after is its failing.
    went_up: bool,
    /// Going up again didn't hold.
    given_up: bool,
}

impl Guard {
    pub const fn new(chosen: Quality) -> Self {
        Self { chosen, now: chosen, seen: 0, recent: Vec::new(), changed_at: 0.0, went_up: false, given_up: false }
    }

    /// The viewer chose `chosen`, and the title is being asked for at `now`, as when it was asked for again.
    pub fn lowered(chosen: Quality, now: Quality, at: f64) -> Self {
        Self { now, changed_at: at, ..Self::new(chosen) }
    }

    /// What the viewer chose.
    pub const fn chosen(&self) -> Quality {
        self.chosen
    }

    pub const fn asking(&self) -> Quality {
        self.now
    }

    /// The viewer chose a size themselves: the guard starts again from it.
    pub fn choose(&mut self, chosen: Quality, at: f64) {
        *self = Self { changed_at: at, ..Self::new(chosen) };
    }

    /// The engine says how many stalls there have been, and `at` is where the film is, in seconds. The first look at
    /// a count only takes it, as a film that was opened again carries its count on.
    pub fn look(&mut self, stalls: u32, at: f64) -> Move {
        let new = stalls.saturating_sub(self.seen);
        self.seen = stalls;
        if new == 0 {
            return self.try_up(at);
        }
        for _ in 0..new {
            self.recent.push(at);
        }
        self.recent.retain(|stall| at - *stall <= STALL_WINDOW && *stall <= at);
        if self.went_up && at - self.changed_at <= UP_FAILS_WITHIN {
            self.given_up = true;
            return self.down(at);
        }
        if self.recent.len() >= STALLS_TO_DROP { self.down(at) } else { Move::Hold }
    }

    fn down(&mut self, at: f64) -> Move {
        let Some(lower) = self.now.lower() else { return Move::Hold };
        self.now = lower;
        self.changed_at = at;
        self.went_up = false;
        self.recent.clear();
        Move::To(lower)
    }

    fn try_up(&mut self, at: f64) -> Move {
        if self.given_up || at - self.changed_at < TRY_UP_AFTER {
            return Move::Hold;
        }
        let Some(higher) = self.now.higher().filter(|higher| higher.rank() >= self.chosen.rank()) else {
            // Back at what was chosen, or never below it.
            if self.now != self.chosen && self.now.rank() > self.chosen.rank() && self.chosen.rank() <= 1 {
                self.now = self.chosen;
                self.went_up = true;
                self.changed_at = at;
                return Move::To(self.chosen);
            }
            return Move::Hold;
        };
        self.now = higher;
        self.went_up = true;
        self.changed_at = at;
        Move::To(higher)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladder_goes_down_and_up_in_steps() {
        assert_eq!(Quality::Auto.lower(), Some(Quality::P1080));
        assert_eq!(Quality::P720.lower(), Some(Quality::P480));
        assert_eq!(Quality::P240.lower(), None);
        assert_eq!(Quality::P480.higher(), Some(Quality::P720));
        assert_eq!(Quality::P1080.higher(), None);
        assert_eq!(Quality::Auto.code(), None);
        assert_eq!(Quality::P720.code(), Some("h720-b4000"));
        assert_eq!(Quality::ALL.len(), 7);
    }

    #[test]
    fn one_stall_is_nothing_two_close_together_go_down_a_size() {
        let mut guard = Guard::new(Quality::Auto);
        assert_eq!(guard.look(0, 10.0), Move::Hold);
        assert_eq!(guard.look(1, 20.0), Move::Hold);
        assert_eq!(guard.look(2, 40.0), Move::To(Quality::P1080));
        assert_eq!(guard.asking(), Quality::P1080);
        // Stalls far apart don't add up.
        let mut slow = Guard::new(Quality::P720);
        assert_eq!(slow.look(1, 10.0), Move::Hold);
        assert_eq!(slow.look(2, 200.0), Move::Hold);
    }

    #[test]
    fn a_long_good_stretch_tries_the_size_above_and_a_stall_after_it_ends_the_trying() {
        let mut guard = Guard::new(Quality::P720);
        assert_eq!(guard.look(2, 10.0), Move::To(Quality::P480));
        assert_eq!(guard.look(2, 100.0), Move::Hold);
        assert_eq!(guard.look(2, 400.0), Move::To(Quality::P720));
        // Never above what was chosen.
        assert_eq!(guard.look(2, 900.0), Move::Hold);
        // It stalls soon after going up again: down, and no more trying.
        let mut guard = Guard::new(Quality::P720);
        assert_eq!(guard.look(2, 10.0), Move::To(Quality::P480));
        assert_eq!(guard.look(2, 400.0), Move::To(Quality::P720));
        assert_eq!(guard.look(3, 430.0), Move::To(Quality::P480));
        assert_eq!(guard.look(3, 5_000.0), Move::Hold);
    }

    #[test]
    fn the_bottom_holds_and_a_choice_starts_it_again() {
        let mut guard = Guard::new(Quality::P240);
        assert_eq!(guard.look(5, 10.0), Move::Hold);
        guard.choose(Quality::P1080, 20.0);
        assert_eq!(guard.asking(), Quality::P1080);
        assert_eq!(guard.look(0, 30.0), Move::Hold);
    }
}
