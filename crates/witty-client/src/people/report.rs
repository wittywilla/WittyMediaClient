//! What a profile with limits watched and was refused lately, for whoever looks after it (`/accounts/{id}/activity`):
//! the days newest first, each with its screen time. The server keeps it for limited profiles only and says so for others.

use std::collections::BTreeMap;

use jiff::tz::TimeZone;
use witty_client_api::types::{Activity, RefusedKind, RefusedRequest, ScreenTimeReason};

use super::limits::{self, FEATURES};
use super::{Do, EXTRA, history, when};
use crate::settings::{Chip, Item, Press, Tile, Tone};

/// How many days are asked for, today included.
pub const DAYS: i32 = 14;

/// What one day had.
#[derive(Default)]
struct Day<'a> {
    used: i64,
    extra: i64,
    watched: Vec<&'a witty_client_api::types::WatchedTitle>,
    refused: Vec<&'a RefusedRequest>,
}

/// The day something happened, on this device's calendar.
fn day_of(at: &str, zone: TimeZone) -> String {
    at.parse::<jiff::Timestamp>().map_or_else(|_| at.to_owned(), |at| at.to_zoned_datetime(zone).date().to_string())
}

fn by_day(report: &Activity, zone: &TimeZone) -> BTreeMap<String, Vec<usize>> {
    let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (at, one) in report.refused.iter().enumerate() {
        found.entry(day_of(&one.at, zone.clone())).or_default().push(at);
    }
    found
}

fn minutes(seconds: i64) -> String {
    match i32::try_from(seconds.max(0) / 60).unwrap_or(i32::MAX) {
        0 => "less than a minute".to_owned(),
        minutes => limits::length(minutes),
    }
}

/// What was refused, in words.
fn refused_words(one: &RefusedRequest) -> String {
    let words = match one.kind {
        RefusedKind::Title => {
            format!("Asked for a hidden title: {}", one.title.as_deref().unwrap_or("one that has gone"))
        }
        RefusedKind::Feature => {
            let what = one.feature.as_ref().and_then(|feature| FEATURES.iter().find(|(known, _)| known == feature));
            format!(
                "Tried something that is turned off: {}",
                what.map_or("something newer than this app", |(_, words)| *words)
            )
        }
        RefusedKind::Time => {
            let why = match one.reason {
                Some(ScreenTimeReason::Allowance) => "the day's time was used up",
                Some(ScreenTimeReason::Bedtime) => "it was past bedtime",
                Some(ScreenTimeReason::Early) => "it was too early",
                Some(ScreenTimeReason::Episodes) => "the day's episodes were used up",
                _ => "watching wasn't allowed",
            };
            format!("Tried to play when time was up: {why}")
        }
        RefusedKind::Unknown => "Was refused something".to_owned(),
    };
    if one.times > 1 { format!("{words} ({} times)", one.times) } else { words }
}

/// What is on the page. `report`: `None` while it is asked for.
pub fn items(report: Option<&Activity>, failed: Option<&str>, asked: bool, idle: bool) -> Vec<Item> {
    let press = |what: Do| Press::People(what);
    let quiet = |words: &str| Item::Text(words.to_owned(), Tone::Quiet);
    if let Some(words) = failed {
        return vec![
            Item::Text(words.to_owned(), Tone::Bad),
            Item::Chips(vec![Chip::new("Try again", press(Do::ReportAgain))]),
        ];
    }
    let Some(report) = report else { return vec![quiet("Loading…")] };
    let mut items = vec![quiet("The last two weeks. Kept only for profiles with limits; they can't see or clear it.")];
    items.push(Item::Heading("More time today".into()));
    items.push(Item::Chips(
        EXTRA
            .iter()
            .map(|some| Chip::new(format!("{} more", limits::length(*some)), press(Do::Extra(*some))).works(idle))
            .collect(),
    ));
    let zone = TimeZone::system();
    let mut days: BTreeMap<String, Day<'_>> = BTreeMap::new();
    for one in &report.days {
        let day = days.entry(one.day.clone()).or_default();
        (day.used, day.extra) = (one.used_seconds, one.extra_seconds);
    }
    for one in &report.watched {
        days.entry(one.day.clone()).or_default().watched.push(one);
    }
    for (day, places) in by_day(report, &zone) {
        days.entry(day).or_default().refused.extend(places.into_iter().map(|at| &report.refused[at]));
    }
    if days.is_empty() {
        items.push(quiet("Nothing has been written down yet."));
    }
    for (day, had) in days.iter().rev() {
        items.push(Item::Heading(history::called(day)));
        let extra = if had.extra > 0 { format!(", with {} extra given", minutes(had.extra)) } else { String::new() };
        items.push(quiet(&format!("{} of screen time{extra}.", minutes(had.used))));
        for one in &had.watched {
            items.push(Item::Tile(Tile {
                icon: crate::settings_icons::named("Activity"),
                tint: "#0a6fb8".into(),
                label: one.title.clone(),
                value: minutes(one.seconds),
                detail: one.show.clone().unwrap_or_default(),
                ..Tile::default()
            }));
        }
        for one in &had.refused {
            items.push(Item::Tile(Tile {
                icon: crate::settings_icons::named("Bell"),
                tint: "#c9302f".into(),
                label: refused_words(one),
                detail: when::clock(&one.at, zone.clone()).unwrap_or_default(),
                ..Tile::default()
            }));
        }
    }
    if asked {
        items.push(Item::Text(
            "What they watched and what was refused is forgotten. Today's screen time stays.".into(),
            Tone::Bad,
        ));
        items.push(Item::Chips(vec![
            Chip::new("Clear it", press(Do::ReportClearGo)).danger().works(idle),
            Chip::new("Keep it", press(Do::ReportClear(false))),
        ]));
    } else {
        items
            .push(Item::Chips(vec![Chip::new("Clear the report…", press(Do::ReportClear(true))).danger().works(idle)]));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Activity {
        serde_json::from_value(serde_json::json!({
            "screenTime": {"allowed": true, "usedSeconds": 0, "extraSeconds": 0},
            "days": [{"day": "2030-01-02", "usedSeconds": 600, "extraSeconds": 900}],
            "watched": [{"day": "2030-01-01", "itemId": "1", "title": "A title", "seconds": 120, "at": "2030-01-01T12:00:00Z"}],
            "refused": [{"kind": "time", "reason": "bedtime", "times": 2, "at": "2030-01-02T12:00:00Z"}],
        }))
        .unwrap()
    }

    #[test]
    fn the_newest_day_comes_first_and_clearing_is_asked_about() {
        let report = report();
        let shown = items(Some(&report), None, false, true);
        let headings: Vec<&str> = shown
            .iter()
            .filter_map(|item| if let Item::Heading(words) = item { Some(words.as_str()) } else { None })
            .collect();
        assert_eq!(headings, ["More time today", &history::called("2030-01-02"), &history::called("2030-01-01")]);
        assert_eq!(refused_words(&report.refused[0]), "Tried to play when time was up: it was past bedtime (2 times)");
        let goes = |asked| {
            items(Some(&report), None, asked, true).iter().any(|item| {
                matches!(item, Item::Chips(chips) if chips.iter().any(|chip| chip.press == Press::People(Do::ReportClearGo)))
            })
        };
        assert!(!goes(false));
        assert!(goes(true));
    }
}
