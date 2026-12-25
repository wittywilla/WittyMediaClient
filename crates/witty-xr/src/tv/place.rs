//! Where a set stands: its first place in each room, the floor under it, and the lamp whose shadow it throws.

use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::render::Behind;
use crate::rooms::{Kind, plan};
use crate::sets::draw::Light;
use crate::space::Pose;

/// How near to the person and how far from them it can stand, in metres.
const NEAR: f32 = 0.7;
const FAR: f32 = 6.5;

/// A place on the floor, and which way the set there is turned: 0 looks along +z, towards the seats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub x: f32,
    pub z: f32,
    pub turn: f32,
}

impl Spot {
    pub fn is_sound(&self) -> bool {
        [self.x, self.z, self.turn].iter().all(|part| part.is_finite() && part.abs() < 100.0)
    }

    /// Straight ahead of somebody at `at`, looking `heading`, and turned to them.
    pub fn before(at: Vec3, heading: f32, far: f32) -> Self {
        let to = at + Quat::from_rotation_y(heading) * Vec3::NEG_Z * far;
        Self { x: to.x, z: to.z, turn: heading }
    }

    /// As near as it may come to `from`, and as far as it may go.
    pub fn about(mut self, from: Vec3) -> Self {
        let to = Vec3::new(self.x - from.x, 0.0, self.z - from.z);
        let far = to.length();
        let held = to.normalize_or(Vec3::NEG_Z) * far.clamp(NEAR, FAR);
        (self.x, self.z) = (from.x + held.x, from.z + held.z);
        self
    }

    pub fn pose(&self, floor: f32) -> Pose {
        Pose::new(Vec3::new(self.x, floor, self.z), Quat::from_rotation_y(self.turn))
    }

    pub fn matrix(&self, floor: f32, size: f32) -> Mat4 {
        self.pose(floor).matrix() * Mat4::from_scale(Vec3::splat(size))
    }
}

/// Which of the kept places counts: one for each room, and one for the real one.
pub fn index(behind: Behind) -> Option<usize> {
    match behind {
        Behind::Room(kind) => Some(kind as usize),
        Behind::Real => Some(3),
        Behind::Dark => None,
    }
}

/// How far before the person a set is first put, and how far to the right of where they look, in radians: near enough
/// to read its words and to see what it is made of, and out of the middle, where the app's own pages are.
const AHEAD: f32 = 1.9;
const ASIDE: f32 = 0.42;
/// How far over its step a set stands among the theatre's seats ahead, in metres.
const SEAT_BACKS: f32 = 0.62;

/// Where a set stands until somebody moves it: before somebody at `at` who looks `heading`, a little aside, turned to
/// them.
pub fn first(at: Vec3, heading: f32) -> Spot {
    let to = Spot::before(at, heading - ASIDE, AHEAD);
    Spot { turn: heading - ASIDE, ..to }
}

/// How high the floor is there. In the theatre each row stands on its step, and before the first the floor falls away
/// to the screen.
pub fn floor(behind: Behind, spot: &Spot) -> f32 {
    match behind {
        Behind::Room(Kind::Theatre) => {
            let rows = &plan(Kind::Theatre).rows;
            let (first, second) = (rows[0].at, rows[1].at);
            let pitch = second.z - first.z;
            let front = first.z - pitch * 0.6;
            if spot.z < front {
                let down = ((front - spot.z) / 5.6).clamp(0.0, 1.0);
                return first.y - (first.y + 1.45) * down;
            }
            let row = ((spot.z - front) / pitch).floor().clamp(0.0, rows.len() as f32 - 1.0);
            // In the rows before the person's own it stands up among the seats' backs: on the step it would be hidden
            // behind them from where one sits.
            let ahead = if (row as usize) < rows.len() / 2 { SEAT_BACKS } else { 0.0 };
            rows[row as usize].at.y + ahead
        }
        _ => 0.0,
    }
}

/// The lamp of a place, for a set `size` large that stands at `at`, with the room's lamps up by `lamps`.
pub fn light(behind: Behind, at: Vec3, size: f32, lamps: f32) -> Light {
    let over = at + Vec3::Y * 0.6 * size;
    let light = Light {
        lamp: at + Vec3::new(0.7, 2.5, 1.7),
        colour: Vec3::ONE,
        size: 0.30,
        dark: 0.6,
        over,
        reach: 1.05 * size,
        around: 1.0,
        whole: 1.0,
        time: 0.0,
    };
    match behind {
        Behind::Room(Kind::Living) => Light {
            // The floor lamp beside the sofa.
            lamp: Vec3::new(2.15, 1.53, 0.62),
            colour: Vec3::new(1.0, 0.60, 0.29) * 3.2 * lamps,
            around: 0.35 + 0.65 * lamps,
            ..light
        },
        Behind::Room(Kind::Theatre) => {
            Light { colour: Vec3::new(1.0, 0.72, 0.46) * 5.0 * lamps, around: 0.4 + 0.6 * lamps, ..light }
        }
        // The moon, high and to one side.
        Behind::Room(Kind::Night) => Light {
            lamp: at + Vec3::new(-3.0, 6.0, 3.5),
            colour: Vec3::new(0.62, 0.72, 1.0) * 6.0,
            size: 0.10,
            ..light
        },
        // An ordinary room by day or with its lights on: softly from above.
        Behind::Real | Behind::Dark => {
            Light { colour: Vec3::new(1.0, 0.95, 0.88) * 7.0, size: 0.6, dark: 0.45, ..light }
        }
    }
}

/// The light around in a room nobody has drawn: an ordinary one, lighter above than below.
pub fn unseen(way: Vec3) -> Vec3 {
    let up = way.y * 0.5 + 0.5;
    let walls = Vec3::new(0.20, 0.19, 0.18).lerp(Vec3::new(0.46, 0.44, 0.41), up);
    // A window's worth of light to one side, so that glass and chrome have something to mirror.
    let window = (way.dot(Vec3::new(0.62, 0.30, 0.72)) - 0.90).clamp(0.0, 0.06) / 0.06;
    walls + Vec3::new(1.3, 1.4, 1.55) * window * window
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_a_floor_and_room_for_it() {
        for kind in Kind::ALL {
            let behind = Behind::Room(kind);
            let spot = first(Vec3::ZERO, 0.0);
            assert!(spot.x > 0.3 && spot.z < -1.3, "{spot:?}");
            assert!(
                Vec3::new(spot.x, 0.0, spot.z).distance(Vec3::new(
                    spot.about(Vec3::ZERO).x,
                    0.0,
                    spot.about(Vec3::ZERO).z
                )) < 1e-5
            );
            // In the theatre it stands up among the seats' backs.
            assert!(floor(behind, &spot) <= SEAT_BACKS, "{kind:?}");
        }
        let row = plan(Kind::Theatre).rows[3].at;
        let on = Spot { x: 0.0, z: row.z, turn: 0.0 };
        assert!((floor(Behind::Room(Kind::Theatre), &on) - row.y).abs() < 1e-5);
    }

    #[test]
    fn it_comes_to_stand_before_the_person_and_looks_at_them() {
        let at = Vec3::new(1.0, 1.2, 0.5);
        let spot = Spot::before(at, 0.8, 2.0);
        let pose = spot.pose(0.0);
        let to = (Vec3::new(at.x, 0.0, at.z) - pose.at).normalize();
        assert!((pose.turn * Vec3::Z).dot(to) > 0.999);
        assert_eq!(Spot { x: 90.0, ..spot }.about(at).pose(0.0).at.distance(Vec3::new(1.0, 0.0, 0.5)).round(), 7.0);
    }
}
