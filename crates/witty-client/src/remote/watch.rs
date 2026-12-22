//! The other devices, followed on a thread of its own while something shows them.

use std::io::{BufRead, BufReader};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::Duration;

use witty_shell::Waker;

use super::rules::{Seen, seen};
use crate::api::{Api, Stream};
use crate::events::Lines;

const FIRST_PAUSE: Duration = Duration::from_millis(1_500);
const LAST_PAUSE: Duration = Duration::from_secs(15);

/// The stream, for as long as this is held.
pub struct Watch {
    heard: Receiver<Result<Seen, String>>,
    _stop: Sender<()>,
}

impl Watch {
    pub fn start(api: &Api, waker: &Waker) -> Self {
        let (tell, heard) = channel();
        let (stop, stopped) = channel();
        let (api, waker) = (api.clone(), waker.clone());
        std::thread::spawn(move || run(&api, &tell, &stopped, &waker));
        Self { heard, _stop: stop }
    }

    /// What the server said, or why it can't be heard.
    pub fn heard(&self) -> Option<Result<Seen, String>> {
        self.heard.try_recv().ok()
    }
}

fn run(api: &Api, tell: &Sender<Result<Seen, String>>, stopped: &Receiver<()>, waker: &Waker) {
    let mut pause = FIRST_PAUSE;
    let say = |what| {
        let there = tell.send(what).is_ok();
        waker.wake();
        there
    };
    loop {
        match api.remote_events() {
            Stream::SignedOut => return,
            Stream::Failed(error) => {
                log::debug!("The devices can't be followed: {error}");
                if !say(Err("The server can't say which devices there are. Trying again.".into())) {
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
                    if let Some(seen) = data.and_then(|data| seen(lines.event(), &data)) {
                        pause = FIRST_PAUSE;
                        if !say(Ok(seen)) {
                            return;
                        }
                    }
                }
            }
        }
        match stopped.recv_timeout(pause) {
            Err(RecvTimeoutError::Timeout) => pause = (pause * 2).min(LAST_PAUSE),
            _ => return,
        }
    }
}
