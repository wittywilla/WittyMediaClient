//! The rooms, all drawn by us: made of simple shapes when they are first needed, so there is no file to load.

use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::space::Pose;

mod bake;
mod living;
mod night;
mod shape;
mod theatre;

pub(crate) use shape::{Mesh, Paint, Point, chance, smooth};

/// Where the person sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A small dark theatre with rows of seats.
    #[default]
    Theatre,
    /// A living room in the evening, with a sofa, a lamp and a window.
    Living,
    /// A quiet hill under the stars.
    Night,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Theatre, Self::Living, Self::Night];

    pub const fn words(self) -> &'static str {
        match self {
            Self::Theatre => "Dark theatre",
            Self::Living => "Living room",
            Self::Night => "Night sky",
        }
    }
}

/// How high the eyes are over the floor, for somebody sitting.
pub const EYES: f32 = 1.15;

/// Where things go in a room. Its origin is the floor under the middle seat, with the screen towards -z.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The person's own seat: the middle one of `rows`.
    pub seat: Pose,
    /// How far from the middle seat's eyes the screen stands when nobody chose otherwise.
    pub screen_near: f32,
    /// How far it can stand before it is in the wall.
    pub screen_far: f32,
    /// How high its middle is over the origin.
    pub screen_high: f32,
    /// How wide it can be, in metres.
    pub widest: f32,
    /// Seats for the others, the nearest to the person first. Every one is a seat that is in the room already.
    pub seats: Vec<Pose>,
    /// The seats the person can choose: 0 is nearest to the screen, 2 is the middle. Each is the floor under the seat, turned to the
    /// screen; the eyes are [`EYES`] above it.
    pub rows: Vec<Pose>,
    /// Where a seat's own small light is, seen from its place on the floor.
    pub headrest: Vec3,
}

pub fn plan(kind: Kind) -> &'static Plan {
    static PLANS: LazyLock<[Plan; 3]> = LazyLock::new(|| [theatre::plan(), living::plan(), night::plan()]);
    match kind {
        Kind::Theatre => &PLANS[0],
        Kind::Living => &PLANS[1],
        Kind::Night => &PLANS[2],
    }
}

/// A seat on the floor at a place, turned towards the middle of the screen.
fn seat(x: f32, y: f32, z: f32, screen: f32) -> Pose {
    Pose::new(Vec3::new(x, y, z), Quat::from_rotation_y(x.atan2(z + screen) * 0.8))
}

/// A point of a room as the graphics card has it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub at: [f32; 3],
    pub uv: [f32; 2],
    /// The last is its own light that is always there.
    pub normal: [i8; 4],
    /// As square roots, which keeps the dark ones apart. The last is its own light with the lamps up.
    pub colour: [u8; 4],
    /// The lamps' light, as square roots of a quarter. The last is how open it is.
    pub lamps: [u8; 4],
    /// The light that is always there. The last is how much of the film's light comes back from the room.
    pub still: [u8; 4],
    /// How much it sees of the film's left, middle and right.
    pub film: [u8; 4],
    /// Cloth, wood, patches, gloss.
    pub grain: [u8; 4],
}

impl Vertex {
    pub(crate) fn new(point: &shape::Point, lit: &bake::Lit) -> Self {
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let root = |x: f32, most: f32| byte((x.max(0.0) / most).sqrt());
        let light = |c: Vec3, last: f32| [root(c.x, 4.0), root(c.y, 4.0), root(c.z, 4.0), last as u8];
        let paint = &point.paint;
        let n = (point.normal * 127.0).round();
        Self {
            at: point.at.to_array(),
            uv: point.uv.to_array(),
            normal: [n.x as i8, n.y as i8, n.z as i8, (paint.always.clamp(0.0, 1.0) * 127.0) as i8],
            colour: [
                root(paint.colour.x, 1.0),
                root(paint.colour.y, 1.0),
                root(paint.colour.z, 1.0),
                byte(paint.lamp),
            ],
            lamps: light(lit.lamps, f32::from(byte(lit.open))),
            still: light(lit.still, f32::from(root(lit.back, 1.0))),
            film: [byte(lit.film[0]), byte(lit.film[1]), byte(lit.film[2]), 0],
            grain: [byte(paint.cloth), byte(paint.wood), byte(paint.patches), byte(paint.gloss)],
        }
    }
}

/// The points of something that is carried about, and so has no light worked out for its place.
pub(crate) fn loose(mesh: &Mesh) -> Vec<Vertex> {
    let lit = bake::Lit { film: [1.0; 3], open: 1.0, ..Default::default() };
    mesh.points.iter().map(|point| Vertex::new(point, &lit)).collect()
}

/// Something in the sky, as small as a star or as large as the moon.
#[derive(Clone, Copy, Debug)]
pub struct Star {
    /// Which way it is.
    pub way: Vec3,
    pub colour: Vec3,
    /// Its radius in radians. A star is a soft dot; the moon has an edge.
    pub size: f32,
    pub moon: bool,
}

/// The light from every side, equirectangular with -z in the middle, as half floats: it is dark, and eight bits would show
/// as bands.
pub struct Sky {
    pub size: (u32, u32),
    pub light: Vec<[u16; 4]>,
}

impl Sky {
    fn new(wide: u32, from: fn(Vec3) -> Vec3) -> Self {
        let size = (wide, wide / 2);
        let light = bake::spread_out((size.0 * size.1) as usize, |k| {
            let (x, y) = (k as u32 % size.0, k as u32 / size.0);
            let turn = ((x as f32 + 0.5) / size.0 as f32 - 0.5) * std::f32::consts::TAU;
            let rise = (0.5 - (y as f32 + 0.5) / size.1 as f32) * std::f32::consts::PI;
            let light = from(Vec3::new(turn.sin() * rise.cos(), rise.sin(), -turn.cos() * rise.cos()));
            [half(light.x), half(light.y), half(light.z), half(1.0)]
        });
        Self { size, light }
    }
}

/// A half float, for light: never below 0 and never huge.
fn half(x: f32) -> u16 {
    let bits = x.clamp(0.0, 1000.0).to_bits();
    let power = (bits >> 23) as i32 - 112;
    if power <= 0 { 0 } else { ((power as u32) << 10 | (bits & 0x007f_ffff) >> 13) as u16 }
}

/// A room, ready to be handed to the graphics card.
pub struct Room {
    pub vertices: Vec<Vertex>,
    pub corners: Vec<u32>,
    /// What is seen where there is no wall.
    pub sky: Option<Sky>,
    pub stars: Vec<Star>,
}

/// Builds a room and works out its light. It takes a moment, so not on the thread that draws.
pub fn build(kind: Kind) -> Room {
    let (mesh, lights, stars) = match kind {
        Kind::Theatre => theatre::build(),
        Kind::Living => living::build(),
        Kind::Night => night::build(),
    };
    let lit = bake::bake(&mesh, &lights);
    let sky = match kind {
        Kind::Theatre => None,
        Kind::Living => Some(Sky::new(512, living::sky)),
        Kind::Night => Some(Sky::new(1536, night::sky)),
    };
    let vertices = mesh.points.iter().zip(&lit).map(|(point, lit)| Vertex::new(point, lit)).collect();
    Room { vertices, corners: mesh.corners, sky, stars }
}
