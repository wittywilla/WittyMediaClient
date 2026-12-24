//! What is carried about: our own plain controller, and a hand that follows the 26 joints. Both are cut out of soft
//! shapes, so that they have no seams.

use std::f32::consts::PI;

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Mat3, Mat4, Quat, Vec2, Vec3};

use crate::rooms::{Mesh, Paint, smooth};

/// How far outside a round bar between two points a place is.
fn bar(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (p - a - along * t).length() - (ra + (rb - ra) * t)
}

/// Both shapes, melted together over about `soft` metres.
fn melt(a: f32, b: f32, soft: f32) -> f32 {
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - h * h * soft * 0.25
}

/// The surface where `far` is 0, cut into cells of `cell` metres between two corners.
fn carve(mesh: &mut Mesh, least: Vec3, most: Vec3, cell: f32, paint: Paint, far: impl Fn(Vec3) -> f32) {
    let count = ((most - least) / cell).ceil().as_uvec3() + 1;
    let index = |x: u32, y: u32, z: u32| (x + count.x * (y + count.y * z)) as usize;
    let place = |x: u32, y: u32, z: u32| least + Vec3::new(x as f32, y as f32, z as f32) * cell;
    let mut field = vec![0.0; (count.x * count.y * count.z) as usize];
    for z in 0..count.z {
        for y in 0..count.y {
            for x in 0..count.x {
                field[index(x, y, z)] = far(place(x, y, z));
            }
        }
    }
    let mut points = vec![u32::MAX; field.len()];
    for z in 0..count.z - 1 {
        for y in 0..count.y - 1 {
            for x in 0..count.x - 1 {
                let corner = |k: u32| (x + (k & 1), y + (k >> 1 & 1), z + (k >> 2));
                let value = |k: u32| {
                    let (x, y, z) = corner(k);
                    field[index(x, y, z)]
                };
                let (mut sum, mut met) = (Vec3::ZERO, 0.0);
                for a in 0..8_u32 {
                    for bit in [1, 2, 4] {
                        let b = a | bit;
                        if a & bit != 0 || (value(a) < 0.0) == (value(b) < 0.0) {
                            continue;
                        }
                        let t = value(a) / (value(a) - value(b));
                        let (ca, cb) = (corner(a), corner(b));
                        sum += place(ca.0, ca.1, ca.2).lerp(place(cb.0, cb.1, cb.2), t);
                        met += 1.0;
                    }
                }
                if met == 0.0 {
                    continue;
                }
                let mut at = sum / met;
                let slope = |p: Vec3| {
                    let e = cell * 0.25;
                    Vec3::from_array([Vec3::X, Vec3::Y, Vec3::Z].map(|way| far(p + way * e) - far(p - way * e)))
                        .normalize_or(Vec3::Y)
                };
                // Onto the surface itself: the middle of the cuts is a little off it.
                for _ in 0..2 {
                    at -= slope(at) * far(at).clamp(-cell, cell);
                }
                points[index(x, y, z)] = mesh.points.len() as u32;
                mesh.points.push(crate::rooms::Point { at, normal: slope(at), uv: Vec2::new(at.x, at.z), paint });
            }
        }
    }
    for z in 1..count.z - 1 {
        for y in 1..count.y - 1 {
            for x in 1..count.x - 1 {
                let here = field[index(x, y, z)] < 0.0;
                let mut side = |other: bool, four: [usize; 4]| {
                    if here == other {
                        return;
                    }
                    let [a, b, c, d] = four.map(|k| points[k]);
                    if here {
                        mesh.corners.extend([a, b, c, a, c, d]);
                    } else {
                        mesh.corners.extend([a, c, b, a, d, c]);
                    }
                };
                side(
                    field[index(x + 1, y, z)] < 0.0,
                    [index(x, y - 1, z - 1), index(x, y, z - 1), index(x, y, z), index(x, y - 1, z)],
                );
                side(
                    field[index(x, y + 1, z)] < 0.0,
                    [index(x - 1, y, z - 1), index(x - 1, y, z), index(x, y, z), index(x, y, z - 1)],
                );
                side(
                    field[index(x, y, z + 1)] < 0.0,
                    [index(x - 1, y - 1, z), index(x, y - 1, z), index(x, y, z), index(x - 1, y, z)],
                );
            }
        }
    }
}

const SHELL: Paint = Paint::new(0.62, 0.64, 0.68).gloss(0.25);
const SOFT: Paint = Paint::new(0.115, 0.125, 0.150).cloth(0.25);
const LIGHT: Paint = Paint::new(0.36, 0.62, 1.0).always(0.85);

/// How far the ray leans from the grip's own axis.
const LEAN: f32 = 0.62;

/// The controller for the right hand, about its grip: the handle along z, the head at -z. The left is its mirror image.
pub fn controller() -> Mesh {
    let mut mesh = Mesh::default();
    let turn = Quat::from_rotation_x(-LEAN);
    let (ahead, up) = (turn * Vec3::NEG_Z, turn * Vec3::Y);
    let head = Vec3::new(0.0, 0.004, -0.046);
    let disc = |p: Vec3, r: f32, thick: f32, round: f32| {
        let p = p - head;
        let high = p.dot(up);
        let out = (p - up * high).length();
        let q = Vec2::new(out - r + round, high.abs() - thick + round);
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - round
    };
    let body = |p: Vec3| {
        // The handle is a little flat, as what a hand closes on is.
        let q = Vec3::new(p.x * 1.10, p.y, p.z);
        let handle = bar(q, Vec3::new(0.0, -0.004, 0.066), Vec3::new(0.0, 0.0, -0.022), 0.0135, 0.0165);
        melt(handle, disc(p, 0.0275, 0.0125, 0.0115), 0.026)
    };
    carve(&mut mesh, Vec3::new(-0.036, -0.045, -0.085), Vec3::new(0.036, 0.040, 0.088), 0.0034, SHELL, body);
    let finger = |p: Vec3| {
        let from = head + ahead * 0.0215 - up * 0.012;
        let trigger = bar(p, from - Vec3::X * 0.006, from + Vec3::X * 0.006, 0.0098, 0.0098);
        melt(trigger, bar(p, from, from - up * 0.013 - ahead * 0.002, 0.0085, 0.0065), 0.008)
    };
    let middle = head + ahead * 0.0215 - up * 0.018;
    carve(&mut mesh, middle - Vec3::splat(0.027), middle + Vec3::splat(0.027), 0.0027, SOFT, finger);
    let squeeze =
        |p: Vec3| bar(p, Vec3::new(-0.0075, -0.0075, -0.004), Vec3::new(-0.0068, -0.0085, 0.022), 0.0092, 0.0085);
    carve(&mut mesh, Vec3::new(-0.022, -0.022, -0.018), Vec3::new(0.008, 0.007, 0.036), 0.0027, SOFT, squeeze);

    // On its face: a stick, two buttons and a thin ring of light.
    let face = Affine3A::from_rotation_translation(turn, head + up * 0.0121);
    let on = |x: f32, z: f32| face * Affine3A::from_translation(Vec3::new(x, 0.0, z));
    let button = |r: f32, high: f32| {
        let mut line = vec![(r, -0.002), (r, high * 0.4)];
        line.extend(
            (1..=4)
                .map(|k| k as f32 / 4.0 * PI / 2.0)
                .map(|a| (r * (0.75 + 0.25 * a.cos()), high * (0.4 + 0.6 * a.sin()))),
        );
        line.push((0.0, high * 1.05));
        line
    };
    mesh.turned(&[(0.0045, -0.001), (0.004, 0.006)], 14, on(-0.008, -0.006), SOFT);
    mesh.turned(
        &[(0.004, 0.0055), (0.0078, 0.0070), (0.0084, 0.0085), (0.0078, 0.0100), (0.005, 0.0096), (0.0, 0.0090)],
        22,
        on(-0.008, -0.006),
        SOFT,
    );
    mesh.turned(&button(0.0052, 0.0026), 20, on(0.0105, -0.0035), SOFT);
    mesh.turned(&button(0.0052, 0.0026), 20, on(0.0085, 0.0100), SOFT);
    let ring: Vec<(f32, f32)> =
        (0..=6).map(|k| k as f32 / 6.0 * PI).map(|a| (0.0262 + 0.0011 * a.cos(), -0.0030 + 0.0011 * a.sin())).collect();
    mesh.turned(&ring, 44, on(0.0, 0.0), LIGHT);
    mesh
}

/// Bones of a hand, as the joints they run between: the thumb, then four to each finger, then the wrist.
const BONES: [(usize, usize); 20] = [
    (2, 3),
    (3, 4),
    (4, 5),
    (6, 7),
    (7, 8),
    (8, 9),
    (9, 10),
    (11, 12),
    (12, 13),
    (13, 14),
    (14, 15),
    (16, 17),
    (17, 18),
    (18, 19),
    (19, 20),
    (21, 22),
    (22, 23),
    (23, 24),
    (24, 25),
    (1, 11),
];
/// Where each finger's bones begin in that list.
const FINGERS: [std::ops::Range<usize>; 5] = [0..3, 3..7, 7..11, 11..15, 15..19];

/// An open hand, for the shape: x across, -z along the fingers.
pub const OPEN: [(Vec3, f32); 26] = {
    const fn j(x: f32, y: f32, z: f32, r: f32) -> (Vec3, f32) {
        (Vec3::new(x, y, z), r)
    }
    [
        j(0.0, 0.0, -0.050, 0.020),
        j(0.002, 0.0, 0.0, 0.0235),
        j(-0.019, -0.006, -0.022, 0.0175),
        j(-0.046, -0.010, -0.052, 0.0150),
        j(-0.064, -0.011, -0.078, 0.0125),
        j(-0.077, -0.011, -0.099, 0.0098),
        j(-0.015, 0.0, -0.030, 0.0165),
        j(-0.025, 0.0, -0.092, 0.0128),
        j(-0.030, 0.0, -0.131, 0.0102),
        j(-0.033, 0.0, -0.155, 0.0090),
        j(-0.035, 0.0, -0.172, 0.0079),
        j(-0.002, 0.001, -0.030, 0.0165),
        j(-0.002, 0.002, -0.096, 0.0128),
        j(-0.002, 0.002, -0.140, 0.0104),
        j(-0.002, 0.002, -0.167, 0.0092),
        j(-0.002, 0.002, -0.186, 0.0081),
        j(0.010, 0.0, -0.029, 0.0160),
        j(0.019, 0.0, -0.090, 0.0121),
        j(0.024, 0.0, -0.130, 0.0099),
        j(0.027, 0.0, -0.156, 0.0088),
        j(0.029, 0.0, -0.174, 0.0077),
        j(0.020, -0.002, -0.026, 0.0150),
        j(0.038, -0.003, -0.080, 0.0108),
        j(0.047, -0.003, -0.111, 0.0089),
        j(0.052, -0.003, -0.130, 0.0080),
        j(0.056, -0.003, -0.146, 0.0070),
    ]
};

/// A point of the hand: it follows up to four bones.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Skin {
    pub at: [f32; 3],
    pub normal: [i8; 4],
    pub bones: [u8; 4],
    pub shares: [u8; 4],
}

pub fn hand() -> (Vec<Skin>, Vec<u32>) {
    let bone = |p: Vec3, k: usize| {
        let ((a, ra), (b, rb)) = (OPEN[BONES[k].0], OPEN[BONES[k].1]);
        bar(p, a, b, ra, rb)
    };
    let shape = |p: Vec3| {
        let palm = [3, 7, 11, 15, 19].into_iter().map(|k| bone(p, k)).reduce(|a, b| melt(a, b, 0.016)).unwrap_or(1.0);
        // Flatter than it is wide.
        let palm = palm + 0.004 * smooth(0.006, 0.018, p.y.abs());
        // Each finger melts into the palm, but never into the next one.
        FINGERS
            .into_iter()
            .enumerate()
            .map(|(finger, bones)| {
                let first = if finger == 0 { 0 } else { bones.start + 1 };
                let one = (first..bones.end).map(|k| bone(p, k)).reduce(|a, b| melt(a, b, 0.004)).unwrap_or(1.0);
                melt(palm, one, if finger == 0 { 0.022 } else { 0.010 })
            })
            .fold(f32::INFINITY, f32::min)
    };
    let mut mesh = Mesh::default();
    let grey = Paint::new(0.5, 0.5, 0.5);
    carve(&mut mesh, Vec3::new(-0.100, -0.036, -0.205), Vec3::new(0.076, 0.036, 0.034), 0.0040, grey, shape);
    let skins = mesh.points.iter().map(|p| {
        let near = (0..BONES.len()).min_by(|&a, &b| bone(p.at, a).total_cmp(&bone(p.at, b))).unwrap_or(0);
        let finger = FINGERS.iter().position(|bones| bones.contains(&near));
        let least = bone(p.at, near);
        // A finger follows its own bones; near the palm all of the palm's are asked.
        let palm = |k: usize| k == 19 || FINGERS.iter().any(|bones| bones.start == k);
        let mut shares: Vec<(f32, usize)> = (0..BONES.len())
            .filter(|&k| finger.is_some_and(|f| FINGERS[f].contains(&k)) || (palm(near) && palm(k)))
            .map(|k| ((-(bone(p.at, k) - least) / 0.0035).exp(), k))
            .collect();
        shares.sort_by(|a, b| b.0.total_cmp(&a.0));
        shares.resize(4, (0.0, 0));
        let whole: f32 = shares.iter().map(|s| s.0).sum();
        let bytes: [u8; 4] = std::array::from_fn(|k| (shares[k].0 / whole * 255.0).round() as u8);
        let n = (p.normal * 127.0).round();
        Skin {
            at: p.at.to_array(),
            normal: [n.x as i8, n.y as i8, n.z as i8, 0],
            bones: std::array::from_fn(|k| shares[k].1 as u8),
            shares: bytes,
        }
    });
    (skins.collect(), mesh.corners)
}

/// Each bone's own axes, with the hand's broad side carried from the palm out to the tips.
fn frames(joints: &[(Vec3, f32); 26]) -> [Mat3; 20] {
    let at = |k: usize| joints[k].0;
    let broad = (at(7) - at(1)).cross(at(22) - at(1)).normalize_or(Vec3::Y);
    let axes = |along: Vec3, up: Vec3| {
        let up = (up - along * up.dot(along)).normalize_or(along.any_orthonormal_vector());
        Mat3::from_cols(along, up, along.cross(up))
    };
    let way = |k: usize| (at(BONES[k].1) - at(BONES[k].0)).normalize_or(Vec3::NEG_Z);
    let mut out = [Mat3::IDENTITY; 20];
    out[19] = axes(way(19), broad);
    for bones in FINGERS {
        let (mut last, mut up) = (way(bones.start), broad);
        for k in bones {
            let along = way(k);
            up = Quat::from_rotation_arc(last, along) * up;
            out[k] = axes(along, up);
            last = along;
        }
    }
    out
}

/// Where each bone took its part of the open hand, as the three rows of a matrix.
pub fn follow(joints: &[(Vec3, f32); 26]) -> [[f32; 12]; 20] {
    let (open, now) = (frames(&OPEN), frames(joints));
    std::array::from_fn(|k| {
        let (a, b) = BONES[k];
        let share = |new: f32, old: f32| (new / old).clamp(0.4, 2.5);
        let long = share(joints[a].0.distance(joints[b].0), OPEN[a].0.distance(OPEN[b].0));
        let thick = share(joints[a].1 + joints[b].1, OPEN[a].1 + OPEN[b].1);
        let turn = now[k] * Mat3::from_diagonal(Vec3::new(long, thick, thick)) * open[k].transpose();
        let whole = Mat4::from_translation(joints[a].0) * Mat4::from_mat3(turn) * Mat4::from_translation(-OPEN[a].0);
        let rows = whole.transpose().to_cols_array();
        std::array::from_fn(|n| rows[n])
    })
}
