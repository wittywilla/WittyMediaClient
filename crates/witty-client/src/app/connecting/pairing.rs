//! The code this device shows to be let in from another one: how long it still works, the PIN beside it and when that
//! changes, and what is said when it ran out, was refused, or the server can't be reached for a while.

use witty_client_api::types::Pairing;

use super::*;
use crate::api::Failed;
use crate::downloads::epoch_secs;
use crate::screens::pairing::{Left, left};

/// How often the server is asked whether somebody approved the code.
const ASK_EVERY: Duration = Duration::from_secs(3);
/// How long a code works, at most. Trusted instead of the server's `expiresAt` when this device's clock doesn't fit it.
const LASTS: Duration = Duration::from_secs(10 * 60);
/// How long a PIN is shown before the next.
const PIN_LASTS: u64 = 30;
/// A code the server doesn't know any more this close to its end ran out. Before that, somebody refused it.
const NEAR: Duration = Duration::from_secs(15);

const LET_IN: &str = "This device was signed in from another one";

/// Where the wait for an approval stands.
pub(in crate::app) enum Claimed {
    SignedIn(Box<Api>),
    /// Nobody has answered; the PIN to show now.
    Waiting(Option<String>),
}

/// Why nobody can approve the code any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ended {
    RanOut,
    Refused,
}

/// A code on the screen, waiting for someone to approve it.
pub(in crate::app) struct Code {
    api: Api,
    pairing: Pairing,
    /// `None` while the server is being asked.
    next_ask: Option<Instant>,
    /// When the code stops working.
    until: Instant,
    /// When the PIN on the screen was first seen, once one was seen to change.
    pin_since: Option<Instant>,
    /// The server didn't answer when it was asked last.
    lost: bool,
    ended: Option<Ended>,
    /// The time left and the PIN's seconds that are on the screen.
    shown: (Left, u64),
}

impl Code {
    fn new(api: Api, pairing: Pairing, now: Instant) -> Self {
        let lasts = epoch_secs(&pairing.expires_at)
            .map(|end| Duration::from_secs(end.saturating_sub(seconds_now())))
            .filter(|time| !time.is_zero() && *time <= LASTS)
            .unwrap_or(LASTS);
        let mut code = Self {
            api,
            pairing,
            next_ask: Some(now + ASK_EVERY),
            until: now + lasts,
            pin_since: None,
            lost: false,
            ended: None,
            shown: (Left::Over, 0),
        };
        code.shown = code.counts(now, seconds_now());
        code
    }

    /// How long the code still works, and the seconds the PIN does. `clock` is the time in seconds since
    /// 1970: the PIN changes with it, until the change has been seen here, which a wrong clock can't move.
    fn counts(&self, now: Instant, clock: u64) -> (Left, u64) {
        let gone = match self.pin_since {
            Some(since) => now.saturating_duration_since(since).as_secs() % PIN_LASTS,
            None => clock % PIN_LASTS,
        };
        (left(self.until, now), PIN_LASTS - gone)
    }

    /// The server's answer to whether somebody approved it: nobody has yet. Whether the screen shows something else now.
    fn waits(&mut self, pin: Option<String>, now: Instant) -> bool {
        self.next_ask = Some(now + ASK_EVERY);
        let mut other = std::mem::take(&mut self.lost);
        if self.pairing.pin != pin {
            if self.pairing.pin.is_some() {
                self.pin_since = Some(now);
            }
            self.pairing.pin = pin;
            other = true;
        }
        other
    }

    /// The server didn't say yes or not yet: the code is over, or the server is away and is asked again.
    fn failed(&mut self, status: i32, now: Instant) {
        self.next_ask = Some(now + ASK_EVERY);
        // Only a server that says it doesn't know the code has ended it. Anything else may pass.
        if status != 404 {
            self.lost = true;
            return;
        }
        self.next_ask = None;
        let near = self.until.saturating_duration_since(now) <= NEAR;
        self.ended = Some(if near { Ended::RanOut } else { Ended::Refused });
    }

    /// When something on the screen changes, or the server is asked again.
    pub(in crate::app) fn alarm(&self) -> Option<Instant> {
        if self.ended.is_some() {
            return None;
        }
        let tick = Instant::now() + Duration::from_secs(1);
        Some(self.next_ask.map_or(tick, |ask| ask.min(tick)))
    }
}

fn seconds_now() -> u64 {
    now() / 1000
}

impl Client {
    /// The server gave a code to show.
    pub(in crate::app) fn show_code(&mut self, api: Api, pairing: Pairing) {
        self.screen = Screen::Pair(Box::new(Code::new(api, pairing, Instant::now())));
    }

    /// Asks whether someone has approved the code yet, and counts the time that is left.
    pub(in crate::app) fn code_wake(&mut self, ask: &mut Ask) {
        let Screen::Pair(code) = &mut self.screen else { return };
        if code.ended.is_some() {
            return;
        }
        let now = Instant::now();
        if code.until <= now {
            (code.ended, code.next_ask) = (Some(Ended::RanOut), None);
            ask.announce(words(Ended::RanOut).0);
            return ask.refresh();
        }
        let counts = code.counts(now, seconds_now());
        if std::mem::replace(&mut code.shown, counts) != counts {
            ask.refresh();
        }
        if code.next_ask.is_none_or(|ask| now < ask) {
            return;
        }
        code.next_ask = None;
        let (mut api, pairing) = (code.api.clone(), code.pairing.clone());
        self.work.start(move || {
            let answer = api.claim(&pairing);
            let id = pairing.id;
            Done::Claimed(
                id,
                answer.map(
                    |(signed_in, pin)| {
                        if signed_in { Claimed::SignedIn(Box::new(api)) } else { Claimed::Waiting(pin) }
                    },
                ),
            )
        });
    }

    /// What the server said of the code. One that isn't on the screen any more says nothing here.
    pub(in crate::app) fn claimed(&mut self, id: &str, answer: Result<Claimed, Failed>, ask: &mut Ask) {
        let Screen::Pair(code) = &mut self.screen else { return };
        if code.pairing.id != id || code.ended.is_some() {
            return;
        }
        match answer {
            Ok(Claimed::SignedIn(api)) => {
                log::info!("Signed in with a code");
                self.signed_in(*api, true);
                self.signed_in_by(LET_IN, ask);
                ask.refresh();
            }
            Ok(Claimed::Waiting(pin)) => {
                if code.waits(pin, Instant::now()) {
                    ask.refresh();
                }
            }
            Err(failed) => {
                log::info!("The code wasn't answered for: {}", failed.words);
                let lost = code.lost;
                code.failed(failed.status, Instant::now());
                if let Some(ended) = code.ended {
                    ask.announce(words(ended).0);
                } else if !lost {
                    ask.announce(LOST);
                }
                ask.refresh();
            }
        }
    }

    /// Asks the same server for another code.
    pub(super) fn new_code(&mut self) {
        let Screen::Pair(code) = &self.screen else { return };
        let server = code.api.server().to_owned();
        self.reach(server, Next::Pair);
    }

    pub(in crate::app) fn pair_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let Screen::Pair(code) = &self.screen else { unreachable!("only the screen of a code comes here") };
        let server = code.api.server().to_owned();
        let link = scan::link(&server, &code.pairing.code);
        let host = host_of(&server);
        let print = self.connect.print_of(&code.api);
        let view = pairing_screen::Pair {
            code: &code.pairing.code,
            pin: code.pairing.pin.as_deref().map(|pin| (pin, code.shown.1)),
            link: &link,
            server: &host,
            fingerprint: print.as_deref(),
            left: if code.ended == Some(Ended::RanOut) { Left::Over } else { code.shown.0 },
            lost: code.lost.then_some(LOST),
            ended: code.ended.map(words),
        };
        let scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            pairing_screen::pair(viewport, theme, text, &view)
        });
        reaching::fits(viewport, before, scene)
    }
}

const LOST: &str = "Lost contact with the server. It is asked again by itself, and the code still counts.";

fn words(ended: Ended) -> (&'static str, &'static str) {
    match ended {
        Ended::RanOut => ("This code has run out", "A code works for ten minutes. Get a new one to go on."),
        Ended::Refused => (
            "This code was refused",
            "Somebody refused it, or the server was restarted and forgot it. If that wasn't you, ask whoever runs the server. A new code can be tried.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(pin: Option<&str>, now: Instant) -> Code {
        let pairing = Pairing {
            id: "id".into(),
            code: "ABC-DEF".into(),
            secret: Secret::new("made-up"),
            pin: pin.map(str::to_owned),
            pin_expires_at: None,
            expires_at: "2030-01-01T00:00:00Z".into(),
        };
        Code::new(Api::new("http://127.0.0.1:1".into()), pairing, now)
    }

    #[test]
    fn the_time_left_is_counted_and_a_seen_change_of_the_pin_counts_more_than_the_clock() {
        let start = Instant::now();
        let mut code = code(Some("111111"), start);
        assert_eq!(code.counts(start, 95), (Left::Minutes(10), 25));
        assert_eq!(code.counts(start + Duration::from_secs(61), 0), (Left::Minutes(9), 30));
        assert!(code.waits(Some("222222".into()), start + Duration::from_secs(9)));
        assert!(!code.waits(Some("222222".into()), start + Duration::from_secs(12)));
        assert_eq!(code.counts(start + Duration::from_secs(12), 95).1, 27);
    }

    #[test]
    fn only_the_server_ends_a_code_and_a_silent_one_is_asked_again() {
        let start = Instant::now();
        let mut silent = code(None, start);
        silent.failed(0, start);
        assert!(silent.lost && silent.ended.is_none() && silent.next_ask.is_some());
        silent.failed(503, start);
        assert_eq!(silent.ended, None);
        assert!(silent.waits(None, start) && !silent.lost, "it answers again");

        let mut refused = code(None, start);
        refused.failed(404, start + Duration::from_secs(30));
        assert_eq!((refused.ended, refused.alarm()), (Some(Ended::Refused), None));
        let mut late = code(None, start);
        late.failed(404, start + LASTS - Duration::from_secs(5));
        assert_eq!(late.ended, Some(Ended::RanOut));
    }
}
