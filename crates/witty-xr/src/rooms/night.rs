//! A quiet hill at night: a wooden deck with a bench, grass, woods and far hills under the stars. Nothing in it moves, and
//! the stars don't twinkle.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use glam::{Affine3A, Quat, Vec2, Vec3};

use super::bake::{Beam, Light, Lights};
use super::shape::{Block, Mesh, Paint, Point, UNDER, at, between, chance, layered_noise, noise, smooth, turned};
use super::{Plan, Star, seat};

const WOOD: Paint = Paint::new(0.215, 0.135, 0.085).wood(0.6).gloss(0.10);
const GRASS: Paint = Paint::new(0.090, 0.114, 0.068).patches(0.35);
const CANVAS: Paint = Paint::new(0.30, 0.27, 0.22).cloth(0.9);
const WOOL: Paint = Paint::new(0.26, 0.085, 0.055).cloth(1.0).patches(0.3);
const IRON: Paint = Paint::new(0.030, 0.030, 0.034).gloss(0.25);

/// The deck, from one corner to the other (x, z).
const DECK: (Vec2, Vec2) = (Vec2::new(-2.35, -2.05), Vec2::new(2.35, 1.05));

/// Where the moon is.
static MOON: LazyLock<Vec3> = LazyLock::new(|| Vec3::new(0.62, 0.50, -0.66).normalize());
/// The upright of the Milky Way's plane.
static WAY: LazyLock<Vec3> = LazyLock::new(|| Vec3::new(0.70, 0.52, 0.34).normalize());

/// How high the ground is.
fn ground(x: f32, z: f32) -> f32 {
    let far = Vec2::new(x, z).length();
    let waves = noise(Vec3::new(x * 0.16, 0.0, z * 0.16)) * 0.40 + noise(Vec3::new(x * 0.45, 5.0, z * 0.45)) * 0.11;
    let slope = -4.2 * smooth(3.0, 42.0, -z) + 2.6 * smooth(0.8, 9.0, z) - 2.0 * smooth(16.0, 46.0, far);
    // Flat under and around the deck.
    let near = smooth(2.6, 7.0, far);
    -0.27 + slope + waves * near
}

pub fn plan() -> Plan {
    let far = 9.0;
    let on = |x: f32, z: f32| seat(x, ground(x, z) + 0.06, z, far);
    let rows = vec![
        seat(0.0, 0.0, -1.45, far),
        seat(1.62, 0.0, -0.85, far),
        seat(0.0, 0.0, 0.0, far),
        on(0.0, 3.1),
        on(0.0, 5.7),
    ];
    let seats = vec![
        seat(-0.68, 0.0, 0.0, far),
        seat(0.68, 0.0, 0.0, far),
        seat(1.62, 0.0, -0.85, far),
        seat(-1.62, 0.0, -0.85, far),
        on(-0.68, 3.1),
        on(0.68, 3.1),
        on(0.0, 3.1),
        on(-0.68, 5.7),
        on(0.68, 5.7),
        on(0.0, 5.7),
    ];
    Plan {
        seat: rows[2],
        screen_near: far,
        screen_least: 5.0,
        screen_far: 18.0,
        screen_high: 2.9,
        widest: 12.0,
        lowest: (0.50, 0.36),
        seats,
        rows,
        headrest: Vec3::new(0.0, 0.92, 0.33),
    }
}

fn milky(way: Vec3) -> f32 {
    let off = way.dot(*WAY).asin();
    let wander = 0.05 * noise(way * 2.3);
    (-((off + wander) / 0.17).powi(2)).exp()
}

pub fn sky(way: Vec3) -> Vec3 {
    let up = way.y.max(0.0);
    let high = Vec3::new(0.0028, 0.0046, 0.0125);
    let low = Vec3::new(0.0150, 0.0235, 0.0400);
    let mut light = high.lerp(low, (1.0 - up).powf(4.0));
    // The band of the Milky Way, with dark dust through its middle.
    let off = way.dot(*WAY).asin();
    let clouds = 0.5 + 0.5 * layered_noise(way * 5.5, 5);
    let dust = layered_noise(way * 7.5 + Vec3::splat(4.0), 5);
    let lane = (-((off - 0.02 + 0.05 * noise(way * 4.0)) / 0.055).powi(2)).exp();
    let band = milky(way) * (0.35 + 1.05 * clouds * clouds);
    let kept = 1.0 - 0.72 * lane * smooth(-0.35, 0.35, dust);
    let rise = smooth(0.0, 0.35, way.y);
    let glow = Vec3::new(0.030, 0.029, 0.036).lerp(Vec3::new(0.046, 0.036, 0.030), (-(off / 0.07).powi(2)).exp());
    light += glow * band * kept * rise;
    // Around the moon, wide and soft.
    let moon = way.dot(*MOON).clamp(-1.0, 1.0).acos();
    light += Vec3::new(0.050, 0.060, 0.080) * ((-moon / 0.075).exp() * 0.8 + (-moon / 0.30).exp() * 0.28);
    light
}

fn stars() -> Vec<Star> {
    let mut stars = Vec::new();
    let mut seed = 1;
    while stars.len() < 3200 {
        seed += 5;
        let y = between(seed, -0.02, 1.0);
        let turn = chance(seed + 1) * TAU;
        let flat = (1.0 - y * y).sqrt();
        let way = Vec3::new(flat * turn.cos(), y, flat * turn.sin());
        // More of them in the Milky Way, and none in the moon's own light.
        if chance(seed + 2) > 0.30 + 0.70 * milky(way) || way.dot(*MOON) > 0.992 {
            continue;
        }
        let rank = chance(seed + 3);
        let light = 0.10 + 0.16 * rank * rank + 0.85 * rank.powi(60) + 0.32 * rank.powi(14);
        let tint = chance(seed + 4);
        let colour = Vec3::new(0.72, 0.84, 1.0).lerp(Vec3::new(1.0, 0.86, 0.68), smooth(0.45, 1.0, tint));
        // Fainter near the horizon, where there is more air.
        let air = smooth(-0.02, 0.28, way.y);
        stars.push(Star { way, colour: colour * light * air, size: 0.0011 + 0.0011 * rank.powi(20), moon: false });
    }
    stars.push(Star { way: *MOON, colour: Vec3::new(0.93, 0.91, 0.84), size: 0.0150, moon: true });
    stars
}

fn bench(mesh: &mut Mesh, place: Affine3A, wide: f32) {
    let cuts = (wide / 0.2) as u32;
    for k in 0..4 {
        let z = -0.235 + 0.127 * k as f32;
        let dip = [0.012, 0.0, 0.0, 0.006][k];
        let plank = Block::new(wide, 0.036, 0.115).round(0.012, 2).cuts(cuts, 1, 1);
        mesh.block(plank, place * at(0.0, 0.432 - dip, z), WOOD.times(between(k as u32 + 9, 0.9, 1.15)));
    }
    for k in 0..4 {
        let y = 0.555 + 0.125 * k as f32;
        let plank = Block::new(wide, 0.108, 0.030).round(0.012, 2).cuts(cuts, 1, 1);
        let lean = 0.22 + 0.02 * k as f32;
        mesh.block(
            plank,
            place * at(0.0, y, 0.235 + (y - 0.45) * lean) * Affine3A::from_rotation_x(lean),
            WOOD.times(between(k as u32 + 19, 0.9, 1.15)),
        );
    }
    for x in [-wide / 2.0 + 0.13, 0.0, wide / 2.0 - 0.13] {
        let side = |mesh: &mut Mesh, block: Block, to: Affine3A| {
            mesh.block(block.round(0.012, 2), place * to, WOOD.times(0.8));
        };
        side(mesh, Block::new(0.055, 0.41, 0.07), at(x, 0.205, -0.20));
        side(mesh, Block::new(0.055, 1.02, 0.06), at(x, 0.48, 0.265) * Affine3A::from_rotation_x(0.18));
        side(mesh, Block::new(0.050, 0.05, 0.50), at(x, 0.388, 0.0));
    }
    // Arms at both ends.
    for x in [-wide / 2.0 + 0.05, wide / 2.0 - 0.05] {
        mesh.block(Block::new(0.075, 0.032, 0.56).round(0.013, 2).cuts(1, 1, 3), place * at(x, 0.655, 0.0), WOOD);
        mesh.block(Block::new(0.05, 0.26, 0.055).round(0.012, 2), place * at(x, 0.53, -0.21), WOOD.times(0.8));
    }
}

/// A low chair of canvas between two wooden frames.
fn sling(mesh: &mut Mesh, place: Affine3A) {
    let line = |t: f32| {
        // From the front edge, down into the seat and up the back.
        let z = -0.34 + 0.86 * t;
        let y = 0.36 - 0.26 * (t * PI * 0.62).sin() + 0.80 * smooth(0.35, 1.0, t) * t;
        Vec3::new(0.0, y, z)
    };
    // Its upper side, and its under side a little lower.
    for (side, lower) in [(-1.0_f32, 0.0), (1.0, 0.006)] {
        mesh.sheet(8, 16, CANVAS, |u, v| {
            let x = (u * 2.0 - 1.0) * side;
            place.transform_point3(line(v) + Vec3::new(x * 0.27, 0.022 * x * x - lower, 0.0))
        });
    }
    let bar = |mesh: &mut Mesh, a: Vec3, b: Vec3| {
        let path = [a, (a + b) / 2.0, b].map(|p| place.transform_point3(p));
        mesh.bar(&path, |_| 0.017, 8, WOOD);
    };
    for x in [-0.29_f32, 0.29] {
        bar(mesh, Vec3::new(x, 0.0, 0.42), Vec3::new(x, 0.37, -0.36));
        bar(mesh, Vec3::new(x, 0.0, -0.18), Vec3::new(x, line(1.0).y + 0.02, 0.53));
    }
    for (y, z) in [(0.36, -0.345), (line(1.0).y, 0.525), (0.06, 0.29)] {
        bar(mesh, Vec3::new(-0.30, y, z), Vec3::new(0.30, y, z));
    }
}

fn lantern(mesh: &mut Mesh, lamps: &mut Vec<Light>, place: Affine3A) {
    mesh.block(Block::new(0.17, 0.025, 0.17).round(0.008, 2), place * at(0.0, 0.0125, 0.0), IRON);
    // Its thin parts throw no shadow: that would be too fine for the light worked out here.
    let iron = IRON.clear();
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let post = Block::new(0.014, 0.20, 0.014).round(0.004, 1);
        mesh.block(post, place * at(x * 0.070, 0.125, z * 0.070), iron);
    }
    let roof = place * Affine3A::from_rotation_y(PI / 4.0);
    mesh.turned(&[(0.112, 0.225), (0.115, 0.232), (0.035, 0.285), (0.0, 0.288)], 4, roof, iron);
    let ring: Vec<Vec3> = (0..=14)
        .map(|k| k as f32 / 14.0 * PI)
        .map(|a| place.transform_point3(Vec3::new(0.05 * a.cos(), 0.285 + 0.055 * a.sin(), 0.0)))
        .collect();
    mesh.bar(&ring, |_| 0.004, 6, iron);
    let wax = Paint::new(1.0, 0.72, 0.42).lamp(0.30).clear();
    mesh.turned(&[(0.030, 0.025), (0.030, 0.095), (0.024, 0.100), (0.0, 0.098)], 16, place, wax);
    let flame = Paint::new(1.0, 0.74, 0.38).lamp(1.0).clear();
    mesh.turned(&[(0.0, 0.102), (0.009, 0.115), (0.010, 0.128), (0.004, 0.150), (0.0, 0.158)], 12, place, flame);
    lamps.push(Light {
        at: place.transform_point3(Vec3::Y * 0.135),
        colour: Vec3::new(1.0, 0.54, 0.21) * 0.42,
        size: 0.11,
        beam: Beam::All,
    });
}

fn grass(mesh: &mut Mesh, plan: &Plan) {
    // Tufts, thick beside the deck and thinner further out. The blades are broad, so that they stay calm in the eyes.
    let mut made = 0;
    let mut seed = 5000;
    while made < 900 {
        seed += 11;
        let far = chance(seed).powf(0.9) * 10.5 + 1.8;
        let turn = chance(seed + 1) * TAU;
        let (x, z) = (far * turn.cos(), far * turn.sin());
        let (low, high) = DECK;
        let on_deck = x > low.x - 0.12 && x < high.x + 0.12 && z > low.y - 0.12 && z < high.y + 0.12;
        let on_seat = plan.rows[3..].iter().any(|b| (b.at.x - x).abs() < 1.2 && (b.at.z - z).abs() < 0.75);
        if on_deck || on_seat {
            continue;
        }
        made += 1;
        let foot = Vec3::new(x, ground(x, z) - 0.02, z);
        let tall = between(seed + 2, 0.16, 0.40);
        for blade in 0..6_u32 {
            let s = seed * 3 + blade * 17;
            let way = Quat::from_rotation_y(chance(s) * TAU);
            let from = foot + way * Vec3::X * between(s + 1, 0.0, 0.10);
            let high = tall * between(s + 2, 0.6, 1.15);
            let lean = high * between(s + 3, 0.25, 0.75);
            let wide = between(s + 4, 0.007, 0.012);
            let base = mesh.points.len() as u32;
            let tint = between(s + 5, 0.75, 1.35);
            for k in 0..=2 {
                let t = k as f32 / 2.0;
                let middle = from + Vec3::Y * high * (t - 0.22 * t * t) + way * Vec3::X * lean * t * t;
                let across = way * Vec3::Z * wide * (1.0 - 0.96 * t * t);
                let normal = (Vec3::Y + way * Vec3::X * 0.35).normalize();
                let paint = GRASS.times(tint * (1.15 + 0.7 * t)).clear();
                for side in [-1.0, 1.0] {
                    mesh.points.push(Point { at: middle + across * side, normal, uv: Vec2::new(x, z), paint });
                }
            }
            for k in 0..2 {
                let a = base + k * 2;
                // Seen from both sides.
                mesh.corners.extend([a, a + 1, a + 3, a, a + 3, a + 2, a, a + 3, a + 1, a, a + 2, a + 3]);
            }
        }
    }
}

/// A fir as it looks at night: whorls of hanging branches, one over the other.
fn fir(mesh: &mut Mesh, foot: Vec3, high: f32, seed: u32) {
    let paint = Paint::new(0.034, 0.054, 0.046).patches(0.3);
    let whorls = 7;
    for k in 0..whorls {
        let t = k as f32 / whorls as f32;
        let low = high * (0.03 + 0.89 * t);
        let top = low + high * (0.30 - 0.12 * t);
        let r = high * 0.20 * (1.0 - t).powf(0.85) + 0.05 * high * (1.0 - t);
        mesh.sheet(16, 2, paint, |u, v| {
            let turn = -u * TAU;
            let place = Vec3::new(turn.cos() * 3.0, k as f32 * 2.0, turn.sin() * 3.0 + seed as f32 * 7.0);
            let out = r * (1.0 + 0.24 * noise(place)) * (1.0 - v).powf(0.8);
            let hang = -0.05 * high * (1.0 - v).powi(3) * (0.5 + 0.5 * (turn * 7.0 + k as f32).sin());
            foot + Vec3::new(out * turn.cos(), low + (top - low) * v + hang, out * turn.sin())
        });
    }
    mesh.turned(&[(high * 0.022, 0.0), (high * 0.015, high * 0.3)], 7, Affine3A::from_translation(foot), paint);
}

/// Far hills, one behind the other, each paler with the air before it.
fn hills(mesh: &mut Mesh) {
    let layers: [(f32, f32, f32, f32, Vec3); 4] = [
        (100.0, 9.5, 8.5, 1.6, Vec3::new(0.0125, 0.0195, 0.0335)),
        (86.0, 5.0, 6.0, 2.3, Vec3::new(0.0090, 0.0142, 0.0245)),
        (70.0, 1.8, 4.0, 3.1, Vec3::new(0.0060, 0.0096, 0.0165)),
        (54.0, -1.2, 2.4, 4.3, Vec3::new(0.0036, 0.0060, 0.0098)),
    ];
    for (k, (far, high, rough, often, colour)) in layers.into_iter().enumerate() {
        let start = mesh.here();
        let paint = Paint { colour, clear: true, ..Paint::new(0.0, 0.0, 0.0) }.always(1.0);
        let ridge = |turn: f32| {
            let p = Vec3::new(turn.cos() * often, k as f32 * 7.7, turn.sin() * often);
            let trees = noise(p * 17.0) * 0.30 + noise(p * 39.0) * 0.18;
            // Lower ahead, where the screen stands, and higher to the sides.
            let sides = 1.6 * (1.0 - (-turn.sin()).max(0.0));
            high + rough * layered_noise(p, 3) + sides + trees * (k as f32 * 0.45)
        };
        mesh.sheet(300, 5, paint, |u, v| {
            let turn = u * TAU;
            let top = ridge(turn);
            Vec3::new(far * turn.cos(), -14.0 + (top + 14.0) * v.powf(0.5), far * turn.sin())
        });
        // Mist lies in the valleys between them.
        mesh.since(start, |p| {
            let mist = smooth(5.0 + high * 0.3, -7.0, p.at.y);
            p.paint.colour = p.paint.colour.lerp(Vec3::new(0.0165, 0.0245, 0.0390), mist * 0.75);
        });
    }
}

pub fn build() -> (Mesh, Lights, Vec<Star>) {
    let mut mesh = Mesh::default();
    let mut lamps = Vec::new();
    let plan = plan();

    // The ground, finer near the deck.
    let start = mesh.here();
    mesh.sheet(110, 58, GRASS, |u, v| {
        let far = 0.05 + 50.0 * v.powf(2.1);
        let turn = u * TAU;
        let (x, z) = (far * turn.cos(), far * turn.sin());
        Vec3::new(x, ground(x, z), z)
    });
    mesh.since(start, |p| {
        p.uv = Vec2::new(p.at.x, p.at.z) * 0.35;
        // It fades into the mist.
        p.paint.colour *= 1.0 + 0.14 * noise(p.at * Vec3::new(1.3, 0.0, 1.3));
        p.paint = p.paint.always(0.10 * smooth(12.0, 32.0, p.at.length()));
    });

    // The deck: boards across, each a little different, and a beam around it.
    let (low, high) = DECK;
    let wide = 0.142;
    let boards = ((high.y - low.y) / wide).round() as u32;
    for k in 0..boards {
        let z = low.y + (k as f32 + 0.5) * wide;
        mesh.block(
            Block::new(high.x - low.x, 0.030, wide - 0.007).round(0.006, 1).cuts(26, 1, 1).without(UNDER),
            at(0.0, -0.015, z),
            WOOD.times(between(k + 70, 0.78, 1.18)),
        );
    }
    let middle = (low.y + high.y) / 2.0;
    for (x, z, w, d) in [
        (0.0, low.y - 0.018, high.x - low.x + 0.07, 0.036),
        (0.0, high.y + 0.018, high.x - low.x + 0.07, 0.036),
        (low.x - 0.018, middle, 0.036, high.y - low.y),
        (high.x + 0.018, middle, 0.036, high.y - low.y),
    ] {
        let beam = Block::new(w, 0.17, d).round(0.008, 2).cut_to(0.25).without(UNDER);
        mesh.block(beam, at(x, -0.082, z), WOOD.times(0.75));
    }
    // A dark floor under the boards, so that nothing shows between them.
    let under = Vec3::new(low.x, -0.032, high.y);
    mesh.flat(under, Vec3::X * (high.x - low.x), Vec3::Z * (low.y - high.y), 0.6, WOOD.times(0.12));

    bench(&mut mesh, Affine3A::IDENTITY, 2.10);
    for row in [3, 4] {
        bench(&mut mesh, Affine3A::from_mat4(plan.rows[row].matrix()), 2.10);
    }
    for seat in [plan.seats[2], plan.seats[3]] {
        sling(&mut mesh, Affine3A::from_mat4(seat.matrix()));
    }
    // A blanket over the end of the bench, and a cushion on the boards.
    mesh.sheet(12, 34, WOOL, |u, v| {
        let line = |t: f32| {
            // Up behind the back, down its front, along the seat, and over the front edge.
            let path = [
                Vec2::new(0.415, 0.60),
                Vec2::new(0.385, 0.985),
                Vec2::new(0.335, 0.985),
                Vec2::new(0.225, 0.52),
                Vec2::new(0.16, 0.468),
                Vec2::new(-0.27, 0.462),
                Vec2::new(-0.315, 0.44),
                Vec2::new(-0.325, 0.23),
            ];
            let s = t * (path.len() - 1) as f32;
            let k = (s as usize).min(path.len() - 2);
            path[k].lerp(path[k + 1], s - k as f32)
        };
        let soft = (line((v - 0.03).max(0.0)) + line(v) + line((v + 0.03).min(1.0))) / 3.0;
        let fold = 0.006 * ((u * 3.0 + 0.4 * noise(Vec3::new(u * 3.0, v * 4.0, 2.0))) * TAU).sin();
        let x = -0.98 + 0.36 * u + 0.012 * noise(Vec3::new(v * 5.0, 0.0, 1.0));
        Vec3::new(x, soft.y + 0.006 + fold.max(0.0), soft.x)
    });
    let cushion = Block::new(0.62, 0.15, 0.62).round(0.06, 3).cuts(5, 1, 5);
    mesh.bent_block(cushion, at(0.0, 0.085, -1.45), CANVAS.times(0.8), |p| {
        let (x, z) = (p.x / 0.31, p.z / 0.31);
        Vec3::new(p.x, p.y + p.y.signum() * 0.035 * (1.0 - x * x).max(0.0) * (1.0 - z * z).max(0.0), p.z)
    });

    lantern(&mut mesh, &mut lamps, turned(-2.02, 0.0, -1.72, 0.3));
    lantern(&mut mesh, &mut lamps, turned(2.06, 0.0, -1.60, -0.2));
    lantern(&mut mesh, &mut lamps, turned(-1.42, 0.0, 0.48, 0.9));
    lantern(&mut mesh, &mut lamps, turned(1.55, ground(1.55, 3.0) + 0.02, 3.0, 0.2));
    // Flat stones up to the other benches.
    for k in 0..5 {
        let z = 1.42 + 0.72 * k as f32;
        let x = -1.35 + 0.16 * noise(Vec3::new(k as f32 * 1.7, 0.0, 0.0));
        let stone = Block::new(0.46, 0.07, 0.36).round(0.03, 2).cuts(4, 1, 4).without(UNDER);
        let grey = Paint::new(0.12, 0.12, 0.12).patches(0.8);
        mesh.bent_block(stone, turned(x, ground(x, z) + 0.005, z, k as f32), grey, |p| {
            let round = 1.0 - 0.18 * ((p.x / 0.23).powi(2) * (p.z / 0.18).powi(2));
            Vec3::new(p.x * round, p.y, p.z * round)
        });
    }

    grass(&mut mesh, &plan);
    for k in 0..28_u32 {
        // In two loose groups beside the view, and more behind.
        let turn = match k % 3 {
            0 => between(k + 300, 0.45, 1.05),
            1 => between(k + 300, 2.15, 2.75),
            _ => between(k + 300, 3.6, 5.8),
        };
        let far = between(k + 400, 19.0, 40.0);
        let (x, z) = (far * turn.cos(), -far * turn.sin());
        fir(&mut mesh, Vec3::new(x, ground(x, z) - 0.2, z), between(k + 500, 3.6, 7.8), k);
    }
    hills(&mut mesh);

    // The moon is a lamp very far away.
    let away = 200.0;
    let still = vec![Light {
        at: *MOON * away,
        colour: Vec3::new(0.55, 0.70, 1.0) * 0.17 * away * away,
        size: 5.0,
        beam: Beam::All,
    }];
    let lights = Lights { lamps, still, sky, screen: (Vec3::new(0.0, 2.9, -9.0), 4.6, 2.55) };
    (mesh, lights, stars())
}
