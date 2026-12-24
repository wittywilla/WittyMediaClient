//! Look and pinch: the pointer is where the person looks, and a pinch (or A, or the trigger) chooses it. A pinch that is
//! held moves the pointer by as much as the hand moves, so that it drags and scrolls as a hand's own ray does; the eyes
//! are free meanwhile. Nothing is chosen by looking alone.
//!
//! What the eyes look at is used for the frame it is in, and is never kept or written down.

use std::f32::consts::{PI, TAU};

use glam::Quat;

use crate::hands::Steady;
use crate::space::Pose;

/// How far the eyes, or the head, can stray with the pointer staying put: half a degree, and a sixth of one.
const EYES_STILL: f32 = 0.009;
const HEAD_STILL: f32 = 0.0028;
/// How long the eyes may be lost, as in a blink, before the head stands in.
const BLINK: f32 = 0.4;

/// Where the person looks, without the shaking.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gaze {
    steady: Steady,
    shown: Option<Pose>,
    /// The eyes as they were last found, and how long ago.
    eyes: Option<(Pose, f32)>,
}

impl Gaze {
    /// Takes where the eyes look, if that is known, and where the head faces. Gives the pointer's ray, and whether it is
    /// the eyes'.
    pub fn step(&mut self, eyes: Option<Pose>, head: Pose, dt: f32) -> (Pose, bool) {
        self.eyes = match eyes {
            Some(eyes) => Some((eyes, 0.0)),
            None => self.eyes.map(|(eyes, ago)| (eyes, ago + dt)).filter(|(_, ago)| *ago < BLINK),
        };
        let by_eyes = self.eyes.is_some();
        let to = self.steady.step(self.eyes.map_or(head, |(eyes, _)| eyes), dt);
        let within = if by_eyes { EYES_STILL } else { HEAD_STILL };
        let shown = match self.shown {
            None => to,
            Some(before) => {
                // It is pulled along as if on a string of that length: still inside it, and no steps outside.
                let apart = before.ahead().angle_between(to.ahead());
                let share = if apart > within { 1.0 - within / apart } else { 0.0 };
                Pose { at: to.at, turn: before.turn.slerp(to.turn, share) }
            }
        };
        self.shown = Some(shown);
        (shown, by_eyes)
    }
}

/// A pinch that is held: what was looked at as it began, and where the hand pointed then.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    gaze: Pose,
    hand: Option<Pose>,
}

impl Anchor {
    pub fn new(gaze: Pose, hand: Option<Pose>) -> Self {
        Self { gaze, hand }
    }

    /// The pointer's ray now: from what was looked at, turned as far to the side and up as the hand's own ray has.
    pub fn ray(&mut self, hand: Option<Pose>) -> Pose {
        // A hand that couldn't be told at first counts from where it is first found.
        self.hand = self.hand.or(hand);
        let (Some(from), Some(now)) = (self.hand, hand) else { return self.gaze };
        let side = (now.heading() - from.heading() + PI).rem_euclid(TAU) - PI;
        let up = now.pitch() - from.pitch();
        let turn = Quat::from_rotation_y(self.gaze.heading() + side)
            * Quat::from_rotation_x((self.gaze.pitch() + up).clamp(-1.5, 1.5));
        Pose::new(self.gaze.at, turn)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    const DT: f32 = 1.0 / 72.0;

    fn facing(side: f32, up: f32) -> Pose {
        Pose::new(Vec3::Y, Quat::from_rotation_y(side) * Quat::from_rotation_x(up))
    }

    #[test]
    fn small_shakes_of_the_eyes_do_not_move_the_pointer() {
        let mut gaze = Gaze::default();
        let head = facing(0.0, 0.0);
        let (first, by_eyes) = gaze.step(Some(facing(0.1, 0.0)), head, DT);
        assert!(by_eyes);
        for at in 0..200 {
            let shake = if at % 2 == 0 { 0.006 } else { -0.006 };
            let (now, _) = gaze.step(Some(facing(0.1 + shake, -shake / 2.0)), head, DT);
            assert!(now.ahead().angle_between(first.ahead()) < 0.004, "{at}");
        }
    }

    #[test]
    fn a_look_elsewhere_is_followed_at_once() {
        let mut gaze = Gaze::default();
        let head = facing(0.0, 0.0);
        gaze.step(Some(facing(0.0, 0.0)), head, DT);
        let mut now = head;
        for _ in 0..14 {
            (now, _) = gaze.step(Some(facing(0.5, 0.2)), head, DT);
        }
        assert!(now.ahead().angle_between(facing(0.5, 0.2).ahead()) < 0.03);
    }

    #[test]
    fn the_head_stands_in_for_eyes_that_are_not_there() {
        let mut gaze = Gaze::default();
        let head = facing(-0.4, 0.0);
        assert!(!gaze.step(None, head, DT).1);
        gaze.step(Some(facing(0.2, 0.0)), head, DT);
        // A blink keeps what the eyes were on.
        let (now, by_eyes) = gaze.step(None, head, 0.2);
        assert!(by_eyes && now.heading() > -0.4);
        for _ in 0..30 {
            gaze.step(None, head, DT);
        }
        let mut last = (now, true);
        for _ in 0..70 {
            last = gaze.step(None, head, DT);
        }
        let (now, by_eyes) = last;
        assert!(!by_eyes && (now.heading() + 0.4).abs() < 0.01);
    }

    #[test]
    fn a_held_pinch_moves_by_as_much_as_the_hand_does() {
        let mut anchor = Anchor::new(facing(0.3, -0.2), Some(facing(-0.5, 0.4)));
        let still = anchor.ray(Some(facing(-0.5, 0.4)));
        assert!(still.ahead().distance(facing(0.3, -0.2).ahead()) < 1e-4);
        let moved = anchor.ray(Some(facing(-0.4, 0.3)));
        assert!(moved.ahead().distance(facing(0.4, -0.3).ahead()) < 1e-4);
        assert!(anchor.ray(None).ahead().distance(still.ahead()) < 1e-4);
    }

    #[test]
    fn a_hand_found_late_does_not_jump() {
        let mut anchor = Anchor::new(facing(0.3, 0.0), None);
        let first = anchor.ray(Some(facing(-1.0, 0.5)));
        assert!(first.ahead().distance(facing(0.3, 0.0).ahead()) < 1e-4);
    }
}
