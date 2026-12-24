//! Content a title marks (strong language, frightening scenes...), and what the profile wants done with it. The title
//! only says where each part is and how strong; the profile's own filters, kept on the server, say what is done, and
//! the app does it: the server sends everything, to a child too.
//!
//! This is a parental control, so it fails closed: while the filters aren't known, every marked part is skipped.
//!
//! Like segments, nothing here looks at a clock: [`Filterer::at`] is given the place, [`Filterer::next_moment`] says when
//! to ask again.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use witty_client_api::types::{
    ContentAct, ContentFilter, ContentFilterChange, ContentFilters, ContentFiltersChange, PlaybackFilter,
};

/// Seconds a part is acted on before it begins, at the usual speed: the place is only looked at now and then.
const EARLY: f64 = 0.3;
/// Seconds a warning shows before its part.
const WARN_AHEAD: f64 = 5.0;
/// A jump to a part's end may land this much before it, which is no reason to jump again.
const LANDS: f64 = 0.25;
/// Going back into a part that is skipped goes to this long before it, so that one can go back past it.
const BEFORE: f64 = 3.0;
/// A part that ends this close to the title's end is skipped to the title's end.
const TAIL: f64 = 1.0;

/// The kinds of content, by their names on the server and in words. The last is for kinds this app doesn't know.
pub const KINDS: [(&str, &str); 9] = [
    ("violence", "Violence"),
    ("language", "Strong language"),
    ("nudity", "Nudity"),
    ("sex", "Sex"),
    ("drugs", "Drugs"),
    ("frightening", "Frightening scenes"),
    ("flashing", "Flashing lights"),
    ("discrimination", "Discrimination"),
    ("other", "Anything else marked"),
];

/// What is done at a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Off,
    /// Only a note on the screen.
    Warn,
    Mute,
    Skip,
}

impl Act {
    pub const ALL: [Self; 4] = [Self::Off, Self::Warn, Self::Mute, Self::Skip];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Warn => "Warn",
            Self::Mute => "Mute",
            Self::Skip => "Skip",
        }
    }

    const fn served(self) -> ContentAct {
        match self {
            Self::Off => ContentAct::Off,
            Self::Warn => ContentAct::Warn,
            Self::Mute => ContentAct::Mute,
            Self::Skip => ContentAct::Skip,
        }
    }
}

/// What is done about one kind, and from how strong a mark (1 to 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub act: Act,
    pub from: u8,
}

impl Rule {
    fn of(served: &ContentFilter) -> Self {
        let act = match served.action {
            ContentAct::Off => Act::Off,
            ContentAct::Warn => Act::Warn,
            ContentAct::Mute => Act::Mute,
            // What a newer server means by another word isn't known, and it isn't "off".
            ContentAct::Skip | ContentAct::Unknown => Act::Skip,
        };
        Self { act, from: served.from.clamp(1, 3) as u8 }
    }

    pub const fn strength_words(from: u8) -> &'static str {
        match from {
            3 => "Strong only",
            2 => "Moderate and stronger",
            _ => "Mild and stronger",
        }
    }
}

/// A profile's filters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rules {
    /// Not known: every marked part is skipped.
    #[default]
    Unread,
    Read([Rule; 9]),
}

impl Rules {
    pub fn of(served: &ContentFilters) -> Self {
        let ContentFilters {
            violence,
            language,
            nudity,
            sex,
            drugs,
            frightening,
            flashing,
            discrimination,
            other,
        } = served;
        Self::Read(
            [violence, language, nudity, sex, drugs, frightening, flashing, discrimination, other].map(Rule::of),
        )
    }

    pub fn rule(&self, kind: usize) -> Rule {
        match self {
            Self::Unread => Rule { act: Act::Skip, from: 1 },
            Self::Read(rules) => rules[kind.min(KINDS.len() - 1)],
        }
    }

    /// Whether some part may have to be hidden or silenced.
    pub fn hides(&self) -> bool {
        (0..KINDS.len()).any(|kind| matches!(self.rule(kind).act, Act::Mute | Act::Skip))
    }

    /// Whether anything is done at all.
    pub fn any(&self) -> bool {
        (0..KINDS.len()).any(|kind| self.rule(kind).act != Act::Off)
    }

    fn act_on(&self, hit: &Hit) -> Act {
        let rule = self.rule(hit.kind);
        // One that doesn't say how strong it is always counts.
        if hit.severity > 0 && hit.severity < i32::from(rule.from) { Act::Off } else { rule.act }
    }
}

/// What to send the server to change one kind.
pub fn change(kind: usize, rule: Rule) -> ContentFiltersChange {
    let one = Some(ContentFilterChange { action: Some(rule.act.served()), from: Some(i32::from(rule.from)) });
    let mut change = ContentFiltersChange::default();
    let place = match kind {
        0 => &mut change.violence,
        1 => &mut change.language,
        2 => &mut change.nudity,
        3 => &mut change.sex,
        4 => &mut change.drugs,
        5 => &mut change.frightening,
        6 => &mut change.flashing,
        7 => &mut change.discrimination,
        _ => &mut change.other,
    };
    *place = one;
    change
}

/// One marked part, in seconds of the title.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Its place in [`KINDS`].
    pub kind: usize,
    /// 1 mild, 2 moderate, 3 strong; 0 not said.
    pub severity: i32,
    pub start: f64,
    pub end: f64,
}

/// What the title suggests be done, and its words about the part, are left out: the profile decides, and the words would
/// tell what was hidden.
pub fn convert(served: Option<&[PlaybackFilter]>) -> Vec<Hit> {
    let mut out: Vec<Hit> = served
        .unwrap_or_default()
        .iter()
        .filter(|hit| hit.end_ms > hit.start_ms.max(0))
        .map(|hit| {
            let named = hit.category.trim().to_lowercase();
            Hit {
                kind: KINDS.iter().position(|(kind, _)| *kind == named).unwrap_or(KINDS.len() - 1),
                severity: hit.severity,
                start: hit.start_ms.max(0) as f64 / 1000.0,
                end: hit.end_ms as f64 / 1000.0,
            }
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// Whether these marks have a part that these filters hide or silence.
pub fn hides_any(served: Option<&[PlaybackFilter]>, rules: &Rules) -> bool {
    convert(served).iter().any(|hit| matches!(rules.act_on(hit), Act::Mute | Act::Skip))
}

/// What to do at one place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    /// No sound here.
    pub mute: bool,
    /// No picture here: it is in a part that is skipped, until the player has left it.
    pub hide: bool,
    /// Where to go to.
    pub skip_to: Option<f64>,
    /// The kinds to warn of, and whether their part has begun.
    pub warn: Option<(Vec<usize>, bool)>,
}

impl Effect {
    /// The warning in words.
    pub fn warning(&self) -> Option<String> {
        let (kinds, inside) = self.warn.as_ref()?;
        let what = kinds.iter().map(|kind| KINDS[*kind].1).collect::<Vec<_>>().join(", ");
        Some(if *inside { format!("Content warning: {what}") } else { format!("Coming up: {what}") })
    }
}

type Span = (f64, f64);

/// Parts that overlap or touch are one.
fn merged(hits: &[Hit], rules: &Rules, act: Act) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for hit in hits.iter().filter(|hit| rules.act_on(hit) == act) {
        match out.last_mut() {
            Some(last) if hit.start <= last.1 + EARLY => last.1 = last.1.max(hit.end),
            _ => out.push((hit.start, hit.end)),
        }
    }
    out
}

/// A title's marks with a profile's filters put to them.
#[derive(Clone, Debug, Default)]
pub struct Filterer {
    hits: Vec<Hit>,
    rules: Rules,
    skips: Vec<Span>,
    mutes: Vec<Span>,
}

impl Filterer {
    pub fn new(hits: Vec<Hit>, rules: Rules) -> Self {
        let (skips, mutes) = (merged(&hits, &rules, Act::Skip), merged(&hits, &rules, Act::Mute));
        Self { hits, rules, skips, mutes }
    }

    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    pub const fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Goes by these filters from now on. `true` when they are others than before.
    pub fn set(&mut self, rules: Rules) -> bool {
        let other = rules != self.rules;
        if other {
            *self = Self::new(std::mem::take(&mut self.hits), rules);
        }
        other
    }

    pub fn at(&self, position: f64, speed: f64) -> Effect {
        let early = EARLY * speed.max(1.0);
        let inside = |span: &&Span| position >= span.0 - early && position < span.1;
        let skip = self.skips.iter().find(inside);
        let mut warn: Option<(Vec<usize>, bool)> = None;
        for hit in &self.hits {
            if position < hit.start - WARN_AHEAD || position >= hit.end || self.rules.act_on(hit) != Act::Warn {
                continue;
            }
            let (kinds, begun) = warn.get_or_insert_default();
            if !kinds.contains(&hit.kind) {
                kinds.push(hit.kind);
            }
            *begun |= position >= hit.start;
        }
        Effect {
            mute: skip.is_some() || self.mutes.iter().any(|span| inside(&span)),
            hide: skip.is_some(),
            skip_to: skip.map(|span| span.1).filter(|to| position < to - LANDS),
            warn,
        }
    }

    /// Whether a place is in a part that is skipped, so that not even its still picture is shown.
    pub fn hidden(&self, position: f64) -> bool {
        self.skips.iter().any(|span| position >= span.0 && position < span.1)
    }

    /// Whether what is said at a place is left out.
    pub fn silences(&self, position: f64) -> bool {
        self.at(position, 1.0).mute
    }

    /// Where a jump to `to` goes instead when that is in a part that is skipped: past it, or before it when going back.
    /// `duration` is the title's, when known.
    pub fn allowed(&self, to: f64, back: bool, duration: Option<f64>) -> f64 {
        let find = |at: f64| self.skips.iter().find(|span| at >= span.0 - EARLY && at < span.1 - LANDS);
        let Some(first) = find(to) else { return to };
        if back {
            let mut span = first;
            loop {
                let before = span.0 - BEFORE;
                if before <= 0.0 {
                    if find(0.0).is_none() {
                        return 0.0;
                    }
                    break;
                }
                match find(before) {
                    Some(earlier) if earlier.0 < span.0 => span = earlier,
                    _ => return before,
                }
            }
        }
        // Past the first part, or on from the beginning when there is nothing before it.
        let mut end = if back { find(0.0).unwrap_or(first).1 } else { first.1 };
        while let Some(next) = find(end).filter(|next| next.1 > end) {
            end = next.1;
        }
        whole(end, duration)
    }

    /// How long until the place is next where something begins or ends, made real by the speed. `None` when no more is
    /// coming.
    pub fn next_moment(&self, position: f64, speed: f64) -> Option<Duration> {
        let early = EARLY * speed.max(1.0);
        let acted = self.skips.iter().chain(&self.mutes).flat_map(|span| [span.0 - early, span.1]);
        let warned = self.hits.iter().filter(|hit| self.rules.act_on(hit) == Act::Warn);
        acted
            .chain(warned.flat_map(|hit| [hit.start - WARN_AHEAD, hit.start, hit.end]))
            .filter(|at| *at > position)
            .min_by(f64::total_cmp)
            .map(|at| Duration::from_secs_f64(((at - position) / speed.max(0.1)).min(86_400.0) + 0.02))
    }
}

/// The end of a part, or the title's when that is as good as there.
pub fn whole(end: f64, duration: Option<f64>) -> f64 {
    duration.filter(|all| *all > 0.0 && end >= all - TAIL).unwrap_or(end)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn served(category: &str, severity: i32, start_ms: i64, end_ms: i64) -> PlaybackFilter {
        // What the title suggests and says is never gone by.
        let label = Some("Told".to_owned());
        PlaybackFilter { category: category.into(), severity, start_ms, end_ms, action: "warn".into(), label }
    }

    /// Filters that are off but for these kinds.
    pub fn only(some: &[(&str, Act, u8)]) -> Rules {
        Rules::Read(KINDS.map(|(kind, _)| {
            let found = some.iter().find(|(named, ..)| *named == kind);
            found.map_or(Rule { act: Act::Off, from: 1 }, |(_, act, from)| Rule { act: *act, from: *from })
        }))
    }

    fn marks() -> Vec<Hit> {
        convert(Some(&[
            served("violence", 3, 20_000, 30_000),
            served(" Language", 2, 10_000, 12_000),
            served("violence", 1, 30_000, 35_000),
            served("frightening", 0, 40_000, 41_000),
            served("made-up kind", 1, 50_000, 51_000),
        ]))
    }

    fn with(some: &[(&str, Act, u8)]) -> Filterer {
        Filterer::new(marks(), only(some))
    }

    #[test]
    fn filters_that_are_not_known_skip_everything_marked() {
        let filters = Filterer::new(marks(), Rules::default());
        assert!(filters.rules().hides());
        for at in [10.5, 21.0, 40.5, 50.5] {
            let effect = filters.at(at, 1.0);
            assert!(effect.mute && effect.hide && effect.skip_to.is_some(), "{at}: {effect:?}");
        }
        assert_eq!(filters.at(15.0, 1.0), Effect::default());
    }

    #[test]
    fn what_a_newer_server_asks_for_is_skipped_and_not_played() {
        let one = |action, from| ContentFilter { action, from };
        assert_eq!(Rule::of(&one(ContentAct::Unknown, 1)).act, Act::Skip);
        assert_eq!(Rule::of(&one(ContentAct::Skip, 0)).from, 1);
        assert_eq!(Rule::of(&one(ContentAct::Skip, 9)).from, 3);
    }

    #[test]
    fn what_is_off_plays() {
        let filters = with(&[]);
        assert!(!filters.rules().hides());
        for at in [10.5, 21.0, 40.5, 50.5] {
            assert_eq!(filters.at(at, 1.0), Effect::default());
        }
        assert_eq!(filters.next_moment(0.0, 1.0), None);
    }

    #[test]
    fn the_profile_decides_by_kind_and_strength_and_not_the_title() {
        let filters = with(&[("violence", Act::Skip, 1), ("language", Act::Mute, 2)]);
        // Parts that touch are one.
        assert_eq!(filters.at(21.0, 1.0).skip_to, Some(35.0));
        let effect = filters.at(11.0, 1.0);
        assert!(effect.mute && !effect.hide && effect.skip_to.is_none());
        let strong = with(&[("violence", Act::Skip, 3), ("language", Act::Mute, 3)]);
        assert_eq!(strong.at(21.0, 1.0).skip_to, Some(30.0));
        assert_eq!(strong.at(11.0, 1.0), Effect::default());
        // One that doesn't say how strong it is counts as any.
        assert!(with(&[("frightening", Act::Mute, 3)]).at(40.5, 1.0).mute);
        // A kind that isn't known goes by "other".
        assert!(with(&[("other", Act::Mute, 1)]).at(50.5, 1.0).mute);
    }

    #[test]
    fn a_part_is_acted_on_a_little_early_and_sooner_when_it_plays_faster() {
        let filters = with(&[("violence", Act::Skip, 1), ("language", Act::Mute, 1)]);
        assert!(!filters.at(19.6, 1.0).hide && filters.at(19.8, 1.0).hide);
        assert!(filters.at(19.0, 4.0).hide);
        assert!(!filters.at(9.6, 1.0).mute && filters.at(9.8, 1.0).mute && !filters.at(12.0, 1.0).mute);
        // A jump that lands just short isn't made again, but still shows nothing.
        let short = filters.at(34.9, 1.0);
        assert!(short.hide && short.mute && short.skip_to.is_none());
        assert_eq!(filters.at(35.0, 1.0), Effect::default());
    }

    #[test]
    fn a_warning_names_the_kind_from_five_seconds_before() {
        let filters = with(&[("frightening", Act::Warn, 1)]);
        assert_eq!(filters.at(34.9, 1.0), Effect::default());
        assert_eq!(filters.at(35.5, 1.0).warning().as_deref(), Some("Coming up: Frightening scenes"));
        let inside = filters.at(40.5, 1.0);
        assert_eq!(inside.warning().as_deref(), Some("Content warning: Frightening scenes"));
        assert!(!inside.mute && !inside.hide);
    }

    #[test]
    fn a_seek_never_lands_in_a_part_that_is_skipped() {
        let filters = with(&[("violence", Act::Skip, 1)]);
        assert_eq!(filters.allowed(25.0, false, Some(60.0)), 35.0);
        assert_eq!(filters.allowed(25.0, true, Some(60.0)), 17.0, "going back can get past it");
        assert_eq!(filters.allowed(15.0, true, Some(60.0)), 15.0);
        assert_eq!(filters.allowed(25.0, false, Some(35.5)), 35.5, "nothing is left of the title");
        // At the very beginning there is nothing before it to go back to.
        let first = Filterer::new(convert(Some(&[served("sex", 1, -5, 4_000)])), Rules::Unread);
        assert_eq!(first.allowed(0.0, true, None), 4.0);
        assert_eq!(first.allowed(2.0, true, None), 4.0);
        // Two, one soon after the other: going back goes before both.
        let two = Filterer::new(convert(Some(&[served("sex", 1, 10_000, 12_000), served("sex", 1, 14_000, 20_000)])), Rules::Unread);
        assert_eq!(two.allowed(15.0, true, None), 7.0);
        assert_eq!(two.allowed(15.0, false, None), 20.0);
    }

    #[test]
    fn the_next_moment_is_where_something_begins_or_ends() {
        let filters = with(&[("language", Act::Mute, 1), ("frightening", Act::Warn, 1)]);
        let wait = |from: f64, speed: f64| filters.next_moment(from, speed).unwrap().as_secs_f64();
        assert!((wait(5.0, 1.0) - 4.72).abs() < 0.01);
        assert!((wait(5.0, 2.0) - 2.22).abs() < 0.01);
        assert!((wait(12.0, 1.0) - 23.02).abs() < 0.01);
        assert_eq!(filters.next_moment(41.0, 1.0), None);
    }

    #[test]
    fn a_change_is_of_one_kind_only() {
        let change = change(5, Rule { act: Act::Mute, from: 2 });
        let sent = serde_json::to_value(change).unwrap();
        assert_eq!(sent, serde_json::json!({"frightening": {"action": "mute", "from": 2}}));
    }
}
