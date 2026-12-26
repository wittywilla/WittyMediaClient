//! A television that stands in the room, virtual or real: chosen from five of their time (`sets/`), carried, turned and
//! resized, worked by its own knobs and by the remote in the other hand, and showing the app's live channel.
//!
//! What it shows is `glass.rs`, its aerial `aerial.rs`, what can be touched `touch.rs`, and where it stands `place.rs`.
//! `stage.rs` gives it the hands and does what they came to; [`Tv::hand_over`] gives it to the painter.

use std::f32::consts::{PI, TAU};
use std::thread::JoinHandle;

use glam::{Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use witty_paint::{Fit, Gpu, Marks, Matrix, Pictures, Pixels, Placement, Text, Video, Views};
use witty_scene::{Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle};

use crate::board::{Board, Kit};
use crate::plate::{self, Ui};
use crate::render::{Behind, Painter};
use crate::rooms;
use crate::sets::draw::{Dip, Light, Standing};
use crate::sets::probe::Probe;
use crate::sets::{self, Era, Set, level_at, parts};
use crate::sheet::{PAINT, Plain, Sheet};
use crate::space::{Pose, Shape, Which};
use rest::{Heights, Top, Way};
use touch::Near;

mod aerial;
mod glass;
mod place;
mod rest;
mod touch;

pub use aerial::Aerial;
pub use glass::{Glass, Shown, Want, number};
pub use place::Spot;
pub use rest::Rest;
pub use touch::{Deed, Knob, Target, Touch, Works};

/// How large it can be made, of the size it was built in.
pub const SIZES: (f32, f32) = (0.5, 2.0);
/// How large it is until somebody pulls it: a big set for a living room.
pub const USUAL_SIZE: f32 = 1.5;
/// The static that belongs to an old set, while the person has it on.
const USUAL_FUZZ: f32 = 0.24;
/// How far a wrist turns for one click of a knob, in radians.
const CLICK: f32 = 0.38;
/// How high a fingertip has to be over a key before it can press it, and where it does, in metres.
const ARMED: f32 = 0.010;
const PRESSED: f32 = 0.002;
/// How near to the remote a look with the hand has to pass for its name to show while it lies somewhere, in radians.
const GLIMPSE: f32 = 0.30;
/// How long the set is held before a tap becomes carrying it, in seconds, and how far a hand may stray meanwhile.
const HELD: f32 = 0.30;
const STRAY: f32 = 0.05;
/// How long a thump is seen, in seconds.
const SHAKES: f32 = 0.5;
/// The remote's name plate, over it.
const TAG_SCALE: f32 = plate::NAME_SCALE;
/// How long the words on its picture stay, in seconds.
const SAID: f32 = 1.8;
/// How far it may be moved before what is around it is looked at again, in metres.
const ELSEWHERE: f32 = 0.6;

mod era_words {
    use super::Era;
    use serde::{Deserialize, Deserializer, Serializer};

    #[expect(clippy::trivially_copy_pass_by_ref, reason = "serde gives a reference")]
    pub fn serialize<S: Serializer>(era: &Era, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(era.file())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Era, D::Error> {
        let name = String::deserialize(from)?;
        Ok(Era::ALL.into_iter().find(|era| era.file() == name).unwrap_or(Era::Fifties))
    }
}

/// How its picture comes in. Static and interference are for sets with a tube, and calm mode shows neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reception {
    Clean,
    /// A little static over the picture, as an old set has.
    #[default]
    Static,
    /// Faint static, and a soft band that rolls slowly up the picture.
    Interference,
}

impl Reception {
    pub const ALL: [Self; 3] = [Self::Clean, Self::Static, Self::Interference];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Clean => "Clean",
            Self::Static => "Static",
            Self::Interference => "Interference",
        }
    }
}

mod remote_words {
    use super::Era;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[expect(clippy::ref_option, reason = "serde gives a reference")]
    pub fn serialize<S: Serializer>(era: &Option<Era>, to: S) -> Result<S::Ok, S::Error> {
        era.map(Era::file).serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Era>, D::Error> {
        let name = Option::<String>::deserialize(from)?;
        Ok(name.and_then(|name| Era::ALL.into_iter().find(|era| era.file() == name)))
    }
}

/// What the person chose of it, kept with the headset's other settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// It stands there.
    pub stands: bool,
    #[serde(with = "era_words")]
    pub era: Era,
    pub size: f32,
    pub reception: Reception,
    /// The remote is in a hand: the one that doesn't point, unless it was taken with the other.
    pub remote: bool,
    /// Which set's remote it is. `None`: the one that belongs to the set.
    #[serde(with = "remote_words")]
    pub remote_style: Option<Era>,
    /// Where it lies while no hand has it. `None`: on the set.
    pub rest: Option<Rest>,
    /// How much colour there is.
    pub colour: f32,
    /// Where it was put in each room, and in the real one.
    pub spots: [Option<Spot>; 4],
}

impl Choice {
    /// How large the set is drawn. Today's panel is built far wider than the old cabinets, so it takes less of the same.
    pub fn scale(&self) -> f32 {
        self.size * if self.era == Era::Today { 0.72 } else { 1.0 }
    }
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            stands: false,
            era: Era::Seventies,
            size: USUAL_SIZE,
            reception: Reception::Static,
            remote: true,
            remote_style: None,
            rest: None,
            colour: 1.0,
            spots: [None; 4],
        }
    }
}

impl Choice {
    pub fn within(mut self) -> Self {
        let usual = Self::default();
        let keep = |value: f32, (least, most): (f32, f32), usual: f32| {
            if value.is_finite() { value.clamp(least, most) } else { usual }
        };
        self.size = keep(self.size, SIZES, usual.size);
        self.colour = keep(self.colour, (0.0, 1.0), usual.colour);
        for spot in &mut self.spots {
            *spot = spot.filter(Spot::is_sound);
        }
        self.rest = self.rest.filter(Rest::is_sound);
        self
    }

    pub fn remote_era(&self) -> Era {
        self.remote_style.unwrap_or(self.era)
    }

    pub fn spot(&self, behind: Behind) -> Spot {
        place::index(behind).and_then(|at| self.spots[at]).unwrap_or_else(|| place::first(Vec3::ZERO, 0.0))
    }

    /// Puts a set that was never put anywhere in this place before the person, who is at `at` in it and looks
    /// `heading`. Returns whether it did.
    pub fn welcome(&mut self, behind: Behind, at: Vec3, heading: f32) -> bool {
        let new = place::index(behind).is_some_and(|k| self.spots[k].is_none());
        if new {
            self.put(behind, place::first(at, heading));
        }
        new
    }

    pub fn put(&mut self, behind: Behind, spot: Spot) {
        if let Some(at) = place::index(behind) {
            self.spots[at] = Some(spot);
        }
    }
}

/// When a set is from, as the menu says it.
pub const fn years(era: Era) -> &'static str {
    match era {
        Era::Fifties => "1950s",
        Era::Seventies => "1970s",
        Era::Eighties => "1980s",
        Era::Nineties => "1990s",
        Era::Today => "Today",
    }
}

/// What a hand points at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub target: Target,
    pub remote: bool,
    /// How far along the ray. 0: the hand is at it.
    pub far: f32,
}

impl Aim {
    /// The hand itself is at it, and no ray.
    pub fn is_near(&self) -> bool {
        self.far <= 0.0
    }
}

/// How the set's knobs stand by what they work on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Real {
    /// How loud it is, from 0 to 1.
    pub loud: f32,
    /// The channel that is on.
    pub channel: Option<f32>,
}

/// What a hand has hold of.
#[derive(Clone, Copy, Debug)]
enum Grip {
    Key {
        target: Target,
        remote: bool,
    },
    /// `start`: how the knob stood.
    Turn {
        target: Target,
        roll: f32,
        clicks: i32,
        ever: bool,
        start: f32,
    },
    Slide {
        target: Target,
        from: f32,
        clicks: i32,
    },
    Rod {
        which: usize,
        was: Quat,
        from: Vec3,
        far: f32,
    },
    Body {
        since: f32,
        ray: Pose,
        far: f32,
        off: Vec3,
        roll: f32,
        carries: bool,
        squeezed: bool,
    },
}

/// What came of a hand on the set.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Came {
    pub deed: Option<Deed>,
    /// A buzz in that hand, from 0 to 1.
    pub buzz: f32,
    /// Where it stands or how large it is changed, and is to be kept.
    pub moved: bool,
}

struct Loaded {
    era: Era,
    set: Set,
    /// Whose remote it is, and that set when it isn't this one.
    remote: (Era, Option<Set>),
    touch: Touch,
    top: Top,
}

fn load(era: Era, remote: Era) -> Option<Box<Loaded>> {
    let set = Set::load(era)?;
    let mut touch = Touch::of(era, &set);
    let other = if remote == era { None } else { Some(Set::load(remote)?) };
    if let Some(other) = &other {
        let keys = Touch::of(remote, other);
        (touch.keys, touch.remote) = (keys.keys, keys.remote);
    }
    let top = Top::of(era, &set);
    Some(Box::new(Loaded { era, set, remote: (remote, other), touch, top }))
}

/// The set, whether it is there or not.
pub struct Tv {
    /// Less movement was asked for: a knock on the cabinet doesn't shake it.
    pub still: bool,
    glass: Glass,
    aerial: Aerial,
    on: bool,
    /// The set that is there, and what can be touched on it.
    here: Option<(Era, Touch)>,
    /// Whose remote that is.
    held_remote: Era,
    loading: Option<JoinHandle<Option<Box<Loaded>>>>,
    fresh: Option<Box<Loaded>>,
    /// How far the set that is there reaches to each side, before it is scaled.
    wide: f32,
    /// Which the painter has: the set, and the set whose remote it is.
    given: Option<(usize, usize)>,
    probing: Option<JoinHandle<Probe>>,
    probed: Option<(Behind, Vec3)>,
    probe: Option<Probe>,
    /// The painter has something around the set, if only an ordinary room's light.
    surrounded: bool,
    /// A frame that stands in for a channel, for pictures drawn without a headset or a server.
    stand_in: Option<(u32, u32, Vec<u8>)>,
    grips: [Option<Grip>; 2],
    /// A fingertip is far enough over a key to press it, and one that did holds it down.
    armed: [bool; 2],
    poked: [bool; 2],
    /// The set's own shape, and the room's, to put the remote down on.
    top: Option<Top>,
    heights: Option<Heights>,
    measuring: Option<JoinHandle<Heights>>,
    /// The remote on its way, where it was drawn last as the room sees it, and what that went by.
    way: Option<Way>,
    lay: Option<(Pose, (bool, usize, Option<Rest>))>,
    landed: bool,
    /// Where the knobs of picture and sound stand, from -1 to 1 (`Knob`).
    knobs: [f32; Knob::COUNT],
    /// Calm was asked for: a picture off its hold stands still.
    calm: bool,
    /// The stick is over while a hand holds a knob, and has to come back.
    flicked: [bool; 2],
    /// How far each part is moved: turned, or pushed along, in parts of its way.
    turned: Vec<f32>,
    flap: bool,
    shaken: f32,
    time: f32,
    said: Option<(String, f32)>,
    /// The picture, and what it was drawn from.
    painter: Option<(Gpu, (u32, u32))>,
    sheet: Option<Sheet>,
    drawn: Option<(u64, Vec<String>, Option<String>)>,
    tag: Board,
    tagged: Option<(&'static str, Vec3)>,
    /// How much larger the person asks text to be: the names of what is pointed at grow with it.
    large: f32,
}

impl Default for Tv {
    fn default() -> Self {
        Self {
            glass: Glass::default(),
            aerial: Aerial::default(),
            on: false,
            here: None,
            held_remote: Era::Seventies,
            loading: None,
            fresh: None,
            wide: 0.0,
            given: None,
            probing: None,
            probed: None,
            probe: None,
            surrounded: false,
            stand_in: None,
            grips: [None; 2],
            armed: [false; 2],
            poked: [false; 2],
            top: None,
            heights: None,
            measuring: None,
            way: None,
            lay: None,
            landed: false,
            knobs: [0.0; Knob::COUNT],
            calm: false,
            flicked: [false; 2],
            turned: Vec::new(),
            flap: false,
            shaken: 0.0,
            still: false,
            time: 0.0,
            said: None,
            painter: None,
            sheet: None,
            drawn: None,
            tag: Board::new(Which::Bar, TAG_SCALE),
            tagged: None,
            large: 1.0,
        }
    }
}

/// Where everything about the set is, for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub behind: Behind,
    /// The room's origin on the floor, as the person sits.
    pub origin: Pose,
    /// How high the real room's floor is from there.
    pub floor: f32,
    /// Where a remote in each hand is.
    pub hands: [Option<Pose>; 2],
    /// Where each hand touches: a first finger's tip, or a controller's front.
    pub tips: [Option<Vec3>; 2],
    /// Which hand has the remote, when one does.
    pub holder: usize,
}

impl Room {
    /// How high the floor is where the set stands.
    pub fn floor_at(&self, spot: &Spot) -> f32 {
        if self.behind == Behind::Real { self.floor } else { place::floor(self.behind, spot) }
    }
}

/// What a knob or a slider does when it goes `by` clicks.
fn worked(deed: Deed, by: i32) -> Deed {
    match deed {
        Deed::Power | Deed::Volume(_) => Deed::Volume(by),
        Deed::Knob(knob, _) => Deed::Knob(knob, by),
        _ => Deed::Channel(by),
    }
}

/// A push of the stick to a side, once until it comes back.
fn flick(flicked: &mut bool, stick: f32) -> Option<i32> {
    if *flicked {
        *flicked = stick.abs() > 0.35;
        return None;
    }
    *flicked = stick.abs() > 0.7;
    flicked.then_some(if stick > 0.0 { 1 } else { -1 })
}

/// How far a hand is rolled about what it points along.
fn roll(ray: &Pose) -> f32 {
    ((ray.turn * Vec3::X).y).atan2((ray.turn * Vec3::Y).y)
}

/// The smallest turn from one angle to another.
fn round(by: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (by + PI).rem_euclid(TAU) - PI
}

/// Where the remote lies in a hand: its keys up, and its end to where the hand points.
pub fn in_hand(hand: &Pose) -> Pose {
    hand.then(&Pose::new(Vec3::new(0.0, 0.025, -0.055), held_so()))
}

/// How it lies in a hand that points ahead.
pub fn held_so() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.35)
}

/// How a knob or slider of a set stands by what it works on: an angle, or how far along its way. `None`: it stays as it was
/// left. The dials are printed on the sets (`sets/fifties.rs`, `sets/seventies.rs`): channel 2 is at the top.
fn stands_at(era: Era, name: &str, knobs: &[f32; Knob::COUNT], colour: f32, real: &Real) -> Option<f32> {
    let knob = |knob: Knob| knobs[knob as usize];
    let along = |made: f32, part: f32| (-0.036 + 0.072 * part.clamp(0.0, 1.0) - made) / 0.05;
    let vhf = real.channel.filter(|channel| *channel < 14.0).map(|channel| (channel.floor() - 2.0).max(0.0));
    let turned = match (era, name) {
        (Era::Fifties, "channel knob") => TAU * vhf? / 12.0,
        (Era::Fifties, "volume knob") => (real.loud - 0.5) * 1.45 * PI,
        (Era::Fifties, "fine tuning") => knob(Knob::FineTuning) * 2.0,
        (Era::Fifties, "tone ring") => knob(Knob::Tone) * 2.0,
        // Its last place is for the other dial, which has the channels from 14 on.
        (Era::Seventies, "channel knob") => TAU * real.channel.map(|_| vhf.unwrap_or(12.0))? / 13.0,
        (Era::Seventies, "UHF knob") => {
            TAU * ((real.channel.filter(|channel| *channel >= 14.0)? - 14.0) * 6.0 / 11.0).min(35.0) / 36.0
        }
        (Era::Seventies, "volume slider") => return Some(along(-0.018, real.loud)),
        (Era::Seventies, "color slider") => return Some(along(0.006, colour)),
        (Era::Seventies, "tint slider") => return Some(along(0.014, (knob(Knob::Tint) + 1.0) / 2.0)),
        _ => return None,
    };
    // To the right is more.
    Some(-turned)
}

/// How many steps a slider has from one end to the other, which are 72 mm apart.
fn steps_of(deed: Deed) -> f32 {
    match deed {
        Deed::Volume(_) => 20.0,
        Deed::Knob(..) => 8.0,
        _ => 10.0,
    }
}

impl Tv {
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// It is there to be seen and touched.
    pub fn is_here(&self) -> bool {
        self.here.is_some()
    }

    pub fn half_wide(&self) -> f32 {
        self.wide
    }

    pub fn aerial(&self) -> &Aerial {
        &self.aerial
    }

    /// Whether the set that stands there has rods.
    pub fn has_rods(&self) -> bool {
        self.here.as_ref().is_some_and(|(_, touch)| touch.rods.is_some())
    }

    pub fn switch(&mut self, on: bool) {
        self.on = on;
    }

    pub fn knob(&self, knob: Knob) -> f32 {
        self.knobs[knob as usize]
    }

    /// Turns a knob by so many quarters, or with 0 presses it: a quarter on, and from the end round to the other one.
    /// Returns what the glass says of it.
    pub fn turn_knob(&mut self, knob: Knob, by: i32) -> String {
        let steps = (self.knobs[knob as usize] * 4.0).round() as i32;
        let now = match by {
            0 if steps >= 4 => -4,
            0 => steps + 1,
            by => (steps + by).clamp(-4, 4),
        };
        self.knobs[knob as usize] = now as f32 / 4.0;
        format!("{} {}", knob.words(), if now == 0 { "0".to_owned() } else { format!("{now:+}") })
    }

    pub fn reset_aerial(&mut self) {
        self.aerial.reset();
    }

    /// Says something on the picture for a moment.
    pub fn say(&mut self, words: String) {
        self.said = Some((words, 0.0));
    }

    /// Keeps words on the glass for as long as this is called, under whatever else is said.
    pub fn hint(&mut self, words: &str) {
        if self.said.as_ref().is_none_or(|(said, _)| said == words) {
            self.say(words.to_owned());
        }
    }

    /// There are words to put on the glass.
    pub fn says(&self) -> bool {
        self.said.is_some()
    }

    pub fn show_number(&mut self, words: &str) {
        self.glass.show_number(number(words));
    }

    /// The person or the room moved, so nothing is held any more.
    pub fn let_go(&mut self, hand: usize) {
        self.grips[hand] = None;
        (self.armed[hand], self.poked[hand]) = (false, false);
    }

    pub fn holds(&self, hand: usize) -> bool {
        self.grips[hand].is_some()
    }

    /// A hand carries the whole of it.
    pub fn is_carried(&self) -> bool {
        self.grips.iter().flatten().any(|grip| matches!(grip, Grip::Body { carries: true, .. }))
    }

    fn pose(&self, choice: &Choice, room: &Room) -> Pose {
        let spot = choice.spot(room.behind);
        room.origin.then(&spot.pose(room.floor_at(&spot)))
    }

    /// A ray as the set sees it, whatever its size.
    fn inside(&self, ray: &Pose, choice: &Choice, room: &Room) -> Pose {
        let ray = self.pose(choice, room).inverse().then(ray);
        Pose::new(ray.at / choice.scale(), ray.turn)
    }

    /// How the aerial's rods lean now, as their tips.
    fn tips(&self, touch: &Touch) -> Option<[Vec3; 2]> {
        let rods = touch.rods?;
        Some([0, 1].map(|which| rods[which].0 + self.aerial.rod(which) * (rods[which].1 - rods[which].0)))
    }

    /// Half the remote's size on its back, and how thick it is under its middle.
    fn remote_size(touch: &Touch) -> (Vec2, f32) {
        let (least, most) = touch.remote;
        (Vec2::new(most.x - least.x, most.y - least.y) / 2.0, -least.z)
    }

    /// Where the remote belongs now, as the person sits: in a hand, or where it lies. `None` while the hand that has it isn't
    /// seen.
    fn remote_home(&self, choice: &Choice, room: &Room) -> Option<Pose> {
        let (era, touch) = self.here.as_ref()?;
        if choice.remote {
            return room.hands[room.holder];
        }
        let index = place::index(room.behind)?;
        let (_, thick) = Self::remote_size(touch);
        // One that lies on another set, or in another room, comes to lie on this set.
        let rest = choice.rest.filter(|rest| rest.room == index && rest.on.is_none_or(|on| on == *era));
        let rest = rest.or_else(|| self.on_set(*era, touch, (choice, room), index));
        let rest = rest?;
        let up = Vec3::Y * (thick + 0.001);
        Some(match rest.on {
            Some(_) => self
                .pose(choice, room)
                .then(&Pose::new(Vec3::from(rest.at) * choice.scale() + up, rest::flat(rest.turn))),
            None => room.origin.then(&Pose::new(Vec3::from(rest.at) + up, rest::flat(rest.turn))),
        })
    }

    /// Where it lies until somebody puts it somewhere: on the set's top, near its front and to the right, or on the floor
    /// before a set that has no top.
    fn on_set(&self, era: Era, touch: &Touch, (choice, room): (&Choice, &Room), index: usize) -> Option<Rest> {
        let turn = rest::LIES;
        if let Some(shelf) = self.top.as_ref().and_then(|top| top.shelf) {
            return Some(Rest { on: Some(era), room: index, at: shelf.to_array(), turn });
        }
        let before = self.pose(choice, room).then(&Pose::new(Vec3::new(0.30, 0.05, 0.35), rest::flat(turn)));
        let within = room.origin.inverse().then(&before);
        let (half, _) = Self::remote_size(touch);
        Some(self.on_room(&within, half, index, room))
    }

    /// On what the room has under a place that it sees so.
    fn on_room(&self, within: &Pose, half: Vec2, index: usize, room: &Room) -> Rest {
        let turn = rest::turn_of(within.turn);
        let drawn = self.heights.as_ref().filter(|heights| room.behind == Behind::Room(heights.kind));
        let high = drawn.and_then(|heights| heights.under(within.at, turn, half)).filter(|y| *y < within.at.y + 0.10);
        let floor = if room.behind == Behind::Real { room.floor } else { 0.0 };
        Rest { on: None, room: index, at: within.at.with_y(high.unwrap_or(floor)).to_array(), turn }
    }

    /// Where the remote is now, as the person sits.
    pub fn remote_pose(&self, choice: &Choice, room: &Room) -> Option<Pose> {
        let home = self.remote_home(choice, room)?;
        Some(self.way.as_ref().map_or(home, |way| {
            let back = room.origin.inverse();
            room.origin.then(&way.at(&back.then(&home)))
        }))
    }

    /// The remote's far end, that points at the set.
    pub fn remote_end(&self, choice: &Choice, room: &Room) -> Option<Vec3> {
        let (_, touch) = self.here.as_ref()?;
        Some(self.remote_pose(choice, room)?.point(Vec3::new(0.0, touch.remote.1.y, 0.0)))
    }

    /// Where the control or key is that does this, as the person sits.
    pub fn find(&self, deed: Deed, remote: bool, choice: &Choice, room: &Room) -> Option<Vec3> {
        let (_, touch) = self.here.as_ref()?;
        let one = if remote { &touch.keys } else { &touch.targets }.iter().find(|one| one.deed == deed)?;
        if remote {
            return Some(self.remote_pose(choice, room)?.point(one.at));
        }
        let at = touch.now(one, &self.turned);
        Some(self.pose(choice, room).point(at.at * choice.scale()))
    }

    /// What is under the remote where a hand lets go of it.
    pub fn put_down(&self, choice: &Choice, room: &Room) -> Option<Rest> {
        let (era, touch) = self.here.as_ref()?;
        let index = place::index(room.behind)?;
        let held = self.remote_pose(choice, room)?;
        let (half, _) = Self::remote_size(touch);
        let set = self.pose(choice, room);
        let size = choice.scale();
        // On the set, when that is under it, and else on what the room has there.
        let within = set.inverse().then(&held);
        let turn = rest::turn_of(within.turn);
        let from = within.at / size + Vec3::Y * 0.04;
        if let Some(high) = self.top.as_ref().and_then(|top| top.under(from, turn, half / size)).filter(|y| *y > 0.03) {
            return Some(Rest { on: Some(*era), room: index, at: from.with_y(high).to_array(), turn });
        }
        let within = room.origin.inverse().then(&held);
        Some(self.on_room(&within, half, index, room))
    }

    /// The remote has come to lie somewhere since this was last asked.
    pub fn take_landed(&mut self) -> bool {
        std::mem::take(&mut self.landed)
    }

    /// Lets the remote go its way: whenever it belongs somewhere else than it did, it moves there from where it was.
    pub fn follow(&mut self, choice: &Choice, room: &Room, dt: f32) {
        if !choice.stands || self.here.is_none() {
            (self.way, self.lay) = (None, None);
            return;
        }
        let by = (choice.remote, if choice.remote { room.holder } else { 0 }, choice.rest);
        let Some(home) = self.remote_home(choice, room) else { return };
        let back = room.origin.inverse();
        if let Some((was, before)) = self.lay
            && before != by
        {
            let home = back.then(&home);
            self.way = Some(if choice.remote { Way::to_hand(was) } else { Way::down(was, &home) });
        }
        if let Some(way) = &mut self.way {
            let (there, fell) = way.step(dt);
            if there {
                (self.way, self.landed) = (None, fell);
            }
        }
        self.lay = self.remote_pose(choice, room).map(|pose| (back.then(&pose), by));
    }

    /// What a hand is at, with no ray between: a key of the remote, or a control of the set.
    fn near(&self, at: usize, choice: &Choice, room: &Room) -> Option<(Near, bool)> {
        let (_, touch) = self.here.as_ref()?;
        let tip = room.tips[at]?;
        if !(choice.remote && at == room.holder)
            && let Some(pose) = self.remote_pose(choice, room)
            && let Some(near) = touch.near_remote(pose.inverse().point(tip))
        {
            return Some((near, true));
        }
        let size = choice.scale();
        let within = self.pose(choice, room).inverse().point(tip) / size;
        touch.near_set(within, size, self.tips(touch), &self.turned).map(|near| (near, false))
    }

    /// What a hand is at or points at, if that is nearer than `before`.
    pub fn aim(&self, at: usize, ray: &Pose, choice: &Choice, room: &Room, before: Option<f32>) -> Option<Aim> {
        let (_, touch) = self.here.as_ref()?;
        if let Some((near, remote)) = self.near(at, choice, room) {
            return Some(Aim { target: near.target, remote, far: 0.0 });
        }
        let has = choice.remote && at == room.holder;
        let remote = self.remote_pose(choice, room).filter(|_| !has).and_then(|pose| {
            let ray = pose.inverse().then(ray);
            let (target, far) = if choice.remote { touch.on_remote(&ray) } else { touch.on_lying(&ray, 0.0) }?;
            Some(Aim { target, remote: true, far })
        });
        let aim = remote.or_else(|| {
            let within = self.inside(ray, choice, room);
            let tip = room.tips[at].map(|tip| self.pose(choice, room).inverse().point(tip) / choice.scale());
            if let Some(tip) = tip.filter(|tip| touch.at_body(*tip, choice.scale())) {
                let words = "Hold to move, tap to thump";
                let target = Target { part: 0, at: tip, reach: 0.0, deed: Deed::Body, works: Works::Press, words };
                return Some(Aim { target, remote: false, far: 0.0 });
            }
            let (target, far) = touch.on_set(&within, self.tips(touch), &self.turned)?;
            Some(Aim { target, remote: false, far: far * choice.scale() })
        })?;
        before.is_none_or(|before| aim.far < before).then_some(aim)
    }

    /// Where the remote lies, when a hand points about there and at nothing else: so that it is found again.
    fn glimpsed(&self, rays: &[Option<Pose>; 2], choice: &Choice, room: &Room) -> Option<Vec3> {
        let (_, touch) = self.here.as_ref().filter(|_| !choice.remote)?;
        let pose = self.remote_pose(choice, room)?;
        let about = |ray: &Pose| touch.on_lying(&pose.inverse().then(ray), GLIMPSE).is_some();
        rays.iter().flatten().any(about).then_some(pose.at)
    }

    /// A fingertip on a key presses it, with no pinch and no trigger. Returns what it came to as it goes down.
    pub fn poke(&mut self, at: usize, choice: &Choice, room: &Room) -> Option<Aim> {
        let near = self.near(at, choice, room).filter(|(near, _)| {
            near.target.works == Works::Press && !matches!(near.target.deed, Deed::Rod(_) | Deed::Body | Deed::Remote)
        });
        let Some((near, remote)) = near else {
            // Gone right through it is still on it, until it is back out.
            self.armed[at] = false;
            return None;
        };
        if near.over > ARMED {
            self.armed[at] = true;
        }
        let down = self.armed[at] && near.over < PRESSED && self.grips[at].is_none();
        if !down {
            return None;
        }
        (self.armed[at], self.poked[at]) = (false, true);
        Some(Aim { target: near.target, remote, far: 0.0 })
    }

    /// The fingertip that pressed a key has left it.
    pub fn is_unpoked(&self, at: usize, choice: &Choice, room: &Room) -> bool {
        self.poked[at] && self.near(at, choice, room).is_none_or(|(near, _)| near.over > ARMED)
    }

    /// A hand closed on what it aims at. `squeezed`: with its grip, which carries the set at once.
    pub fn press(
        &mut self,
        hand: usize,
        ray: &Pose,
        aim: &Aim,
        squeezed: bool,
        (choice, room): (&Choice, &Room),
    ) -> Came {
        let target = aim.target;
        let mut came = Came { buzz: 0.45, ..Came::default() };
        self.armed[hand] = false;
        // As a whole, out of the other hand or from where it lies.
        if aim.remote && (squeezed || target.deed == Deed::Remote) {
            came.deed = Some(Deed::Remote);
            return came;
        }
        let within = self.inside(ray, choice, room);
        let tip = room.tips[hand].map(|tip| self.pose(choice, room).inverse().point(tip) / choice.scale());
        // Where on the set the hand has it: at its fingertip, or as far along its ray.
        let point = match tip.filter(|_| aim.is_near()) {
            Some(tip) => tip,
            None => within.at + within.ahead() * (aim.far / choice.scale()),
        };
        let grip = if squeezed || target.deed == Deed::Body {
            let along = ray.at + ray.ahead() * aim.far;
            let off = self.pose(choice, room).at - along;
            Grip::Body { since: 0.0, ray: *ray, far: aim.far, off, roll: roll(ray), carries: squeezed, squeezed }
        } else {
            match (target.deed, target.works) {
                (Deed::Rod(which), _) => {
                    let Some(rods) = self.here.as_ref().and_then(|(_, touch)| touch.rods) else { return came };
                    let far = aim.far / choice.scale();
                    let from = point - rods[which].0;
                    Grip::Rod { which, was: self.aerial.rod(which), from, far }
                }
                (_, Works::Turn) => {
                    let start = self.turned.get(target.part).copied().unwrap_or(0.0);
                    Grip::Turn { target, roll: roll(ray), clicks: 0, ever: false, start }
                }
                (_, Works::Slide) => Grip::Slide { target, from: point.x, clicks: 0 },
                (deed, Works::Press) => {
                    came.deed = Some(deed);
                    if deed == Deed::Flap {
                        self.flap = !self.flap;
                    }
                    Grip::Key { target, remote: aim.remote }
                }
            }
        };
        self.grips[hand] = Some(grip);
        came
    }

    /// A frame later, still held. `stick`: across turns a set that is carried, along pushes it away and pulls it near.
    pub fn held(
        &mut self,
        hand: usize,
        ray: &Pose,
        stick: Vec2,
        bare: bool,
        (choice, room): (&mut Choice, &Room),
        dt: f32,
    ) -> Came {
        let mut came = Came::default();
        let within = self.inside(ray, choice, room);
        let origin = room.origin.inverse();
        let tip = room.tips[hand].map(|tip| self.pose(choice, room).inverse().point(tip) / choice.scale());
        let Some(grip) = &mut self.grips[hand] else { return came };
        match grip {
            Grip::Key { .. } => {}
            Grip::Turn { target, roll: from, clicks, ever, start } => {
                let turned = round(*from - roll(ray));
                let now = (turned / CLICK).round() as i32;
                if let Some(by) = flick(&mut self.flicked[hand], stick.x) {
                    (*ever, *start) = (true, *start - by as f32 * CLICK);
                    came.buzz = 0.5;
                    came.deed = Some(worked(target.deed, by));
                }
                // Part 0 is the case itself, with knobs too small to be seen turning.
                if let Some(part) = self.turned.get_mut(target.part).filter(|_| target.part > 0) {
                    *part = *start - turned;
                }
                if now != *clicks {
                    let by = (now - *clicks).signum();
                    (*clicks, *ever) = (*clicks + by, true);
                    came.buzz = 0.5;
                    came.deed = Some(worked(target.deed, by));
                }
            }
            Grip::Slide { target, from, clicks } => {
                if let Some(by) = flick(&mut self.flicked[hand], stick.x) {
                    came.buzz = 0.3;
                    if target.deed == Deed::Colour {
                        choice.colour = (choice.colour + by as f32 * 0.1).clamp(0.0, 1.0);
                        came.moved = true;
                    } else {
                        came.deed = Some(worked(target.deed, by));
                    }
                }
                let along = within.at + within.ahead() * ((target.at.z - within.at.z) / within.ahead().z.min(-0.05));
                // A hand that is at it takes it along itself.
                let at_it = tip.filter(|tip| (tip.z - target.at.z).abs() < 0.08);
                let by = at_it.map_or(along.x, |tip| tip.x) - *from;
                // The slider itself goes where what it works on says (`stands_at`).
                let now = (by / 0.072 * steps_of(target.deed)).round() as i32;
                if now != *clicks {
                    let step = (now - *clicks).signum();
                    *clicks += step;
                    came.buzz = 0.2;
                    if target.deed == Deed::Colour {
                        choice.colour = (choice.colour + step as f32 * 0.1).clamp(0.0, 1.0);
                        came.moved = true;
                    } else {
                        came.deed = Some(worked(target.deed, step));
                    }
                }
            }
            Grip::Rod { which, was, from, far } => {
                let Some(rods) = self.here.as_ref().and_then(|(_, touch)| touch.rods) else { return came };
                let to = match tip.filter(|_| *far <= 0.0) {
                    Some(tip) => tip,
                    None => within.at + within.ahead() * *far,
                } - rods[*which].0;
                let before = self.aerial.loss();
                self.aerial.lean(*which, *was, *from, to);
                // It rustles in the hand as the picture goes.
                came.buzz = ((self.aerial.loss() - before).abs() * 6.0).min(0.3);
            }
            Grip::Body { since, ray: first, far, off, roll: before, carries, .. } => {
                *since += dt;
                let strayed = ray.ahead().angle_between(first.ahead()) > STRAY || (ray.at - first.at).length() > STRAY;
                if !*carries && (*since > HELD || strayed) {
                    *carries = true;
                    came.buzz = 0.3;
                }
                if !*carries {
                    return came;
                }
                if stick.y.abs() > 0.2 && *far > 0.0 {
                    let by = (stick.y * 1.4 * dt).exp();
                    (*far, *off) = ((*far * by).clamp(0.4, 7.0), *off * by);
                }
                let mut spot = choice.spot(room.behind);
                // Bare hands have no stick: their wrist turns it.
                let wrist = roll(ray);
                if bare {
                    spot.turn += round(wrist - *before) * 1.5;
                }
                *before = wrist;
                if stick.x.abs() > 0.2 {
                    spot.turn += stick.x * 1.8 * dt;
                }
                spot.turn = round(spot.turn);
                let to = origin.point(ray.at + ray.ahead() * *far + *off);
                let share = 1.0 - (-18.0 * dt).exp();
                (spot.x, spot.z) = (spot.x + (to.x - spot.x) * share, spot.z + (to.z - spot.z) * share);
                choice.put(room.behind, spot.about(origin.point(Vec3::ZERO)));
            }
        }
        came
    }

    /// Let go. A tap on the box is a thump, and a knob that wasn't turned was pressed.
    pub fn release(&mut self, hand: usize) -> Came {
        let mut came = Came::default();
        self.poked[hand] = false;
        match self.grips[hand].take() {
            Some(Grip::Turn { target, ever: false, .. }) => came.deed = Some(target.deed),
            Some(Grip::Body { carries: false, .. }) => {
                self.aerial.thump();
                (self.shaken, came.buzz) = (SHAKES, 0.8);
                came.deed = Some(Deed::Body);
            }
            Some(Grip::Body { .. }) => came.moved = true,
            _ => {}
        }
        came
    }

    /// Two hands that both carry it pull it larger or smaller.
    pub fn is_pulled(&self) -> bool {
        self.grips.iter().all(|grip| matches!(grip, Some(Grip::Body { carries: true, .. })))
    }

    /// Whether this hand's grip on it was taken by squeezing.
    pub fn is_squeezed(&self, hand: usize) -> bool {
        matches!(self.grips[hand], Some(Grip::Body { squeezed: true, .. }))
    }

    /// Lets time go by. `picture`: a channel has a picture to show.
    pub fn step(&mut self, choice: &Choice, real: &Real, picture: bool, calm: bool, dt: f32) {
        self.time = (self.time + dt).rem_euclid(3600.0);
        self.shaken = (self.shaken - dt).max(0.0);
        self.aerial.step(dt);
        self.settle(choice, real, dt);
        if let Some((_, since)) = &mut self.said {
            *since += dt;
        }
        if self.said.as_ref().is_some_and(|(_, since)| *since > SAID) {
            self.said = None;
        }
        self.calm = calm;
        let tube = choice.era.has_tube();
        let loss = if self.has_rods() { self.aerial.loss() } else { 0.0 };
        let usual = match choice.reception {
            _ if calm => 0.0,
            Reception::Clean => 0.0,
            Reception::Static => USUAL_FUZZ,
            Reception::Interference => USUAL_FUZZ / 3.0,
        };
        let loss = loss.max(self.knob(Knob::FineTuning).abs() * 0.7);
        let fuzz = usual + (1.0 - usual) * loss;
        let bars = if choice.reception == Reception::Interference { 1.0 } else { 0.0 };
        let on = self.on && self.is_here();
        self.glass.step(Want { on, picture, fuzz, bars, tube, calm }, dt);
        // A set that isn't there costs nothing.
        if !choice.stands {
            let stand_in = self.stand_in.take();
            *self = Self { given: None, stand_in, still: self.still, ..Self::default() };
            return;
        }
        let wanted = (choice.era, choice.remote_era());
        let there = self.here.as_ref().is_some_and(|(era, _)| (*era, self.held_remote) == wanted);
        if !there
            && self.fresh.as_ref().is_none_or(|fresh| (fresh.era, fresh.remote.0) != wanted)
            && self.loading.is_none()
        {
            self.loading = Some(std::thread::spawn(move || load(wanted.0, wanted.1)));
        }
        if self.loading.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(done) = self.loading.take()
        {
            match done.join() {
                Ok(Some(loaded)) => {
                    self.grips = [None; 2];
                    // Another remote leaves the set as it is.
                    if self.here.as_ref().is_none_or(|(era, _)| *era != loaded.era) {
                        self.aerial = Aerial::default();
                        (self.turned, self.flap) = (vec![0.0; parts(loaded.era).len()], false);
                        // Another set has its own knobs, as it left the works.
                        self.knobs = [0.0; Knob::COUNT];
                        // Its picture has another shape.
                        (self.sheet, self.drawn) = (None, None);
                    }
                    self.fresh = Some(loaded);
                }
                _ => log::error!("The television {} couldn't be made", choice.era.name()),
            }
        }
    }

    /// Every knob that no hand turns goes to where what it works on says: the dial to the channel, a slider to how loud it is.
    fn settle(&mut self, choice: &Choice, real: &Real, dt: f32) {
        let Some((era, _)) = &self.here else { return };
        let share = 1.0 - (-dt * 14.0).exp();
        for (at, part) in parts(*era).iter().enumerate() {
            let turning = |grip: &Grip| matches!(grip, Grip::Turn { target, .. } if target.part == at);
            if self.grips.iter().flatten().any(turning) {
                continue;
            }
            let Some(to) = stands_at(*era, part.name, &self.knobs, choice.colour, real) else { continue };
            let Some(turned) = self.turned.get_mut(at) else { continue };
            // The dials go round and round, by the shorter way.
            let round_ = matches!(part.name, "channel knob" | "UHF knob");
            *turned += if round_ { round(to - *turned) } else { to - *turned } * share;
        }
    }

    /// The encoder of [`Tv::draw`] and [`Tv::draw_tag`] was handed in.
    pub fn sent(&mut self) {
        self.tag.sent();
        if let Some(sheet) = &mut self.sheet {
            sheet.sent();
        }
    }

    /// Looks at the room from where the set stands, away from the frame, whenever that is somewhere else.
    fn look_around(&mut self, choice: &Choice, behind: Behind, lamps: f32) {
        if self.probing.as_ref().is_some_and(JoinHandle::is_finished) {
            self.probe = self.probing.take().and_then(|done| done.join().ok());
        }
        if self.measuring.as_ref().is_some_and(JoinHandle::is_finished) {
            self.heights = self.measuring.take().and_then(|done| done.join().ok());
        }
        if let Behind::Room(kind) = behind
            && self.measuring.is_none()
            && self.heights.as_ref().is_none_or(|heights| heights.kind != kind)
        {
            self.measuring = Some(std::thread::spawn(move || Heights::of(kind)));
        }
        let spot = choice.spot(behind);
        let at = Vec3::new(spot.x, place::floor(behind, &spot), spot.z);
        let same = |(before, was): (Behind, Vec3)| before == behind && was.distance(at) < ELSEWHERE;
        if self.probing.is_some() || self.is_carried() || self.probed.is_some_and(same) || behind == Behind::Dark {
            return;
        }
        self.probed = Some((behind, at));
        let eye = at + Quat::from_rotation_y(spot.turn) * Vec3::new(0.0, 0.8 * choice.scale(), 0.6);
        self.probing = Some(std::thread::spawn(move || match behind {
            Behind::Room(kind) => Probe::in_room(&rooms::load(kind, true), eye, lamps),
            _ => {
                let (least, most) = (eye + Vec3::new(-2.5, -eye.y, -2.5), eye + Vec3::new(2.5, 2.6 - eye.y, 2.5));
                Probe::new(256, eye, (least, most), place::unseen)
            }
        }));
    }

    /// The picture's middle and size, as the person sits, for the light it throws.
    pub fn screen(&self, choice: &Choice, room: &Room) -> Option<(Pose, Shape)> {
        let (_, touch) = self.here.as_ref()?;
        let (middle, half) = touch.screen;
        let size = choice.scale();
        let pose = self.pose(choice, room).then(&Pose::new(middle * size, Quat::IDENTITY));
        Some((pose, Shape::Panel { size: half * 2.0 * size, radius: f32::INFINITY }))
    }

    pub fn shown(&self) -> Shown {
        self.glass.shown()
    }

    /// The glass gives any light.
    pub fn is_lit(&self) -> bool {
        self.is_here() && !self.glass.is_dark()
    }

    /// Whether the picture has to be drawn at all.
    pub fn wants_picture(&self) -> bool {
        self.is_here() && self.on
    }

    /// Has this RGBA frame on the glass as though a channel played. Only for pictures drawn without a headset.
    pub(crate) fn stand_in(&mut self, wide: u32, high: u32, rgba: Vec<u8>) {
        (self.stand_in, self.drawn) = (Some((wide, high, rgba)), None);
    }

    pub(crate) fn has_stand_in(&self) -> bool {
        self.stand_in.is_some()
    }

    /// Draws the channel's picture for the glass, with its words. Returns it when it is a new one.
    pub fn draw(
        &mut self,
        kit: &mut Kit<'_>,
        text: &mut Text,
        video: Option<Video<'_>>,
        captions: &[String],
    ) -> Result<Option<wgpu::TextureView>, String> {
        let Some((era, touch)) = &self.here else { return Ok(None) };
        let video = video.or_else(|| {
            self.stand_in.as_ref().map(|(width, height, rgba)| Video {
                width: *width,
                height: *height,
                pixels: Pixels::Rgba(rgba),
                hdr: None,
                full_range: true,
                matrix: Matrix::Bt709,
                serial: 1,
                placement: Placement { fit: Fit::Cover, ..Placement::default() },
                subtitles: &[],
            })
        });
        let said = self.said.as_ref().map(|(words, _)| words.clone());
        if !self.on || video.is_none() && said.is_none() {
            return Ok(None);
        }
        let half = touch.screen.1;
        // Out of focus, the picture is drawn with fewer points and spread over the same glass.
        let soft = 1.0 / (1.0 + 4.0 * self.knob(Knob::Focus).abs());
        let high: f32 = if era.has_tube() { 540.0 } else { 720.0 };
        let high = (high * soft).round();
        let size = (((high * half.x / half.y) as u32).next_multiple_of(2), high as u32);
        let has = video.is_some();
        // A picture that rolls is drawn again as it goes.
        let rolls = self.knob(Knob::VerticalHold) != 0.0 && !self.calm;
        let rolled = if rolls { (self.time * 36.0) as u64 } else { 0 };
        let knobs = self.knobs.iter().fold(rolled, |all, knob| all.wrapping_mul(17) ^ u64::from(knob.to_bits()));
        let serial = video.as_ref().map_or(0, |video| video.serial);
        let now = (serial ^ knobs.rotate_left(32), captions.to_vec(), said);
        if self.drawn.as_ref() == Some(&now) && self.sheet.is_some() {
            return Ok(None);
        }
        if self.sheet.as_ref().is_none_or(|sheet| sheet.size != size) {
            self.sheet = Some(Sheet::own(kit.device, size));
            self.painter = Some((Gpu::new(kit.device, kit.queue, PAINT, size.0, size.1), size));
        }
        let (Some(sheet), Some((painter, _))) = (&mut self.sheet, &mut self.painter) else { return Ok(None) };
        let (wide, tall) = (size.0 as f32, size.1 as f32);
        let lies = lies((wide, tall), &self.knobs, self.time, self.calm);
        let tint = self.knobs[Knob::Tint as usize];
        let video = video.map(|mut video| {
            // Pulled by its own knobs, the picture changes shape with them.
            if self.knobs[Knob::Height as usize] != 0.0 || self.knobs[Knob::Width as usize] != 0.0 {
                video.placement.fit = Fit::Stretch;
            }
            video
        });
        let scene = picture((wide, tall), has.then_some(&lies), tint, captions, now.2.as_deref(), text);
        let target = sheet.begin()?;
        painter.render(
            &scene,
            1.0,
            Marks::default(),
            text,
            &mut Pictures::default(),
            kit.device,
            kit.queue,
            kit.encoder,
            &target,
            video,
            &Views::default(),
            1.0,
        )?;
        (sheet.drawn, self.drawn) = (true, Some(now));
        Ok(Some(target))
    }

    /// Draws the name of what a hand points at.
    pub fn draw_tag(
        &mut self,
        kit: &mut Kit<'_>,
        text: &mut Text,
        (aim, rays): (Option<&Aim>, &[Option<Pose>; 2]),
        choice: &Choice,
        room: &Room,
        large: f32,
    ) -> Result<(), String> {
        self.large = large.clamp(1.0, 1.5);
        let found = aim.filter(|aim| !matches!(aim.target.deed, Deed::Body | Deed::Ok) || aim.remote);
        let named = match found {
            Some(aim) if aim.remote => {
                let Some(pose) = self.remote_pose(choice, room) else { return Ok(()) };
                let whole = aim.target.deed == Deed::Remote;
                let at = if whole {
                    pose.at + Vec3::Y * 0.07
                } else {
                    pose.point(aim.target.at + Vec3::new(0.0, 0.030, 0.035))
                };
                Some((aim.target.words, at))
            }
            Some(aim) => {
                let over = aim.target.at + Vec3::Y * (aim.target.reach + 0.05);
                Some((aim.target.words, self.pose(choice, room).point(over * choice.scale())))
            }
            None if aim.is_some() => None,
            None => self.glimpsed(rays, choice, room).map(|at| ("Remote", at + Vec3::Y * 0.07)),
        };
        let Some((words, at)) = named else {
            self.tagged = None;
            return Ok(());
        };
        if self.tagged.is_none_or(|(before, _)| before != words) {
            self.tag.show(plate::label(words, text));
        }
        self.tagged = Some((words, at));
        let mut own = Kit { device: kit.device, queue: kit.queue, encoder: &mut *kit.encoder, sheets: &mut Plain };
        self.tag.draw(&mut own, text, &Shape::Panel { size: Vec2::ONE, radius: f32::INFINITY })
    }

    /// How each part of the set is moved now.
    fn moves(&self, era: Era, touch: &Touch) -> Vec<Mat4> {
        let all = parts(era);
        let mut out = vec![Mat4::IDENTITY; all.len()];
        let about = |pivot: Vec3, turn: Quat| {
            Mat4::from_translation(pivot) * Mat4::from_quat(turn) * Mat4::from_translation(-pivot)
        };
        for (part, by) in self.turned.iter().enumerate() {
            let what = &all[part];
            out[part] = if what.slides > 0.0 {
                Mat4::from_translation(what.along * what.slides * *by)
            } else {
                about(what.about, Quat::from_axis_angle(what.along.normalize_or(Vec3::Z), *by))
            };
        }
        for grip in self.grips.iter().flatten() {
            if let Grip::Key { target, remote: false } = grip {
                let what = &all[target.part];
                if what.slides > 0.0 && touch.share(target, false).is_none() {
                    out[target.part] = Mat4::from_translation(what.along * what.slides);
                }
            }
        }
        for (part, what) in all.iter().enumerate() {
            if what.name == "flap" && self.flap {
                out[part] = about(what.about, Quat::from_axis_angle(what.along, 1.25));
            }
            for (which, side) in ["left rod", "right rod"].into_iter().enumerate() {
                if what.name.starts_with(side)
                    && let Some(rods) = touch.rods
                {
                    out[part] = about(rods[which].0, self.aerial.rod(which));
                }
            }
        }
        out
    }

    /// A key that is held down and is one of several in its part: only it goes down, and not the others.
    fn dip(&self, era: Era, touch: &Touch, of_remote: bool) -> Option<Dip> {
        self.grips.iter().flatten().find_map(|grip| {
            let Grip::Key { target, remote } = grip else { return None };
            let half = touch.share(target, *remote).filter(|_| *remote == of_remote)?;
            let by = parts(era)[target.part].slides;
            Some(Dip { part: target.part, at: target.at.truncate(), half, by })
        })
    }

    /// How each part of the remote is moved now: only its own keys move.
    fn remote_moves(&self, touch: &Touch) -> Vec<Mat4> {
        let all = parts(self.held_remote);
        let mut out = vec![Mat4::IDENTITY; all.len()];
        for grip in self.grips.iter().flatten() {
            if let Grip::Key { target, remote: true } = grip
                && touch.share(target, true).is_none()
            {
                let what = &all[target.part];
                out[target.part] = Mat4::from_translation(what.along * what.slides);
            }
        }
        out
    }

    /// Hands what there is of the set to the painter: called once a frame before the room is drawn. `average` is the light
    /// of its picture as `around.rs` lets it through.
    pub fn hand_over(
        &mut self,
        painter: &mut Painter,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (choice, room): (&Choice, &Room),
        (head, lamps, average): (Vec3, f32, Vec3),
    ) {
        let light = painter.is_light();
        if choice.stands {
            self.look_around(choice, room.behind, lamps.max(0.25));
        }
        if let Some(fresh) = self.fresh.take() {
            let sets = painter.sets(device, queue);
            sets.clear();
            let set = sets.put(device, queue, &fresh.set, light);
            let remote = fresh.remote.1.as_ref().map_or(set, |other| sets.put(device, queue, other, light));
            (self.given, self.held_remote) = (Some((set, remote)), fresh.remote.0);
            self.wide = fresh.set.vertices.iter().map(|vertex| vertex.at[0].abs()).fold(0.0, f32::max);
            self.here = Some((fresh.era, fresh.touch));
            self.top = Some(fresh.top);
        }
        if let Some(probe) = self.probe.take() {
            painter.sets(device, queue).surround(device, queue, &probe);
            self.surrounded = true;
        }
        // Looking at the room takes a few seconds, and a set can't be drawn with nothing around it: until then it has an
        // ordinary room's light, so that it is there as soon as it is put there.
        if !self.surrounded && self.here.is_some() {
            let spot = choice.spot(room.behind);
            let eye = Vec3::new(spot.x, room.floor_at(&spot) + 0.8 * choice.scale(), spot.z);
            let (least, most) = (eye + Vec3::new(-2.5, -0.8, -2.5), eye + Vec3::new(2.5, 1.8, 2.5));
            let plain = Probe::new(64, eye, (least, most), place::unseen);
            painter.sets(device, queue).surround(device, queue, &plain);
            self.surrounded = true;
        }
        let (Some((set, remote)), Some((era, touch)), true) = (self.given, &self.here, room.behind != Behind::Dark)
        else {
            painter.stand(None);
            painter.tag(None);
            return;
        };
        let spot = choice.spot(room.behind);
        let floor = room.floor_at(&spot);
        let at = Vec3::new(spot.x, floor, spot.z);
        let back = room.origin.inverse();
        let shown = self.glass.shown();
        // A thump: a small shake that dies away at once.
        let shake = if self.still { 0.0 } else { 0.012 }
            * (self.shaken / SHAKES).powi(2)
            * ((SHAKES - self.shaken) * 55.0).sin();
        let place = spot.matrix(floor, choice.scale()) * Mat4::from_rotation_z(shake);
        let moved = self.moves(*era, touch);
        let grey = if era.tube_is_grey() { 1.0 } else { 1.0 - choice.colour };
        let film = average.lerp(Vec3::splat(average.element_sum() / 3.0), grey) * shown.on * shown.film;
        let screen = Standing {
            set,
            place,
            remote: false,
            level: level_at(back.point(head).distance(at + Vec3::Y * 0.6), light),
            moved,
            picture: self.sheet.as_ref().filter(|sheet| sheet.drawn).map(|sheet| sheet.view().clone()),
            shine: film + Vec3::splat(shown.snow_light()),
            on: shown.on,
            film: shown.film,
            snow: shown.snow,
            bars: shown.bars,
            open: shown.open,
            dot: shown.dot,
            grey: 1.0 - choice.colour,
            levels: Vec2::new(self.knob(Knob::Brightness) * 0.6, self.knob(Knob::Contrast) * 0.5),
            channel: self.glass.number(),
            shade: 1.0,
            dip: self.dip(*era, touch, false),
        };
        let mut standing = vec![screen];
        if let Some(pose) = self.remote_pose(choice, room) {
            let place = back.then(&pose).matrix();
            standing.push(Standing {
                set: remote,
                remote: true,
                place,
                moved: self.remote_moves(touch),
                dip: self.dip(self.held_remote, touch, true),
                shine: Vec3::ZERO,
                picture: None,
                on: 0.0,
                dot: 0.0,
                shade: 0.0,
                channel: None,
                ..standing[0].clone()
            });
        }
        let light = Light { time: self.time, ..place::light(room.behind, at, choice.scale(), lamps) };
        painter.stand(Some((light, standing)));
        let tag = self
            .tagged
            .zip(self.tag.sheet())
            .map(|((_, at), sheet)| (at, sheet.view().clone(), sheet.size, self.large));
        painter.tag(tag);
    }
}

/// Where the picture lies on the glass with these knobs, and where it is seen again as it goes off one edge and comes in
/// at the other. With both at their places the two are one.
fn lies(size: (f32, f32), knobs: &[f32; Knob::COUNT], time: f32, calm: bool) -> [Rect; 2] {
    let knob = |knob: Knob| knobs[knob as usize];
    let (wide, high) = (size.0 * (1.0 + 0.35 * knob(Knob::Width)), size.1 * (1.0 + 0.35 * knob(Knob::Height)));
    let (mut x, mut y) = ((size.0 - wide) / 2.0, (size.1 - high) / 2.0);
    let (across, down) = (knob(Knob::HorizontalHold), knob(Knob::VerticalHold));
    let mut second = None;
    if down != 0.0 {
        // Under half a picture a second at the worst, and standing still where calm is asked for.
        let by = if calm { down * 0.4 } else { (time * down * 0.45).rem_euclid(1.0) };
        y += by.rem_euclid(1.0) * size.1;
        second = Some((0.0, -size.1));
    }
    if across != 0.0 {
        x += across * 0.3 * size.0;
        second = second.or(Some((-size.0 * across.signum(), 0.0)));
    }
    let first = Rect::new(x, y, wide, high);
    let again = second.map_or(first, |(dx, dy)| Rect::new(x + dx, y + dy, wide, high));
    [first, again]
}

/// The channel's picture as the glass has it, with its words and what is said over it.
fn picture(
    size: (f32, f32),
    video: Option<&[Rect; 2]>,
    tint: f32,
    captions: &[String],
    said: Option<&str>,
    text: &mut Text,
) -> Scene {
    let theme = plate::over_the_room();
    let mut ui = Ui::new("Television", size, &theme);
    ui.scene.background = Rgba([0, 0, 0, 255]);
    if let Some(&[at, again]) = video {
        ui.scene.push("film", at, None, Paint::Video);
        if again != at {
            ui.scene.push("film/again", again, None, Paint::Video);
        }
        if tint != 0.0 {
            let ink = if tint < 0.0 { [40, 255, 60] } else { [255, 40, 190] };
            let ink = Rgba([ink[0], ink[1], ink[2], (tint.abs() * 70.0) as u8]);
            ui.boxed("tint", Rect::new(0.0, 0.0, size.0, size.1), ink, 0.0, None);
        }
    }
    // Large: on a set two steps away the whole picture is only some fifteen degrees high.
    let high = size.1 / 12.0;
    let mut foot = size.1 * 0.93;
    for (at, line) in captions.iter().enumerate().rev() {
        let style = TextStyle::new(high, Rgba([255; 4])).bold().centered().lines(3);
        let room = size.0 * 0.84;
        let measured = text.measure(line, &style, room);
        foot -= measured.height;
        let wide = (measured.width + high).min(room + high);
        let ground = Rect::new((size.0 - wide) / 2.0, foot - high * 0.1, wide, measured.height + high * 0.2);
        ui.boxed(&format!("words/{at}/ground"), ground, Rgba([0, 0, 0, 170]), high * 0.25, None);
        let place = Rect::new((size.0 - room) / 2.0, foot, room, measured.height);
        ui.words(&format!("words/{at}"), place, line, style, Role::Text);
        foot -= high * 0.2;
    }
    if let Some(said) = said {
        let green = Rgba([120, 255, 140, 255]);
        let style = TextStyle::new(high * 1.15, green).bold().lines(4);
        let room = size.0 * 0.86;
        let tall = text.measure(said, &style, room).height;
        ui.words("said", Rect::new(size.0 * 0.07, size.1 * 0.09, room, tall), said, style, Role::Text);
    }
    ui.scene
}

/// The sound of a hand on the box: short and low, as samples at [`sets::sound::RATE`].
pub fn thump() -> Vec<f32> {
    let rate = sets::sound::RATE as f32;
    (0..(rate * 0.22) as usize)
        .map(|k| {
            let t = k as f32 / rate;
            let low = (std::f32::consts::TAU * (92.0 * t - 90.0 * t * t)).sin() * (-t * 26.0).exp();
            let slap = (std::f32::consts::TAU * 410.0 * t).sin() * (-t * 120.0).exp() * 0.25;
            // Begins from nothing, so that it doesn't click.
            (low + slap) * (t * 900.0).min(1.0) * 0.30
        })
        .collect()
}

/// The remote put down on something: a small dry knock.
pub fn knock() -> Vec<f32> {
    let rate = sets::sound::RATE as f32;
    (0..(rate * 0.09) as usize)
        .map(|k| {
            let t = k as f32 / rate;
            let case = (std::f32::consts::TAU * 340.0 * t).sin() * (-t * 90.0).exp();
            let click = (std::f32::consts::TAU * 1250.0 * t).sin() * (-t * 260.0).exp() * 0.4;
            (case + click) * (t * 1500.0).min(1.0) * 0.12
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 72.0;
    const REAL: Real = Real { loud: 0.5, channel: Some(7.0) };

    /// A set that is there, without a card to draw it.
    fn standing(era: Era) -> (Tv, Choice, Room) {
        let set = Set::load(era).expect("a set in the program");
        let touch = Touch::of(era, &set);
        let tv =
            Tv { here: Some((era, touch)), held_remote: era, turned: vec![0.0; parts(era).len()], ..Tv::default() };
        // The tests reach for its knobs in its own measures.
        let choice = Choice { stands: true, era, size: 1.0, ..Choice::default() };
        (
            tv,
            choice,
            Room {
                behind: Behind::Real,
                origin: Pose::IDENTITY,
                floor: 0.0,
                hands: [None; 2],
                tips: [None; 2],
                holder: 0,
            },
        )
    }

    fn towards(from: Vec3, to: Vec3) -> Pose {
        Pose::new(from, Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()))
    }

    #[test]
    fn a_knob_is_pressed_or_turned() {
        let (mut tv, mut choice, room) = standing(Era::Fifties);
        let knob = tv.here.as_ref().unwrap().1.targets[0];
        let at = choice.spot(room.behind).pose(0.0).point(knob.at);
        let ray = towards(Vec3::new(0.0, 1.0, 0.0), at);
        let aim = tv.aim(1, &ray, &choice, &room, None).expect("the knob");
        assert_eq!(aim.target.deed, Deed::Channel(1));
        assert_eq!(tv.press(1, &ray, &aim, false, (&choice, &room)).deed, None);
        assert_eq!(tv.release(1).deed, Some(Deed::Channel(1)), "a press");
        tv.press(1, &ray, &aim, false, (&choice, &room));
        let turned = Pose::new(ray.at, ray.turn * Quat::from_rotation_z(0.5));
        let came = tv.held(1, &turned, Vec2::ZERO, false, (&mut choice, &room), DT);
        assert_eq!(came.deed, Some(Deed::Channel(-1)), "to the left is down");
        assert_eq!(tv.release(1).deed, None, "a turn is no press as well");
    }

    #[test]
    fn it_is_carried_and_a_tap_is_a_thump() {
        let (mut tv, mut choice, room) = standing(Era::Eighties);
        let from = Vec3::new(1.5, 1.0, -1.0);
        let side = Vec3::new(tv.here.as_ref().unwrap().1.body.1.x, 0.75, -2.0);
        let ray = towards(from, side);
        let aim = tv.aim(1, &ray, &choice, &room, None).expect("its side");
        assert_eq!(aim.target.deed, Deed::Body);
        tv.press(1, &ray, &aim, false, (&choice, &room));
        assert_eq!(tv.release(1).deed, Some(Deed::Body));
        let before = choice.spot(room.behind);
        tv.press(1, &ray, &aim, true, (&choice, &room));
        let aside = Pose::new(ray.at + Vec3::Z * -0.8, ray.turn);
        for _ in 0..120 {
            tv.held(1, &aside, Vec2::X, false, (&mut choice, &room), DT);
        }
        let after = choice.spot(room.behind);
        assert!((after.z - before.z + 0.8).abs() < 0.02 && after.turn > 1.0, "{after:?}");
        assert!(tv.release(1).moved);
    }

    #[test]
    fn the_aerial_takes_the_picture_and_gives_it_back() {
        let (mut tv, mut choice, room) = standing(Era::Seventies);
        choice.reception = Reception::Clean;
        tv.switch(true);
        let run = |tv: &mut Tv, choice: &Choice| (0..500).for_each(|_| tv.step(choice, &REAL, true, false, DT));
        run(&mut tv, &choice);
        assert!(tv.shown().film > 0.99 && tv.shown().snow < 0.01);
        let rods = tv.here.as_ref().unwrap().1.rods.unwrap();
        let home = choice.spot(room.behind).pose(0.0);
        for (which, to) in [(0, Vec3::new(0.6, 1.0, 0.0)), (1, Vec3::new(-0.6, 1.0, 0.0))] {
            let ray = towards(Vec3::new(0.0, 1.2, 0.0), home.point(rods[which].0.lerp(rods[which].1, 0.9)));
            let aim = tv.aim(1, &ray, &choice, &room, None).expect("a rod");
            assert_eq!(aim.target.deed, Deed::Rod(which));
            tv.press(1, &ray, &aim, false, (&choice, &room));
            tv.held(1, &towards(ray.at, home.point(to)), Vec2::ZERO, false, (&mut choice, &room), DT);
            tv.release(1);
        }
        run(&mut tv, &choice);
        assert!(tv.shown().film < 0.01 && tv.shown().snow > 0.99, "{:?}", tv.shown());
        tv.reset_aerial();
        run(&mut tv, &choice);
        assert!(tv.shown().film > 0.99, "{:?}", tv.shown());
    }

    #[test]
    fn the_remote_is_worked_in_the_other_hand() {
        let (tv, choice, mut room) = standing(Era::Nineties);
        let hand = Pose::new(Vec3::new(-0.2, 0.9, -0.35), Quat::IDENTITY);
        room.hands[0] = Some(in_hand(&hand));
        let key = tv.here.as_ref().unwrap().1.keys.iter().find(|key| key.deed == Deed::Mute).copied().unwrap();
        let ray = towards(Vec3::new(0.1, 1.2, -0.05), in_hand(&hand).point(key.at));
        let aim = tv.aim(1, &ray, &choice, &room, None).expect("a key");
        assert!(aim.remote && aim.target.deed == Deed::Mute);
        assert_eq!(tv.aim(1, &ray, &choice, &room, Some(0.05)), None, "what is before it comes first");
    }

    #[test]
    fn a_choice_is_kept_as_it_was() {
        let mut choice = Choice { stands: true, era: Era::Nineties, size: 1.3, ..Choice::default() };
        choice.put(Behind::Real, Spot { x: 1.0, z: -2.0, turn: 0.3 });
        let words = serde_json::to_string(&choice).unwrap();
        assert_eq!(serde_json::from_str::<Choice>(&words).unwrap().within(), choice);
        let broken = Choice { size: f32::NAN, spots: [Some(Spot { x: f32::NAN, ..Spot::default() }); 4], ..choice };
        assert_eq!(broken.within().spots, [None; 4]);
    }

    #[test]
    fn a_thump_is_short_and_soft() {
        for sound in [thump(), knock()] {
            assert!(sound.iter().all(|x| x.abs() < sets::sound::LOUDEST));
            assert!(sound.last().unwrap().abs() < 0.01 && sound[0] == 0.0);
        }
    }
}
