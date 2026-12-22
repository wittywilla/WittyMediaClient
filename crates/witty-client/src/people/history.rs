//! What an account has watched, day by day: one's own, or that of somebody this person looks after.

use serde::Deserialize;

use super::{Do, limits};
use crate::settings::{Chip, Item, Press, Tile, Tone};

/// How many days back can be looked at.
const DAYS: [(i32, &str); 3] = [(7, "7 days"), (30, "30 days"), (365, "A year")];
pub const FIRST: i32 = DAYS[0].0;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub day: String,
    pub item_id: String,
    pub title: String,
    #[serde(default)]
    pub show: Option<String>,
    #[serde(default)]
    pub seconds: f64,
}

/// What the server answers: some of it, and where the rest starts.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Part {
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub next: Option<String>,
}

/// What is asked for. `whose`: an account that is looked after; `None` is one's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub whose: Option<String>,
    pub days: i32,
    pub cursor: Option<String>,
}

impl Want {
    pub fn path(whose: Option<&str>) -> String {
        whose.map_or_else(|| "/api/v2/me/history".to_owned(), |id| format!("/api/v2/accounts/{}/history", coded(id)))
    }

    pub fn address(&self) -> String {
        let mut to = format!("{}?days={}&limit=50", Self::path(self.whose.as_deref()), self.days);
        if let Some(cursor) = &self.cursor {
            to.push_str("&cursor=");
            to.push_str(&coded(cursor));
        }
        to
    }
}

fn coded(word: &str) -> String {
    url::form_urlencoded::byte_serialize(word.as_bytes()).collect()
}

/// What is on the page. `part`: `None` while it is asked for.
pub fn items(part: Option<&Part>, failed: Option<&str>, days: i32, asked: bool, idle: bool) -> Vec<Item> {
    let press = |what: Do| Press::People(what);
    let choices = DAYS.iter().map(|(many, words)| Chip::new(*words, press(Do::HistoryDays(*many))).chosen(*many == days));
    let mut items = vec![Item::Chips(choices.collect())];
    if let Some(words) = failed {
        items.push(Item::Text(words.to_owned(), Tone::Bad));
        items.push(Item::Chips(vec![Chip::new("Try again", press(Do::HistoryDays(days)))]));
        return items;
    }
    let Some(part) = part else {
        items.push(Item::Text("Loading…".into(), Tone::Quiet));
        return items;
    };
    if part.entries.is_empty() {
        items.push(Item::Text("Nothing was watched in these days.".into(), Tone::Quiet));
    }
    let mut day = "";
    for entry in &part.entries {
        if entry.day != day {
            day = &entry.day;
            items.push(Item::Heading(called(day)));
        }
        items.push(Item::Tile(Tile {
            icon: crate::settings_icons::named("Activity"),
            tint: "#0a6fb8".into(),
            label: entry.title.clone(),
            value: length(entry.seconds),
            detail: entry.show.clone().unwrap_or_default(),
            press: Some(Press::Route(format!("/item/{}", coded(&entry.item_id)))),
            ..Tile::default()
        }));
    }
    if part.next.is_some() {
        items.push(Item::Chips(vec![Chip::new("Show more", press(Do::HistoryMore)).works(idle)]));
    }
    if asked {
        items.push(Item::Text("All of the history is deleted, not only these days. This can't be undone.".into(), Tone::Bad));
        items.push(Item::Chips(vec![
            Chip::new("Delete the history", press(Do::HistoryClearGo)).danger().works(idle),
            Chip::new("Keep it", press(Do::HistoryClear(false))),
        ]));
    } else {
        items.push(Item::Chips(vec![Chip::new("Delete the history…", press(Do::HistoryClear(true))).danger().works(idle)]));
    }
    items
}

/// A day as people say it. One that can't be read stays as the server has it.
pub(super) fn called(day: &str) -> String {
    day.parse::<jiff::civil::Date>().map_or_else(|_| day.to_owned(), |day| day.strftime("%A %-d %B %Y").to_string())
}

fn length(seconds: f64) -> String {
    match (seconds.max(0.0) / 60.0) as i32 {
        0 => "Less than a minute".to_owned(),
        minutes => limits::length(minutes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_s_own_and_another_s_are_asked_for_at_their_own_places() {
        let mine = Want { whose: None, days: 7, cursor: None };
        assert_eq!(mine.address(), "/api/v2/me/history?days=7&limit=50");
        let theirs = Want { whose: Some("4".into()), days: 30, cursor: Some("a&b".into()) };
        assert_eq!(theirs.address(), "/api/v2/accounts/4/history?days=30&limit=50&cursor=a%26b");
    }

    #[test]
    fn deleting_it_is_asked_about_first() {
        let has = |asked| {
            items(Some(&Part::default()), None, FIRST, asked, true).iter().any(|item| {
                matches!(item, Item::Chips(chips) if chips.iter().any(|chip| chip.press == Press::People(Do::HistoryClearGo)))
            })
        };
        assert!(!has(false));
        assert!(has(true));
    }
}
