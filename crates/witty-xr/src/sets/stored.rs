//! The finished sets, as files in the program: their shapes, with the soft shadows that take a computer half a minute to work
//! out. What they are covered with isn't in them: it is painted when a set is loaded, which is faster than reading it would be.
//! `examples/tv.rs --bake` writes them again, which every change to a set's shape asks for.
//!
//! As in the rooms' files (`rooms/stored.rs`), numbers are written as the step from the one before, their bytes sorted by size.

use std::io::{Read, Write};

use glam::Vec2;

use super::{Era, Level, SHADE, Set, Vertex, made, skin};

const MARK: &[u8; 4] = b"WT02";
/// Steps to a metre, and steps over a sheet.
const FINE: f32 = 32_768.0;
const OVER: f32 = 16_384.0;

fn file(era: Era) -> &'static [u8] {
    match era {
        Era::Fifties => include_bytes!("../../sets/fifties.set"),
        Era::Seventies => include_bytes!("../../sets/seventies.set"),
        Era::Eighties => include_bytes!("../../sets/eighties.set"),
        Era::Nineties => include_bytes!("../../sets/nineties.set"),
        Era::Today => include_bytes!("../../sets/today.set"),
    }
}

/// A number for everything that a set's shape is made from. Comments, spaces and tests don't count. The shape itself can't be
/// compared: a sine isn't the same to its last digit on every computer, and points that close to each other become one.
fn source() -> u64 {
    let files = [
        include_str!("mod.rs"),
        include_str!("form.rs"),
        include_str!("rays.rs"),
        include_str!("letters.rs"),
        include_str!("bits.rs"),
        include_str!("fifties.rs"),
        include_str!("seventies.rs"),
        include_str!("eighties.rs"),
        include_str!("nineties.rs"),
        include_str!("today.rs"),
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

fn put(out: &mut Vec<u8>, all: impl Iterator<Item = i32>) {
    let mut last = 0_i32;
    let steps: Vec<u32> = all
        .map(|now| {
            let step = now.wrapping_sub(std::mem::replace(&mut last, now));
            (step << 1 ^ step >> 31) as u32
        })
        .collect();
    out.extend((steps.len() as u32).to_le_bytes());
    for byte in 0..4 {
        out.extend(steps.iter().map(|step| (step >> (8 * byte)) as u8));
    }
}

fn take(from: &mut &[u8]) -> Option<Vec<i32>> {
    let count = u32::from_le_bytes(from.split_off(..4)?.try_into().ok()?) as usize;
    let planes = from.split_off(..count.checked_mul(4)?)?;
    let mut last = 0_i32;
    let one = |k: usize| {
        let step = u32::from_le_bytes([planes[k], planes[count + k], planes[2 * count + k], planes[3 * count + k]]);
        last = last.wrapping_add((step >> 1) as i32 ^ -((step & 1) as i32));
        last
    };
    Some((0..count).map(one).collect())
}

/// A point as whole numbers.
fn numbers(p: &Vertex) -> [i32; 15] {
    let [x, y, z] = p.at.map(|x| (x * FINE).round() as i32);
    let [u, v] = p.uv.map(|x| (x * OVER).round() as i32);
    let [n, m] = p.normal.map(i32::from);
    let [a, b, c, d] = p.along.map(i32::from);
    let [e, f, g, h] = p.kind.map(i32::from);
    [x, y, z, u, v, n, m, a, b, c, d, e, f, g, h]
}

impl Set {
    /// Its shape as a file.
    pub fn pack(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for part in 0..15 {
            put(&mut out, self.vertices.iter().map(|p| numbers(p)[part]));
        }
        put(&mut out, self.corners.iter().map(|&k| k as i32));
        let ends = |l: &Level| [l.solid.0, l.solid.1, l.screen.0, l.screen.1, l.clear.0, l.clear.1].map(|k| k as i32);
        put(&mut out, self.levels.iter().flat_map(ends));
        put(&mut out, self.shade.iter().map(|&open| i32::from(open)));
        put(&mut out, self.reach.to_array().into_iter().map(|x| (x * FINE).round() as i32));
        let mut file = MARK.to_vec();
        file.extend(source().to_le_bytes());
        let mut packer = flate2::write::DeflateEncoder::new(file, flate2::Compression::best());
        packer.write_all(&out).and_then(|()| packer.finish()).expect("memory to write to")
    }

    /// A finished set, painted. None if its file isn't one that this program can read. Takes a moment: not for the thread
    /// that draws.
    pub fn load(era: Era) -> Option<Self> {
        Self::read(era, file(era))
    }

    /// The same from a file that isn't in the program.
    pub fn read(era: Era, file: &[u8]) -> Option<Self> {
        let mut raw = Vec::new();
        flate2::read::DeflateDecoder::new(file.strip_prefix(MARK)?.get(8..)?).read_to_end(&mut raw).ok()?;
        let from = &mut &raw[..];
        let mut columns = Vec::with_capacity(15);
        for _ in 0..15 {
            columns.push(take(from)?);
        }
        let count = columns[0].len();
        if columns.iter().any(|all| all.len() != count) {
            return None;
        }
        let vertices = (0..count)
            .map(|k| {
                let at = |part: usize| columns[part][k];
                Vertex {
                    at: [0, 1, 2].map(|part| at(part) as f32 / FINE),
                    uv: [3, 4].map(|part| at(part) as f32 / OVER),
                    normal: [5, 6].map(|part| at(part) as i16),
                    along: [7, 8, 9, 10].map(|part| at(part) as i8),
                    kind: [11, 12, 13, 14].map(|part| at(part) as u8),
                }
            })
            .collect();
        let corners: Vec<u32> = take(from)?.into_iter().map(|k| k as u32).collect();
        let ends = take(from)?;
        let levels: Vec<Level> = ends
            .as_chunks::<6>()
            .0
            .iter()
            .map(|l| {
                let l = l.map(|k| k as u32);
                Level { solid: (l[0], l[1]), screen: (l[2], l[3]), clear: (l[4], l[5]) }
            })
            .collect();
        let shade: Vec<u8> = take(from)?.into_iter().map(|open| open as u8).collect();
        let [x, y] = take(from)?.try_into().ok()?;
        let whole = |l: &Level| {
            let ends = [l.solid.0, l.solid.1, l.screen.0, l.screen.1, l.clear.0, l.clear.1];
            ends.is_sorted() && ends[5] as usize <= corners.len()
        };
        if corners.iter().any(|&k| k as usize >= count)
            || levels.len() < 2
            || !levels.iter().all(whole)
            || shade.len() != SHADE * SHADE
        {
            return None;
        }
        let made = made(era);
        Some(Self {
            tube: made.tube,
            skins: made.skins,
            sheets: made.canvases.iter().map(skin::Canvas::finish).collect(),
            vertices,
            corners,
            levels,
            shade,
            reach: Vec2::new(x as f32, y as f32) / FINE,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_is_there_and_has_all_its_parts() {
        for era in Era::ALL {
            let set = Set::load(era).unwrap_or_else(|| panic!("{era:?} loads"));
            assert_eq!(set.levels.len(), 4, "{era:?}: three to stand there, and the remote");
            let count = |l: &Level| (l.clear.1 - l.solid.0) / 3;
            assert!(count(&set.levels[1]) <= 62_000, "{era:?} is too much for a headset's own chip");
            assert!(count(&set.levels[2]) < count(&set.levels[1]));
            assert!(set.levels[..3].iter().all(|l| l.screen.1 > l.screen.0), "{era:?} has a picture");
            let last = set.vertices.iter().map(|p| usize::from(p.kind[1])).max().unwrap_or_default();
            assert!(last < super::super::parts(era).len(), "{era:?}: part {last} has no name");
            let high = set.vertices.iter().map(|p| p.at[1]).fold(0.0, f32::max);
            assert!(high >= era.high() - 0.01, "{era:?}");
        }
        assert!(Era::ALL.iter().map(|&era| file(era).len()).sum::<usize>() <= 12 << 20);
    }

    /// When this fails, a set was changed: `cargo run --example tv -- --bake` writes the files again.
    #[test]
    fn the_files_belong_to_the_source() {
        for era in Era::ALL {
            let sum = file(era).get(4..12).unwrap_or_default();
            assert_eq!(sum, source().to_le_bytes(), "{era:?} was changed since it was baked");
        }
    }

    #[test]
    fn what_is_packed_comes_back() {
        let set = Set::load(Era::Today).expect("a set");
        let again = Set::read(Era::Today, &set.pack()).expect("the same set");
        assert!(bytemuck::cast_slice::<_, u8>(&again.vertices) == bytemuck::cast_slice::<_, u8>(&set.vertices));
        assert!(again.corners == set.corners && again.levels == set.levels && again.shade == set.shade);
        assert_eq!(again.reach, set.reach);
        assert!(Set::read(Era::Today, b"WT02 and then nothing").is_none());
        assert!(Set::read(Era::Today, &[]).is_none());
    }
}
