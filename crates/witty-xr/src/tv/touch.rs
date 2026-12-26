//! What can be touched on a set and on its remote, what each thing does, and which of them a hand means: the nearest to
//! where it points, since the real ones are far smaller than what a ray can hit.

use glam::{Vec2, Vec3};
use witty_scene::Direction;

use crate::sets::{Era, Set, parts};
use crate::space::Pose;

/// How far beside a thing a ray still means it, in radians.
const NEAR: f32 = 0.028;
/// How far beyond the remote's edge a ray still means one of its keys, in metres.
const EDGE: f32 = 0.02;
/// How far beside a control a fingertip still means it, and between which heights over it, in metres.
const BESIDE: f32 = 0.014;
const OVER: (f32, f32) = (-0.025, 0.050);
/// How far beside the remote where it lies a ray still means it, in radians: it is small, and may be across the room.
const LYING: f32 = 0.030;

/// A knob that works on the picture or the sound. Each rests at 0, as the set was built, and goes from -1 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Brightness,
    Contrast,
    /// Below 0 more bass, above it more treble.
    Tone,
    /// How soft the picture is, either way.
    Focus,
    /// Towards green or towards pink.
    Tint,
    /// Off its place the picture rolls.
    VerticalHold,
    /// Off its place the picture slips sideways.
    HorizontalHold,
    Height,
    Width,
    /// Off its place there is static.
    FineTuning,
}

impl Knob {
    pub const COUNT: usize = 10;

    pub const fn words(self) -> &'static str {
        match self {
            Self::Brightness => "Brightness",
            Self::Contrast => "Contrast",
            Self::Tone => "Tone",
            Self::Focus => "Focus",
            Self::Tint => "Tint",
            Self::VerticalHold => "Vertical hold",
            Self::HorizontalHold => "Horizontal hold",
            Self::Height => "Picture height",
            Self::Width => "Picture width",
            Self::FineTuning => "Fine tuning",
        }
    }
}

/// What touching something does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Power,
    /// So many channels up.
    Channel(i32),
    /// So many steps louder.
    Volume(i32),
    Mute,
    Digit(char),
    /// The channel before this one.
    Last,
    Info,
    /// The small guide over the picture.
    Guide,
    Options,
    Recent,
    Ok,
    Move(Direction),
    Back,
    /// How much colour there is.
    Colour,
    /// The little door on the front.
    Flap,
    /// A knob of the picture or the sound: 0 is a press, which goes a step on and round again, else so many steps.
    Knob(Knob, i32),
    /// The old remote's one key for sound and power: on, then louder, then off.
    VolumeOn,
    /// What the set shows: the channels, or the console.
    Input,
    /// One of the aerial's rods.
    Rod(usize),
    /// The remote as a whole: taken from where it lies, or out of the other hand.
    Remote,
    /// The set itself: held it is carried, and a tap is a thump.
    Body,
}

/// How something is worked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Works {
    Press,
    /// Turned with the wrist, or pressed.
    Turn,
    /// Pushed along.
    Slide,
}

/// One thing to touch, seen from the set's own origin (or the remote's middle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub part: usize,
    pub at: Vec3,
    /// How far it reaches from there.
    pub reach: f32,
    pub deed: Deed,
    pub works: Works,
    pub words: &'static str,
}

/// The small knobs that are made as part of the case: on the strip under the old picture and, behind, those a repairman
/// turns.
fn fixed(era: Era, targets: &mut Vec<Target>) {
    use Knob::{Brightness, Contrast, Focus, Height, HorizontalHold, Tone, VerticalHold, Width};
    let mut knob = |at: Vec3, knob: Knob| {
        let deed = Deed::Knob(knob, 0);
        targets.push(Target { part: 0, at, reach: 0.006, deed, works: Works::Turn, words: knob.words() });
    };
    match era {
        Era::Fifties => {
            for (k, which) in [Brightness, Contrast, Tone, Focus].into_iter().enumerate() {
                knob(Vec3::new(-0.081 + 0.054 * k as f32, 0.2903, 0.1964), which);
            }
            // Seen from behind, their names run the other way.
            for (k, which) in [VerticalHold, HorizontalHold, Height, Width].into_iter().enumerate() {
                knob(Vec3::new(0.081 - 0.054 * k as f32, 0.348, -0.2050), which);
            }
        }
        Era::Seventies => {
            knob(Vec3::new(-0.030, 0.5035, -0.1900), VerticalHold);
            knob(Vec3::new(-0.090, 0.5035, -0.1900), HorizontalHold);
        }
        _ => {}
    }
}

/// The middle of the lip with the name and the light, under the picture of today's set (`sets/today.rs`).
const LIP: Vec3 = Vec3::new(0.0, 0.623, 0.069);

/// All of a set that a hand can find.
#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    pub targets: Vec<Target>,
    pub keys: Vec<Target>,
    /// Where the rods stand, and where their tips are.
    pub rods: Option<[(Vec3, Vec3); 2]>,
    /// The corners of the set without its aerial, and of the remote.
    pub body: (Vec3, Vec3),
    pub remote: (Vec3, Vec3),
    /// The picture's middle and half its size.
    pub screen: (Vec3, Vec2),
    /// How far and where to each part slides.
    ways: Vec<Vec3>,
}

/// Something a fingertip is at: what, and how high over its face the tip is, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub target: Target,
    pub over: f32,
}

/// The corners of a part of one of a set's levels.
fn reach_of(set: &Set, level: usize, part: Option<usize>, screen: bool) -> Option<(Vec3, Vec3)> {
    let level = &set.levels[level];
    let ranges = if screen { vec![level.screen] } else { vec![level.solid, level.screen, level.clear] };
    let mut out: Option<(Vec3, Vec3)> = None;
    for (from, to) in ranges {
        for &k in &set.corners[from as usize..to as usize] {
            let point = &set.vertices[k as usize];
            if part.is_some_and(|part| usize::from(point.kind[1]) != part) {
                continue;
            }
            let at = Vec3::from_array(point.at);
            let (least, most) = out.unwrap_or((at, at));
            out = Some((least.min(at), most.max(at)));
        }
    }
    out
}

impl Touch {
    pub fn of(era: Era, set: &Set) -> Self {
        let parts = parts(era);
        let remote = set.levels.len() - 1;
        let index = |name: &str| parts.iter().position(|part| part.name == name);
        let find = |name: &str| {
            let part = index(name)?;
            Some((part, reach_of(set, 0, Some(part), false)?))
        };
        let mut targets = Vec::new();
        let mut add = |name: &str, share: Option<(usize, usize)>, deed, works, words| {
            let Some((part, (least, most))) = find(name) else { return };
            // One of several keys side by side that are one part.
            let (which, of) = share.unwrap_or((0, 1));
            let wide = (most.x - least.x) / of as f32;
            let at = Vec3::new(least.x + wide * (which as f32 + 0.5), (least.y + most.y) / 2.0, most.z);
            let reach = (wide / 2.0).min((most.y - least.y) / 2.0);
            targets.push(Target { part, at, reach, deed, works, words });
        };
        let (press, turn, slide) = (Works::Press, Works::Turn, Works::Slide);
        match era {
            Era::Fifties => {
                add("channel knob", None, Deed::Channel(1), turn, "Channel: turn or press");
                add("volume knob", None, Deed::Power, turn, "Turn for volume, press for power");
            }
            Era::Seventies => {
                add("channel knob", None, Deed::Channel(1), turn, "Channel up, or turn");
                add("UHF knob", None, Deed::Channel(-1), turn, "Channel down, or turn");
                add("volume slider", None, Deed::Volume(0), slide, "Volume");
                add("color slider", None, Deed::Colour, slide, "Color");
                add("tint slider", None, Deed::Knob(Knob::Tint, 0), slide, "Tint");
                add("power button", None, Deed::Power, press, "Power");
            }
            Era::Eighties => {
                add("power button", None, Deed::Power, press, "Power");
                add("channel keys", Some((0, 2)), Deed::Channel(-1), press, "Channel down");
                add("channel keys", Some((1, 2)), Deed::Channel(1), press, "Channel up");
                add("volume keys", Some((0, 2)), Deed::Volume(-1), press, "Quieter");
                add("volume keys", Some((1, 2)), Deed::Volume(1), press, "Louder");
                add("flap", None, Deed::Flap, press, "Little door");
            }
            Era::Nineties => {
                add("power button", None, Deed::Power, press, "Power");
                add("front keys", Some((0, 5)), Deed::Options, press, "Options");
                add("front keys", Some((1, 5)), Deed::Volume(-1), press, "Quieter");
                add("front keys", Some((2, 5)), Deed::Volume(1), press, "Louder");
                add("front keys", Some((3, 5)), Deed::Channel(-1), press, "Channel down");
                add("front keys", Some((4, 5)), Deed::Channel(1), press, "Channel up");
                add("flap", None, Deed::Flap, press, "Little door");
            }
            // It has no key that moves: one touches the lip with its name.
            Era::Today => {
                let at = LIP;
                targets.push(Target {
                    part: 0,
                    at,
                    reach: 0.012,
                    deed: Deed::Power,
                    works: press,
                    words: "Touch for power",
                });
            }
        }
        fixed(era, &mut targets);
        // The rings around the old knobs, at their upper edge.
        if era == Era::Fifties {
            for (ring, deed, words) in [
                ("fine tuning", Deed::Knob(Knob::FineTuning, 0), "Fine tuning"),
                ("tone ring", Deed::Knob(Knob::Tone, 0), "Tone"),
            ] {
                if let Some((part, (least, most))) = find(ring) {
                    let at = Vec3::new((least.x + most.x) / 2.0, most.y - 0.006, most.z);
                    targets.push(Target { part, at, reach: 0.004, deed, works: Works::Turn, words });
                }
            }
        }
        let rod = |name: &str, tip: &str| {
            let (foot, tip) = (index(name)?, index(tip)?);
            let pivot = parts[foot].about;
            let (least, most) = reach_of(set, 0, Some(tip), false)?;
            // The corner of the tip's box that is farthest from the foot.
            let far = Vec3::select((least - pivot).abs().cmpgt((most - pivot).abs()), least, most);
            Some((pivot, far))
        };
        let rods = rod("left rod", "left rod, tip").zip(rod("right rod", "right rod, tip")).map(|(a, b)| [a, b]);
        let body = reach_of(set, 0, Some(0), false).unwrap_or((Vec3::splat(-0.3), Vec3::splat(0.3)));
        let held = reach_of(set, remote, None, false).unwrap_or((Vec3::splat(-0.02), Vec3::splat(0.02)));
        let glass = reach_of(set, 0, None, true).unwrap_or((Vec3::ZERO, Vec3::ONE));
        let half = (glass.1 - glass.0) / 2.0;
        Self {
            targets,
            keys: keys(era, held.1.z),
            rods,
            body: (body.0.min(glass.0), body.1.max(glass.1)),
            remote: held,
            screen: ((glass.0 + glass.1) / 2.0, half.truncate()),
            ways: parts.iter().map(|part| part.along * part.slides).collect(),
        }
    }

    /// A control where it is now: what slides is found where it was pushed to. `slid`: how far each part is moved.
    pub fn now(&self, target: &Target, slid: &[f32]) -> Target {
        let mut target = *target;
        if target.works == Works::Slide {
            target.at += self.ways[target.part] * slid.get(target.part).copied().unwrap_or(0.0);
        }
        target
    }

    /// Which control of the set a fingertip is at, seen from the set, which is `size` as large as it was built.
    pub fn near_set(&self, tip: Vec3, size: f32, tips: Option<[Vec3; 2]>, slid: &[f32]) -> Option<Near> {
        let mut best: Option<(f32, Near)> = None;
        for target in &self.targets {
            let target = self.now(target, slid);
            let to = (tip - target.at) * size;
            let over = if target.at.z < 0.0 { -to.z } else { to.z };
            let beside = to.truncate().length() - target.reach * size;
            let within = beside < BESIDE && over > OVER.0 && over < OVER.1;
            if within && best.is_none_or(|(before, _)| beside < before) {
                best = Some((beside, Near { target, over }));
            }
        }
        if let Some((_, near)) = best {
            return Some(near);
        }
        for (which, end) in tips.into_iter().flatten().enumerate() {
            let foot = self.rods.as_ref()?[which].0;
            let share = ((tip - foot).dot(end - foot) / (end - foot).length_squared().max(1e-6)).clamp(0.2, 1.0);
            let at = foot.lerp(end, share);
            let over = at.distance(tip) * size;
            if over < 0.040 {
                let words = "Aerial: hold and move";
                let target = Target { part: 0, at, reach: 0.0, deed: Deed::Rod(which), works: Works::Press, words };
                return Some(Near { target, over });
            }
        }
        None
    }

    /// A hand is at the box itself, and not before its glass.
    pub fn at_body(&self, tip: Vec3, size: f32) -> bool {
        let (least, most) = self.body;
        let by = Vec3::splat(0.05 / size);
        let (middle, half) = self.screen;
        let on = (tip - middle).truncate().abs();
        let before_glass = tip.z > middle.z - 0.05 && on.x < half.x && on.y < half.y;
        !before_glass && tip.cmpgt(least - by).all() && tip.cmplt(most + by).all()
    }

    /// Which key a fingertip is at, seen from the remote.
    pub fn near_remote(&self, tip: Vec3) -> Option<Near> {
        let near = self.keys.iter().map(|key| ((key.at - tip).truncate().length() - key.reach, key));
        let (beside, key) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let over = tip.z - key.at.z;
        (beside < BESIDE * 0.6 && over > OVER.0 && over < OVER.1).then_some(Near { target: *key, over })
    }

    /// Whether a ray means the remote as a whole, where it lies, seen from the remote; and how far along that is.
    pub fn on_lying(&self, ray: &Pose, within: f32) -> Option<(Target, f32)> {
        let (least, most) = self.remote;
        let (half, wide) = ((most.y - least.y) / 2.0, (most.x - least.x) / 2.0);
        let (beside, far) = (-2..=2)
            .map(|k| {
                let to = Vec3::Y * (half * 0.4 * k as f32) - ray.at;
                (to.angle_between(ray.ahead()) - (wide / to.length().max(0.05)).atan(), to.length())
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let words = "Remote: pick it up";
        let target = Target { part: 0, at: Vec3::ZERO, reach: half, deed: Deed::Remote, works: Works::Press, words };
        (beside < within.max(LYING)).then_some((target, far))
    }

    /// Of a part that several keys are, how much belongs to this one: half its size each way. `None`: the part is this
    /// key's own.
    pub fn share(&self, target: &Target, remote: bool) -> Option<Vec2> {
        let all = if remote { &self.keys } else { &self.targets };
        let others = all.iter().filter(|one| one.part == target.part && one.at != target.at);
        let mut half = Vec2::splat(0.012);
        let mut any = false;
        for other in others {
            any = true;
            let by = (other.at - target.at).truncate().abs() / 2.0;
            if by.x > by.y {
                half.x = half.x.min(by.x);
            } else {
                half.y = half.y.min(by.y);
            }
        }
        any.then_some(half)
    }

    /// What of the set a ray means, seen from the set: the nearest small thing, or the set itself. `rods`: how the aerial's
    /// rods lean now, as their tips. Returns it with how far along the ray it is.
    pub fn on_set(&self, ray: &Pose, tips: Option<[Vec3; 2]>, slid: &[f32]) -> Option<(Target, f32)> {
        let ahead = ray.ahead();
        let mut best: Option<(f32, Target, f32)> = None;
        let mut offer = |beside: f32, target: Target, far: f32| {
            if beside < NEAR && best.is_none_or(|(before, ..)| beside < before) {
                best = Some((beside, target, far));
            }
        };
        // A control can't be reached through the set: the front ones from before it, the back ones from behind.
        {
            for target in self.targets.iter().filter(|target| (target.at.z < 0.0) == (ahead.z > 0.0)) {
                let target = self.now(target, slid);
                let to = target.at - ray.at;
                let far = to.length();
                offer(to.angle_between(ahead) - (target.reach / far.max(0.05)).atan(), target, far);
            }
        }
        for (which, tip) in tips.into_iter().flatten().enumerate() {
            let Some(rods) = &self.rods else { break };
            // The lowest third belongs to the set.
            for step in 0..9 {
                let at = rods[which].0.lerp(tip, 0.3 + 0.7 * step as f32 / 8.0);
                let to = at - ray.at;
                let words = "Aerial: hold and move";
                let target = Target { part: 0, at, reach: 0.0, deed: Deed::Rod(which), works: Works::Press, words };
                // A knob beside it comes first.
                offer(to.angle_between(ahead) + NEAR * 0.3, target, to.length());
            }
        }
        if let Some((_, target, far)) = best {
            return Some((target, far));
        }
        let far = into_box(ray.at, ahead, self.body)?;
        let at = ray.at + ahead * far;
        let (middle, half) = self.screen;
        let on = (at - middle).truncate().abs();
        let glass = ahead.z < 0.0 && at.z > 0.0 && on.x < half.x && on.y < half.y;
        let (deed, words) =
            if glass { (Deed::Ok, "Press for the controls") } else { (Deed::Body, "Hold to move, tap to thump") };
        Some((Target { part: 0, at, reach: 0.0, deed, works: Works::Press, words }, far))
    }

    /// Which key of the remote a ray means, seen from the remote.
    pub fn on_remote(&self, ray: &Pose) -> Option<(Target, f32)> {
        let ahead = ray.ahead();
        let (least, most) = self.remote;
        if ahead.z > -0.05 {
            return None;
        }
        let far = (most.z - ray.at.z) / ahead.z;
        let at = ray.at + ahead * far;
        let inside = at.x > least.x - EDGE && at.x < most.x + EDGE && at.y > least.y - EDGE && at.y < most.y + EDGE;
        if far <= 0.0 || !inside {
            return None;
        }
        let beside = |key: &Target| (key.at.truncate() - at.truncate()).length() - key.reach;
        let key = self.keys.iter().min_by(|a, b| beside(a).total_cmp(&beside(b)))?;
        Some((*key, far))
    }
}

/// How far along a ray a box begins. From inside it, at once.
fn into_box(from: Vec3, along: Vec3, (least, most): (Vec3, Vec3)) -> Option<f32> {
    let along = Vec3::select(along.abs().cmplt(Vec3::splat(1e-6)), Vec3::splat(1e-6), along);
    let (a, b) = ((least - from) / along, (most - from) / along);
    let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
    (near <= far && far > 0.0).then_some(near.max(0.0))
}

/// The remote's keys, where each set's own drawing of it has them.
fn keys(era: Era, front: f32) -> Vec<Target> {
    let one = |part: usize, (x, y): (f32, f32), reach: f32, deed, words| Target {
        part,
        at: Vec3::new(x, y, front),
        reach,
        deed,
        works: Works::Press,
        words,
    };
    let part = |name: &str| parts(era).iter().position(|part| part.name == name).unwrap_or(0);
    let (up, down) = ("Channel up", "Channel down");
    let digits = |part: usize, wide: f32, top: f32, pitch: f32, reach: f32| {
        const WORDS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
        (0..10_usize).map(move |k| {
            let place = if k == 0 { 10 } else { k - 1 };
            let at = (((place % 3) as f32 - 1.0) * wide, top - (place / 3) as f32 * pitch);
            let digit = char::from(b'0' + k as u8);
            Target {
                part,
                at: Vec3::new(at.0, at.1, front),
                reach,
                deed: Deed::Digit(digit),
                works: Works::Press,
                words: WORDS[k],
            }
        })
    };
    match era {
        Era::Fifties => vec![
            one(part("button 1"), (0.0, 0.0390), 0.006, Deed::Channel(1), up),
            one(part("button 2"), (0.0, 0.0150), 0.006, Deed::Channel(-1), down),
            one(part("button 3"), (0.0, -0.0090), 0.006, Deed::Mute, "Sound on or off"),
            one(part("button 4"), (0.0, -0.0330), 0.006, Deed::Power, "On or off"),
        ],
        Era::Seventies => vec![
            one(part("button 1"), (0.0, 0.018), 0.009, Deed::Channel(1), up),
            one(part("button 2"), (0.0, -0.018), 0.009, Deed::Channel(-1), down),
            one(part("button 3"), (0.0, -0.053), 0.009, Deed::VolumeOn, "Volume, and on or off"),
        ],
        Era::Eighties => {
            let part = part("remote keys");
            let mut all = vec![
                one(part, (-0.016, 0.066), 0.004, Deed::Power, "Power"),
                one(part, (0.0, 0.066), 0.004, Deed::Mute, "Mute"),
                one(part, (0.016, 0.066), 0.004, Deed::Input, "Input: TV or console"),
                one(part, (-0.016, -0.003), 0.004, Deed::Digit('.'), "Point"),
                one(part, (0.016, -0.003), 0.004, Deed::Last, "Last channel"),
                one(part, (-0.016, -0.024), 0.005, Deed::Channel(1), up),
                one(part, (-0.016, -0.039), 0.005, Deed::Channel(-1), down),
                one(part, (0.016, -0.024), 0.005, Deed::Volume(1), "Louder"),
                one(part, (0.016, -0.039), 0.005, Deed::Volume(-1), "Quieter"),
            ];
            all.extend(digits(part, 0.016, 0.042, 0.015, 0.004));
            all
        }
        Era::Nineties => {
            let part = part("remote keys");
            let mut all = vec![
                one(part, (-0.0165, 0.074), 0.004, Deed::Power, "Power"),
                one(part, (0.0165, 0.074), 0.004, Deed::Input, "Input: TV or console"),
                // TEXT and JUMP, beside the 0.
                one(part, (-0.016, 0.0131), 0.004, Deed::Info, "Info"),
                one(part, (0.016, 0.0131), 0.004, Deed::Recent, "Recent channels"),
                one(part, (-0.0165, -0.0085), 0.004, Deed::Options, "Menu"),
                one(part, (0.0165, -0.0085), 0.004, Deed::Mute, "Mute"),
                one(part, (-0.019, -0.0230), 0.004, Deed::Volume(1), "Louder"),
                one(part, (-0.019, -0.0350), 0.004, Deed::Volume(-1), "Quieter"),
                one(part, (0.019, -0.0230), 0.004, Deed::Channel(1), up),
                one(part, (0.019, -0.0350), 0.004, Deed::Channel(-1), down),
                one(part, (0.0, -0.0290), 0.005, Deed::Ok, "OK"),
                // The wheel around it.
                one(part, (0.0, -0.0190), 0.002, Deed::Move(Direction::Up), up),
                one(part, (0.0, -0.0390), 0.002, Deed::Move(Direction::Down), down),
                one(part, (-0.0100, -0.0290), 0.002, Deed::Move(Direction::Left), "Guide"),
                one(part, (0.0100, -0.0290), 0.002, Deed::Move(Direction::Right), "Recent channels"),
                one(part, (-0.0165, -0.050), 0.004, Deed::Last, "Swap with the last channel"),
                one(part, (0.0165, -0.050), 0.004, Deed::Guide, "Small guide"),
            ];
            all.extend(digits(part, 0.016, 0.0545, 0.0138, 0.004));
            all
        }
        Era::Today => {
            let part = part("remote keys");
            vec![
                one(part, (0.0, 0.058), 0.004, Deed::Power, "Power"),
                one(part, (0.0, 0.030), 0.006, Deed::Ok, "OK"),
                one(part, (0.0, 0.040), 0.002, Deed::Move(Direction::Up), up),
                one(part, (0.0, 0.020), 0.002, Deed::Move(Direction::Down), down),
                one(part, (-0.010, 0.030), 0.002, Deed::Move(Direction::Left), "Guide"),
                one(part, (0.010, 0.030), 0.002, Deed::Move(Direction::Right), "Recent channels"),
                one(part, (-0.0085, 0.007), 0.005, Deed::Back, "Back"),
                one(part, (0.0085, 0.007), 0.005, Deed::Options, "Options"),
                one(part, (-0.0085, -0.0095), 0.005, Deed::Info, "Info"),
                one(part, (-0.0085, -0.0260), 0.005, Deed::Mute, "Mute"),
                one(part, (0.0085, -0.0095), 0.005, Deed::Volume(1), "Louder"),
                one(part, (0.0085, -0.0260), 0.005, Deed::Volume(-1), "Quieter"),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn towards(from: Vec3, to: Vec3) -> Pose {
        Pose::new(from, Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()))
    }

    #[test]
    fn every_control_and_key_is_found_where_it_is() {
        for era in Era::ALL {
            let set = Set::load(era).expect("a set in the program");
            let touch = Touch::of(era, &set);
            assert_eq!(touch.rods.is_some(), !matches!(era, Era::Nineties | Era::Today), "{era:?}");
            let eye = Vec3::new(0.2, 1.1, 1.8);
            for target in &touch.targets {
                let eye = if target.at.z < 0.0 { eye * Vec3::new(1.0, 1.0, -1.0) } else { eye };
                let (found, far) = touch.on_set(&towards(eye, target.at), None, &[]).expect("something");
                assert_eq!((found.deed, found.words), (target.deed, target.words), "{era:?}");
                assert!((far - eye.distance(target.at)).abs() < 0.01);
                // A finger finds the same one, from just before it.
                let before = target.at + Vec3::Z * 0.01 * if target.at.z < 0.0 { -1.0 } else { 1.0 };
                let near = touch.near_set(before, 1.5, None, &[]).expect("a control at the finger");
                assert_eq!((near.target.deed, near.target.words), (target.deed, target.words), "{era:?}");
                assert!((near.over - 0.015).abs() < 1e-4);
            }
            let power = |all: &[Target]| all.iter().any(|one| matches!(one.deed, Deed::Power | Deed::VolumeOn));
            assert!(power(&touch.targets), "{era:?} can be switched on by hand");
            assert!(power(&touch.keys) && touch.keys.iter().any(|key| key.words == "Channel up"), "{era:?}");
            for key in &touch.keys {
                let (found, _) = touch.on_remote(&towards(Vec3::new(0.03, -0.1, 0.35), key.at)).expect("a key");
                assert_eq!(found.words, key.words, "{era:?}");
                let near = touch.near_remote(key.at + Vec3::Z * 0.01).expect("a key at the finger");
                assert_eq!(near.target.words, key.words, "{era:?}");
                let (least, most) = touch.remote;
                assert!(key.at.cmpge(least).all() && key.at.cmple(most + 1e-4).all(), "{era:?} {}", key.words);
            }
        }
    }

    #[test]
    fn the_glass_the_box_and_the_rods_are_told_apart() {
        let set = Set::load(Era::Fifties).expect("a set in the program");
        let touch = Touch::of(Era::Fifties, &set);
        let eye = Vec3::new(0.0, 1.1, 2.0);
        let glass = touch.on_set(&towards(eye, touch.screen.0), None, &[]).expect("the glass").0;
        assert_eq!(glass.deed, Deed::Ok);
        let side = Vec3::new(touch.body.1.x, 0.6, 0.0);
        let body = touch.on_set(&towards(Vec3::new(2.0, 0.8, 0.1), side), None, &[]).expect("its side").0;
        assert_eq!(body.deed, Deed::Body);
        let rods = touch.rods.expect("an aerial");
        let (foot, tip) = rods[1];
        let on = foot.lerp(tip, 0.8);
        let rod = touch.on_set(&towards(eye, on), Some([rods[0].1, tip]), &[]).expect("a rod").0;
        assert_eq!(rod.deed, Deed::Rod(1));
        assert_eq!(touch.on_set(&towards(eye, Vec3::new(3.0, 1.0, 0.0)), None, &[]), None);
    }
}
