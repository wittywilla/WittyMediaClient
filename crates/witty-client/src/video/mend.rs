//! What to do when a title stops by itself: how often to start it again, how long to wait each time, and the words for
//! why. The tries are few, and the wait grows, so that a server that is busy isn't asked more than it can answer.

use std::time::{Duration, Instant};

use witty_player::way::Fault;

/// The waits before each try. After the last the person is asked.
const WAITS: [u64; 5] = [1, 3, 8, 20, 45];
/// A title that has played this long since the last try is well again.
const WELL_AFTER: Duration = Duration::from_secs(60);
/// Waiting for data, or for the first picture, this long with nothing more coming is the same as having stopped.
pub const STALLED_FOR: Duration = Duration::from_secs(15);

/// Why a title doesn't play, as far as what to do about it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The server can't be reached, or stopped sending.
    Lost,
    /// The server answers, and has nothing of this to send.
    Missing,
    /// The server has too much to do.
    Busy,
    /// The person may not play it, or not now.
    Refused,
    /// The private connection has no way to the server: nothing is wrong with the title.
    Away(Fault),
    /// The server failed at it.
    Server,
    /// The server couldn't start or go on converting it.
    Converting,
    /// This device can't play what it was sent.
    Device,
    /// The server can't make a stream of it.
    Unplayable,
    /// It was opened, and no picture came.
    NoPicture,
}

impl Cause {
    /// What a player's or a server's words mean.
    pub fn of(words: &str) -> Self {
        // Before the numbers: a connection from away answers 502 and 403 of its own.
        if let Some(fault) = Fault::in_words(words) {
            return Self::Away(fault);
        }
        let words = words.to_lowercase();
        let has = |some: &[&str]| some.iter().any(|one| words.contains(one));
        if has(&[&witty_player::UNPLAYABLE.to_lowercase()]) {
            Self::Unplayable
        } else if has(&["500 for a part of the movie", "can't convert"]) {
            Self::Converting
        } else if has(&["404", "410", "not found", "no such"]) {
            Self::Missing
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
            Self::Missing => "Not found: the server has nothing to play for this.",
            Self::Busy => "The server is busy with other titles.",
            Self::Refused => "This title can't be played on this profile now.",
            Self::Away(fault) => fault.words(),
            Self::Server => "The server couldn't send this title. Its log may say why.",
            Self::Converting => "The server couldn't convert this title. Its log may say why.",
            Self::Device => "This device can't play this title as it was sent.",
            Self::Unplayable => witty_player::UNPLAYABLE,
            Self::NoPicture => "No picture came from this video.",
        }
    }

    /// Whether what the player or the server said adds something for the person. What the connection said is for the log.
    pub const fn tells(self) -> bool {
        matches!(self, Self::Refused | Self::Device)
    }

    /// Whether starting it again by itself may help.
    pub const fn mends(self) -> bool {
        !matches!(self, Self::Refused | Self::Unplayable | Self::NoPicture | Self::Away(Fault::NotListed))
    }
}

/// Whether a video has shown a picture, and how long it has been without its first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blank {
    since: Option<Instant>,
    /// How many pictures the engine had shown when this was first looked at.
    first: Option<i64>,
    /// Up to where data had come at the last look.
    filled: f64,
    pub seen: bool,
}

impl Blank {
    /// Whether more data has come since the last look: slow, but getting there.
    pub fn filling(&mut self, buffered: Option<f64>) -> bool {
        let Some(to) = buffered else { return false };
        let grew = to > self.filled + 0.25;
        // A seek back starts over.
        if grew || to < self.filled - 5.0 {
            self.filled = to;
        }
        grew
    }

    /// A look at the engine: the pictures it has shown (`None` when it can't tell) and whether one waits to be drawn.
    pub fn look(&mut self, shown: Option<i64>, fresh: bool) {
        self.seen |= match shown {
            None => true,
            Some(shown) => fresh || (shown > 0 && shown != *self.first.get_or_insert(shown)),
        };
    }

    /// Counts the time with no picture while it should be coming. `true` once, when that has been too long.
    pub fn too_long(&mut self, going: bool, grew: bool, now: Instant) -> bool {
        if !going || self.seen {
            self.since = None;
            return false;
        }
        if grew {
            self.since = None;
        }
        let long = now.saturating_duration_since(*self.since.get_or_insert(now)) >= STALLED_FOR;
        if long {
            self.since = None;
        }
        long
    }

    /// When it will have been too long.
    pub fn due(&self) -> Option<Instant> {
        self.since.map(|since| since + STALLED_FOR)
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
        // What isn't there a second time won't be there in a minute.
        let most = if cause == Cause::Missing { 1 } else { WAITS.len() };
        let wait = WAITS[..most].get(self.tried).filter(|_| cause.mends())?;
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
        assert_eq!(Cause::of("The movie can't be reached: status 503."), Cause::Busy);
        // Was: "The server stopped answering", when the server had no FFmpeg it could start.
        assert_eq!(Cause::of("The server answered 500 for a part of the movie."), Cause::Converting);
        assert_eq!(Cause::of("This server can't convert video"), Cause::Converting);
        assert_eq!(Cause::of("No decoder for this"), Cause::Device);
        assert_eq!(Cause::of("connection reset"), Cause::Lost);
        assert_eq!(Cause::of("Screen time is over for today."), Cause::Refused);
        let away = |fault: Fault| Cause::of(&format!("The movie stopped coming: {fault}"));
        assert_eq!(away(Fault::Away), Cause::Away(Fault::Away));
        assert!(away(Fault::Starting).mends() && !away(Fault::NotListed).mends());
        assert_eq!(Cause::of("The server answered 502 for the movie."), Cause::Server);
        let broke = format!("The movie stopped coming: {}", witty_player::UNPLAYABLE);
        assert_eq!(Mending::default().stopped(Cause::of(&broke), Instant::now()), None);
    }
}
