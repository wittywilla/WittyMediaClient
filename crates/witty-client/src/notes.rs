//! What there is to tell somebody: new episodes, finished recordings, updates (the server keeps those, for each profile)
//! and downloads that are done. The list itself is the server's own page. Here are the choices of what to be told, and
//! showing what is new in the system's own notifications, which this device does only once it is asked to.

pub mod system;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::downloads::{Button, Row};
use crate::here::Here;
use crate::settings::{Chip, Item, Press, Tile, Tone};

/// Where the choices of this device are in [`Here`].
const APP: &str = "app";
const SERVER: &str = "tellServer";
const DOWNLOADS: &str = "tellDownloads";
/// How many are shown at once: the newest. The rest are on the page.
const MOST: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    #[serde(deserialize_with = "number")]
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub read: bool,
    /// The page it is about, as a route of the server's.
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

impl Note {
    /// The page of the server's it opens, if it is one: never another place's address.
    pub fn page(&self) -> Option<&str> {
        self.link.as_deref().filter(|link| link.starts_with('/') && !link.starts_with("//"))
    }
}

/// An id, which the server may send as a number or in quotes, as it does others.
fn number<'de, D: serde::Deserializer<'de>>(from: D) -> Result<i64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Id {
        Number(i64),
        Words(String),
    }
    match Id::deserialize(from)? {
        Id::Number(id) => Ok(id),
        Id::Words(id) => id.parse().map_err(serde::de::Error::custom),
    }
}

/// What `GET /me/notifications` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct List {
    pub notifications: Vec<Note>,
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
    /// Opens what one is about, and it is read.
    Open(i64, Option<String>),
    ReadAll,
    /// Pressing one takes it away, instead of opening it.
    Removing(bool),
    Remove(i64),
    /// Clearing them is asked about first.
    Clear(bool),
    ClearGo,
}

/// What is asked of the server about them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    List,
    /// One was read, or all of them.
    Read(Option<i64>),
    Remove(i64),
    Clear,
}

/// The newest ones, on the settings page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// `None` while they're asked for.
    pub list: Option<List>,
    pub removing: bool,
    pub clears: bool,
}

impl News {
    fn items(&self, idle: bool, items: &mut Vec<Item>) {
        items.push(Item::Heading("New for you".into()));
        let Some(list) = &self.list else {
            items.push(Item::Text("Loading…".into(), Tone::Quiet));
            return;
        };
        if list.notifications.is_empty() {
            items.push(Item::Text("There is nothing new.".into(), Tone::Quiet));
            return;
        }
        let now = jiff::Timestamp::now();
        for note in &list.notifications {
            let what = if self.removing { Do::Remove(note.id) } else { Do::Open(note.id, note.page().map(str::to_owned)) };
            items.push(Item::Tile(Tile {
                icon: crate::settings_icons::named("Bell"),
                tint: if note.read { "#5d6474" } else { "#c9302f" }.into(),
                label: note.title.clone(),
                value: if self.removing { "Remove".into() } else if note.read { String::new() } else { "New".into() },
                detail: note.body.iter().cloned().chain(crate::people::when::ago(&note.created_at, now)).collect::<Vec<_>>().join(" · "),
                press: Some(Press::Notes(what)),
                ..Tile::default()
            }));
        }
        if self.clears {
            items.push(Item::Text("All of them are removed, also those that aren't in this list. This can't be undone.".into(), Tone::Bad));
            items.push(Item::Chips(vec![
                Chip::new("Remove all", Press::Notes(Do::ClearGo)).danger().works(idle),
                Chip::new("Keep them", Press::Notes(Do::Clear(false))),
            ]));
            return;
        }
        items.push(Item::Chips(vec![
            Chip::new("Mark all as read", Press::Notes(Do::ReadAll)).works(idle && list.unread > 0),
            Chip::new(if self.removing { "Done removing" } else { "Remove some" }, Press::Notes(Do::Removing(!self.removing))),
            Chip::new("Remove all…", Press::Notes(Do::Clear(true))).danger().works(idle),
        ]));
    }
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
pub fn items(shows: Shows, news: &News, choices: Option<Option<&[Choice]>>, idle: bool) -> Vec<Item> {
    let mut items = Vec::new();
    news.items(idle, &mut items);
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
        let newest = list.notifications.iter().map(|note| note.id).max().unwrap_or(0).max(told.unwrap_or(0));
        let Some(told) = told else { return (Vec::new(), Some(newest)) };
        let mut fresh: Vec<Note> = list.notifications.into_iter().filter(|note| note.id > told && !note.read).collect();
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
        let note = |&(id, read): &(i64, bool)| Note { id, title: format!("Note {id}"), body: None, read, link: None, created_at: String::new() };
        List { notifications: ids.iter().map(note).collect(), unread: 1 }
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
    fn a_list_is_read_as_the_server_sends_it_and_only_its_own_pages_are_opened() {
        let list: List = serde_json::from_str(
            r#"{"notifications":[
                {"id":"7","kind":"episodes","title":"A","link":"/item/3","createdAt":"2030-01-01T00:00:00Z","read":false},
                {"id":6,"kind":"server","title":"B","body":"C","link":"https://example.com","createdAt":"","read":true}
            ],"unread":1,"latest":7}"#,
        )
        .unwrap();
        assert_eq!(list.notifications.iter().map(|note| note.id).collect::<Vec<_>>(), [7, 6]);
        assert_eq!(list.notifications[0].page(), Some("/item/3"));
        assert_eq!(list.notifications[1].page(), None);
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
