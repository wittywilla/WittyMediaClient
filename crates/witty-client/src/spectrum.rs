//! The app's own visualisers, Bars, Waves and Drift, for a server that has no visualizer module. They are drawn from
//! the spectrum of the sound that plays, as plain shapes of the scene.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use witty_scene::{Fill, Paint, Rect, Rgba};
use witty_sound::Sound;
use witty_visualizer::core::analysis::{Analyzer, SPECTRUM_BINS};
use witty_visualizer::core::tap::SampleTap;
use witty_visualizer::{Follower, MediaSource};

use crate::api::Api;

const BARS: usize = 23;
/// The part of the analyzer's spectrum, from its low end, that the bars show: up to about 8 kHz.
const HEARD: usize = 452;
const MOTES: usize = 14;
/// Lower than this, a level isn't seen.
const STILL: f32 = 0.004;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Bars,
    Waves,
    Drift,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Bars, Self::Waves, Self::Drift];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Bars => "Bars",
            Self::Waves => "Waves",
            Self::Drift => "Drift",
        }
    }
}

/// A soft light of Drift's: where it is as a part of the window, its size, and where it goes in a second.
#[derive(Clone, Copy)]
struct Mote {
    at: [f32; 2],
    size: f32,
    going: [f32; 2],
}

/// Scattered the same way every time.
fn scattered() -> [Mote; MOTES] {
    std::array::from_fn(|index| {
        let part = |step: f32| (index as f32 * step + 0.13).fract();
        Mote {
            at: [part(0.618), part(0.414)],
            size: 0.12 + part(0.732) * 0.2,
            going: [(part(0.236) - 0.5) * 0.02, (part(0.854) - 0.5) * 0.02],
        }
    })
}

/// How high each bar stands and where the lights are.
struct Motion {
    levels: [f32; BARS],
    motes: [Mote; MOTES],
    time: f32,
}

impl Motion {
    fn new() -> Self {
        Self { levels: [0.0; BARS], motes: scattered(), time: 0.0 }
    }

    /// Goes on by `dt` seconds towards what the spectrum (one byte each, from the low end) says.
    fn step(&mut self, spectrum: &[u8], dt: f32, calm: bool) {
        let (rise, fall) = if calm { (2.5, 1.0) } else { (14.0, 3.2) };
        let heard = HEARD.min(spectrum.len());
        for (index, level) in self.levels.iter_mut().enumerate() {
            let range = index * heard / BARS..(index + 1) * heard / BARS;
            let to = f32::from(spectrum[range].iter().copied().max().unwrap_or(0)) / 255.0;
            let speed = if to > *level { rise } else { fall };
            *level += (to - *level) * (dt * speed).min(1.0);
        }
        self.time += dt * if calm { 0.35 } else { 1.0 };
        let push = if calm { 0.35 } else { 1.0 };
        for (index, mote) in self.motes.iter_mut().enumerate() {
            let level = self.levels[(index % 6) * 3];
            for (at, going) in mote.at.iter_mut().zip(mote.going) {
                *at += going * dt * push * (1.0 + level * 2.0);
                *at = (*at + 0.2).rem_euclid(1.4) - 0.2;
            }
        }
    }

    fn settled(&self) -> bool {
        self.levels.iter().all(|level| *level < STILL)
    }

    fn band(&self, from: usize, to: usize) -> f32 {
        self.levels[from..to].iter().sum::<f32>() / (to - from) as f32
    }

    /// What is drawn over a window of this size.
    fn shapes(&self, style: Style, (width, height): (f32, f32), colour: Rgba) -> Vec<(Rect, Paint)> {
        match style {
            Style::Bars => self.bars((width, height), colour),
            Style::Waves => self.waves((width, height), colour),
            Style::Drift => self.drift((width, height), colour),
        }
    }

    fn bars(&self, (width, height): (f32, f32), colour: Rgba) -> Vec<(Rect, Paint)> {
        let gap = width / (BARS * 2) as f32;
        let wide = gap * 0.62;
        let (foot, tall) = (height * 0.62, height * 0.46);
        let mut shapes = Vec::with_capacity(BARS * 2);
        for (index, level) in self.levels.iter().enumerate() {
            let high = ((0.12 + level * 0.88) * tall).min(tall);
            let off = (index as f32 + 0.5) * gap;
            let fade = 1.0 - index as f32 / BARS as f32 * 0.72;
            let fill = Fill::Vertical(colour.with_opacity(0.55 * fade), colour.with_opacity(0.1 * fade));
            for side in [1.0, -1.0] {
                let at = Rect::new(width / 2.0 + off * side - wide / 2.0, foot - high, wide, high);
                shapes.push((at, Paint::Box { fill: fill.clone(), radius: 0.0, border: None }));
            }
        }
        shapes
    }

    fn waves(&self, (width, height): (f32, f32), colour: Rgba) -> Vec<(Rect, Paint)> {
        let (low, middle, high) = (self.band(0, 4), self.band(4, 12), self.band(12, BARS));
        // How high, how many, how fast, where and how strong.
        let layers = [
            (0.2 + low * 0.3, 1.2, 0.5, 0.62, 0.3),
            (0.12 + middle * 0.28, 2.1, -0.7, 0.6, 0.22),
            (0.07 + high * 0.22, 3.4, 1.0, 0.58, 0.16),
        ];
        let area = Rect::new(0.0, height * 0.2, width, height * 0.6);
        let step = (width / 120.0).max(8.0);
        let points = (width / step).ceil().max(1.0) as usize;
        layers
            .into_iter()
            .map(|(tall, many, speed, level, strong): (f32, f32, f32, f32, f32)| {
                let mut path = format!("M0 {:.1}", area.h);
                for point in 0..=points {
                    let x = (point as f32 * step).min(width);
                    let part = x / width.max(1.0);
                    let envelope = (part * PI).sin() * 0.8 + 0.2;
                    let swell = 0.6 + 0.4 * (part * many * TAU + self.time * speed * 1.4).sin();
                    let y = height * level
                        - envelope * height * 0.42 * tall * swell
                        - height * 0.02 * (part * 3.0 + self.time * speed).sin();
                    path.push_str(&format!("L{x:.1} {:.1}", y - area.y));
                }
                path.push_str(&format!("L{width:.1} {:.1}Z", area.h));
                let fill = Fill::Vertical(colour.with_opacity(strong), colour.with_opacity(0.0));
                (area, Paint::Shape { path, fill, line: None })
            })
            .collect()
    }

    fn drift(&self, (width, height): (f32, f32), colour: Rgba) -> Vec<(Rect, Paint)> {
        let long = width.max(height);
        self.motes
            .iter()
            .enumerate()
            .map(|(index, mote)| {
                let level = self.levels[(index % 6) * 3];
                let side = (mote.size + level * 0.1) * long;
                let at = Rect::new(mote.at[0] * width - side / 2.0, mote.at[1] * height - side / 2.0, side, side);
                let fill = Fill::Glow(colour.with_opacity((0.45 + (level * 0.5).min(0.45)) * 0.5));
                (at, Paint::Box { fill, radius: 0.0, border: None })
            })
            .collect()
    }
}

/// One showing, listening to the sound while it is on the screen.
pub struct Spectrum {
    tap: Arc<SampleTap>,
    analyzer: Analyzer,
    left: Vec<f32>,
    right: Vec<f32>,
    /// The sound that is heard, which the tap is given as it is played.
    sound: Option<Sound>,
    /// Without that, decodes the file's own sound beside the player.
    follower: Option<Follower>,
    /// The file the follower decodes: another one needs another showing.
    pub followed: Option<String>,
    motion: Motion,
    last: Option<Instant>,
    /// When the window should be woken next; `None` when nothing moves.
    pub due: Option<Instant>,
}

impl Spectrum {
    pub fn new(api: Api, followed: Option<String>, sound: Option<Sound>) -> Self {
        let tap = Arc::new(SampleTap::new());
        tap.set_enabled(true);
        if let Some(sound) = &sound {
            let tap = tap.clone();
            sound.listen(Some(Arc::new(move |pairs: &[i16], rate, ahead| {
                tap.set_rate(rate);
                tap.set_delay_frames(ahead);
                tap.write(pairs);
            })));
        }
        let follower = followed.clone().filter(|_| sound.is_none()).map(|url| {
            let tap = tap.clone();
            Follower::start(move || api.ranged(&url).map(|source| Box::new(source) as Box<dyn MediaSource>), tap)
        });
        let (left, right) = SampleTap::buffers();
        Self {
            tap,
            analyzer: Analyzer::new(),
            left,
            right,
            sound,
            follower,
            followed,
            motion: Motion::new(),
            last: None,
            due: None,
        }
    }

    /// Listens and moves on to now. `calm` is for a device that asks for less motion.
    pub fn step(&mut self, position: f64, playing: bool, calm: bool) {
        if let Some(follower) = &mut self.follower {
            follower.set_place(position, playing);
        }
        let now = Instant::now();
        let dt = self.last.replace(now).map_or(0.033, |last| now.duration_since(last).as_secs_f32()).min(0.2);
        self.tap.read(&mut self.left, &mut self.right);
        self.analyzer.process(&self.left, &self.right, self.tap.rate(), f64::from(dt));
        let spectrum: &[u8] = if playing { self.analyzer.frame().row(0) } else { &[0; SPECTRUM_BINS] };
        self.motion.step(spectrum, dt, calm);
        let every = Duration::from_millis(if calm { 50 } else { 33 });
        // Paused, the bars come down, and then nothing is drawn anew.
        self.due = (playing || !self.motion.settled()).then(|| now + every);
    }

    pub fn shapes(&self, style: Style, size: (f32, f32), colour: Rgba) -> Vec<(Rect, Paint)> {
        self.motion.shapes(style, size, colour)
    }
}

impl Drop for Spectrum {
    fn drop(&mut self) {
        if let Some(sound) = &self.sound {
            sound.listen(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_rise_with_the_sound_and_come_down_again() {
        let mut motion = Motion::new();
        assert!(motion.settled());
        let mut spectrum = [0; SPECTRUM_BINS];
        spectrum[0] = 255;
        motion.step(&spectrum, 0.1, false);
        assert!(motion.levels[0] > 0.9 && motion.levels[1] == 0.0);
        for _ in 0..100 {
            motion.step(&[0; SPECTRUM_BINS], 0.1, false);
        }
        assert!(motion.settled());
        for style in Style::ALL {
            assert!(!motion.shapes(style, (800.0, 600.0), Rgba([255, 0, 0, 255])).is_empty());
        }
    }
}
