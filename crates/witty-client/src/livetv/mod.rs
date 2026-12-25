//! Live TV as the app has it: watching a channel. The guide, the lists of channels, recordings and reminders are pages
//! of the TV module, which draws them for every app; what is here is what a page can't be. This file is the rules with no
//! window and no network in them: what the module answers, which channel a number means, how far behind now the picture
//! is, when the picture gets smaller or larger, and what may be watched at all.

pub mod banner;
pub mod guard;
pub mod keys;
pub mod look;
pub mod watch;

#[cfg(test)]
mod tests;

use serde::Deserialize;
use serde_json::Value;
use witty_client_api::types::{LimitFeature, Limits};

/// The module that has the channels.
pub const MODULE: &str = "wittytv";
/// How long after the last digit a number is taken.
pub const DIAL: std::time::Duration = std::time::Duration::from_millis(1300);
/// The most digits a number has.
const DIGITS: usize = 8;
/// Seconds one press of back or on goes.
pub const SKIP: f64 = 10.0;
/// More than this behind what is on now is said to be behind.
const BEHIND: f64 = 10.0;

/// A programme of a channel.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Programme {
    pub start: i64,
    pub end: i64,
    pub kind: String,
    pub title: String,
    pub sub: String,
    pub desc: String,
    pub genre: String,
    pub rating: String,
    pub year: i64,
    pub item_id: i64,
    pub season: i64,
    pub episode: i64,
}

impl Programme {
    /// The programme's own second line: which episode it is and what it is called.
    pub fn line(&self) -> String {
        let number = match (self.season, self.episode) {
            (season, episode) if season > 0 && episode > 0 => format!("S{season} E{episode}"),
            _ => String::new(),
        };
        // Some guides put the number in the episode's name too.
        let number = if self.sub.starts_with(&number) { String::new() } else { number };
        [number, self.sub.clone()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// What it is, for the details: its year, what kind it is and who it is for.
    pub fn about(&self) -> String {
        let year = if self.year > 0 { self.year.to_string() } else { String::new() };
        [year, self.genre.clone(), self.rating.clone()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// How much of it has gone by at a time, from 0 to 1.
    pub fn part(&self, at: f64) -> f32 {
        let all = (self.end - self.start) as f64;
        if all <= 0.0 { 0.0 } else { ((at - self.start as f64) / all).clamp(0.0, 1.0) as f32 }
    }

    pub fn on_at(&self, at: f64) -> bool {
        self.start as f64 <= at && at < self.end as f64
    }
}

/// A channel of the list.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Channel {
    pub key: String,
    pub kind: String,
    pub number: String,
    pub name: String,
    pub logo: String,
    pub made: String,
    pub favourite: bool,
    pub hd: bool,
    pub encrypted: String,
    pub can_record: bool,
    pub catchup_days: i64,
    pub programmes: Vec<Programme>,
}

impl Channel {
    pub fn on_at(&self, at: f64) -> Option<&Programme> {
        self.programmes.iter().find(|programme| programme.on_at(at))
    }

    pub fn after(&self, at: f64) -> Option<&Programme> {
        self.programmes.iter().filter(|programme| programme.start as f64 > at).min_by_key(|programme| programme.start)
    }

    /// The logo to draw: the one the channel has, or the one the module makes for it.
    pub fn picture(&self) -> Option<&str> {
        [self.logo.as_str(), self.made.as_str()].into_iter().find(|url| !url.is_empty())
    }
}

/// The channels of the set the person chose.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Guide {
    pub channels: Vec<Channel>,
    pub total: i64,
    pub now: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

/// Where a programme and its breaks are, for going back in a channel made of the server's own titles.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Timeline {
    pub programme: Programme,
    pub breaks: Vec<Span>,
    pub from: i64,
    pub live: i64,
    /// The furthest back it can be started from.
    pub earliest: i64,
}

/// Another channel that shows the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Alternative {
    pub key: String,
    pub number: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Security {
    pub state: String,
    pub label: String,
    pub detail: String,
}

/// When the words about what is next come over the picture.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UpNext {
    pub at: Vec<i64>,
    pub sec: i64,
    /// When the end credits play, where that is known.
    pub credits: Option<Credits>,
    /// Over the credits the stream itself has the picture in a box and names what is next beside it.
    pub squeeze: bool,
}

/// The end credits of a programme, in Unix seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Credits {
    pub start: i64,
    pub end: i64,
}

/// The stream is full size again this long before the credits end, in seconds.
const SQUEEZE_RETURN: f64 = 1.5;

impl UpNext {
    /// Whether the picture at `at` is one the stream has squeezed to name what is next.
    pub fn squeezed(&self, at: f64) -> bool {
        let inside = |credits: Credits| credits.start as f64 <= at && at < credits.end as f64 - SQUEEZE_RETURN;
        self.squeeze && self.credits.is_some_and(inside)
    }
}

/// The channel's logo over the picture.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Bug {
    pub on: bool,
    pub corner: String,
    pub opacity: i64,
    pub size: i64,
    pub over: Vec<String>,
    pub always: bool,
}

/// What kind of thing is on the screen for a while: `programme`, `commercial`, `bumper` or `slate`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stretch {
    pub start: i64,
    pub end: i64,
    pub screen: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ceiling {
    pub max_height: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Quality {
    pub choice: String,
    pub limits: Ceiling,
}

/// A channel that was tuned to: where it plays, and what is on.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tuned {
    pub key: String,
    pub kind: String,
    pub number: String,
    pub name: String,
    pub logo: String,
    pub made: String,
    pub url: String,
    pub stream_url: String,
    pub now: Option<Programme>,
    pub next: Option<Programme>,
    /// What is on the screen, when that isn't what the guide says is on.
    pub playing: Option<Programme>,
    pub description: String,
    pub position_sec: f64,
    pub part_end: i64,
    pub server_time: i64,
    pub count_progress: bool,
    pub can_record: bool,
    pub background_play: bool,
    pub security: Option<Security>,
    pub alternative: Option<Alternative>,
    pub start_over: bool,
    pub timeline: Option<Timeline>,
    pub up_next: Option<UpNext>,
    pub bug: Option<Bug>,
    pub screens: Vec<Stretch>,
    pub quality: Quality,
    /// What the module has to say of this tune.
    pub notices: Vec<Value>,
    /// When the stream runs out and the channel is to be tuned to again. 0: never.
    pub until: i64,
}

/// Something the person asked to be told of.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Reminder {
    pub id: i64,
    pub channel: String,
    pub title: String,
    pub sub: String,
    pub start: i64,
    pub end: i64,
}

/// A recording, as far as the player needs it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recording {
    pub id: i64,
    pub title: String,
    pub channel: String,
    pub channel_key: String,
    pub start: i64,
    pub stop: i64,
    pub status: String,
    pub rule_id: i64,
    pub conflict: bool,
}

impl Recording {
    /// Whether it is of this programme, and still to come or being made. The padding makes it longer than the programme.
    pub fn covers(&self, key: &str, programme: &Programme) -> bool {
        matches!(self.status.as_str(), "scheduled" | "recording")
            && self.channel_key == key
            && self.stop >= programme.end
            && self.start < programme.end
    }
}

/// Why a channel can't be watched.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// The broadcaster protects it. Nothing here takes that away.
    Encrypted { words: String, instead: Option<Alternative> },
    /// It isn't for this profile: what is on now, or the channel.
    NotAllowed(String),
    /// Every tuner is in use.
    Busy(String),
    /// Going back to a time that is on right now.
    LiveNow,
    /// Its past isn't kept.
    NotKept(String),
    /// There is no such channel.
    Gone,
    /// The channel, or the server, didn't answer.
    Unreachable(String),
    /// It opened and then stopped.
    Stopped(String),
    /// The channel's address has nothing behind it.
    NotFound,
}

impl Refusal {
    /// What a status that isn't a yes means. `past`: a programme from its start was asked for, not what is on now.
    pub fn of(status: u16, body: &[u8], past: bool) -> Self {
        let body: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        let words = ["error", "detail", "title"]
            .iter()
            .find_map(|key| body.get(key).and_then(Value::as_str))
            .filter(|words| !words.is_empty())
            .map(sentence);
        let or = |plain: &str| words.clone().unwrap_or_else(|| plain.to_owned());
        let instead = body.get("alternative").and_then(|other| Alternative::deserialize(other).ok());
        match status {
            403 if body.get("encrypted").and_then(Value::as_bool) == Some(true) => Self::Encrypted {
                words: or("The broadcaster protects this channel, so it can't be played here."),
                instead: instead.filter(|other| !other.key.is_empty()),
            },
            // Whatever else a 403 is, it is a no.
            401 | 403 => Self::NotAllowed(or("This channel isn't for this profile.")),
            409 => Self::LiveNow,
            404 if past => {
                Self::NotKept("This program is no longer kept, so it can't be watched from the start.".to_owned())
            }
            404 => Self::Gone,
            503 => Self::Busy(or("Every tuner is in use. Try again when one is free.")),
            _ => Self::Unreachable(or("This channel can't be played right now.")),
        }
    }

    pub fn heading(&self) -> &'static str {
        match self {
            Self::Encrypted { .. } => "This channel is encrypted",
            Self::NotAllowed(_) => "Not for this profile",
            Self::Busy(_) => "No tuner is free",
            Self::LiveNow => "That is on now",
            Self::NotKept(_) => "No longer kept",
            Self::Gone => "There is no such channel",
            Self::Unreachable(_) => "This channel didn't start",
            Self::Stopped(_) => "The channel stopped",
            Self::NotFound => "Not found",
        }
    }

    pub fn words(&self) -> &str {
        match self {
            Self::Encrypted { words, .. }
            | Self::NotAllowed(words)
            | Self::Busy(words)
            | Self::NotKept(words)
            | Self::Unreachable(words)
            | Self::Stopped(words) => words,
            Self::LiveNow => "Watch it live instead.",
            Self::Gone => "It may have been removed, or its number may have changed.",
            Self::NotFound => "The server has nothing to send for this channel.",
        }
    }

    /// Whether asking again can have another answer.
    pub fn may_change(&self) -> bool {
        !matches!(self, Self::Encrypted { .. } | Self::LiveNow | Self::Gone | Self::NotKept(_))
    }
}

/// Words as a sentence: a capital first and a full stop last.
fn sentence(words: &str) -> String {
    let words = words.trim();
    let mut letters = words.chars();
    let first = letters.next().map(|first| first.to_uppercase().to_string()).unwrap_or_default();
    let stop = if words.ends_with(['.', '!', '?']) { "" } else { "." };
    format!("{first}{}{stop}", letters.as_str())
}

/// What this profile may watch of live TV.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    /// Channels made of the server's own titles.
    pub library: bool,
    /// Channels from an antenna, a cable or the internet.
    pub tuner: bool,
    pub record: bool,
}

impl Allowed {
    /// Limits that can't be read allow nothing.
    pub fn of(limits: Option<&Limits>) -> Self {
        let Some(limits) = limits else { return Self::default() };
        let (library, tuner) = limits.channels.as_ref().map_or((true, true), |on| (on.library, on.tuner));
        let off = |feature| limits.off.as_ref().is_some_and(|off| off.contains(&feature));
        Self { library, tuner, record: !off(LimitFeature::Recordings) }
    }

    /// Whether any channel may be watched.
    pub const fn any(self) -> bool {
        self.library || self.tuner
    }

    /// A channel by its key. One of a kind this app doesn't know is only for a profile that may watch every kind.
    pub fn channel(self, key: &str) -> bool {
        match key.split_once('-').map(|(kind, _)| kind) {
            Some("lib") => self.library,
            Some("tun") => self.tuner,
            _ => self.library && self.tuner,
        }
    }
}

/// Takes away what is of channels this profile may not watch: a reminder or a recording of one isn't shown.
pub fn trim(allowed: Allowed, reminders: &mut Vec<Reminder>, recordings: &mut Vec<Recording>) {
    reminders.retain(|one| allowed.channel(&one.channel));
    recordings.retain(|one| allowed.channel(&one.channel_key));
}

/// Whether what was typed finds a channel: every word is in its name, or it is how its number begins (a dash is a
/// point). Nothing typed finds every one.
pub fn finds(channel: &Channel, typed: &str) -> bool {
    let typed = typed.trim().to_lowercase();
    let name = channel.name.to_lowercase();
    typed.split_whitespace().all(|word| name.contains(word)) || channel.number.starts_with(&typed.replace('-', "."))
}

/// Adds what was typed to a number being dialled: digits, and one point (a dash is one too) for a subchannel.
pub fn dial(typed: &mut String, key: char) -> bool {
    let key = if key == '-' { '.' } else { key };
    let taken = typed.len() < DIGITS
        && (key.is_ascii_digit() || (key == '.' && !typed.is_empty() && !typed.contains('.')));
    if taken {
        typed.push(key);
    }
    taken
}

/// The channel a number means: exactly that number, or else the same without the zeros before it.
pub fn dialled<'a>(channels: &'a [Channel], typed: &str) -> Option<&'a Channel> {
    let bare = |number: &str| number.trim().trim_start_matches('0').trim_end_matches('.').to_owned();
    let typed = typed.trim_end_matches('.');
    channels
        .iter()
        .find(|channel| channel.number == typed)
        .or_else(|| channels.iter().find(|channel| !channel.number.is_empty() && bare(&channel.number) == bare(typed)))
}

/// The channel some places up or down the list, round its ends, and past those that can't be watched.
pub fn beside<'a>(channels: &'a [Channel], key: &str, by: i64) -> Option<&'a Channel> {
    let usable: Vec<&Channel> = channels.iter().filter(|channel| channel.encrypted.is_empty()).collect();
    if usable.is_empty() {
        return None;
    }
    let all = usable.len() as i64;
    let at = match usable.iter().position(|channel| channel.key == key) {
        Some(at) => (at as i64 + by).rem_euclid(all),
        // Not in this set: the first, or the last.
        None if by > 0 => 0,
        None => all - 1,
    };
    usable.get(at as usize).copied().filter(|channel| channel.key != key)
}

/// How far behind now, in words. `None` while it is as good as live.
pub fn behind(seconds: f64) -> Option<String> {
    if !seconds.is_finite() || seconds < BEHIND {
        return None;
    }
    let whole = seconds.round() as i64;
    Some(match whole {
        ..60 => format!("{whole} s behind live"),
        60..3600 => format!("{} min behind live", whole / 60),
        _ => format!("{} h {:02} min behind live", whole / 3600, whole / 60 % 60),
    })
}

/// A time of day here, for a time since 1970: `20:30`. `None` where the system doesn't say what time it is.
pub fn wall(at: i64) -> Option<String> {
    let (hour, minute, second) = witty_shell::local_time()?;
    let here = i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
    let now = seconds() as i64;
    // The clock here is ahead of the world's by this much, to the nearest quarter of an hour, as every zone is.
    let ahead = ((here - now.rem_euclid(86_400)) as f64 / 900.0).round() as i64 * 900;
    let day = (at + ahead).rem_euclid(86_400);
    Some(crate::frame::time_of_day(day / 3600, day / 60 % 60))
}

/// `20:00–20:30`.
pub fn times(programme: &Programme) -> String {
    match (wall(programme.start), wall(programme.end)) {
        (Some(start), Some(end)) => format!("{start}–{end}"),
        _ => String::new(),
    }
}

/// Now, in seconds since 1970.
pub fn seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |time| time.as_secs_f64())
}
