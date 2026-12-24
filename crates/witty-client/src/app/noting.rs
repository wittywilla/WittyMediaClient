//! Showing what is new in the system's own notifications, when this device was asked to.

use std::time::Instant;

use witty_shell::Ask;

use super::{Client, Done};
use crate::notes::{Do, List, Shows, system};

/// Where the newest one that was seen here is kept, for each profile of each server.
const SEEN: &str = "app";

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

    pub(super) fn notes_wake(&mut self) {
        let shows = self.shows;
        if shows.downloads {
            for title in self.notes.arrived(&self.downloads.snapshot().rows) {
                system::show(&title, "It's on this device now.", Some("/downloads"));
            }
        }
        let Some(api) = self.api.clone().filter(|_| shows.server) else { return };
        if let Some(whose) = self.seen_key()
            && self.notes.asks()
        {
            self.work.start(move || Done::Notes(whose, api.notes()));
        }
    }

    pub(super) fn notes_came(&mut self, whose: &str, came: Result<Option<List>, ()>) {
        // Another profile is signed in by now: what the other one is told isn't theirs to see.
        if self.seen_key().as_deref() != Some(whose) {
            return;
        }
        let told = self.here.get(SEEN, whose).and_then(serde_json::Value::as_i64);
        let (fresh, newest) = self.notes.heard(came, told);
        system::badge(self.notes.unread);
        if let Some(newest) = newest.filter(|newest| Some(*newest) != told) {
            self.here.set(self.folder.as_deref(), SEEN, whose, newest.into());
        }
        if self.shows.server {
            for note in fresh {
                system::post(&system::Notice {
                    id: note.id,
                    title: note.title.clone(),
                    body: note.body.clone().unwrap_or_default(),
                    route: Some(note.page().unwrap_or("/notifications").to_owned()),
                    ..system::Notice::default()
                });
            }
        }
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
                if let Some(page) = page.clone() {
                    self.visit(&page);
                }
                return;
            }
            // The page itself does these.
            _ => return,
        };
        if now != Shows::default() && self.shows == Shows::default() {
            system::ask();
        }
        self.shows = now;
        now.store(&mut self.here, self.folder.as_deref());
        // What is coming now is news once it is done, and what is there isn't.
        drop(self.notes.arrived(&self.downloads.snapshot().rows));
        self.notes.look();
    }
}
