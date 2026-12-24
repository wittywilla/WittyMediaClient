//! A living room in the evening: a wide sofa on an oak floor, a rug, books, a plant, warm lamps, and the last of the
//! daylight in the window.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Affine3A, EulerRot, Quat, Vec2, Vec3};

use super::bake::{Beam, Light, Lights};
use super::shape::{
    BACK, Block, FRONT, Mesh, Paint, RIGHT, TOP, UNDER, at, between, chance, layered_noise, noise, smooth, turned,
};
use super::{Plan, Star, seat};

const LEFT_WALL: f32 = -3.7;
const RIGHT_WALL: f32 = 3.5;
const SCREEN_WALL: f32 = -4.05;
const BACK_WALL: f32 = 3.3;
const CEILING: f32 = 2.95;
/// The back of the room is a step higher, so that one sees over the sofa from there.
const STAGE: f32 = 0.28;

const PLASTER: Paint = Paint::new(0.46, 0.41, 0.34).patches(0.22);
const ACCENT: Paint = Paint::new(0.125, 0.170, 0.158).patches(0.25);
const WHITE: Paint = Paint::new(0.66, 0.62, 0.56).patches(0.06);
const OAK: Paint = Paint::new(0.30, 0.175, 0.088).wood(0.8).gloss(0.28);
const WALNUT: Paint = Paint::new(0.135, 0.068, 0.036).wood(0.9).gloss(0.30);
const LINEN: Paint = Paint::new(0.40, 0.355, 0.30).cloth(0.9).patches(0.15);
const SOFA: Paint = Paint::new(0.36, 0.325, 0.285).cloth(0.9).patches(0.2);
const RUST: Paint = Paint::new(0.40, 0.135, 0.055).cloth(0.8).patches(0.2);
const TEAL: Paint = Paint::new(0.050, 0.150, 0.160).cloth(0.8).patches(0.2);
const RUG: Paint = Paint::new(0.50, 0.43, 0.34).cloth(1.0).patches(0.15);
const BRASS: Paint = Paint::new(0.50, 0.33, 0.14).gloss(0.5);
const CLAY: Paint = Paint::new(0.36, 0.20, 0.13).patches(0.4);
const LEAF: Paint = Paint::new(0.045, 0.120, 0.038).patches(0.5).gloss(0.18);

/// The window in the left wall, as (z, y) from one corner to the other.
const WINDOW: (Vec2, Vec2) = (Vec2::new(-2.55, 0.62), Vec2::new(-0.35, 2.42));

pub fn plan() -> Plan {
    let far = 3.35;
    let rows = vec![
        seat(0.0, 0.0, -1.35, far),
        seat(2.05, 0.0, -1.15, far),
        seat(0.0, 0.0, 0.0, far),
        seat(-1.75, STAGE, 2.62, far),
        seat(0.9, STAGE, 2.65, far),
    ];
    let seats = vec![
        seat(-0.86, 0.0, 0.0, far),
        seat(0.86, 0.0, 0.0, far),
        seat(2.05, 0.0, -1.15, far),
        seat(-2.15, 0.0, -0.75, far),
        seat(-1.75, STAGE, 2.62, far),
        seat(0.9, STAGE, 2.65, far),
        seat(-0.1, STAGE, 2.65, far),
        seat(0.0, 0.0, -1.35, far),
    ];
    Plan {
        seat: rows[2],
        screen_near: far,
        screen_least: 2.4,
        screen_far: 3.75,
        screen_high: 1.52,
        widest: 4.1,
        lowest: (0.52, 0.38),
        seats,
        rows,
        headrest: Vec3::new(0.0, 0.93, 0.42),
    }
}

/// Dusk: warm at the horizon where the sun went, and deep blue above.
pub fn sky(way: Vec3) -> Vec3 {
    let up = way.y;
    let sun = Vec3::new(-0.93, 0.0, -0.36).normalize();
    let to = Vec3::new(way.x, 0.0, way.z).normalize_or(Vec3::X).dot(sun).max(0.0);
    let high = Vec3::new(0.030, 0.062, 0.165);
    let middle = Vec3::new(0.155, 0.165, 0.275);
    let low = Vec3::new(0.66, 0.30, 0.135).lerp(Vec3::new(0.24, 0.17, 0.21), 1.0 - to);
    let mut light = low.lerp(middle, smooth(-0.02, 0.17, up)).lerp(high, smooth(0.10, 0.62, up));
    // A few long thin clouds, lit from under.
    let cloud = layered_noise(Vec3::new(way.x * 2.2, up * 15.0, way.z * 2.2) / (0.35 + up.abs()), 4);
    let cloud = smooth(0.02, 0.45, cloud) * smooth(0.01, 0.08, up) * (1.0 - smooth(0.22, 0.55, up));
    light =
        light.lerp(Vec3::new(0.52, 0.235, 0.185).lerp(Vec3::new(0.13, 0.12, 0.19), smooth(0.03, 0.3, up)), cloud * 0.6);
    light * smooth(-0.35, 0.0, up).max(0.25)
}

/// A soft block with a full middle, for whatever one sits on or leans against.
fn cushion(mesh: &mut Mesh, size: Vec3, round: f32, full: f32, cuts: [u32; 3], place: Affine3A, paint: Paint) {
    let block = Block { size, round, steps: 3, cuts, without: 0 };
    let half = size / 2.0;
    mesh.bent_block(block, place, paint, |p| {
        let q = p / half;
        let bow = |a: f32, b: f32| (1.0 - a * a).max(0.0).sqrt() * (1.0 - b * b).max(0.0).sqrt();
        p + Vec3::new(
            q.x.signum() * full * 0.45 * bow(q.y, q.z) * q.x.abs().powi(4),
            q.y.signum() * full * bow(q.x, q.z) * q.y.abs().powi(4),
            q.z.signum() * full * bow(q.x, q.y) * q.z.abs().powi(4),
        )
    });
}

/// A pillow: thin at its edge, full in its middle.
fn pillow(mesh: &mut Mesh, wide: f32, place: Affine3A, paint: Paint) {
    for side in [-1.0_f32, 1.0] {
        let mut half = Mesh::default();
        half.sheet(12, 12, paint, |u, v| {
            let (x, y) = ((u * 2.0 - 1.0) * side, v * 2.0 - 1.0);
            // The sides draw in between the corners.
            let (px, py) = (x * (1.0 - 0.07 * (1.0 - y * y)), y * (1.0 - 0.07 * (1.0 - x * x)));
            let full = ((1.0 - x.powi(4)) * (1.0 - y.powi(4))).max(0.0).powf(0.55);
            Vec3::new(px * wide / 2.0, py * wide / 2.0, side * 0.075 * full)
        });
        mesh.add(&half, place);
    }
}

fn sofa(mesh: &mut Mesh) {
    // Three places, each 0.86 wide.
    mesh.block(Block::new(2.86, 0.20, 0.92).round(0.03, 2).cuts(14, 1, 4), at(0.0, 0.20, 0.10), SOFA.times(0.85));
    for x in [-0.86, 0.0, 0.86] {
        cushion(mesh, Vec3::new(0.85, 0.17, 0.78), 0.055, 0.030, [6, 1, 6], at(x, 0.375, -0.02), SOFA);
        let place = at(x, 0.665, 0.355) * Affine3A::from_rotation_x(0.20);
        cushion(mesh, Vec3::new(0.84, 0.50, 0.19), 0.075, 0.035, [6, 4, 1], place, SOFA);
    }
    mesh.block(
        Block::new(2.90, 0.60, 0.14).round(0.05, 3).cuts(14, 3, 1).without(UNDER),
        at(0.0, 0.47, 0.545) * Affine3A::from_rotation_x(0.10),
        SOFA.times(0.92),
    );
    for side in [-1.0_f32, 1.0] {
        mesh.bent_block(
            Block::new(0.17, 0.50, 0.98).round(0.065, 3).cuts(1, 3, 7).without(UNDER),
            at(side * 1.395, 0.36, 0.10),
            SOFA,
            |p| Vec3::new(p.x + side * 0.02 * smooth(0.0, 0.25, p.y), p.y, p.z),
        );
        for z in [-0.28, 0.46] {
            mesh.turned(&[(0.016, 0.0), (0.024, 0.11)], 10, at(side * 1.32, 0.0, z), WALNUT);
        }
    }
    let lean = |x: f32, y: f32, z: f32, about: f32, roll: f32| {
        Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, about, 0.42, roll), Vec3::new(x, y, z))
    };
    pillow(mesh, 0.46, lean(-1.13, 0.665, 0.18, 0.30, 0.10), RUST);
    pillow(mesh, 0.40, lean(1.15, 0.640, 0.16, -0.32, -0.14), TEAL);
}

/// A rounded armchair that wraps about who sits in it.
fn armchair(place: Affine3A, paint: Paint) -> Mesh {
    let mut mesh = Mesh::default();
    cushion(&mut mesh, Vec3::new(0.62, 0.17, 0.64), 0.07, 0.030, [5, 1, 5], at(0.0, 0.375, -0.04), paint);
    // One bent shell is its back and both its arms: high behind, and falling towards the front.
    let shell = |mesh: &mut Mesh, inner: bool| {
        mesh.sheet(36, 9, paint, |u, v| {
            let angle = (u - 0.5) * 1.36 * PI;
            let angle_in = if inner { -angle } else { angle };
            let high = 0.50 + 0.36 * smooth(1.75, 0.55, angle.abs());
            // Around from the bottom over the rounded top.
            let round = smooth(0.62, 1.0, v);
            let thick = 0.055 * (1.0 - round * round).max(0.0).sqrt() * if inner { -1.0 } else { 1.0 };
            let y = 0.19 + (high - 0.19) * (v / 0.72).min(1.0) + 0.05 * (round * FRAC_PI_2).sin();
            let lean = 0.07 * smooth(0.3, 0.9, y) * angle.cos().max(0.0);
            let r = 0.385 + thick + lean;
            Vec3::new(r * angle_in.sin(), y, 0.02 + r * angle_in.cos() * 0.98)
        });
    };
    shell(&mut mesh, false);
    shell(&mut mesh, true);
    mesh.turned(&[(0.0, 0.17), (0.33, 0.17), (0.37, 0.20), (0.37, 0.30)], 28, at(0.0, 0.0, -0.02), paint.times(0.7));
    for (x, z) in [(-0.24, -0.24), (0.24, -0.24), (-0.22, 0.24), (0.22, 0.24)] {
        let path = [Vec3::new(x * 1.2, 0.0, z * 1.2), Vec3::new(x, 0.20, z)];
        mesh.bar(&path, |t| 0.012 + 0.008 * t, 8, WALNUT);
    }
    let mut out = Mesh::default();
    out.add(&mesh, place);
    out
}

fn floor(mesh: &mut Mesh) {
    // Boards across the room, each its own piece of oak.
    let wide = 0.165;
    let rows = ((RIGHT_WALL - LEFT_WALL) / wide).ceil() as u32;
    for row in 0..rows {
        let x = LEFT_WALL + row as f32 * wide;
        let mut z = SCREEN_WALL - between(row, 0.0, 1.8);
        let mut k = 0;
        while z < BACK_WALL {
            let long = between(row * 31 + k + 900, 1.5, 2.4);
            let (z0, z1) = (z.max(SCREEN_WALL), (z + long).min(BACK_WALL));
            z += long;
            k += 1;
            if z1 - z0 < 0.02 {
                continue;
            }
            let seed = row * 77 + k * 13;
            let tint = between(seed, 0.80, 1.14);
            let mut paint = OAK.times(tint);
            paint.colour.x *= between(seed + 5, 0.97, 1.05);
            let parts = ((z1 - z0) / 0.24).ceil() as u32;
            let start = mesh.here();
            // Its long edges are eased, and so a shade darker.
            let gap = 0.0025;
            mesh.sheet(3, parts, paint, |u, v| {
                let edge = if u < 1.0 / 3.0 {
                    u * 0.15
                } else if u > 2.0 / 3.0 {
                    1.0 - (1.0 - u) * 0.15
                } else {
                    0.05 + (u * 3.0 - 1.0) * 0.9
                };
                Vec3::new(x + gap + edge * (wide - 2.0 * gap), 0.0, z1 - (z1 - z0) * v)
            });
            let shift = Vec2::new(chance(seed + 1), chance(seed + 2)) * 4.0;
            mesh.since(start, |p| {
                let across = (p.at.x - x) / wide;
                if !(0.02..=0.98).contains(&across) {
                    p.paint.colour *= 0.55;
                }
                p.normal = Vec3::Y;
                p.uv = Vec2::new(p.at.z, p.at.x) + shift;
            });
        }
    }
    // The dark between them.
    let below = Vec3::new(LEFT_WALL, -0.004, BACK_WALL);
    mesh.flat(below, Vec3::X * 7.2, Vec3::Z * (SCREEN_WALL - BACK_WALL), 1.0, OAK.times(0.25));
}

fn rug(mesh: &mut Mesh) {
    let start = mesh.here();
    let place = at(0.0, 0.0, -1.55);
    mesh.bent_block(
        Block::new(3.5, 0.022, 2.35).round(0.010, 2).cuts(44, 1, 30).without(UNDER),
        place * at(0.0, 0.011, 0.0),
        RUG,
        |p| p,
    );
    // A quiet border, and wide soft bands.
    mesh.since(start, |p| {
        let (x, z) = (p.at.x.abs() / 1.75, (p.at.z + 1.55).abs() / 1.175);
        let edge = ((1.0 - x) * 1.75).min((1.0 - z) * 1.175);
        let band = smooth(0.10, 0.14, edge) - smooth(0.24, 0.28, edge);
        let dark = Vec3::new(0.16, 0.085, 0.060);
        p.paint.colour = p.paint.colour.lerp(dark, band * 0.75);
        p.uv *= 0.6;
    });
}

fn books(mesh: &mut Mesh, from: f32, to: f32, y: f32, x: f32, tall: f32, seed: u32) {
    // Plain spines in a few quiet colours. Nothing is written on them.
    let inks = [
        Vec3::new(0.30, 0.10, 0.06),
        Vec3::new(0.055, 0.105, 0.135),
        Vec3::new(0.40, 0.32, 0.20),
        Vec3::new(0.085, 0.125, 0.075),
        Vec3::new(0.46, 0.42, 0.36),
        Vec3::new(0.20, 0.055, 0.060),
        Vec3::new(0.10, 0.085, 0.10),
        Vec3::new(0.42, 0.22, 0.075),
    ];
    let (mut z, mut k) = (from, seed * 100);
    while z < to {
        let thick = between(k, 0.022, 0.052);
        let high = tall * between(k + 1, 0.68, 0.93);
        let deep = between(k + 2, 0.15, 0.20);
        let ink = inks[(chance(k / 3 + 40) * 5.0 + chance(k + 3) * 3.0) as usize];
        let paint = Paint { colour: ink, ..Paint::new(0., 0., 0.) }.cloth(0.4).gloss(0.06);
        let lean = if chance(k + 4) > 0.90 { 0.13 } else { 0.0 };
        mesh.block(
            Block::new(deep, high, thick - 0.002).round(0.005, 1).without(UNDER | RIGHT),
            at(x - deep / 2.0, y + high / 2.0, z + thick / 2.0 + lean * 0.3) * Affine3A::from_rotation_x(-lean),
            paint,
        );
        z += thick + lean * high * 0.5;
        k += 5;
    }
}

fn shelves(mesh: &mut Mesh, lamps: &mut Vec<Light>) {
    // Against the right wall, between two uprights.
    let (z0, z1, deep) = (-3.15, -0.35, 0.30);
    let x = RIGHT_WALL - deep / 2.0;
    let boards = [0.06, 0.50, 0.90, 1.30, 1.70, 2.12];
    let middle = (z0 + z1) / 2.0;
    for z in [z0, middle, z1] {
        mesh.block(
            Block::new(deep, 2.14, 0.032).round(0.006, 1).cuts(2, 12, 1).without(UNDER | RIGHT),
            at(x, 1.07, z),
            WALNUT,
        );
    }
    for y in boards {
        for (a, b) in [(z0, middle), (middle, z1)] {
            mesh.block(
                Block::new(deep, 0.030, b - a - 0.032).round(0.006, 1).cuts(2, 1, 9).without(RIGHT),
                at(x, y, (a + b) / 2.0),
                WALNUT,
            );
        }
    }
    mesh.flat(Vec3::new(RIGHT_WALL - 0.008, 0.06, z0), Vec3::Z * (z1 - z0), Vec3::Y * 2.06, 0.14, WALNUT.times(0.8));
    let on = |k: usize| boards[k] + 0.015;
    let face = RIGHT_WALL - 0.03;
    books(mesh, z0 + 0.05, z0 + 0.92, on(1), face, 0.33, 1);
    books(mesh, z0 + 0.44, middle - 0.06, on(2), face, 0.33, 2);
    books(mesh, z0 + 0.05, middle - 0.42, on(3), face, 0.33, 3);
    books(mesh, middle + 0.05, z1 - 0.40, on(1), face, 0.33, 4);
    books(mesh, middle + 0.50, z1 - 0.06, on(3), face, 0.33, 5);
    books(mesh, middle + 0.05, z1 - 0.70, on(4), face, 0.33, 6);
    books(mesh, z0 + 0.60, middle - 0.08, on(4), face, 0.33, 7);
    books(mesh, z0 + 0.05, middle - 0.06, on(0), face, 0.36, 8);
    books(mesh, middle + 0.35, z1 - 0.05, on(0), face, 0.36, 9);
    // Between them a few plain things.
    let vase = [(0.0, 0.0), (0.045, 0.0), (0.070, 0.05), (0.078, 0.11), (0.052, 0.18), (0.026, 0.215), (0.032, 0.24)];
    mesh.turned(&vase, 22, at(x, on(2), z0 + 0.22), CLAY);
    let bowl = [(0.03, 0.0), (0.05, 0.01), (0.10, 0.05), (0.125, 0.095), (0.118, 0.095), (0.09, 0.05), (0.0, 0.02)];
    mesh.turned(&bowl, 24, at(x, on(3), z1 - 0.95 - 0.12), WHITE.times(0.8));
    mesh.turned(&vase.map(|(r, y)| (r * 0.8, y * 1.15)), 22, at(x, on(4), z0 + 0.30), TEAL.cloth(0.0).gloss(0.3));
    let ball: Vec<(f32, f32)> =
        (0..=10).map(|k| k as f32 / 10.0 * PI).map(|a| (0.07 * a.sin(), 0.07 - 0.07 * a.cos())).collect();
    mesh.turned(&ball, 20, at(x, on(2), middle + 0.62), BRASS);
    // A small lamp stands among them.
    let place = at(x - 0.02, on(2), middle + 0.24);
    mesh.turned(&[(0.0, 0.0), (0.055, 0.0), (0.055, 0.012), (0.012, 0.02), (0.012, 0.12)], 18, place, BRASS);
    let glow = Paint::new(1.0, 0.70, 0.40).lamp(0.80).clear();
    let globe: Vec<(f32, f32)> =
        (0..=10).map(|k| k as f32 / 10.0 * PI).map(|a| (0.075 * a.sin(), 0.185 - 0.075 * a.cos())).collect();
    mesh.turned(&globe, 22, place, glow);
    lamps.push(Light {
        at: Vec3::new(x - 0.02, on(2) + 0.185, middle + 0.24),
        colour: Vec3::new(1.0, 0.60, 0.29) * 0.26,
        size: 0.10,
        beam: Beam::All,
    });
}

fn window(mesh: &mut Mesh, still: &mut Vec<Light>) {
    let (low, high) = WINDOW;
    let (z0, z1, y0, y1) = (low.x, high.x, low.y, high.y);
    let deep = 0.20;
    let x = LEFT_WALL;
    // The reveal: the wall's own thickness about the opening.
    let paint = WHITE;
    let out = Vec3::X * -deep;
    let (wide, tall) = (Vec3::Z * (z1 - z0), Vec3::Y * (y1 - y0));
    mesh.flat(Vec3::new(x - deep, y0, z1), Vec3::X * deep, -wide, 0.12, paint);
    mesh.flat(Vec3::new(x, y1, z1), out, -wide, 0.12, paint);
    mesh.flat(Vec3::new(x - deep, y0, z0), -out, tall, 0.12, paint);
    mesh.flat(Vec3::new(x, y0, z1), out, tall, 0.12, paint);
    // Its frame, with one upright and one bar.
    let frame = |mesh: &mut Mesh, y: f32, z: f32, tall: f32, wide: f32| {
        mesh.block(Block::new(0.055, tall, wide).round(0.010, 2).cut_to(0.4), at(x - 0.14, y, z), WHITE.times(0.9));
    };
    let (my, mz) = ((y0 + y1) / 2.0, (z0 + z1) / 2.0);
    for z in [z0 + 0.03, mz, z1 - 0.03] {
        frame(mesh, my, z, y1 - y0, 0.06);
    }
    for y in [y0 + 0.03, y1 - 0.03, y1 - 0.52] {
        frame(mesh, y, mz, 0.06 - if y > 1.0 && y < 2.2 { 0.02 } else { 0.0 }, z1 - z0);
    }
    mesh.block(
        Block::new(0.17, 0.035, z1 - z0 + 0.16).round(0.012, 2).cuts(1, 1, 10),
        at(x + 0.045, y0 - 0.012, mz),
        WHITE,
    );
    // What dusk throws in: soft, blue, a little warm from low down.
    for k in 0..6 {
        let z = z0 + (z1 - z0) * (0.2 + 0.3 * (k % 3) as f32);
        let y = y0 + (y1 - y0) * (0.3 + 0.42 * (k / 3) as f32);
        still.push(Light {
            at: Vec3::new(x - 0.02, y, z),
            colour: Vec3::new(0.115, 0.135, 0.235).lerp(Vec3::new(0.25, 0.15, 0.13), if k < 3 { 0.25 } else { 0.0 })
                * 1.15,
            size: 0.5,
            beam: Beam::Side { along: Vec3::X },
        });
    }
    // The land outside: a garden hedge and far woods, nearly dark.
    for (far, high, paint, seed) in [
        (34.0, 2.3, Paint::new(0.040, 0.038, 0.062).always(1.0), 1.0),
        (22.0, 1.2, Paint::new(0.012, 0.014, 0.020).always(1.0), 2.0),
    ] {
        mesh.sheet(180, 1, Paint { clear: true, ..paint }, |u, v| {
            let z = 40.0 - u * 90.0;
            let trees = noise(Vec3::new(z * 0.22, seed, 0.0)) * 0.8 + noise(Vec3::new(z * 1.1, seed, 4.0)) * 0.45;
            Vec3::new(x - far, -4.0 + v * (4.0 + high + trees), z)
        });
    }
}

/// Curtains beside the window, seen from +x, hanging from a rail.
fn curtain(mesh: &mut Mesh, z0: f32, z1: f32, seed: f32) {
    let x = LEFT_WALL + 0.14;
    let folds = ((z1 - z0) / 0.115).round();
    let start = mesh.here();
    // Along -z, so that it is seen from inside the room.
    mesh.sheet((folds * 8.0) as u32, 12, LINEN, |u, v| {
        let wander = 0.35 * noise(Vec3::new(u * folds * 0.5, v * 0.8, seed));
        let phase = (u * folds + wander) * TAU;
        let deep = 0.040 + 0.012 * noise(Vec3::new(u * folds * 0.8, 3.0, seed)) - 0.012 * v;
        let sway = 0.03 * (1.0 - v) * noise(Vec3::new(u * 2.0, 1.0, seed + 5.0));
        Vec3::new(x + phase.sin() * deep, 0.02 + v * 2.58, z1 + (z0 - z1) * u + sway)
    });
    mesh.since(start, |p| p.paint.colour *= 0.62 + 0.38 * smooth(-0.04, 0.03, p.at.x - x));
}

fn plant(mesh: &mut Mesh, place: Affine3A) {
    let pot = [
        (0.0, 0.0),
        (0.15, 0.0),
        (0.165, 0.015),
        (0.205, 0.30),
        (0.215, 0.34),
        (0.215, 0.34),
        (0.195, 0.34),
        (0.185, 0.29),
    ];
    mesh.turned(&pot, 30, place, WHITE.times(0.75));
    mesh.turned(&[(0.19, 0.29), (0.0, 0.30)], 16, place, Paint::new(0.030, 0.020, 0.014).patches(0.8));
    let mut leaves = Mesh::default();
    for stem in 0..4_u32 {
        let turn = stem as f32 * 1.7 + 0.4;
        let lean = between(stem + 60, 0.10, 0.26);
        let high = between(stem + 70, 1.0, 1.62);
        let path: Vec<Vec3> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                let out = 0.04 + lean * t * t;
                Vec3::new(out * turn.cos(), 0.28 + high * t, out * turn.sin())
            })
            .collect();
        leaves.bar(&path, |t| 0.013 - 0.007 * t, 7, Paint::new(0.10, 0.065, 0.035).patches(0.5));
        for leaf in 0..11_u32 {
            let seed = stem * 40 + leaf + 200;
            let t = 0.25 + 0.75 * leaf as f32 / 10.0;
            let from = path[((t * 8.0) as usize).min(7)].lerp(path[((t * 8.0) as usize + 1).min(8)], (t * 8.0).fract());
            let about = leaf as f32 * 2.4 + stem as f32;
            let rise = between(seed, 0.15, 0.55) + 0.75 * smooth(0.8, 1.0, t);
            let long = between(seed + 1, 0.22, 0.34) * (1.15 - 0.35 * t);
            let tint = LEAF.times(between(seed + 2, 0.75, 1.5));
            // A wide leaf that bends down under its own weight and folds a little along its middle.
            let mut one = Mesh::default();
            let shape = |u: f32, v: f32| {
                let wide = (v * PI).sin().max(0.0).powf(0.75) * (1.0 - 0.25 * v) * long * 0.31;
                let across = u * 2.0 - 1.0;
                let droop = -0.42 * v * v * long;
                Vec3::new(
                    across * wide,
                    droop + across.abs() * wide * 0.32 + rise * v * long,
                    -(0.03 + v * long * 0.95),
                )
            };
            one.sheet(4, 6, tint, shape);
            one.sheet(4, 6, tint.times(0.8), |u, v| shape(1.0 - u, v) - Vec3::Y * 0.0015);
            leaves.add(&one, Affine3A::from_rotation_translation(Quat::from_rotation_y(about), from));
        }
    }
    mesh.add(&leaves, place);
}

fn floor_lamp(mesh: &mut Mesh, lamps: &mut Vec<Light>, place: Affine3A) {
    mesh.turned(
        &[(0.0, 0.0), (0.145, 0.0), (0.150, 0.008), (0.145, 0.018), (0.02, 0.026)],
        28,
        place,
        BRASS.times(0.8),
    );
    mesh.bar(&[place.transform_point3(Vec3::Y * 0.02), place.transform_point3(Vec3::Y * 1.62)], |_| 0.011, 10, BRASS);
    let shade = Paint::new(1.0, 0.74, 0.46).lamp(0.62).cloth(0.5).clear();
    let start = mesh.here();
    mesh.turned(&[(0.225, 1.36), (0.165, 1.70)], 36, place, shade);
    // The inside, seen from below.
    mesh.sheet(36, 1, shade.lamp(0.95), |u, v| {
        let angle = u * TAU;
        let r = 0.222 - 0.06 * v;
        place.transform_point3(Vec3::new(r * angle.cos(), 1.36 + 0.34 * v, r * angle.sin()))
    });
    mesh.since(start, |p| {
        // Lighter around the bulb.
        let up = (p.at.y - 1.52) / 0.2;
        p.paint.lamp *= 1.0 - 0.22 * up * up;
    });
    let bulb = place.transform_point3(Vec3::Y * 1.53);
    let warm = Vec3::new(1.0, 0.60, 0.29);
    let cone = |up: f32| Beam::Cone { along: Vec3::Y * up, whole: 0.86, none: 0.42 };
    lamps.push(Light { at: bulb, colour: warm * 1.26, size: 0.16, beam: Beam::All });
    lamps.push(Light { at: bulb, colour: warm * 2.0, size: 0.12, beam: cone(-1.0) });
    lamps.push(Light { at: bulb, colour: warm * 1.2, size: 0.12, beam: cone(1.0) });
}

/// A tall paper lamp in the corner, so that the wall behind the screen isn't in the dark.
fn column_lamp(mesh: &mut Mesh, lamps: &mut Vec<Light>, place: Affine3A) {
    mesh.turned(&[(0.0, 0.0), (0.115, 0.0), (0.115, 0.03), (0.0, 0.03)], 20, place, WALNUT);
    let paper = Paint::new(1.0, 0.70, 0.42).lamp(0.50).clear();
    let line: Vec<(f32, f32)> =
        (0..=24).map(|k| k as f32 / 24.0).map(|t| (0.098 + 0.010 * (t * PI).sin(), 0.03 + 1.12 * t)).collect();
    let start = mesh.here();
    mesh.turned(&line, 24, place, paper);
    mesh.turned(&[(0.098, 1.15), (0.0, 1.152)], 24, place, paper);
    mesh.since(start, |p| p.paint.lamp *= 1.0 - 0.45 * ((p.at.y - 0.62) / 0.58).powi(2));
    for y in [0.35, 0.65, 0.95] {
        lamps.push(Light {
            at: place.transform_point3(Vec3::Y * y),
            colour: Vec3::new(1.0, 0.60, 0.30) * 0.34,
            size: 0.22,
            beam: Beam::All,
        });
    }
}

pub fn build() -> (Mesh, Lights, Vec<Star>) {
    let mut mesh = Mesh::default();
    let (mut lamps, mut still) = (Vec::new(), Vec::new());
    let (wide, long) = (RIGHT_WALL - LEFT_WALL, BACK_WALL - SCREEN_WALL);
    let up = Vec3::Y * CEILING;

    floor(&mut mesh);
    rug(&mut mesh);
    mesh.flat(Vec3::new(LEFT_WALL, 0.0, SCREEN_WALL), Vec3::X * wide, up, 0.16, ACCENT);
    mesh.flat(Vec3::new(RIGHT_WALL, 0.0, SCREEN_WALL), Vec3::Z * long, up, 0.16, PLASTER);
    mesh.flat(Vec3::new(RIGHT_WALL, 0.0, BACK_WALL), Vec3::X * -wide, up, 0.16, PLASTER);
    let hole = (Vec2::new(BACK_WALL - WINDOW.1.x, WINDOW.0.y), Vec2::new(BACK_WALL - WINDOW.0.x, WINDOW.1.y));
    mesh.flat_with_holes(Vec3::new(LEFT_WALL, 0.0, BACK_WALL), Vec3::Z * -long, up, 0.16, PLASTER, &[hole]);
    mesh.flat(Vec3::new(LEFT_WALL, CEILING, SCREEN_WALL), Vec3::X * wide, Vec3::Z * long, 0.18, WHITE);
    // Skirting and a plain moulding under the ceiling.
    let (mx, mz) = ((LEFT_WALL + RIGHT_WALL) / 2.0, (SCREEN_WALL + BACK_WALL) / 2.0);
    for (x, z, along_x) in
        [(mx, SCREEN_WALL, true), (mx, BACK_WALL, true), (LEFT_WALL, mz, false), (RIGHT_WALL, mz, false)]
    {
        let size = |thick: f32, tall: f32| {
            if along_x { Block::new(wide, tall, thick) } else { Block::new(thick, tall, long) }
        };
        mesh.block(size(0.035, 0.11).round(0.010, 2).cut_to(0.2).without(UNDER), at(x, 0.055, z), WHITE);
        mesh.block(size(0.10, 0.07).round(0.025, 3).cut_to(0.2).without(TOP), at(x, CEILING - 0.03, z), WHITE);
    }

    window(&mut mesh, &mut still);
    curtain(&mut mesh, WINDOW.0.x - 0.62, WINDOW.0.x + 0.06, 1.0);
    curtain(&mut mesh, WINDOW.1.x - 0.06, WINDOW.1.x + 0.62, 7.0);
    let rail = |z: f32| Vec3::new(LEFT_WALL + 0.14, 2.62, z);
    mesh.bar(&[rail(WINDOW.0.x - 0.75), rail(WINDOW.1.x + 0.75)], |_| 0.013, 10, BRASS);

    sofa(&mut mesh);
    let chairs = plan().seats;
    for (seat, paint) in [(chairs[2], TEAL), (chairs[3], RUST.times(0.75)), (chairs[4], SOFA.times(0.8))] {
        mesh.add(&armchair(Affine3A::from_mat4(seat.matrix()), paint), Affine3A::IDENTITY);
    }
    // A cushion on the floor, for who likes to be near.
    cushion(&mut mesh, Vec3::new(0.66, 0.20, 0.66), 0.085, 0.045, [6, 1, 6], at(0.0, 0.135, -1.35), LINEN.times(0.85));
    // The step at the back, of the floor's oak, with the bench on it.
    let (mid, edge) = ((LEFT_WALL + RIGHT_WALL) / 2.0, 2.12);
    let deep = BACK_WALL - edge;
    mesh.block(
        Block::new(wide, STAGE, deep).round(0.014, 2).cuts(32, 1, 5).without(UNDER | FRONT),
        at(mid, STAGE / 2.0, edge + deep / 2.0),
        OAK.times(0.92),
    );
    mesh.block(
        Block::new(2.2, 0.36, 0.48).round(0.012, 2).cuts(12, 2, 2).without(UNDER | FRONT),
        at(0.4, STAGE + 0.18, BACK_WALL - 0.27),
        WALNUT,
    );
    cushion(
        &mut mesh,
        Vec3::new(2.16, 0.09, 0.50),
        0.035,
        0.015,
        [14, 1, 3],
        at(0.4, STAGE + 0.405, BACK_WALL - 0.27),
        LINEN,
    );
    for x in [-0.1, 0.9] {
        let place = at(x, STAGE + 0.70, BACK_WALL - 0.13) * Affine3A::from_rotation_x(0.16);
        cushion(&mut mesh, Vec3::new(0.80, 0.42, 0.13), 0.055, 0.025, [5, 3, 1], place, TEAL.times(1.2));
    }

    shelves(&mut mesh, &mut lamps);
    floor_lamp(&mut mesh, &mut lamps, at(2.15, 0.0, 0.62));
    plant(&mut mesh, at(-3.05, 0.0, -3.42));
    column_lamp(&mut mesh, &mut lamps, at(3.02, 0.0, -3.62));

    // The low cabinet under the screen.
    let cabinet = |z: f32| SCREEN_WALL + z;
    mesh.block(Block::new(2.9, 0.25, 0.42).round(0.010, 2).cuts(16, 1, 2), at(0.0, 0.205, cabinet(0.23)), WALNUT);
    for k in 0..4 {
        let x = -1.0725 + 0.715 * k as f32;
        mesh.block(
            Block::new(0.705, 0.215, 0.02).round(0.006, 2).cuts(5, 1, 1).without(BACK),
            at(x, 0.205, cabinet(0.45)),
            WALNUT.times(between(k + 3, 0.92, 1.18)),
        );
    }
    for x in [-1.25, 1.25] {
        mesh.block(Block::new(0.05, 0.09, 0.30).without(TOP | UNDER), at(x, 0.045, cabinet(0.22)), WALNUT.times(0.5));
    }

    // A small round table beside the sofa, with a cup.
    let table = at(-1.86, 0.0, 0.02);
    mesh.turned(
        &[(0.0, 0.0), (0.15, 0.0), (0.155, 0.012), (0.022, 0.030), (0.016, 0.25), (0.022, 0.485)],
        24,
        table,
        WALNUT,
    );
    mesh.turned(
        &[(0.0, 0.485), (0.215, 0.485), (0.23, 0.497), (0.23, 0.503), (0.222, 0.512), (0.0, 0.512)],
        36,
        table,
        WALNUT,
    );
    let cup = [(0.026, 0.0), (0.036, 0.012), (0.040, 0.05), (0.041, 0.085), (0.036, 0.085), (0.034, 0.05), (0.0, 0.03)];
    mesh.turned(&cup, 20, turned(-1.80, 0.512, -0.04, 0.0), WHITE);
    for (k, (w, d)) in [(0.21, 0.15), (0.19, 0.14)].into_iter().enumerate() {
        mesh.block(
            Block::new(w, 0.022, d).round(0.004, 1),
            turned(-1.93, 0.524 + 0.023 * k as f32, 0.08, 0.4 + 0.3 * k as f32),
            [RUST, LINEN][k].times(0.7).cloth(0.3),
        );
    }

    // On the back wall, two quiet pictures of our own: a low sun over hills, and round stones.
    for (k, x) in [-1.35_f32, 2.15].into_iter().enumerate() {
        let (w, h) = (0.72, 0.96);
        let place = turned(x, 1.74, BACK_WALL - 0.02, PI);
        for (dx, dy, sx, sy) in [
            (0.0, h / 2.0, w + 0.05, 0.028),
            (0.0, -h / 2.0, w + 0.05, 0.028),
            (w / 2.0, 0.0, 0.028, h),
            (-w / 2.0, 0.0, 0.028, h),
        ] {
            mesh.block(Block::new(sx, sy, 0.035).round(0.006, 1).without(BACK), place * at(dx, dy, 0.005), WALNUT);
        }
        let mut sheet = Mesh::default();
        sheet.sheet(40, 54, Paint::new(0.55, 0.50, 0.42).cloth(0.3), |u, v| {
            Vec3::new((u - 0.5) * w, (v - 0.5) * h, 0.004)
        });
        for p in &mut sheet.points {
            let (u, v) = (p.at.x / w + 0.5, p.at.y / h + 0.5);
            let soft = |d: f32| smooth(0.022, -0.022, d);
            let over = |c: Vec3, ink: Vec3, much: f32| c.lerp(ink, much);
            let mut c = p.paint.colour;
            if k == 0 {
                c = over(
                    c,
                    Vec3::new(0.52, 0.20, 0.075),
                    soft(((u - 0.62).powi(2) + ((v - 0.66) * 1.33).powi(2)).sqrt() - 0.17),
                );
                c = over(c, Vec3::new(0.20, 0.23, 0.20), soft(v - 0.46 - 0.06 * (u * 5.0 + 0.5).sin()));
                c = over(c, Vec3::new(0.075, 0.115, 0.115), soft(v - 0.27 - 0.07 * (u * 4.0 + 2.6).sin()));
            } else {
                for (y, r, x, ink) in [
                    (0.24, 0.23, 0.50, Vec3::new(0.090, 0.110, 0.115)),
                    (0.50, 0.18, 0.53, Vec3::new(0.36, 0.17, 0.10)),
                    (0.70, 0.13, 0.47, Vec3::new(0.26, 0.27, 0.23)),
                ] {
                    c = over(c, ink, soft(((u - x).powi(2) + ((v - y) * 1.9).powi(2)).sqrt() - r));
                }
            }
            p.paint.colour = c;
        }
        mesh.add(&sheet, place);
        let picture = Vec3::new(x, 2.72, BACK_WALL - 0.75);
        lamps.push(Light {
            at: picture,
            colour: Vec3::new(1.0, 0.66, 0.36) * 0.55,
            size: 0.3,
            beam: Beam::Cone { along: Vec3::new(0.0, -0.88, 0.47).normalize(), whole: 0.97, none: 0.45 },
        });
    }

    let lights = Lights { lamps, still, sky: |_| Vec3::ZERO, screen: (Vec3::new(0.0, 1.52, -3.35), 2.0, 1.13) };
    (mesh, lights, Vec::new())
}
