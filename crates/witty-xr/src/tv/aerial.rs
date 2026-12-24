//! The two rods of an aerial: each leans to wherever a hand takes it, and the further from where it belongs, the less of
//! the picture comes through. A thump on the set helps for a while.

use glam::{Quat, Vec3};

/// How far a rod may lean, and from where on that is noticed, in radians.
const MOST: f32 = 1.25;
const NOTICED: f32 = 0.08;
const LOST: f32 = 0.75;
/// How long a thump helps, in seconds.
const HELPS: f32 = 40.0;

#[derive(Clone, Copy, Debug)]
pub struct Aerial {
    rods: [Quat; 2],
    helped: f32,
    /// They go back to where they belong.
    home: bool,
}

impl Default for Aerial {
    fn default() -> Self {
        Self { rods: [Quat::IDENTITY; 2], helped: 0.0, home: false }
    }
}

impl Aerial {
    pub fn rod(&self, which: usize) -> Quat {
        self.rods[which]
    }

    /// Takes a rod from `was` to where it points along `to` instead of `from`.
    pub fn lean(&mut self, which: usize, was: Quat, from: Vec3, to: Vec3) {
        self.home = false;
        // Never down into the set.
        let to = Vec3::new(to.x, to.y.max(0.12), to.z).normalize_or(Vec3::Y);
        let turn = (Quat::from_rotation_arc(from.normalize_or(Vec3::Y), to) * was).normalize();
        let angle = turn.angle_between(Quat::IDENTITY);
        self.rods[which] = if angle > MOST { Quat::IDENTITY.slerp(turn, MOST / angle) } else { turn };
    }

    /// Puts both back.
    pub fn reset(&mut self) {
        (self.home, self.helped) = (true, 0.0);
    }

    pub fn thump(&mut self) {
        self.helped = HELPS;
    }

    pub fn step(&mut self, dt: f32) {
        self.helped = (self.helped - dt).max(0.0);
        if self.home {
            let share = 1.0 - (-dt * 7.0).exp();
            for rod in &mut self.rods {
                *rod = rod.slerp(Quat::IDENTITY, share);
            }
            if self.is_straight() {
                *self = Self::default();
            }
        }
    }

    pub fn is_straight(&self) -> bool {
        self.rods.iter().all(|rod| rod.angle_between(Quat::IDENTITY) < 0.004)
    }

    /// How much of the signal is lost, from 0 to 1: one rod alone makes it bad, and both together take it away.
    pub fn loss(&self) -> f32 {
        let [a, b] = self.rods.map(|rod| {
            let x = ((rod.angle_between(Quat::IDENTITY) - NOTICED) / (LOST - NOTICED)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        });
        let loss = 1.0 - (1.0 - a * 0.85) * (1.0 - b * 0.85);
        // Fades back in over the last seconds.
        let helped = (self.helped / 5.0).min(1.0) * if loss > 0.95 { 0.35 } else { 0.8 };
        let loss = if loss > 0.95 { 1.0 } else { loss };
        loss * (1.0 - helped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rod_that_is_moved_loses_the_picture_and_a_reset_brings_it_back() {
        let mut aerial = Aerial::default();
        assert_eq!(aerial.loss(), 0.0);
        let way = Vec3::new(-0.5, 0.8, 0.0);
        aerial.lean(0, Quat::IDENTITY, way, Vec3::new(1.0, 0.3, 0.0));
        let one = aerial.loss();
        assert!((0.5..0.95).contains(&one), "{one}");
        aerial.lean(1, Quat::IDENTITY, Vec3::new(0.5, 0.8, 0.0), Vec3::new(-1.0, -4.0, 0.0));
        assert_eq!(aerial.loss(), 1.0);
        aerial.thump();
        assert!(aerial.loss() < 0.7);
        aerial.reset();
        (0..200).for_each(|_| aerial.step(1.0 / 72.0));
        assert_eq!(aerial.loss(), 0.0);
        assert!(aerial.is_straight());
    }

    #[test]
    fn a_thump_helps_for_a_while_only() {
        let mut aerial = Aerial::default();
        aerial.lean(0, Quat::IDENTITY, Vec3::Y, Vec3::X);
        let before = aerial.loss();
        aerial.thump();
        assert!(aerial.loss() < before * 0.3);
        (0..60).for_each(|_| aerial.step(1.0));
        assert_eq!(aerial.loss(), before);
    }
}
