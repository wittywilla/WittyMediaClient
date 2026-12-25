//! What the games module says, as far as the app goes by it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A game that runs, as starting it or looking at it answers.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub console: String,
    pub core: String,
    pub width: u32,
    pub height: u32,
    pub aspect: f32,
    pub fps: f32,
    pub resumed: bool,
    /// Quarter turns the game asks for, against the clock.
    pub turns: i32,
    pub disc: i64,
    pub discs: Value,
    pub safe_mode: bool,
    pub max_speed: f64,
    pub notices: Vec<String>,
    /// For a console with two screens: how they can be shown, and are.
    pub screens: Option<Screens>,
    /// What can be plugged into each player's port, where the console's emulator offers a choice.
    pub devices: Vec<Port>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Port {
    /// From 0.
    pub port: u8,
    pub types: Vec<Kind>,
    /// What is plugged in now.
    pub current: u32,
}

/// One kind of controller.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Kind {
    pub id: u32,
    pub name: String,
}

impl Kind {
    /// A controller someone holds, by the names emulators give them, and not a light gun, a mouse, a mat or an adapter.
    fn is_controller(&self) -> bool {
        let name = self.name.to_lowercase();
        ["gamepad", "joypad", "controller", "standard", "dualshock", "retropad", "control pad"]
            .iter()
            .any(|one| name.contains(one))
    }
}

impl Port {
    pub fn plugged(&self) -> &str {
        self.types.iter().find(|kind| kind.id == self.current).map_or("", |kind| kind.name.as_str())
    }

    /// What to plug in for someone who plays at this port. A port left on "Auto" can mean that nothing is there, as
    /// with the third and fourth player of a console that takes them through an adapter, which is plugged in once a
    /// controller is in their ports. A port with something else chosen is left as it is.
    pub fn for_a_player(&self) -> Option<u32> {
        if !self.plugged().eq_ignore_ascii_case("auto") {
            return None;
        }
        self.types.iter().find(|kind| kind.is_controller()).map(|kind| kind.id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Screens {
    pub layouts: Vec<String>,
    pub layout: String,
    pub swapped: bool,
}

impl Session {
    /// The names of the game's discs, when it has more than one.
    pub fn discs(&self) -> Vec<String> {
        let numbered = |count: usize| (1..=count).map(|at| format!("Disc {at}")).collect();
        let names = match &self.discs {
            Value::Number(count) => numbered(count.as_u64().unwrap_or(0).min(32) as usize),
            Value::Array(discs) => discs
                .iter()
                .take(32)
                .enumerate()
                .map(|(at, disc)| {
                    let named = disc.as_str().or_else(|| ["label", "name", "title"].iter().find_map(|key| disc.get(key)?.as_str()));
                    named.filter(|name| !name.is_empty()).map_or_else(|| format!("Disc {}", at + 1), str::to_owned)
                })
                .collect(),
            _ => Vec::new(),
        };
        if names.len() > 1 { names } else { Vec::new() }
    }
}

/// How far the game's file is on its way to being played.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Preparing {
    /// `ready`, `waiting`, `reading` or `unpacking`.
    pub state: String,
    pub done: f64,
    pub total: f64,
}

/// A game of the library.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub id: Value,
    pub title: String,
    pub console: String,
    pub console_name: String,
}

/// A save state.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Save {
    pub slot: i64,
    pub updated_at: i64,
    pub has_thumb: bool,
    pub name: String,
}

/// The slots the module keeps for itself.
pub const AUTOMATIC: i64 = 0;
pub const BEFORE_LOAD: i64 = 100;
pub const BEFORE_RESTART: i64 = 101;
/// The slots a person can save in.
pub const SLOTS: std::ops::RangeInclusive<i64> = 1..=99;
/// The longest a save's name may be, in characters.
pub const LONGEST_NAME: usize = 80;

impl Save {
    /// What it is called: its own name, or else its slot's.
    pub fn title(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        match self.slot {
            AUTOMATIC => "Automatic".into(),
            BEFORE_LOAD => "Before the last load".into(),
            BEFORE_RESTART => "Before starting over".into(),
            slot => format!("Slot {slot}"),
        }
    }

    /// A person's own, which they can write over, name and delete.
    pub fn own(&self) -> bool {
        SLOTS.contains(&self.slot)
    }
}

/// A name as the module keeps it: runs of spaces and line breaks are one space, and it isn't too long.
pub fn clean_name(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(LONGEST_NAME).collect()
}

/// The first slot nothing is saved in.
pub fn free_slot(saves: &[Save]) -> Option<i64> {
    SLOTS.into_iter().find(|slot| saves.iter().all(|save| save.slot != *slot))
}

/// One control of a console's pad.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Control {
    pub key: String,
    /// The button's bit. The module says -1 for the D-pad, which is no one button: that reads as [`NO_BUTTON`].
    #[serde(deserialize_with = "button")]
    pub id: u8,
    pub label: String,
    /// `dpad`, `stick`, `face`, `shoulder` or `meta`.
    pub kind: String,
    /// A D-pad that steers with the stick.
    pub stick: bool,
}

pub const NO_BUTTON: u8 = u8::MAX;

fn button<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u8, D::Error> {
    Ok(u8::try_from(i64::deserialize(from)?).unwrap_or(NO_BUTTON))
}

impl Control {
    pub fn is_stick(&self) -> bool {
        self.kind == "stick" || self.stick
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Target {
    pub id: u8,
    pub label: String,
}

/// Where a control is on the screen: its middle in parts of the play area, its size in parts of the shorter side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub opacity: f32,
    pub hidden: bool,
}

pub type Layout = BTreeMap<String, Placement>;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Layouts {
    pub landscape: Option<Layout>,
    pub portrait: Option<Layout>,
}

/// What presses something: a button, one way of an axis, or one way of a D-pad that is an axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Binding {
    pub b: Option<u8>,
    pub a: Option<u8>,
    pub d: i8,
}

pub type PadMap = BTreeMap<String, Option<Binding>>;
pub type KeyMap = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub deadzone: Option<f32>,
    pub threshold: Option<f32>,
    pub stick_dpad: Option<bool>,
    pub turbo: Option<Vec<u8>>,
    pub turbo_hz: Option<f32>,
    pub no_rumble: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Defaults {
    pub gamepad: PadMap,
    pub keyboard: KeyMap,
    pub remote: KeyMap,
    pub touch: Layouts,
    pub options: Options,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub keyboard: Option<KeyMap>,
    pub touch: Layouts,
    /// What the person arranged by the shape of the device, as the module keeps it.
    pub layouts: BTreeMap<String, Value>,
}

/// The console has a touch screen, or a pointer that is aimed.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub pointer: bool,
    pub aim: bool,
}

/// A person's own way of holding a controller or a keyboard.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    /// What its person called it.
    pub name: String,
    pub kind: String,
    /// The controller it is for; empty is any.
    pub controller: String,
    pub console: String,
    pub game: i64,
    /// Its numbers are the controller's own, not the standard ones. The system puts every controller in standard order
    /// here, so these can't be read.
    pub raw: bool,
    pub active: bool,
    pub map: PadMap,
    pub keys: KeyMap,
    pub options: Options,
    pub updated_at: i64,
}

/// A person's own picture behind the drawn pad.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Background {
    /// 0 is none.
    pub version: i64,
    /// `cover` or `contain`.
    pub fit: String,
    /// How much darker it is made, in parts of 100 or of 1.
    pub dim: f32,
}

/// How a console is played.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Controls {
    pub console: String,
    pub pad: Shape,
    pub controls: Vec<Control>,
    pub targets: Vec<Target>,
    pub defaults: Defaults,
    pub saved: Kept,
    pub game: i64,
    pub profiles: Vec<Profile>,
    pub background: Background,
}

/// A person's settings of games, as they come out for this one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(pub Map<String, Value>);

impl Values {
    /// From the module's answer, whose `resolved` has them.
    pub fn read(answer: &Value) -> Self {
        let values = answer.pointer("/resolved/values").or_else(|| answer.get("resolved")).or_else(|| answer.get("values"));
        Self(values.and_then(Value::as_object).cloned().unwrap_or_default())
    }

    pub fn words(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or_default()
    }

    pub fn number(&self, key: &str, or: f64) -> f64 {
        self.0.get(key).and_then(Value::as_f64).filter(|number| number.is_finite()).unwrap_or(or)
    }

    pub fn on(&self, key: &str, or: bool) -> bool {
        self.0.get(key).and_then(Value::as_bool).unwrap_or(or)
    }

    /// How long sound is held on purpose.
    pub fn hold_ms(&self) -> u32 {
        match self.words("audio.latency") {
            "lowest" => 0,
            "smooth" => 150,
            _ => 60,
        }
    }

    /// How pictures are paced, by the number the stream has for it.
    pub fn pace(&self) -> u8 {
        match self.words("emulation.latency") {
            "fastest" => 0,
            "steady" => 2,
            _ => 1,
        }
    }

    /// 0 to 1, and 0 when it is muted.
    pub fn volume(&self) -> f32 {
        if self.on("audio.mute", false) {
            return 0.0;
        }
        self.number("audio.volume", 1.0).clamp(0.0, 1.0) as f32
    }
}

/// Someone in the game with this person.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Holder {
    pub user_id: i64,
    pub name: String,
    /// The player they are, from 1; -1 only watches.
    pub seat: i64,
}

/// Who plays, and for the host the code that lets others in.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Table {
    pub seats: Vec<Holder>,
    pub code: String,
}

/// How to start: what the address says after the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Want {
    pub item: String,
    pub resume: bool,
    pub safe: bool,
    pub slot: Option<i64>,
    /// Another person's game that runs, to take a seat in.
    pub join: Option<String>,
    pub invite: Option<String>,
    /// A code someone typed, to join the game it was made for. Never from an address.
    pub code: Option<String>,
    /// The standalone emulator that is to play it.
    pub emulator: Option<String>,
}

impl Want {
    pub fn read(params: &Map<String, Value>) -> Option<Self> {
        let words = |key: &str| match params.get(key)? {
            Value::String(words) => Some(words.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        };
        let on = |key: &str| match params.get(key) {
            Some(Value::Bool(on)) => *on,
            Some(_) => words(key).is_some_and(|words| words == "1" || words == "true"),
            None => false,
        };
        Some(Self {
            item: words("item").filter(|item| !item.is_empty())?,
            resume: on("resume"),
            safe: on("safe"),
            slot: words("slot").and_then(|slot| slot.parse().ok()),
            join: words("join"),
            invite: words("invite"),
            code: None,
            emulator: words("emulator"),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_address_says_how_a_game_starts() {
        let read = |to: &str| Want::read(&crate::modview::route(to).unwrap().params).unwrap();
        let plain = read("/game/7");
        assert_eq!((plain.item.as_str(), plain.resume, plain.slot), ("7", false, None));
        let resumed = read("/game/7?resume=1&slot=3&safe=1");
        assert_eq!((resumed.resume, resumed.safe, resumed.slot), (true, true, Some(3)));
        assert_eq!(read("/game/7?join=abc").join.as_deref(), Some("abc"));
    }

    #[test]
    fn a_consoles_d_pad_is_no_one_button() {
        // As the module's `/consoles/{console}/controls` begins for every console.
        let answer = json!({"console": "gb", "controls": [
            {"key": "dpad", "id": -1, "label": "D-pad", "kind": "dpad"},
            {"key": "b8", "id": 8, "label": "A", "kind": "face"}]});
        let read: Controls = serde_json::from_value(answer).unwrap();
        assert_eq!(read.controls.iter().map(|control| control.id).collect::<Vec<_>>(), [NO_BUTTON, 8]);
    }

    #[test]
    fn a_save_is_called_by_its_name_or_its_slot() {
        let save = |slot, name: &str| Save { slot, name: name.into(), ..Save::default() }.title();
        assert_eq!(save(3, "Before the bridge"), "Before the bridge");
        assert_eq!((save(3, ""), save(0, ""), save(101, "")), ("Slot 3".into(), "Automatic".into(), "Before starting over".into()));
        assert_eq!(clean_name("  a \n\t b "), "a b");
        assert_eq!(clean_name(&"é".repeat(90)).chars().count(), LONGEST_NAME);
    }

    #[test]
    fn a_free_slot_is_the_first_without_a_save() {
        let saves = [0, 1, 2, 4].map(|slot| Save { slot, ..Save::default() });
        assert_eq!(free_slot(&saves), Some(3));
    }

    #[test]
    fn discs_are_named_only_when_there_is_a_choice() {
        let discs = |discs: Value| Session { discs, ..Session::default() }.discs();
        assert_eq!(discs(json!(1)), Vec::<String>::new());
        assert_eq!(discs(json!(2)), ["Disc 1", "Disc 2"]);
        assert_eq!(discs(json!([{"label": "First"}, {}])), ["First", "Disc 2"]);
    }
}
