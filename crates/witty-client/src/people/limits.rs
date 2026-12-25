//! What somebody may see and do, as a parent edits it: which choices there are, in words, and what each press makes of
//! the limits. The server keeps them as one whole, so what is saved is what was read with the changes in it.
//!
//! It fails closed. Limits that couldn't be read are never shown as "no limits", and can't be saved over. Limits with
//! something in them this app doesn't know aren't changed from here at all, or saving would drop it. A choice that has
//! no meaning (an empty list of genres to show only) is left out rather than sent.

use witty_client_api::types::{AgeLimit, ChannelLimit, KindAges, LimitFeature, LimitTitles, Limits, TimeRules};

/// The ages offered, with what they are called. No age is no limit.
pub const AGES: [(Option<i32>, &str); 7] = [
    (None, "No age limit"),
    (Some(0), "For everyone"),
    (Some(5), "Little kids, to 5"),
    (Some(7), "Kids, to 7"),
    (Some(10), "Older kids, to 10"),
    (Some(13), "Teens, to 13"),
    (Some(16), "Older teens, to 16"),
];

/// The age a new Kids profile starts with, when nobody chose another.
pub const KIDS_AGE: i32 = 7;

/// The kinds of title with an age of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Films,
    Shows,
    Games,
    Music,
    Books,
}

impl Kind {
    pub const ALL: [Self; 5] = [Self::Films, Self::Shows, Self::Games, Self::Music, Self::Books];

    pub fn words(self) -> &'static str {
        match self {
            Self::Films => "Movies",
            Self::Shows => "TV shows",
            Self::Games => "Games",
            Self::Music => "Music",
            Self::Books => "Books",
        }
    }

    fn of(self, kinds: &KindAges) -> Option<&AgeLimit> {
        match self {
            Self::Films => kinds.film.as_ref(),
            Self::Shows => kinds.tv.as_ref(),
            Self::Games => kinds.game.as_ref(),
            Self::Music => kinds.music.as_ref(),
            Self::Books => kinds.book.as_ref(),
        }
    }

    fn put(self, kinds: &mut KindAges, limit: Option<AgeLimit>) {
        match self {
            Self::Films => kinds.film = limit,
            Self::Shows => kinds.tv = limit,
            Self::Games => kinds.game = limit,
            Self::Music => kinds.music = limit,
            Self::Books => kinds.book = limit,
        }
    }
}

/// What a profile can be kept from doing, in the order the page has them, and what it is about.
pub const FEATURES: [(LimitFeature, &str); 11] = [
    (LimitFeature::Games, "Games"),
    (LimitFeature::Recordings, "Recordings"),
    (LimitFeature::Downloads, "Downloads"),
    (LimitFeature::Sharing, "Sharing"),
    (LimitFeature::Comments, "Comments"),
    (LimitFeature::WatchParties, "Watch parties"),
    (LimitFeature::RemoteControl, "Playing on other devices"),
    (LimitFeature::Away, "Watching away from home"),
    (LimitFeature::EditProfile, "Changing its own name and picture"),
    (LimitFeature::EditLayout, "Arranging its own pages"),
    (LimitFeature::Activity, "Seeing its own history"),
];

/// How a title, a show or a collection is treated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Treat {
    ByRating,
    Always,
    Never,
}

impl Treat {
    pub fn words(self) -> &'static str {
        match self {
            Self::ByRating => "By its rating",
            Self::Always => "Always allow",
            Self::Never => "Never allow",
        }
    }
}

/// What a named title is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Title,
    Show,
    Collection,
}

/// One of the times of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Not before this.
    From,
    SchoolNight,
    Weekend,
}

/// The two kinds of day with an allowance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    School,
    Weekend,
}

/// Which genres are seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genres {
    Hide,
    Only,
}

/// The limits of one account while they are looked at and changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    base: Limits,
    pub now: Limits,
    /// Whether the list of genres is of those hidden or of the only ones seen.
    pub genres: Genres,
}

/// The time steps of a quarter of an hour.
const STEP: i32 = 15;
const DAY: i32 = 24 * 60;

pub fn minutes_of(clock: &str) -> Option<i32> {
    let (hours, minutes) = clock.split_once(':')?;
    let (hours, minutes) = (hours.parse::<i32>().ok()?, minutes.parse::<i32>().ok()?);
    ((0..24).contains(&hours) && (0..60).contains(&minutes)).then_some(hours * 60 + minutes)
}

pub fn clock_of(minutes: i32) -> String {
    let minutes = minutes.rem_euclid(DAY);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// An allowance in words.
pub fn length(minutes: i32) -> String {
    let count = |n: i32, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    match (minutes / 60, minutes % 60) {
        (0, 0) => "No limit".to_owned(),
        (0, minutes) => count(minutes, "minute"),
        (hours, 0) => count(hours, "hour"),
        (hours, minutes) => format!("{} {}", count(hours, "hour"), count(minutes, "minute")),
    }
}

fn toggled(list: &mut Vec<String>, what: &str) {
    match list.iter().position(|one| one == what) {
        Some(at) => drop(list.remove(at)),
        None => list.push(what.to_owned()),
    }
}

impl Draft {
    pub fn new(limits: Limits) -> Self {
        let genres = if limits.only_genres.is_some() { Genres::Only } else { Genres::Hide };
        Self { base: limits.clone(), now: limits, genres }
    }

    pub fn changed(&self) -> bool {
        self.tidy() != Self { base: self.base.clone(), now: self.base.clone(), genres: self.genres }.tidy()
    }

    pub fn undo(&mut self) {
        *self = Self::new(self.base.clone());
    }

    /// Whether the limits hold something this app has no name for: they can be looked at, and not changed.
    pub fn newer(&self) -> bool {
        self.base.off.as_ref().is_some_and(|off| off.contains(&LimitFeature::Unknown))
    }

    /// Why this can't be saved.
    pub fn problem(&self) -> Option<&'static str> {
        if self.newer() {
            return Some("These limits were made with a newer app. Update this app to change them.");
        }
        let time = self.now.time.as_ref()?;
        let from = time.from.as_deref().and_then(minutes_of);
        let until = |clock: &Option<String>| clock.as_deref().and_then(minutes_of);
        let clash = |bed: Option<i32>| matches!((from, bed), (Some(from), Some(bed)) if bed == from);
        (clash(until(&time.school_night_until)) || clash(until(&time.weekend_until)))
            .then_some("Bedtime and the start of the day are the same time. Move one of them.")
    }

    /// What is sent: what means nothing is left out, as the server has it.
    pub fn tidy(&self) -> Limits {
        let mut limits = self.now.clone();
        limits.only_genres = limits.only_genres.filter(|list| !list.is_empty());
        limits.blocked_genres = limits.blocked_genres.filter(|list| !list.is_empty());
        limits.blocked_tags = limits.blocked_tags.filter(|list| !list.is_empty());
        limits.off = limits.off.filter(|list| !list.is_empty());
        if limits.kinds == Some(KindAges::default()) {
            limits.kinds = None;
        }
        if limits.channels == Some(ChannelLimit { library: true, tuner: true }) {
            limits.channels = None;
        }
        limits.kept_on_device = limits.kept_on_device.filter(|kept| *kept);
        for named in [&mut limits.allowed, &mut limits.blocked] {
            if let Some(titles) = named {
                for list in [&mut titles.item_ids, &mut titles.show_ids, &mut titles.collection_ids] {
                    list.take_if(|list| list.is_empty());
                }
            }
            named.take_if(|titles| *titles == LimitTitles::default());
        }
        if let Some(time) = &mut limits.time {
            time.school_day_minutes.take_if(|minutes| *minutes == 0);
            time.weekend_minutes.take_if(|minutes| *minutes == 0);
        }
        limits.time.take_if(|time| *time == TimeRules::default());
        limits
    }

    // ---- ages

    /// The age for everything, or for one kind of title. `None` for a kind that follows the rest.
    pub fn age(&self, kind: Option<Kind>) -> Option<&AgeLimit> {
        match kind {
            None => self.now.ages.as_ref(),
            Some(kind) => self.now.kinds.as_ref().and_then(|kinds| kind.of(kinds)),
        }
    }

    /// Titles without a rating stay as they were, and are left out when nothing was said: that is the careful way.
    pub fn set_age(&mut self, kind: Option<Kind>, age: Option<i32>) {
        let unrated = self.age(kind).or(self.age(None)).is_some_and(|limit| limit.unrated);
        let limit = age.map(|age| AgeLimit { age, unrated });
        match kind {
            None => self.now.ages = limit,
            Some(kind) => kind.put(self.now.kinds.get_or_insert_with(KindAges::default), limit),
        }
    }

    pub fn set_unrated(&mut self, kind: Option<Kind>, unrated: bool) {
        let limit = match kind {
            None => self.now.ages.as_mut(),
            Some(kind) => {
                let mut own = self.age(Some(kind)).cloned();
                if let Some(limit) = &mut own {
                    limit.unrated = unrated;
                }
                kind.put(self.now.kinds.get_or_insert_with(KindAges::default), own);
                return;
            }
        };
        if let Some(limit) = limit {
            limit.unrated = unrated;
        }
    }

    // ---- libraries, genres, tags, titles, channels

    /// Whether a library is seen. With no list, every one is.
    pub fn library(&self, id: &str) -> bool {
        self.now.library_ids.as_ref().is_none_or(|ids| ids.iter().any(|one| one == id))
    }

    /// Turns every library on, also those made later, or keeps to a list of the ones there are.
    pub fn every_library(&mut self, every: bool, all: &[String]) {
        self.now.library_ids = (!every).then(|| all.to_vec());
    }

    pub fn turn_library(&mut self, id: &str) {
        if let Some(ids) = &mut self.now.library_ids {
            toggled(ids, id);
        }
    }

    pub fn genre(&self, name: &str) -> bool {
        let list = match self.genres {
            Genres::Hide => self.now.blocked_genres.as_ref(),
            Genres::Only => self.now.only_genres.as_ref(),
        };
        list.is_some_and(|list| list.iter().any(|one| one == name))
    }

    pub fn turn_genre(&mut self, name: &str) {
        let list = match self.genres {
            Genres::Hide => &mut self.now.blocked_genres,
            Genres::Only => &mut self.now.only_genres,
        };
        toggled(list.get_or_insert_with(Vec::new), name);
    }

    /// Every genre named in the limits, also those no title has any more.
    pub fn genres_named(&self) -> impl Iterator<Item = &String> {
        self.now.blocked_genres.iter().chain(&self.now.only_genres).flatten()
    }

    /// The hidden tags as they are typed: with commas between them.
    pub fn tags(&self) -> String {
        self.now.blocked_tags.as_ref().map(|tags| tags.join(", ")).unwrap_or_default()
    }

    pub fn set_tags(&mut self, typed: &str) {
        let mut tags: Vec<String> = Vec::new();
        for tag in typed.split(',').map(str::trim).filter(|tag| !tag.is_empty()) {
            if !tags.iter().any(|known| known.eq_ignore_ascii_case(tag)) {
                tags.push(tag.chars().take(60).collect());
            }
        }
        self.now.blocked_tags = Some(tags);
    }

    fn ids(titles: Option<&LimitTitles>, what: Named) -> &[String] {
        let list = titles.and_then(|titles| match what {
            Named::Title => titles.item_ids.as_ref(),
            Named::Show => titles.show_ids.as_ref(),
            Named::Collection => titles.collection_ids.as_ref(),
        });
        list.map_or(&[], Vec::as_slice)
    }

    /// Named in both, a title is never allowed, as the server has it.
    pub fn treats(&self, what: Named, id: &str) -> Treat {
        let has = |titles: &Option<LimitTitles>| Self::ids(titles.as_ref(), what).iter().any(|one| one == id);
        match (has(&self.now.blocked), has(&self.now.allowed)) {
            (true, _) => Treat::Never,
            (false, true) => Treat::Always,
            (false, false) => Treat::ByRating,
        }
    }

    pub fn treat(&mut self, what: Named, id: &str, treat: Treat) {
        for (titles, wanted) in
            [(&mut self.now.allowed, treat == Treat::Always), (&mut self.now.blocked, treat == Treat::Never)]
        {
            let titles = titles.get_or_insert_with(LimitTitles::default);
            let list = match what {
                Named::Title => &mut titles.item_ids,
                Named::Show => &mut titles.show_ids,
                Named::Collection => &mut titles.collection_ids,
            }
            .get_or_insert_with(Vec::new);
            list.retain(|one| one != id);
            if wanted {
                list.push(id.to_owned());
            }
        }
    }

    /// The titles and shows named one by one.
    pub fn named(&self) -> Vec<(Named, String)> {
        let mut found: Vec<(Named, String)> = Vec::new();
        for titles in [&self.now.allowed, &self.now.blocked] {
            for what in [Named::Title, Named::Show] {
                for id in Self::ids(titles.as_ref(), what) {
                    if !found.iter().any(|(kind, known)| *kind == what && known == id) {
                        found.push((what, id.clone()));
                    }
                }
            }
        }
        found
    }

    pub fn channels(&self) -> ChannelLimit {
        self.now.channels.clone().unwrap_or(ChannelLimit { library: true, tuner: true })
    }

    // ---- what it may do

    pub fn may(&self, feature: &LimitFeature) -> bool {
        !self.now.off.as_ref().is_some_and(|off| off.contains(feature))
    }

    pub fn set_may(&mut self, feature: LimitFeature, may: bool) {
        let off = self.now.off.get_or_insert_with(Vec::new);
        off.retain(|one| *one != feature);
        if !may {
            off.push(feature);
        }
    }

    // ---- time

    fn time(&mut self) -> &mut TimeRules {
        self.now.time.get_or_insert_with(TimeRules::default)
    }

    pub fn allowance(&self, day: Day) -> i32 {
        let time = self.now.time.as_ref();
        time.and_then(|time| match day {
            Day::School => time.school_day_minutes,
            Day::Weekend => time.weekend_minutes,
        })
        .unwrap_or(0)
    }

    pub fn set_allowance(&mut self, day: Day, minutes: i32) {
        let minutes = Some(minutes.clamp(0, DAY));
        match day {
            Day::School => self.time().school_day_minutes = minutes,
            Day::Weekend => self.time().weekend_minutes = minutes,
        }
    }

    /// The episodes a day, 0 for no limit.
    pub fn episodes(&self) -> i32 {
        self.now.time.as_ref().and_then(|time| time.episodes_a_day).unwrap_or(0)
    }

    pub fn set_episodes(&mut self, most: i32) {
        self.time().episodes_a_day = Some(most.clamp(0, 100)).filter(|most| *most > 0);
    }

    pub fn clock(&self, which: Clock) -> Option<&str> {
        let time = self.now.time.as_ref()?;
        match which {
            Clock::From => time.from.as_deref(),
            Clock::SchoolNight => time.school_night_until.as_deref(),
            Clock::Weekend => time.weekend_until.as_deref(),
        }
    }

    fn set_clock(&mut self, which: Clock, to: Option<String>) {
        let time = self.time();
        match which {
            Clock::From => time.from = to,
            Clock::SchoolNight => time.school_night_until = to,
            Clock::Weekend => time.weekend_until = to,
        }
    }

    /// A quarter of an hour earlier or later. A time that is off starts at a usual one.
    pub fn move_clock(&mut self, which: Clock, steps: i32) {
        let usual = match which {
            Clock::From => 7 * 60,
            Clock::SchoolNight => 20 * 60,
            Clock::Weekend => 21 * 60,
        };
        let to = match self.clock(which).and_then(minutes_of) {
            Some(now) => now + steps * STEP,
            None => usual,
        };
        self.set_clock(which, Some(clock_of(to)));
    }

    pub fn no_clock(&mut self, which: Clock) {
        self.set_clock(which, None);
    }

    // ---- in a few words

    pub fn sees(&self) -> String {
        let mut said = vec![age_words(self.now.ages.as_ref())];
        if let Some(ids) = &self.now.library_ids {
            said.push(if ids.len() == 1 { "1 library".into() } else { format!("{} libraries", ids.len()) });
        }
        let named = self.named().len();
        if named > 0 {
            said.push(format!("{named} by name"));
        }
        said.join(", ")
    }

    pub fn does(&self) -> String {
        match self.now.off.as_ref().map_or(0, Vec::len) {
            0 => "Everything".into(),
            off => format!("{off} off"),
        }
    }

    pub fn when(&self) -> String {
        let limited = self.now.time.as_ref().is_some_and(|time| *time != TimeRules::default())
            && self.tidy().time.is_some();
        if limited { "Limited" } else { "No limit" }.into()
    }
}

/// An age limit in a few words.
pub fn age_words(limit: Option<&AgeLimit>) -> String {
    let Some(limit) = limit else { return "No age limit".into() };
    let known = AGES.iter().find(|(age, _)| *age == Some(limit.age));
    known.map_or_else(|| format!("Up to age {}", limit.age), |(_, words)| (*words).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(json: serde_json::Value) -> Draft {
        Draft::new(serde_json::from_value(json).unwrap())
    }

    #[test]
    fn nothing_that_was_read_is_lost_when_something_else_changes() {
        let json = serde_json::json!({
            "ages": {"age": 7, "unrated": false},
            "kinds": {"music": {"age": 13, "unrated": true}},
            "libraryIds": ["1"], "blockedGenres": ["Horror"], "blockedTags": ["loud"],
            "allowed": {"itemIds": ["5"], "collectionIds": ["9"]}, "blocked": {"showIds": ["6"]},
            "channels": {"library": true, "tuner": false}, "off": ["games"],
            "time": {"schoolDayMinutes": 60, "from": "07:00"}, "keptOnDevice": true,
        });
        let mut one = draft(json.clone());
        assert!(!one.changed());
        one.set_may(LimitFeature::Sharing, false);
        assert!(one.changed());
        let mut want = json;
        want["off"] = serde_json::json!(["games", "sharing"]);
        assert_eq!(serde_json::to_value(one.tidy()).unwrap(), want);
        one.undo();
        assert!(!one.changed());
    }

    #[test]
    fn limits_from_a_newer_server_are_never_saved_over() {
        let mut one = draft(serde_json::json!({"off": ["games", "timeTravel"]}));
        assert!(one.newer());
        one.set_may(LimitFeature::Games, true);
        assert!(one.problem().is_some());
    }

    #[test]
    fn titles_without_a_rating_stay_out_unless_they_were_let_in() {
        let mut one = draft(serde_json::json!({}));
        one.set_age(None, Some(7));
        assert_eq!(one.age(None), Some(&AgeLimit { age: 7, unrated: false }));
        one.set_unrated(None, true);
        one.set_age(None, Some(10));
        assert_eq!(one.age(None), Some(&AgeLimit { age: 10, unrated: true }));
        one.set_age(Some(Kind::Music), Some(16));
        assert_eq!(one.age(Some(Kind::Music)), Some(&AgeLimit { age: 16, unrated: true }));
        one.set_age(Some(Kind::Music), None);
        assert_eq!(one.tidy().kinds, None);
    }

    #[test]
    fn no_library_chosen_is_none_and_not_all() {
        let mut one = draft(serde_json::json!({}));
        assert!(one.library("1"));
        one.every_library(false, &["1".into(), "2".into()]);
        one.turn_library("1");
        one.turn_library("2");
        assert_eq!(one.tidy().library_ids, Some(Vec::new()), "an empty list is sent, or every library would be seen");
        assert!(!one.library("1"));
        one.every_library(true, &[]);
        assert_eq!(one.tidy().library_ids, None);
    }

    #[test]
    fn never_wins_over_always() {
        let mut one = draft(serde_json::json!({"allowed": {"itemIds": ["5"]}, "blocked": {"itemIds": ["5"]}}));
        assert_eq!(one.treats(Named::Title, "5"), Treat::Never);
        one.treat(Named::Title, "5", Treat::Always);
        assert_eq!(one.treats(Named::Title, "5"), Treat::Always);
        assert_eq!(one.tidy().blocked, None);
        one.treat(Named::Title, "5", Treat::ByRating);
        assert_eq!(one.tidy(), Limits::default());
    }

    #[test]
    fn times_step_by_a_quarter_of_an_hour_round_the_clock() {
        let mut one = draft(serde_json::json!({}));
        one.move_clock(Clock::SchoolNight, 1);
        assert_eq!(one.clock(Clock::SchoolNight), Some("20:00"));
        one.move_clock(Clock::SchoolNight, -1);
        assert_eq!(one.clock(Clock::SchoolNight), Some("19:45"));
        assert_eq!(clock_of(-15), "23:45");
        assert_eq!((minutes_of("24:00"), minutes_of("x")), (None, None));
        one.move_clock(Clock::From, 1);
        for _ in 0..51 {
            one.move_clock(Clock::From, 1);
        }
        assert_eq!(one.clock(Clock::From), Some("19:45"));
        assert!(one.problem().is_some());
        one.no_clock(Clock::From);
        assert_eq!(one.problem(), None);
        assert_eq!((length(0), length(90)), ("No limit".to_owned(), "1 hour 30 minutes".to_owned()));
    }
}
