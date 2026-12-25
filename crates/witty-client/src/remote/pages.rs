//! What the screen of other devices holds, as the settings pages' items, so it is drawn, reached and read out the way every
//! other page of the app's own is: the list of devices, and a remote for one of them with only the buttons it can answer.
//! Nothing here draws or does anything.

use std::collections::BTreeMap;
use std::time::Instant;

use witty_client_api::types::{DiscKind, ItemSourceKind};
use witty_scene::Range;

use super::rules::{controls, place_now, plays};
use super::wire::{Command, Device, Status, Track};
use crate::party::pages::Offered;
use crate::screens::{clock, speed_words};
use crate::settings::{Act, Chip, Field, Item, Note, Press, SPEEDS, Tone};

/// The most characters the server passes on to be typed.
pub const MOST_TYPED: usize = 500;

/// What a button of the screen asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// The list of devices.
    Show,
    /// The remote of the device with this id.
    Open(String),
    /// Play what plays here on that device instead.
    Give(String),
    /// Play here what plays on that device.
    Take(String),
    Send(String, Command),
    /// A bar of the remote of the device with this id: how loud it is, or how far the title is.
    Slide(String, Bar, Range),
    /// Show the titles of the device's queue, or put them away.
    Queue,
    /// Whether other devices may play on this one.
    Allow(bool),
    /// Whether the player's Play on… button stands with the controls.
    PlaceButton(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Place,
    Volume,
}

impl Bar {
    /// What sets it to a number of its range.
    pub fn to(self, to: f64) -> Command {
        match self {
            Self::Place => Command { position_sec: Some(to), ..Command::new("seek") },
            Self::Volume => Command { level: Some((to / 100.0).clamp(0.0, 1.0)), ..Command::new("volume") },
        }
    }

    /// What moves it one step, on or back. The title goes on meanwhile, so that is told from where it is there.
    pub fn step(self, range: Range, on: bool) -> Command {
        let step = range.step.unwrap_or(1.0);
        let by = if on { step } else { -step };
        match self {
            Self::Place => Command { by_sec: Some(by), ..Command::new("seek") },
            Self::Volume => self.to((range.now + by).clamp(range.min, range.max)),
        }
    }
}

/// What plays here, to play on another device.
#[derive(Clone, Debug, PartialEq)]
pub struct Handed {
    pub item: String,
    pub title: String,
    /// The remote's word for its kind: `video` or `audio`.
    pub kind: &'static str,
    /// For a title that doesn't play here: what is sent, and where in that to begin.
    pub send: Option<(Vec<String>, usize)>,
}

impl Handed {
    /// A title from its page, with what comes after it.
    pub fn of(offered: Offered) -> Self {
        let kind = match offered.disc {
            Some((DiscKind::Dvd, Some(ItemSourceKind::DiscFolder))) => "dvd-folder",
            Some((DiscKind::Dvd, _)) => "dvd-iso",
            Some((_, Some(ItemSourceKind::DiscFolder))) => "bluray-folder",
            Some(_) => "bluray-iso",
            None if offered.music => "audio",
            None => "video",
        };
        let send = Some(super::rules::part_of(&offered.items, offered.index));
        Self { item: offered.item, title: offered.name, kind, send }
    }
}

/// The screen as it is now.
#[derive(Default)]
pub struct View {
    pub handed: Option<Handed>,
    /// The device whose remote is open.
    pub open: Option<String>,
    pub queue: bool,
    /// What is to be typed on the open device.
    pub typed: String,
    /// Something was asked, and hasn't been answered.
    pub busy: bool,
    pub note: Option<Note>,
    /// What the entries of a queue are called, as far as is known.
    pub titles: BTreeMap<String, String>,
    /// The picture of what the open device plays, once the server said which: the title's id and the address.
    pub picture: Option<(String, Option<String>)>,
    /// The bar that is held, and the number it would be let go at.
    pub held: Option<(Bar, f64)>,
    /// It has a touch screen in hand, so there is a surface to swipe on.
    pub touch: bool,
    pub scrolled: Option<f32>,
    pub fresh: bool,
    /// What is on the screen to press: devices come and go, and a press is about what was seen.
    pub drawn: Vec<Act>,
    /// When the clock on it next moves.
    pub tick: Option<Instant>,
}

impl View {
    pub fn new(handed: Option<Handed>) -> Self {
        Self { handed, fresh: true, ..Self::default() }
    }

    pub fn go(&mut self, device: Option<String>) {
        (self.open, self.queue, self.note, self.scrolled, self.fresh) = (device, false, None, None, true);
    }
}

/// What the app knows that the screen shows.
pub struct Cx<'a> {
    /// Whether the profile may play on other devices. `None` until the server said, or with no server.
    pub allowed: Option<bool>,
    /// The server has it turned off for everyone.
    pub off: bool,
    pub signed_in: bool,
    /// The others. `None` until the server said which there are.
    pub devices: Option<&'a [Device]>,
    /// Why the server can't say.
    pub failed: Option<&'a str>,
    /// The server's clock, in its milliseconds.
    pub now: i64,
    /// Whether other devices may play here.
    pub target: bool,
    /// The player's Play on… button stands with the controls.
    pub low: bool,
    /// The system puts the app away when it is left.
    pub hides: bool,
}

fn chip(words: impl Into<String>, what: Do) -> Chip {
    Chip::new(words, Press::Remote(what))
}

fn quiet(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Quiet)
}

/// What a device is doing, in words.
pub fn doing(device: &Device) -> String {
    let words = match (&device.title, device.state.status) {
        _ if !device.online => "Can't be reached right now".to_owned(),
        (_, Status::Idle) => "Nothing playing".to_owned(),
        (Some(title), Status::Paused) if !device.hidden => format!("Paused: {title}"),
        (Some(title), _) if !device.hidden => format!("Playing {title}"),
        _ => "Playing something".to_owned(),
    };
    if device.mine || device.user_name.is_empty() { words } else { format!("{} · {words}", device.user_name) }
}

pub fn title(view: &View, cx: &Cx<'_>) -> String {
    let open = view.open.as_ref().and_then(|id| cx.devices?.iter().find(|device| device.id == *id));
    match (open, &view.handed) {
        (Some(device), _) => device.name.clone(),
        (None, Some(_)) => "Play on another device".to_owned(),
        (None, None) => "Playing on other devices".to_owned(),
    }
}

pub fn items(view: &View, cx: &Cx<'_>) -> Vec<Item> {
    match (&view.open, cx.devices) {
        (Some(id), Some(devices)) => match devices.iter().find(|device| device.id == *id) {
            Some(device) => remote(view, device, cx.now),
            None => vec![quiet("This device is gone. It shows in the list again when the server is opened on it.")],
        },
        _ => list(view, cx),
    }
}

fn list(view: &View, cx: &Cx<'_>) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(handed) = view.handed.as_ref().filter(|handed| !handed.title.is_empty()) {
        out.push(quiet(match handed.send {
            Some(_) => format!("Choose where to play {}.", handed.title),
            None => format!("{} goes on there from the same place, and stops here.", handed.title),
        }));
    }
    match cx.devices {
        _ if !cx.signed_in => out.push(quiet("Sign in to a server to see its other devices.")),
        _ if cx.off => {
            out.push(quiet("Playing on other devices is turned off on this server."));
            out.push(quiet("An administrator can turn it on in the server's settings."));
        }
        _ if cx.allowed == Some(false) => out.push(quiet("This profile can't play on other devices here.")),
        None => out.push(match cx.failed {
            Some(words) => Item::Text(words.to_owned(), Tone::Bad),
            None => quiet("Looking for devices…"),
        }),
        Some([]) => {
            out.push(quiet("No other devices right now. Open this server on another device, and it shows here."));
        }
        Some(devices) => {
            for device in devices {
                out.push(Item::Heading(device.name.clone()));
                out.push(Item::Text(doing(device), Tone::Plain));
                let name = &device.name;
                let mut chips = Vec::new();
                match &view.handed {
                    Some(handed) if plays(device, handed.kind) => chips
                        .push(chip("Play there", Do::Give(device.id.clone())).spoken(format!("Play on {name}")).main()),
                    None if device.online
                        && !device.hidden
                        && device.state.item_id.is_some()
                        && device.state.status != Status::Idle =>
                    {
                        chips.push(
                            chip("Move here", Do::Take(device.id.clone()))
                                .spoken(format!("Move what {name} plays to this device")),
                        );
                    }
                    _ => {}
                }
                if device.online {
                    chips.push(chip("Remote", Do::Open(device.id.clone())).spoken(format!("Remote for {name}")));
                }
                if !chips.is_empty() {
                    out.push(Item::Chips(chips.into_iter().map(|chip| chip.works(!view.busy)).collect()));
                }
            }
        }
    }
    out.push(Item::Heading("This device".into()));
    out.push(Item::Switch {
        label: "Let other devices play here".into(),
        on: cx.target,
        press: Press::Remote(Do::Allow(!cx.target)),
        works: true,
    });
    out.push(quiet("It shows in their lists while the app is open."));
    if cx.hides {
        out.push(quiet("With the app in the background, this device can be reached only while something is playing."));
    }
    out.push(Item::Switch {
        label: "Keep the player's Play on… button with the controls".into(),
        on: cx.low,
        press: Press::Remote(Do::PlaceButton(!cx.low)),
        works: true,
    });
    out
}

fn track_words(track: &Track, at: usize) -> String {
    let words = [&track.label, &track.lang].into_iter().flatten().find(|words| !words.is_empty());
    words.cloned().unwrap_or_else(|| format!("Track {}", at + 1))
}

fn remote(view: &View, device: &Device, now: i64) -> Vec<Item> {
    let can = controls(device);
    let state = &device.state;
    let ask = |command: Command| Do::Send(device.id.clone(), command);
    let plain = |words: &str, kind: &str| chip(words, ask(Command::new(kind)));
    let held = |bar: Bar| view.held.filter(|(held, _)| *held == bar).map(|(_, to)| to);
    let mut out = Vec::new();
    if let (Some((_, Some(url))), false) = (&view.picture, device.hidden || state.status == Status::Idle) {
        out.push(Item::Picture(url.clone()));
    }
    out.push(Item::Text(doing(device), Tone::Plain));
    let length = state.duration_sec.unwrap_or(0.0);
    if can.seek {
        let place = held(Bar::Place).unwrap_or_else(|| place_now(device, now));
        let value = format!("{} of {}", clock(place), clock(length));
        if length > 0.0 {
            let range = Range { step: Some(10.0), ..Range::new(0.0, length, place.clamp(0.0, length)) };
            let press = Press::Remote(Do::Slide(device.id.clone(), Bar::Place, range));
            out.push(Item::Slider { label: "Position".into(), value, range, press });
        } else {
            out.push(quiet(clock(place)));
        }
    }
    if can.play {
        let playing = matches!(state.status, Status::Playing | Status::Buffering);
        let by = |words: &str, spoken: &str, by_sec: f64| {
            chip(words, ask(Command { by_sec: Some(by_sec), ..Command::new("seek") })).spoken(spoken)
        };
        let mut chips = vec![if playing { plain("Pause", "pause") } else { plain("Play", "resume") }.main()];
        if can.seek {
            chips.push(by("−10 s", "Back 10 seconds", -10.0));
            chips.push(by("+30 s", "Forward 30 seconds", 30.0));
        }
        if can.step {
            chips.push(plain("Previous", "previous"));
            chips.push(plain("Next", "next"));
        }
        chips.push(plain("Stop", "stop"));
        out.push(Item::Chips(chips));
    }
    if can.volume {
        let level = state.volume.unwrap_or(0.0);
        let level = held(Bar::Volume).map_or(level, |to| to / 100.0);
        let muted = state.muted.unwrap_or(false) && held(Bar::Volume).is_none();
        let value = if muted { "Sound is off".to_owned() } else { format!("{}%", (level * 100.0).round()) };
        let range = Range { step: Some(10.0), ..Range::percent((level * 100.0).round()) };
        let press = Press::Remote(Do::Slide(device.id.clone(), Bar::Volume, range));
        out.push(Item::Slider { label: "Volume".into(), value, range, press });
        let to = |words: &str, to: f64| {
            chip(words, ask(Command { level: Some(to.clamp(0.0, 1.0)), ..Command::new("volume") }))
        };
        let mute = Command { muted: Some(!muted), ..Command::new("mute") };
        out.push(Item::Chips(vec![
            to("Quieter", level - 0.1).works(level > 0.0),
            to("Louder", level + 0.1).works(level < 1.0 || muted),
            chip(if muted { "Sound on" } else { "Sound off" }, ask(mute)),
        ]));
    }
    if can.seek && length >= 60.0 {
        out.push(Item::Heading("Go to".into()));
        out.push(Item::Chips(
            (0..10)
                .map(|tenth| {
                    let to = (length * f64::from(tenth) / 10.0).floor();
                    let words = if tenth == 0 { "The start".to_owned() } else { clock(to) };
                    chip(words, ask(Command { position_sec: Some(to), ..Command::new("seek") }))
                })
                .collect(),
        ));
    }
    if can.audio {
        out.push(Item::Heading("Audio".into()));
        out.push(Item::Chips(
            state
                .audio_tracks
                .iter()
                .enumerate()
                .map(|(at, track)| {
                    chip(
                        track_words(track, at),
                        ask(Command { audio: Some(track.id.clone()), ..Command::new("audio") }),
                    )
                    .chosen(state.audio.as_ref() == Some(&track.id))
                })
                .collect(),
        ));
    }
    if can.subtitles {
        let to = |words: String, id: &str| {
            chip(words, ask(Command { subtitle: Some(id.to_owned()), ..Command::new("subtitle") }))
        };
        let now = state.subtitle.as_deref().unwrap_or("off");
        let mut chips = vec![to("Off".into(), "off").chosen(now == "off")];
        chips.extend(
            state
                .subtitle_tracks
                .iter()
                .enumerate()
                .map(|(at, track)| to(track_words(track, at), &track.id).chosen(now == track.id)),
        );
        out.push(Item::Heading("Subtitles".into()));
        out.push(Item::Chips(chips));
    }
    if can.rate {
        let now = state.rate.unwrap_or(1.0);
        let mut speeds = SPEEDS.to_vec();
        if !speeds.iter().any(|speed| (speed - now).abs() < 0.01) {
            speeds.push(now);
            speeds.sort_by(f64::total_cmp);
        }
        out.push(Item::Heading("Speed".into()));
        out.push(Item::Chips(
            speeds
                .into_iter()
                .map(|speed| {
                    chip(speed_words(speed), ask(Command { rate: Some(speed), ..Command::new("rate") }))
                        .chosen((speed - now).abs() < 0.01)
                })
                .collect(),
        ));
    }
    if can.keys {
        let key = |words: &str, key: &str| {
            chip(words, ask(Command { key: Some(key.to_owned()), ..Command::new("navigate") }))
        };
        out.push(Item::Heading("Keys".into()));
        if view.touch {
            out.push(Item::Pad);
        }
        out.push(Item::Chips(vec![
            key("Up", "up"),
            key("Down", "down"),
            key("Left", "left"),
            key("Right", "right"),
            key("OK", "select"),
            key("Back", "back"),
            key("Home", "home"),
            key("Menu", "menu"),
            key("Play or pause", "playpause"),
        ]));
    }
    if can.typing {
        out.push(Item::Heading("Type on that screen".into()));
        out.push(Item::Field {
            field: Field::RemoteText,
            label: "Words for the line in focus".into(),
            value: view.typed.clone(),
        });
        let words = Command { text: Some(view.typed.clone()), ..Command::new("type") };
        out.push(Item::Chips(vec![chip("Send", ask(words))]));
    }
    // The longest part comes last, so that nothing is pushed off the end of the page.
    if can.play && state.queue.len() > 1 {
        queue(view, device, &mut out);
    }
    out
}

fn queue(view: &View, device: &Device, out: &mut Vec<Item>) {
    let state = &device.state;
    let at = state.queue_index.unwrap_or(0);
    out.push(Item::Heading("Queue".into()));
    out.push(Item::Row {
        label: if view.queue { "Hide the queue" } else { "Show the queue" }.into(),
        value: format!("{} of {}", at + 1, state.queue.len()),
        press: Press::Remote(Do::Queue),
    });
    if !view.queue {
        return;
    }
    // An entry this profile may not see comes as 0. It can't be named, and a queue with one in it can't be sent back.
    let seen = |id: &str| !id.is_empty() && id != "0";
    let whole = state.queue.iter().all(|id| seen(id));
    for (entry, id) in state.queue.iter().enumerate() {
        let words = match view.titles.get(id) {
            _ if !seen(id) => "Something you can't see".to_owned(),
            Some(title) => title.clone(),
            None => "Loading…".to_owned(),
        };
        out.push(if whole && entry != at {
            let play = Command { queue: state.queue.clone(), queue_index: Some(entry), ..Command::new("play") };
            Item::Row { label: words, value: String::new(), press: Press::Remote(Do::Send(device.id.clone(), play)) }
        } else {
            Item::Text(if entry == at { format!("{words} · now") } else { words }, Tone::Plain)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::acts_of;

    fn device(change: impl FnOnce(&mut serde_json::Value)) -> Device {
        let mut den = serde_json::json!({
            "id": "a", "name": "Den", "kind": "tv", "userName": "Sam", "online": true, "mine": true, "title": "Harbour",
            "capabilities": {"mediaKinds": ["video"],
                "features": ["seek", "volume", "queue", "audio", "subtitles", "navigate", "rate"]},
            "state": {"status": "playing", "itemId": "7", "positionSec": 10.0, "durationSec": 600.0, "volume": 0.5,
                "audio": "1", "audioTracks": [{"id": "0", "label": "English"}, {"id": "1", "lang": "de"}],
                "subtitleTracks": [{"id": "4"}], "queue": ["7", "8", "9"], "queueIndex": 0}});
        change(&mut den);
        serde_json::from_value(den).unwrap()
    }

    fn cx(devices: &[Device]) -> Cx<'_> {
        Cx {
            allowed: Some(true),
            signed_in: true,
            devices: Some(devices),
            failed: None,
            now: 0,
            target: true,
            off: false,
            low: false,
            hides: false,
        }
    }

    fn words(items: &[Item]) -> Vec<String> {
        let mut out = Vec::new();
        for item in items {
            match item {
                Item::Heading(words) | Item::Text(words, _) => out.push(words.clone()),
                Item::Chips(chips) => out.extend(chips.iter().map(|chip| chip.words.clone())),
                Item::Row { label, .. } | Item::Switch { label, .. } => out.push(label.clone()),
                _ => {}
            }
        }
        out
    }

    fn has(items: &[Item], word: &str) -> bool {
        words(items).iter().any(|one| one == word)
    }

    fn asks(items: &[Item], what: &Do) -> bool {
        acts_of(items).iter().any(|act| *act == Act::Press(Press::Remote(what.clone())))
    }

    #[test]
    fn a_title_is_offered_to_devices_that_play_its_kind_and_taken_from_those_that_play() {
        let den = [device(|_| ())];
        let mut view = View::new(None);
        let page = items(&view, &cx(&den));
        assert!(asks(&page, &Do::Take("a".into())) && !asks(&page, &Do::Give("a".into())), "{:?}", words(&page));
        assert!(has(&page, "Playing Harbour"));
        view.handed = Some(Handed { item: "3".into(), title: "Dunes".into(), kind: "video", send: None });
        let page = items(&view, &cx(&den));
        assert!(asks(&page, &Do::Give("a".into())) && !asks(&page, &Do::Take("a".into())));
        view.handed = Some(Handed { item: "3".into(), title: "Tide".into(), kind: "audio", send: None });
        assert!(!asks(&items(&view, &cx(&den)), &Do::Give("a".into())));
        // One that is away has nothing to press.
        let away = [device(|den| den["online"] = false.into())];
        let page = items(&View::new(None), &cx(&away));
        assert!(
            acts_of(&page)
                .iter()
                .all(|act| matches!(act, Act::Press(Press::Remote(Do::Allow(_) | Do::PlaceButton(_))))),
            "only the switches: {:?}",
            words(&page)
        );
    }

    #[test]
    fn a_profile_that_may_not_sees_no_devices_and_still_has_its_own_switch() {
        let den = [device(|_| ())];
        let page = items(&View::new(None), &Cx { allowed: Some(false), ..cx(&den) });
        assert!(!has(&page, "Den") && asks(&page, &Do::Allow(false)));
    }

    #[test]
    fn another_persons_device_says_whose_and_not_what_may_not_be_seen() {
        let hers = device(|den| {
            den["mine"] = false.into();
            den["hidden"] = true.into();
            den["title"] = serde_json::Value::Null;
        });
        assert_eq!(doing(&hers), "Sam · Playing something");
        let page = items(&View::new(None), &cx(std::slice::from_ref(&hers)));
        assert!(!asks(&page, &Do::Take("a".into())));
    }

    #[test]
    fn a_remote_has_what_the_device_can_answer_with_its_choices_marked() {
        let den = [device(|_| ())];
        let mut view = View::new(None);
        view.go(Some("a".into()));
        let page = items(&view, &cx(&den));
        for word in ["Pause", "Next", "Quieter", "English", "de", "Track 1", "Normal", "OK", "Show the queue"] {
            assert!(has(&page, word), "no {word}: {:?}", words(&page));
        }
        let chosen: Vec<_> = page
            .iter()
            .filter_map(|item| if let Item::Chips(chips) = item { Some(chips) } else { None })
            .flatten()
            .filter(|chip| chip.chosen)
            .map(|chip| chip.words.as_str())
            .collect();
        assert_eq!(chosen, ["de", "Off", "Normal"]);
        let idle = [device(|den| den["state"] = serde_json::json!({"status": "idle"}))];
        let page = items(&view, &cx(&idle));
        assert!(has(&page, "Up") && !has(&page, "Pause") && !has(&page, "Louder"));
        assert!(has(
            &items(&view, &cx(&[])),
            "This device is gone. It shows in the list again when the server is opened on it."
        ));
    }

    #[test]
    fn a_queue_with_something_hidden_in_it_is_shown_and_cant_be_sent_back() {
        let mut view = View::new(None);
        view.go(Some("a".into()));
        view.queue = true;
        view.titles.insert("8".into(), "Dunes".into());
        let sends = |page: &[Item]| {
            acts_of(page)
                .into_iter()
                .filter(|act| matches!(act, Act::Press(Press::Remote(Do::Send(_, command))) if command.kind == "play"))
                .count()
        };
        let open = [device(|_| ())];
        let page = items(&view, &cx(&open));
        assert!(has(&page, "Dunes") && has(&page, "Loading…"));
        assert_eq!(sends(&page), 2);
        let partly = [device(|den| den["state"]["queue"] = serde_json::json!(["7", "8", "0"]))];
        let page = items(&view, &cx(&partly));
        assert!(has(&page, "Something you can't see"));
        assert_eq!(sends(&page), 0);
    }
}
