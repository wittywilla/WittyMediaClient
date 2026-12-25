//! Photos in the order they were taken, by month: what the timeline draws and the viewer goes through. Only the months
//! that were looked at are here.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;

/// Which photos of a library.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Favorites,
    Album(i64),
    Folder(String),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Month {
    /// The year times 100 and the month; 0 for photos that don't say when.
    pub ym: i64,
    pub count: usize,
}

/// A photo or a clip, as a grid shows it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Shot {
    pub id: i64,
    pub title: String,
    pub kind: String,
    pub favorite: bool,
}

/// What a photo's file says of it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Detail {
    pub kind: String,
    /// In milliseconds since 1970, as the camera's own clock had it.
    pub taken_at: i64,
    pub width: i64,
    pub height: i64,
    pub raw: bool,
    pub favorite: bool,
    pub file_name: String,
    pub folder: String,
    pub size_bytes: i64,
    pub make: String,
    pub model: String,
    pub lens: String,
    pub exposure: String,
    pub f_number: f64,
    pub iso: f64,
    pub focal_mm: f64,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub alt: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Album {
    pub id: i64,
    pub library_id: i64,
    pub owner_id: String,
    pub owner: String,
    pub name: String,
    pub description: String,
    pub shared: bool,
    pub count: usize,
    pub cover_id: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Folder {
    pub folder: String,
    pub count: usize,
    pub cover_id: i64,
}

/// Photos that were taken near each other.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Place {
    pub lat: f64,
    pub lon: f64,
    pub count: usize,
    pub cover_id: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roll {
    pub library: String,
    pub filter: Filter,
    pub months: Vec<Month>,
    /// The months that are here, by their place in `months`.
    pub loaded: BTreeMap<usize, Vec<Shot>>,
    pub asked: HashSet<usize>,
}

/// What is beside a photo.
#[derive(Clone, Debug, PartialEq)]
pub enum Beside {
    Shot(Shot),
    /// It is in a month that isn't here yet.
    Month(usize),
    /// There is none.
    End,
}

impl Roll {
    fn find(&self, id: &str) -> Option<(usize, usize)> {
        self.loaded
            .iter()
            .find_map(|(month, shots)| shots.iter().position(|shot| shot.id.to_string() == id).map(|at| (*month, at)))
    }

    pub fn shot(&self, id: &str) -> Option<&Shot> {
        let (month, at) = self.find(id)?;
        self.loaded.get(&month)?.get(at)
    }

    /// The photo after another, or before it. `None` when the photo isn't one of these.
    pub fn beside(&self, id: &str, on: bool) -> Option<Beside> {
        let (mut month, at) = self.find(id)?;
        let next = if on { Some(at + 1) } else { at.checked_sub(1) };
        if let Some(shot) = next.and_then(|at| self.loaded.get(&month)?.get(at)) {
            return Some(Beside::Shot(shot.clone()));
        }
        loop {
            let Some(next) = (if on { Some(month + 1) } else { month.checked_sub(1) }) else {
                return Some(Beside::End);
            };
            if next >= self.months.len() {
                return Some(Beside::End);
            }
            month = next;
            let Some(shots) = self.loaded.get(&month) else { return Some(Beside::Month(month)) };
            // A month whose photos have all gone is passed over.
            if let Some(shot) = if on { shots.first() } else { shots.last() } {
                return Some(Beside::Shot(shot.clone()));
            }
        }
    }

    /// Any other photo of the months that are here: `chance` picks it.
    pub fn any(&self, not: &str, chance: u64) -> Option<Shot> {
        let others: Vec<&Shot> =
            self.loaded.values().flatten().filter(|shot| shot.kind != "video" && shot.id.to_string() != not).collect();
        let at = usize::try_from(chance % others.len().max(1) as u64).unwrap_or(0);
        others.get(at).map(|shot| (*shot).clone())
    }

    pub fn like(&mut self, id: &str, on: bool) {
        for shot in self.loaded.values_mut().flatten() {
            if shot.id.to_string() == id {
                shot.favorite = on;
            }
        }
    }
}

/// The month a time is in, as the server counts them.
pub fn month_of(millis: i64) -> i64 {
    let (year, month, _) = date_of(millis);
    if millis == 0 { 0 } else { year * 100 + month }
}

/// The year, month and day of a time.
pub fn date_of(millis: i64) -> (i64, i64, i64) {
    // Days to a date, by eras of 400 years that start in March.
    let days = millis.div_euclid(86_400_000) + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let part = (5 * rest + 2) / 153;
    let month = if part < 10 { part + 3 } else { part - 9 };
    (year + era * 400 + i64::from(month <= 2), month, rest - (153 * part + 2) / 5 + 1)
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn month_name(ym: i64) -> String {
    let name = usize::try_from(ym % 100 - 1).ok().and_then(|at| MONTHS.get(at));
    name.map_or_else(|| "No date".to_owned(), |name| format!("{name} {}", ym / 100))
}

/// A time as a person reads it.
pub fn taken(millis: i64) -> String {
    let (year, month, day) = date_of(millis);
    let minutes = millis.div_euclid(60_000).rem_euclid(1440);
    let name = MONTHS.get(month as usize - 1).copied().unwrap_or_default();
    format!("{day} {name} {year}, {:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_in_its_month() {
        assert_eq!(date_of(0), (1970, 1, 1));
        assert_eq!(date_of(1_709_208_000_000), (2024, 2, 29));
        assert_eq!(month_of(1_709_208_000_000), 202_402);
        assert_eq!(month_name(202_402), "February 2024");
        assert_eq!(month_name(0), "No date");
    }

    #[test]
    fn going_on_asks_for_the_month_that_isnt_here_and_stops_at_the_end() {
        let shot = |id| Shot { id, ..Shot::default() };
        let mut roll = Roll {
            months: vec![Month { ym: 2, count: 2 }, Month { ym: 1, count: 1 }],
            loaded: BTreeMap::from([(0, vec![shot(1), shot(2)])]),
            ..Roll::default()
        };
        assert_eq!(roll.beside("1", true), Some(Beside::Shot(shot(2))));
        assert_eq!(roll.beside("1", false), Some(Beside::End));
        assert_eq!(roll.beside("2", true), Some(Beside::Month(1)));
        roll.loaded.insert(1, vec![shot(3)]);
        assert_eq!(roll.beside("2", true), Some(Beside::Shot(shot(3))));
        assert_eq!(roll.beside("3", true), Some(Beside::End));
        assert_eq!(roll.beside("9", true), None);
    }
}
