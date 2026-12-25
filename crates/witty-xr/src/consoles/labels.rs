//! What is printed on the media: a game's title and console in our own letters over a picture of our own, or the person's
//! own art. Up to six games share one sheet.

use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3};
use image::RgbaImage;

use super::Medium;
use crate::sets::letters;
use crate::sets::skin::{Canvas, Texel, chance, smooth};

/// The person's own pictures of a game, where the server has them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Art<'a> {
    /// The label of the cartridge or disc itself; before it, `front`.
    pub media: Option<&'a RgbaImage>,
    pub front: Option<&'a RgbaImage>,
    pub back: Option<&'a RgbaImage>,
    pub spine: Option<&'a RgbaImage>,
    /// Stands where the title would.
    pub logo: Option<&'a RgbaImage>,
}

#[derive(Clone, Copy, Debug)]
pub struct Label<'a> {
    pub title: &'a str,
    /// The console's name as the person's library has it.
    pub console: &'a str,
    pub art: Art<'a>,
}

/// What our letters can write: capitals, without the marks over them.
pub fn writable(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars().flat_map(char::to_uppercase) {
        match letter {
            'À'..='Å' => out.push('A'),
            'Ç' => out.push('C'),
            'È'..='Ë' => out.push('E'),
            'Ì'..='Ï' => out.push('I'),
            'Ñ' => out.push('N'),
            'Ò'..='Ö' | 'Ø' => out.push('O'),
            'Ù'..='Ü' => out.push('U'),
            'Ý' => out.push('Y'),
            '&' => out.push_str("AND"),
            '’' => out.push('\''),
            '–' | '—' | '_' => out.push('-'),
            'A'..='Z' | '0'..='9' | '-' | '+' | '.' | ',' | ':' | '!' | '\'' | '/' | '~' => out.push(letter),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

const SPACE: f32 = 0.34;

fn wide(text: &str) -> f32 {
    letters::word(text, SPACE).1.max(0.4)
}

/// The title in as many lines as make it largest in a box of `room`, and how high its letters are. Too long a one is cut.
pub fn fitted(title: &str, room: Vec2, most: usize) -> (Vec<String>, f32) {
    let words: Vec<String> = writable(title).split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect();
    let mut best: (Vec<String>, f32) = (Vec::new(), 0.0);
    if words.is_empty() {
        return best;
    }
    for count in 1..=most.min(words.len()) {
        // Each line as long as the longest of them must be, found by trying ever longer ones.
        let mut limit = words.iter().map(|w| wide(w)).fold(0.0, f32::max);
        let lines = loop {
            let mut lines: Vec<String> = vec![words[0].clone()];
            for word in &words[1..] {
                let last = lines.len() - 1;
                let joined = format!("{} {word}", lines[last]);
                if wide(&joined) <= limit { lines[last] = joined } else { lines.push(word.clone()) }
            }
            if lines.len() <= count {
                break lines;
            }
            limit *= 1.06;
        };
        let longest = lines.iter().map(|l| wide(l)).fold(0.0, f32::max);
        let high = (room.x / longest).min(room.y / (lines.len() as f32 * 1.38 - 0.38));
        if high > best.1 * 1.02 {
            best = (lines, high);
        }
    }
    // Never so small that it can't be read: then it loses its end.
    let least = room.y * 0.16;
    if best.1 < least {
        let mut line = writable(title);
        while wide(&format!("{line}...")) * least > room.x && line.pop().is_some() {}
        return (vec![format!("{}...", line.trim_end())], least);
    }
    best
}

fn linear(byte: u8) -> f32 {
    let x = f32::from(byte) / 255.0;
    if x <= 0.040_45 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

/// A picture's colour and cover at `uv` of a box `shape` wide for one high, the picture filling it (cut where it must be).
fn pictured(picture: &RgbaImage, uv: Vec2, shape: f32, fill: bool) -> (Vec3, f32) {
    let own = picture.width() as f32 / picture.height().max(1) as f32;
    let ratio = shape / own;
    let shrink = if (ratio > 1.0) == fill { Vec2::new(1.0, 1.0 / ratio) } else { Vec2::new(ratio, 1.0) };
    let on = (uv - 0.5) * shrink + 0.5;
    if on.cmplt(Vec2::ZERO).any() || on.cmpgt(Vec2::ONE).any() || picture.width() == 0 || picture.height() == 0 {
        return (Vec3::ZERO, 0.0);
    }
    let x = ((on.x * picture.width() as f32) as u32).min(picture.width() - 1);
    let y = ((on.y * picture.height() as f32) as u32).min(picture.height() - 1);
    let p = picture.get_pixel(x, y).0;
    (Vec3::new(linear(p[0]), linear(p[1]), linear(p[2])), f32::from(p[3]) / 255.0)
}

/// The colours a game without art of its own gets, by its title: the ground, a second, a third, and the ink.
pub fn colours(title: &str) -> [Vec3; 4] {
    let cream = Vec3::new(0.84, 0.78, 0.62);
    let c = Vec3::new;
    let all = [
        [c(0.010, 0.030, 0.13), c(0.86, 0.24, 0.02), c(0.95, 0.62, 0.04), cream],
        [c(0.16, 0.006, 0.040), c(0.92, 0.45, 0.03), c(0.70, 0.08, 0.05), cream],
        [c(0.004, 0.070, 0.060), c(0.55, 0.75, 0.10), c(0.03, 0.36, 0.30), cream],
        [c(0.060, 0.008, 0.15), c(0.02, 0.55, 0.62), c(0.75, 0.05, 0.38), cream],
        [c(0.012, 0.012, 0.014), c(0.95, 0.70, 0.02), c(0.65, 0.03, 0.02), cream],
        [c(0.006, 0.080, 0.22), c(0.30, 0.68, 0.85), c(0.90, 0.88, 0.82), cream],
        [c(0.10, 0.035, 0.008), c(0.80, 0.52, 0.16), c(0.34, 0.14, 0.02), cream],
    ];
    all[hash(title) as usize % all.len()]
}

fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |sum, b| (sum ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// One of four pictures by the title, `p` from the box's middle in halves of its height.
fn motif(which: u32, p: Vec2, inks: &[Vec3; 4]) -> Vec3 {
    let [ground, one, two, _] = *inks;
    let edge = |d: f32| smooth(0.012, -0.012, d);
    match which {
        // A sun that sets in stripes, over the sea.
        0 => {
            let sun = Vec2::new(p.x, p.y + 0.12).length() - 0.52;
            let slit = if p.y < 0.0 { ((p.y * 11.0).rem_euclid(1.0) - 0.30).min(0.0) } else { 0.0 };
            let c = ground.lerp(one.lerp(two, smooth(0.4, -0.4, p.y)), edge(sun) * edge(-slit - 0.02));
            if p.y < -0.42 {
                ground.lerp(two, edge(0.06 - (p.y * 9.0 + (p.x * 6.0).sin() * 0.3).rem_euclid(1.0)))
            } else {
                c
            }
        }
        // Peaks.
        1 => {
            let far = p.y - (0.42 - (p.x + 0.42).abs() * 0.95);
            let near = p.y - (0.16 - (p.x - 0.38).abs() * 0.80);
            let mut c = ground.lerp(one, edge(Vec2::new(p.x - 0.52, p.y - 0.36).length() - 0.19));
            c = c.lerp(two, edge(far));
            c = c.lerp(two * 0.35, edge(near));
            c.lerp(one, edge(far.abs() - 0.02) * edge(0.22 - p.y))
        }
        // Rings, as a world seen from afar.
        2 => {
            let world = p.length() - 0.46;
            let q = Vec2::new(p.x, (p.y + p.x * 0.28) * 3.4);
            let ring = (q.length() - 0.80).abs() - 0.07;
            let mut c = ground.lerp(two, edge(world));
            c = c.lerp(two * 0.45, edge(world) * smooth(-0.3, 0.4, p.x - p.y));
            c = c.lerp(one, edge(ring) * if q.y > 0.0 { edge(-world) } else { 1.0 });
            let star = chance((p.x * 17.0).floor() as i32, (p.y * 17.0).floor() as i32, 5);
            c.lerp(Vec3::ONE, if star > 0.965 && world > 0.06 && ring > 0.05 { 0.7 } else { 0.0 })
        }
        // Slanting bands and a bolt.
        _ => {
            let band = (p.x * 0.8 + p.y * 0.6) * 2.2;
            let mut c = ground;
            c = c.lerp(two, edge((band - 0.1).abs() - 0.34));
            c = c.lerp(one, edge((band + 0.55).abs() - 0.10));
            c.lerp(one, edge((band - 0.75).abs() - 0.10))
        }
    }
}

/// How many games one sheet of labels holds, in so many columns.
pub(super) const MOST: usize = 6;
const COLUMNS: usize = 3;
/// One game's part of the sheet.
const CELL: Vec2 = Vec2::new(1.0 / 3.0, 0.5);
/// Kept clear round each part, so that a small picture of the sheet doesn't take from its neighbour.
const EDGE: f32 = 0.004;

/// Where the `k`th game's part of the sheet begins.
pub(super) fn cell(k: usize) -> Vec2 {
    Vec2::new((k % COLUMNS) as f32, (k / COLUMNS) as f32) * CELL
}

/// The face of a label.
#[derive(Clone, Copy)]
pub(super) enum Face {
    Front,
    Back,
    Spine,
}

/// The corner and size, in the first game's part, of a face that is `real` large. A box's front shares with its back and
/// spine; any other label has the whole part.
pub(super) fn region(medium: Medium, face: Face, real: Vec2) -> (Vec2, Vec2) {
    let boxed = medium == Medium::Box;
    let (corner, room) = match face {
        Face::Front if boxed => (Vec2::ZERO, Vec2::new(0.74, 0.66)),
        Face::Front => (Vec2::ZERO, Vec2::ONE),
        Face::Back => (Vec2::new(0.0, 0.67), Vec2::new(0.72, 0.33)),
        Face::Spine => (Vec2::new(0.76, 0.0), Vec2::new(0.24, 1.0)),
    };
    let room = room * CELL - 2.0 * EDGE;
    (corner * CELL + EDGE, real * (room / real).min_element())
}

/// The sheet with the labels of up to [`MOST`] games.
pub(super) fn sheet(games: &[(Medium, Label<'_>)]) -> Canvas {
    let jobs: Vec<Job<'_>> = games.iter().take(MOST).enumerate().map(|(k, (m, l))| Job::new(*m, l, k)).collect();
    let mut canvas = Canvas::paint(Vec2::splat(0.4), |uv| {
        let on = (uv / CELL).floor();
        let k = on.y as usize * COLUMNS + on.x as usize;
        let colour = jobs.get(k).map_or(Vec3::splat(0.02), |job| job.ground(uv));
        Texel { colour, rough: 0.35, ..Texel::default() }
    });
    for job in &jobs {
        job.write(&mut canvas);
    }
    canvas
}

/// What it takes to paint one game's labels.
struct Job<'a> {
    medium: Medium,
    label: Label<'a>,
    front: (Vec2, Vec2),
    back: (Vec2, Vec2),
    spine: (Vec2, Vec2),
}

impl<'a> Job<'a> {
    fn new(medium: Medium, label: &Label<'a>, k: usize) -> Self {
        let size = medium.size();
        let at = |face, real| {
            let (corner, size) = region(medium, face, real);
            (corner + cell(k), size)
        };
        Self {
            medium,
            label: *label,
            front: at(Face::Front, medium.label().1),
            back: at(Face::Back, Vec2::new(size.x, size.y) * 0.95),
            spine: at(Face::Spine, Vec2::new(size.z, size.y) * 0.95),
        }
    }

    /// Where the title stands, from the front label's top left in parts of it, and the room it has.
    fn title(&self) -> (Vec2, Vec2) {
        match self.medium {
            Medium::Disc => (Vec2::new(0.5, 0.205), Vec2::new(0.64, 0.19)),
            Medium::Tape => (Vec2::new(0.5, 0.50), Vec2::new(0.70, 0.62)),
            Medium::Marquee => (Vec2::new(0.5, 0.50), Vec2::new(0.74, 0.62)),
            _ => (Vec2::new(0.5, 0.185), Vec2::new(0.88, 0.27)),
        }
    }

    fn strip(&self) -> bool {
        matches!(self.medium, Medium::Marquee | Medium::Tape)
    }

    /// The colour under the words at a place on the sheet.
    fn ground(&self, uv: Vec2) -> Vec3 {
        let (medium, label, front, back, spine) = (self.medium, self.label, self.front, self.back, self.spine);
        let inks = colours(label.title);
        let [ground, one, _, cream] = inks;
        let real = medium.label().1;
        let size = medium.size();
        let art = label.art.media.or(label.art.front);
        let (disc, strip) = (medium == Medium::Disc, self.strip());
        let which = hash(label.title) / 7 % 4;
        let shape = real.x / real.y;
        let within = |uv: Vec2, (corner, size): (Vec2, Vec2)| {
            let on = (uv - corner) / size;
            (on.cmpge(Vec2::ZERO).all() && on.cmple(Vec2::ONE).all()).then_some(on)
        };
        let mut colour = ground;
        if let Some(on) = within(uv, front) {
            if let Some(picture) = art {
                let (c, cover) = pictured(picture, on, shape, true);
                colour = ground.lerp(c, cover);
            } else {
                let p = Vec2::new((on.x - 0.5) * shape, 0.5 - on.y) * 2.0;
                if strip {
                    // Bands at both ends, so that the title has the middle.
                    let out = p.x.abs() - shape * 0.99 + 0.55;
                    colour = if out + p.y * 0.35 > 0.30 { one } else { colour };
                    colour = if (out + p.y * 0.35 - 0.16).abs() < 0.07 { inks[2] } else { colour };
                    colour = if p.y.abs() > 0.82 && p.y.abs() < 0.90 { cream } else { colour };
                } else {
                    let low = Vec2::new(p.x, p.y + if disc { 0.0 } else { 0.20 });
                    colour = motif(which, low * if disc { 1.0 } else { 1.15 }, &inks);
                    if !disc {
                        // A dark head for the title, and a pale foot for the console's name.
                        colour = if on.y < 0.37 { ground * 0.55 } else { colour };
                        colour = if (on.y - 0.375).abs() < 0.008 { one } else { colour };
                        colour = if on.y > 0.865 { cream } else { colour };
                    } else {
                        // The title and the name keep a dark ground on the disc.
                        let head = smooth(0.36, 0.32, on.y);
                        let foot = smooth(0.70, 0.74, on.y);
                        colour = colour.lerp(ground * 0.55, head.max(foot));
                    }
                }
            }
        } else if let Some(on) = within(uv, back) {
            colour = ground * 0.8;
            if let Some(picture) = label.art.back {
                let (c, cover) = pictured(picture, on, size.x / size.y, true);
                colour = colour.lerp(c, cover);
            } else {
                // Two small pictures and lines where the words would be.
                let shot = |a: Vec2| (on - a).abs().cmplt(Vec2::new(0.19, 0.11)).all();
                if shot(Vec2::new(0.28, 0.22)) || shot(Vec2::new(0.72, 0.22)) {
                    colour = motif(which, (on - 0.5) * 5.0, &inks);
                }
                let row = (on.y * 26.0).floor();
                let long = 0.62 + 0.26 * chance(row as i32, 0, 3);
                if on.y > 0.42 && on.y < 0.82 && on.x > 0.09 && on.x < long && (on.y * 26.0).fract() < 0.34 {
                    colour = cream * 0.55;
                }
            }
        } else if let Some(on) = within(uv, spine) {
            colour = if on.y < 0.05 || on.y > 0.95 { one } else { ground * 0.8 };
            if let Some(picture) = label.art.spine {
                let (c, cover) = pictured(picture, on, size.z / size.y, true);
                colour = colour.lerp(c, cover);
            }
        }
        colour
    }

    /// The words, over the colours.
    fn write(&self, canvas_: &mut Canvas) {
        let (medium, label, front, spine) = (self.medium, self.label, self.front, self.spine);
        let [ground, one, _, cream] = colours(label.title);
        let real = medium.label().1;
        let art = label.art.media.or(label.art.front);
        let (disc, strip) = (medium == Medium::Disc, self.strip());
        let (title_at, title_room) = self.title();
        let shape = real.x / real.y;
        // On the sheet: a place given in parts of the front label, and a height in parts of its height.
        let on = |p: Vec2| front.0 + p * front.1;
        let tall = front.1.y;
        let write = |canvas: &mut Canvas, text: &str, at: Vec2, high: f32, heavy: f32, turn: f32, ink: Vec3| {
            canvas.words(text, at, high, heavy, turn, move |t, cover| t.colour = t.colour.lerp(ink, cover));
        };
        if art.is_none() {
            if let Some(logo) = label.art.logo {
                let (corner, size) = (on(title_at - title_room / 2.0), title_room * front.1);
                canvas_.over(corner, size, |p, t| {
                    let uv = Vec2::new(p.x * size.y / size.x, -p.y) * 0.5 + 0.5;
                    let (c, cover) = pictured(logo, uv, size.x / size.y, false);
                    t.colour = t.colour.lerp(c, cover);
                });
            } else {
                // In the label's own measure: its height is one, its width `shape`.
                let room = title_room * Vec2::new(shape, 1.0);
                let (lines, high) = fitted(label.title, room, if strip { 2 } else { 3 });
                let whole = high * (lines.len() as f32 * 1.38 - 0.38);
                for (k, line) in lines.iter().enumerate() {
                    let y = title_at.y - whole / 2.0 + high * (0.5 + 1.38 * k as f32);
                    write(canvas_, line, on(Vec2::new(title_at.x, y)), high * tall, 0.20, 0.0, cream);
                }
            }
            if !strip {
                let (at, room, ink) = if disc {
                    (Vec2::new(0.5, 0.79), Vec2::new(0.50, 0.075), cream)
                } else {
                    (Vec2::new(0.5, 0.933), Vec2::new(0.86, 0.070), ground)
                };
                let (lines, high) = fitted(label.console, room * Vec2::new(shape, 1.0), 1);
                if let Some(line) = lines.first() {
                    write(canvas_, line, on(at), high * tall, 0.18, 0.0, ink);
                }
                if disc {
                    write(canvas_, "WITTYPLAY", on(Vec2::new(0.5, 0.875)), 0.038 * tall, 0.17, 0.0, one);
                }
            }
        }
        if medium == Medium::Box && label.art.spine.is_none() {
            let (lines, high) = fitted(label.title, Vec2::new(spine.1.y * 0.84, spine.1.x * 0.52), 1);
            if let Some(line) = lines.first() {
                write(canvas_, line, spine.0 + spine.1 / 2.0, high, 0.20, FRAC_PI_2, cream);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_games_share_a_place_on_the_sheet() {
        for medium in Medium::ALL {
            let faces = [Face::Front, Face::Back, Face::Spine];
            for face in faces.into_iter().take(if medium == Medium::Box { 3 } else { 1 }) {
                let (corner, size) = region(medium, face, medium.label().1);
                assert!(corner.cmpge(Vec2::ZERO).all() && (corner + size).cmple(CELL).all(), "{medium:?}");
            }
        }
        assert!((cell(MOST - 1) + CELL).cmple(Vec2::splat(1.001)).all());
    }
    #[test]
    fn titles_are_written_in_what_our_letters_have() {
        assert_eq!(writable("Café & Crème: “Über” #2"), "CAFE AND CREME: UBER 2");
    }

    #[test]
    fn a_title_fits_its_box_however_long() {
        let room = Vec2::new(1.0, 0.3);
        for title in
            ["GO", "The Lighthouse Keeper's Extremely Long Weekend Away From All Of It", "Supercalifragilistically"]
        {
            let (lines, high) = fitted(title, room, 3);
            assert!(!lines.is_empty() && high > 0.0);
            assert!(lines.iter().all(|line| wide(line) * high <= room.x * 1.001), "{title}: {lines:?}");
            assert!(high * (lines.len() as f32 * 1.38 - 0.38) <= room.y * 1.001, "{title}");
        }
        assert!(fitted("", room, 3).0.is_empty());
    }

    #[test]
    fn a_picture_fills_its_label() {
        let square = RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255]));
        for uv in [Vec2::ZERO, Vec2::ONE, Vec2::splat(0.5)] {
            assert_eq!(pictured(&square, uv, 3.0, true).1, 1.0);
        }
        // A logo is kept whole, with nothing beside it.
        assert_eq!(pictured(&square, Vec2::new(0.02, 0.5), 3.0, false).1, 0.0);
    }
}
