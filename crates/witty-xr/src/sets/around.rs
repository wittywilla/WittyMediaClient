//! A room as a set in it sees it: what the room's own finished light looks like from there.

use glam::Vec3;

use super::probe::Probe;
use super::rays::Rays;
use crate::rooms::{Room, Vertex};

/// How wide the picture of what is around is, in dots: enough for a window to be seen in the glass.
const WIDE: usize = 384;

/// What a half float says.
fn whole(x: u16) -> f32 {
    if x == 0 { 0.0 } else { f32::from_bits((u32::from(x) << 13) + (112 << 23)) }
}

/// The light a point of the room gives off, as `room.wgsl` has it, with the lamps up by so much and no film.
fn light_of(p: &Vertex, lamps: f32) -> Vec3 {
    let square = |c: [u8; 4]| Vec3::new(f32::from(c[0]), f32::from(c[1]), f32::from(c[2])).powf(2.0) / (255.0 * 255.0);
    let colour = square(p.colour);
    let light = square(p.lamps) * 4.0 * lamps + square(p.still) * 4.0 + Vec3::new(0.0060, 0.0062, 0.0075);
    let own = f32::from(p.colour[3]) / 255.0 * lamps + (f32::from(p.normal[3]) / 127.0).max(0.0);
    colour * (light + own)
}

impl Probe {
    /// What is around a place in a room, seen from the room's origin. Takes a moment: not for the thread that draws.
    pub fn in_room(room: &Room, at: Vec3, lamps: f32) -> Self {
        let corners = room.corners.as_chunks::<3>().0;
        let place = |k: u32| Vec3::from_array(room.vertices[k as usize].at);
        let rays = Rays::new(corners.iter().map(|three| three.map(place)));
        let sky = |way: Vec3| {
            let Some(sky) = &room.sky else { return Vec3::ZERO };
            let (wide, tall) = (sky.size.0 as f32, sky.size.1 as f32);
            let x = (0.5 + way.x.atan2(-way.z) / std::f32::consts::TAU) * wide;
            let y = (0.5 - way.y.clamp(-1.0, 1.0).asin() / std::f32::consts::PI) * tall;
            let (x, y) = ((x as u32).min(sky.size.0 - 1), (y as u32).min(sky.size.1 - 1));
            let light = sky.light[(y * sky.size.0 + x) as usize];
            Vec3::new(whole(light[0]), whole(light[1]), whole(light[2]))
        };
        let seen = |way: Vec3| {
            let Some(hit) = rays.meet(at, way, 60.0, false) else { return sky(way) };
            let [a, b, c] = corners[hit.three].map(|k| light_of(&room.vertices[k as usize], lamps));
            a * (1.0 - hit.share.0 - hit.share.1) + b * hit.share.0 + c * hit.share.1
        };
        // The walls: how far most looks to each side go.
        let wall = |way: Vec3| {
            let side = way.any_orthonormal_vector();
            let other = way.cross(side);
            let mut far: Vec<f32> = (0..49)
                .filter_map(|k| {
                    let (x, y) = ((k % 7) as f32 / 6.0 - 0.5, (k / 7) as f32 / 6.0 - 0.5);
                    let look = (way + side * x + other * y).normalize();
                    rays.meet(at, look, 60.0, false).map(|hit| hit.far * look.dot(way))
                })
                .collect();
            far.sort_by(f32::total_cmp);
            // Rather too far than too near: furniture stands before walls.
            far.get(far.len() * 3 / 4).copied().unwrap_or(8.0)
        };
        let ways = [Vec3::X, Vec3::Y, Vec3::Z];
        let least = at - Vec3::from_array(ways.map(|way| wall(-way)));
        let most = at + Vec3::from_array(ways.map(wall));
        Self::new(WIDE, at, (least, most), seen)
    }
}
