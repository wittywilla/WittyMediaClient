//! Changing a server of the list: what it is called on this device, and where it is. Another address is only taken once
//! the server there has proved it is the same one, because the sign-in that is kept for it goes along. Also the finger
//! that swipes a server off the list, and what is pasted: a link, or a code.

use super::over::Over;
use super::*;

/// The form that changes one server.
pub(super) struct Editing {
    pub(super) was: Saved,
    pub(super) name: String,
    pub(super) address: String,
    pub(super) problem: Option<String>,
    /// The server at the new address is being asked who it is.
    pub(super) busy: bool,
}

impl Editing {
    pub(super) fn new(was: Saved) -> Self {
        Self { name: was.shown(), address: was.url.clone(), was, problem: None, busy: false }
    }

    pub(super) fn field(&mut self, field: NodeId) -> Option<&mut String> {
        if self.busy {
            return None;
        }
        match field {
            _ if field == NodeId::of(reaching::EDIT_NAME) => Some(&mut self.name),
            _ if field == NodeId::of(reaching::EDIT_ADDRESS) => Some(&mut self.address),
            _ => None,
        }
    }
}

/// Whether the server at an address is the one that is remembered. In words when it isn't, or can't be told.
fn is_the_same(was: &Saved, to: &str, trusted: &Trusted) -> Result<String, String> {
    let (api, seen) = Api::reach(to.to_owned());
    let seen = seen.map_err(|trouble| trouble.words(api.server()).1)?;
    if was.id.is_empty() || seen.id != was.id {
        return Err("That address is another server's. To use that one, go back and choose Enter an address.".into());
    }
    let offered = api.challenge(&seen.id)?;
    match trusted.check(&seen.id, &offered) {
        Verdict::Same => Ok(api.server().to_owned()),
        Verdict::New | Verdict::Changed { .. } => {
            Err("The server there couldn't prove it is the one you used before, so nothing was changed.".into())
        }
    }
}

impl Client {
    pub(super) fn edit_server(&mut self) {
        if let Some(Over::One(saved)) = self.connect.over.take() {
            self.connect.over = Some(Over::Edit(Editing::new(saved)));
        }
    }

    /// The form that changes a server, opened straight from its row, with the name ready to type over.
    pub(in crate::app) fn rename_server(&mut self, saved: Saved, ask: &mut Ask) {
        self.connect.over = Some(Over::Edit(Editing::new(saved)));
        ask.focus(NodeId::of(reaching::EDIT_NAME));
        ask.refresh();
    }

    /// Keeps the name at once, and the address when the server there is the same one.
    pub(super) fn save_edited(&mut self, ask: &mut Ask) {
        let Some(Over::Edit(editing)) = &mut self.connect.over else { return };
        if editing.busy {
            return;
        }
        let to = match address::normalise(&editing.address) {
            Ok(to) => to,
            Err(wrong) => {
                editing.problem = Some(wrong.to_string());
                return;
            }
        };
        let (was, name) = (editing.was.clone(), editing.name.clone());
        if to == was.url {
            self.connect.over = None;
            return self.called(&was.url, &name, ask);
        }
        if !keep::may_carry(&was.url, &to) {
            editing.problem = Some("This server is used over https://, so its new address has to be too.".into());
            return;
        }
        (editing.busy, editing.problem) = (true, None);
        let trusted = self.connect.trusted.clone();
        self.work.start(move || {
            let result = is_the_same(&was, &to, &trusted);
            Done::Connect(Box::new(Arrived::Edited { from: was.url, name, result }))
        });
    }

    fn called(&mut self, url: &str, name: &str, ask: &mut Ask) {
        self.book.call(url, name);
        if let Some(folder) = &self.folder {
            self.book.save(folder);
        }
        ask.announce("Saved");
    }

    pub(super) fn edited(&mut self, from: &str, name: &str, result: Result<String, String>, ask: &mut Ask) {
        // The person went back while it was being asked: nothing changes behind them.
        let Some(Over::Edit(editing)) = &mut self.connect.over else { return };
        if !editing.busy || editing.was.url != from {
            return;
        }
        match result {
            Ok(to) => {
                self.connect.over = None;
                if to != from {
                    self.move_kept(from, &to);
                }
                self.called(&to, name, ask);
            }
            Err(words) => (editing.busy, editing.problem) = (false, Some(words)),
        }
    }

    /// A finger swiped along a server of the list: it goes, with a way back.
    pub(in crate::app) fn server_swiped(&mut self, node: NodeId, ask: &mut Ask) -> bool {
        self.server_delete(node, ask)
    }

    /// Asks before the servers not reached for so long go, and says which they are.
    pub(in crate::app) fn ask_to_remove_old(&mut self, days: u64) {
        self.connect.over = Some(Over::Old(days));
    }

    /// Reads the clipboard for a link or a code.
    pub(super) fn paste_code(&mut self, ask: &mut Ask) {
        match witty_shell::system::pasted() {
            Some(words) if self.link_typed(&words) => {}
            Some(words) if matches!(self.screen, Screen::Enter(_)) => {
                let taken = match &mut self.screen {
                    Screen::Enter(entering) if !entering.busy => entering.pad.paste(&words),
                    _ => 0,
                };
                if taken == 0 {
                    return self.not_ours(ask);
                }
                self.enter_if_full();
            }
            Some(words) => match scan::parse(&words) {
                Some(link) => self.scanned(link),
                None => self.not_ours(ask),
            },
            None => self.not_ours(ask),
        }
    }

    fn not_ours(&mut self, ask: &mut Ask) {
        let words = "There is no link or code of a WittyMediaServer to paste.";
        match &mut self.screen {
            Screen::Enter(entering) => entering.problem = Some(words.into()),
            Screen::Scan(scanning) => scanning.other = Some(words.into()),
            // The list of servers has no line for it, so it is said over the list.
            Screen::Servers(_) => self.toast = Some((words.to_owned(), true, Instant::now() + TOAST)),
            _ => {}
        }
        ask.announce(words);
    }

    /// Words with a link in them, typed or pasted where a code or an address goes: the link is followed. `false` when they
    /// are no such link.
    pub(in crate::app) fn link_typed(&mut self, words: &str) -> bool {
        if !words.contains("://") {
            return false;
        }
        let Some(link) = scan::parse(words) else { return false };
        self.scanned(link);
        true
    }
}
