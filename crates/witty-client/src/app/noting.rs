//! Showing what is new in the system's own notifications, when this device was asked to.

use std::time::Instant;

use witty_scene::{NodeId, Scene};
use witty_screens::Menu;
use witty_shell::{Ask, Key, Viewport};

use super::{Client, Done, Screen};
use crate::notes::system::Action;
use crate::notes::{Changes, Do, MOST, Shows, background, outbox, system};
use crate::screens::{self, notices};

/// Where the newest one that was seen here is kept, for each profile of each server.
const SEEN: &str = "app";

/// Whether a node is a button of the card.
fn on_card(id: NodeId) -> bool {
    notices::BUTTONS.iter().any(|one| id == NodeId::of(one))
}

/// The menu with a bell at its far end, where the server's has none.
pub(super) fn belled(mut menu: Menu) -> Menu {
    if !menu.items.iter().any(|item| item.route == "/notifications" || item.screen == "notifications") {
        let bell = serde_json::json!({"id": "bell", "label": "Alerts", "icon": "notifications", "kind": "native",
            "route": "/notifications", "placement": "end", "screen": "notifications"});
        menu.items.extend(serde_json::from_value(bell).ok());
    }
    menu
}

impl Client {
    /// Says that the server stopped answering, or answers again, where a page shows. What plays says it for itself.
    pub(super) fn say_contact(&mut self, words: &str, bad: bool, ask: &mut Ask) {
        if self.film.is_none() && self.disc.is_none() {
            self.toast = Some((words.to_owned(), bad, Instant::now() + super::TOAST));
            ask.announce(words.to_owned());
            ask.refresh();
        }
    }

    fn seen_key(&self) -> Option<String> {
        let api = self.api.as_ref()?;
        Some(format!("told {} {}", api.server(), api.account()?))
    }

    pub(super) fn notes_wake(&mut self, ask: &mut Ask) {
        if self.shows.downloads {
            for title in self.notes.arrived(&self.downloads.snapshot().rows) {
                system::show(&title, "It's on this device now.", Some("/downloads"));
            }
        }
        if self.cards.until().is_some_and(|until| until <= Instant::now()) {
            if self.remote.focus.is_some_and(on_card) {
                self.cards.keep();
            } else {
                self.cards.close();
                ask.refresh();
            }
        }
        let Some(api) = self.api.clone() else { return };
        // A notice of this server's was pressed while another one was in use.
        if matches!(self.screen, Screen::Page)
            && let Some(link) = self.notice_link.take()
        {
            self.go(&link);
            ask.refresh();
        }
        if let Some(whose) = self.seen_key()
            && self.notes.asks()
        {
            let folder = self.folder.clone();
            let since = self.here.get(SEEN, &format!("version {whose}")).and_then(serde_json::Value::as_i64);
            // The server is told when what the system allows is new to it.
            let permission = system::permission().filter(|now| self.told_permission != Some(now));
            self.told_permission = permission.or(self.told_permission);
            self.work.start(move || {
                if let Some(permission) = permission
                    && api.put_notes(true, &serde_json::json!({ "permission": permission })).is_err()
                {
                    log::info!("The server didn't hear whether notices are allowed");
                }
                // What was swiped away while there was no connection.
                if let Some(folder) = folder {
                    api.note_waiting(&folder);
                }
                Done::Notes(whose, api.note_changes(since))
            });
        }
    }

    pub(super) fn notes_alarm(&self) -> Option<Instant> {
        self.api.as_ref()?;
        self.cards.until().into_iter().chain(self.notes.next).min()
    }

    pub(super) fn notes_came(&mut self, whose: &str, came: Result<Option<Changes>, ()>) {
        // Another profile is signed in by now: what the other one is told isn't theirs to see.
        if self.seen_key().as_deref() != Some(whose) {
            return;
        }
        let key = format!("version {whose}");
        let told = self.here.get(SEEN, &key).and_then(serde_json::Value::as_i64);
        let unread = self.notes.unread;
        let (fresh, newest) = self.notes.heard(came, told);
        for id in self.notes.gone() {
            system::withdraw(id);
            self.cards.withdraw(id);
        }
        system::badge(self.notes.unread);
        // The bell comes, goes or counts anew.
        if (unread > 0) != (self.notes.unread > 0) {
            self.frame_new = true;
        }
        if let Some(newest) = newest.filter(|newest| Some(*newest) != told) {
            self.here.set(self.folder.as_deref(), SEEN, &key, newest.into());
        }
        // Where the system was told not to show them, the app's own card does, where it has one.
        if !(self.shows.server && system::THERE) || system::permission() == Some("denied") {
            self.cards.offer(&fresh);
            return;
        }
        // A television shows its own card even where the system takes notices.
        if self.tv {
            self.cards.offer(&fresh);
        }
        let Some(api) = self.api.as_ref() else { return };
        let server = self.book.list().iter().find(|saved| saved.url == api.server());
        let server_id = server.map_or_else(String::new, |saved| saved.id.clone());
        let profile = api.account().unwrap_or_default().to_owned();
        let loud = fresh.iter().filter(|note| note.show != "list").collect::<Vec<_>>();
        for note in loud.iter().skip(loud.len().saturating_sub(MOST)) {
            if let Some(folder) = &self.folder {
                let whose = background::whose(note, api.server(), &profile);
                outbox::posted(folder, whose);
            }
            system::post(&background::notice(note, &server_id, &profile));
        }
    }

    /// Opens the notifications: the list and what is told.
    pub(super) fn open_notifications(&mut self) {
        if matches!(self.screen, Screen::Preferences(_)) {
        } else if self.api.is_some() {
            self.open_preferences();
        }
        let Screen::Preferences(view) = &mut self.screen else { return };
        let effect = view.notes_page();
        self.effect(effect, &mut Ask::default());
    }

    /// Where a new sign-in can be seen and signed out: your devices.
    pub(super) fn open_security(&mut self) {
        if !matches!(self.screen, Screen::Preferences(_)) && self.api.is_some() {
            self.open_preferences();
        }
        let Screen::Preferences(view) = &mut self.screen else { return };
        let effect = view.devices_page();
        self.effect(effect, &mut Ask::default());
    }

    /// The count on the bell of the menu.
    pub(super) fn draw_bell(&mut self, scene: &mut Scene, viewport: &Viewport) {
        if self.notes.unread <= 0 || !matches!(self.screen, Screen::Page) {
            return;
        }
        let Some(bell) = self.chrome.as_ref().and_then(|chrome| chrome.stop_for("/notifications")) else { return };
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        notices::count(scene, &theme, bell, self.notes.unread);
    }

    /// The card in the corner: for televisions, headsets and computers. A phone's notices are the system's.
    pub(super) fn draw_notice(&mut self, scene: &mut Scene, viewport: &Viewport, text: &mut witty_paint::Text) {
        let phone = !viewport.tv && viewport.size.0.min(viewport.size.1) < 600.0;
        let film = match self.screen {
            Screen::Player => self.film.as_ref().is_some_and(|film| !film.audio_only),
            Screen::Disc | Screen::Live | Screen::Game => true,
            _ => false,
        };
        if film {
            self.cards.during_film();
        }
        // Not over the list itself, and not before anyone is signed in.
        let listed = matches!(&self.screen, Screen::Preferences(view) if view.page == crate::settings::Page::Notes);
        if phone || listed || self.api.is_none() {
            self.cards.hidden();
            return;
        }
        let top = self.frame_height();
        let Some((card, _)) = self.cards.show() else { return };
        let buttons: Vec<&str> = card.actions.iter().map(|one| one.label.as_str()).collect();
        let shown = notices::Card { title: &card.title, body: &card.body, buttons: &buttons };
        let mut over = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            let mut over = Scene::new("notice", viewport.size, theme);
            notices::card(&mut over, viewport, theme, text, &shown, top);
            over
        });
        scene.nodes.append(&mut over.nodes);
        // A page of the server's draws rings round its own stops only.
        if scene.ring.is_none() {
            for button in notices::BUTTONS {
                super::ringed(scene, NodeId::of(button), &self.theme, viewport.tv);
            }
        }
    }

    /// Back closes the card first.
    pub(super) fn notice_back(&mut self) -> bool {
        self.cards.showing() && self.cards.close().is_some()
    }

    /// N goes to the card.
    pub(super) fn notice_key(&mut self, key: &Key, ask: &mut Ask) -> bool {
        let n = matches!(key, Key::Char('n' | 'N'));
        if !n || !self.cards.showing() {
            return false;
        }
        ask.focus(NodeId::of(notices::BUTTONS[0]));
        true
    }

    pub(super) fn notice_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        let Some(at) = notices::BUTTONS.iter().position(|one| *one == name) else { return false };
        let Some(card) = self.cards.close() else { return true };
        let Some(button) = card.actions.get(at).cloned() else { return true };
        if let Some(api) = self.api.clone() {
            let (ids, action, answer) = (card.ids.clone(), button.action, button.answer.clone());
            self.work.start(move || {
                for id in ids {
                    match action {
                        Action::Later => drop(api.note_later(id)),
                        Action::Dismiss => drop(api.note_dismissed(id)),
                        Action::Answer => {
                            if let Some(answer) = answer.as_deref() {
                                drop(api.note_answer(id, answer));
                            }
                            api.note_read(id);
                        }
                        _ => api.note_read(id),
                    }
                }
                Done::Saved
            });
            self.notes.look();
        }
        if matches!(button.action, Action::Later | Action::Dismiss) {
            return true;
        }
        match button.item.filter(|_| button.action == Action::Play) {
            Some(item) => self.play(item, true, None),
            None => {
                let page = card.page.unwrap_or_else(|| "/notifications".into());
                if matches!(self.screen, Screen::Preferences(_)) {
                    self.visit(&page);
                } else {
                    self.go(&page);
                }
            }
        }
        ask.refresh();
        true
    }

    /// A link of a notice says whose it is. Gives the page to open now, if any: another saved server is switched to by
    /// its kept sign-in, and another profile is picked where profiles are, with its PIN or password. Nothing is added.
    pub(super) fn whose_link(&mut self, to: &str) -> Option<String> {
        let Some((path, query)) = to.split_once('?') else { return Some(to.to_owned()) };
        let (mut server, mut profile, mut rest) = (None, None, Vec::new());
        for pair in query.split('&') {
            match pair.split_once('=') {
                Some(("server", id)) => server = Some(id.to_owned()),
                Some(("profile", id)) => profile = Some(id.to_owned()),
                _ => rest.push(pair),
            }
        }
        if server.is_none() && profile.is_none() {
            return Some(to.to_owned());
        }
        let page = if rest.is_empty() { path.to_owned() } else { format!("{path}?{}", rest.join("&")) };
        let api = self.api.as_ref()?;
        let (here, account) = (api.server().to_owned(), api.account().map(str::to_owned));
        if let Some(wanted) = server.filter(|wanted| !wanted.is_empty()) {
            let saved = self.book.list().iter().find(|saved| saved.id == wanted).map(|saved| saved.url.clone());
            match saved {
                // A server this device doesn't know: its titles aren't this one's.
                None => return Some("/notifications".to_owned()),
                Some(url) if url != here => {
                    // Opened again once someone is signed in there.
                    let whose = profile.map(|profile| format!("&profile={profile}")).unwrap_or_default();
                    let join = if page.contains('?') { '&' } else { '?' };
                    let again = format!("{page}{join}server={wanted}{whose}");
                    self.leave(false, None);
                    self.notice_link = Some(again);
                    self.use_server(url);
                    return None;
                }
                Some(_) => {}
            }
        }
        if profile.is_some() && account.is_some() && profile != account {
            // The page is that profile's: it isn't opened for this one.
            self.switch_profile();
            return None;
        }
        Some(page)
    }
    /// One of this device's switches.
    pub(super) fn notes_do(&mut self, what: &Do) {
        let now = match *what {
            Do::Server(server) => Shows { server, ..self.shows },
            Do::Downloads(downloads) => Shows { downloads, ..self.shows },
            Do::Open(id, ref page) => {
                if let Some(api) = self.api.clone() {
                    self.work.start(move || {
                        api.note_read(id);
                        Done::Saved
                    });
                }
                self.notes.unread = (self.notes.unread - 1).max(0);
                system::withdraw(id);
                self.cards.withdraw(id);
                if let Some(page) = page.clone() {
                    self.visit(&page);
                }
                return;
            }
            // The page itself does these.
            _ => return,
        };
        let first = now != Shows::default() && self.shows == Shows::default();
        let unanswered = (now.server && !self.shows.server || now.downloads && !self.shows.downloads)
            && system::permission() == Some("notAsked");
        if first || unanswered {
            system::ask();
        }
        self.shows = now;
        now.store(&mut self.here, self.folder.as_deref());
        // What is coming now is news once it is done, and what is there isn't.
        drop(self.notes.arrived(&self.downloads.snapshot().rows));
        self.notes.look();
    }
}
