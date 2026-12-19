//! How long to wait before asking a server again that did not answer: a little at first, since it may only be starting,
//! and more each time, so a server that is gone for the night isn't asked every few seconds. The moment is a due time the
//! app's alarm is set for; nothing polls.

use std::time::{Duration, Instant};

/// The waits, in seconds, before the first retry and each after. The last one repeats.
const WAITS: [u64; 7] = [3, 6, 12, 25, 50, 100, 300];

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

    /// How many times in a row it has failed.
    pub fn failures(&self) -> u32 {
        self.failures
    }

    fn wait(failures: u32) -> Duration {
        let at = usize::try_from(failures).unwrap_or(usize::MAX).min(WAITS.len() - 1);
        Duration::from_secs(WAITS[at])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_waits_longer_up_to_five_minutes_and_an_answer_starts_over() {
        let mut backoff = Backoff::default();
        let waits: Vec<u64> = (0..9).map(|_| backoff.failed().as_secs()).collect();
        assert_eq!(waits, [3, 6, 12, 25, 50, 100, 300, 300, 300]);
        assert_eq!(backoff.failures(), 9);
        backoff.reset();
        assert_eq!(backoff.failed().as_secs(), 3);
    }

    #[test]
    fn the_next_moment_is_a_due_time_from_now() {
        let now = Instant::now();
        let mut backoff = Backoff::default();
        assert_eq!(backoff.next(now), now + Duration::from_secs(3));
        assert_eq!(backoff.next(now), now + Duration::from_secs(6));
    }
}
