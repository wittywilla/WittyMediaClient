//! What there is to tell somebody: new episodes, finished recordings, updates (the server keeps those, for each profile)
//! and downloads that are done. The list itself is the server's own page. Here are the choices of what to be told, and
//! showing what is new in the system's own notifications, which this device does only once it is asked to.

pub mod system;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::downloads::{Button, Row};
use crate::here::Here;
use crate::settings::{Chip, Item, Press, Tone};

/// Where the choices of this device are in [`Here`].
const APP: &str = "app";
const SERVER: &str = "tellServer";
const DOWNLOADS: &str = "tellDownloads";
/// How many are shown at once: the newest. The rest are on the page.
const MOST: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub read: bool,
    /// The page it is about, as a route of the server's.
    #[serde(default)]
    pub route: Option<String>,
}

/// What `GET /me/notifications` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct List {
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub unread: i64,
}

/// One kind, and whether this profile gets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub kind: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    /// This device shows the server's in the system's own notifications.
    Server(bool),
    Downloads(bool),
    Kind(String, bool),
}

/// What this device was told to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shows {
    pub server: bool,
    pub downloads: bool,
}

impl Shows {
    pub fn load(here: &Here) -> Self {
        let on = |key| system::THERE && here.get(APP, key).and_then(Value::as_bool) == Some(true);
        Self { server: on(SERVER), downloads: on(DOWNLOADS) }
    }

    pub fn store(self, here: &mut Here, folder: Option<&std::path::Path>) {
        here.set(folder, APP, SERVER, self.server.into());
        here.set(folder, APP, DOWNLOADS, self.downloads.into());
    }
}

/// What each kind is called and what it's about. A kind this app doesn't know goes by the server's name for it.
fn kind_words(kind: &str) -> (String, &'static str) {
    let (name, about) = match kind {
        "episodes" => ("New episodes", "When new episodes of a show you can watch are there."),
        "recordings" => ("Recordings", "When a recording you set up is finished, or fails."),
        "scans" => ("Failed scans", "When looking through a library stops on an error."),
        "modules" => ("Module updates", "When modules you have get new versions."),
        "server" => ("Server updates", "When a new version of the server is out."),
        "messages" => ("Messages of modules", "What an installed module has to say."),
        other => return (other.to_owned(), ""),
    };
    (name.to_owned(), about)
}

/// The settings page. `choices`: `None` while they're asked for, and `Some(None)` when the server has none.
pub fn items(shows: Shows, choices: Option<Option<&[Choice]>>, idle: bool) -> Vec<Item> {
    let mut items = Vec::new();
    if system::THERE {
        items.push(Item::Heading("On this device".into()));
        let words = "Shown by the system, while the app is open. Nobody but your server is asked about them.";
        items.push(Item::Text(words.into(), Tone::Quiet));
        for (label, on, press) in [
            ("What is new on the server", shows.server, Do::Server(!shows.server)),
            ("Downloads that are done", shows.downloads, Do::Downloads(!shows.downloads)),
        ] {
            items.push(Item::Switch { label: label.into(), on, press: Press::Notes(press), works: true });
        }
    }
    items.push(Item::Heading("What you're told about".into()));
    match choices {
        None => items.push(Item::Text("Loading…".into(), Tone::Quiet)),
        Some(None) => {
            let words = "This server has no choices of its own yet. What it has to say is under New for you.";
            items.push(Item::Text(words.into(), Tone::Quiet));
        }
        Some(Some(choices)) => {
            for choice in choices {
                let (label, about) = kind_words(&choice.kind);
                let press = Press::Notes(Do::Kind(choice.kind.clone(), !choice.on));
                items.push(Item::Switch { label, on: choice.on, press, works: idle });
                if !about.is_empty() {
                    items.push(Item::Text(about.into(), Tone::Quiet));
                }
            }
        }
    }
    items.push(Item::Chips(vec![Chip::new("See what is new", Press::Route("/notifications".into()))]));
    items
}

/// What has been told already, while somebody is signed in.
#[derive(Default)]
pub struct Watch {
    pub unread: i64,
    /// The server has no list of them: it isn't asked again.
    missing: bool,
    asking: bool,
    /// Something may be new.
    due: bool,
    /// The downloads that were on their way.
    coming: HashSet<String>,
}

impl Watch {
    /// The server said that something about the profile changed.
    pub fn look(&mut self) {
        self.due = true;
    }

    /// Whether to ask the server now.
    pub fn asks(&mut self) -> bool {
        if self.missing || self.asking || !self.due {
            return false;
        }
        (self.due, self.asking) = (false, true);
        true
    }

    /// What came: those to show, and the newest there is. `told`: the newest that was known before, if this device
    /// ever asked; the first time nothing is shown, as none of it just happened.
    pub fn heard(&mut self, came: Result<Option<List>, ()>, told: Option<i64>) -> (Vec<Note>, Option<i64>) {
        self.asking = false;
        let list = match came {
            Ok(Some(list)) => list,
            Ok(None) => {
                self.missing = true;
                return (Vec::new(), None);
            }
            Err(()) => return (Vec::new(), None),
        };
        self.unread = list.unread;
        let newest = list.notes.iter().map(|note| note.id).max().unwrap_or(0).max(told.unwrap_or(0));
        let Some(told) = told else { return (Vec::new(), Some(newest)) };
        let mut fresh: Vec<Note> = list.notes.into_iter().filter(|note| note.id > told && !note.read).collect();
        fresh.sort_by_key(|note| note.id);
        fresh.drain(..fresh.len().saturating_sub(MOST));
        (fresh, Some(newest))
    }

    /// The downloads that are done since the last look, by their titles.
    pub fn arrived(&mut self, rows: &[Row]) -> Vec<String> {
        let mut done = Vec::new();
        for row in rows {
            if row.buttons.contains(&Button::Play) {
                if self.coming.remove(&row.id) {
                    done.push(row.title.clone());
                }
            } else {
                self.coming.insert(row.id.clone());
            }
        }
        self.coming.retain(|id| rows.iter().any(|row| row.id == *id));
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ids: &[(i64, bool)]) -> List {
        let note = |&(id, read): &(i64, bool)| Note { id, title: format!("Note {id}"), body: String::new(), read, route: None };
        List { notes: ids.iter().map(note).collect(), unread: 1 }
    }

    #[test]
    fn only_what_is_new_and_unread_is_shown_and_nothing_the_first_time() {
        let mut watch = Watch::default();
        assert!(!watch.asks());
        watch.look();
        assert!(watch.asks());
        watch.look();
        assert!(!watch.asks(), "one question at a time");
        let (shown, newest) = watch.heard(Ok(Some(list(&[(4, false), (3, false)]))), None);
        assert_eq!((shown.len(), newest), (0, Some(4)));
        let all = list(&[(9, false), (8, true), (7, false), (6, false), (5, false), (4, false)]);
        let (shown, newest) = watch.heard(Ok(Some(all)), newest);
        assert_eq!(shown.iter().map(|note| note.id).collect::<Vec<_>>(), [6, 7, 9]);
        assert_eq!(newest, Some(9));
        // Clearing the list doesn't bring old ones back.
        assert_eq!(watch.heard(Ok(Some(List::default())), Some(9)), (Vec::new(), Some(9)));
    }

    #[test]
    fn a_server_without_a_list_is_asked_once() {
        let mut watch = Watch::default();
        watch.look();
        assert!(watch.asks());
        watch.heard(Ok(None), None);
        watch.look();
        assert!(!watch.asks());
    }

    #[test]
    fn a_download_is_told_of_once_when_it_is_done() {
        let row = |id: &str, buttons: &[Button]| Row {
            id: id.into(),
            title: format!("Title {id}"),
            line: String::new(),
            progress: None,
            buttons: buttons.to_vec(),
        };
        let mut watch = Watch::default();
        // One that was here before isn't news.
        let old = row("1", &[Button::Play, Button::Delete]);
        assert!(watch.arrived(&[old.clone(), row("2", &[Button::Pause])]).is_empty());
        let both = [old, row("2", &[Button::Play, Button::Delete])];
        assert_eq!(watch.arrived(&both), ["Title 2"]);
        assert!(watch.arrived(&both).is_empty());
    }
}
