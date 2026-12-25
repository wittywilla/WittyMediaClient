//! What opens over the sign-in screen and the list of servers: what can be done with one server, the question before all of
//! them go, and what to do about a forgotten password. Also how looking for servers goes, and whether a password is
//! shown.

use super::editing::Editing;
use super::*;
use crate::screens::{Search, Secrecy};

/// How long looking for servers takes before the list says there are none. The network is asked again in that time, and
/// a server answers within a second.
pub(super) const LOOK_FOR: Duration = Duration::from_secs(6);

pub(super) enum Over {
    One(Saved),
    /// The question before that one goes.
    Remove(Saved),
    /// Another name or address for one of them.
    Edit(Editing),
    All,
    /// Those not reached for this many days.
    Old(u64),
    Forgotten,
}

impl State {
    /// How much of a password or PIN is on the screen.
    pub(in crate::app) fn secrecy(&self) -> Secrecy {
        if self.shows_secret { Secrecy::Shown } else { Secrecy::Hidden }
    }

    /// What is typed next starts out as dots.
    pub(in crate::app) fn hide_secret(&mut self) {
        self.shows_secret = false;
    }

    /// The list of servers was just opened.
    pub(in crate::app) fn list_opened(&mut self) {
        (self.looking, self.said_none, self.over) = (Some(Instant::now()), false, None);
        self.said_found.clear();
    }

    pub(in crate::app) fn search(&self) -> Search {
        match self.looking {
            _ if self.denied => Search::Denied,
            Some(since) if since.elapsed() >= LOOK_FOR => Search::Looked,
            _ => Search::Looking,
        }
    }

    /// Whether something is open over the screen, which Back closes.
    pub(in crate::app) fn is_over(&self) -> bool {
        self.over.is_some()
    }

    /// When the list has to say that nothing was found.
    pub(super) fn looked_at(&self) -> Option<Instant> {
        self.looking.filter(|_| !self.said_none).map(|since| since + LOOK_FOR)
    }
}

impl Client {
    /// What is open over the screen, if anything is. What belongs to a screen that has gone is closed here.
    pub(in crate::app) fn over_scene(
        &mut self,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut Text,
    ) -> Option<Scene> {
        let signing_in = matches!(self.screen, Screen::Connect { .. } | Screen::Secret(_));
        let list = matches!(self.screen, Screen::Servers(_));
        self.connect.shows_secret &= signing_in || matches!(self.screen, Screen::Approve(_));
        self.connect.over.take_if(|over| if matches!(over, Over::Forgotten) { !signing_in } else { !list });
        let over = self.connect.over.as_ref()?;
        if let Screen::Servers(choosing) = &mut self.screen {
            // How far the list under it is scrolled is only in the scene that was on the screen.
            if let Some(before) = before.filter(|before| before.id == NodeId::of("Servers")) {
                choosing.scrolled = before.scrollers.first().map(|list| list.offset);
            }
            choosing.fresh = true;
        }
        let names: Vec<String> = match over {
            Over::Old(days) => self.book.unreached_list(now(), *days).iter().map(Saved::shown).collect(),
            _ => self.book.list().iter().map(Saved::shown).collect(),
        };
        let old: Vec<(u64, usize)> = servers::PERIODS
            .into_iter()
            .map(|days| (days, self.book.unreached_count(now(), days)))
            .filter(|(_, count)| *count > 0)
            .collect();
        let scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| match over {
            Over::One(saved) => {
                let server = (saved.shown(), host_of(&saved.url));
                let more = (names.len() > 1, old.as_slice());
                reaching::one_server(viewport, theme, text, (&server.0, &server.1), more)
            }
            Over::Remove(saved) => reaching::remove_all(viewport, theme, text, &[saved.shown()], None),
            Over::Edit(editing) => reaching::edit(
                viewport,
                theme,
                text,
                &reaching::Edit {
                    name: &editing.name,
                    address: &editing.address,
                    problem: editing.problem.as_deref(),
                    busy: editing.busy,
                },
            ),
            Over::All => reaching::remove_all(viewport, theme, text, &names, None),
            Over::Old(days) => reaching::remove_all(viewport, theme, text, &names, Some(*days)),
            Over::Forgotten => reaching::forgotten(viewport, theme, text),
        });
        Some(reaching::fits(viewport, before, scene))
    }

    /// The server used before whose card, or whose "More" button, this is.
    fn saved_at(&self, node: NodeId) -> Option<Saved> {
        if !matches!(self.screen, Screen::Servers(_)) || self.connect.is_over() {
            return None;
        }
        let is = |prefix: &str, at: usize| node == NodeId::of(&format!("{prefix}{at}"));
        let own = |at| is(SAVED, at) || is(MORE_OF, at);
        let found = self.book.list().iter().enumerate().find(|(at, _)| own(*at));
        found.map(|(_, saved)| saved.clone())
    }

    /// What can be done with a server of the list was asked for. `false` when this isn't one.
    pub(in crate::app) fn server_context(&mut self, node: NodeId) -> bool {
        let Some(saved) = self.saved_at(node) else { return false };
        self.connect.over = Some(Over::One(saved));
        true
    }

    /// Delete or Backspace on a server of the list takes it off. `false` when this isn't one.
    pub(in crate::app) fn server_delete(&mut self, node: NodeId, ask: &mut Ask) -> bool {
        let Some(saved) = self.saved_at(node) else { return false };
        self.remove_said(vec![saved], ask);
        true
    }

    fn remove_said(&mut self, servers: Vec<Saved>, ask: &mut Ask) {
        self.remove_servers(servers);
        if let Some(words) = self.connect.staying.iter().next().and_then(|server| self.connect.stays(server)) {
            ask.announce(words);
        }
        if let Some(words) = self.connect.undo_words() {
            let long = if crate::device::assisted() { "half a minute" } else { "ten seconds" };
            ask.announce(format!("{words}. Undo is at the end of the list, for {long}."));
        }
    }

    /// A button of what is open over a screen, or one that opens it. `true` when it was one.
    pub(super) fn over_pressed(&mut self, name: &str, ask: &mut Ask) -> bool {
        match name {
            screens::SHOW_SECRET => {
                self.connect.shows_secret = !self.connect.shows_secret;
                ask.announce(if self.connect.shows_secret { "Shown on the screen" } else { "Hidden" });
            }
            reaching::FORGOTTEN => self.connect.over = Some(Over::Forgotten),
            screens::REMOVE_ALL if !self.book.list().is_empty() => self.connect.over = Some(Over::All),
            screens::REMOVE_ALL => {}
            reaching::REMOVE_ALL_YES => {
                let gone = match self.connect.over.take() {
                    Some(Over::All) => self.book.list().to_vec(),
                    Some(Over::Old(days)) => self.book.unreached_list(now(), days),
                    Some(Over::Remove(saved)) => vec![saved],
                    _ => Vec::new(),
                };
                if !gone.is_empty() {
                    self.remove_said(gone, ask);
                }
            }
            reaching::ONE_CONNECT => {
                if let Some(Over::One(saved)) = self.connect.over.take() {
                    self.use_server(self.address_of(&saved));
                }
            }
            reaching::ONE_EDIT => {
                if let Some(Over::One(saved)) = self.connect.over.take() {
                    self.rename_server(saved, ask);
                }
            }
            reaching::ONE_REMOVE => {
                if let Some(Over::One(saved)) = self.connect.over.take() {
                    self.connect.over = Some(Over::Remove(saved));
                }
            }
            _ => return false,
        }
        true
    }

    /// Says what looking for servers found, once for each: the list changes by itself, and not everyone sees it.
    pub(super) fn say_found(&mut self, ask: &mut Ask) {
        if !matches!(self.screen, Screen::Servers(_)) {
            return;
        }
        let denied = self.browser.as_ref().is_some_and(Browser::is_denied);
        if std::mem::replace(&mut self.connect.denied, denied) != denied {
            ask.refresh();
        }
        let found = self.found_servers();
        let new: Vec<&str> = found
            .iter()
            .filter(|found| self.connect.said_found.insert(found.url.clone()))
            .map(|found| found.name.as_str())
            .collect();
        if !new.is_empty() {
            ask.announce(format!("Found {}", new.join(", ")));
        } else if self.connect.search() == Search::Looked && !std::mem::replace(&mut self.connect.said_none, true) {
            ask.refresh();
            if found.is_empty() {
                ask.announce(if self.book.list().is_empty() { "No servers found" } else { "No other servers found" });
            }
        }
    }
}
