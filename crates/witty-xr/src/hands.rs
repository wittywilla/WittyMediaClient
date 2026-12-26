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

/// A bare finger that pokes: it presses as its tip goes through a surface from the front, and lets go as it comes back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Poke {
    #[default]
    Away,
    /// Near enough for the surface to be what the hand means.
    Near,
    Down,
}

impl Poke {
    /// Takes how far in front of the surface the tip is, in metres, or `None` where it is beside it.
    pub fn step(&mut self, before: Option<f32>) -> Self {
        *self = match (*self, before) {
            (_, None) => Self::Away,
            // A finger that is found behind a surface never pressed it.
            (Self::Away, Some(before)) if (0.0..0.06).contains(&before) => Self::Near,
            (Self::Near, Some(before)) if before <= 0.0 => Self::Down,
            (Self::Near, Some(before)) if before > 0.08 => Self::Away,
            // Room between down and up; and an arm that went all the way through has let go.
            (Self::Down, Some(before)) if before > 0.012 => Self::Near,
            (Self::Down, Some(before)) if before < -0.15 => Self::Away,
            (same, _) => same,
        };
        *self
    }
}

/// Which hand the one pointer of the app follows: the one that `chose` last, unless it is gone or only the other is on
/// the app's panel. A hand that `holds` something keeps it.
pub fn leading(chose: usize, there: [bool; 2], on_app: [bool; 2], holds: [bool; 2]) -> usize {
    let other = 1 - chose;
    let gone = !there[chose] && there[other];
    let elsewhere = !on_app[chose] && on_app[other] && !holds[chose];
    if gone || elsewhere { other } else { chose }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poke_presses_once_and_only_from_the_front() {
        let mut poke = Poke::default();
        assert_eq!(poke.step(Some(-0.02)), Poke::Away, "found behind it");
        assert_eq!(poke.step(Some(0.2)), Poke::Away);
        let seen = [0.05, 0.01, -0.01, 0.005, -0.02, 0.02].map(|before| poke.step(Some(before)));
        assert_eq!(seen, [Poke::Near, Poke::Near, Poke::Down, Poke::Down, Poke::Down, Poke::Near]);
        poke.step(Some(-0.01));
        assert_eq!(poke.step(None), Poke::Away, "slipped off its edge");
        assert_eq!(poke.step(Some(-0.01)), Poke::Away);
    }

    #[test]
    fn the_app_follows_whichever_hand_points_at_it() {
        let (both, none) = ([true; 2], [false; 2]);
        for chose in 0..2 {
            let only = |at: usize| [at == 0, at == 1];
            let other = 1 - chose;
            assert_eq!(leading(chose, both, both, none), chose, "the one that chose last");
            assert_eq!(leading(chose, both, only(other), none), other);
            assert_eq!(leading(chose, both, only(other), only(chose)), chose, "it holds something");
            assert_eq!(leading(chose, only(other), none, none), other, "it was put down");
            assert_eq!(leading(chose, none, none, none), chose);
        }
    }
}
