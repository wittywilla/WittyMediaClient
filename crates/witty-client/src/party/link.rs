//! This device's seat in a watch party. One thread holds the room's stream and blocks on it. Another says how the
//! player does, and pings so that both sides know how far apart their clocks are.

use std::io::{BufRead, BufReader};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use witty_shell::Waker;

use super::sync::Clock;
use super::wire::{Closed, Room};
use crate::api::{Api, Stream};
use crate::events::Lines;

const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LAST_PAUSE: Duration = Duration::from_secs(15);
/// The first pings come this close together, so that a party starts in step.
const QUICK: Duration = Duration::from_millis(200);
const QUICK_PINGS: u32 = 5;

/// This device's clock, in milliseconds. It only ever goes forward.
pub fn clock_ms() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64() * 1000.0
}

/// What a room says of itself.
#[derive(Debug, PartialEq)]
pub enum Heard {
    Room(Box<Room>),
    /// The stream broke, and is being opened again. The seat is kept for a while.
    Lost,
    /// The seat or the room is gone, and why.
    Closed(String),
}

/// The seat, for as long as this is held. Letting it go only stops listening: leaving is a call of its own.
pub struct Link {
    heard: Receiver<Heard>,
    /// How the player does, and the room's change it caught up with.
    say: Sender<(bool, i64)>,
    clock: Arc<Mutex<Clock>>,
    _stop: Sender<()>,
}

impl Link {
    pub fn start(api: &Api, room: &str, seat: &str, every: Duration, waker: &Waker) -> Self {
        let (tell, heard) = channel();
        let (say, said) = channel();
        let (stop, stopped) = channel();
        let clock = Arc::<Mutex<Clock>>::default();
        let at = (room.to_owned(), seat.to_owned());
        let (listener, waker, place) = (api.clone(), waker.clone(), at.clone());
        std::thread::spawn(move || listen(&listener, &place, &tell, &stopped, &waker));
        let (api, shared) = (api.clone(), clock.clone());
        std::thread::spawn(move || report(&api, &at, &said, &shared, every));
        Self { heard, say, clock, _stop: stop }
    }

    pub fn heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }

    pub fn says(&self, ready: bool, rev: i64) {
        let _ = self.say.send((ready, rev));
    }

    /// The device may have slept, and its clock with it: what was worked out of the server's is no use any more.
    pub fn woke(&self) {
        self.clock.lock().unwrap_or_else(PoisonError::into_inner).forget();
    }

    /// The server's clock now, in milliseconds, as far as this device can tell.
    pub fn server_ms(&self) -> f64 {
        self.clock.lock().unwrap_or_else(PoisonError::into_inner).server(clock_ms())
    }
}

fn listen(api: &Api, (room, seat): &(String, String), tell: &Sender<Heard>, stopped: &Receiver<()>, waker: &Waker) {
    let mut pause = FIRST_PAUSE;
    let say = |what| {
        let there = tell.send(what).is_ok();
        waker.wake();
        there
    };
    loop {
        match api.party_events(room, seat) {
            Stream::SignedOut => return,
            Stream::Failed(error) => {
                log::debug!("The watch party can't be followed: {error}");
                // The room or the seat is gone for good. Anything else may pass.
                if error.starts_with("404") || error.starts_with("403") {
                    let reason = if error.starts_with("404") { "ended" } else { "not-allowed" };
                    say(Heard::Closed(reason.into()));
                    return;
                }
            }
            Stream::Open(body) => {
                let (mut body, mut lines, mut line) = (BufReader::new(body), Lines::default(), String::new());
                while body.read_line(&mut line).is_ok_and(|read| read > 0) {
                    let data = lines.push(line.trim_end_matches(['\r', '\n']), &mut None);
                    line.clear();
                    if matches!(stopped.try_recv(), Err(TryRecvError::Disconnected)) {
                        return;
                    }
                    let Some(heard) = data.and_then(|data| read(lines.event(), &data)) else { continue };
                    pause = FIRST_PAUSE;
                    let closed = matches!(heard, Heard::Closed(_));
                    if !say(heard) || closed {
                        return;
                    }
                }
            }
        }
        if !say(Heard::Lost) {
            return;
        }
        match stopped.recv_timeout(pause) {
            Err(RecvTimeoutError::Timeout) => pause = (pause * 2).min(LAST_PAUSE),
            _ => return,
        }
    }
}

fn read(event: &str, data: &str) -> Option<Heard> {
    let unread = |error: serde_json::Error| log::warn!("A watch party's {event} that can't be read: {error}");
    match event {
        "room" => serde_json::from_str(data).map_err(unread).ok().map(Heard::Room),
        "closed" => Some(Heard::Closed(serde_json::from_str::<Closed>(data).unwrap_or_default().reason)),
        _ => None,
    }
}

/// Reports go out at once, and pings when they are due.
fn report(
    api: &Api,
    (room, seat): &(String, String),
    said: &Receiver<(bool, i64)>,
    clock: &Mutex<Clock>,
    every: Duration,
) {
    let (mut pings, mut due) = (0, Instant::now());
    loop {
        match said.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok((ready, rev)) => {
                // Only how it does now matters.
                let (ready, rev) = said.try_iter().last().unwrap_or((ready, rev));
                if let Err(failed) = api.report_party((room, seat), ready, rev) {
                    log::debug!("The watch party wasn't told how this player does: {}", failed.words);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let trip = clock.lock().unwrap_or_else(PoisonError::into_inner).trip();
                match api.ping_party((room, seat), clock_ms(), trip) {
                    Ok(pong) => clock.lock().unwrap_or_else(PoisonError::into_inner).heard(pong, clock_ms()),
                    Err(failed) => log::debug!("A watch party's ping: {}", failed.words),
                }
                pings += 1;
                due = Instant::now() + if pings < QUICK_PINGS { QUICK } else { every };
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_and_its_end_are_read_and_the_rest_is_left() {
        let room = r#"{"id":"r","code":"ABC234","name":"Film night","policy":"host","waitForAll":true,"hostId":"m1",
            "you":"m2","canControl":false,"blocked":false,"timeUp":false,"queue":["7",""],
            "members":[{"id":"m1","userId":"1","name":"Ada","host":true,"state":"time-up","rttMs":4}],
            "state":{"rev":3,"seq":2,"itemId":"7","index":0,"positionSec":1.5,"atMs":99,"paused":false,"waiting":true,
            "rate":1.0},"serverTimeMs":5,"leadMs":200}"#;
        let Some(Heard::Room(room)) = read("room", room) else { panic!("no room") };
        assert_eq!((room.state.rev, room.state.item_id.as_deref(), room.hosting()), (3, Some("7"), false));
        assert_eq!(room.members[0].state, super::super::wire::Doing::TimeUp);
        assert_eq!(read("closed", r#"{"reason":"removed"}"#), Some(Heard::Closed("removed".into())));
        assert_eq!(read("room", "nonsense"), None);
        assert_eq!(read("other", "{}"), None);
    }
}
