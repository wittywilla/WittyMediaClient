//! The server's live updates, on a thread of their own. It blocks on the socket, so while nothing changes it does nothing.

use std::io::{BufRead, BufReader};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use witty_client_api::types::{EventKind, ServerEvent};
use witty_shell::Waker;

use crate::api::{Api, Stream};

const FIRST_PAUSE: Duration = Duration::from_secs(1);
/// How many times in a row it doesn't answer before that is said: a moment without it is nothing to tell of.
const LOST_AFTER: u32 = 3;
const LAST_PAUSE: Duration = Duration::from_secs(30);

/// What the app is told. Only what changes something is sent, and wakes the window.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// Something a page shows may have changed.
    Changed,
    /// How far this person is in a title changed.
    Progress,
    /// The account or the server's settings changed, and with them maybe what a page shows.
    Rules,
    /// The server says the sign-in is over.
    SignedOut,
    /// Another screen of this sign-in changed the play queue, and the version it made.
    Queue(Option<i64>),
    /// A module was installed, removed, updated, or turned on or off.
    Module(String),
    /// A module's settings changed.
    ModuleSettings(String),
    /// This profile was invited to a watch party, or an invitation is over.
    Party,
    /// The notifications of this profile changed.
    Notices,
    /// A copy kept for offline was made or changed: the downloads waiting for it ask again.
    Offline,
    /// The server hasn't answered for some seconds.
    Lost,
    /// It answers again.
    Found,
}

/// The stream, for as long as this is held.
pub struct Events {
    heard: Receiver<Heard>,
    /// Dropping it stops the thread: at once if it's pausing, and when it next hears from the server if not.
    _stop: Sender<()>,
}

impl Events {
    pub fn start(api: Api, waker: &Waker) -> Self {
        let (tell, heard) = channel();
        let (stop, stopped) = channel();
        let waker = waker.clone();
        std::thread::spawn(move || run(&api, &tell, &stopped, &waker));
        Self { heard, _stop: stop }
    }

    pub fn heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }
}

/// Where a stream's lines are gathered into events.
#[derive(Default)]
pub(crate) struct Lines {
    id: Option<String>,
    data: String,
    naming: String,
    event: String,
}

impl Lines {
    /// The name of the event whose data was given last. Empty when it had none.
    pub(crate) fn event(&self) -> &str {
        &self.event
    }

    /// Takes one line. At the empty line that ends an event, gives its data.
    pub(crate) fn push(&mut self, line: &str, last: &mut Option<String>) -> Option<String> {
        if line.is_empty() {
            if let Some(id) = self.id.take() {
                *last = Some(id);
            }
            self.event = std::mem::take(&mut self.naming);
            let data = std::mem::take(&mut self.data);
            return (!data.is_empty()).then_some(data);
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "id" => self.id = Some(value.to_owned()),
            "event" => value.clone_into(&mut self.naming),
            "data" => {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(value);
            }
            // Comments, and what this doesn't use.
            _ => {}
        }
        None
    }
}

/// What an event means for the app, if anything.
fn meaning(data: &str) -> Option<Heard> {
    let event: ServerEvent =
        serde_json::from_str(data).map_err(|error| log::warn!("An event that can't be read: {error}")).ok()?;
    match event.kind {
        EventKind::Unknown if data.contains("\"syncplay\"") => Some(Heard::Party),
        EventKind::Notifications => Some(Heard::Notices),
        EventKind::Libraries => Some(Heard::Changed),
        EventKind::Progress => Some(Heard::Progress),
        EventKind::Resync | EventKind::Me | EventKind::Server => Some(Heard::Rules),
        EventKind::Queue => Some(Heard::Queue(event.id.and_then(|id| id.parse().ok()))),
        EventKind::Offline => Some(Heard::Offline),
        EventKind::Module => event.id.map(Heard::Module),
        EventKind::ModuleSettings => event.id.map(Heard::ModuleSettings),
        kind => {
            log::debug!("Nothing yet for the {} event", kind.as_str());
            None
        }
    }
}

fn run(api: &Api, tell: &Sender<Heard>, stopped: &Receiver<()>, waker: &Waker) {
    let mut last = None;
    let mut pause = FIRST_PAUSE;
    let mut failed = 0;
    loop {
        match api.events(last.as_deref()) {
            Stream::SignedOut => {
                let _ = tell.send(Heard::SignedOut);
                waker.wake();
                return;
            }
            Stream::Failed(error) => {
                log::debug!("No live updates: {error}");
                failed += 1;
                if failed == LOST_AFTER {
                    _ = tell.send(Heard::Lost);
                    waker.wake();
                }
            }
            Stream::Open(body) => {
                log::debug!("Live updates are on");
                if std::mem::take(&mut failed) >= LOST_AFTER {
                    _ = tell.send(Heard::Found);
                    waker.wake();
                }
                pause = FIRST_PAUSE;
                let mut lines = Lines::default();
                let mut line = String::new();
                let mut body = BufReader::new(body);
                // Ends when the server closes it, or is silent for too long.
                while body.read_line(&mut line).is_ok_and(|read| read > 0) {
                    let data = lines.push(line.trim_end_matches(['\r', '\n']), &mut last);
                    line.clear();
                    if matches!(stopped.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected)) {
                        return;
                    }
                    if let Some(heard) = data.as_deref().and_then(meaning) {
                        if tell.send(heard).is_err() {
                            return;
                        }
                        waker.wake();
                    }
                }
                log::debug!("The live updates stopped");
            }
        }
        match stopped.recv_timeout(pause) {
            Err(RecvTimeoutError::Timeout) => pause = (pause * 2).min(LAST_PAUSE),
            _ => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_modules_events_name_the_module() {
        let heard = |kind: &str| meaning(&format!(r#"{{"kind":"{kind}","id":"madeup"}}"#));
        assert_eq!(heard("module"), Some(Heard::Module("madeup".into())));
        assert_eq!(heard("moduleSettings"), Some(Heard::ModuleSettings("madeup".into())));
    }

    #[test]
    fn lines_make_events() {
        let mut lines = Lines::default();
        let mut last = None;
        let text = ": hello\n\nid: 7\ndata: {\"kind\":\ndata: \"me\"}\n\n";
        let got: Vec<_> = text.lines().filter_map(|line| lines.push(line, &mut last)).collect();
        assert_eq!(got, ["{\"kind\":\n\"me\"}"]);
        assert_eq!(last.as_deref(), Some("7"));
        assert_eq!(lines.event(), "");
        let named: Vec<_> =
            "event: hello\ndata: {}\n\n".lines().filter_map(|line| lines.push(line, &mut last)).collect();
        assert_eq!((named.as_slice(), lines.event()), (["{}".to_owned()].as_slice(), "hello"));
    }

    #[test]
    fn only_some_events_matter() {
        assert_eq!(meaning(r#"{"kind":"libraries","id":"x"}"#), Some(Heard::Changed));
        assert_eq!(meaning(r#"{"kind":"server"}"#), Some(Heard::Rules));
        assert_eq!(meaning(r#"{"kind":"queue","id":"12"}"#), Some(Heard::Queue(Some(12))));
        assert_eq!(meaning(r#"{"kind":"offline","id":"x"}"#), Some(Heard::Offline));
        assert_eq!(meaning(r#"{"kind":"tasks"}"#), None);
        assert_eq!(meaning(r#"{"kind":"from-the-future"}"#), None);
        assert_eq!(meaning("nonsense"), None);
    }
}
