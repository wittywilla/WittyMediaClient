//! The finished shapes of the consoles and media, as files in the program, with the soft shadows that take seconds to work
//! out. What they are covered with is painted when they are loaded. `cargo run --release -p witty-xr --example consoles --
//! --bake` writes them again, which every change to a shape asks for. As the television sets' files (`sets/stored.rs`),
//! numbers are written as the step from the one before, their bytes sorted by size.

use std::io::{Read, Write};

use glam::Vec2;

use super::{Medium, Model, media};
use crate::sets::form::Form;
use crate::sets::{Level, SHADE, Set, Skin, Tube, Vertex, from_forms};

const MARK: &[u8; 4] = b"WC01";
/// Steps to a metre, and steps over a sheet.
const FINE: f32 = 32_768.0;
const OVER: f32 = 16_384.0;

/// A set without what it is covered with.
pub(super) struct Geometry {
    pub vertices: Vec<Vertex>,
    pub corners: Vec<u32>,
    pub levels: Vec<Level>,
    pub shade: Vec<u8>,
    pub reach: Vec2,
}

impl Geometry {
    /// Only the last level of a set, with the points it uses.
    pub fn of_last(set: Set) -> Self {
        let last = set.levels[set.levels.len() - 1];
        let from = last.solid.0;
        let used = &set.corners[from as usize..last.clear.1 as usize];
        let low = used.iter().copied().min().unwrap_or(0);
        let high = used.iter().copied().max().map_or(0, |k| k + 1);
        let less = |(a, b): (u32, u32)| (a - from, b - from);
        Self {
            vertices: set.vertices[low as usize..high as usize].to_vec(),
            corners: used.iter().map(|k| k - low).collect(),
            levels: vec![Level { solid: less(last.solid), screen: less(last.screen), clear: less(last.clear) }],
            shade: Vec::new(),
            reach: Vec2::ZERO,
        }
    }

    /// Without its last level and what only that uses. It stands last in both lists.
    fn without_last(set: Set) -> Self {
        let mut levels = set.levels;
        levels.pop();
        let mut corners = set.corners;
        corners.truncate(levels[levels.len() - 1].clear.1 as usize);
        let mut vertices = set.vertices;
        vertices.truncate(corners.iter().copied().max().map_or(0, |k| k as usize + 1));
        Self { vertices, corners, levels, shade: set.shade, reach: set.reach }
    }

    /// A console's set: what is carried is the coarsest once more.
    pub fn into_set(mut self, skins: Vec<Skin>, sheets: Vec<crate::sets::Sheet>) -> Set {
        if let Some(&coarsest) = self.levels.last() {
            self.levels.push(coarsest);
        }
        Set {
            tube: Tube::default(),
            vertices: self.vertices,
            corners: self.corners,
            levels: self.levels,
            skins,
            sheets,
            shade: self.shade,
            reach: self.reach,
        }
    }

    fn pack(&self) -> Vec<u8> {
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

    fn read(file: &[u8]) -> Option<Self> {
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
        let levels: Vec<Level> = take(from)?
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
        let sound = corners.iter().all(|&k| (k as usize) < count) && !levels.is_empty() && levels.iter().all(whole);
        sound.then_some(Self { vertices, corners, levels, shade, reach: Vec2::new(x as f32, y as f32) / FINE })
    }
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

/// A number for everything a shape is made from, but for the television sets' own tools. Comments, spaces and tests don't
/// count.
fn source() -> u64 {
    let files = [
        include_str!("kit.rs"),
        include_str!("media.rs"),
        include_str!("orbit.rs"),
        include_str!("stepper.rs"),
        include_str!("micro.rs"),
        include_str!("porthole.rs"),
        include_str!("today.rs"),
        include_str!("cabinet.rs"),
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

fn console_file(model: Model) -> &'static [u8] {
    match model {
        Model::Orbit => include_bytes!("baked/orbit.bin"),
        Model::Stepper => include_bytes!("baked/stepper.bin"),
        Model::Micro => include_bytes!("baked/micro.bin"),
        Model::Porthole => include_bytes!("baked/porthole.bin"),
        Model::Today => include_bytes!("baked/today.bin"),
        Model::Cabinet => include_bytes!("baked/cabinet.bin"),
    }
}

fn medium_file(medium: Medium) -> &'static [u8] {
    match medium {
        Medium::Cartridge => include_bytes!("baked/cartridge.bin"),
        Medium::CartridgeNotched => include_bytes!("baked/cartridge-notched.bin"),
        Medium::CartridgeWide => include_bytes!("baked/cartridge-wide.bin"),
        Medium::Card => include_bytes!("baked/card.bin"),
        Medium::Disc => include_bytes!("baked/disc.bin"),
        Medium::Marquee => include_bytes!("baked/marquee.bin"),
        Medium::Tape => include_bytes!("baked/tape.bin"),
        Medium::Floppy => include_bytes!("baked/floppy.bin"),
        Medium::Box => include_bytes!("baked/box.bin"),
    }
}

pub(super) fn console(model: Model) -> Option<Geometry> {
    Geometry::read(console_file(model)).filter(|g| g.shade.len() == SHADE * SHADE && g.levels.len() == 3)
}

pub(super) fn medium(medium: Medium) -> Option<Geometry> {
    Geometry::read(medium_file(medium))
}

fn built(model: Model, ways: u32) -> Geometry {
    let (skins, _, build) = model.made();
    let mut forms: Vec<Form> = [1.0, 0.55, 0.3]
        .into_iter()
        .map(|fine| {
            let mut form = Form::new(fine);
            build(&mut form);
            form
        })
        .collect();
    // The last of a set's forms is what is carried, without a floor under it: the coarsest once more, then dropped.
    forms.push(forms[2].clone());
    Geometry::without_last(from_forms(Tube::default(), skins, &[], &forms, ways))
}

/// Every file anew, by name. Takes a minute.
pub fn all() -> impl Iterator<Item = (String, Vec<u8>)> {
    let consoles = Model::ALL.into_iter().map(|model| (model.file().to_owned(), built(model, 160).pack()));
    let media = Medium::ALL.into_iter().map(|m| (m.word().to_owned(), media::shaped(m, 96).pack()));
    consoles.chain(media).map(|(name, file)| (format!("{name}.bin"), file))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When this fails, a shape was changed: `--bake` writes the files again.
    #[test]
    fn the_files_belong_to_the_source() {
        let files = Model::ALL.into_iter().map(console_file).chain(Medium::ALL.into_iter().map(medium_file));
        for (k, file) in files.enumerate() {
            assert_eq!(file.get(4..12).unwrap_or_default(), source().to_le_bytes(), "file {k} is old");
        }
    }

    #[test]
    fn every_console_and_medium_loads_small() {
        for model in Model::ALL {
            let shape = console(model).unwrap_or_else(|| panic!("{model:?} loads"));
            let count = |l: &Level| (l.clear.1 - l.solid.0) / 3;
            assert!(count(&shape.levels[1]) <= 30_000, "{model:?}: {}", count(&shape.levels[1]));
            assert!(count(&shape.levels[2]) < count(&shape.levels[1]));
        }
        assert!(Medium::ALL.into_iter().all(|m| medium(m).is_some()));
        let bytes: usize = Model::ALL.into_iter().map(|m| console_file(m).len()).sum::<usize>()
            + Medium::ALL.into_iter().map(|m| medium_file(m).len()).sum::<usize>();
        assert!(bytes <= 4 << 20, "{bytes}");
    }
}
