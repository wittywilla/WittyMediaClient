//! The sleep timer: playing stops after a while, or at the end of what plays.

use std::time::{Duration, Instant};

/// When to stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sleep {
    #[default]
    Off,
    At(Instant),
    /// When this title ends, and nothing plays after it.
    End,
}

/// What can be chosen, in minutes.
pub const MINUTES: [u64; 6] = [15, 30, 45, 60, 90, 120];

impl Sleep {
    pub fn after(minutes: u64, now: Instant) -> Self {
        Self::At(now + Duration::from_secs(minutes * 60))
    }

    pub fn words(self, now: Instant) -> String {
        match self {
            Self::Off => "Off".into(),
            Self::End => "At the end of this title".into(),
            Self::At(at) => {
                let left = at.saturating_duration_since(now).as_secs().div_ceil(60);
                format!("In {left} min")
            }
        }
    }

    pub fn due(self, now: Instant) -> bool {
        matches!(self, Self::At(at) if at <= now)
    }

    pub const fn at(self) -> Option<Instant> {
        match self {
            Self::At(at) => Some(at),
            Self::Off | Self::End => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_due_when_its_minutes_are_over_and_says_what_is_left() {
        let now = Instant::now();
        let sleep = Sleep::after(15, now);
        assert_eq!(sleep.words(now), "In 15 min");
        assert!(!sleep.due(now + Duration::from_secs(899)) && sleep.due(now + Duration::from_secs(900)));
        assert!(!Sleep::End.due(now) && !Sleep::Off.due(now));
    }
}
