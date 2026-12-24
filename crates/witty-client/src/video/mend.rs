//! What to do when a title stops by itself: how often to start it again, how long to wait each time, and the words for
//! why. The tries are few, and the wait grows, so that a server that is busy isn't asked more than it can answer.

use std::time::{Duration, Instant};

/// The waits before each try. After the last the person is asked.
const WAITS: [u64; 5] = [1, 3, 8, 20, 45];
/// A title that has played this long since the last try is well again.
const WELL_AFTER: Duration = Duration::from_secs(60);
/// Waiting for data this long is the same as having stopped.
pub const STALLED_FOR: Duration = Duration::from_secs(30);

/// Why a title doesn't play, as far as what to do about it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The server can't be reached, or stopped sending.
    Lost,
    /// The server has too much to do.
    Busy,
    /// The person may not play it, or not now.
    Refused,
    /// The server failed at it.
    Server,
    /// This device can't play what it was sent.
    Device,
    /// The server can't make a stream of it.
    Unplayable,
}

impl Cause {
    /// What a player's or a server's words mean.
    pub fn of(words: &str) -> Self {
        let words = words.to_lowercase();
        let has = |some: &[&str]| some.iter().any(|one| words.contains(one));
        if has(&[&witty_player::UNPLAYABLE.to_lowercase()]) {
            Self::Unplayable
        } else if has(&["403", "forbidden", "not allowed", "may not", "screen time", "turned off", "limit"]) {
            Self::Refused
        } else if has(&["429", "503", "busy", "too many"]) {
            Self::Busy
        } else if has(&["500", "502", "504", "server error", "server failed"]) {
            Self::Server
        } else if has(&["codec", "decode", "decoder", "invalid data", "no picture", "unsupported", "format"]) {
            Self::Device
        } else {
            Self::Lost
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::Lost => "The server stopped answering.",
            Self::Busy => "The server is busy with other titles.",
            Self::Refused => "This title can't be played on this profile now.",
            Self::Server => "The server couldn't send this title. Its log may say why.",
            Self::Device => "This device can't play this title as it was sent.",
            Self::Unplayable => witty_player::UNPLAYABLE,
        }
    }

    /// Whether starting it again by itself may help.
    pub const fn mends(self) -> bool {
        !matches!(self, Self::Refused | Self::Unplayable)
    }
}

/// A title being started again.
#[derive(Clone, Debug, Default)]
pub struct Mending {
    tried: usize,
    /// When the next try is due, while there is one.
    pub due: Option<Instant>,
    last: Option<Instant>,
}

impl Mending {
    /// It stopped. When it is to be started again, or `None` when that has been tried enough.
    pub fn stopped(&mut self, cause: Cause, now: Instant) -> Option<Instant> {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) > WELL_AFTER) {
            self.tried = 0;
        }
        let wait = WAITS.get(self.tried).filter(|_| cause.mends())?;
        self.tried += 1;
        let due = now + Duration::from_secs(*wait);
        (self.due, self.last) = (Some(due), Some(due));
        self.due
    }

    /// The time has come: the try is taken.
    pub fn take(&mut self, now: Instant) -> bool {
        let is_due = self.due.is_some_and(|due| due <= now);
        if is_due {
            self.due = None;
        }
        is_due
    }

    /// The network came back, or the person asked: now, and with all the tries again.
    pub fn at_once(&mut self) {
        *self = Self { due: Some(Instant::now()), ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waits_grow_and_end_and_a_long_good_stretch_starts_them_over() {
        let (mut mending, start) = (Mending::default(), Instant::now());
        let mut now = start;
        for wait in WAITS {
            let due = mending.stopped(Cause::Lost, now).unwrap();
            assert_eq!(due - now, Duration::from_secs(wait));
            assert!(!mending.take(now));
            assert!(mending.take(due) && !mending.take(due));
            now = due + Duration::from_secs(5);
        }
        assert_eq!(mending.stopped(Cause::Lost, now), None);
        assert!(mending.stopped(Cause::Lost, now + Duration::from_secs(120)).is_some());
        assert_eq!(Mending::default().stopped(Cause::Refused, now), None);
    }

    #[test]
    fn words_say_what_kind_of_trouble_it_is() {
        assert_eq!(Cause::of("The film can't be reached: status 503."), Cause::Busy);
        assert_eq!(Cause::of("No decoder for this"), Cause::Device);
        assert_eq!(Cause::of("connection reset"), Cause::Lost);
        assert_eq!(Cause::of("Screen time is over for today."), Cause::Refused);
        let broke = format!("The film stopped coming: {}", witty_player::UNPLAYABLE);
        assert_eq!(Mending::default().stopped(Cause::of(&broke), Instant::now()), None);
    }
}
