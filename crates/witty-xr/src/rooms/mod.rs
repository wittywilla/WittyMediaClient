//! The rooms, all drawn by us: made of simple shapes, with their light worked out ahead and kept in files (`stored.rs`).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::space::Pose;

mod bake;
mod fewer;
mod living;
mod night;
mod shape;
mod stored;
mod theatre;

pub(crate) use shape::{Mesh, Paint, Point, chance, smooth};
pub use stored::pack;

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
            Self::Theatre => "Dark theater",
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
    /// How near and how far it can stand: in front of the first seat, and before the wall.
    pub screen_least: f32,
    pub screen_far: f32,
    /// How high its middle is over the origin.
    pub screen_high: f32,
    /// How wide it can be, in metres.
    pub widest: f32,
    /// How low its lower edge can be over the origin with nothing before it, from any of `rows`: at `screen_least`, and from
    /// `screen_near` on.
    pub lowest: (f32, f32),
    /// Seats for the others, the nearest to the person first. Every one is a seat that is in the room already.
    pub seats: Vec<Pose>,
    /// The seats the person can choose: 0 is nearest to the screen, 2 is the middle. Each is the floor under the seat, turned to the
    /// screen; the eyes are [`EYES`] above it.
    pub rows: Vec<Pose>,
    /// Where a seat's own small light is, seen from its place on the floor.
    pub headrest: Vec3,
}

impl Plan {
    /// A screen of this size this far away, made to fit: as large as it was, or as it can be with all of it seen over the
    /// seats in front, since the subtitles are along its lower edge. Its middle is at `screen_high`.
    pub fn fit(&self, size: Vec2, distance: f32) -> (Vec2, f32) {
        let distance = distance.clamp(self.screen_least, self.screen_far);
        let along = ((distance - self.screen_least) / (self.screen_near - self.screen_least)).clamp(0.0, 1.0);
        let low = self.lowest.0 + (self.lowest.1 - self.lowest.0) * along;
        let tallest = 2.0 * (self.screen_high - low);
        // A very wide one that is bent would come round beside the seats in front.
        let widest = self.widest.min(1.35 * distance);
        (size * (widest / size.x).min(tallest / size.y).min(1.0), distance)
    }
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
            colour: [root(paint.colour.x, 1.0), root(paint.colour.y, 1.0), root(paint.colour.z, 1.0), byte(paint.lamp)],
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

/// A piece of a room, so that what isn't before the person needn't be drawn. Those beside each other follow each other in
/// `corners`.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub corners: (u32, u32),
    pub least: Vec3,
    pub most: Vec3,
}

/// Which piece a triangle is in, by its middle: squares of the floor, and further out sides of the sky.
fn part_of(middle: Vec3) -> (i32, i32) {
    const WIDE: f32 = 3.0;
    if middle.x.abs().max(middle.z.abs()) > 13.5 {
        let turn = middle.x.atan2(middle.z) / std::f32::consts::TAU + 0.5;
        return (i32::MAX, (turn * 16.0) as i32);
    }
    ((middle.z / WIDE).round() as i32, (middle.x / WIDE).round() as i32)
}

/// Puts the triangles in order by their piece, and the points in the order they are asked for.
fn cut(points: &[Vertex], corners: &[u32]) -> (Vec<Vertex>, Vec<u32>, Vec<Part>) {
    let mut pieces: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
    let at = |k: u32| Vec3::from_array(points[k as usize].at);
    for three in corners.as_chunks::<3>().0 {
        pieces.entry(part_of((at(three[0]) + at(three[1]) + at(three[2])) / 3.0)).or_default().extend(three);
    }
    let (mut vertices, mut ordered) = (Vec::with_capacity(points.len()), Vec::with_capacity(corners.len()));
    let mut parts = Vec::with_capacity(pieces.len());
    let mut now = vec![u32::MAX; points.len()];
    for piece in pieces.into_values() {
        let first = ordered.len() as u32;
        let (mut least, mut most) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for k in piece {
            least = least.min(at(k));
            most = most.max(at(k));
            if now[k as usize] == u32::MAX {
                now[k as usize] = vertices.len() as u32;
                vertices.push(points[k as usize]);
            }
            ordered.push(now[k as usize]);
        }
        parts.push(Part { corners: (first, ordered.len() as u32), least, most });
    }
    (vertices, ordered, parts)
}

/// A room, ready to be handed to the graphics card.
pub struct Room {
    pub vertices: Vec<Vertex>,
    pub corners: Vec<u32>,
    pub parts: Vec<Part>,
    /// What is seen where there is no wall.
    pub sky: Option<Sky>,
    pub stars: Vec<Star>,
}

/// The room, from its file. `light`: with half the triangles, for a phone's chip. Not on the thread that draws, all the same.
pub fn load(kind: Kind, light: bool) -> Room {
    stored::load(kind, light).unwrap_or_else(|| {
        log::warn!("The room {kind:?} has no file that can be read, and is built here");
        build(kind)
    })
}

/// Builds a room and works out its light, in a hurry. A computer needs seconds for it, and a headset much longer.
fn build(kind: Kind) -> Room {
    let (mesh, lights, stars) = shapes(kind);
    let points = points(&mesh, &bake::bake(&mesh, &lights, bake::Care::QUICK));
    let (vertices, corners, parts) = cut(&points, &mesh.corners);
    Room { vertices, corners, parts, sky: sky(kind), stars }
}

fn points(mesh: &Mesh, lit: &[bake::Lit]) -> Vec<Vertex> {
    mesh.points.iter().zip(lit).map(|(point, lit)| Vertex::new(point, lit)).collect()
}

fn sky(kind: Kind) -> Option<Sky> {
    match kind {
        Kind::Theatre => None,
        Kind::Living => Some(Sky::new(512, living::sky)),
        Kind::Night => Some(Sky::new(1024, night::sky)),
    }
}

fn shapes(kind: Kind) -> (Mesh, bake::Lights, Vec<Star>) {
    let (mut mesh, lights, stars) = match kind {
        Kind::Theatre => theatre::build(),
        Kind::Living => living::build(),
        Kind::Night => night::build(),
    };
    // Where a sheet runs together in a point, some of its triangles are nothing.
    let flat = |three: &[u32; 3]| {
        let [a, b, c] = three.map(|k| mesh.points[k as usize].at);
        a == b || b == c || c == a
    };
    mesh.corners = mesh.corners.as_chunks::<3>().0.iter().filter(|three| !flat(three)).flatten().copied().collect();
    (mesh, lights, stars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::Shape;

    /// The subtitles are along the screen's lower edge: from none of the person's seats may a seat, a lamp or a blade of
    /// grass be before any part of it, however large, near, tall or bent it is, and also with the head a little lower or to
    /// a side.
    #[test]
    fn nothing_covers_the_screen() {
        let mut wrong = Vec::new();
        for kind in Kind::ALL {
            let (plan, tree) = (plan(kind), bake::Tree::new(&shapes(kind).0, true));
            let mut covered = Vec::new();
            for (row, seat) in plan.rows.iter().enumerate() {
                for aspect in [2.39, 16.0 / 9.0, 4.0 / 3.0, 1.0, 9.0 / 16.0] {
                    for along in [0.0, 0.3, 0.6, 1.0] {
                        let far = plan.screen_least + (plan.screen_far - plan.screen_least) * along;
                        let (size, far) = plan.fit(Vec2::new(40.0, 40.0 / aspect), far);
                        for radius in [f32::INFINITY, 4.0 * far, far] {
                            let shape = Shape::Panel { size, radius };
                            for head in [Vec3::ZERO, Vec3::new(-0.10, -0.05, 0.0), Vec3::new(0.10, -0.05, 0.0)] {
                                let eye = seat.point(Vec3::Y * EYES + head);
                                for k in 0..11 * 7 {
                                    let on = shape.point((k % 11) as f32 / 10.0, (k / 11) as f32 / 6.0);
                                    let to = Vec3::new(0.0, plan.screen_high, -far) + on;
                                    if let Some(at) = tree.between(eye, to) {
                                        covered.push(format!(
                                            "row {row} {aspect:.2} {far:.1} m {radius:.1}: {at:.2}, {to:.2}"
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !covered.is_empty() {
                wrong.push(format!("{kind:?}, {}: {:#?}", covered.len(), &covered[..covered.len().min(12)]));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_room_keeps_all_its_triangles() {
        let (mesh, ..) = shapes(Kind::Living);
        let points: Vec<Vertex> = mesh.points.iter().map(|p| Vertex::new(p, &bake::Lit::default())).collect();
        let (vertices, corners, parts) = cut(&points, &mesh.corners);
        assert_eq!(corners.len(), mesh.corners.len());
        assert!(vertices.len() <= points.len());
        assert_eq!(parts.last().map(|part| part.corners.1), Some(corners.len() as u32));
    }
}
