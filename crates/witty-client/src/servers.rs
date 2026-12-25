//! The servers this device has used ("Used before"), and the rules that keep the list honest: one entry for one server
//! whatever address it is at, when each was last reached, which haven't been for a while. What is kept for each server
//! (its sign-in, its last profile) is in a folder of its own: see `keep`.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FILE: &str = "servers.json";
/// How many servers are remembered. The oldest gives way to a new one past this.
pub const LIMIT: usize = 8;
/// A remembered server is marked "Not reached lately" after this long.
pub const STALE_DAYS: u64 = 90;
/// What "Remove servers not reached for…" offers, in days.
pub const PERIODS: [u64; 4] = [30, 90, 180, 365];
const DAY: u64 = 86_400_000;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Saved {
    pub url: String,
    pub name: String,
    /// The identity the server proved: 32 hexadecimal digits, or nothing for one that hasn't yet.
    #[serde(default)]
    pub id: String,
    /// When it was last reached, in milliseconds since 1970; 0 when that wasn't known.
    #[serde(default)]
    pub last_seen: u64,
    /// What it is called on this device, when somebody gave it another name than its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub called: String,
    /// Its name in the colours its owner gave it, and its mark, as the server last sent them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<witty_screens::ServerName>,
}

impl Saved {
    /// What it is called on the screen: the name given here, its own, or where it is.
    pub fn shown(&self) -> String {
        [&self.called, &self.name]
            .into_iter()
            .find(|name| !name.trim().is_empty())
            .map_or_else(|| crate::address::host_of(&self.url), |name| name.trim().to_owned())
    }
}

/// How a server is connected, as far as the app knows without asking anything more. It is said wherever a server
/// appears, and it is decided in one place: `Client::reach_now`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Heard on this network just now.
    AtHome,
    /// Connected from away, straight to the server.
    Direct,
    /// Connected from away, through a relay.
    Relayed,
    /// This device holds a private connection to it, or is using one on the same network.
    Private,
    /// It has an address of the internet, which works at home and away alike.
    Web,
    /// It didn't answer when it was last asked.
    Offline,
    Unknown,
}

impl Reach {
    /// What is said of it, if anything is.
    pub const fn words(self) -> Option<&'static str> {
        match self {
            Self::AtHome => Some("At home"),
            Self::Direct => Some("Connected from away"),
            Self::Relayed => Some("Connected through a relay"),
            Self::Private => Some("Private connection"),
            Self::Web => Some("Web address"),
            Self::Offline => Some("Offline"),
            Self::Unknown => None,
        }
    }

    /// What a connection that is in use says of its server. Nothing while it is still being made.
    pub const fn live(path: witty_away::Path) -> Option<Self> {
        match path {
            witty_away::Path::Local => Some(Self::Private),
            witty_away::Path::Direct => Some(Self::Direct),
            witty_away::Path::Relayed => Some(Self::Relayed),
            witty_away::Path::Offline => Some(Self::Offline),
            witty_away::Path::Connecting => None,
        }
    }
}

/// The state of a server used before. `heard` is what is on the network now, by id and address; `away`, that there is
/// a way to it from away; `down`, that it didn't answer at the address it is kept by. That address is the one at home,
/// so its silence says nothing of one that has moved, or that is reached from away.
pub fn reach_of<'a>(
    saved: &Saved,
    heard: impl IntoIterator<Item = (&'a str, &'a str)>,
    away: bool,
    down: bool,
) -> Reach {
    let found = heard.into_iter().find(|(id, url)| {
        // Anyone can say they are a server: one that is known over HTTPS isn't found over plain HTTP.
        *url == saved.url || (!saved.id.is_empty() && *id == saved.id && crate::keep::may_carry(&saved.url, url))
    });
    match found {
        Some((_, url)) if !(down && url == saved.url) => Reach::AtHome,
        Some(_) => Reach::Offline,
        None if !down && saved.url.starts_with("https://") && !crate::address::at_home(&saved.url) => Reach::Web,
        None if away => Reach::Private,
        None if down => Reach::Offline,
        None => Reach::Unknown,
    }
}

/// The same server: by the identity it proved, or the address it is at.
fn same(a: &Saved, b: &Saved) -> bool {
    a.url == b.url || (!a.id.is_empty() && a.id == b.id)
}

#[derive(Default, Debug, PartialEq)]
pub struct Book {
    list: Vec<Saved>,
}

/// What came of remembering a server: the entries that gave way to it, whose kept things go with them.
#[derive(Default, Debug, PartialEq)]
pub struct Gone {
    pub entries: Vec<Saved>,
}

impl Book {
    pub fn load(folder: &Path) -> Self {
        let list = std::fs::read(folder.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let mut book = Self { list: list.unwrap_or_default() };
        book.tidy();
        book
    }

    pub fn save(&self, folder: &Path) {
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(folder)?;
            let part = folder.join(format!("{FILE}.part"));
            std::fs::write(&part, serde_json::to_vec(&self.list)?)?;
            std::fs::rename(part, folder.join(FILE))
        };
        if let Err(error) = write() {
            log::warn!("The list of servers wasn't kept: {error}");
        }
    }

    pub fn list(&self) -> &[Saved] {
        &self.list
    }

    /// The server used last.
    pub fn latest(&self) -> Option<&Saved> {
        self.list.first()
    }

    /// Entries for one server become one, the one nearer the top standing, and the list is no longer than it may be.
    fn tidy(&mut self) {
        let mut kept: Vec<Saved> = Vec::new();
        for entry in std::mem::take(&mut self.list) {
            match kept.iter_mut().find(|known| same(known, &entry)) {
                Some(known) => {
                    if known.id.is_empty() {
                        known.id = entry.id;
                    }
                    known.last_seen = known.last_seen.max(entry.last_seen);
                }
                None => kept.push(entry),
            }
        }
        kept.truncate(LIMIT);
        self.list = kept;
    }

    /// A server that was just reached goes first, stamped with now, taking the place of the entry for the same server
    /// and what that entry knew that this doesn't. The entries that fall off the end, or were for the same server at
    /// another address, are returned: what was kept for them goes.
    pub fn remember(&mut self, mut server: Saved, now: u64) -> Gone {
        server.last_seen = now;
        let mut gone = Vec::new();
        self.list.retain(|old| {
            if !same(old, &server) {
                return true;
            }
            if server.id.is_empty() {
                server.id.clone_from(&old.id);
            }
            if server.name.trim().is_empty() {
                server.name.clone_from(&old.name);
            }
            if server.look.is_none() {
                server.look.clone_from(&old.look);
            }
            if server.called.is_empty() {
                server.called.clone_from(&old.called);
            }
            if old.url != server.url {
                gone.push(old.clone());
            }
            false
        });
        self.list.insert(0, server);
        gone.extend(self.list.split_off(self.list.len().min(LIMIT)));
        Gone { entries: gone }
    }

    /// Puts back a server that was taken off, in the place its last time of being reached gives it, and no longer than the
    /// list may be.
    pub fn restore(&mut self, server: Saved) {
        if self.list.iter().any(|known| same(known, &server)) {
            return;
        }
        self.list.push(server);
        self.list.sort_by_key(|server| std::cmp::Reverse(server.last_seen));
        self.list.truncate(LIMIT);
    }

    pub fn remove(&mut self, url: &str) -> Option<Saved> {
        let at = self.list.iter().position(|server| server.url == url)?;
        Some(self.list.remove(at))
    }

    /// The entry of a server that proved this identity, when it is remembered at another address than this one.
    pub fn elsewhere(&self, id: &str, url: &str) -> Option<&Saved> {
        self.list.iter().find(|server| !id.is_empty() && server.id == id && server.url != url)
    }

    /// The server remembered at `from` is at `to` now: its entry says so, and keeps its place.
    pub fn moved(&mut self, from: &str, to: &str) {
        self.list.retain(|server| server.url != to);
        if let Some(server) = self.list.iter_mut().find(|server| server.url == from) {
            to.clone_into(&mut server.url);
        }
    }

    /// Gives the server at an address another name on this device. Nothing goes back to its own.
    pub fn call(&mut self, url: &str, name: &str) {
        if let Some(server) = self.list.iter_mut().find(|server| server.url == url) {
            let name = name.trim();
            server.called = if name == server.name.trim() { String::new() } else { name.to_owned() };
        }
    }

    /// The server at an address looks like this now, and is called so. `true` when that is news.
    pub fn looks(&mut self, url: &str, look: &witty_screens::ServerName) -> bool {
        let Some(server) = self.list.iter_mut().find(|server| server.url == url) else { return false };
        if server.look.as_ref() == Some(look) {
            return false;
        }
        server.look = Some(look.clone());
        if !look.name.trim().is_empty() {
            look.name.trim().clone_into(&mut server.name);
        }
        true
    }

    /// Whether a server has gone unreached for the stale time. One whose time isn't known never counts.
    pub fn stale(server: &Saved, now: u64) -> bool {
        Self::unreached(server, now, STALE_DAYS)
    }

    fn unreached(server: &Saved, now: u64, days: u64) -> bool {
        server.last_seen != 0 && now.saturating_sub(server.last_seen) >= days * DAY
    }

    /// Those a removal for this long would take. One whose time isn't known is never picked on a guess.
    pub fn unreached_list(&self, now: u64, days: u64) -> Vec<Saved> {
        self.list.iter().filter(|server| Self::unreached(server, now, days)).cloned().collect()
    }

    /// How many a removal for this long would take.
    pub fn unreached_count(&self, now: u64, days: u64) -> usize {
        self.list.iter().filter(|server| Self::unreached(server, now, days)).count()
    }

    /// Whether a server is the one used last, where there is more than one.
    pub fn used_last(&self, server: &Saved) -> bool {
        self.list.len() > 1 && self.latest().is_some_and(|last| last.url == server.url && last.last_seen > 0)
    }

    /// The line under a server's name: when it was last reached.
    pub fn reached(server: &Saved, now: u64) -> String {
        if server.last_seen == 0 {
            return String::new();
        }
        match now.saturating_sub(server.last_seen) / DAY {
            0 => "Reached today".to_owned(),
            1 => "Reached yesterday".to_owned(),
            days => format!("Reached {days} days ago"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(url: &str, id: &str) -> Saved {
        Saved { url: url.into(), name: url.into(), id: id.into(), ..Saved::default() }
    }

    #[test]
    fn a_server_that_moved_keeps_its_entry_and_its_place() {
        let mut book = Book::default();
        book.remember(saved("http://a:1", "aa"), 10);
        book.remember(saved("http://b:1", "bb"), 20);
        assert_eq!(book.elsewhere("aa", "http://a:2").map(|old| old.url.as_str()), Some("http://a:1"));
        assert_eq!(book.elsewhere("aa", "http://a:1"), None, "it is where it was");
        assert_eq!(book.elsewhere("cc", "http://a:2"), None);
        assert_eq!(book.elsewhere("", "http://a:2"), None, "one that never proved who it is can't be told");
        book.moved("http://a:1", "http://a:2");
        assert_eq!(book.list().iter().map(|s| s.url.as_str()).collect::<Vec<_>>(), ["http://b:1", "http://a:2"]);
        assert_eq!(book.list()[1].last_seen, 10);
    }

    #[test]
    fn a_name_given_here_stays_when_the_server_moves_or_is_reached_again() {
        let mut book = Book::default();
        book.remember(Saved { name: "Den".into(), ..saved("http://a:1", "aa") }, 10);
        book.call("http://a:1", "  Upstairs ");
        assert_eq!(book.list()[0].shown(), "Upstairs");
        book.remember(Saved { name: "Den".into(), ..saved("http://a:2", "aa") }, 20);
        assert_eq!(book.list()[0].shown(), "Upstairs");
        book.call("http://a:2", "Den");
        assert_eq!((book.list()[0].called.as_str(), book.list()[0].shown().as_str()), ("", "Den"));
    }

    #[test]
    fn the_newest_is_first_and_one_server_is_one_entry_wherever_it_is() {
        let mut book = Book::default();
        book.remember(saved("http://a:1", "aa"), 10);
        book.remember(saved("http://b:1", "bb"), 20);
        assert_eq!(book.list().iter().map(|s| s.url.as_str()).collect::<Vec<_>>(), ["http://b:1", "http://a:1"]);
        // The same server at another address takes its place, and what was kept at the old address goes.
        let gone = book.remember(saved("http://a:2", "aa"), 30);
        assert_eq!(book.list().len(), 2);
        assert_eq!(book.latest().unwrap().url, "http://a:2");
        assert_eq!(gone.entries.len(), 1);
        assert_eq!(gone.entries[0].url, "http://a:1");
        // At the same address nothing moves out.
        assert!(book.remember(saved("http://a:2", "aa"), 40).entries.is_empty());
        assert_eq!(book.list().len(), 2);
    }

    #[test]
    fn what_the_old_entry_knew_is_kept() {
        let mut book = Book::default();
        book.remember(Saved { name: "Den".into(), ..saved("http://a:1", "aa") }, 10);
        book.remember(Saved { name: String::new(), ..saved("http://a:1", "") }, 20);
        let entry = book.latest().unwrap();
        assert_eq!((entry.name.as_str(), entry.id.as_str(), entry.last_seen), ("Den", "aa", 20));
    }

    #[test]
    fn the_list_has_a_limit_and_the_oldest_gives_way() {
        let mut book = Book::default();
        for number in 0..LIMIT + 2 {
            book.remember(saved(&format!("http://h{number}:1"), &format!("{number}")), number as u64 + 1);
        }
        assert_eq!(book.list().len(), LIMIT);
        let gone = book.remember(saved("http://new:1", "new"), 99);
        assert_eq!(gone.entries.len(), 1);
        assert_eq!(gone.entries[0].url, "http://h2:1");
    }

    #[test]
    fn long_unreached_servers_are_marked_and_can_be_removed_but_not_on_a_guess() {
        let now = 1000 * DAY;
        let book = Book {
            list: vec![
                Saved { last_seen: now - DAY, ..saved("http://fresh:1", "1") },
                Saved { last_seen: now - 100 * DAY, ..saved("http://old:1", "2") },
                saved("http://unknown:1", "3"),
            ],
        };
        assert_eq!(Book::reached(&book.list[0], now), "Reached yesterday");
        assert_eq!(Book::reached(&book.list[1], now), "Reached 100 days ago");
        assert_eq!(Book::reached(&book.list[2], now), "");
        assert_eq!(book.unreached_count(now, 30), 1);
        assert_eq!(book.unreached_count(now, 180), 0);
        let old = book.unreached_list(now, 30);
        assert_eq!(old.len(), 1);
        assert_eq!(old[0].url, "http://old:1");
    }

    #[test]
    fn the_one_used_last_says_so_where_there_are_others() {
        let day = 24 * 60 * 60 * 1000;
        let mut book = Book::default();
        book.remember(saved("http://one", "1"), day);
        assert!(!book.used_last(&book.list[0]), "it is the only one");
        book.remember(saved("http://two", "2"), 2 * day);
        assert!(book.used_last(&book.list[0]));
        assert!(!book.used_last(&book.list[1]));
    }

    #[test]
    fn a_name_in_colours_is_kept_when_the_server_is_reached_again() {
        let mut book = Book::default();
        book.remember(saved("http://a:1", "aa"), 10);
        let look = witty_screens::ServerName::plain("Den");
        assert!(book.looks("http://a:1", &look));
        assert!(!book.looks("http://a:1", &look), "nothing new to keep");
        book.remember(saved("http://a:2", "aa"), 20);
        assert_eq!(book.list()[0].look, Some(look));
    }

    #[test]
    fn the_list_is_kept_and_read_back_tidy() {
        let folder = std::env::temp_dir().join(format!("witty-servers-test-{}", std::process::id()));
        let mut book = Book::default();
        book.remember(saved("http://a:1", "aa"), 5);
        book.save(&folder);
        assert_eq!(Book::load(&folder), book);
        // A file with one server twice is read as one.
        std::fs::write(
            folder.join(FILE),
            r#"[{"url":"http://a:1","name":"A","id":"aa"},{"url":"http://a:2","name":"A","id":"aa","last_seen":9}]"#,
        )
        .unwrap();
        let book = Book::load(&folder);
        assert_eq!(book.list().len(), 1);
        assert_eq!(book.list()[0].last_seen, 9);
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[cfg(test)]
mod reach_tests {
    use super::*;

    #[test]
    fn the_name_given_here_is_kept_and_emptying_it_gives_the_own_one_back() {
        let saved = Saved { url: "http://den".into(), name: "Den".into(), ..Saved::default() };
        let mut book = Book { list: vec![saved] };
        book.call("http://den", " Upstairs ");
        let kept = serde_json::to_string(&book.list()[0]).unwrap();
        let back: Saved = serde_json::from_str(&kept).unwrap();
        assert_eq!((back.shown().as_str(), back.name.as_str()), ("Upstairs", "Den"));
        book.call("http://den", "");
        assert_eq!(book.list()[0].shown(), "Den");
    }

    #[test]
    fn a_server_is_at_home_away_offline_or_unknown() {
        let saved = Saved {
            url: "http://home.example".into(),
            name: String::new(),
            id: "0123".into(),
            last_seen: 0,
            called: String::new(),
            look: None,
        };
        let here = [("0123", "http://home.example")];
        let moved = [("0123", "http://moved.example")];
        let other = [("4567", "http://other.example")];
        assert_eq!(reach_of(&saved, here, true, false), Reach::AtHome);
        assert_eq!(reach_of(&saved, here, false, true), Reach::Offline);
        assert_eq!(reach_of(&saved, moved, false, true), Reach::AtHome);
        assert_eq!(reach_of(&saved, other, true, true), Reach::Private);
        assert_eq!(reach_of(&saved, other, false, true), Reach::Offline);
        assert_eq!(reach_of(&saved, other, false, false), Reach::Unknown);
        let web = Saved { url: "https://media.example".into(), ..saved.clone() };
        assert_eq!(reach_of(&web, other, true, false), Reach::Web);
        assert_eq!(reach_of(&web, other, true, true), Reach::Private);
        assert_eq!(reach_of(&web, other, false, true), Reach::Offline);
        let near = Saved { url: "https://192.168.1.20".into(), ..saved };
        assert_eq!(reach_of(&near, other, false, false), Reach::Unknown);
    }
}
