//! What the hands do in one frame, whatever they hold.

use glam::{Vec2, Vec3};

use crate::space::Pose;

#[derive(Clone, Debug, Default)]
pub struct Input {
    /// The left hand and the right.
    pub hands: [Option<Hand>; 2],
    /// Where the eyes look, where the headset tells that and it was asked for. It is never kept.
    pub eyes: Option<Pose>,
}

#[derive(Clone, Debug)]
pub struct Hand {
    /// Where it points from, and where to. `None` while it can't be told.
    pub aim: Option<Pose>,
    pub grip: Option<Pose>,
    /// The trigger or the pinch, from 0 to 1.
    pub select: f32,
    /// The grip, or a whole hand closed, from 0 to 1.
    pub squeeze: f32,
    /// Right and up are more than 0.
    pub stick: Vec2,
    pub stick_in: bool,
    /// A or X: presses, as the trigger does.
    pub first: bool,
    /// B or Y: back.
    pub second: bool,
    /// The menu button, or the hand's own sign for it.
    pub menu: bool,
    /// The joints of a bare hand, in OpenXR's order. `None`: a controller.
    pub joints: Option<Box<[(Vec3, f32); 26]>>,
    /// A computer's mouse, which points from the eyes: nothing of it is drawn but where it points.
    pub mouse: bool,
}

impl Hand {
    pub fn is_bare(&self) -> bool {
        self.joints.is_some()
    }
}

/// A press with some room between down and up, so that a hand at the edge of it doesn't rattle.
#[derive(Clone, Copy, Debug, Default)]
pub struct Closes {
    pub down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Down,
    Up,
}

impl Closes {
    pub fn step(&mut self, value: f32) -> Option<Edge> {
        let down = if self.down { value > 0.35 } else { value > 0.7 };
        (down != self.down).then(|| {
            self.down = down;
            if down { Edge::Down } else { Edge::Up }
        })
    }
}

/// Takes the shaking out of a ray: still when the hand is still, and quick when it moves (a one euro filter on the
/// direction and the place).
#[derive(Clone, Copy, Debug, Default)]
pub struct Steady {
    at: Option<(Pose, f32)>,
}

impl Steady {
    pub fn step(&mut self, pose: Pose, dt: f32) -> Pose {
        let Some((before, speed)) = self.at else {
            self.at = Some((pose, 0.0));
            return pose;
        };
        let dt = dt.clamp(0.001, 0.1);
        let turned = before.ahead().angle_between(pose.ahead()) + (pose.at - before.at).length();
        // A jump: the hand was lost and found somewhere else.
        if turned > 1.0 {
            self.at = Some((pose, 0.0));
            return pose;
        }
        let share = |cutoff: f32| 1.0 - (-std::f32::consts::TAU * cutoff * dt).exp();
        let speed = speed + (turned / dt - speed) * share(1.5);
        let now = before.towards(&pose, share(1.4 + 9.0 * speed));
        self.at = Some((now, speed));
        now
    }

    pub fn lost(&mut self) {
        self.at = None;
    }
}
