//! This device, known to the server as one others can play on. One thread holds the channel that commands come down, and
//! blocks on it. Another says what the player does: when the app says it changed, and now and then so that the server
//! knows the device is still there. It works out the place by itself, so the window sleeps through all of it.

use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;
use witty_shell::Waker;

use super::rules::carried_on;
use super::wire::{Answer, Command, State, Status};
use crate::api::{Api, Stream};
use crate::events::Lines;

const FIRST_PAUSE: Duration = Duration::from_secs(2);
const LAST_PAUSE: Duration = Duration::from_secs(30);
/// How often it is said again when nothing changed.
const IDLE: Duration = Duration::from_secs(25);
const PLAYING: Duration = Duration::from_secs(10);
/// Changes this close together are said once.
const TOGETHER: Duration = Duration::from_millis(150);

enum Say {
    /// The channel is open, for the device of this id.
    Open(String),
    Shut,
    State(Box<State>),
    Answer(Answer),
}

/// The channel, for as long as this is held. Letting it go takes the device out of everyone's list.
pub struct Channel {
    heard: Receiver<Command>,
    say: Sender<Say>,
    id: Arc<Mutex<String>>,
    open: Arc<AtomicBool>,
    over: Arc<AtomicBool>,
    /// Dropping it ends the pause between tries.
    _stop: Sender<()>,
}

struct Listener {
    api: Api,
    kind: &'static str,
    say: Sender<Say>,
    tell: Sender<Command>,
    stopped: Receiver<()>,
    waker: Waker,
    id: Arc<Mutex<String>>,
    open: Arc<AtomicBool>,
}

impl Channel {
    /// `kind` is what this device is: `tv`, `phone`, `tablet` or `desktop`.
    pub fn start(api: &Api, kind: &'static str, state: State, waker: &Waker) -> Self {
        let (tell, heard) = channel();
        let (say, said) = channel();
        let (stop, stopped) = channel();
        let (id, open, over) = <(Arc<Mutex<String>>, Arc<AtomicBool>, Arc<AtomicBool>)>::default();
        // Its last words may come after the person left. Being refused then says nothing about who is here now.
        let api = api.apart();
        let reporter = api.clone();
        std::thread::spawn(move || report(&reporter, &said, state));
        let listener = Listener {
            api,
            kind,
            say: say.clone(),
            tell,
            stopped,
            waker: waker.clone(),
            id: id.clone(),
            open: open.clone(),
        };
        let done = over.clone();
        std::thread::spawn(move || {
            listener.run();
            done.store(true, Ordering::Relaxed);
        });
        Self { heard, say, id, open, over, _stop: stop }
    }

    pub fn heard(&self) -> Option<Command> {
        self.heard.try_recv().ok()
    }

    pub fn tell(&self, state: State) {
        let _ = self.say.send(Say::State(Box::new(state)));
    }

    pub fn answer(&self, id: String, result: Result<(), String>) {
        // One that came without an id wants no answer.
        if !id.is_empty() {
            let _ = self.say.send(Say::Answer(Answer { id, ok: result.is_ok(), error: result.err() }));
        }
    }

    /// The id commands reach this device by, while they do.
    pub fn id(&self) -> Option<String> {
        let id = self.id.lock().unwrap_or_else(PoisonError::into_inner).clone();
        (self.open.load(Ordering::Relaxed) && !id.is_empty()).then_some(id)
    }

    /// The server ended it for good: remote control was turned off, or the sign-in is over.
    pub fn over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        // The listener holds the other sender, so the reporter is told rather than left to notice.
        let _ = self.say.send(Say::Open(String::new()));
    }
}

impl Listener {
    fn run(&self) {
        let mut pause = FIRST_PAUSE;
        loop {
            let before = self.id.lock().unwrap_or_else(PoisonError::into_inner).clone();
            match self.api.announce(self.kind, &before) {
                Ok(device) => {
                    self.id.lock().unwrap_or_else(PoisonError::into_inner).clone_from(&device.device_id);
                    match self.api.remote_channel(&device.device_id) {
                        Stream::SignedOut => return,
                        Stream::Failed(error) => log::debug!("No remote control: {error}"),
                        Stream::Open(body) => {
                            let ended = self.listen(BufReader::new(body), &device.device_id, &mut pause);
                            self.open.store(false, Ordering::Relaxed);
                            let _ = self.say.send(Say::Shut);
                            if ended {
                                return;
                            }
                        }
                    }
                }
                // Not signed in, turned off, or a server that has none.
                Err(failed) if matches!(failed.status, 401 | 403 | 404) => return,
                Err(failed) => log::debug!("This device can't be steered yet: {}", failed.words),
            }
            match self.stopped.recv_timeout(pause) {
                Err(RecvTimeoutError::Timeout) => pause = (pause * 2).min(LAST_PAUSE),
                _ => return,
            }
        }
    }

    /// Hears commands until the channel ends. `true` when it isn't to be opened again.
    fn listen(&self, mut body: impl BufRead, id: &str, pause: &mut Duration) -> bool {
        let (mut lines, mut line) = (Lines::default(), String::new());
        while body.read_line(&mut line).is_ok_and(|read| read > 0) {
            let data = lines.push(line.trim_end_matches(['\r', '\n']), &mut None);
            line.clear();
            if matches!(self.stopped.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected)) {
                return true;
            }
            let Some(data) = data else { continue };
            match lines.event() {
                "hello" => {
                    *pause = FIRST_PAUSE;
                    self.open.store(true, Ordering::Relaxed);
                    let _ = self.say.send(Say::Open(id.to_owned()));
                    self.waker.wake();
                }
                "command" => match serde_json::from_str(&data) {
                    Ok(command) => {
                        if self.tell.send(command).is_err() {
                            return true;
                        }
                        self.waker.wake();
                    }
                    Err(error) => log::warn!("A command that can't be read: {error}"),
                },
                "bye" => return is_final(&data),
                _ => {}
            }
        }
        false
    }
}

/// Whether the reason a channel ended with is one that trying again won't change.
fn is_final(data: &str) -> bool {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Bye {
        reason: String,
    }
    let bye: Bye = serde_json::from_str(data).unwrap_or_default();
    matches!(bye.reason.as_str(), "signed-out" | "disabled")
}

/// What is said now, of a state that was so a while ago.
fn as_of_now(state: &State, since: Instant) -> State {
    let place = state.position_sec.map(|_| carried_on(state, since.elapsed().as_secs_f64()));
    State { position_sec: place, ..state.clone() }
}

fn report(api: &Api, said: &Receiver<Say>, mut state: State) {
    let (mut id, mut open, mut since) = (String::new(), false, Instant::now());
    let mut due = Instant::now();
    loop {
        let heard = if open {
            said.recv_timeout(due.saturating_duration_since(Instant::now()))
        } else {
            said.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match heard {
            Ok(Say::Open(new)) if !new.is_empty() => {
                (id, open, due) = (new, true, Instant::now());
            }
            Ok(Say::Shut) => open = false,
            Ok(Say::State(new)) => {
                (state, since) = (*new, Instant::now());
                due = due.min(since + TOGETHER);
            }
            Ok(Say::Answer(answer)) => {
                if let Err(failed) = api.answer_remote(&id, &answer) {
                    log::debug!("A command's answer wasn't taken: {}", failed.words);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Err(failed) = api.report_remote(&id, &as_of_now(&state, since)) {
                    log::debug!("What plays here wasn't taken: {}", failed.words);
                }
                due = Instant::now() + if state.status == Status::Playing { PLAYING } else { IDLE };
            }
            Ok(Say::Open(_)) | Err(RecvTimeoutError::Disconnected) => {
                if !id.is_empty() && api.forget_remote(&id).is_err() {
                    log::debug!("The server wasn't told that this device is gone");
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_that_was_ended_on_purpose_stays_shut() {
        assert!(is_final(r#"{"reason":"disabled"}"#) && is_final(r#"{"reason":"signed-out"}"#));
        assert!(!is_final(r#"{"reason":"replaced"}"#) && !is_final("nonsense"));
    }

    #[test]
    fn what_is_said_later_is_where_it_is_by_then() {
        let ago = Instant::now().checked_sub(Duration::from_secs(4)).unwrap();
        let state = State { status: Status::Playing, position_sec: Some(10.0), ..State::default() };
        assert!((as_of_now(&state, ago).position_sec.unwrap() - 14.0).abs() < 0.5);
        assert_eq!(as_of_now(&State::default(), ago), State::default());
    }
}
