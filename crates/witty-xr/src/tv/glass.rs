//! What a set's glass shows from one moment to the next: warming up, the picture, soft static where there is none, the dot
//! that is left when it is switched off, and the channel's number.
//!
//! Nothing here can flash. Static is grain far smaller than what matters to an eye, over a light that stands still, and how
//! light the glass is altogether goes through the core's own [`FlashGuard`]: however fast somebody switches, zaps or shakes
//! the aerial, it comes up only as slowly as the guard lets it.

use witty_visualizer_core::safety::{FlashGuard, GuardLimits};

use crate::sets::number_seen;

/// How light a usual picture and the static are on the average, as linear light.
const FILM: f32 = 0.18;
const SNOW: f32 = 0.15;
/// How long a tube takes to warm up, and glass without one, in seconds.
const WARM: f32 = 2.2;
const LIT: f32 = 0.6;
/// How long the picture takes to fall together, and its dot to go.
const FALLS: f32 = 0.45;
const DOT: f32 = 1.7;
/// How long picture and static take to go over into each other.
const OVER: f32 = 0.35;

/// What is wanted of the glass in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Want {
    pub on: bool,
    /// There is a picture to show.
    pub picture: bool,
    /// How much static is over it, from 0 to 1. At 1 the picture is lost.
    pub fuzz: f32,
    /// How much of a rolling band of interference is over it.
    pub bars: f32,
    /// It has a tube.
    pub tube: bool,
    pub calm: bool,
}

/// What the shader is told.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    /// How light the glass is, from 0 to 1.
    pub on: f32,
    pub film: f32,
    pub snow: f32,
    pub bars: f32,
    /// How high the picture still is: 1 is all of it.
    pub open: f32,
    /// How much of the dot is left.
    pub dot: f32,
}

impl Shown {
    /// The light of all of it together, as linear light.
    pub fn light(&self) -> f32 {
        self.on * self.open.max(0.02) * (self.film * FILM + self.snow * SNOW)
    }

    /// The light of its static.
    pub fn snow_light(&self) -> f32 {
        self.on * self.snow * SNOW
    }
}

pub struct Glass {
    warm: f32,
    /// Seconds since it was switched off.
    off: f32,
    film: f32,
    snow: f32,
    bars: f32,
    guard: FlashGuard,
    calm: bool,
    shown: Shown,
    /// The channel's number, and for how long it has been there.
    number: Option<((u32, Option<u32>), f32)>,
}

/// A channel's number: a whole one, or one with a part after a point or a line, such as 5.1. Others aren't drawn.
pub fn number(words: &str) -> Option<(u32, Option<u32>)> {
    let words = words.trim();
    let (whole, part) = match words.split_once(['.', '-']) {
        Some((whole, part)) => (whole, Some(part.parse().ok().filter(|part| *part < 1000)?)),
        None => (words, None),
    };
    Some((whole.parse().ok().filter(|whole| *whole < 100_000)?, part))
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            warm: 0.0,
            off: 60.0,
            film: 0.0,
            snow: 0.0,
            bars: 0.0,
            guard: FlashGuard::new(GuardLimits::for_calm(true)),
            calm: true,
            shown: Shown::default(),
            number: None,
        }
    }
}

impl Glass {
    /// Shows a channel's number from now on, for a moment.
    pub fn show_number(&mut self, number: Option<(u32, Option<u32>)>) {
        self.number = number.map(|number| (number, 0.0));
    }

    /// The number, and how much of it is still seen.
    pub fn number(&self) -> Option<((u32, Option<u32>), f32)> {
        self.number.map(|(number, since)| (number, number_seen(since))).filter(|(_, seen)| *seen > 0.0)
    }

    pub fn step(&mut self, want: Want, dt: f32) -> Shown {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        if self.calm != want.calm {
            // A new guard remembers nothing, so it begins from the dark.
            (self.guard, self.calm) = (FlashGuard::new(GuardLimits::for_calm(want.calm)), want.calm);
        }
        if let Some((_, since)) = &mut self.number {
            *since += dt;
        }
        let share = 1.0 - (-dt / OVER).exp();
        let fuzz = if want.tube { want.fuzz.clamp(0.0, 1.0) } else { 0.0 };
        // Calm, there is no static and no band: what is lost of the signal only dims the picture.
        let (film, snow) = match (want.picture, want.tube && !want.calm) {
            (true, true) => (1.0 - fuzz, fuzz),
            (true, false) => (1.0 - fuzz, 0.0),
            (false, true) => (0.0, 0.85),
            (false, false) => (0.0, 0.0),
        };
        let bars = if want.tube && !want.calm { want.bars.clamp(0.0, 1.0) } else { 0.0 };
        self.bars += (bars - self.bars) * share;
        self.film += (film - self.film) * share;
        // Calm mode turned on takes the static away at once.
        self.snow = if want.calm { 0.0 } else { self.snow + (snow - self.snow) * share };
        let bars = if want.calm { 0.0 } else { self.bars };
        let mut now = Shown { film: self.film, snow: self.snow, bars, open: 1.0, ..Shown::default() };
        if want.on {
            self.off = 0.0;
            self.warm = (self.warm + dt / if want.tube { WARM } else { LIT }).min(1.0);
            now.on = ease(self.warm);
        } else {
            self.off += dt;
            let left = 1.0 - ease(self.off / FALLS);
            now.on = ease(self.warm) * left;
            if want.tube {
                now.open = left.max(0.004);
                now.dot = ease(self.warm) * ease(self.off / FALLS) * (1.0 - ease((self.off - FALLS) / DOT));
            }
            if self.off > FALLS + DOT {
                self.warm = 0.0;
                self.number = None;
            }
        }
        now.on *= self.guard.step(f64::from(now.light()), f64::from(dt)) as f32;
        self.shown = now;
        now
    }

    pub fn shown(&self) -> Shown {
        self.shown
    }

    /// Nothing of it is seen any more.
    pub fn is_dark(&self) -> bool {
        self.shown.on < 0.002 && self.shown.dot < 0.002
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_visualizer_core::safety::worst_flashes_per_second;

    const DT: f32 = 1.0 / 72.0;

    fn on() -> Want {
        Want { on: true, picture: true, fuzz: 0.0, bars: 0.0, tube: true, calm: true }
    }

    #[test]
    fn it_warms_up_and_leaves_a_dot() {
        let mut glass = Glass::default();
        assert!(glass.step(on(), DT).on < 0.05);
        for _ in 0..600 {
            glass.step(on(), DT);
        }
        let shown = glass.shown();
        assert!(shown.on > 0.98 && shown.film > 0.98 && shown.open == 1.0, "{shown:?}");
        let off = Want { on: false, ..on() };
        for _ in 0..40 {
            glass.step(off, DT);
        }
        assert!(glass.shown().dot > 0.5 && glass.shown().on < 0.01, "{:?}", glass.shown());
        for _ in 0..200 {
            glass.step(off, DT);
        }
        assert!(glass.is_dark());
    }

    #[test]
    fn nothing_anybody_does_to_it_flashes() {
        for calm in [true, false] {
            for every in [3_usize, 9, 20, 45] {
                for what in 0..3 {
                    let mut glass = Glass::default();
                    let (mut values, mut times) = (Vec::new(), Vec::new());
                    for frame in 0..2000_usize {
                        let up = frame / every % 2 == 0;
                        let want = match what {
                            0 => Want { on: up, calm, ..on() },
                            1 => Want { picture: up, calm, ..on() },
                            _ => Want { fuzz: if up { 1.0 } else { 0.0 }, calm, ..on() },
                        };
                        values.push(f64::from(glass.step(want, DT).light()));
                        times.push(frame as f64 / 72.0);
                    }
                    // Calm, none at all; and never near the three a second that may harm somebody.
                    let worst = worst_flashes_per_second(&values, &times);
                    assert!(worst <= u32::from(!calm), "{what} every {every}: {worst}");
                }
            }
        }
    }

    #[test]
    fn calm_mode_has_no_static_and_no_band() {
        let mut glass = Glass::default();
        for (picture, fuzz) in [(true, 0.5), (true, 1.0), (false, 1.0)] {
            for _ in 0..200 {
                let shown = glass.step(Want { picture, fuzz, bars: 1.0, ..on() }, DT);
                assert!(shown.snow == 0.0 && shown.bars == 0.0, "{shown:?}");
            }
        }
        for _ in 0..200 {
            glass.step(Want { fuzz: 0.5, bars: 1.0, calm: false, ..on() }, DT);
        }
        assert!(glass.shown().snow > 0.4 && glass.shown().bars > 0.9);
    }

    #[test]
    fn numbers_are_read_as_they_are_written() {
        assert_eq!(number("7"), Some((7, None)));
        assert_eq!(number(" 5.1"), Some((5, Some(1))));
        assert_eq!(number("12-3"), Some((12, Some(3))));
        assert_eq!(number("A7"), None);
        let mut glass = Glass::default();
        glass.show_number(number("7"));
        assert_eq!(glass.number(), Some(((7, None), 1.0)));
        for _ in 0..200 {
            glass.step(on(), DT);
        }
        assert_eq!(glass.number(), None);
    }

    #[test]
    fn a_set_without_a_tube_has_no_static() {
        let mut glass = Glass::default();
        for _ in 0..100 {
            glass.step(Want { fuzz: 1.0, tube: false, ..on() }, DT);
        }
        assert_eq!(glass.shown().snow, 0.0);
    }
}
