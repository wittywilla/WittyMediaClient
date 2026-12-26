//! Where the remote is while no hand has it: on the set, on a piece of furniture or on the floor, whatever is under the
//! hand that lets it go; and how it gets there, and back into a hand.

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::rooms::{self, Kind};
use crate::sets::rays::Rays;
use crate::sets::{Era, Set, parts};
use crate::space::Pose;

/// How long it takes to come to a hand, in seconds.
const COMES: f32 = 0.22;
/// Nothing higher than this is a place to put it down: shelves over the head, lamps and the ceiling.
const HIGHEST: f32 = 1.25;
/// The room's heights are known this finely, this far to each side of its origin, in metres.
const CELL: f32 = 0.04;
const REACH: f32 = 4.0;

/// Where it lies.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rest {
    /// Which set it lies on. `None`: on something in the room.
    #[serde(with = "super::remote_words")]
    pub on: Option<Era>,
    /// Which place that is, of those `place::index` tells apart.
    pub room: usize,
    /// On the set: as that sees it, in its own size. Else as the room does.
    pub at: [f32; 3],
    pub turn: f32,
}

impl Rest {
    pub fn is_sound(&self) -> bool {
        [self.at[0], self.at[1], self.at[2], self.turn].iter().all(|part| part.is_finite() && part.abs() < 100.0)
    }
}

/// Flat on its back, its far end towards -z when `turn` is 0.
pub fn flat(turn: f32) -> Quat {
    Quat::from_rotation_y(turn) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// Which way it is turned once it lies, from how it was held.
pub fn turn_of(held: Quat) -> f32 {
    let ahead = held * Vec3::Y;
    let ahead = if ahead.with_y(0.0).length() > 0.2 { ahead } else { held * Vec3::NEG_Z };
    (-ahead.x).atan2(-ahead.z)
}

/// The set's own shape, to put things on it.
pub struct Top {
    rays: Rays,
    /// Where on it a remote lies well: level, whole on it, and as far to the front and to the right as that goes.
    pub shelf: Option<Vec3>,
}

/// How a remote lies there, and half of the largest one with a little to spare.
pub const LIES: f32 = 0.35;
const LARGEST: Vec2 = Vec2::new(0.034, 0.100);

impl Top {
    /// From its coarsest level, without the aerial's rods.
    pub fn of(era: Era, set: &Set) -> Self {
        let level = set.levels[set.levels.len().saturating_sub(2)];
        let rods = |part: u8| parts(era).get(usize::from(part)).is_some_and(|part| part.name.contains("rod"));
        let corners = &set.corners[level.solid.0 as usize..level.clear.1 as usize];
        let threes = corners.as_chunks::<3>().0.iter().map(|three| three.map(|k| &set.vertices[k as usize]));
        let threes = threes.filter(|three| !rods(three[0].kind[1])).map(|three| three.map(|p| Vec3::from_array(p.at)));
        let mut top = Self { rays: Rays::new(threes), shelf: None };
        let places = [0.24, 0.20, 0.16, 0.12]
            .into_iter()
            .flat_map(|x| (0..20).map(move |k| Vec3::new(x, era.high() + 0.3, 0.26 - 0.025 * k as f32)));
        let level = |at: Vec3| {
            let high = top.down(at).filter(|high| *high > era.high() - 0.12)?;
            let held = |end: Vec3| top.down(end).is_some_and(|end| (end - high).abs() < 0.02);
            ends(at, LIES, LARGEST).into_iter().all(held).then(|| at.with_y(high))
        };
        top.shelf = places.into_iter().find_map(level);
        top
    }

    fn down(&self, at: Vec3) -> Option<f32> {
        self.rays.meet(at, Vec3::NEG_Y, 3.0, false).map(|hit| at.y - hit.far)
    }

    /// How high the set is under a place, for something `half` long and wide each way that is turned so.
    pub fn under(&self, at: Vec3, turn: f32, half: Vec2) -> Option<f32> {
        let down = |at: Vec3| self.down(at);
        // Its middle has to be over the set; the rest of it is held up by the highest thing under it.
        let middle = down(at)?;
        Some(ends(at, turn, half).into_iter().filter_map(down).fold(middle, f32::max))
    }
}

/// The four ends of something flat.
fn ends(at: Vec3, turn: f32, half: Vec2) -> [Vec3; 4] {
    let way = Quat::from_rotation_y(turn);
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, z): (f32, f32)| at + way * Vec3::new(x * half.x, 0.0, z * half.y))
}

/// How high things in a drawn room are, seen from above.
pub struct Heights {
    pub kind: Kind,
    wide: usize,
    high: Vec<f32>,
}

impl Heights {
    /// Takes a moment: not for the thread that draws.
    pub fn of(kind: Kind) -> Self {
        let room = rooms::load(kind, true);
        let place = |k: u32| Vec3::from_array(room.vertices[k as usize].at);
        let rays = Rays::new(room.corners.as_chunks::<3>().0.iter().map(|three| three.map(place)));
        let wide = (2.0 * REACH / CELL) as usize;
        let high = crate::sets::rays::each(wide * wide, |k| {
            let on = |k: usize| (k as f32 + 0.5) * CELL - REACH;
            let from = Vec3::new(on(k % wide), HIGHEST, on(k / wide));
            rays.meet(from, Vec3::NEG_Y, 4.0, false).map_or(0.0, |hit| HIGHEST - hit.far)
        });
        Self { kind, wide, high }
    }

    fn at(&self, at: Vec3) -> Option<f32> {
        let on = |x: f32| ((x + REACH) / CELL).floor();
        let (x, z) = (on(at.x), on(at.z));
        let within = |k: f32| k >= 0.0 && (k as usize) < self.wide;
        (within(x) && within(z)).then(|| self.high[z as usize * self.wide + x as usize])
    }

    pub fn under(&self, at: Vec3, turn: f32, half: Vec2) -> Option<f32> {
        let middle = self.at(at)?;
        Some(ends(at, turn, half).into_iter().filter_map(|end| self.at(end)).fold(middle, f32::max))
    }
}

/// On its way: from where it was, into a hand or down onto something.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    from: Pose,
    gone: f32,
    long: f32,
    falls: bool,
}

impl Way {
    pub fn to_hand(from: Pose) -> Self {
        Self { from, gone: 0.0, long: COMES, falls: false }
    }

    /// As fast as things fall, but never so fast that it isn't seen, nor slower than a moment.
    pub fn down(from: Pose, to: &Pose) -> Self {
        let far = (from.at.y - to.at.y).max(0.0);
        Self { from, gone: 0.0, long: (2.0 * far / 9.8).sqrt().clamp(0.12, 0.6), falls: true }
    }

    /// Lets time go by. Returns whether it is there, and whether it fell there.
    pub fn step(&mut self, dt: f32) -> (bool, bool) {
        self.gone += dt;
        (self.gone >= self.long, self.falls)
    }

    pub fn at(&self, to: &Pose) -> Pose {
        let t = (self.gone / self.long).clamp(0.0, 1.0);
        let soft = t * t * (3.0 - 2.0 * t);
        let mut at = self.from.at.lerp(to.at, soft);
        if self.falls {
            at.y = self.from.at.y + (to.at.y - self.from.at.y) * t * t;
        }
        Pose::new(at, self.from.turn.slerp(to.turn, soft))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_but_the_thinnest_holds_it_on_top() {
        let half = Vec2::new(0.025, 0.085);
        for era in Era::ALL {
            let set = Set::load(era).expect("a set in the program");
            let top = Top::of(era, &set);
            let high = top.under(Vec3::new(0.12, 2.0, 0.02), 0.4, half);
            assert_eq!(top.shelf.is_some(), era != Era::Today, "{era:?} has room for it: {:?}", top.shelf);
            if era != Era::Today {
                let high = high.expect("the top of its case");
                assert!((high - era.high()).abs() < 0.12, "{era:?}: {high}");
            }
            assert_eq!(top.under(Vec3::new(3.0, 2.0, 0.0), 0.0, half), None);
        }
    }

    #[test]
    fn the_living_room_has_a_floor_and_things_on_it() {
        let heights = Heights::of(Kind::Living);
        assert!(heights.high.iter().any(|high| high.abs() < 0.03), "a floor");
        assert!(heights.high.iter().any(|high| (0.3..1.0).contains(high)), "furniture");
        assert!(heights.high.iter().all(|high| (-0.5..=HIGHEST).contains(high)));
        assert_eq!(heights.under(Vec3::new(50.0, 0.0, 0.0), 0.0, Vec2::ONE), None);
    }

    #[test]
    fn it_falls_faster_and_faster_and_lies_flat() {
        let from = Pose::new(Vec3::new(0.0, 1.0, 0.0), Quat::from_rotation_x(0.4));
        let to = Pose::new(Vec3::ZERO, flat(0.7));
        let mut way = Way::down(from, &to);
        assert!((way.long - 0.4518).abs() < 0.01);
        way.step(way.long / 2.0);
        assert!((way.at(&to).at.y - 0.75).abs() < 1e-3);
        assert_eq!(way.step(1.0), (true, true));
        assert!(way.at(&to).at.length() < 1e-5);
        assert!((flat(0.7) * Vec3::Z).distance(Vec3::Y) < 1e-5, "its keys look up");
        assert!((turn_of(flat(0.7)) - 0.7).abs() < 1e-4);
    }
}
