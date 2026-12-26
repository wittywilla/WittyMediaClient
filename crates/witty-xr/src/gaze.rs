//! Look and pinch: the pointer is where the person looks, and a pinch (or A, or the trigger) chooses it. A pinch that is
//! held moves the pointer by as much as the hand moves, so that it drags and scrolls as a hand's own ray does; the eyes
//! are free meanwhile. Nothing is chosen by looking alone, unless the person asks for that: with [`Dwell`] what is looked
//! at long enough is chosen, for whoever has no hand to pinch with.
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

/// How long a look may stray off what it is on, as at its edge, before that counts.
const STRAY: f32 = 0.12;
/// How far the pointer has to go, in radians, before something else that came to be there is chosen too.
const ELSEWHERE: f32 = 0.05;

/// Looking at one thing for a while chooses it, once.
#[derive(Clone, Copy, Debug)]
pub struct Dwell<T> {
    on: Option<T>,
    /// How long it was looked at, and how long ago last.
    been: f32,
    off: f32,
    /// Where the pointer was as something was chosen: until it goes elsewhere nothing more is.
    chose: Option<Pose>,
}

impl<T> Default for Dwell<T> {
    fn default() -> Self {
        Self { on: None, been: 0.0, off: 0.0, chose: None }
    }
}

impl<T: Copy + PartialEq> Dwell<T> {
    /// Takes what is looked at and by which ray, and how long is long enough. Something that `again` can be chosen over
    /// and over, as a key is. Gives how much of that time went by, from 0 to 1, and what is chosen now.
    pub fn step(&mut self, on: Option<T>, ray: Pose, again: bool, long: f32, dt: f32) -> (f32, Option<T>) {
        if self.chose.is_some_and(|from| from.ahead().angle_between(ray.ahead()) > ELSEWHERE) {
            self.chose = None;
        }
        if on.is_none() || on != self.on {
            self.off += dt;
            if on.is_some() || self.off > STRAY {
                (self.on, self.been, self.off) = (on, 0.0, 0.0);
            }
            // What it strayed from doesn't go on meanwhile.
            if on.is_none() {
                return (0.0, None);
            }
        } else {
            self.off = 0.0;
        }
        if self.chose.is_some() && !again {
            self.been = 0.0;
            return (0.0, None);
        }
        self.been += dt;
        if self.been < long {
            return (self.been / long, None);
        }
        (self.been, self.chose) = (0.0, Some(ray));
        (0.0, self.on)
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

    /// Looks for a time, and gives what was chosen in it.
    fn look(dwell: &mut Dwell<u8>, on: Option<u8>, ray: Pose, again: bool, seconds: f32) -> Vec<u8> {
        (0..(seconds / DT) as usize).filter_map(|_| dwell.step(on, ray, again, 1.0, DT).1).collect()
    }

    #[test]
    fn a_long_look_chooses_once() {
        let (mut dwell, here) = (Dwell::default(), facing(0.0, 0.0));
        assert!(look(&mut dwell, Some(1), here, false, 0.9).is_empty());
        assert!(look(&mut dwell, None, here, false, 0.05).is_empty(), "a stray at its edge");
        assert_eq!(look(&mut dwell, Some(1), here, false, 0.2), [1_u8]);
        assert!(look(&mut dwell, Some(1), here, false, 5.0).is_empty());
        // Something new under the same look, as on a page that just opened, isn't chosen by not moving.
        assert!(look(&mut dwell, Some(2), here, false, 5.0).is_empty());
        assert_eq!(look(&mut dwell, Some(2), facing(0.1, 0.0), false, 1.1), [2_u8]);
        look(&mut dwell, None, facing(0.4, 0.0), false, 0.5);
        assert_eq!(look(&mut dwell, Some(2), facing(0.1, 0.0), false, 1.1), [2_u8], "looked away and back");
    }

    #[test]
    fn a_key_is_chosen_over_and_over() {
        let mut dwell = Dwell::default();
        assert_eq!(look(&mut dwell, Some(7), facing(0.0, 0.0), true, 3.2), [7_u8; 3]);
    }

    #[test]
    fn a_hand_found_late_does_not_jump() {
        let mut anchor = Anchor::new(facing(0.3, 0.0), None);
        let first = anchor.ray(Some(facing(-1.0, 0.5)));
        assert!(first.ahead().distance(facing(0.3, 0.0).ahead()) < 1e-4);
    }
}
