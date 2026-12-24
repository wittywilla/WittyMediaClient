//! What there is to tell somebody: new episodes, finished recordings, updates (the server keeps those, for each profile)
//! and downloads that are done. The list itself is the server's own page. Here are the choices of what to be told, and
//! showing what is new in the system's own notifications, which this device does only once it is asked to.

pub mod background;
pub mod cards;
pub mod outbox;
pub mod system;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::downloads::{Button, Row};
use crate::here::Here;
use crate::settings::{Chip, Item, Press, Tile, Tone};

/// What a device's background task calls: see [`background::check`]. It blocks, and needs no window.
pub fn check_in_background(folder: &std::path::Path) {
    background::check(folder);
}

/// Where the choices of this device are in [`Here`].
const APP: &str = "app";
const SERVER: &str = "tellServer";
const DOWNLOADS: &str = "tellDownloads";
/// How many are shown at once: the newest. The rest are on the page.
pub const MOST: usize = 3;
/// How often the server is asked anew, for what was read or came on another device.
const AGAIN: Duration = Duration::from_secs(60);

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
    /// `episodes`, `recordings`… as the server calls it.
    #[serde(default)]
    pub kind: String,
    /// May be shown over a film.
    #[serde(default)]
    pub urgent: bool,
    /// How loud the server says it is: `alert`, `quiet` or `list`. Left out by a server without that: `alert`.
    #[serde(default)]
    pub show: String,
    /// What a locked screen shows instead. Left out: everything. Empty: nothing.
    #[serde(default)]
    pub lock_title: Option<String>,
    /// How many things it stands for.
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub actions: Vec<Offer>,
}

/// One action the server offers, the main one first.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offer {
    /// `open`, `accept`, `play`, `later` or `dismiss`.
    #[serde(alias = "kind", alias = "id")]
    pub action: String,
    /// Its words, in the person's language.
    #[serde(default, alias = "title", alias = "words")]
    pub label: String,
    /// What `play` starts.
    #[serde(default)]
    pub item: Option<String>,
}

/// What `GET /me/notifications/changes` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    /// To ask from next time. None from a server without this call.
    #[serde(default, deserialize_with = "maybe")]
    pub version: Option<i64>,
    #[serde(default)]
    pub notifications: Vec<Note>,
    #[serde(default, deserialize_with = "numbers")]
    pub gone: Vec<i64>,
    /// These are all the unread ones.
    #[serde(default)]
    pub whole: bool,
    #[serde(default)]
    pub unread: i64,
}

fn maybe<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<i64>, D::Error> {
    number(from).map(Some)
}

fn numbers<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<i64>, D::Error> {
    #[derive(Deserialize)]
    struct One(#[serde(deserialize_with = "number")] i64);
    Ok(Vec::<One>::deserialize(from)?.into_iter().map(|one| one.0).collect())
}

/// Whether a moment the server named is past.
pub fn over(at: Option<&str>) -> bool {
    at.and_then(|at| at.parse::<jiff::Timestamp>().ok()).is_some_and(|at| at <= jiff::Timestamp::now())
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
    /// Changes the person's choices (`false`) or this device's (`true`): the named fields.
    Put(bool, serde_json::Value),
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
/// Quiet hours, the locked screen and this device, as a server with those has them.
fn more_items(more: &Value, idle: bool, items: &mut Vec<Item>) {
    let person = &more["person"];
    let put = |device: bool, value: Value| Press::Notes(Do::Put(device, value));
    let mut switch = |label: &str, on: bool, press: Press| {
        items.push(Item::Switch { label: label.into(), on, press, works: idle });
    };
    if let Some(quiet) = person["quietHours"].as_object() {
        let on = |key: &str| quiet.get(key).and_then(Value::as_bool) == Some(true);
        let with = |key: &str, to: bool| {
            let mut quiet = quiet.clone();
            quiet.insert(key.into(), to.into());
            serde_json::json!({ "quietHours": quiet })
        };
        let time = |key: &str| quiet.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        switch(&format!("Quiet from {} to {}", time("from"), time("to")), on("on"), put(false, with("on", !on("on"))));
        switch("Urgent ones still come through", on("letUrgent"), put(false, with("letUrgent", !on("letUrgent"))));
    }
    let device = &more["device"];
    if let Some(on) = device["on"].as_bool() {
        switch("Notify this device", on, put(true, serde_json::json!({ "on": !on })));
        let muted: Vec<&str> = device["muted"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        for choice in person["choices"].as_array().into_iter().flatten() {
            let Some(kind) = choice["kind"].as_str().filter(|_| choice["on"].as_bool() == Some(true)) else { continue };
            let quiet = muted.contains(&kind);
            let mut next: Vec<&str> = muted.iter().copied().filter(|one| *one != kind).collect();
            if !quiet {
                next.push(kind);
            }
            let label = format!("{}: only in the bell here", kind_words(kind).0);
            switch(&label, quiet, put(true, serde_json::json!({ "muted": next })));
        }
    }
    if let Some(lock) = person["lockScreen"].as_str() {
        items.push(Item::Heading("On a locked screen".into()));
        let chip = |words: &str, value: &str| {
            let words = if value == lock { format!("✓ {words}") } else { words.to_owned() };
            Chip::new(words, Press::Notes(Do::Put(false, serde_json::json!({ "lockScreen": value })))).works(idle)
        };
        items.push(Item::Chips(vec![chip("Everything", "all"), chip("Only the kind", "kind"), chip("Nothing", "nothing")]));
    }
}

pub fn items(more: Option<&Value>, shows: Shows, news: &News, choices: Option<Option<&[Choice]>>, idle: bool) -> Vec<Item> {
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
    if let Some(more) = more {
        more_items(more, idle, &mut items);
    }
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
    /// When it is asked again whatever happens.
    pub next: Option<Instant>,
    /// The unread ones this device heard of and when each runs out, and those to take away.
    open: BTreeMap<i64, Option<String>>,
    gone: Vec<i64>,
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
        let now = Instant::now();
        if self.missing || self.asking || !(self.due || self.next.is_some_and(|next| next <= now)) {
            return false;
        }
        (self.due, self.asking, self.next) = (false, true, Some(now + AGAIN));
        true
    }

    /// What came: those that are new or changed. `told`: the version (or, from a server without versions, the newest
    /// id) known before, if this device ever asked; the first time nothing is shown, as none of it just happened.
    /// Gives them and what to ask from next time.
    pub fn heard(&mut self, came: Result<Option<Changes>, ()>, told: Option<i64>) -> (Vec<Note>, Option<i64>) {
        self.asking = false;
        let changes = match came {
            Ok(Some(changes)) => changes,
            Ok(None) => {
                (self.missing, self.next) = (true, None);
                return (Vec::new(), None);
            }
            Err(()) => return (Vec::new(), None),
        };
        self.unread = changes.unread;
        let came: BTreeSet<i64> = changes.notifications.iter().map(|note| note.id).collect();
        let mut gone: BTreeSet<i64> = changes.gone.iter().copied().collect();
        if changes.whole {
            gone.extend(self.open.keys().filter(|id| !came.contains(id)));
        }
        gone.extend(self.open.iter().filter(|(_, until)| over(until.as_deref())).map(|(id, _)| *id));
        for id in &gone {
            self.open.remove(id);
        }
        self.gone.extend(gone);
        let version = changes.version;
        // Without versions, an id that was told of already isn't new.
        let seen = told.filter(|_| version.is_none()).unwrap_or(i64::MIN);
        let next = version.or_else(|| came.iter().next_back().copied().max(told).or(Some(0)));
        let mut fresh = Vec::new();
        for note in changes.notifications {
            if note.read || over(note.expires_at.as_deref()) {
                continue;
            }
            self.open.insert(note.id, note.expires_at.clone());
            if told.is_some() && note.id > seen {
                fresh.push(note);
            }
        }
        fresh.sort_by_key(|note| note.id);
        (fresh, next)
    }

    /// Those to take away from this device: they were read or removed.
    pub fn gone(&mut self) -> Vec<i64> {
        std::mem::take(&mut self.gone)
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
