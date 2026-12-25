//! What the consoles are made with: their materials, the table and rack they stand on, plates with names, and a few shapes
//! the television sets didn't need.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Affine2, Affine3A, Vec2, Vec3};

use super::{CONSOLE_X, RACK_X, TOP};
use crate::sets::Skin;
use crate::sets::form::{Corner, Form, Lay, at, rounded};
use crate::sets::letters;
use crate::sets::skin::{self, Canvas, SIDE, Texel, Wood};

// The sheets: the plates with names, a wood, brushed metal, and the plain one.
pub const ART: u8 = 0;
pub const GRAIN: u8 = 1;
pub const BRUSHED: u8 = 2;
pub const PLAIN: u8 = 3;

// The skins every console has.
pub const PRINT: u8 = 0;
pub const BODY: u8 = 1;
pub const SECOND: u8 = 2;
pub const ACCENT: u8 = 3;
pub const CHROME: u8 = 4;
pub const DARK: u8 = 5;
pub const RUBBER: u8 = 6;
pub const WOOD: u8 = 7;
pub const LAMP: u8 = 8;
pub const GLOW: u8 = 9;
pub const SMOKE: u8 = 10;
pub const METAL: u8 = 11;
pub const TABLE: u8 = 12;
pub const EXTRA: u8 = 13;

/// A console's colours, as light (not as a screen's numbers).
pub struct Colours {
    pub body: [f32; 3],
    pub second: [f32; 3],
    pub accent: [f32; 3],
    pub extra: [f32; 3],
    /// What its lamp gives off.
    pub lamp: [f32; 3],
    /// How glossy its body is: 0 is matt.
    pub gloss: f32,
    pub table: [f32; 3],
}

pub fn skins(colours: &Colours) -> Vec<Skin> {
    let plain = |tint, rough| Skin { dust: 0.15, ..Skin::new(PLAIN, tint, rough) };
    let gloss = colours.gloss;
    let body = |tint| Skin { coat: gloss, coat_rough: 0.16, worn: 0.2, relief: 2.0, ..plain(tint, [0.3, 0.6]) };
    vec![
        Skin { often: [0.0; 2], coat: 0.5, coat_rough: 0.12, ..Skin::new(ART, [1.0; 3], [0.25, 0.8]) },
        body(colours.body),
        body(colours.second),
        body(colours.accent),
        Skin { metal: 1.0, ..plain([0.72, 0.725, 0.73], [0.04, 0.24]) },
        plain([0.010, 0.010, 0.011], [0.55, 0.85]),
        plain([0.020, 0.019, 0.019], [0.7, 0.95]),
        Skin {
            often: [1.0 / skin::LEAF.x, 1.0 / skin::LEAF.y],
            coat: 0.4,
            coat_rough: 0.22,
            matched: 1.0,
            ..Skin::new(GRAIN, [1.0; 3], [0.35, 0.7])
        },
        // The lamp while it is dark, and while it burns.
        Skin { coat: 1.0, coat_rough: 0.04, ..plain(colours.lamp.map(|c| c * 0.04), [0.2, 0.4]) },
        Skin { glow: colours.lamp.map(|c| c * 3.0), ..plain(colours.lamp, [0.3, 0.5]) },
        Skin { clear: 0.72, coat: 1.0, coat_rough: 0.02, ..plain([0.03, 0.05, 0.07], [0.02, 0.08]) },
        Skin { metal: 1.0, often: [7.0; 2], ..Skin::new(BRUSHED, [0.62, 0.61, 0.60], [0.2, 0.46]) },
        Skin { dust: 0.2, coat: 0.3, coat_rough: 0.3, ..plain(colours.table, [0.4, 0.65]) },
        body(colours.extra),
    ]
}

/// The four sheets. `plates`: up to eight names, each on a plate eight times as long as high.
pub fn canvases(plates: &[(&str, Vec3, Vec3)], wood: Wood) -> Vec<Canvas> {
    vec![art(plates), skin::wood(wood), skin::brushed(5), skin::plain(3)]
}

pub const OAK: Wood = Wood {
    light: Vec3::new(0.40, 0.25, 0.130),
    dark: Vec3::new(0.19, 0.100, 0.046),
    rings: 130.0,
    pores: 0.45,
    drawn: 0.55,
    seed: 11,
};

pub const WALNUT: Wood = Wood {
    light: Vec3::new(0.200, 0.095, 0.042),
    dark: Vec3::new(0.050, 0.022, 0.011),
    rings: 100.0,
    pores: 0.55,
    drawn: 0.75,
    seed: 23,
};

fn art(plates: &[(&str, Vec3, Vec3)]) -> Canvas {
    let mut sheet = Canvas::paint(Vec2::splat(0.3), |_| Texel { rough: 0.45, ..Texel::default() });
    for (k, (text, ground, ink)) in plates.iter().enumerate().take(8) {
        let (ground, ink) = (*ground, *ink);
        sheet.over(Vec2::new(0.0, k as f32 / 8.0), Vec2::new(1.0, 0.125), |_, t| t.colour = ground);
        let (_, wide) = letters::word(text, 0.36);
        let high = (0.125_f32 * 0.56).min(0.90 / wide.max(1.0));
        let middle = Vec2::new(0.5, (k as f32 + 0.5) / 8.0);
        sheet.words(text, middle, high, 0.16, 0.0, move |t, cover| t.colour = t.colour.lerp(ink, cover));
    }
    sheet
}

/// A flat picture that looks along +z, about the middle of where it is put: `half` its size, from the art sheet.
pub fn sticker(form: &mut Form, corner: Vec2, size: Vec2, half: Vec2) {
    form.skin(PRINT, Lay::Art { corner, size, from: -half, to: half });
    let put = |x: f32, y: f32| Corner { at: Vec3::new(x * half.x, y * half.y, 0.0), uv: Vec2::ZERO };
    form.four([put(-1.0, -1.0), put(1.0, -1.0), put(1.0, 1.0), put(-1.0, 1.0)]);
}

/// The `row`th name plate, `long` wide.
pub fn plate(form: &mut Form, row: u8, place: Affine3A, long: f32) {
    form.at(place, |form| {
        sticker(form, Vec2::new(0.0, f32::from(row) / 8.0), Vec2::new(1.0, 0.125), Vec2::new(long / 2.0, long / 16.0));
    });
}

/// Turned so that what looked along +z looks up.
pub fn up() -> Affine3A {
    Affine3A::from_rotation_x(-FRAC_PI_2)
}

/// A box about `middle`, `size` wide, high and deep, its corners as seen from above rounded by `corner`.
pub fn block(form: &mut Form, middle: Vec3, size: Vec3, corner: f32, edge: f32) {
    form.at(Affine3A::from_translation(middle) * up(), |form| {
        form.slab_cut(Vec3::new(size.x, size.z, size.y), corner, edge, 0.03);
    });
}

/// Turned about the upright: `line` is (how far out, how high).
pub fn column(form: &mut Form, middle: Vec3, line: &[(f32, f32)], around: u32) {
    form.at(Affine3A::from_translation(middle) * up(), |form| form.turned(line, around));
}

/// A round button whose top is `radius` wide, standing `high` out along +z of where it is put.
pub fn button(form: &mut Form, radius: f32, high: f32) {
    let e = (radius * 0.22).min(high * 0.4);
    form.turned(
        &[(radius * 1.02, 0.0), (radius, high - e), (radius - e, high), (radius * 0.5, high + e * 0.3), (0.0, high)],
        40,
    );
}

/// An outline drawn in by so much, its corners kept.
pub fn inset(outline: &[Vec2], by: f32) -> Vec<Vec2> {
    let count = outline.len();
    (0..count)
        .map(|k| {
            let (before, here, after) = (outline[(k + count - 1) % count], outline[k], outline[(k + 1) % count]);
            let one = (here - before).normalize_or_zero().perp();
            let two = (after - here).normalize_or_zero().perp();
            let out = (one + two) / (1.0 + one.dot(two)).max(0.4);
            here + out * by
        })
        .collect()
}

/// An outline (against the clock, seen from +z) made `deep` thick about z = 0, its edges broken. It may be notched.
pub fn extrude(form: &mut Form, outline: &[Vec2], deep: f32, edge: f32) {
    let half = deep / 2.0;
    let ring = |by: f32, z: f32| inset(outline, by).into_iter().map(|p| p.extend(z)).collect::<Vec<_>>();
    let mut rings = vec![ring(edge, -half), ring(edge * 0.3, -half + edge * 0.3), ring(0.0, -half + edge)];
    rings.extend([ring(0.0, half - edge), ring(edge * 0.3, half - edge * 0.3), ring(edge, half)]);
    form.loft(&rings);
    let threes = ears(&inset(outline, edge));
    let points = inset(outline, edge);
    for [a, b, c] in threes {
        let put = |k: usize, z: f32| Corner { at: points[k].extend(z), uv: Vec2::ZERO };
        form.four([put(a, half), put(b, half), put(c, half), put(c, half)]);
        form.four([put(a, -half), put(c, -half), put(b, -half), put(b, -half)]);
    }
}

/// The triangles of an outline that goes against the clock and doesn't cross itself: ear by ear.
pub fn ears(points: &[Vec2]) -> Vec<[usize; 3]> {
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&k| {
            let [a, b, c] = [left[(k + count - 1) % count], left[k], left[(k + 1) % count]];
            let (p, q, r) = (points[a], points[b], points[c]);
            turn(p, q, r) > 1e-12
                && !left.iter().any(|&other| {
                    let x = points[other];
                    other != a
                        && other != b
                        && other != c
                        && turn(p, q, x) > 0.0
                        && turn(q, r, x) > 0.0
                        && turn(r, p, x) > 0.0
                })
        });
        // A corner that is no corner is dropped, so that it always ends.
        let k = ear.unwrap_or(0);
        if ear.is_some() {
            out.push([left[(k + count - 1) % count], left[k], left[(k + 1) % count]]);
        }
        left.remove(k);
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

/// A rounded rectangle as an outline for [`extrude`].
pub fn outline(half: Vec2, corner: f32) -> Vec<Vec2> {
    rounded(half, corner, 6, [1, 1], 0.0).into_iter().map(|p| p.truncate()).collect()
}

/// A screw head on what looks along +z.
pub fn screw(form: &mut Form, x: f32, y: f32, z: f32, size: f32) {
    form.at(at(x, y, z), |form| {
        form.skin(METAL, Lay::Around);
        form.turned(&[(size, 0.0), (size * 0.9, size * 0.3), (size * 0.55, size * 0.45), (0.0, size * 0.5)], 16);
        form.skin(DARK, Lay::Grain(0));
        form.at(at(0.0, 0.0, size * 0.45), |form| {
            form.slab(Vec3::new(size * 1.3, size * 0.22, size * 0.2), 0.0001, 0.0001)
        });
    });
}

/// A lamp that looks along +z of where it is put: dark glass, and in it the light that [`super::Model::moved`] brings out.
pub fn lamp(form: &mut Form, place: Affine3A, radius: f32) {
    form.at(place, |form| {
        form.skin(CHROME, Lay::Around);
        form.turned(
            &[(radius * 1.5, 0.0), (radius * 1.45, 0.0012), (radius * 1.1, 0.0016), (radius * 1.05, 0.0006)],
            32,
        );
        let dome = |r: f32, high: f32| {
            let line: Vec<(f32, f32)> = (0..=6)
                .map(|k| {
                    let a = FRAC_PI_2 * k as f32 / 6.0;
                    (r * a.cos(), 0.0006 + high * a.sin())
                })
                .collect();
            line
        };
        form.skin(LAMP, Lay::Around);
        form.turned(&dome(radius, radius * 0.6), 28);
        form.part(super::LIT, |form| {
            form.skin(GLOW, Lay::Around);
            form.turned(&dome(radius * 1.02, radius * 0.63), 28);
        });
    });
}

/// Where the `row`th step of the rack holds a game: the foot of it, from the front back.
pub fn step(row: usize) -> Vec3 {
    let k = row as f32;
    Vec3::new(RACK_X, TOP + 0.014 + k * 0.042, 0.085 - k * 0.085)
}

/// The table everything stands on, and on its right the rack for the games.
pub fn table(form: &mut Form, top: u8, legs: u8) {
    let (wide, deep) = (0.86, 0.42);
    form.skin(top, Lay::Grain(0));
    block(form, Vec3::new(0.0, TOP - 0.016, 0.0), Vec3::new(wide, 0.032, deep), 0.035, 0.008);
    // A lower shelf, and four legs that lean out a little.
    form.skin(top, Lay::Grain(0));
    block(form, Vec3::new(0.0, 0.17, 0.0), Vec3::new(wide - 0.12, 0.018, deep - 0.09), 0.02, 0.004);
    form.skin(legs, Lay::Around);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let head = Vec3::new(x * (wide / 2.0 - 0.055), TOP - 0.03, z * (deep / 2.0 - 0.050));
        let foot = head + Vec3::new(x * 0.022, -(TOP - 0.03) + 0.012, z * 0.022);
        form.bar(&[foot, foot.lerp(head, 0.5), head], 0.014, 20);
    }
    // The rack: three steps, each with a lip that keeps what stands on it.
    for row in 0..3 {
        let at = step(row);
        let high = at.y - TOP - 0.004;
        form.skin(DARK, Lay::Grain(0));
        block(form, Vec3::new(at.x, TOP + high / 2.0, at.z - 0.012), Vec3::new(0.285, high, 0.062), 0.006, 0.002);
        form.skin(CHROME, Lay::Around);
        let y = at.y + 0.004;
        form.bar(&[Vec3::new(at.x - 0.135, y, at.z + 0.022), Vec3::new(at.x + 0.135, y, at.z + 0.022)], 0.0032, 10);
    }
}

/// A round plan of `around` points, for lofts about the upright.
pub fn ring_up(middle: Vec3, half: Vec2, around: usize) -> Vec<Vec3> {
    (0..around)
        .map(|k| {
            let a = TAU * k as f32 / around as f32;
            middle + Vec3::new(a.cos() * half.x, 0.0, -a.sin() * half.y)
        })
        .collect()
}

/// A console's cord, from its back down to the floor.
pub fn cord(form: &mut Form, y: f32, z: f32) {
    let x = CONSOLE_X - 0.05;
    let points = [
        Vec3::new(x, TOP + y, z),
        Vec3::new(x, TOP + y * 0.5, z - 0.04),
        Vec3::new(x - 0.02, TOP - 0.02, -0.235),
        Vec3::new(x - 0.05, 0.20, -0.240),
        Vec3::new(x - 0.09, 0.008, -0.265),
        Vec3::new(x - 0.20, 0.005, -0.260),
        Vec3::new(x - 0.30, 0.005, -0.300),
    ];
    let path = crate::sets::form::through(&points, form.steps(9, 3));
    form.skin(RUBBER, Lay::Around);
    form.bar(&path, 0.0042, 10);
}

/// Lines drawn on a sheet between two places given from 0 to 1.
pub fn stroke(sheet: &mut Canvas, points: &[Vec2], pen: f32, ink: Vec3) {
    let line = points.iter().map(|p| *p * SIDE as f32).collect();
    sheet.lines(&[line], Affine2::IDENTITY, pen, move |t, cover| t.colour = t.colour.lerp(ink, cover));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notched_outline_is_filled_and_no_more() {
        // An L: three quarters of a square.
        let l = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)].map(Vec2::from);
        let area: f32 = ears(&l).iter().map(|&[a, b, c]| (l[b] - l[a]).perp_dot(l[c] - l[a]) / 2.0).sum();
        assert!((area - 3.0).abs() < 1e-5);
    }
}
