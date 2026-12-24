//! What more than one set has: the plain skins, screws, rods, badges, cords and plugs.

use std::f32::consts::PI;

use glam::{Affine2, Affine3A, Vec2, Vec3};

use super::form::{Form, Lay, at, through, towards};
use super::skin::{Canvas, SIDE, Texel};
use super::{Skin, letters};

/// The sheets every set has. The first and second after the art are its own; the plain one is always the fourth.
pub const ART: u8 = 0;
pub const PLAIN: u8 = 3;
pub const BRUSHED: u8 = 4;

// The skins every set has, in the order of `skins`. Its own come after them.
pub const BRASS: u8 = 0;
pub const CHROME: u8 = 1;
pub const RUBBER: u8 = 2;
pub const STEEL: u8 = 3;
pub const DARK: u8 = 4;
pub const SPUN: u8 = 5;
pub const PRINT: u8 = 6;
pub const PAPER: u8 = 7;
pub const PHENOLIC: u8 = 8;
pub const VALVE: u8 = 9;
pub const FILAMENT: u8 = 10;
pub const OWN: u8 = 11;

pub fn skins(own: impl IntoIterator<Item = Skin>) -> Vec<Skin> {
    let new = Skin::new;
    let mut all = vec![
        Skin { metal: 1.0, worn: 0.5, ..new(PLAIN, [0.83, 0.60, 0.27], [0.13, 0.42]) },
        Skin { metal: 1.0, dust: 0.1, ..new(PLAIN, [0.72, 0.725, 0.73], [0.03, 0.20]) },
        Skin { dust: 0.6, ..new(PLAIN, [0.022, 0.021, 0.020], [0.55, 0.85]) },
        Skin { metal: 1.0, often: [8.0; 2], ..new(BRUSHED, [0.52, 0.50, 0.47], [0.25, 0.6]) },
        Skin { dust: 0.5, ..new(PLAIN, [0.012, 0.011, 0.010], [0.7, 0.95]) },
        Skin { metal: 1.0, often: [6.0; 2], spun: 0.8, relief: 0.4, ..new(BRUSHED, [0.86, 0.64, 0.31], [0.16, 0.42]) },
        Skin { often: [0.0; 2], coat: 0.6, coat_rough: 0.10, dust: 0.2, ..new(ART, [1.0; 3], [0.12, 0.9]) },
        Skin { often: [0.0; 2], dust: 0.3, ..new(ART, [1.0; 3], [0.5, 0.95]) },
        Skin { worn: 0.3, dust: 0.3, ..new(PLAIN, [0.075, 0.030, 0.014], [0.25, 0.5]) },
        Skin { coat: 1.0, coat_rough: 0.04, ..new(PLAIN, [0.05, 0.04, 0.035], [0.3, 0.6]) },
        Skin { glow: [2.6, 0.85, 0.20], ..new(PLAIN, [0.5, 0.2, 0.1], [0.5, 0.6]) },
    ];
    debug_assert!(all.len() == OWN as usize);
    all.extend(own);
    all
}

/// A screw with a slot, and its cup, on a surface that looks along +z.
pub fn screw(form: &mut Form, x: f32, y: f32, z: f32, size: f32, turn: f32) {
    form.at(at(x, y, z) * Affine3A::from_rotation_z(turn), |form| {
        form.skin(STEEL, Lay::Around);
        let s = size;
        form.turned(&[(1.45 * s, 0.0), (1.42 * s, 0.10 * s), (1.12 * s, 0.24 * s), (1.0 * s, 0.10 * s)], 20);
        form.turned(
            &[(1.0 * s, 0.10 * s), (0.96 * s, 0.26 * s), (0.74 * s, 0.42 * s), (0.40 * s, 0.50 * s), (0.0, 0.52 * s)],
            20,
        );
        form.skin(DARK, Lay::Grain(0));
        form.at(at(0.0, 0.0, 0.40 * s), |form| form.slab(Vec3::new(1.7 * s, 0.26 * s, 0.26 * s), 0.0002, 0.0001));
    });
}

/// One telescopic rod from its ball, along `way`; its pieces are parts `first` to `first + 3`.
pub fn rod(form: &mut Form, from: Vec3, way: Vec3, first: u8) {
    form.at(towards(from, way), |form| {
        form.part(first, |form| {
            form.skin(CHROME, Lay::Around);
            let ball: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let angle = PI * (k as f32 / 10.0 - 0.5);
                    (0.0085 * angle.cos(), 0.0085 * angle.sin())
                })
                .collect();
            form.turned(&ball, 28);
            form.turned(&[(0.0050, 0.0060), (0.0050, 0.0180), (0.0045, 0.0190), (0.0034, 0.0194)], 20);
        });
        let mut base = 0.012;
        for (k, (r, long)) in
            [(0.0033, 0.175), (0.0026, 0.150), (0.0019, 0.140), (0.0012, 0.130)].into_iter().enumerate()
        {
            form.part(first + k as u8, |form| {
                form.skin(CHROME, Lay::Across);
                // Each end is rolled in over the next.
                form.turned(
                    &[
                        (r, base),
                        (r, base + long * 0.5),
                        (r, base + long - 0.004),
                        (r * 0.985, base + long - 0.0034),
                        (r * 1.0, base + long - 0.0028),
                        (r, base + long - 0.0006),
                        (r * 0.80, base + long),
                    ],
                    18,
                );
                if k == 3 {
                    let tip: Vec<(f32, f32)> = (0..=8)
                        .map(|k| {
                            let angle = PI * (k as f32 / 8.0 - 0.5);
                            (0.0036 * angle.cos(), base + long + 0.002 + 0.0036 * angle.sin())
                        })
                        .collect();
                    form.turned(&tip, 18);
                }
            });
            base += long;
        }
    });
}

/// Raised letters on what looks along +z: `high` tall about `middle`, their lines `pen` wide and `deep` thick, each with its
/// edges broken.
pub fn badge(form: &mut Form, text: &str, middle: Vec3, high: f32, pen: f32, deep: f32, slant: f32) {
    let (lines, wide) = letters::word(text, 0.16 + pen / high);
    let place = |p: Vec2| Vec3::new((p.x - wide / 2.0 + slant * (p.y - 0.5)) * high, (p.y - 0.5) * high, 0.0);
    let (w, h, e) = (pen / 2.0, deep, (pen * 0.16).min(deep * 0.4));
    let section: Vec<Vec2> =
        [(-w, 0.0), (w, 0.0), (w, h - e), (w - e, h), (e - w, h), (-w, h - e)].map(Vec2::from).to_vec();
    form.at(at(middle.x, middle.y, middle.z), |form| {
        for line in lines {
            let mut path: Vec<Vec3> = line.into_iter().map(place).collect();
            path.dedup_by(|a, b| a.distance(*b) < high * 0.004);
            if path.len() < 2 {
                path.push(path[0] + Vec3::Y * high * 0.01);
            }
            // The pen's ends are square, half a pen further out.
            let last = path.len() - 1;
            let (one, two) =
                ((path[0] - path[1]).normalize_or_zero(), (path[last] - path[last - 1]).normalize_or_zero());
            path[0] += one * w * 0.55;
            path[last] += two * w * 0.55;
            form.ribbon(&path, &section);
        }
    });
}

/// A plug with two flat pins, its cord coming in from -z.
pub fn plug(form: &mut Form, from: Vec3, way: Vec3, skin: u8) {
    form.at(towards(from, way), |form| {
        form.skin(skin, Lay::Around);
        form.turned(
            &[
                (0.0045, 0.0),
                (0.0062, 0.0010),
                (0.0070, 0.0050),
                (0.0074, 0.0100),
                (0.0092, 0.0150),
                (0.0098, 0.0200),
                (0.0098, 0.0290),
                (0.0092, 0.0302),
                (0.0, 0.0302),
            ],
            32,
        );
        form.skin(BRASS, Lay::Grain(2));
        for x in [-0.0050, 0.0050] {
            form.at(at(x, 0.0, 0.0390), |form| form.slab(Vec3::new(0.0015, 0.0062, 0.0180), 0.0006, 0.0003));
        }
    });
}

/// A cord through these places.
pub fn cord(form: &mut Form, points: &[Vec3], thick: f32, skin: u8) {
    let path = through(points, form.steps(9, 4));
    form.skin(skin, Lay::Around);
    form.bar(&path, thick, 12);
}

/// Ink of one colour, for [`Canvas::words`].
pub fn ink(to: Vec3, metal: f32, high: f32) -> impl Fn(&mut Texel, f32) + Copy {
    move |t: &mut Texel, cover: f32| {
        t.colour = t.colour.lerp(to, cover);
        t.metal += (metal - t.metal) * cover;
        t.high += high * cover;
    }
}

/// A ring of marks and numbers on the art sheet: where on it something `r` out (1 at its edge) at an angle is.
pub fn on_ring((corner, size): (Vec2, Vec2), r: f32, angle: f32) -> Vec2 {
    corner + size / 2.0 + Vec2::new(angle.sin(), -angle.cos()) * r * size / 2.0
}

/// A line from `from` to `to` out on such a ring.
pub fn tick(
    sheet: &mut Canvas,
    ring: (Vec2, Vec2),
    angle: f32,
    (from, to): (f32, f32),
    pen: f32,
    ink: impl Fn(&mut Texel, f32),
) {
    let line = vec![on_ring(ring, from, angle) * SIDE as f32, on_ring(ring, to, angle) * SIDE as f32];
    sheet.lines(&[line], Affine2::IDENTITY, pen, ink);
}
