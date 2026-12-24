//! The finished rooms, as files in the program: a headset would need minutes to work out their light, and only has to
//! unpack them. `examples/rooms.rs --bake` writes them again, which every change to a room asks for.
//!
//! A file holds every point once, and two lists of triangles over them: all of them, and the fewer for a phone's chip.
//! Numbers are written as the step from the one before, and their bytes sorted by size, as that is what packs well.

use std::io::{Read, Write};

use glam::Vec3;

use super::{Kind, Room, Sky, Star, Vertex, bake, cut, fewer, half, plan, points, shapes, sky};

const MARK: &[u8; 4] = b"WR01";
/// Steps to a metre, for places and for the grain.
const FINE: f32 = 4096.0;

fn file(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Theatre => include_bytes!("../../rooms/theatre.room"),
        Kind::Living => include_bytes!("../../rooms/living.room"),
        Kind::Night => include_bytes!("../../rooms/night.room"),
    }
}

/// A number for everything that a room is made from. Comments, spaces and tests don't count.
pub fn source() -> u64 {
    let files = [
        include_str!("mod.rs"),
        include_str!("stored.rs"),
        include_str!("fewer.rs"),
        include_str!("shape.rs"),
        include_str!("bake.rs"),
        include_str!("theatre.rs"),
        include_str!("living.rs"),
        include_str!("night.rs"),
    ];
    let mut sum = 0xcbf2_9ce4_8422_2325_u64;
    for file in files {
        let code = file.split("mod tests {").next().unwrap_or_default();
        let lines = code.lines().map(str::trim).filter(|line| !line.starts_with("//"));
        for byte in lines.flat_map(str::bytes).filter(|b| !b.is_ascii_whitespace()) {
            sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    sum
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn numbers(&mut self, all: impl Iterator<Item = i32>) {
        let mut last = 0_i32;
        let steps: Vec<u32> = all
            .map(|now| {
                let step = now.wrapping_sub(last);
                last = now;
                (step << 1 ^ step >> 31) as u32
            })
            .collect();
        self.0.extend((steps.len() as u32).to_le_bytes());
        for byte in 0..4 {
            self.0.extend(steps.iter().map(|step| (step >> (8 * byte)) as u8));
        }
    }

    fn bytes(&mut self, all: impl Iterator<Item = u8>) {
        let mut last = 0_u8;
        self.0.extend(all.map(|now| now.wrapping_sub(std::mem::replace(&mut last, now))));
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn numbers(&mut self) -> Option<Vec<i32>> {
        let count = u32::from_le_bytes(self.0.split_off(..4)?.try_into().ok()?) as usize;
        let planes = self.0.split_off(..count.checked_mul(4)?)?;
        let mut last = 0_i32;
        let one = |k: usize| {
            let step = u32::from_le_bytes([planes[k], planes[count + k], planes[2 * count + k], planes[3 * count + k]]);
            last = last.wrapping_add((step >> 1) as i32 ^ -((step & 1) as i32));
            last
        };
        Some((0..count).map(one).collect())
    }

    fn bytes(&mut self, count: usize) -> Option<impl Iterator<Item = u8>> {
        let mut last = 0_u8;
        Some(self.0.split_off(..count)?.iter().map(move |step| {
            last = last.wrapping_add(*step);
            last
        }))
    }
}

/// The parts of a point that are bytes already.
fn small(point: &Vertex) -> [[u8; 4]; 6] {
    [point.normal.map(|n| n as u8), point.colour, point.lamps, point.still, point.film, point.grain]
}

fn numbers_of(star: &Star) -> [i32; 8] {
    let (way, colour) = (star.way * 30_000.0, star.colour * 4096.0);
    let all = [way.x, way.y, way.z, colour.x, colour.y, colour.z, star.size * 1e6, f32::from(star.moon)];
    all.map(|x| x.round() as i32)
}

/// Builds a room with all care, and writes it as a file. Minutes, on a fast computer. Also says how many triangles it has,
/// and its lighter form.
pub fn pack(kind: Kind) -> (Vec<u8>, [usize; 2]) {
    let (mesh, lights, stars) = shapes(kind);
    let all = points(&mesh, &bake::bake(&mesh, &lights, bake::Care::FULL));
    let light = fewer::fewer(&mesh, &all, plan(kind));

    let mut out = Out::default();
    for axis in 0..3 {
        out.numbers(all.iter().map(|p| (p.at[axis] * FINE).round() as i32));
    }
    for axis in 0..2 {
        out.numbers(all.iter().map(|p| (p.uv[axis] * FINE).round() as i32));
    }
    for part in 0..24 {
        out.bytes(all.iter().map(|p| small(p)[part / 4][part % 4]));
    }
    for corners in [&mesh.corners, &light] {
        out.numbers(corners.iter().map(|&k| k as i32));
    }
    for part in 0..8 {
        out.numbers(stars.iter().map(|star| numbers_of(star)[part]));
    }
    let sky = sky(kind);
    let (wide, light_of) = sky.as_ref().map_or((0, &[][..]), |sky| (sky.size.0, &sky.light[..]));
    let most = light_of.iter().flat_map(|c| &c[..3]).map(|&c| whole(c)).fold(1e-6, f32::max);
    out.numbers([wide as i32, most.to_bits() as i32].into_iter());
    // As square roots, the red and the blue as what differs from the green, row by row.
    let level = |k: usize, c: usize| ((whole(light_of[k][c]) / most).sqrt() * LEVELS).round() as i32;
    for c in [1, 0, 2] {
        let value = |k: usize| level(k, c) - if c == 1 { 0 } else { level(k, 1) };
        out.numbers(
            (0..light_of.len()).map(|k| value(k) - if k >= wide as usize { value(k - wide as usize) } else { 0 }),
        );
    }

    let mut file = MARK.to_vec();
    file.extend(source().to_le_bytes());
    let mut packer = flate2::write::DeflateEncoder::new(file, flate2::Compression::best());
    let packed = packer.write_all(&out.0).and_then(|()| packer.finish()).expect("memory to write to");
    (packed, [mesh.corners.len() / 3, light.len() / 3])
}

const LEVELS: f32 = 2047.0;

/// What a half float says.
fn whole(x: u16) -> f32 {
    if x == 0 { 0.0 } else { f32::from_bits((u32::from(x) << 13) + (112 << 23)) }
}

/// A finished room. None if its file isn't one that this program can read.
pub fn load(kind: Kind, light: bool) -> Option<Room> {
    let packed = file(kind).strip_prefix(MARK)?.get(8..)?;
    let mut raw = Vec::new();
    flate2::read::DeflateDecoder::new(packed).read_to_end(&mut raw).ok()?;
    read(&raw, light)
}

fn read(raw: &[u8], light: bool) -> Option<Room> {
    let mut from = In(raw);
    let places = [from.numbers()?, from.numbers()?, from.numbers()?, from.numbers()?, from.numbers()?];
    let count = places[0].len();
    if places.iter().any(|all| all.len() != count) {
        return None;
    }
    let far = |axis: usize, k: usize| places[axis][k] as f32 / FINE;
    let mut parts = vec![[[0_u8; 4]; 6]; count];
    for part in 0..24 {
        for (one, value) in parts.iter_mut().zip(from.bytes(count)?) {
            one[part / 4][part % 4] = value;
        }
    }
    let points: Vec<Vertex> = parts
        .into_iter()
        .enumerate()
        .map(|(k, [normal, colour, lamps, still, film, grain])| Vertex {
            at: [far(0, k), far(1, k), far(2, k)],
            uv: [far(3, k), far(4, k)],
            normal: normal.map(|n| n as i8),
            colour,
            lamps,
            still,
            film,
            grain,
        })
        .collect();
    let (every, few) = (from.numbers()?, from.numbers()?);
    let corners: Vec<u32> = if light { few } else { every }.into_iter().map(|k| k as u32).collect();
    if corners.is_empty() || !corners.len().is_multiple_of(3) || corners.iter().any(|&k| k as usize >= count) {
        return None;
    }

    let mut columns = Vec::new();
    for _ in 0..8 {
        columns.push(from.numbers()?);
    }
    let many = columns[0].len();
    if columns.iter().any(|all| all.len() != many) {
        return None;
    }
    let stars = (0..many)
        .map(|k| {
            let at = |part: usize| columns[part][k] as f32;
            Star {
                way: Vec3::new(at(0), at(1), at(2)).normalize_or(Vec3::Y),
                colour: Vec3::new(at(3), at(4), at(5)) / 4096.0,
                size: at(6) / 1e6,
                moon: columns[7][k] == 1,
            }
        })
        .collect();

    let [wide, most] = from.numbers()?.try_into().ok()?;
    let (wide, most) = (usize::try_from(wide).ok()?, f32::from_bits(most as u32));
    let mut levels = [from.numbers()?, from.numbers()?, from.numbers()?];
    if levels.iter().any(|all| all.len() != wide * wide / 2) {
        return None;
    }
    for all in &mut levels {
        for k in wide..all.len() {
            all[k] = all[k].wrapping_add(all[k - wide]);
        }
    }
    let light = |level: i32| half((level as f32 / LEVELS).powi(2) * most);
    let [green, red, blue] = levels;
    let sky = (wide > 0).then(|| Sky {
        size: (wide as u32, wide as u32 / 2),
        light: green
            .iter()
            .zip(red.iter().zip(&blue))
            .map(|(&g, (&r, &b))| [light(g.wrapping_add(r)), light(g), light(g.wrapping_add(b)), half(1.0)])
            .collect(),
    });

    let (vertices, corners, parts) = cut(&points, &corners);
    Some(Room { vertices, corners, parts, sky, stars })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When this fails, a room was changed: `cargo run --example rooms -- --bake` writes the files again.
    #[test]
    fn the_files_belong_to_the_source() {
        for kind in Kind::ALL {
            let sum = file(kind).get(4..12).unwrap_or_default();
            assert_eq!(sum, source().to_le_bytes(), "{kind:?} was changed since it was baked");
        }
    }

    #[test]
    fn every_file_loads() {
        for kind in Kind::ALL {
            let (whole, light) = (load(kind, false).expect("all of it"), load(kind, true).expect("less of it"));
            assert_eq!(whole.corners.len(), shapes(kind).0.corners.len());
            assert!(light.corners.len() * 9 <= whole.corners.len() * 5, "{kind:?} isn't half as heavy");
            assert!(light.vertices.len() < whole.vertices.len());
            assert_eq!(whole.sky.is_some(), kind != Kind::Theatre);
        }
        assert!(Kind::ALL.iter().map(|&kind| file(kind).len()).sum::<usize>() <= 3 << 20);
    }

    #[test]
    fn a_broken_file_is_no_room() {
        assert!(read(&[], false).is_none());
        assert!(read(&[255; 64], true).is_none());
        let mut out = Out::default();
        let numbers = [5, -7, i32::MAX, i32::MIN, 0];
        out.numbers(numbers.into_iter());
        assert_eq!(In(&out.0).numbers().as_deref(), Some(&numbers[..]));
    }
}
