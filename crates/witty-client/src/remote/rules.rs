//! What remotes go by, with no clock, no window and no server: what this app says it can do, which buttons a device can
//! answer, where it is now, and how the list of devices follows the server's events. The same rules as the web app's.

use serde::Deserialize;

use super::wire::{Capabilities, Command, Device, State, Status};

/// The most entries of a queue the server takes in one message.
const MOST_QUEUED: usize = 200;
/// How far a place may be from where it was expected before that is news, in seconds.
const JUMP: f64 = 2.5;

/// What a remote is told when something can't be done here.
pub const NOTHING: &str = "Nothing is playing there.";
pub const CANT: &str = "This device can't do that.";
pub const NO_TRACK: &str = "That track isn't here.";
pub const NO_LINE: &str = "Nothing there is waiting for words.";
pub const END: &str = "That is the last one.";
pub const START: &str = "That is the first one.";
pub const LATE: &str = "It didn't open in time.";

/// What this app plays and how it can be steered.
pub fn capabilities() -> Capabilities {
    let words = |list: &[&str]| list.iter().map(|word| (*word).to_owned()).collect();
    Capabilities {
        media_kinds: words(&["video", "audio", "dvd-iso", "dvd-folder", "bluray-iso", "bluray-folder"]),
        features: words(&["seek", "volume", "queue", "audio", "subtitles", "navigate", "rate", "type"]),
    }
}

/// What a device can be asked to do now, for the buttons shown for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a button that is there or not")]
pub struct Controls {
    pub play: bool,
    pub seek: bool,
    pub step: bool,
    pub volume: bool,
    pub audio: bool,
    pub subtitles: bool,
    pub rate: bool,
    pub keys: bool,
    pub typing: bool,
}

pub fn controls(device: &Device) -> Controls {
    let has = |feature: &str| device.online && device.capabilities.features.iter().any(|one| one == feature);
    let state = &device.state;
    let busy = device.online && state.status != Status::Idle;
    let seen = busy && !device.hidden;
    Controls {
        play: busy,
        seek: seen && has("seek") && state.duration_sec.is_some_and(|all| all > 0.0),
        step: busy && has("queue"),
        volume: has("volume") && state.volume.is_some(),
        audio: seen && has("audio") && state.audio_tracks.len() > 1,
        subtitles: seen && has("subtitles") && !state.subtitle_tracks.is_empty(),
        rate: seen && has("rate"),
        keys: has("navigate"),
        typing: has("type"),
    }
}

/// Whether a device can be sent a title of this kind.
pub fn plays(device: &Device, kind: &str) -> bool {
    device.online && device.capabilities.media_kinds.iter().any(|one| one == kind)
}

/// Where something is, this many seconds after it said where it was.
pub fn carried_on(state: &State, seconds: f64) -> f64 {
    let mut at = state.position_sec.filter(|at| at.is_finite()).unwrap_or(0.0);
    // What seems to come from the future, with clocks a little apart, counts as now.
    if state.status == Status::Playing {
        at += seconds.max(0.0) * state.rate.filter(|rate| *rate > 0.0).unwrap_or(1.0);
    }
    inside(at, state.duration_sec)
}

/// Where a device is now, by the server's clock.
pub fn place_now(device: &Device, server_now: i64) -> f64 {
    let since = if device.state_at > 0 { (server_now - device.state_at) as f64 / 1000.0 } else { 0.0 };
    carried_on(&device.state, since)
}

fn inside(at: f64, length: Option<f64>) -> f64 {
    let at = if at.is_finite() { at.max(0.0) } else { 0.0 };
    length.filter(|all| *all > 0.0).map_or(at, |all| at.min(all))
}

/// The place a seek asks for, inside what plays. `None` when it names none.
pub fn seek_to(command: &Command, now: f64, length: Option<f64>) -> Option<f64> {
    let to = command.position_sec.or_else(|| command.by_sec.map(|by| now + by))?;
    Some(inside(to, length))
}

/// Whether what a device does is news to those who watch it, `seconds` after it last said so.
pub fn is_news(told: &State, seconds: f64, now: &State) -> bool {
    let but_place = |state: &State| State { position_sec: None, ..state.clone() };
    but_place(told) != but_place(now)
        || told.position_sec.is_some() != now.position_sec.is_some()
        || (carried_on(told, seconds) - carried_on(now, 0.0)).abs() > JUMP
}

/// The part of a queue that can be sent, which has the entry at `at` in it, and where that entry is in it.
pub fn part_of(queue: &[String], at: usize) -> (Vec<String>, usize) {
    if queue.len() <= MOST_QUEUED {
        return (queue.to_vec(), at);
    }
    // A few that went before, and the rest what comes.
    let from = at.saturating_sub(20).min(queue.len() - MOST_QUEUED);
    (queue[from..from + MOST_QUEUED].to_vec(), at - from)
}

/// What the stream of devices says.
#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    /// All of them, and the server's clock.
    All(Vec<Device>, i64),
    One(Box<Device>),
    Gone(String),
}

/// Reads one event of that stream. `None` for one this app has no use for.
pub fn seen(event: &str, data: &str) -> Option<Seen> {
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Said {
        devices: Vec<Device>,
        server_time_ms: i64,
        device: Option<Box<Device>>,
        id: String,
    }
    if !matches!(event, "snapshot" | "device" | "gone") {
        return None;
    }
    let said: Said =
        serde_json::from_str(data).map_err(|error| log::warn!("Devices that can't be read: {error}")).ok()?;
    match event {
        "snapshot" => Some(Seen::All(said.devices, said.server_time_ms)),
        "gone" => Some(Seen::Gone(said.id)),
        _ => said.device.map(Seen::One),
    }
}

/// The list after an event.
pub fn follow(devices: &mut Vec<Device>, seen: Seen) {
    match seen {
        Seen::All(all, _) => *devices = all,
        Seen::Gone(id) => devices.retain(|device| device.id != id),
        Seen::One(new) => match devices.iter_mut().find(|device| device.id == new.id) {
            Some(old) => *old = *new,
            None => devices.push(*new),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> Device {
        serde_json::from_value(serde_json::json!({
            "id": "a", "name": "Den", "kind": "tv", "userId": "1", "userName": "Sam", "v": 1, "online": true,
            "capabilities": {"mediaKinds": ["video"], "features": ["seek", "volume", "queue", "audio", "navigate"]},
            "state": {"status": "playing", "itemId": "7", "positionSec": 10.0, "durationSec": 60.0, "rate": 2.0,
                "volume": 0.5, "audioTracks": [{"id": "0"}, {"id": "1"}], "subtitleTracks": [{"id": "0"}]},
            "stateAt": 1_000, "mine": true, "thisSession": false}))
        .unwrap()
    }

    #[test]
    fn only_what_a_device_can_answer_has_a_button() {
        let mut den = device();
        let can = controls(&den);
        assert!(can.play && can.seek && can.step && can.volume && can.audio && can.keys);
        assert!(!can.subtitles && !can.rate, "it never said it could");
        den.hidden = true;
        let can = controls(&den);
        assert!(can.play && can.volume && !can.seek && !can.audio);
        den.state = State::default();
        assert_eq!(controls(&den), Controls { keys: true, ..Controls::default() });
        den.online = false;
        assert_eq!(controls(&den), Controls::default());
        assert!(!plays(&den, "video"));
        assert!(plays(&device(), "video") && !plays(&device(), "audio"));
    }

    #[test]
    fn a_playing_device_is_carried_on_at_its_speed_and_stays_inside_what_plays() {
        let mut den = device();
        assert_eq!(place_now(&den, 6_000), 20.0);
        assert_eq!(place_now(&den, 500), 10.0, "clocks a little apart");
        assert_eq!(place_now(&den, 900_000), 60.0);
        den.state.status = Status::Paused;
        assert_eq!(place_now(&den, 6_000), 10.0);
        den.state.position_sec = Some(f64::NAN);
        assert_eq!(place_now(&den, 6_000), 0.0);
    }

    #[test]
    fn a_seek_goes_to_a_place_or_by_some_seconds() {
        let to = |position_sec, by_sec| Command { position_sec, by_sec, ..Command::new("seek") };
        assert_eq!(seek_to(&to(Some(30.0), None), 5.0, Some(60.0)), Some(30.0));
        assert_eq!(seek_to(&to(None, Some(-10.0)), 5.0, Some(60.0)), Some(0.0));
        assert_eq!(seek_to(&to(None, Some(90.0)), 5.0, Some(60.0)), Some(60.0));
        assert_eq!(seek_to(&to(None, None), 5.0, None), None);
    }

    #[test]
    fn time_passing_is_no_news_and_a_jump_is() {
        let told = device().state;
        let at = |position: f64| State { position_sec: Some(position), ..told.clone() };
        assert!(!is_news(&told, 5.0, &at(20.0)));
        assert!(!is_news(&told, 5.0, &at(21.0)));
        assert!(is_news(&told, 5.0, &at(10.0)));
        assert!(is_news(&told, 5.0, &State { muted: Some(true), ..at(20.0) }));
        assert!(!is_news(&State::default(), 100.0, &State::default()));
    }

    #[test]
    fn a_long_queue_is_sent_in_part_with_what_plays_in_it() {
        let all: Vec<String> = (0..500).map(|at| at.to_string()).collect();
        for at in [0, 19, 20, 250, 499] {
            let (part, index) = part_of(&all, at);
            assert_eq!((part.len(), part[index].as_str()), (200, all[at].as_str()));
        }
        assert_eq!(part_of(&all[..3], 2), (all[..3].to_vec(), 2));
    }

    #[test]
    fn the_list_follows_the_servers_events() {
        let mut list = Vec::new();
        let json = |name: &str| format!(r#"{{"device":{{"id":"a","name":"{name}","online":true}}}}"#);
        follow(&mut list, seen("snapshot", r#"{"devices":[],"serverTimeMs":5}"#).unwrap());
        follow(&mut list, seen("device", &json("Den")).unwrap());
        follow(&mut list, seen("device", &json("Attic")).unwrap());
        assert_eq!(list.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Attic"]);
        follow(&mut list, seen("gone", r#"{"id":"a"}"#).unwrap());
        assert!(list.is_empty());
        assert_eq!(seen("bye", "{}"), None);
        assert_eq!(seen("device", "nonsense"), None);
    }
}
