//! Errors sent to the server this device is signed in to, when the person agreed to that: what went wrong in the app, a
//! crash from the last run, or the last lines of the log when they ask for it.
//!
//! What is sent has its secrets taken out first. It goes to the one server the device is signed in to, and to no other. It
//! never makes anything worse: a report that can't be sent is dropped, repeats are grouped, the queue is short and drops what
//! comes when it is full, and no more than a few go in a minute. The thread that sends sleeps until there is something to
//! send, so an app with nothing to say costs nothing.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::redact::clean;
use super::{iso, now_ms};
use crate::api::Api;

/// The most waiting to be sent. What comes when it is full is dropped.
pub const QUEUE: usize = 50;
/// The most that are taken in a minute.
pub const PER_MINUTE: u32 = 20;
/// What the server takes in one report.
pub const BATCH: usize = 25;
/// A moment to let a burst of the same thing group together before it is sent.
const SOON: Duration = Duration::from_millis(800);
/// How long to wait when the server says it has had enough.
const BACK_OFF: Duration = Duration::from_secs(60);
/// The server keeps this much of each.
const MESSAGE: usize = 1000;
/// The most the server takes of one report, in bytes.
const REPORT_BYTES: usize = 64 * 1024;
const STACK: usize = 4000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub level: &'static str,
    pub kind: &'static str,
    pub message: String,
    pub stack: String,
    pub count: u32,
    pub when_ms: u64,
}

impl Event {
    fn json(&self) -> Value {
        json!({
            "level": self.level, "kind": self.kind, "message": self.message, "stack": self.stack,
            "count": self.count, "time": iso(self.when_ms),
        })
    }
}

#[derive(Default)]
struct Inner {
    /// Whether the person agreed.
    on: bool,
    /// The server to send to, and the sign-in to send with.
    api: Option<Api>,
    queue: VecDeque<Event>,
    due: Option<Instant>,
    quiet_until: Option<Instant>,
    minute: Option<(Instant, u32)>,
    dropped: u32,
    thread: bool,
    /// What the last send came to, for a test and for the screen.
    sent: u32,
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| Shared { inner: Mutex::new(Inner::default()), wake: Condvar::new() })
}

fn lock() -> MutexGuard<'static, Inner> {
    shared().inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether the person agreed that errors may be sent.
pub fn set_agreed(agreed: bool) {
    let mut inner = lock();
    inner.on = agreed;
    if !agreed {
        inner.queue.clear();
        inner.due = None;
    }
}

/// The server this device is signed in to, or none after signing out: what waits is let go of, for it was for that account.
pub fn set_server(api: Option<Api>) {
    let mut inner = lock();
    inner.api = api;
    if inner.api.is_none() {
        inner.queue.clear();
        inner.due = None;
    }
}

/// Whether anything would be sent now: the person agreed and there is a server.
pub fn ready() -> bool {
    let inner = lock();
    inner.on && inner.api.is_some()
}

/// An error the app logged.
pub fn note_error(target: &str, message: &str) {
    send(Event {
        level: "error",
        kind: "app",
        message: clean(&format!("{target}: {message}"), MESSAGE),
        stack: String::new(),
        count: 1,
        when_ms: now_ms(),
    });
}

/// Something that happened that the person asked to send, or a crash found at the start: always `crash` or `log`.
pub fn send_text(kind: &'static str, level: &'static str, message: &str, stack: &str) -> bool {
    if !ready() {
        return false;
    }
    send(Event {
        level,
        kind,
        message: clean(message, MESSAGE),
        stack: clean(stack, STACK),
        count: 1,
        when_ms: now_ms(),
    });
    true
}

fn send(event: Event) {
    let mut inner = lock();
    if !inner.on || inner.api.is_none() {
        return;
    }
    let now = Instant::now();
    let window = match inner.minute {
        Some((since, count)) if now.duration_since(since) < Duration::from_secs(60) => (since, count),
        _ => (now, 0),
    };
    if window.1 >= PER_MINUTE {
        inner.minute = Some(window);
        inner.dropped += 1;
        return;
    }
    // The same thing again is one with a count.
    if let Some(last) = inner.queue.back_mut()
        && last.kind == event.kind
        && last.message == event.message
        && last.stack == event.stack
    {
        last.count += 1;
        inner.minute = Some((window.0, window.1 + 1));
        return;
    }
    if inner.queue.len() >= QUEUE {
        inner.dropped += 1;
        return;
    }
    inner.minute = Some((window.0, window.1 + 1));
    inner.queue.push_back(event);
    inner.due.get_or_insert(now + SOON);
    if !inner.thread {
        inner.thread = true;
        std::thread::spawn(sender);
    }
    shared().wake.notify_one();
}

/// Sends what waits, whenever it is due, and sleeps otherwise.
fn sender() {
    let shared = shared();
    let mut inner = lock();
    loop {
        let Some(due) = inner.due else {
            inner = shared.wake.wait(inner).unwrap_or_else(|poisoned| poisoned.into_inner());
            continue;
        };
        let now = Instant::now();
        let ready_at = inner.quiet_until.map_or(due, |quiet| quiet.max(due));
        if now < ready_at {
            inner = shared.wake.wait_timeout(inner, ready_at - now).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
            continue;
        }
        let Some(api) = inner.api.clone().filter(|_| inner.on) else {
            inner.queue.clear();
            inner.due = None;
            continue;
        };
        // As many as the server takes in one report: at most BATCH, and under its size limit with what goes around them.
        let mut size = 1024;
        let take = inner
            .queue
            .iter()
            .take(BATCH)
            .take_while(|event| {
                size += event.json().to_string().len() + 1;
                size <= REPORT_BYTES
            })
            .count()
            .max(1);
        let batch: Vec<Event> = inner.queue.drain(..take).collect();
        inner.due = (!inner.queue.is_empty()).then_some(now);
        drop(inner);
        let answer = deliver(&api, &batch);
        inner = lock();
        match answer {
            Ok((status, _)) if (200..300).contains(&status) => inner.sent += u32::try_from(batch.len()).unwrap_or(0),
            Ok((429, wait)) => {
                // Told to wait: they stay, in front of what came since.
                for event in batch.into_iter().rev() {
                    inner.queue.push_front(event);
                }
                inner.quiet_until = Some(Instant::now() + wait.unwrap_or(BACK_OFF));
                inner.due.get_or_insert(Instant::now());
            }
            Ok((401, _)) => {
                // The sign-in is over: nothing more is sent until there is a new one.
                inner.api = None;
                inner.queue.clear();
                inner.due = None;
            }
            Ok((status, _)) => {
                inner.dropped += u32::try_from(batch.len()).unwrap_or(0);
                log::warn!("Reports to the server were dropped: it answered {status}");
            }
            Err(error) => {
                inner.dropped += u32::try_from(batch.len()).unwrap_or(0);
                log::warn!("Reports to the server were dropped: {error}");
            }
        }
    }
}

/// `POST /api/v2/logs/client` (reportClientErrors): the status, and how long the server asked to wait when it said so.
fn deliver(api: &Api, batch: &[Event]) -> Result<(u16, Option<Duration>), String> {
    let body = json!({
        "app": concat!("WittyMediaClient/", env!("CARGO_PKG_VERSION")),
        "version": env!("CARGO_PKG_VERSION"),
        "device": crate::device::name(),
        "events": batch.iter().map(Event::json).collect::<Vec<_>>(),
    });
    api.post_client_log(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_taken_until_the_person_agreed_and_there_is_a_server() {
        // This test and the others share the one queue: they only look at what they put there.
        set_agreed(false);
        note_error("t", "no one agreed");
        assert!(!ready());
        assert!(!send_text("crash", "error", "no server", ""));
    }
}
