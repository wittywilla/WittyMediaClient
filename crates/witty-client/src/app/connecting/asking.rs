//! A code typed on this device doesn't say which server made it. So every server this device knows, and every one found on
//! the network while it is typed, is asked whether it made it, which it has to prove. None of them is told the code. The
//! one that made it is then connected to like any other: its identity is checked, a new one is shown to be trusted, and
//! only then is the code used.

use super::over::LOOK_FOR;
use super::*;
use crate::connect::prove::Keys;

/// How long the caret in the boxes is there and gone, and how long after the last key it goes on blinking.
const BLINK: Duration = Duration::from_millis(530);
const BLINKS: Duration = Duration::from_secs(12);

/// A code that is being asked about.
pub(in crate::app) struct Asking {
    code: String,
    /// The servers it was asked of.
    asked: Vec<String>,
    /// How many of them haven't answered yet.
    flying: usize,
    heard: Heard,
}

/// What the servers that didn't make the code said, together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Heard {
    /// It isn't theirs.
    not_here: usize,
    /// They couldn't be asked.
    silent: usize,
    slow: bool,
    /// Said it made the code and couldn't prove it.
    liar: Option<String>,
    /// Isn't the server it was before, so nothing was asked of it.
    changed: Option<String>,
}

/// What one server said of a code.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum Said {
    Made,
    NotHere,
    Slow,
    Lies,
    Changed,
    Silent,
}

impl Heard {
    fn note(&mut self, server: &str, said: &Said) {
        match said {
            Said::Made => {}
            Said::NotHere => self.not_here += 1,
            Said::Slow => self.slow = true,
            Said::Lies => self.liar = Some(server.to_owned()),
            Said::Changed => self.changed = Some(server.to_owned()),
            Said::Silent => self.silent += 1,
        }
    }

    /// Why the code didn't work anywhere. What somebody should know of a server that isn't what it says comes first.
    fn words(&self) -> String {
        if let Some(server) = &self.liar {
            return format!(
                "{server} said it made this code and couldn't prove it, so nothing was given to it. Make a new code, and check that you know that server."
            );
        }
        if let Some(server) = &self.changed {
            return format!(
                "What answers at {server} isn't the server you used before, so it wasn't asked. Choose it from the list of servers to see what changed."
            );
        }
        if self.slow {
            return SLOW_DOWN.to_owned();
        }
        match (self.not_here, self.silent) {
            (0, _) => "None of the servers this device knows answered. Check that your server is on and on the same network, or type its address first.".to_owned(),
            (1, 0) => format!("That code doesn't work. {ASK_FOR_NEW}"),
            (here, 0) => format!("That code doesn't work at any of the {here} servers asked. {ASK_FOR_NEW}"),
            (_, silent) => {
                let others = if silent == 1 { "One server".to_owned() } else { format!("{silent} servers") };
                format!("That code doesn't work at the servers that answered. {others} didn't answer. {ASK_FOR_NEW}")
            }
        }
    }
}

/// What to do about a code no server knows. A server forgets its codes when it is restarted, and can't tell it from any other
/// code it doesn't know.
pub(super) const ASK_FOR_NEW: &str =
    "Check it, or ask for a new one: each works once, for ten minutes, and not after the server was restarted.";
pub(super) const SLOW_DOWN: &str = "Too many wrong codes. Wait a few minutes before trying again.";

/// Asks one server whether it made a code, once it has proved to be the one that is remembered under its name.
fn ask_one(server: &str, keys: &Keys, trusted: &Trusted) -> (String, Said) {
    let (api, seen) = Api::reach(server.to_owned());
    let at = api.server().to_owned();
    let Ok(seen) = seen else { return (at, Said::Silent) };
    let said = match api.challenge(&seen.id) {
        // It couldn't say who it is, so it isn't asked.
        Err(_) => Said::Silent,
        Ok(offered) => match trusted.check(&seen.id, &offered) {
            Verdict::Changed { .. } => Said::Changed,
            Verdict::Same | Verdict::New => said(api.made(keys, &seen.id)),
        },
    };
    (at, said)
}

fn said(answer: Result<(), Redeemed>) -> Said {
    match answer {
        Ok(()) => Said::Made,
        Err(Redeemed::Wrong) => Said::NotHere,
        Err(Redeemed::Slow) => Said::Slow,
        Err(Redeemed::Lies) => Said::Lies,
        Err(_) => Said::Silent,
    }
}

impl Asking {
    fn new(code: String) -> Self {
        Self { code, asked: Vec::new(), flying: 0, heard: Heard::default() }
    }

    /// The servers that weren't asked yet, which count as asked from now on.
    fn next(&mut self, servers: Vec<String>) -> Vec<String> {
        let new: Vec<String> = servers.into_iter().filter(|server| !self.asked.contains(server)).collect();
        self.asked.extend(new.iter().cloned());
        self.flying += new.len();
        new
    }
}

impl State {
    /// The boxes for a code were opened: servers are looked for from now on, and the caret starts.
    pub(super) fn boxes_opened(&mut self) {
        self.looking = Some(Instant::now());
        self.typed_at = Some(Instant::now());
    }

    /// Whether the caret is there now. It stands still for whoever asked for less motion, and some time after the last key.
    pub(super) fn caret(&self, still: bool) -> bool {
        let Some(since) = self.typed_at.map(|at| at.elapsed()).filter(|since| !still && *since < BLINKS) else {
            return true;
        };
        (since.as_millis() / BLINK.as_millis()).is_multiple_of(2)
    }

    /// When the caret comes or goes next.
    fn blinks(&self) -> Option<Instant> {
        let at = self.typed_at?;
        let since = at.elapsed();
        (since < BLINKS).then(|| at + BLINK * (u32::try_from(since.as_millis() / BLINK.as_millis()).unwrap_or(0) + 1))
    }
}

impl Client {
    /// Every server a code can be from: the address typed, those found on the network, and those used before.
    fn code_servers(&self) -> Vec<String> {
        let mut servers: Vec<String> = address::normalise(&self.address).ok().into_iter().collect();
        servers.extend(self.book.list().iter().map(|saved| self.address_of(saved)));
        servers.extend(self.found_servers().into_iter().map(|found| found.url));
        let mut once = std::collections::HashSet::new();
        servers.retain(|server| once.insert(server.clone()));
        servers
    }

    /// Starts asking the servers about the code in the boxes.
    pub(super) fn ask_everywhere(&mut self, code: String) {
        let Screen::Enter(entering) = &mut self.screen else { return };
        entering.busy = true;
        entering.problem = None;
        entering.asking = Some(Asking::new(code));
        self.go_on_asking();
    }

    /// Asks the servers that weren't asked yet. With none left, and none on its way or still being looked for, the code is from
    /// no server this device can find.
    pub(super) fn go_on_asking(&mut self) {
        let servers = self.code_servers();
        let looking = self.connect.search() == crate::screens::Search::Looking;
        let trusted = &self.connect.trusted;
        let Screen::Enter(entering) = &mut self.screen else { return };
        let Some(asking) = &mut entering.asking else { return };
        let new = asking.next(servers);
        if !new.is_empty() {
            let (code, trusted) = (asking.code.clone(), trusted.clone());
            let (sender, waker) = (self.work.sender(), self.waker.clone());
            std::thread::spawn(move || {
                let keys = Keys::of(&code);
                let tell = |server: String, said: Said| {
                    // The app may have closed meanwhile.
                    let _ = sender.send(Done::Connect(Box::new(Arrived::Asked { code: code.clone(), server, said })));
                    waker.wake();
                };
                // Each is asked by itself, so one that doesn't answer holds nobody up.
                std::thread::scope(|scope| {
                    for server in new {
                        let (keys, trusted, tell) = (keys.as_ref(), &trusted, &tell);
                        scope.spawn(move || match keys {
                            Some(keys) => {
                                let (at, said) = ask_one(&server, keys, trusted);
                                tell(at, said);
                            }
                            None => tell(server, Said::Silent),
                        });
                    }
                });
            });
            return;
        }
        if asking.flying > 0 || looking {
            return;
        }
        let words = if asking.asked.is_empty() {
            "No server was found to ask. Check that your server is on and on the same network as this device, or go back and type its address first.".to_owned()
        } else {
            self.connect.shook = Some(Instant::now());
            asking.heard.words()
        };
        entering.asking = None;
        entering.busy = false;
        entering.pad = Pad::default();
        entering.problem = Some(words);
    }

    /// What one server said of a code. The one that made it is connected to, and what the others say then is of no use.
    pub(super) fn code_heard(&mut self, code: &str, server: String, said: &Said) {
        let Screen::Enter(entering) = &mut self.screen else { return };
        let Some(asking) = entering.asking.as_mut().filter(|asking| asking.code == code) else { return };
        if *said == Said::Made {
            self.address.clone_from(&server);
            return self.reach(server, Next::Prove(code.to_owned()));
        }
        asking.flying = asking.flying.saturating_sub(1);
        asking.heard.note(&host_of(&server), said);
        self.go_on_asking();
    }

    /// The caret, and the end of looking for servers.
    pub(super) fn boxes_wake(&mut self, ask: &mut Ask) {
        let Screen::Enter(entering) = &self.screen else { return };
        if entering.asking.is_some() {
            self.go_on_asking();
            if matches!(&self.screen, Screen::Enter(entering) if entering.asking.is_none()) {
                ask.refresh();
            }
        }
        let shown = self.connect.caret(self.stands_still());
        if std::mem::replace(&mut self.connect.caret_shown, shown) != shown {
            ask.refresh();
        }
    }

    /// When these boxes are looked at again.
    pub(super) fn boxes_alarm(&self) -> Option<Instant> {
        let Screen::Enter(entering) = &self.screen else { return None };
        let over = self.connect.looking.map(|since| since + LOOK_FOR);
        // It is in the past once looking is over, and nothing waits for it then.
        let over = over.filter(|over| entering.asking.is_some() && *over > Instant::now());
        self.connect.blinks().into_iter().chain(over).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(said: &[Said]) -> Heard {
        let mut heard = Heard::default();
        for said in said {
            heard.note("den:9000", said);
        }
        heard
    }

    #[test]
    fn each_way_a_code_does_not_work_has_words_of_its_own() {
        assert!(heard(&[Said::NotHere]).words().starts_with("That code doesn't work. Check it"));
        assert!(heard(&[Said::NotHere, Said::NotHere]).words().contains("any of the 2 servers"));
        assert!(heard(&[Said::NotHere, Said::Silent]).words().contains("One server didn't answer"));
        assert!(heard(&[Said::Silent]).words().contains("answered"));
        assert_eq!(heard(&[Said::NotHere, Said::Slow]).words(), SLOW_DOWN);
        // A server that isn't what it says is told before anything else.
        assert!(heard(&[Said::Slow, Said::NotHere, Said::Lies]).words().contains("couldn't prove it"));
        assert!(heard(&[Said::NotHere, Said::Changed]).words().contains("isn't the server you used before"));
    }

    #[test]
    fn only_a_server_that_proved_it_made_the_code_did() {
        assert_eq!(said(Ok(())), Said::Made);
        assert_eq!(said(Err(Redeemed::Lies)), Said::Lies);
        for other in [Redeemed::Used, Redeemed::Said("words".into()), Redeemed::SignedIn] {
            assert_eq!(said(Err(other)), Said::Silent, "an answer that means nothing here isn't a yes");
        }
    }

    #[test]
    fn a_server_is_asked_once_however_often_it_is_heard() {
        let mut asking = Asking::new("K7MP2QRS4T".into());
        assert_eq!(asking.next(vec!["a".into(), "b".into()]).len(), 2);
        assert_eq!(asking.next(vec!["b".into(), "c".into()]), ["c"]);
        assert_eq!(asking.flying, 3);
    }
}
