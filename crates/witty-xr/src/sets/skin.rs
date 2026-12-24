//! What the sets are covered with, all of it painted here: wood, cloth, brushed metal, hardboard, and the sheet with every
//! dial, label and number of a set. A skin is two pictures: its colour with how rough it is, and its relief with how shut in
//! it is and how much of it is metal.

use std::f32::consts::TAU;

use glam::{Affine2, Vec2, Vec3};

use super::letters;
use super::rays::each;

pub const SIDE: usize = 1024;

#[derive(Clone, Copy, Debug)]
pub struct Texel {
    pub colour: Vec3,
    /// From the smoothest to the roughest of what it is on, 0 to 1.
    pub rough: f32,
    pub metal: f32,
    /// In metres.
    pub high: f32,
    pub open: f32,
}

impl Default for Texel {
    fn default() -> Self {
        Self { colour: Vec3::ONE, rough: 0.5, metal: 0.0, high: 0.0, open: 1.0 }
    }
}

pub struct Canvas {
    pub texels: Vec<Texel>,
    /// How large one texel is, in metres.
    pub grain: Vec2,
}

/// The number between 0 and 1 that always belongs to a place.
pub fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut n =
        (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
    n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    ((n ^ (n >> 16)) >> 8) as f32 / 16_777_216.0
}

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft hills between -1 and 1, one to a unit, which begin again after `every` units.
pub fn hills(p: Vec2, every: (i32, i32), seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let at = |dx: i32, dy: i32| {
        chance((cell.x as i32 + dx).rem_euclid(every.0), (cell.y as i32 + dy).rem_euclid(every.1), seed) * 2.0 - 1.0
    };
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * f.x;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * f.x;
    low + (high - low) * f.y
}

/// Hills with finer ones on them, over a picture from 0 to 1.
pub fn layers(at: Vec2, often: (i32, i32), count: u32, seed: u32) -> f32 {
    let (mut sum, mut much, mut whole, mut often) = (0.0, 1.0, 0.0, often);
    for k in 0..count {
        sum += hills(at * Vec2::new(often.0 as f32, often.1 as f32), often, seed + k) * much;
        whole += much;
        much *= 0.55;
        often = (often.0 * 2, often.1 * 2);
    }
    sum / whole
}

impl Canvas {
    pub fn paint(size: Vec2, with: impl Fn(Vec2) -> Texel + Sync) -> Self {
        let texels =
            each(SIDE * SIDE, |k| with(Vec2::new((k % SIDE) as f32 + 0.5, (k / SIDE) as f32 + 0.5) / SIDE as f32));
        Self { texels, grain: size / SIDE as f32 }
    }

    /// Changes part of a sheet, given as places from 0 to 1: `with` gets where it is in it, from its middle, in halves of its
    /// height.
    pub fn over(&mut self, corner: Vec2, size: Vec2, with: impl Fn(Vec2, &mut Texel)) {
        let (from, to) = ((corner * SIDE as f32).as_ivec2(), ((corner + size) * SIDE as f32).as_ivec2());
        for y in from.y.max(0)..to.y.min(SIDE as i32) {
            for x in from.x.max(0)..to.x.min(SIDE as i32) {
                let on =
                    (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / SIDE as f32 - corner - size / 2.0) / (size.y / 2.0);
                with(Vec2::new(on.x, -on.y), &mut self.texels[y as usize * SIDE + x as usize]);
            }
        }
    }

    /// Draws lines with a round pen: `place` takes them to texels, `pen` is half its width there.
    pub fn lines(&mut self, lines: &[Vec<Vec2>], place: Affine2, pen: f32, ink: impl Fn(&mut Texel, f32)) {
        let lines: Vec<Vec<Vec2>> =
            lines.iter().map(|line| line.iter().map(|p| place.transform_point2(*p)).collect()).collect();
        let all = || lines.iter().flatten();
        let least = all().copied().fold(Vec2::INFINITY, Vec2::min) - pen - 2.0;
        let most = all().copied().fold(Vec2::NEG_INFINITY, Vec2::max) + pen + 2.0;
        let side = SIDE as f32;
        for y in least.y.max(0.0) as usize..most.y.clamp(0.0, side) as usize {
            for x in least.x.max(0.0) as usize..most.x.clamp(0.0, side) as usize {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let mut far = f32::INFINITY;
                for line in &lines {
                    for two in line.windows(2) {
                        let way = two[1] - two[0];
                        let t = ((p - two[0]).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
                        far = far.min(p.distance_squared(two[0] + way * t));
                    }
                }
                let cover = (pen + 0.5 - far.sqrt()).clamp(0.0, 1.0);
                if cover > 0.0 {
                    ink(&mut self.texels[y * SIDE + x], cover);
                }
            }
        }
    }

    /// Words about `middle`, `high` tall, both from 0 to 1 of the sheet; `heavy` is the pen in parts of the height.
    pub fn words(&mut self, text: &str, middle: Vec2, high: f32, heavy: f32, turn: f32, ink: impl Fn(&mut Texel, f32)) {
        let (lines, wide) = letters::word(text, 0.20 + heavy);
        let side = SIDE as f32;
        let place = Affine2::from_scale_angle_translation(Vec2::new(high, -high) * side, turn, middle * side)
            * Affine2::from_translation(Vec2::new(-wide / 2.0, -0.5));
        self.lines(&lines, place, heavy * high * side / 2.0, ink);
    }

    /// Every size of both pictures, from the largest: the colour with the roughness, and the relief.
    pub fn finish(&self) -> [Vec<Vec<u8>>; 2] {
        let at = |x: usize, y: usize| self.texels[(y % SIDE) * SIDE + x % SIDE].high;
        let mut now: Vec<[f32; 8]> = each(SIDE * SIDE, |k| {
            let (x, y, t) = (k % SIDE, k / SIDE, self.texels[k]);
            let (left, right) = (at(x + SIDE - 1, y), at(x + 1, y));
            let (up, down) = (at(x, y + SIDE - 1), at(x, y + 1));
            let slope =
                Vec3::new((left - right) / (2.0 * self.grain.x), (up - down) / (2.0 * self.grain.y), 1.0).normalize();
            [t.colour.x, t.colour.y, t.colour.z, t.rough, slope.x, slope.y, t.open, t.metal]
        });
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let screen = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            byte(if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 })
        };
        let (mut colour, mut relief) = (Vec::new(), Vec::new());
        let mut side = SIDE;
        loop {
            colour.push(now.iter().flat_map(|t| [screen(t[0]), screen(t[1]), screen(t[2]), byte(t[3])]).collect());
            relief.push(
                now.iter()
                    .flat_map(|t| [byte(t[4] * 0.5 + 0.5), byte(t[5] * 0.5 + 0.5), byte(t[6]), byte(t[7])])
                    .collect(),
            );
            if side == 1 {
                return [colour, relief];
            }
            let half = side / 2;
            let before = now;
            now = each(half * half, |k| {
                let (x, y) = (k % half * 2, k / half * 2);
                let four =
                    [y * side + x, y * side + x + 1, (y + 1) * side + x, (y + 1) * side + x + 1].map(|k| before[k]);
                let mut out: [f32; 8] = std::array::from_fn(|c| four.iter().map(|t| t[c]).sum::<f32>() / 4.0);
                // Slopes that are lost in a smaller size make it rougher.
                let was = four.iter().map(|t| t[4] * t[4] + t[5] * t[5]).sum::<f32>() / 4.0;
                let lost = (was - out[4] * out[4] - out[5] * out[5]).max(0.0);
                out[3] = (out[3] * out[3] + lost * 0.5).sqrt().min(1.0);
                out
            });
            side = half;
        }
    }
}

/// How a wood looks: light and dark, how many rings to a metre, how open its pores are, and how much its rings show.
#[derive(Clone, Copy, Debug)]
pub struct Wood {
    pub light: Vec3,
    pub dark: Vec3,
    pub rings: f32,
    pub pores: f32,
    pub drawn: f32,
    pub seed: u32,
}

/// A leaf of veneer, 0.9 m along the grain by 0.45 m, cut through a trunk a little beside its middle: arches where the cut
/// is near the heart, straight lines beside them.
pub const LEAF: Vec2 = Vec2::new(0.90, 0.45);

pub fn wood(kind: Wood) -> Canvas {
    let seed = kind.seed;
    let none = (1 << 20, 1 << 20);
    Canvas::paint(LEAF, move |uv| {
        let p = uv * LEAF;
        let n = |x: f32, y: f32, s: u32| hills(Vec2::new(p.x * x + 31.0, p.y * y + 57.0), none, seed + s);
        // The trunk isn't straight, and neither are its rings.
        let across = p.y - 0.205 + 0.020 * n(2.1, 1.0, 1) + 0.0060 * n(6.0, 7.0, 2) + 0.0016 * n(15.0, 40.0, 3);
        let deep = 0.020 + 0.085 * p.x + 0.014 * n(2.6, 0.5, 4) + 0.004 * n(9.0, 3.0, 5);
        let out = (across * across + deep * deep).sqrt();
        let ring = out * kind.rings + 0.55 * n(1.2, 6.0, 6) + 0.10 * n(12.0, 60.0, 7);
        let (which, t) = (ring.floor(), ring.fract());
        let year = chance(which as i32, 3, seed + 8);
        // Light wood in spring, darker to the autumn, then a clear line.
        let late = smooth(0.15, 0.90, t) * (1.0 - smooth(0.93, 1.0, t)) * (0.45 + 0.75 * year);
        let fibre = n(9.0, 1300.0, 9) * 0.55 + n(26.0, 2600.0, 10) * 0.45;
        let streak = n(1.7, 95.0, 11) * 0.6 + n(3.4, 260.0, 12) * 0.4;
        let cloud = n(3.0, 5.0, 13);
        // Light that rolls across the grain, as in every well cut leaf.
        let figure = n(26.0, 7.0, 14) * smooth(-0.2, 0.6, n(3.0, 4.0, 15));
        let mut much = kind.drawn * late + 0.16 * streak + 0.12 * fibre + 0.10 * cloud;
        // Pores: short dark dashes along the grain, most of them in the spring wood.
        let mut pore = 0.0_f32;
        for (wide, long, s) in [(0.00100, 0.011, 20), (0.00072, 0.007, 21), (0.00060, 0.0045, 22)] {
            let row = (p.y / wide).floor();
            let shift = chance(row as i32, 0, seed + s) * 7.0;
            let along = p.x / long + shift;
            let cell = along.floor();
            let luck = chance(cell as i32, row as i32, seed + s + 5);
            if luck < kind.pores * (0.75 - 0.5 * t) {
                let (x, y) = (along - cell, p.y / wide - row);
                let size = 0.5 + 0.5 * chance(cell as i32, row as i32, seed + s + 9);
                let shape = smooth(0.0, 0.12, x)
                    * (1.0 - smooth(size - 0.15, size, x))
                    * (1.0 - smooth(0.12, 0.48, (y - 0.5).abs()));
                pore = pore.max(shape);
            }
        }
        much += 0.42 * pore;
        let warm = Vec3::new(1.0 + 0.05 * cloud, 1.0, 1.0 - 0.10 * cloud);
        let colour = kind.light.lerp(kind.dark, much.clamp(0.0, 1.15)) * warm * (1.0 + 0.11 * figure);
        Texel {
            colour: colour.max(Vec3::splat(0.004)),
            rough: (0.42 + 0.30 * pore + 0.12 * fibre - 0.10 * figure).clamp(0.0, 1.0),
            metal: 0.0,
            high: -0.000_045 * pore + 0.000_006 * fibre,
            open: 1.0 - 0.35 * pore,
        }
    })
}

/// How a speaker cloth is woven: its threads both ways, and what shines in it.
#[derive(Clone, Copy, Debug)]
pub struct Cloth {
    pub warp: [Vec3; 2],
    pub weft: [Vec3; 2],
    /// Every so many weft threads, one is spun with metal.
    pub shine: Option<(i32, Vec3)>,
    pub seed: u32,
}

/// The cloth is this wide, with this many threads each way.
pub const WOVEN: f32 = 0.0512;
const THREADS: i32 = 64;

pub fn cloth(kind: Cloth) -> Canvas {
    Canvas::paint(Vec2::splat(WOVEN), move |uv| {
        let wave = Vec2::new(
            0.10 * hills(uv * 24.0, (24, 24), kind.seed + 1),
            0.10 * hills(uv * 24.0 + 9.0, (24, 24), kind.seed + 2),
        );
        let p = uv * THREADS as f32 + wave;
        let (i, j) = (p.x.floor() as i32, p.y.floor() as i32);
        let (x, y) = (p.x - p.x.floor() - 0.5, p.y - p.y.floor() - 0.5);
        // Two over, two under, shifted by a pair: a coarse basket.
        let over = (i.div_euclid(2) + j.div_euclid(2)).rem_euclid(2) == 0;
        let near = |t: f32| (0.25 - (t * 0.96) * (t * 0.96)).max(0.0).sqrt() * 2.0;
        let dive = |t: f32, k: i32| {
            // How near the thread is to where it goes under.
            let t = t + k.rem_euclid(2) as f32 - 0.5;
            1.0 - 0.45 * t.abs().powi(3)
        };
        let (up, lie, thread, along) =
            if over { (near(x), dive(y, j), i, p.y) } else { (near(y), dive(x, i), j + 1000, p.x) };
        let tone = chance(thread.rem_euclid(1064), 0, kind.seed + 3);
        let slub = hills(Vec2::new(along * 0.5, thread as f32), (THREADS / 2, 2000), kind.seed + 4);
        // Fibres that turn around the thread.
        let twist = ((along * 2.0 + if over { x } else { y } * 1.4) * TAU).sin();
        let pick = usize::from(tone > 0.62);
        let mut colour = if over { kind.warp[pick] } else { kind.weft[pick] };
        let mut metal = 0.0;
        let mut rough = 0.85;
        if let Some((every, shine)) = kind.shine
            && !over
            && j.rem_euclid(every) == 0
        {
            colour = shine;
            metal = 1.0;
            rough = 0.30 + 0.12 * twist;
        }
        let high = up * lie;
        let shut = smooth(0.0, 0.75, high);
        Texel {
            colour: colour * (0.86 + 0.24 * tone + 0.10 * slub + 0.08 * twist) * (0.25 + 0.75 * shut),
            rough,
            metal,
            high: high * 0.000_30 + 0.000_012 * twist,
            open: 0.25 + 0.75 * shut,
        }
    })
}

/// What is smooth: only the marks of hands, dust and years, 0.25 m of it. Its colour is nearly white.
pub fn plain(seed: u32) -> Canvas {
    let mut canvas = Canvas::paint(Vec2::splat(0.25), move |uv| {
        let cloud = layers(uv, (5, 5), 4, seed);
        let fine = layers(uv, (170, 170), 2, seed + 10);
        let smear = layers(uv + Vec2::new(0.0, 0.03 * hills(uv * 4.0, (4, 4), seed + 21)), (6, 22), 3, seed + 20);
        Texel {
            colour: Vec3::splat(0.955 + 0.03 * cloud + 0.012 * fine),
            rough: (0.42 + 0.34 * cloud + 0.24 * smear.max(0.0) + 0.05 * fine).clamp(0.0, 1.0),
            metal: 0.0,
            high: 0.000_002_2 * fine + 0.000_03 * cloud,
            open: 1.0,
        }
    });
    // Hairlines, every way.
    for k in 0..90 {
        let c = |n: i32| chance(k, n, seed + 40);
        let from = Vec2::new(c(1), c(2)) * SIDE as f32;
        let way = Vec2::from_angle(c(3) * TAU) * (20.0 + 130.0 * c(4) * c(4));
        let bow = way.perp() * (c(5) - 0.5) * 0.25;
        let line = vec![from, from + way * 0.5 + bow, from + way];
        let much = 0.10 + 0.35 * c(6);
        canvas.lines(&[line], Affine2::IDENTITY, 0.35, |t, cover| t.rough = (t.rough + much * cover).min(1.0));
    }
    canvas
}

/// Metal brushed along u, 0.12 m of it.
pub fn brushed(seed: u32) -> Canvas {
    Canvas::paint(Vec2::splat(0.12), move |uv| {
        let line = |x: i32, y: i32, s: u32| hills(uv * Vec2::new(x as f32, y as f32), (x, y), seed + s);
        let hair = 0.5 * line(3, 512, 1) + 0.35 * line(7, 300, 2) + 0.25 * line(2, 120, 3);
        let cloud = layers(uv, (4, 4), 3, seed + 5);
        Texel {
            colour: Vec3::splat(0.93 + 0.06 * hair + 0.02 * cloud),
            rough: (0.5 + 0.30 * hair + 0.22 * cloud).clamp(0.0, 1.0),
            metal: 1.0,
            high: 0.000_006 * hair,
            open: 1.0,
        }
    })
}

/// Hardboard and pressed card, 0.2 m of it: brown fibres every way.
pub fn board(seed: u32) -> Canvas {
    let mut canvas = Canvas::paint(Vec2::splat(0.20), move |uv| {
        let fine = layers(uv, (220, 220), 2, seed);
        let cloud = layers(uv, (6, 6), 4, seed + 4);
        Texel {
            colour: Vec3::new(0.155, 0.090, 0.050) * (1.0 + 0.16 * fine + 0.20 * cloud),
            rough: (0.60 + 0.15 * fine + 0.15 * cloud).clamp(0.0, 1.0),
            metal: 0.0,
            high: 0.000_022 * fine,
            open: 1.0 - 0.10 * (-fine).max(0.0),
        }
    });
    for k in 0..2600 {
        let c = |n: i32| chance(k, n, seed + 9);
        let from = Vec2::new(c(1), c(2)) * SIDE as f32;
        let way = Vec2::from_angle(c(3) * TAU) * (6.0 + 22.0 * c(4));
        let line = vec![from, from + way * 0.5 + way.perp() * (c(5) - 0.5) * 0.7, from + way];
        let ink = if c(6) > 0.5 { 1.0 + 0.5 * c(7) } else { 1.0 - 0.45 * c(7) };
        canvas.lines(&[line], Affine2::IDENTITY, 0.4, |t, cover| t.colour *= 1.0 + (ink - 1.0) * cover);
    }
    canvas
}
