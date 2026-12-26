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
use system::Button as Offer;

/// What a device's background task calls: see [`background::check`]. It blocks, and needs no window.
pub fn check_in_background(folder: &std::path::Path) {
    background::check(folder);
}

/// Where the choices of this device are in [`Here`].
const APP: &str = "app";
const SERVER: &str = "tellServer";
const DOWNLOADS: &str = "tellDownloads";
/// The page of invitations: somebody waits to be let in, came in, or tried a used one.
pub const INVITED: &str = "/settings/p2p";

/// Whether a link is the invitations page, with or without a query such as `?waiting`.
pub fn is_invited(link: Option<&str>) -> bool {
    link.is_some_and(|link| link.split('?').next() == Some(INVITED))
}
/// Where the server's word about a nearly full drive leads.
const DRIVE_FULL: &str = "/page/room%2Fmake";
/// How many are shown at once: the newest. The rest are on the page.
pub const MOST: usize = 3;
/// How often the server is asked anew, for what was read or came on another device.
const AGAIN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: Option<String>,
    pub read: bool,
    /// The page it is about, as a route of the server's.
    pub link: Option<String>,
    pub created_at: String,
    /// `episodes`, `recordings`… as the server calls it.
    pub kind: String,
    /// May be shown over a film.
    pub urgent: bool,
    /// How loud the server says it is: `alert`, `quiet` or `list`.
    pub show: String,
    /// What a locked screen shows instead. `None`: everything. Empty: nothing.
    pub lock_title: Option<String>,
    /// How many things it stands for.
    pub count: u32,
    pub expires_at: Option<String>,
    /// What can be done from it, the main one first, in the person's language.
    pub actions: Vec<Offer>,
}

/// What changed since a version.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// To ask from next time.
    pub version: i64,
    pub notifications: Vec<Note>,
    pub gone: Vec<i64>,
    /// These are all the unread ones.
    pub whole: bool,
    pub unread: i64,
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

    /// Worth a card over a film: what the server calls urgent, and a drive that is nearly full.
    pub fn matters(&self) -> bool {
        self.urgent || self.page() == Some(DRIVE_FULL)
    }
}

/// The newest ones and how many are unread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pub notifications: Vec<Note>,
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
    /// The older ones too, under the newest.
    Older,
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

/// How many show before the older ones are asked for.
const NEWEST: usize = 20;

/// The newest ones, on the settings page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// `None` while they're asked for.
    pub list: Option<List>,
    pub removing: bool,
    pub clears: bool,
    pub older: bool,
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
        let shown = if self.older { list.notifications.len() } else { list.notifications.len().min(NEWEST) };
        for note in &list.notifications[..shown] {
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
        if shown < list.notifications.len() {
            items.push(Item::Chips(vec![Chip::new("Show older", Press::Notes(Do::Older))]));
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
        "titles" => ("New titles", "When new movies, albums, books and the like are there."),
        "downloads" => ("Copies for your devices", "When a copy for one of your devices is ready, or could not be made."),
        "invites" => ("Invites to watch together", "When someone invites you to watch with them."),
        "signins" => ("New sign-ins", "When a new device signs in as you."),
        "episodes" => ("New episodes", "When new episodes of a show you can watch are there."),
        "recordings" => ("Recordings", "When a recording you set up is finished, or fails."),
        "requests" => ("Requests for titles", "When someone asks for a title, or one you asked for is answered or here."),
        "people" => ("From people here", "What someone here sent you, or did for you."),
        "scans" => ("Failed scans", "When looking through a library stops on an error."),
        "weekly" => ("A weekly letter", "On Friday evening: what is new this week, and what you are part way through."),
        "modules" => ("Module updates", "When modules you have get new versions."),
        "server" => ("Server updates", "When a new version of the server is out."),
        "messages" => ("Messages of modules", "What an installed module has to say."),
        other => return (other.to_owned(), ""),
    };
    (name.to_owned(), about)
}

/// What quiet hours start as where the person never set any, as on the web.
const NIGHT: (&str, &str) = ("22:00", "07:00");
/// The times offered for when they begin and end. Any others are set on the web.
const BEGINS: [&str; 4] = ["21:00", "22:00", "23:00", "00:00"];
const ENDS: [&str; 4] = ["06:00", "07:00", "08:00", "09:00"];

/// Quiet hours, the locked screen and this device, as a server with those has them. `zone`: this device's time zone,
/// whose clock the quiet hours go by once they are changed here.
fn more_items(more: &Value, zone: Option<&str>, idle: bool, items: &mut Vec<Item>) {
    let person = &more["person"];
    let put = |device: bool, value: Value| Press::Notes(Do::Put(device, value));
    let switch = |items: &mut Vec<Item>, label: &str, on: bool, press: Press| {
        items.push(Item::Switch { label: label.into(), on, press, works: idle });
    };
    // A person who never set any has none at the server: they are offered off, where the device knows its clock.
    let unset = || {
        let (from, to) = NIGHT;
        let quiet = serde_json::json!({ "on": false, "from": from, "to": to, "letUrgent": true });
        quiet.as_object().filter(|_| person.is_object() && zone.is_some()).cloned()
    };
    if let Some(mut quiet) = person["quietHours"].as_object().cloned().or_else(unset) {
        if let Some(zone) = zone {
            quiet.insert("timeZone".into(), zone.into());
        }
        let on = |key: &str| quiet.get(key).and_then(Value::as_bool) == Some(true);
        let with = |key: &str, to: Value| {
            let mut quiet = quiet.clone();
            quiet.insert(key.into(), to);
            serde_json::json!({ "quietHours": quiet })
        };
        let time = |key: &str| quiet.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let flip = |key: &str| put(false, with(key, (!on(key)).into()));
        switch(items, &format!("Quiet from {} to {}", time("from"), time("to")), on("on"), flip("on"));
        if on("on") {
            switch(items, "Urgent ones still come through", on("letUrgent"), flip("letUrgent"));
            for (words, key, times) in [("Quiet begins", "from", BEGINS), ("Quiet ends", "to", ENDS)] {
                let now = time(key);
                let chips = times.iter().map(|one| {
                    let label = if *one == now { format!("✓ {one}") } else { (*one).to_owned() };
                    Chip::new(label, put(false, with(key, (*one).into()))).works(idle)
                });
                items.push(Item::Text(words.into(), Tone::Quiet));
                items.push(Item::Chips(chips.collect()));
            }
        }
    }
    let device = &more["device"];
    if let Some(on) = device["on"].as_bool() {
        switch(items, "Notify this device", on, put(true, serde_json::json!({ "on": !on })));
        let muted: Vec<&str> = device["muted"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        for choice in person["choices"].as_array().into_iter().flatten() {
            let Some(kind) = choice["kind"].as_str().filter(|_| choice["on"].as_bool() == Some(true)) else { continue };
            let quiet = muted.contains(&kind);
            let mut next: Vec<&str> = muted.iter().copied().filter(|one| *one != kind).collect();
            if !quiet {
                next.push(kind);
            }
            let label = format!("{}: only in the bell here", kind_words(kind).0);
            switch(items, &label, quiet, put(true, serde_json::json!({ "muted": next })));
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
        // A phone or a tablet also looks while the app is closed, when the system lets it; a television never does.
        let words = if cfg!(target_os = "android") {
            "Shown by the system, also while the app is closed. Nobody but your server is asked about them."
        } else if cfg!(any(target_os = "ios", target_os = "visionos")) {
            "Shown by the system. While the app is closed it looks now and then, when the system lets it. Nobody but \
             your server is asked about them."
        } else {
            "Shown by the system, while the app is open. Nobody but your server is asked about them."
        };
        items.push(Item::Text(words.into(), Tone::Quiet));
        #[cfg(target_os = "android")]
        if (shows.server || shows.downloads) && crate::system::android::notices_off() {
            let words = "Notifications are off for this app. Turn them on in the system's settings for this app.";
            items.push(Item::Text(words.into(), Tone::Quiet));
        }
        // Apple's systems, where the person said no: nothing would arrive, and only its settings change that.
        if (shows.server || shows.downloads) && system::permission() == Some("denied") {
            let words = "Notifications are off for this app. Turn them on in the system's settings for this app.";
            items.push(Item::Text(words.into(), Tone::Quiet));
        }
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
        more_items(more, jiff::tz::TimeZone::system().iana_name(), idle, &mut items);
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

    /// What came: those that are new or changed. `told`: the version known before, if this device ever asked; the
    /// first time nothing is shown, as none of it just happened. Gives them and what to ask from next time.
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
        let mut fresh = Vec::new();
        for note in changes.notifications {
            if note.read || over(note.expires_at.as_deref()) {
                continue;
            }
            self.open.insert(note.id, note.expires_at.clone());
            if told.is_some() {
                fresh.push(note);
            }
        }
        (fresh, Some(changes.version))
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
fn the_invitations_page_is_known_with_or_without_its_waiting_query() {
    assert!(is_invited(Some("/settings/p2p")));
    assert!(is_invited(Some("/settings/p2p?waiting")));
    assert!(!is_invited(Some("/settings/p2pish")));
    assert!(!is_invited(None));
}

    #[test]
    fn only_the_servers_own_pages_are_opened() {
        let note = |link: &str| Note {
            id: 1,
            title: "A".into(),
            body: None,
            read: false,
            link: Some(link.into()),
            created_at: String::new(),
            kind: "server".into(),
            urgent: false,
            show: "alert".into(),
            lock_title: None,
            count: 1,
            expires_at: None,
            actions: Vec::new(),
        };
        assert_eq!(note("/item/3").page(), Some("/item/3"));
        assert_eq!(note("https://example.com").page(), None);
        assert!(!note("/item/3").matters() && note(DRIVE_FULL).matters());
        // Over a film only that one is left, by itself.
        let mut cards = cards::Cards::default();
        let full = Note { id: 2, ..note(DRIVE_FULL) };
        cards.offer(&[note("/item/3"), full.clone(), Note { id: 3, ..note("/item/4") }]);
        cards.during_film();
        assert_eq!(cards.show().map(|(card, _)| card.ids.clone()), Some(vec![full.id]));
    }

    #[test]
    fn quiet_at_night_can_be_turned_on_where_it_was_never_set() {
        let shown = |more: Value, zone| {
            let mut items = Vec::new();
            more_items(&more, zone, true, &mut items);
            items
        };
        let never = serde_json::json!({"person": {"choices": []}, "device": {}});
        let items = shown(never.clone(), Some("Europe/Berlin"));
        let Some(Item::Switch { label, on: false, press: Press::Notes(Do::Put(false, change)), .. }) = items.first() else {
            panic!("a switch, off");
        };
        assert_eq!(label, "Quiet from 22:00 to 07:00");
        let quiet = serde_json::json!({"on": true, "from": "22:00", "to": "07:00", "letUrgent": true,
            "timeZone": "Europe/Berlin"});
        assert_eq!(change["quietHours"], quiet);
        // Times are offered once it is on.
        assert_eq!(items.len(), 1);
        let set = serde_json::json!({"person": {"quietHours": quiet}, "device": {}});
        let presses = shown(set, Some("Europe/Paris")).into_iter().filter_map(|item| match item {
            Item::Chips(chips) => Some(chips.len()),
            _ => None,
        });
        assert_eq!(presses.collect::<Vec<_>>(), [BEGINS.len(), ENDS.len()]);
        // Without a clock of its own, or a server with choices, nothing is made up.
        assert!(shown(never, None).is_empty());
        assert!(shown(serde_json::json!({"person": null, "device": {}}), Some("Europe/Berlin")).is_empty());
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
