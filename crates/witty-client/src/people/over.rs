//! A profile's own time: when to look at it, what to say as it runs out, and asking a parent for more.
//!
//! The server counts, and stops what plays when the time is over; this only says it before and after. While the server
//! hasn't said, nothing is promised, and a parent's yes is only ever the server's.

use std::time::{Duration, Instant};

use witty_client_api::types::ScreenTime;

use super::limits;

/// The minutes left at which something is said.
const WARN_AT: [i64; 4] = [1, 2, 5, 10];
/// How often the server is asked while something plays, and while nothing does.
const PLAYING: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(300);

/// What to do about the time that was heard.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    Nothing,
    /// So many minutes are left, which hasn't been said yet.
    Warn(String),
    /// It's over: stop, and say so.
    Over,
}

/// The time of the profile that is signed in, as the server last said.
#[derive(Default)]
pub struct Watch {
    due: Option<Instant>,
    asking: bool,
    /// The fewest minutes that were warned of.
    warned: Option<i64>,
    pub last: Option<ScreenTime>,
    /// Something couldn't be played, and the time may be why.
    refused: bool,
    /// Something was playing at the last look.
    played: bool,
}

impl Watch {
    /// Somebody signed in, or their limits may have changed: look now.
    pub fn look(&mut self) {
        self.due = Some(Instant::now());
    }

    /// Something couldn't be played: if it's the time, that is said.
    pub fn refused(&mut self) {
        // Nobody without limits is asked about.
        if self.last.as_ref().is_some_and(limited) {
            self.refused = true;
            self.look();
        }
    }

    pub fn alarm(&self) -> Option<Instant> {
        self.due.filter(|_| !self.asking)
    }

    /// Whether to ask the server now. Asked once until the answer comes.
    pub fn asks(&mut self, now: Instant) -> bool {
        let asks = !self.asking && self.due.is_some_and(|due| due <= now);
        if asks {
            (self.asking, self.due) = (true, None);
        }
        asks
    }

    /// The server answered, or didn't. `playing`: something plays now.
    pub fn heard(&mut self, answer: Option<ScreenTime>, playing: bool, now: Instant) -> Heard {
        self.asking = false;
        let refused = std::mem::take(&mut self.refused);
        let Some(time) = answer else {
            // Asked again later: what was last known still holds until the server says something else.
            self.due = self.due.or(Some(now + IDLE));
            return Heard::Nothing;
        };
        let has = limited(&time);
        let left = time.remaining_seconds.map(|seconds| (seconds.max(0) + 59) / 60);
        let allowed = time.allowed;
        self.last = Some(time);
        if self.due.is_none() && has {
            self.due = Some(now + if playing { PLAYING } else { IDLE });
        }
        if !allowed {
            self.warned = None;
            return if playing || refused { Heard::Over } else { Heard::Nothing };
        }
        let step = left.and_then(|left| WARN_AT.into_iter().find(|at| left <= *at));
        match step {
            // More time was given, so what was said may be said again.
            None => self.warned = None,
            Some(at) if self.warned.is_none_or(|warned| at != warned) => {
                let sooner = self.warned.is_none_or(|warned| at < warned);
                self.warned = Some(at);
                if playing && sooner {
                    let left = i32::try_from(left.unwrap_or(at).max(1)).unwrap_or(1);
                    return Heard::Warn(format!("{} of screen time left.", limits::length(left)));
                }
                if !playing {
                    // It is said once something plays.
                    self.warned = None;
                }
            }
            Some(_) => {}
        }
        Heard::Nothing
    }

    /// Whether something plays now. When it starts, the time is looked at soon, if there is any to look at.
    pub fn playing(&mut self, now: bool) {
        let before = std::mem::replace(&mut self.played, now);
        if now && !before && self.last.as_ref().is_some_and(limited) {
            self.look();
        }
    }
}

/// Whether the time says anything: somebody without time rules has none of these.
pub fn limited(time: &ScreenTime) -> bool {
    !time.allowed || time.remaining_seconds.is_some() || time.allowance_seconds.is_some() || time.until.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(seconds: i64) -> Option<ScreenTime> {
        Some(
            serde_json::from_value(serde_json::json!({
                "allowed": seconds > 0, "usedSeconds": 60, "extraSeconds": 0, "allowanceSeconds": 3600,
                "remainingSeconds": seconds,
            }))
            .unwrap(),
        )
    }

    fn warned(heard: Heard) -> bool {
        matches!(heard, Heard::Warn(_))
    }

    #[test]
    fn each_step_is_said_once_and_again_after_more_time_was_given() {
        let now = Instant::now();
        let mut watch = Watch::default();
        assert_eq!(watch.heard(left(1200), true, now), Heard::Nothing);
        assert!(warned(watch.heard(left(590), true, now)));
        assert_eq!(watch.heard(left(560), true, now), Heard::Nothing);
        assert!(warned(watch.heard(left(290), true, now)));
        assert!(warned(watch.heard(left(110), true, now)));
        assert!(warned(watch.heard(left(50), true, now)));
        assert_eq!(watch.heard(left(0), true, now), Heard::Over);
        assert_eq!(watch.heard(left(900), true, now), Heard::Nothing);
        assert!(warned(watch.heard(left(590), true, now)));
    }

    #[test]
    fn nothing_is_said_while_nothing_plays_until_something_does() {
        let now = Instant::now();
        let mut watch = Watch::default();
        assert_eq!(watch.heard(left(290), false, now), Heard::Nothing);
        assert!(warned(watch.heard(left(280), true, now)));
        assert_eq!(watch.heard(left(0), false, now), Heard::Nothing);
        watch.refused();
        assert_eq!(watch.heard(left(0), false, now), Heard::Over, "it is why something couldn't be played");
    }

    #[test]
    fn somebody_without_time_rules_is_asked_about_once() {
        let now = Instant::now();
        let mut watch = Watch::default();
        watch.look();
        assert!(watch.asks(Instant::now()));
        assert!(!watch.asks(Instant::now()), "not twice at a time");
        let free = serde_json::json!({"allowed": true, "usedSeconds": 0, "extraSeconds": 0});
        assert_eq!(watch.heard(Some(serde_json::from_value(free).unwrap()), true, now), Heard::Nothing);
        assert_eq!(watch.alarm(), None);
        watch.playing(true);
        assert_eq!(watch.alarm(), None);
    }

    #[test]
    fn no_answer_is_not_a_yes() {
        let now = Instant::now();
        let mut watch = Watch::default();
        watch.heard(left(0), false, now);
        watch.heard(None, true, now);
        assert!(watch.last.as_ref().is_some_and(|time| !time.allowed));
        assert!(watch.alarm().is_some());
    }
}
