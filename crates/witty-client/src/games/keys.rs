//! From what is pressed to what the game's own pad has: which button of a controller, a keyboard or a remote is which, by
//! the console's own ways and the person's profiles, and the shortcuts among them.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use witty_game::Pad;
use witty_shell::Held;

use super::wire::{Binding, Controls, Options, Profile, Values};

pub const SELECT: u8 = 2;
pub const START: u8 = 3;
pub const UP: u8 = 4;
pub const DOWN: u8 = 5;
pub const LEFT: u8 = 6;
pub const RIGHT: u8 = 7;
const L2: u8 = 12;
const R2: u8 = 13;
/// The first of the sticks' eight half-axes: left x less and more, left y, right x, right y.
const STICKS: u8 = 16;
const TARGETS: u8 = 24;

const DEAD: f32 = 0.15;
const PRESSED: f32 = 0.5;
const TURBO_HZ: f32 = 12.0;
/// How long Start is held to open the game's menu.
const HOLD: Duration = Duration::from_secs(1);

/// One controller's, or the keyboard's, way to the game's pad.
#[derive(Clone, Debug, Default)]
pub struct Way {
    /// What presses each target.
    pads: Vec<(u8, Binding)>,
    keys: BTreeMap<String, u8>,
    dead: f32,
    pressed: f32,
    stick_dpad: bool,
    turbo: u16,
    turbo_hz: f32,
    pub no_rumble: bool,
    /// The person's profile in use, by name; empty for the console's own layout.
    pub profile: String,
    /// What was down last: a button held is a little easier to hold than to press.
    before: u16,
}

/// The name profiles know a controller by.
pub fn model(held: &Held) -> String {
    match held.model {
        Some((vendor, product)) => format!("{vendor:04x}:{product:04x}"),
        None => format!("id:{}", held.name.chars().take(116).collect::<String>()),
    }
}

/// The profile that counts: one for this game before one for the console before one for all, and one for this very
/// controller before one for any. The module ranks them the same.
fn profile<'a>(controls: &'a Controls, kind: &str, controller: &str) -> Option<&'a Profile> {
    let rank = |profile: &Profile| {
        let named = !profile.controller.is_empty();
        let level = if profile.game != 0 {
            5
        } else if !profile.console.is_empty() {
            3
        } else {
            1
        };
        (level + i32::from(named), profile.updated_at)
    };
    controls
        .profiles
        .iter()
        .filter(|profile| {
            profile.active
                && profile.kind == kind
                && !profile.raw
                && (profile.controller.is_empty() || profile.controller == controller)
                && (profile.console.is_empty() || profile.console == controls.console)
                && (profile.game == 0 || profile.game == controls.game)
        })
        .max_by_key(|profile| rank(profile))
}

fn known(controls: &Controls) -> BTreeSet<u8> {
    let of_pad = controls.defaults.gamepad.keys().filter_map(|id| id.parse().ok());
    controls.targets.iter().map(|target| target.id).chain(of_pad).filter(|id| *id < TARGETS).collect()
}

impl Way {
    fn with(options: &Options, own: Option<&Options>) -> Self {
        let own = own.cloned().unwrap_or_default();
        let share = |value: Option<f32>, or: f32| value.filter(|value| *value > 0.0 && *value < 1.0).unwrap_or(or);
        let turbo = own.turbo.or_else(|| options.turbo.clone()).unwrap_or_default();
        Self {
            dead: share(own.deadzone, share(options.deadzone, DEAD)),
            pressed: share(own.threshold, share(options.threshold, PRESSED)),
            stick_dpad: own.stick_dpad.or(options.stick_dpad).unwrap_or(false),
            turbo: turbo.iter().filter(|id| **id < 16).fold(0, |all, id| all | 1 << id),
            turbo_hz: own.turbo_hz.or(options.turbo_hz).filter(|hz| (1.0..=30.0).contains(hz)).unwrap_or(TURBO_HZ),
            no_rumble: own.no_rumble.or(options.no_rumble).unwrap_or(false),
            ..Self::default()
        }
    }

    pub fn controller(controls: &Controls, held: &Held) -> Self {
        let own = profile(controls, "gamepad", &model(held));
        let known = known(controls);
        let mut map = controls.defaults.gamepad.clone();
        for (id, binding) in own.into_iter().flat_map(|own| &own.map) {
            map.insert(id.clone(), *binding);
        }
        let pads = map
            .iter()
            .filter_map(|(id, binding)| Some((id.parse::<u8>().ok().filter(|id| known.contains(id))?, (*binding)?)))
            .collect();
        let profile = own.map(|own| own.name.clone()).unwrap_or_default();
        Self { pads, profile, ..Self::with(&controls.defaults.options, own.map(|own| &own.options)) }
    }

    /// The keyboard, and on a television (`remote`) its remote as well, whose arrows and OK are keys too. There the
    /// remote's buttons go first, as in the module's own page: its OK is `Enter`, which a keyboard has for Start.
    pub fn keyboard(controls: &Controls, remote: bool) -> Self {
        let own = profile(controls, "keyboard", "");
        let known = known(controls);
        let mut keys: BTreeMap<String, u8> = BTreeMap::new();
        let id_of = |id: &String| id.parse::<u8>().ok().filter(|id| known.contains(id));
        for (id, code) in &controls.defaults.keyboard {
            if let Some(id) = id_of(id) {
                keys.insert(code.clone(), id);
            }
        }
        for own in controls.saved.keyboard.iter().chain(own.map(|own| &own.keys)) {
            for (id, code) in own {
                let Some(id) = id_of(id) else { continue };
                // One key for it: the one it had does nothing more.
                keys.retain(|_, of| *of != id);
                keys.insert(code.clone(), id);
            }
        }
        if remote {
            for (id, key) in &controls.defaults.remote {
                let code = match key.as_str() {
                    "Select" | "OK" => "Enter",
                    key => key,
                };
                if let Some(id) = id_of(id) {
                    keys.insert(code.to_owned(), id);
                }
            }
        }
        Self { keys, ..Self::with(&controls.defaults.options, own.map(|own| &own.options)) }
    }

    /// The game's button a key presses.
    pub fn target(&self, code: &str) -> Option<u8> {
        self.keys.get(code).copied()
    }

    pub fn has_key(&self, code: &str) -> bool {
        self.keys.contains_key(code)
    }

    /// What a controller holds, as the game's pad. `ms` is any clock: turbo goes by it.
    pub fn read(&mut self, held: &Held, ms: u64) -> Pad {
        let (mut mask, mut halves, mut triggers) = (0u16, [0.0f32; 8], [0.0f32; 2]);
        for (target, binding) in &self.pads {
            let value = match (binding.b, binding.a) {
                (Some(button), _) => held.buttons.get(usize::from(button)).copied().unwrap_or(0.0),
                (None, Some(axis)) => {
                    let value = held.axes.get(usize::from(axis)).copied().unwrap_or(0.0);
                    (if binding.d < 0 { -value } else { value }).max(0.0)
                }
                _ => 0.0,
            };
            if *target >= STICKS {
                let half = &mut halves[usize::from(target - STICKS)];
                *half = half.max(value);
                continue;
            }
            if value > self.point(*target) {
                mask |= 1 << target;
            }
            if *target == L2 || *target == R2 {
                let trigger = &mut triggers[usize::from(target - L2)];
                *trigger = trigger.max(value);
            }
        }
        if self.stick_dpad {
            let (x, y) = round(held.axes[0], held.axes[1], self.dead);
            for (target, value) in [(LEFT, -x), (RIGHT, x), (UP, -y), (DOWN, y)] {
                if value > self.point(target) {
                    mask |= 1 << target;
                }
            }
        }
        let left = round(halves[1] - halves[0], halves[3] - halves[2], self.dead);
        let right = round(halves[5] - halves[4], halves[7] - halves[6], self.dead);
        self.finish(mask, [left.0, left.1, right.0, right.1], triggers, ms)
    }

    /// What keys are held, as the game's pad.
    pub fn read_keys<'a>(&mut self, held: impl Iterator<Item = &'a str>, ms: u64) -> Pad {
        let (mut mask, mut halves) = (0u16, [0.0f32; 8]);
        for target in held.filter_map(|code| self.keys.get(code)) {
            match target.checked_sub(STICKS) {
                Some(half) => halves[usize::from(half)] = 1.0,
                None => mask |= 1 << target,
            }
        }
        let trigger = |id: u8| f32::from(mask >> id & 1);
        let sticks = [halves[1] - halves[0], halves[3] - halves[2], halves[5] - halves[4], halves[7] - halves[6]];
        // Two ways at once are no farther than one.
        let (left, right) = (round(sticks[0], sticks[1], 0.0), round(sticks[2], sticks[3], 0.0));
        self.finish(mask, [left.0, left.1, right.0, right.1], [trigger(L2), trigger(R2)], ms)
    }

    /// Whether a button is held for turbo, so the pad changes by itself.
    pub fn repeats(&self) -> bool {
        self.before & self.turbo != 0
    }

    fn point(&self, target: u8) -> f32 {
        if self.before & 1 << target != 0 { self.pressed * 0.8 } else { self.pressed }
    }

    fn finish(&mut self, mask: u16, sticks: [f32; 4], triggers: [f32; 2], ms: u64) -> Pad {
        self.before = mask;
        let off = (ms as f32 * self.turbo_hz * 2.0 / 1000.0) as u64 % 2 == 1;
        Pad {
            buttons: if off { mask & !self.turbo } else { mask },
            sticks: sticks.map(|value| (value.clamp(-1.0, 1.0) * 32767.0) as i16),
            triggers: triggers.map(|value| (value.clamp(0.0, 1.0) * 255.0) as u8),
        }
    }
}

/// A stick: nothing in its middle, and the whole way from there to its edge.
pub fn round(x: f32, y: f32, dead: f32) -> (f32, f32) {
    let far = x.hypot(y);
    if far <= dead || far == 0.0 {
        return (0.0, 0.0);
    }
    let scale = (far.min(1.0) - dead) / (1.0 - dead) / far;
    (x * scale, y * scale)
}

/// Two players' hands on one pad: a controller and the screen both play the first player.
pub fn both(one: Pad, other: Pad) -> Pad {
    let far = |a: i16, b: i16| if a.unsigned_abs() >= b.unsigned_abs() { a } else { b };
    Pad {
        buttons: one.buttons | other.buttons,
        sticks: std::array::from_fn(|at| far(one.sticks[at], other.sticks[at])),
        triggers: std::array::from_fn(|at| one.triggers[at].max(other.triggers[at])),
    }
}

/// Whether the buttons that open the game's menu are held: Select with Start, or Home.
pub fn asks_menu(held: &Held) -> bool {
    let on = |at: usize| held.buttons[at] > 0.5;
    on(8) && on(9) || on(16)
}

/// Whether Start (Options) is held on a controller.
pub fn holds_start(held: &Held) -> bool {
    held.buttons[9] > 0.5
}

/// Start held down long enough opens the game's menu; a press is still the game's Start.
#[derive(Clone, Copy, Debug, Default)]
pub struct StartHold {
    down: bool,
    due: Option<Instant>,
}

impl StartHold {
    /// Whether Start is down now. Only one that goes down while the game plays is counted.
    pub fn seen(&mut self, down: bool, playing: bool, now: Instant) {
        if !down {
            self.due = None;
        } else if !self.down && playing {
            self.due = Some(now + HOLD);
        }
        self.down = down;
    }

    /// Whether it was held long enough, which is said once.
    pub fn over(&mut self, now: Instant) -> bool {
        let over = self.due.is_some_and(|due| due <= now);
        if over {
            self.due = None;
        }
        over
    }

    /// When to look again.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// What is held now counts no more, until it is let go and pressed again.
    pub fn spent(&mut self) {
        (self.down, self.due) = (true, None);
    }
}

/// Something a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hot {
    FastForward,
    Rewind,
    Slow,
    QuickSave,
    QuickLoad,
    Pause,
    Advance,
    Screenshot,
    Menu,
    Mute,
    Numbers,
}

const HOTS: [(&str, Hot); 11] = [
    ("fastForward", Hot::FastForward),
    ("rewind", Hot::Rewind),
    ("slow", Hot::Slow),
    ("quickSave", Hot::QuickSave),
    ("quickLoad", Hot::QuickLoad),
    ("pause", Hot::Pause),
    ("advance", Hot::Advance),
    ("screenshot", Hot::Screenshot),
    ("menu", Hot::Menu),
    ("mute", Hot::Mute),
    ("osd", Hot::Numbers),
];

const NAMES: [&str; 16] =
    ["b", "y", "select", "start", "up", "down", "left", "right", "a", "x", "l", "r", "l2", "r2", "l3", "r3"];

impl Hot {
    /// Goes on for as long as it is held.
    pub fn held(self) -> bool {
        matches!(self, Self::FastForward | Self::Rewind | Self::Slow)
    }
}

/// The shortcuts, on the game's own buttons, so they follow a controller's profile. While the shortcut button is held,
/// what a shortcut has doesn't reach the game, until it is let go.
#[derive(Clone, Debug, Default)]
pub struct Hotkeys {
    keys: BTreeMap<String, Hot>,
    pads: Vec<(Hot, u16)>,
    with: u16,
    /// Per player: what was down, and what is kept from the game.
    before: [(u16, u16); 8],
}

impl Hotkeys {
    pub fn new(values: &Values) -> Self {
        let bit = |name: &str| NAMES.iter().position(|each| *each == name).map(|at| 1u16 << at);
        let keys = HOTS.iter().filter_map(|(name, hot)| {
            let code = values.words(&format!("hotkeys.key.{name}"));
            (!code.is_empty()).then(|| (code.to_owned(), *hot))
        });
        let pads = HOTS
            .iter()
            .filter(|_| values.on("hotkeys.padCombos", true))
            .filter_map(|(name, hot)| Some((*hot, bit(values.words(&format!("hotkeys.pad.{name}")))?)));
        Self {
            keys: keys.collect(),
            pads: pads.collect(),
            with: bit(values.words("hotkeys.padModifier")).unwrap_or(1 << SELECT),
            before: Default::default(),
        }
    }

    pub fn key(&self, code: &str) -> Option<Hot> {
        self.keys.get(code).copied()
    }

    /// A player's buttons on their way to the game: what is left of them, and the shortcuts that were pressed (`true`) or
    /// let go.
    pub fn filter(&mut self, port: usize, mask: u16, fired: &mut Vec<(Hot, bool)>) -> u16 {
        let Some((before, kept)) = self.before.get_mut(port) else { return mask };
        for (hot, bit) in &self.pads {
            let (on, was) = (mask & bit != 0, *before & bit != 0);
            if mask & self.with != 0 && on && !was && *bit != self.with {
                *kept |= bit;
                fired.push((*hot, true));
            } else if !on && *kept & bit != 0 {
                *kept &= !bit;
                if hot.held() {
                    fired.push((*hot, false));
                }
            }
        }
        *before = mask;
        mask & !*kept
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::games::wire::Target;

    fn controls(profiles: serde_json::Value) -> Controls {
        serde_json::from_value(json!({
            "console": "made-up", "game": 7,
            "targets": [{"id": 0}, {"id": 4}, {"id": 8}, {"id": 12}, {"id": 16}, {"id": 17}],
            "defaults": {
                "gamepad": {"0": {"b": 0}, "8": {"b": 1}, "12": {"b": 6}, "16": {"a": 0, "d": -1}, "17": {"a": 0, "d": 1}},
                "keyboard": {"0": "KeyZ", "8": "KeyX", "4": "ArrowUp"},
                "remote": {"8": "Select"},
            },
            "profiles": profiles,
        }))
        .unwrap()
    }

    fn held(buttons: &[usize]) -> Held {
        let mut held = Held { model: Some((0x1, 0x2)), ..Held::default() };
        buttons.iter().for_each(|at| held.buttons[*at] = 1.0);
        held
    }

    #[test]
    fn a_controller_presses_the_consoles_buttons() {
        let mut way = Way::controller(&controls(json!([])), &held(&[]));
        let mut now = held(&[1, 6]);
        now.axes[0] = -1.0;
        let pad = way.read(&now, 0);
        assert_eq!((pad.buttons, pad.triggers[0], pad.sticks[0]), (1 << 8 | 1 << 12, 255, -32767));
        // At rest a stick that is a little off says nothing.
        now.axes[0] = 0.1;
        assert_eq!(way.read(&now, 0).sticks[0], 0);
    }

    #[test]
    fn the_nearest_profile_counts() {
        let of = |id: i64, controller: &str, game: i64, to: serde_json::Value| {
            json!({"id": id, "kind": "gamepad", "active": true, "controller": controller, "game": game, "map": to})
        };
        let all = json!([
            of(1, "", 0, json!({"0": {"b": 3}})),
            of(2, "0001:0002", 7, json!({"0": {"b": 2}, "8": null})),
            of(3, "", 8, json!({"0": {"b": 5}})),
        ]);
        let mut way = Way::controller(&controls(all), &held(&[]));
        assert_eq!(way.read(&held(&[2, 1]), 0).buttons, 1);
        assert_eq!(way.read(&held(&[0, 3, 5]), 0).buttons, 0);
    }

    #[test]
    fn a_controller_knows_the_profile_it_plays_by() {
        let all = json!([{"name": "Mine", "kind": "gamepad", "active": true}]);
        assert_eq!(Way::controller(&controls(all), &held(&[])).profile, "Mine");
        assert_eq!(Way::controller(&controls(json!([])), &held(&[])).profile, "");
    }

    #[test]
    fn a_remotes_ok_is_a_key_and_a_changed_key_leaves_its_old_one() {
        let mut data = controls(json!([]));
        data.saved.keyboard = Some([("0".to_owned(), "KeyQ".to_owned())].into());
        let mut way = Way::keyboard(&data, true);
        assert_eq!(way.read_keys(["Enter"].into_iter(), 0).buttons, 1 << 8);
        assert_eq!(way.read_keys(["KeyZ"].into_iter(), 0).buttons, 0);
        assert_eq!(way.read_keys(["KeyQ"].into_iter(), 0).buttons, 1);
        assert!(!Way::keyboard(&data, false).has_key("Enter"));
    }

    #[test]
    fn on_a_television_ok_is_the_remotes_button_though_the_keyboard_has_enter_too() {
        // As the module gives them: Enter is Start (3) on a keyboard, and A (8) on a remote.
        let mut data = controls(json!([]));
        data.defaults.keyboard = [("3".to_owned(), "Enter".to_owned()), ("8".to_owned(), "KeyX".to_owned())].into();
        data.defaults.remote = [("8".to_owned(), "Enter".to_owned())].into();
        data.targets = [3, 8].map(|id| Target { id, label: String::new() }).into();
        assert_eq!(Way::keyboard(&data, true).read_keys(["Enter"].into_iter(), 0).buttons, 1 << 8);
        assert_eq!(Way::keyboard(&data, false).read_keys(["Enter"].into_iter(), 0).buttons, 1 << 3);
    }

    #[test]
    fn a_shortcut_is_kept_from_the_game_until_it_is_let_go() {
        let values = Values(
            json!({"hotkeys.padModifier": "select", "hotkeys.pad.rewind": "l"}).as_object().unwrap().clone(),
        );
        let mut hot = Hotkeys::new(&values);
        let (select, left) = (1 << SELECT, 1 << 10);
        let mut fired = Vec::new();
        assert_eq!(hot.filter(0, left, &mut fired), left);
        assert_eq!(hot.filter(0, 0, &mut fired), 0);
        assert_eq!(hot.filter(0, select | left, &mut fired), select);
        assert_eq!(hot.filter(0, left, &mut fired), 0);
        assert_eq!(hot.filter(0, 0, &mut fired), 0);
        assert_eq!(fired, [(Hot::Rewind, true), (Hot::Rewind, false)]);
    }

    #[test]
    fn start_held_for_a_second_asks_once() {
        let (now, second) = (Instant::now(), Duration::from_secs(1));
        let mut hold = StartHold::default();
        hold.seen(true, true, now);
        assert!(!hold.over(now + second / 2));
        hold.seen(true, true, now + second / 2);
        assert!(hold.over(now + second));
        hold.seen(true, true, now + second);
        assert!(!hold.over(now + second * 3));
        // A press that is let go is the game's alone.
        hold.seen(false, true, now);
        hold.seen(true, true, now);
        hold.seen(false, true, now + second / 2);
        assert!(!hold.over(now + second * 2));
        // What closed the menu and is still held doesn't open it again.
        hold.spent();
        hold.seen(true, true, now);
        assert_eq!(hold.due(), None);
    }

    #[test]
    fn the_menu_opens_with_select_and_start_or_home() {
        assert!(asks_menu(&held(&[8, 9])) && asks_menu(&held(&[16])) && !asks_menu(&held(&[9])));
    }
}
