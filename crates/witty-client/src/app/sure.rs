//! The password asked for again: for a command the server only runs for somebody who has just typed it, and for a route
//! that a module's view calls. What is typed is in the dialog alone. It goes with one request, on the connection the app
//! has with that server, and is gone from here the moment it is sent; closing the dialog drops it too.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use super::*;
use crate::given::{Given, Way, Wrong};
use crate::modview;
use crate::ops::Why;
use crate::screens::sure::{SURE_CANCEL, SURE_CODE, SURE_GO, SURE_PASSWORD};

/// What the dialog is for.
enum Goal {
    Command(Box<Pending>, Way),
    /// A module's view waits, on a thread of its own, for what is typed.
    View(Sender<Given>),
}

/// The dialog, and what it is over.
pub(super) struct Sure {
    turn: u64,
    title: String,
    words: String,
    password: String,
    /// The code of an authenticator app, once the server said that it wants one too.
    code: Option<String>,
    problem: Option<String>,
    busy: bool,
    goal: Goal,
    under: Screen,
}

/// What came of a command that was sent with a password.
pub(super) enum Came {
    /// The password wasn't confirmed, so the command wasn't sent.
    Unconfirmed(Why),
    Answer(Result<Box<Answer>, Refused>),
}

/// The turn of what a page's own question took the password for.
pub(super) const BY_PAGE: u64 = 0;

/// A number no other dialog has.
pub(crate) fn turn() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Client {
    fn sure(&mut self, turn: u64) -> Option<&mut Sure> {
        match &mut self.screen {
            Screen::Sure(sure) if sure.turn == turn => Some(sure),
            _ => None,
        }
    }

    fn open_sure(&mut self, turn: u64, (title, words): (String, &str), wrong: Option<Wrong>, goal: Goal) {
        self.connect.hide_secret();
        let under = std::mem::replace(&mut self.screen, Screen::Loading);
        self.screen = Screen::Sure(Box::new(Sure {
            turn,
            title,
            words: words.to_owned(),
            password: String::new(),
            code: wrong.as_ref().filter(|wrong| wrong.code).map(|_| String::new()),
            problem: wrong.map(|wrong| wrong.words),
            busy: false,
            goal,
            under,
        }));
    }

    fn ask_for_command(&mut self, pending: Pending, way: Way, wrong: Option<Wrong>, ask: &mut Ask) {
        // One at a time: what the other was for isn't lost sight of.
        if matches!(self.screen, Screen::Sure(_)) {
            self.page_answered(&pending, false);
            return self.say("That wasn't done: it needs your password too. Try it again.", true, ask);
        }
        let words = match way {
            Way::Beside => "Only you should be able to do this, so it takes your password again.",
            Way::Session => {
                "Only you should be able to do this, so it takes your password again. You won't be asked again for ten \
                 minutes on this device."
            }
        };
        self.open_sure(turn(), ("Confirm it's you".into(), words), wrong, Goal::Command(Box::new(pending), way));
        ask.refresh();
    }

    /// A command that was sent without a password came back.
    pub(super) fn command_came(
        &mut self,
        pending: Pending,
        result: Result<Box<Answer>, Refused>,
        ask: &mut Ask,
    ) {
        match result.as_ref().err().and_then(|refused| Way::asked(refused.status, &refused.code)) {
            Some(way) => self.ask_for_command(pending, way, None, ask),
            None => self.commanded(pending, result, ask),
        }
    }

    /// Sends a command with what was typed for it. `turn` is the dialog's, or [`BY_PAGE`].
    pub(super) fn send_given(&mut self, pending: Pending, given: Given, way: Way, turn: u64) {
        let Some(api) = self.api.clone() else { return };
        let again = self.top_again();
        self.work.start(move || {
            let command = |request| api.command_on(again.as_ref(), &pending.op, &request);
            let came = match way {
                Way::Beside => Came::Answer(command(pending.request_with(&given))),
                Way::Session => match api.confirm(given.password(), given.code()) {
                    Ok(()) => Came::Answer(command(pending.request(false))),
                    Err(why) => Came::Unconfirmed(why),
                },
            };
            drop(given);
            Done::Sure(turn, Box::new(pending), Box::new(came))
        });
    }

    /// A command that was sent with a password came back. A wrong one is typed again by the person, or not at all.
    pub(super) fn sure_came(&mut self, turn: u64, pending: Pending, came: Came, ask: &mut Ask) {
        let way = Way::of(&pending.op);
        let (wrong, result) = match came {
            Came::Unconfirmed(why) => (Some(Wrong { words: why.words, code: why.code_needed }), None),
            Came::Answer(result) => {
                let refused = result.as_ref().err();
                (refused.and_then(|no| Wrong::of(no.status, &no.code, &no.words)), Some(result))
            }
        };
        if let Some(wrong) = wrong {
            match self.sure(turn) {
                Some(sure) => sure.wrong(wrong, ask),
                // A page's own question has closed, so this one takes its place. One of ours that is gone was left.
                None if turn == BY_PAGE => self.ask_for_command(pending, way, Some(wrong), ask),
                None => self.page_answered(&pending, false),
            }
        } else if let Some(result) = result {
            if self.sure(turn).is_some() {
                self.close_sure();
            }
            self.commanded(pending, result, ask);
        }
        ask.refresh();
    }

    /// What the views that are open want the password for, and how it went.
    pub(super) fn views_ask(&mut self, ask: &mut Ask) {
        for modview::Asks { turn, what } in self.modules.asks() {
            match what {
                // Only what the person is looking at may ask. Anything else hears that it wasn't given.
                modview::Asking::Password { key, title, reply } => {
                    let seen = match self.screen {
                        Screen::Module(_) => key == modview::PAGE,
                        Screen::Page => key != modview::PAGE,
                        _ => false,
                    };
                    if !seen || !self.modules.has(&key) {
                        continue;
                    }
                    self.modules.focus(&key, false);
                    let title = match title.trim() {
                        "" => "This page asks for your password".to_owned(),
                        title => format!("“{title}” asks for your password"),
                    };
                    let words = "Your server checks it. The page itself only hears that it was right.";
                    self.open_sure(turn, (title, words), None, Goal::View(reply));
                }
                modview::Asking::Wrong(wrong) => {
                    if let Some(sure) = self.sure(turn) {
                        sure.wrong(wrong, ask);
                    }
                }
                modview::Asking::Over => {
                    if self.sure(turn).is_some() {
                        self.close_sure();
                    }
                }
            }
            ask.refresh();
        }
    }

    /// Sends what was typed, which is out of the dialog from then on.
    fn sure_go(&mut self, ask: &mut Ask) {
        let Screen::Sure(sure) = &mut self.screen else { return };
        if sure.busy {
            return;
        }
        let missing = if sure.password.is_empty() {
            Some((SURE_PASSWORD, "Type your password."))
        } else if sure.code.as_ref().is_some_and(|code| code.trim().is_empty()) {
            Some((SURE_CODE, "Type the code from your authenticator app."))
        } else {
            None
        };
        if let Some((field, words)) = missing {
            sure.problem = Some(words.to_owned());
            ask.announce(words);
            return ask.focus(NodeId::of(field));
        }
        let code = sure.code.as_mut().map(std::mem::take).unwrap_or_default();
        let given = Given::new(std::mem::take(&mut sure.password), &code);
        (sure.busy, sure.problem) = (true, None);
        let turn = sure.turn;
        match &sure.goal {
            Goal::Command(pending, way) => {
                let (pending, way) = ((**pending).clone(), *way);
                self.send_given(pending, given, way, turn);
            }
            Goal::View(reply) => {
                // The view has gone.
                if reply.send(given).is_err() {
                    self.close_sure();
                }
            }
        }
        ask.announce("Checking");
    }

    /// Takes the dialog away, with whatever is still typed in it.
    fn close_sure(&mut self) {
        let Screen::Sure(sure) = std::mem::replace(&mut self.screen, Screen::Loading) else { return };
        match sure.under {
            // The page may have been renewed meanwhile, or have gone.
            Screen::Page => self.settle(),
            Screen::Module(mut opened) => {
                opened.claim = true;
                self.screen = Screen::Module(opened);
            }
            under => remote::uncovered(self, under),
        }
    }

    /// Escape, Back or Cancel. What it was for isn't done, unless it was already on its way.
    pub(super) fn sure_back(&mut self) -> bool {
        let Screen::Sure(sure) = &self.screen else { return false };
        let left = match &sure.goal {
            Goal::Command(pending, _) if !sure.busy => Some((**pending).clone()),
            _ => None,
        };
        self.close_sure();
        if let Some(pending) = left {
            self.page_answered(&pending, false);
        }
        true
    }

    /// A button of the dialog, or Return in one of its fields.
    pub(super) fn sure_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        let Screen::Sure(sure) = &self.screen else { return false };
        match name {
            SURE_PASSWORD if sure.code.as_ref().is_some_and(String::is_empty) => ask.focus(NodeId::of(SURE_CODE)),
            SURE_PASSWORD | SURE_CODE | SURE_GO => self.sure_go(ask),
            SURE_CANCEL => {
                self.sure_back();
                ask.announce("Cancelled");
            }
            _ => return false,
        }
        true
    }

    /// Typing in the dialog. Nothing is typed while it is being checked.
    pub(super) fn sure_typed(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let Screen::Sure(sure) = &mut self.screen else { return false };
        let (field, words) = match event {
            Event::Type(field, words) => (*field, Some(words)),
            Event::Erase(field) => (*field, None),
            _ => return false,
        };
        let held = match field {
            _ if sure.busy => return true,
            _ if field == NodeId::of(SURE_PASSWORD) => &mut sure.password,
            _ if field == NodeId::of(SURE_CODE) => match &mut sure.code {
                Some(code) => code,
                None => return false,
            },
            _ => return false,
        };
        match words {
            Some(words) => held.extend(words.chars().filter(|letter| !letter.is_control())),
            None => drop(held.pop()),
        }
        ask.refresh();
        true
    }

    /// The dialog over what it was asked on.
    pub(super) fn sure_scene(&mut self, viewport: &Viewport, text: &mut Text) -> Scene {
        let Screen::Sure(mut sure) = std::mem::replace(&mut self.screen, Screen::Loading) else {
            return Scene::new("Sure", viewport.size, &self.theme);
        };
        let under = match sure.under {
            Screen::Page | Screen::Module(_) => {
                self.screen = std::mem::replace(&mut sure.under, Screen::Loading);
                let drawn = self.scene(viewport, None, text);
                sure.under = std::mem::replace(&mut self.screen, Screen::Loading);
                // The system draws a view over everything, so it is out of sight while this is up.
                if self.modules.has(modview::PAGE) {
                    self.modules.place(modview::PAGE, None);
                }
                drawn
            }
            _ => Scene::new("Sure", viewport.size, &self.theme),
        };
        let secrecy = self.connect.secrecy();
        let scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            let shown = screens::sure::Sure {
                title: &sure.title,
                words: &sure.words,
                password: &sure.password,
                secrecy,
                code: sure.code.as_deref(),
                problem: sure.problem.as_deref(),
                busy: sure.busy,
            };
            screens::sure::sure(under, viewport, theme, text, &shown)
        });
        self.screen = Screen::Sure(sure);
        scene
    }
}

impl Sure {
    /// It wasn't taken: all of it is typed anew.
    fn wrong(&mut self, wrong: Wrong, ask: &mut Ask) {
        self.busy = false;
        self.password.clear();
        if wrong.code || self.code.is_some() {
            self.code = Some(String::new());
        }
        ask.announce(wrong.words.clone());
        ask.focus(NodeId::of(SURE_PASSWORD));
        self.problem = Some(wrong.words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(address: String) -> Client {
        let mut client = Client::new(&Waker::new(|| {}), Err("no film plays in this test".into()), None);
        client.api = Some(Api::resume(address, "Sam".into(), "a token".to_owned().into()));
        client
    }

    fn typed(client: &mut Client, field: &str, words: &str) {
        assert!(client.sure_typed(&Event::Type(NodeId::of(field), words.into()), &mut Ask::default()));
    }

    /// Waits for what was sent to be answered.
    fn answered(client: &mut Client) {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            if let Some(done) = client.work.finished() {
                return client.finish(done, &mut Ask::default());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer came");
    }

    fn refused(status: u16, code: &str) -> (u16, String) {
        (status, serde_json::json!({"title": "No", "status": status, "code": code}).to_string())
    }

    #[test]
    fn a_command_that_wants_the_session_confirmed_is_sent_after_and_never_has_the_password() {
        let (address, heard) = crate::given::trial::serve(vec![
            refused(403, "confirm_needed"),
            refused(403, "wrong_password"),
            (204, String::new()),
            (200, "{}".into()),
        ]);
        let (mut client, mut ask) = (client(address), Ask::default());
        client.command(("admin.backup.delete", "", ""), ("", ""));
        answered(&mut client);
        for password in ["not-it", "made-up"] {
            assert!(matches!(&client.screen, Screen::Sure(sure) if sure.password.is_empty() && !sure.busy));
            typed(&mut client, SURE_PASSWORD, password);
            assert!(client.sure_act(SURE_GO, &mut ask));
            assert!(matches!(&client.screen, Screen::Sure(sure) if sure.password.is_empty() && sure.busy));
            answered(&mut client);
        }
        assert!(!matches!(client.screen, Screen::Sure(_)));
        let heard = heard.lock().unwrap();
        let paths: Vec<_> = heard.iter().filter_map(|request| request.split(' ').nth(1)).collect();
        let (command, confirm) = ("/api/v2/commands/admin.backup.delete", "/api/v2/me/confirm");
        assert_eq!(paths, [command, confirm, confirm, command]);
        assert!(!heard[3].contains("made-up") && heard[2].contains("made-up"));
    }

    #[test]
    fn a_modules_command_takes_it_beside_and_leaving_the_question_sends_nothing() {
        let (address, heard) = crate::given::trial::serve(vec![
            refused(403, "WM4062"),
            refused(403, "WM4062"),
            (200, "{}".into()),
        ]);
        let (mut client, mut ask) = (client(address), Ask::default());
        client.command(("shelf:wipe", "", ""), ("", ""));
        answered(&mut client);
        typed(&mut client, SURE_PASSWORD, "made-up");
        assert!(client.back());
        assert!(!matches!(client.screen, Screen::Sure(_)));
        assert_eq!(heard.lock().unwrap().len(), 1);

        client.command(("shelf:wipe", "", ""), ("", ""));
        answered(&mut client);
        typed(&mut client, SURE_PASSWORD, "made-up");
        assert!(client.sure_act(SURE_PASSWORD, &mut ask));
        answered(&mut client);
        assert!(!matches!(client.screen, Screen::Sure(_)));
        let heard = heard.lock().unwrap();
        assert!(heard.len() == 3 && !heard[1].contains("made-up"));
        assert!(heard[2].contains(r#""confirm":{"password":"made-up"}"#));
    }
}
