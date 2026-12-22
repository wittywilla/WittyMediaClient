//! Two guards of a live picture. [`Auto`] picks how large a picture the link carries: smaller when it keeps waiting,
//! larger again when it hasn't for a good while. [`Still`] notices a picture that stands still while its sound goes on,
//! so that the sound is silenced and the picture put right.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The heights Auto steps through, the largest first.
pub const STEPS: [i64; 4] = [1080, 720, 540, 360];
/// This many waits within [`WINDOW`] are too many.
const WAITS: usize = 2;
const WINDOW: Duration = Duration::from_secs(60);
/// One wait this long is too long by itself.
const LONG: Duration = Duration::from_secs(6);
/// How long without a wait before a larger picture is tried, and how much longer each time that turned out too much.
const ROOM: Duration = Duration::from_secs(90);
const MOST_ROOM: Duration = Duration::from_secs(1800);
/// What a change of size costs itself: waits this soon after one say nothing of the link.
const SETTLES: Duration = Duration::from_secs(8);

/// How Auto is doing on one channel.
#[derive(Clone, Debug)]
pub struct Auto {
    at: usize,
    waits: VecDeque<Instant>,
    waiting: Option<Instant>,
    /// The last wait, step or start.
    since: Instant,
    changed: Instant,
    room: Duration,
    /// The last step was up: a wait now says that was too much.
    climbed: bool,
}

/// The choice string of a height, as the module reads it. The rate is what a picture of that size needs.
pub fn choice(height: i64) -> String {
    let rate = match height {
        ..=360 => 1000,
        ..=540 => 2000,
        ..=720 => 3000,
        _ => 6000,
    };
    format!("h{height}-b{rate}")
}

/// The height of a choice string: `None` for as large as the server makes.
pub fn height(choice: &str) -> Option<i64> {
    choice.split('-').find_map(|part| part.strip_prefix('h')?.parse().ok()).filter(|height| *height > 0)
}

impl Auto {
    /// Starts where this device settled the last time, or at the top.
    pub fn new(settled: Option<i64>, now: Instant) -> Self {
        let at = settled.and_then(|height| STEPS.iter().position(|step| *step <= height)).unwrap_or(0);
        Self {
            at,
            waits: VecDeque::new(),
            waiting: None,
            since: now,
            changed: now,
            room: ROOM,
            climbed: false,
        }
    }

    /// The height it is at. The top one asks for no limit, so that a picture that needs no converting isn't.
    pub fn height(&self) -> i64 {
        STEPS[self.at]
    }

    pub fn choice(&self) -> String {
        if self.at == 0 { String::new() } else { choice(self.height()) }
    }

    /// Looks at how the picture does. Gives the choice to change to, when there is one.
    pub fn look(&mut self, waiting: bool, now: Instant) -> Option<String> {
        if now.duration_since(self.changed) < SETTLES {
            self.waiting = None;
            return None;
        }
        match (waiting, self.waiting) {
            (true, None) => {
                self.waiting = Some(now);
                self.waits.push_back(now);
                self.since = now;
            }
            (true, Some(_)) => self.since = now,
            (false, Some(_)) => (self.waiting, self.since) = (None, now),
            (false, None) => {}
        }
        while self.waits.front().is_some_and(|wait| now.duration_since(*wait) > WINDOW) {
            self.waits.pop_front();
        }
        let long = self.waiting.is_some_and(|since| now.duration_since(since) >= LONG);
        if (long || self.waits.len() > WAITS) && self.at + 1 < STEPS.len() {
            if self.climbed {
                self.room = (self.room * 2).min(MOST_ROOM);
            }
            return Some(self.step(self.at + 1, false, now));
        }
        if self.at > 0 && self.waiting.is_none() && now.duration_since(self.since) >= self.room {
            return Some(self.step(self.at - 1, true, now));
        }
        None
    }

    fn step(&mut self, to: usize, up: bool, now: Instant) -> String {
        (self.at, self.climbed, self.changed, self.since) = (to, up, now, now);
        self.waits.clear();
        self.waiting = None;
        self.choice()
    }
}

/// How long the picture may stand still while the clock goes on.
const STILL: Duration = Duration::from_millis(2500);
/// How long the picture has to come back by itself before it is put right.
const MEND: Duration = Duration::from_secs(4);
/// How often it is put right before the channel is tuned to again.
const TRIES: u32 = 3;

/// What to do about a picture that stands still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Silence,
    /// Go to where it is, which makes the engine read the picture again.
    Seek,
    /// Tune to the channel again.
    Tune,
    Sound,
}

#[derive(Clone, Debug, Default)]
pub struct Still {
    shown: i64,
    position: f64,
    since: Option<Instant>,
    silenced: bool,
    mended: Option<Instant>,
    tries: u32,
}

impl Still {
    /// Looks at the pictures shown so far and where the clock is. `going`: it plays, has a picture and isn't waiting.
    pub fn look(&mut self, shown: i64, position: f64, going: bool, now: Instant) -> Option<Do> {
        let (moved, on) = (shown != self.shown, position > self.position + 0.05);
        (self.shown, self.position) = (shown, position);
        if moved || !going {
            self.since = None;
            self.mended = None;
            if moved && self.silenced {
                (self.silenced, self.tries) = (false, 0);
                return Some(Do::Sound);
            }
            return None;
        }
        if !on && self.since.is_none() {
            return None;
        }
        let since = *self.since.get_or_insert(now);
        if now.duration_since(since) < STILL {
            return None;
        }
        if !self.silenced {
            self.silenced = true;
            return Some(Do::Silence);
        }
        if self.mended.is_none_or(|last| now.duration_since(last) >= MEND) {
            self.mended = Some(now);
            self.tries += 1;
            return Some(if self.tries > TRIES { Do::Tune } else { Do::Seek });
        }
        None
    }

    pub fn silenced(&self) -> bool {
        self.silenced
    }
}
