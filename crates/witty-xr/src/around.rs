//! The light that isn't on a screen: the visualizer's, all around the person, and the film's, on the walls. Both go
//! through the flash guard's own sums, cell by cell, before anyone sees them.
//!
//! Why the visualizer's picture can't simply be made larger: its guard holds back the average of each of 8 × 5 tiles. On a
//! panel a tile is a few degrees of sight. Around a whole view it would be tens of degrees, and a part of it that is large
//! enough to matter (WCAG 2.3.1 counts a quarter of any 10 degrees, about 5 by 5) could flash while the tile's average
//! stands still. So:
//!
//! 1. Only the picture that already went through the guard is read ([`witty_client`] has no other to give, and none at all
//!    where the guard didn't prove itself).
//! 2. It is averaged into cells of 2.8 degrees, less than the area that matters, and what is shown is only those cells
//!    with smooth steps between them: there is nothing finer that moves.
//! 3. Red is held under the share at which it counts as saturated, so mixing two cells can't make a red flash of them.
//! 4. Each cell goes through [`FlashGuard`] with the *calm* limits, whether calm mode is on or not: the whole view flashing
//!    together is worse than a panel, so the stricter limits are the only ones here.
//!
//! What a cell shows in any stretch of time rises by no more than the guard's `dead_band + rise * time`. A mix of cells is
//! no larger than its largest part, so the same holds for every point between them, and for any area of them.

use glam::Vec3;
use witty_visualizer_core::safety::{FlashGuard, GUARD_CALM, flash_metric_of_light};

use crate::render::Glow;

/// Cells around and up: 2.8 degrees each way.
pub const CELLS: (u32, u32) = (128, 64);
/// How bright the brightest cell gets, of the brightest the display has: it is a light in a dark room, not a screen.
const BRIGHTEST: f32 = 0.35;
/// The share of red in a cell's light, at most. The guard counts red as saturated from 0.8.
const MOST_RED: f32 = 0.72;
/// How long the light takes to follow the music, in seconds.
const FOLLOWS: f32 = 0.45;
/// A gap longer than this between two pictures counts as this long, so that a pause can't save up a jump.
const LONGEST: f32 = 0.1;

/// Cells of light that change no faster than the guard lets them.
pub struct Held {
    guards: Vec<FlashGuard>,
    soft: Vec<Vec3>,
    shown: Vec<Vec3>,
}

/// Takes red down to [`MOST_RED`] of the light.
fn less_red(light: Vec3) -> Vec3 {
    let rest = light.y + light.z;
    let most = rest * MOST_RED / (1.0 - MOST_RED);
    Vec3::new(light.x.min(most), light.y, light.z)
}

impl Held {
    pub fn new(cells: usize) -> Self {
        Self {
            guards: (0..cells).map(|_| FlashGuard::new(GUARD_CALM)).collect(),
            soft: vec![Vec3::ZERO; cells],
            shown: vec![Vec3::ZERO; cells],
        }
    }

    /// Goes towards this light (as many cells as there are; what is missing is dark) for `dt` seconds.
    pub fn step(&mut self, light: &[Vec3], follows: f32, dt: f32) -> &[Vec3] {
        let dt = if dt.is_finite() { dt.clamp(0.0, LONGEST) } else { 0.0 };
        let share = 1.0 - (-dt / follows.max(0.01)).exp();
        for (at, guard) in self.guards.iter_mut().enumerate() {
            let to = light.get(at).copied().filter(|light| light.is_finite()).unwrap_or(Vec3::ZERO);
            self.soft[at] = self.soft[at].lerp(to.clamp(Vec3::ZERO, Vec3::ONE), share);
            let wanted = less_red(self.soft[at]);
            let metric = flash_metric_of_light(wanted.to_array().map(f64::from));
            self.shown[at] = wanted * guard.step(metric, f64::from(dt)) as f32;
        }
        &self.shown
    }

    /// Dark at once, for when there is no picture to make light from. The guards are told, so that light comes back only
    /// as slowly as after any other fall.
    pub fn out(&mut self, dt: f32) {
        let dt = if dt.is_finite() { dt.clamp(0.0, LONGEST) } else { 0.0 };
        for (at, guard) in self.guards.iter_mut().enumerate() {
            (self.soft[at], self.shown[at]) = (Vec3::ZERO, Vec3::ZERO);
            guard.step(0.0, f64::from(dt));
        }
    }

    pub fn shown(&self) -> &[Vec3] {
        &self.shown
    }

    /// Nothing of it can be seen any more.
    pub fn is_dark(&self) -> bool {
        self.shown.iter().all(|light| light.max_element() < 0.002)
    }
}

/// The visualizer's light around the person.
pub struct Around {
    sampler: crate::sampler::Sampler,
    held: Held,
    /// The last averages that came.
    light: Vec<Vec3>,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    dark: bool,
}

/// A half float, for the texture the cells are in: only what is from 0 to 1 is ever put in one.
fn half(value: f32) -> u16 {
    let value = value.clamp(0.0, 1.0);
    if value < 6.2e-5 {
        return (value * 16_777_216.0) as u16;
    }
    let bits = value.to_bits();
    let exponent = (bits >> 23) as i32 - 127 + 15;
    ((exponent as u32) << 10 | (bits >> 13 & 0x3ff)) as u16
}

impl Around {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light around"),
            size: wgpu::Extent3d { width: CELLS.0, height: CELLS.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            sampler: crate::sampler::Sampler::new(device, CELLS, true),
            held: Held::new((CELLS.0 * CELLS.1) as usize),
            light: Vec::new(),
            texture,
            view,
            dark: true,
        }
    }

    /// `guarded` is the visualizer's picture after its guard; `None` when there is none, and the light is dark at once.
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        guarded: Option<&wgpu::TextureView>,
        dt: f32,
    ) {
        match guarded {
            Some(picture) => {
                self.sampler.ask(device, queue, encoder, picture, crate::space::WHOLE);
                if let Some(mut light) = self.sampler.take() {
                    light.iter_mut().for_each(|cell| *cell *= BRIGHTEST);
                    self.light = light;
                }
            }
            None => {
                drop(self.sampler.take());
                self.light.clear();
                self.held.out(dt);
                self.dark = true;
                return;
            }
        }
        if self.dark && self.light.is_empty() {
            return;
        }
        let shown = self.held.step(&self.light, FOLLOWS, dt);
        let texels: Vec<[u16; 4]> =
            shown.iter().map(|cell| [half(cell.x), half(cell.y), half(cell.z), half(1.0)]).collect();
        queue.write_texture(
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(CELLS.0 * 8), rows_per_image: None },
            wgpu::Extent3d { width: CELLS.0, height: CELLS.1, depth_or_array_layers: 1 },
        );
        self.dark = self.held.is_dark();
    }

    /// The encoder of [`Around::step`] was handed in.
    pub fn sent(&mut self) {
        self.sampler.sent();
    }

    /// The light to draw, while there is any.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        (!self.dark).then_some(&self.view)
    }
}

/// How much of the film's picture is read for the walls: three across and two up, each from a few cells.
const FILM: (u32, u32) = (12, 8);
/// The walls follow the film this slowly, in seconds: a cut is a soft change of light, never a blink.
const WALLS: f32 = 0.7;

/// The film's light on the walls.
pub struct Walls {
    sampler: crate::sampler::Sampler,
    held: Held,
    light: Vec<Vec3>,
}

impl Walls {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            sampler: crate::sampler::Sampler::new(device, FILM, false),
            held: Held::new(6),
            light: vec![Vec3::ZERO; 6],
        }
    }

    /// `film` is `None` while no film is on the screen. Inside it is its picture and the part of it that one eye sees,
    /// when there is a new one to read; the walls keep following the last one otherwise.
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        film: Option<Option<(&wgpu::TextureView, crate::space::Part)>>,
        dt: f32,
    ) {
        match film {
            Some(Some((picture, part))) => self.sampler.ask(device, queue, encoder, picture, part),
            Some(None) => {}
            None => self.light.fill(Vec3::ZERO),
        }
        if let (Some(cells), true) = (self.sampler.take(), film.is_some()) {
            for (at, light) in self.light.iter_mut().enumerate() {
                let (col, row) = (at % 3 * 4, at / 3 * 4);
                *light =
                    (0..16).map(|cell| cells[(row + cell / 4) * FILM.0 as usize + col + cell % 4]).sum::<Vec3>() / 16.0;
            }
        }
        self.held.step(&self.light, WALLS, dt);
    }

    pub fn sent(&mut self) {
        self.sampler.sent();
    }

    pub fn glow(&self, strength: f32) -> Glow {
        let shown = self.held.shown();
        Glow { parts: [[shown[0], shown[1], shown[2]], [shown[3], shown[4], shown[5]]], strength }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn out_is_dark_at_once_and_light_comes_back_slowly() {
        let mut held = super::Held::new(1);
        let bright = [super::Vec3::splat(0.5)];
        (0..600).for_each(|_| {
            let _ = held.step(&bright, 0.1, 1.0 / 72.0);
        });
        let before = held.shown()[0].x;
        held.out(1.0 / 72.0);
        assert_eq!(held.shown()[0].x, 0.0);
        let next = held.step(&bright, 0.1, 1.0 / 72.0)[0].x;
        assert!(next < before * 0.5, "{next} {before}");
    }

    use super::*;
    use witty_visualizer_core::safety::worst_flashes_per_second;

    /// Whatever comes in, no cell and no mix of two cells flashes, by the core's own count.
    #[test]
    fn nothing_around_flashes() {
        let (white, red, black) = (Vec3::ONE, Vec3::X, Vec3::ZERO);
        for (one, other) in [(white, black), (red, black), (red, Vec3::Y), (white, red)] {
            for frames in [1, 2, 4, 9] {
                let mut held = Held::new(2);
                let (mut times, mut values) = (Vec::new(), [const { Vec::new() }; 3]);
                for frame in 0..900_usize {
                    let on = frame / frames % 2 == 0;
                    let light = if on { [one, other] } else { [other, one] };
                    let shown = held.step(&light, 0.01, 1.0 / 90.0).to_vec();
                    times.push(frame as f64 / 90.0);
                    for (values, light) in values.iter_mut().zip([shown[0], shown[1], (shown[0] + shown[1]) / 2.0]) {
                        values.push(flash_metric_of_light(light.to_array().map(f64::from)));
                    }
                }
                for values in &values {
                    assert_eq!(worst_flashes_per_second(values, &times), 0, "{one} {other} every {frames}");
                }
            }
        }
    }

    #[test]
    fn a_long_gap_saves_nothing_up() {
        let mut held = Held::new(1);
        held.step(&[Vec3::ONE], 0.01, 0.01);
        let before = held.shown()[0].x;
        let after = held.step(&[Vec3::ONE], 0.01, 60.0)[0].x;
        assert!(after - before < 0.05, "{before} {after}");
    }

    #[test]
    fn halves_are_right() {
        assert_eq!([half(0.0), half(1.0), half(0.5), half(0.25)], [0, 0x3c00, 0x3800, 0x3400]);
    }
}
