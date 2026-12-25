//! A small dark theatre: five rows of velvet seats on low steps, walls of fluted walnut and cloth with brass lights,
//! heavy curtains at the sides of the screen, and a ceiling of hanging sails.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Affine3A, Quat, Vec3};

use super::bake::{Beam, Light, Lights};
use super::shape::{BACK, Block, FRONT, LEFT, Mesh, Paint, RIGHT, TOP, UNDER, at, between, noise, smooth};
use super::{Plan, Star};
use crate::space::Pose;

const ROWS: i32 = 5;
const PITCH: f32 = 1.18;
const STEP: f32 = 0.34;
/// From one seat to the next, and how many there are to each side of the middle one.
const NEXT: f32 = 0.66;
const SIDE: i32 = 6;
const WALL: f32 = 6.3;
const SCREEN_WALL: f32 = -8.7;
const BACK_WALL: f32 = 5.6;
const CEILING: f32 = 5.9;
const PIT: f32 = -1.45;

const VELVET: Paint = Paint::new(0.31, 0.036, 0.040).cloth(0.55).patches(0.35);
const CARPET: Paint = Paint::new(0.095, 0.062, 0.070).cloth(1.0).patches(0.5);
const WALNUT: Paint = Paint::new(0.200, 0.095, 0.044).wood(0.8).gloss(0.16);
const DARK_WOOD: Paint = Paint::new(0.085, 0.044, 0.026).wood(0.6).gloss(0.3);
const WALL_CLOTH: Paint = Paint::new(0.125, 0.076, 0.062).cloth(0.7).patches(0.4);
const BRASS: Paint = Paint::new(0.52, 0.32, 0.12).gloss(0.5);
const BLACK: Paint = Paint::new(0.012, 0.011, 0.013).cloth(0.4);
const SAIL: Paint = Paint::new(0.27, 0.215, 0.18).cloth(0.3).patches(0.3);

fn row_z(row: i32) -> f32 {
    (row - 2) as f32 * PITCH
}

fn row_y(row: i32) -> f32 {
    (row - 2) as f32 * STEP
}

/// How high the floor is somewhere along the room.
fn floor_at(z: f32) -> f32 {
    let front = row_z(0) - 0.70;
    if z < front {
        let down = (front - z) / (front - SCREEN_WALL);
        return row_y(0) + (PIT - row_y(0)) * down;
    }
    let row = ((z - front) / PITCH).floor().min((ROWS - 1) as f32);
    row_y(row as i32)
}

pub fn plan() -> Plan {
    let rows: Vec<Pose> = (0..ROWS).map(|r| Pose::new(Vec3::new(0.0, row_y(r), row_z(r)), Quat::IDENTITY)).collect();
    // Beside the person and behind them first; in front only where it isn't between them and the screen.
    let near = [(-1, 2), (1, 2), (-2, 2), (2, 2), (-1, 3), (1, 3), (0, 3), (-3, 2), (3, 2), (-4, 1), (4, 1), (-2, 3)];
    let seats = near
        .iter()
        .map(|&(x, row)| Pose::new(Vec3::new(x as f32 * NEXT, row_y(row), row_z(row)), Quat::IDENTITY))
        .collect();
    Plan {
        seat: rows[2],
        screen_near: 7.0,
        screen_least: 4.5,
        screen_far: 8.3,
        screen_high: 1.8,
        widest: 9.2,
        lowest: (-0.03, -0.56),
        seats,
        rows,
        headrest: Vec3::new(0.0, 1.125, 0.36),
    }
}

/// One seat about its place on the floor, without its arms.
fn seat() -> Mesh {
    let mut mesh = Mesh::default();
    // The cushion: fuller in the middle, and rounded down at the front.
    let cushion = Block::new(0.56, 0.17, 0.54).round(0.055, 1).cuts(3, 1, 3).without(UNDER);
    mesh.bent_block(cushion, at(0.0, 0.415, -0.06) * Affine3A::from_rotation_x(0.07), VELVET, |p| {
        let (x, z) = (p.x / 0.28, p.z / 0.27);
        let full = (1.0 - x * x).max(0.0) * (1.0 - z * z).max(0.0);
        Vec3::new(p.x, p.y + if p.y > 0.0 { 0.030 * full } else { 0.0 }, p.z)
    });
    // The back leans and wraps a little about who sits in it.
    let back = Block::new(0.58, 0.74, 0.15).round(0.06, 2).cuts(2, 4, 1).without(UNDER);
    mesh.bent_block(back, at(0.0, 0.76, 0.285) * Affine3A::from_rotation_x(0.20), VELVET, |p| {
        let (x, y) = (p.x / 0.29, p.y / 0.37);
        let mut out = p;
        out.z -= 0.035 * x * x;
        if p.z < 0.0 {
            // Fuller at the small of the back and at the head, with a soft fold between.
            let low = (-((y + 0.45) / 0.40).powi(2)).exp();
            let head = (-((y - 0.68) / 0.26).powi(2)).exp();
            out.z -= (0.030 * low + 0.034 * head) * (1.0 - x * x * 0.8).max(0.0);
        }
        // Narrower at the top.
        out.x *= 1.0 - 0.10 * smooth(0.2, 1.0, y);
        out
    });
    // A dark shell behind it, and the foot.
    mesh.bent_block(
        Block::new(0.54, 0.60, 0.05).round(0.02, 1).cuts(2, 1, 1).without(UNDER | BACK),
        at(0.0, 0.69, 0.372) * Affine3A::from_rotation_x(0.20),
        DARK_WOOD.times(1.25).gloss(0.08),
        |p| Vec3::new(p.x * (1.0 - 0.12 * smooth(-0.1, 0.33, p.y)), p.y, p.z - 0.4 * p.x * p.x),
    );
    mesh.block(Block::new(0.30, 0.34, 0.34).round(0.03, 1).without(UNDER | TOP), at(0.0, 0.17, 0.02), BLACK.times(2.6));
    mesh
}

/// The arm between two seats: a slim side with a padded top.
fn arm() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.block(
        Block::new(0.060, 0.58, 0.44).round(0.022, 1).without(UNDER | TOP),
        at(0.0, 0.29, 0.02),
        BLACK.times(3.2),
    );
    let top = Block::new(0.090, 0.055, 0.50).round(0.022, 1).cuts(1, 1, 2);
    mesh.bent_block(top, at(0.0, 0.60, -0.02), DARK_WOOD.gloss(0.35), |p| {
        Vec3::new(p.x, p.y - 0.10 * (p.z.min(-0.08) + 0.08).powi(2) / 0.17, p.z)
    });
    mesh
}

/// Cloth that hangs in folds, from `from` to `to` along x, seen from +z.
fn drape(mesh: &mut Mesh, from: Vec3, to: Vec3, low: f32, seed: u32, paint: Paint) {
    let wide = (to - from).length();
    let along = (to - from) / wide;
    let out = along.cross(Vec3::Y);
    let folds = (wide / 0.21).round();
    let start = mesh.here();
    mesh.sheet((folds * 8.0) as u32, 14, paint, |u, v| {
        // The folds wander, open towards the floor, and are gathered at the top.
        let wander = 0.32 * noise(Vec3::new(u * folds * 0.45, v * 0.7, seed as f32 * 3.1));
        let phase = (u * folds + wander) * TAU;
        let deep = 0.085 - 0.030 * v + 0.022 * noise(Vec3::new(u * folds * 0.7, 9.0, seed as f32));
        let fold = phase.sin() * deep + (phase * 2.0 + 0.8).sin() * 0.010;
        let high = low + (from.y - low) * v;
        from + along * (u * wide) + out * (fold + 0.09) + Vec3::Y * (high - from.y)
    });
    // It is darker inside a fold, finer than the points of its light can say.
    mesh.since(start, |p| {
        let deep = (p.at - from).dot(out) - 0.09;
        p.paint.colour *= 0.55 + 0.45 * smooth(-0.08, 0.05, deep);
    });
}

/// Upright half-round ribs side by side, on a wall that starts at `corner` and runs along `along`.
fn flutes(mesh: &mut Mesh, corner: Vec3, along: Vec3, wide: f32, tall: f32, paint: Paint) {
    let out = along.cross(Vec3::Y);
    let ribs = (wide / 0.125).round();
    let start = mesh.here();
    mesh.sheet((ribs * 5.0) as u32, (tall / 0.42) as u32, paint, |u, v| {
        let across = (u * ribs).fract();
        let across = if u >= 1.0 { 1.0 } else { across };
        let bulge = (1.0 - (2.0 * across - 1.0).powi(2)).max(0.0).sqrt();
        corner + along * (u * wide) + Vec3::Y * (v * tall) + out * (0.012 + bulge * 0.036)
    });
    mesh.since(start, |p| {
        let here = (p.at - corner).dot(along) / wide * ribs;
        let (rib, across) = (here.floor(), here.fract());
        let edge = (2.0 * across - 1.0).abs();
        p.paint.colour *= (1.0 - 0.55 * edge.powi(4)) * between(rib as u32 + 50, 0.88, 1.10);
        // The grain runs up the wall, each rib from another board.
        p.uv = glam::Vec2::new(p.uv.y, p.uv.x) + glam::Vec2::splat(rib * 0.37);
    });
}

fn sconce(mesh: &mut Mesh, lights: &mut Vec<Light>, on: Vec3, out: Vec3) {
    let place = Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, out), on);
    mesh.block(Block::new(0.12, 0.44, 0.02).round(0.01, 2), place * at(0.0, 0.0, 0.012), BRASS);
    // A half shell of brass, open above and below.
    let mut shell = Mesh::default();
    shell.sheet(14, 1, BRASS.clear(), |u, v| {
        let angle = (u - 0.5) * PI;
        Vec3::new(0.075 * angle.sin(), (v - 0.5) * 0.34, 0.03 + 0.085 * angle.cos())
    });
    mesh.add(&shell, place);
    let warm = Paint::new(1.0, 0.66, 0.34).lamp(1.0).clear();
    for (y, up) in [(0.165, 1.0), (-0.165, -1.0)] {
        let mut glass = Mesh::default();
        glass.sheet(8, 1, warm, |u, v| {
            let angle = (0.5 - u) * PI * up;
            Vec3::new(0.07 * v * angle.sin(), y, 0.03 + 0.08 * v * angle.cos())
        });
        mesh.add(&glass, place);
        let colour = Vec3::new(1.0, 0.60, 0.28);
        lights.push(Light {
            at: on + out * 0.20 + Vec3::Y * (y + 0.05 * up),
            colour: colour * 1.5,
            size: 0.26,
            beam: Beam::Cone { along: Vec3::Y * up, whole: 0.97, none: 0.05 },
        });
    }
    lights.push(Light { at: on + out * 0.45, colour: Vec3::new(1.0, 0.62, 0.32) * 0.75, size: 0.45, beam: Beam::All });
}

pub fn build() -> (Mesh, Lights, Vec<Star>) {
    let mut mesh = Mesh::default();
    let (mut lamps, mut still) = (Vec::new(), Vec::new());

    // The floor, step by step, with a soft edge on each.
    let front = row_z(0) - 0.70;
    let from = Vec3::new(-WALL, PIT, SCREEN_WALL);
    let to = Vec3::new(-WALL, row_y(0), front);
    mesh.flat(to, Vec3::X * 2.0 * WALL, from - to, 0.28, CARPET);
    for row in 0..ROWS {
        let z = front + row as f32 * PITCH;
        let end = if row == ROWS - 1 { BACK_WALL } else { z + PITCH };
        let y = row_y(row);
        let long = Vec3::X * 2.0 * WALL;
        mesh.flat(Vec3::new(-WALL, y, end), long, Vec3::Z * (z + 0.02 - end), 0.17, CARPET);
        if row > 0 {
            mesh.flat(Vec3::new(WALL, y - STEP, z), -long, Vec3::Y * (STEP - 0.02), 0.2, CARPET.times(0.9));
            // The nosing: a rounded strip.
            mesh.sheet(40, 3, DARK_WOOD.gloss(0.15), |u, v| {
                let angle = v * FRAC_PI_2;
                Vec3::new((1.0 - u * 2.0) * WALL, y - 0.02 + 0.021 * angle.sin(), z + 0.02 - 0.021 * angle.cos())
            });
            // Small lights in the steps, along both aisles.
            for x in [-5.75, -5.05, 5.05, 5.75] {
                let warm = Paint::new(1.0, 0.62, 0.30).always(0.30).clear();
                mesh.block(Block::new(0.15, 0.020, 0.012).round(0.005, 1), at(x, y - 0.075, z), warm);
                still.push(Light {
                    at: Vec3::new(x, y - 0.075, z - 0.05),
                    colour: Vec3::new(1.0, 0.56, 0.25) * 0.016,
                    size: 0.09,
                    beam: Beam::Cone { along: Vec3::new(0.0, -0.45, -0.9).normalize(), whole: 0.9, none: 0.0 },
                });
            }
        }
    }

    // The seats.
    let (seat, arm) = (seat(), arm());
    for row in 0..ROWS {
        for k in -SIDE..=SIDE {
            let place = at(k as f32 * NEXT, row_y(row), row_z(row));
            let start = mesh.here();
            mesh.add(&seat, place);
            let worn = between((row * 40 + k + 20) as u32, 0.90, 1.08);
            mesh.since(start, |p| p.paint.colour *= worn);
        }
        for k in -SIDE..=SIDE + 1 {
            mesh.add(&arm, at((k as f32 - 0.5) * NEXT, row_y(row), row_z(row)));
        }
    }

    // The side walls: cloth, with panels of fluted walnut and a light between each two.
    let long = BACK_WALL - SCREEN_WALL;
    for side in [-1.0_f32, 1.0] {
        let x = side * WALL;
        let start = Vec3::new(x, PIT, if side > 0.0 { SCREEN_WALL } else { BACK_WALL });
        let along = Vec3::Z * side * long;
        mesh.flat(start, along, Vec3::Y * (CEILING - PIT), 0.45, WALL_CLOTH);
        let out = Vec3::X * -side;
        let run = along.normalize();
        for bay in 0..5 {
            let middle = -5.95 + bay as f32 * 2.45;
            let wide = 1.50;
            let low = floor_at(middle - wide / 2.0).max(floor_at(middle + wide / 2.0)) + 0.50;
            let corner = Vec3::new(x, low, middle) - run * (wide / 2.0) + out * 0.03;
            let tall = 4.75 - low;
            flutes(&mut mesh, corner, run, wide, tall, WALNUT);
            // A frame about it.
            let place = |a: f32, y: f32| corner + run * a + Vec3::Y * y;
            for (at_, size) in [
                (place(wide / 2.0, -0.03), Vec3::new(0.09, 0.06, wide + 0.12)),
                (place(wide / 2.0, tall + 0.03), Vec3::new(0.09, 0.06, wide + 0.12)),
                (place(-0.03, tall / 2.0), Vec3::new(0.09, tall, 0.06)),
                (place(wide + 0.03, tall / 2.0), Vec3::new(0.09, tall, 0.06)),
            ] {
                let block = Block { size, ..Block::new(1.0, 1.0, 1.0) }.round(0.015, 1).cut_to(0.8);
                let hidden = if side > 0.0 { RIGHT } else { LEFT };
                mesh.block(block.without(hidden), Affine3A::from_translation(at_), DARK_WOOD);
            }
            if bay < 4 {
                let z = middle + 2.45 / 2.0;
                // The wall behind it is finer, for the light on it.
                let strip = Vec3::new(x, floor_at(z), z) - run * 0.46 + out * 0.004;
                mesh.flat(strip, run * 0.92, Vec3::Y * (CEILING - 0.02 - strip.y), 0.105, WALL_CLOTH);
                sconce(&mut mesh, &mut lamps, Vec3::new(x, floor_at(z) + 2.15, z), out);
            }
        }
        // The skirting follows the steps.
        for row in 0..ROWS {
            let z0 = front + row as f32 * PITCH;
            let z1 = if row == ROWS - 1 { BACK_WALL } else { z0 + PITCH };
            let y = row_y(row);
            mesh.block(
                Block::new(0.05, 0.18, z1 - z0).round(0.014, 2).cuts(1, 1, 4).without(UNDER),
                at(x - side * 0.02, y + 0.09, (z0 + z1) / 2.0),
                DARK_WOOD,
            );
        }
    }

    // The wall behind the seats, with the doors, and the small window the light would come from.
    let back = Vec3::new(WALL, PIT, BACK_WALL);
    mesh.flat(back, Vec3::X * -2.0 * WALL, Vec3::Y * (CEILING - PIT), 0.25, WALL_CLOTH);
    let floor = row_y(ROWS - 1);
    for x in [-3.15, 3.15] {
        flutes(&mut mesh, Vec3::new(x + 1.45, floor + 0.45, BACK_WALL - 0.03), Vec3::NEG_X, 2.9, 3.75, WALNUT);
    }
    for x in [-5.45_f32, 5.45] {
        for half in [-1.0_f32, 1.0] {
            let place = at(x + half * 0.42, floor + 1.08, BACK_WALL - 0.03);
            mesh.block(Block::new(0.82, 2.16, 0.06).round(0.012, 2).cut_to(0.3).without(FRONT), place, DARK_WOOD);
            for (y, tall) in [(0.42, 1.0), (-0.62, 0.62)] {
                mesh.block(
                    Block::new(0.56, tall, 0.03).round(0.014, 2).without(FRONT),
                    place * at(0.0, y, -0.03),
                    DARK_WOOD.times(1.5),
                );
            }
            mesh.block(Block::new(0.025, 0.42, 0.03).round(0.012, 2), place * at(-half * 0.34, 0.0, -0.07), BRASS);
        }
        lamps.push(Light {
            at: Vec3::new(x, floor + 2.75, BACK_WALL - 0.60),
            colour: Vec3::new(1.0, 0.62, 0.32) * 1.5,
            size: 0.6,
            beam: Beam::Cone { along: Vec3::NEG_Y, whole: 0.95, none: 0.0 },
        });
    }
    mesh.block(
        Block::new(0.86, 0.46, 0.08).round(0.02, 2).without(FRONT),
        at(0.0, floor + 2.95, BACK_WALL - 0.04),
        DARK_WOOD,
    );
    let pane = Paint::new(0.35, 0.42, 0.55).always(0.05).gloss(0.4);
    mesh.block(Block::new(0.66, 0.28, 0.02).without(FRONT), at(0.0, floor + 2.95, BACK_WALL - 0.085), pane);

    // The plinth a television stands on (`tv/place.rs`), low and dark walnut with a brass edge.
    let (top, wide) = crate::tv::PLINTH;
    let foot = floor_at(top.z - wide.y / 2.0);
    let high = top.y - foot;
    mesh.block(Block::new(wide.x, high, wide.y).round(0.02, 2).without(UNDER), at(top.x, top.y - high / 2.0, top.z), WALNUT);
    mesh.block(Block::new(wide.x + 0.02, 0.025, wide.y + 0.02).round(0.01, 1), at(top.x, top.y - 0.05, top.z), BRASS);

    // The wall behind the screen, and a low stage under it.
    let wall = Vec3::new(-WALL, PIT - 0.1, SCREEN_WALL);
    mesh.flat(wall, Vec3::X * 2.0 * WALL, Vec3::Y * (CEILING - PIT + 0.1), 0.3, BLACK);
    mesh.bent_block(
        Block::new(2.0 * WALL, 0.34, 1.2).round(0.05, 3).cuts(44, 1, 5).without(UNDER | LEFT | RIGHT | BACK),
        at(0.0, PIT + 0.17, SCREEN_WALL + 0.4),
        DARK_WOOD.gloss(0.45),
        |p| Vec3::new(p.x, p.y, p.z + if p.z > 0.0 { 0.45 * (1.0 - (p.x / WALL).powi(2)) } else { 0.0 }),
    );

    // The curtains at the sides, and the short one above.
    let high = CEILING - 0.05;
    let red = VELVET.times(0.85);
    for side in [-1.0_f32, 1.0] {
        let (inner, outer) = (side * 4.85, side * (WALL + 0.02));
        let (a, b) = if side < 0.0 { (outer, inner) } else { (inner, outer) };
        let z = SCREEN_WALL + 0.55;
        let forward = |x: f32| z + 0.35 * smooth(4.8, 6.3, x.abs());
        drape(
            &mut mesh,
            Vec3::new(a, high, forward(a)),
            Vec3::new(b, high, forward(b)),
            PIT + 0.33,
            if side < 0.0 { 3 } else { 8 },
            red,
        );
    }
    let start = mesh.here();
    let swags = 7.0;
    mesh.sheet(168, 12, red, |u, v| {
        let x = (u * 2.0 - 1.0) * (WALL + 0.02);
        let part = (u * swags).fract();
        let hang = (part * PI).sin().max(0.0).powf(0.6);
        let low = 4.92 - 0.16 * hang;
        let y = low + (CEILING - low) * v;
        // Each piece hangs in arcs that are deepest in its middle.
        let fold = ((v * 5.5 - hang * 0.9) * TAU).sin() * 0.030 * (1.0 - v) + 0.07 * hang * (1.0 - v);
        Vec3::new(x, y, SCREEN_WALL + 1.0 + fold)
    });
    mesh.since(start, |p| {
        let part = ((p.at.x / (WALL + 0.02) + 1.0) / 2.0 * swags).fract();
        p.paint.colour *= 0.6 + 0.4 * smooth(0.0, 0.18, part.min(1.0 - part));
    });

    // The ceiling is nearly black; under it hang four wide sails with light behind them.
    mesh.flat(
        Vec3::new(-WALL, CEILING, SCREEN_WALL),
        Vec3::X * 2.0 * WALL,
        Vec3::Z * long,
        0.3,
        Paint::new(0.055, 0.045, 0.048).patches(0.3),
    );
    for sail in 0..4 {
        let z = -5.6 + sail as f32 * 2.9;
        let y = 5.02 + 0.05 * sail as f32;
        mesh.bent_block(
            Block::new(9.6, 0.07, 2.25).round(0.034, 1).cuts(24, 1, 6),
            at(0.0, y, z) * Affine3A::from_rotation_x(-0.05),
            SAIL,
            |p| {
                let (x, z) = (p.x / 4.8, p.z / 1.12);
                Vec3::new(p.x, p.y + 0.22 * x * x + 0.10 * z * z - 0.10, p.z)
            },
        );
        for x in [-4.6, -1.6, 1.6, 4.6] {
            lamps.push(Light {
                at: Vec3::new(x, y + 0.28, z + 1.45),
                colour: Vec3::new(1.0, 0.60, 0.30) * 0.75,
                size: 0.35,
                beam: Beam::All,
            });
        }
    }

    let lights = Lights { lamps, still, sky: |_| Vec3::ZERO, screen: (Vec3::new(0.0, 1.8, -7.0), 4.2, 2.36) };
    (mesh, lights, Vec::new())
}
