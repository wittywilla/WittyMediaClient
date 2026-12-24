//! What is around a set, for what is mirrored in it and for the soft light on it: seen once from where it stands, and then in
//! ever rougher forms.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, Vec4};

use super::rays::each;

/// From the clearest to the roughest.
pub const LEVELS: usize = 6;

pub struct Probe {
    pub size: (usize, usize),
    /// Half floats, equirectangular with -z in the middle.
    pub levels: Vec<Vec<[u16; 4]>>,
    /// The soft light from every side, as nine numbers for each colour.
    pub soft: [Vec4; 9],
    /// Where it was seen from, and the walls around: so that what is mirrored moves as it should when one walks past.
    pub at: Vec3,
    pub least: Vec3,
    pub most: Vec3,
}

fn half(x: f32) -> u16 {
    let bits = x.clamp(0.0, 1000.0).to_bits();
    let power = (bits >> 23) as i32 - 112;
    if power <= 0 { 0 } else { ((power as u32) << 10 | (bits & 0x007f_ffff) >> 13) as u16 }
}

fn way_of(x: f32, y: f32) -> Vec3 {
    let (turn, rise) = ((x - 0.5) * TAU, (0.5 - y) * PI);
    Vec3::new(turn.sin() * rise.cos(), rise.sin(), -turn.cos() * rise.cos())
}

struct Layer {
    size: (usize, usize),
    light: Vec<Vec3>,
}

impl Layer {
    fn at(&self, way: Vec3) -> Vec3 {
        let on = Vec2::new(0.5 + way.x.atan2(-way.z) / TAU, 0.5 - way.y.clamp(-1.0, 1.0).asin() / PI);
        let p = on * Vec2::new(self.size.0 as f32, self.size.1 as f32) - 0.5;
        let (low, f) = (p.floor(), p - p.floor());
        let one = |dx: i32, dy: i32| {
            let x = (low.x as i32 + dx).rem_euclid(self.size.0 as i32) as usize;
            let y = (low.y as i32 + dy).clamp(0, self.size.1 as i32 - 1) as usize;
            self.light[y * self.size.0 + x]
        };
        one(0, 0).lerp(one(1, 0), f.x).lerp(one(0, 1).lerp(one(1, 1), f.x), f.y)
    }
}

impl Probe {
    /// `light` is what comes from a direction.
    pub fn new(wide: usize, at: Vec3, walls: (Vec3, Vec3), light: impl Fn(Vec3) -> Vec3 + Sync) -> Self {
        let size = (wide, wide / 2);
        // Four looks to a texel, or thin bright things would be broken lines.
        let first = each(size.0 * size.1, |k| {
            let (x, y) = ((k % size.0) as f32, (k / size.0) as f32);
            let look = |dx: f32, dy: f32| light(way_of((x + dx) / size.0 as f32, (y + dy) / size.1 as f32));
            (look(0.25, 0.25) + look(0.75, 0.25) + look(0.25, 0.75) + look(0.75, 0.75)) / 4.0
        });
        let mut smaller = vec![Layer { size, light: first }];
        while smaller[smaller.len() - 1].size.1 > 2 {
            let last = &smaller[smaller.len() - 1];
            let size = (last.size.0 / 2, last.size.1 / 2);
            let light = (0..size.0 * size.1)
                .map(|k| {
                    let (x, y) = (k % size.0 * 2, k / size.0 * 2);
                    let one = |x: usize, y: usize| last.light[y * last.size.0 + x];
                    (one(x, y) + one(x + 1, y) + one(x, y + 1) + one(x + 1, y + 1)) / 4.0
                })
                .collect();
            smaller.push(Layer { size, light });
        }
        let mut soft = [Vec4::ZERO; 9];
        let coarse = &smaller[2.min(smaller.len() - 1)];
        for (k, light) in coarse.light.iter().enumerate() {
            let y = ((k / coarse.size.0) as f32 + 0.5) / coarse.size.1 as f32;
            let n = way_of(((k % coarse.size.0) as f32 + 0.5) / coarse.size.0 as f32, y);
            let area = (y * PI).sin() * PI * TAU / coarse.light.len() as f32;
            // Already with what turns light from a side into light on a surface.
            for (sum, much) in soft.iter_mut().zip(harmonics(n)) {
                *sum += (*light * much * area).extend(0.0);
            }
        }
        let levels = (0..LEVELS)
            .map(|level| {
                if level == 0 {
                    return smaller[0].light.iter().map(|c| [half(c.x), half(c.y), half(c.z), half(1.0)]).collect();
                }
                let rough = level as f32 / (LEVELS - 1) as f32;
                let size = (size.0 >> level, size.1 >> level);
                let much = rough * rough;
                const RAYS: usize = 96;
                each(size.0 * size.1, |k| {
                    let n = way_of(
                        ((k % size.0) as f32 + 0.5) / size.0 as f32,
                        ((k / size.0) as f32 + 0.5) / size.1 as f32,
                    );
                    let side = n.any_orthonormal_vector();
                    let other = n.cross(side);
                    let (mut sum, mut whole) = (Vec3::ZERO, 0.0);
                    for i in 0..RAYS {
                        let (a, b) = ((i as f32 + 0.5) / RAYS as f32, i as f32 * 2.399_963);
                        let up = ((1.0 - a) / (1.0 + (much * much - 1.0) * a)).sqrt();
                        let out = (1.0 - up * up).max(0.0).sqrt();
                        let h = side * (b.cos() * out) + other * (b.sin() * out) + n * up;
                        let way = h * (2.0 * up) - n;
                        let falls = way.dot(n);
                        if falls <= 0.0 {
                            continue;
                        }
                        let bottom = up * up * (much * much - 1.0) + 1.0;
                        let dense = much * much / (PI * bottom * bottom) / 4.0;
                        let wide = 1.0 / (RAYS as f32 * dense.max(1e-5));
                        let texel = 2.0 * TAU / smaller[0].light.len() as f32;
                        let which = (0.5 * (wide / texel).log2() + 1.0).clamp(0.0, (smaller.len() - 1) as f32);
                        sum += smaller[which.round() as usize].at(way) * falls;
                        whole += falls;
                    }
                    let c = sum / whole.max(1e-5);
                    [half(c.x), half(c.y), half(c.z), half(1.0)]
                })
            })
            .collect();
        Self { size, levels, soft, at, least: walls.0, most: walls.1 }
    }
}

fn harmonics(n: Vec3) -> [f32; 9] {
    let (a, b, c) = (1.0, 2.0 / 3.0, 0.25);
    [
        0.282_095 * 0.282_095 * a,
        0.488_603 * 0.488_603 * n.y * b,
        0.488_603 * 0.488_603 * n.z * b,
        0.488_603 * 0.488_603 * n.x * b,
        1.092_548 * 1.092_548 * n.x * n.y * c,
        1.092_548 * 1.092_548 * n.y * n.z * c,
        0.315_392 * 0.315_392 * (3.0 * n.z * n.z - 1.0) * c,
        1.092_548 * 1.092_548 * n.x * n.z * c,
        0.546_274 * 0.546_274 * (n.x * n.x - n.y * n.y) * c,
    ]
}
