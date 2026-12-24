//! Where the viewer got to, kept as a film played from a file is. Only the disc's main film saves its place, so
//! menus, trailers and extras save nothing. On a disc of a series each episode that is a title of its own keeps a
//! place of its own, as one episode's end would otherwise mark the whole disc watched.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// How often the place is kept while a title plays.
const EVERY: Duration = Duration::from_secs(10);
/// The first seconds are a stream still finding its place.
const SETTLED: f64 = 5.0;
/// The most episodes the server takes.
const MOST: usize = 99;

/// One place to tell the server of.
#[derive(Debug, PartialEq)]
pub struct Save {
    /// The title, when it is an episode that keeps a place of its own.
    pub episode: Option<i64>,
    pub body: Value,
}

struct Held {
    ttn: i64,
    length: f64,
    at: f64,
}

#[derive(Default)]
pub struct Place {
    /// The episodes that keep a place each, in viewing order. `None` until the module has said, so that an episode
    /// is never taken for the film.
    series: Option<Vec<i64>>,
    held: Option<Held>,
    sent: f64,
    /// When the held place is next to be kept.
    due: Option<Instant>,
}

impl Place {
    /// The episodes the module ranked. One title, or parts of one title, are the film's.
    pub fn ranked(&mut self, episodes: &[i64]) {
        let mut own = Vec::new();
        for &ttn in episodes {
            if !own.contains(&ttn) {
                own.push(ttn);
            }
        }
        if own.len() < 2 {
            own.clear();
        }
        own.truncate(MOST);
        self.series = Some(own);
    }

    /// Looks at what plays: the title, its length and where it is. Says what is to be kept now.
    pub fn look(
        &mut self,
        playing: Option<(i64, f64, f64)>,
        main: Option<i64>,
        going: bool,
        now: Instant,
    ) -> Option<Save> {
        let kept = |ttn: i64| {
            self.series.as_ref().is_some_and(|series| series.contains(&ttn) || main == Some(ttn))
        };
        let playing = playing.filter(|(ttn, length, _)| *length > 0.0 && kept(*ttn));
        // Another title, or a menu: what was held is kept before it is forgotten.
        if self.held.as_ref().is_some_and(|held| playing.is_none_or(|(ttn, ..)| ttn != held.ttn)) {
            let last = self.take();
            self.held = None;
            self.sent = 0.0;
            self.due = None;
            return last;
        }
        let (ttn, length, at) = playing?;
        if at < SETTLED {
            return None;
        }
        self.held = Some(Held { ttn, length, at });
        let due = *self.due.get_or_insert(now + EVERY);
        if going && now < due {
            return None;
        }
        self.due = Some(now + EVERY);
        self.take()
    }

    /// The held place, unless the server has it already.
    pub fn take(&mut self) -> Option<Save> {
        let held = self.held.as_ref().filter(|held| held.at != self.sent)?;
        self.sent = held.at;
        let position = (held.at * 1000.0).round() as i64;
        let series = self.series.as_deref().filter(|series| series.contains(&held.ttn));
        Some(match series {
            Some(series) => Save {
                episode: Some(held.ttn),
                body: json!({
                    "positionMs": position,
                    "runtimeMs": ((held.length * 1000.0).round() as i64).max(1),
                    "episodes": series,
                }),
            },
            // The last minute or 95% counts as the end: credits aren't watched.
            None if held.at >= held.length - 60.0 || held.at / held.length >= 0.95 => {
                Save { episode: None, body: json!({"positionMs": position, "watched": true}) }
            }
            None => Save { episode: None, body: json!({"positionMs": position}) },
        })
    }

    /// When to look again while a title plays.
    pub const fn due(&self) -> Option<Instant> {
        self.due
    }
}
