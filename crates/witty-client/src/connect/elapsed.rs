//! How long connecting has taken, for the person who waits. The screen changes once a second and at no other time: the
//! next change is a due time for the app's alarm, and nothing polls.

use std::time::{Duration, Instant};

/// After this many seconds the screen says that it is taking longer than usual. A server at home answers within one.
pub const SLOW: u64 = 10;

/// Counts whole seconds from when connecting started.
#[derive(Clone, Copy, Debug)]
pub struct Elapsed {
    since: Instant,
    shown: u64,
}

impl Elapsed {
    pub fn new(now: Instant) -> Self {
        Self { since: now, shown: 0 }
    }

    /// When connecting started.
    pub fn since(&self) -> Instant {
        self.since
    }

    /// Whether the seconds on the screen are other ones now.
    pub fn tick(&mut self, now: Instant) -> bool {
        let seconds = now.saturating_duration_since(self.since).as_secs();
        std::mem::replace(&mut self.shown, seconds) != seconds
    }

    /// When the seconds change next.
    pub fn due(&self) -> Instant {
        self.since + Duration::from_secs(self.shown + 1)
    }

    pub fn slow(&self) -> bool {
        self.shown >= SLOW
    }

    /// The time as a clock shows it.
    pub fn words(&self) -> String {
        format!("{}:{:02}", self.shown / 60, self.shown % 60)
    }

    /// The time as it is said.
    pub fn spoken(&self) -> String {
        let count = |n: u64, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
        match (self.shown / 60, self.shown % 60) {
            (0, seconds) => count(seconds, "second"),
            (minutes, 0) => count(minutes, "minute"),
            (minutes, seconds) => format!("{} {}", count(minutes, "minute"), count(seconds, "second")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_changes_once_a_second_and_says_when_it_will_next() {
        let start = Instant::now();
        let mut elapsed = Elapsed::new(start);
        assert_eq!(elapsed.due(), start + Duration::from_secs(1));
        assert!(!elapsed.tick(start + Duration::from_millis(999)), "nothing to draw yet");
        assert!(elapsed.tick(start + Duration::from_millis(1000)));
        assert!(!elapsed.tick(start + Duration::from_millis(1500)));
        assert_eq!(elapsed.due(), start + Duration::from_secs(2));
        // Woken late, it is right at once.
        assert!(elapsed.tick(start + Duration::from_millis(75_300)));
        assert_eq!((elapsed.words().as_str(), elapsed.due()), ("1:15", start + Duration::from_secs(76)));
        assert_eq!(elapsed.spoken(), "1 minute 15 seconds");
    }

    #[test]
    fn it_is_slow_after_the_usual_time() {
        let start = Instant::now();
        let mut elapsed = Elapsed::new(start);
        elapsed.tick(start + Duration::from_secs(SLOW - 1));
        assert!(!elapsed.slow());
        elapsed.tick(start + Duration::from_secs(SLOW));
        assert!(elapsed.slow());
    }
}
