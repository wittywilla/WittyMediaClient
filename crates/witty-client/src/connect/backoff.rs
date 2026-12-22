//! How long to wait before asking a server again that did not answer: a little for the first minute, since it may only be
//! starting, longer after that, and once a minute when it has been gone for ten. The moment is a due time the app's alarm
//! is set for; nothing polls.

use std::time::{Duration, Instant};

/// Up to how many failures each wait lasts, and the wait after all of them.
const WAITS: [(u32, Duration); 2] = [(12, Duration::from_secs(5)), (48, Duration::from_secs(15))];
const LAST: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, Default)]
pub struct Backoff {
    failures: u32,
}

impl Backoff {
    /// How long to wait after this failure, which counts as one more.
    pub fn failed(&mut self) -> Duration {
        let wait = Self::wait(self.failures);
        self.failures = self.failures.saturating_add(1);
        wait
    }

    /// The moment to ask again after this failure.
    pub fn next(&mut self, now: Instant) -> Instant {
        now + self.failed()
    }

    /// The server answered: the next failure starts from the short wait again.
    pub fn reset(&mut self) {
        self.failures = 0;
    }

    fn wait(failures: u32) -> Duration {
        WAITS.into_iter().find(|(most, _)| failures < *most).map_or(LAST, |(_, wait)| wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_every_five_seconds_for_a_minute_then_every_fifteen_and_an_answer_starts_over() {
        let mut backoff = Backoff::default();
        let waits: Vec<u64> = (0..50).map(|_| backoff.failed().as_secs()).collect();
        assert_eq!(waits[..12], [5; 12]);
        assert_eq!(waits[12..48], [15; 36]);
        assert_eq!(waits[48..], [60, 60]);
        backoff.reset();
        assert_eq!(backoff.failed().as_secs(), 5);
    }

    #[test]
    fn the_next_moment_is_a_due_time_from_now() {
        let now = Instant::now();
        let mut backoff = Backoff::default();
        assert_eq!(backoff.next(now), now + Duration::from_secs(3));
        assert_eq!(backoff.next(now), now + Duration::from_secs(6));
    }
}
