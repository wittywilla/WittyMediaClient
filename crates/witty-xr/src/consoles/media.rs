//! What games come on, each in our own shape: cartridges of three kinds, a card, a disc, a tape, a floppy, a cabinet's
//! marquee and a box. Each shows the game's title, or the person's own art where there is some.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Vec2, Vec3};
use image::RgbaImage;

use super::kit;
use crate::sets::form::{Corner, Form, Lay, at};
use crate::sets::letters;
use crate::sets::skin::{self, Canvas, SIDE, Texel, chance, smooth};
use crate::sets::{Set, Skin, Tube, from_forms};

/// What a game came on, as the server says it in a game's `form`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Medium {
    #[default]
    Cartridge,
    CartridgeNotched,
    CartridgeWide,
    Card,
    Disc,
    Marquee,
    Tape,
    Floppy,
    Box,
}

impl Medium {
    pub const ALL: [Self; 9] = [
        Self::Cartridge,
        Self::CartridgeNotched,
        Self::CartridgeWide,
        Self::Card,
        Self::Disc,
        Self::Marquee,
        Self::Tape,
        Self::Floppy,
        Self::Box,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Cartridge => "cartridge",
            Self::CartridgeNotched => "cartridge-notched",
            Self::CartridgeWide => "cartridge-wide",
            Self::Card => "card",
            Self::Disc => "disc",
            Self::Marquee => "marquee",
            Self::Tape => "tape",
            Self::Floppy => "floppy",
            Self::Box => "box",
        }
    }

    /// A word this app doesn't know yet is a plain cartridge.
    pub fn from_word(word: &str) -> Self {
        Self::ALL.into_iter().find(|medium| medium.word() == word).unwrap_or_default()
    }

    /// How wide, high and thick.
    pub const fn size(self) -> Vec3 {
        match self {
            Self::Cartridge => Vec3::new(0.100, 0.118, 0.022),
            Self::CartridgeNotched => Vec3::new(0.112, 0.092, 0.018),
            Self::CartridgeWide => Vec3::new(0.150, 0.086, 0.024),
            Self::Card => Vec3::new(0.044, 0.054, 0.005),
            Self::Disc => Vec3::new(0.120, 0.120, 0.0016),
            Self::Marquee => Vec3::new(0.194, 0.064, 0.006),
            Self::Tape => Vec3::new(0.104, 0.066, 0.013),
            Self::Floppy => Vec3::new(0.092, 0.094, 0.0042),
            Self::Box => Vec3::new(0.135, 0.180, 0.036),
        }
    }

    /// The front label's middle and size on it.
    fn label(self) -> (Vec2, Vec2) {
        let size = |w, h| Vec2::new(w, h);
        match self {
            Self::Cartridge => (Vec2::new(0.0, -0.006), size(0.078, 0.072)),
            Self::CartridgeNotched => (Vec2::new(0.0, 0.004), size(0.090, 0.060)),
            Self::CartridgeWide => (Vec2::new(0.0, 0.002), size(0.112, 0.064)),
            Self::Card => (Vec2::new(0.0, -0.003), size(0.036, 0.040)),
            Self::Disc => (Vec2::ZERO, size(0.120, 0.120)),
            Self::Marquee => (Vec2::ZERO, size(0.184, 0.054)),
            Self::Tape => (Vec2::new(0.0, 0.0145), size(0.092, 0.029)),
            Self::Floppy => (Vec2::new(0.0, -0.018), size(0.076, 0.050)),
            Self::Box => (Vec2::ZERO, size(0.131, 0.176)),
        }
    }
}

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

// Where the sheet has the front, the back and the spine: corner and the most room.
const FRONT: (Vec2, Vec2) = (Vec2::new(0.0, 0.0), Vec2::new(0.70, 1.0));
const BACK: (Vec2, Vec2) = (Vec2::new(0.71, 0.0), Vec2::new(0.29, 0.50));
const SPINE: (Vec2, Vec2) = (Vec2::new(0.71, 0.52), Vec2::new(0.29, 0.48));

/// The corner and size on the sheet for something `real` large.
fn region((corner, room): (Vec2, Vec2), real: Vec2) -> (Vec2, Vec2) {
    (corner, real * (room / real).min_element())
}

/// Paints the sheet: the label, and on a box its back and spine.
fn sheet(medium: Medium, label: &Label<'_>) -> Canvas {
    let inks = colours(label.title);
    let [ground, one, _, cream] = inks;
    let real = medium.label().1;
    let front = region(FRONT, real);
    let size = medium.size();
    let back = region(BACK, Vec2::new(size.x, size.y) * 0.95);
    let spine = region(SPINE, Vec2::new(size.z, size.y) * 0.95);
    let art = label.art.media.or(label.art.front);
    let disc = medium == Medium::Disc;
    let strip = medium == Medium::Marquee || medium == Medium::Tape;
    let which = hash(label.title) / 7 % 4;
    // Where the title stands: from the label's top left, in parts of it.
    let (title_at, title_room) = if disc {
        (Vec2::new(0.5, 0.205), Vec2::new(0.64, 0.19))
    } else if strip {
        (Vec2::new(0.5, 0.50), Vec2::new(if medium == Medium::Tape { 0.70 } else { 0.74 }, 0.62))
    } else {
        (Vec2::new(0.5, 0.185), Vec2::new(0.88, 0.27))
    };
    let shape = real.x / real.y;
    let within = |uv: Vec2, (corner, size): (Vec2, Vec2)| {
        let on = (uv - corner) / size;
        (on.cmpge(Vec2::ZERO).all() && on.cmple(Vec2::ONE).all()).then_some(on)
    };
    let mut canvas = Canvas::paint(Vec2::splat(real.max_element() * 1.2), |uv| {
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
        Texel { colour, rough: 0.35, ..Texel::default() }
    });
    // On the sheet: a place given in parts of the front label, and a height in parts of its height.
    let on = |p: Vec2| front.0 + p * front.1;
    let tall = front.1.y;
    let write = |canvas: &mut Canvas, text: &str, at: Vec2, high: f32, heavy: f32, turn: f32, ink: Vec3| {
        canvas.words(text, at, high, heavy, turn, move |t, cover| t.colour = t.colour.lerp(ink, cover));
    };
    if art.is_none() {
        if let Some(logo) = label.art.logo {
            let (corner, size) = (on(title_at - title_room / 2.0), title_room * front.1);
            canvas.over(corner, size, |p, t| {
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
                write(&mut canvas, line, on(Vec2::new(title_at.x, y)), high * tall, 0.20, 0.0, cream);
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
                write(&mut canvas, line, on(at), high * tall, 0.18, 0.0, ink);
            }
            if disc {
                write(&mut canvas, "WITTYPLAY", on(Vec2::new(0.5, 0.875)), 0.038 * tall, 0.17, 0.0, one);
            }
        }
    }
    if medium == Medium::Box && label.art.spine.is_none() {
        let (lines, high) = fitted(label.title, Vec2::new(spine.1.y * 0.84, spine.1.x * 0.52), 1);
        if let Some(line) = lines.first() {
            write(&mut canvas, line, spine.0 + spine.1 / 2.0, high, 0.20, FRAC_PI_2, cream);
        }
    }
    canvas
}

// The media's own skins.
const LABEL: u8 = 0;
const SHELL: u8 = 1;
const EDGE: u8 = 2;
const METAL: u8 = 3;
const MIRROR: u8 = 4;
const DARK: u8 = 5;
const GOLD: u8 = 6;
const CLEAR: u8 = 7;
const PALE: u8 = 8;
const ART: u8 = 0;
const BRUSHED: u8 = 1;
const PLAIN: u8 = 2;

fn skins(medium: Medium, dvd: bool, title: &str) -> Vec<Skin> {
    let plain = |tint, rough| Skin { relief: 2.0, ..Skin::new(PLAIN, tint, rough) };
    let shell = |tint: [f32; 3]| Skin { coat: 0.3, coat_rough: 0.2, worn: 0.15, ..plain(tint, [0.3, 0.55]) };
    let [ground, one, two, _] = colours(title);
    let body = match medium {
        Medium::Cartridge => [0.055, 0.053, 0.050],
        Medium::CartridgeNotched => [0.17, 0.165, 0.15],
        Medium::CartridgeWide => (one * 0.7).to_array(),
        Medium::Card => two.to_array(),
        Medium::Tape => [0.030, 0.028, 0.027],
        Medium::Floppy => (ground * 1.6).to_array(),
        Medium::Box => (ground * 0.8).to_array(),
        _ => [0.02, 0.02, 0.022],
    };
    let under = if dvd { [0.62, 0.50, 0.78] } else { [0.80, 0.82, 0.86] };
    vec![
        Skin { often: [0.0; 2], coat: 0.6, coat_rough: 0.10, ..Skin::new(ART, [1.0; 3], [0.25, 0.7]) },
        shell(body),
        shell(body.map(|c| c * 0.55 + 0.004)),
        Skin { metal: 1.0, often: [9.0; 2], ..Skin::new(BRUSHED, [0.66, 0.66, 0.68], [0.18, 0.42]) },
        Skin { metal: 1.0, often: [6.0; 2], spun: 0.85, relief: 0.5, ..Skin::new(BRUSHED, under, [0.04, 0.22]) },
        plain([0.008, 0.008, 0.009], [0.5, 0.8]),
        Skin { metal: 1.0, ..plain([0.90, 0.62, 0.22], [0.12, 0.3]) },
        Skin { clear: 0.65, coat: 1.0, coat_rough: 0.02, ..plain([0.10, 0.12, 0.14], [0.02, 0.1]) },
        plain([0.62, 0.60, 0.55], [0.4, 0.6]),
    ]
}

/// The label, facing +z of where it is put.
fn front(form: &mut Form, medium: Medium, z: f32) {
    let (middle, real) = medium.label();
    let (corner, size) = region(FRONT, real);
    form.at(at(middle.x, middle.y, z), |form| stick(form, corner, size, real / 2.0));
}

fn stick(form: &mut Form, corner: Vec2, size: Vec2, half: Vec2) {
    form.skin(LABEL, Lay::Art { corner, size, from: -half, to: half });
    let put = |x: f32, y: f32| Corner { at: Vec3::new(x * half.x, y * half.y, 0.0), uv: Vec2::ZERO };
    form.four([put(-1.0, -1.0), put(1.0, -1.0), put(1.0, 1.0), put(-1.0, 1.0)]);
}

fn plate(form: &mut Form, skin: u8, x: f32, y: f32, z: f32, size: Vec3, corner: f32) {
    form.skin(skin, Lay::Grain(0));
    form.at(at(x, y, z), |form| form.slab(size, corner, (size.min_element() * 0.3).min(0.0012)));
}

fn outlined(form: &mut Form, points: &[(f32, f32)], deep: f32, edge: f32) {
    let points: Vec<Vec2> = points.iter().map(|&p| Vec2::from(p)).collect();
    form.skin(SHELL, Lay::Grain(0));
    kit::extrude(form, &points, deep, edge);
}

fn shape(form: &mut Form, medium: Medium) {
    let size = medium.size();
    let (w, h, d) = (size.x / 2.0, size.y / 2.0, size.z / 2.0);
    match medium {
        Medium::Cartridge => {
            // Round shoulders, over a narrower foot with its contacts.
            let foot = -h + 0.014;
            let mut points = vec![(-w, foot), (w, foot)];
            points.extend((0..=8).map(|k| {
                let a = FRAC_PI_2 * k as f32 / 8.0;
                (w - 0.018 + 0.018 * a.cos(), h - 0.018 + 0.018 * a.sin())
            }));
            points.extend((0..=8).map(|k| {
                let a = FRAC_PI_2 * (1.0 + k as f32 / 8.0);
                (-w + 0.018 + 0.018 * a.cos(), h - 0.018 + 0.018 * a.sin())
            }));
            outlined(form, &points, size.z, 0.0025);
            plate(form, EDGE, 0.0, -h + 0.008, 0.0, Vec3::new(w * 1.62, 0.016, size.z * 0.55), 0.002);
            for k in 0..9 {
                let x = -0.030 + 0.0075 * k as f32;
                plate(form, GOLD, x, -h + 0.006, d * 0.57, Vec3::new(0.0042, 0.011, 0.0006), 0.0002);
            }
            for k in 0..4 {
                let y = h - 0.008 - 0.0046 * k as f32;
                plate(form, EDGE, 0.0, y, d, Vec3::new(0.060, 0.0022, 0.0016), 0.001);
            }
            back(form, w - 0.014, h - 0.030, d);
            front(form, medium, d + 0.0003);
        }
        Medium::CartridgeNotched => {
            // A step cut from each lower corner, and a dip in the head for the thumb.
            let points = [
                (-w + 0.012, -h),
                (w - 0.012, -h),
                (w - 0.012, -h + 0.020),
                (w, -h + 0.020),
                (w, h - 0.004),
                (w - 0.004, h),
                (0.020, h),
                (0.014, h - 0.007),
                (-0.014, h - 0.007),
                (-0.020, h),
                (-w + 0.004, h),
                (-w, h - 0.004),
                (-w, -h + 0.020),
                (-w + 0.012, -h + 0.020),
            ];
            outlined(form, &points, size.z, 0.0018);
            for x in [-1.0, 1.0] {
                for k in 0..5 {
                    let y = 0.020 - 0.008 * k as f32;
                    plate(form, EDGE, x * (w - 0.0055), y, d, Vec3::new(0.007, 0.0034, 0.0016), 0.0012);
                }
            }
            for k in 0..11 {
                let x = -0.0375 + 0.0075 * k as f32;
                plate(form, GOLD, x, -h + 0.008, d, Vec3::new(0.0042, 0.012, 0.0006), 0.0002);
            }
            back(form, w - 0.020, h - 0.016, d);
            front(form, medium, d + 0.0003);
        }
        Medium::CartridgeWide => {
            // Sloped shoulders and two ears.
            let points = [
                (-w + 0.010, -h),
                (w - 0.010, -h),
                (w - 0.010, 0.004),
                (w, 0.012),
                (w, h - 0.020),
                (w - 0.022, h),
                (-w + 0.022, h),
                (-w, h - 0.020),
                (-w, 0.012),
                (-w + 0.010, 0.004),
            ];
            outlined(form, &points, size.z, 0.0028);
            plate(form, EDGE, 0.0, -h + 0.006, d, Vec3::new(0.112, 0.006, 0.0018), 0.002);
            for x in [-1.0, 1.0] {
                form.at(at(x * (w - 0.009), h - 0.022, d), |form| kit::screw(form, 0.0, 0.0, 0.0, 0.0028));
            }
            back(form, w - 0.024, h - 0.022, d);
            front(form, medium, d + 0.0003);
        }
        Medium::Card => {
            let points = [(-w, -h), (w, -h), (w, h - 0.010), (w - 0.010, h), (-w, h)];
            outlined(form, &points, size.z, 0.0009);
            for k in 0..6 {
                let x = -0.0135 + 0.0054 * k as f32;
                plate(form, GOLD, x, h - 0.009, -d, Vec3::new(0.0032, 0.012, 0.0005), 0.0002);
            }
            plate(form, EDGE, 0.0, h - 0.0045, d, Vec3::new(0.022, 0.0022, 0.0012), 0.0008);
            front(form, medium, d + 0.0002);
        }
        Medium::Disc => {
            let (corner, sheet) = region(FRONT, medium.label().1);
            let (inner, label, out) = (0.0075, 0.020, w);
            form.skin(LABEL, Lay::Art { corner, size: sheet, from: Vec2::splat(-out), to: Vec2::splat(out) });
            form.turned(&[(out - 0.0012, d), (label, d)], 96);
            form.skin(METAL, Lay::Around);
            form.turned(&[(out, d - 0.0005), (out - 0.0012, d)], 96);
            form.turned(&[(label, d), (label - 0.0008, d + 0.0002), (label - 0.0016, d)], 96);
            form.skin(CLEAR, Lay::Around);
            form.turned(&[(label - 0.0016, d), (inner, d)], 96);
            form.turned(&[(inner, -d), (label - 0.0016, -d)], 96);
            form.skin(METAL, Lay::Around);
            form.turned(&[(inner, d), (inner, -d)], 48);
            form.turned(&[(out, -d + 0.0005), (out, d - 0.0005)], 96);
            form.skin(MIRROR, Lay::Around);
            form.turned(&[(label - 0.0016, -d), (out * 0.62, -d), (out - 0.0012, -d), (out, -d + 0.0005)], 96);
        }
        Medium::Marquee => {
            plate(form, DARK, 0.0, 0.0, -0.0006, Vec3::new(size.x - 0.004, size.y - 0.004, 0.004), 0.002);
            for y in [-1.0, 1.0] {
                plate(form, METAL, 0.0, y * (h - 0.0025), 0.0, Vec3::new(size.x, 0.005, size.z), 0.002);
            }
            for x in [-1.0, 1.0] {
                plate(form, METAL, x * (w - 0.0025), 0.0, 0.0, Vec3::new(0.005, size.y - 0.008, size.z), 0.002);
                for y in [-1.0, 1.0] {
                    kit::screw(form, x * (w - 0.0025), y * (h - 0.0025), d, 0.0018);
                }
            }
            front(form, medium, 0.0018);
        }
        Medium::Tape => {
            form.skin(SHELL, Lay::Grain(0));
            form.slab(size, 0.004, 0.0016);
            // The thicker lip the tape runs through.
            outlined_lip(form, w, h, d);
            front(form, medium, d + 0.0003);
            back(form, w - 0.0055, h - 0.0055, d);
            // The window, with its two reels and the brown tape on them.
            plate(form, DARK, 0.0, -0.0105, d, Vec3::new(0.066, 0.019, 0.0006), 0.009);
            for (x, wound) in [(-0.021, 0.0090), (0.021, 0.0062)] {
                form.at(at(x, -0.0105, d + 0.0004), |form| {
                    form.skin(EDGE, Lay::Around);
                    form.turned(&[(wound, 0.0), (wound - 0.0004, 0.0004), (0.0054, 0.0004)], 40);
                    form.skin(PALE, Lay::Around);
                    form.turned(&[(0.0054, 0.0), (0.0052, 0.0012), (0.0034, 0.0012), (0.0032, 0.0002)], 40);
                    for k in 0..6 {
                        form.at(Affine3A::from_rotation_z(k as f32 * PI / 3.0), |form| {
                            plate(form, PALE, 0.0028, 0.0, 0.0008, Vec3::new(0.0018, 0.0011, 0.0008), 0.0002);
                        });
                    }
                });
            }
            plate(form, CLEAR, 0.0, -0.0105, d + 0.0022, Vec3::new(0.062, 0.017, 0.0006), 0.008);
            for x in [-1.0, 1.0] {
                for y in [-1.0, 1.0] {
                    kit::screw(form, x * (w - 0.0055), y * (h - 0.0055), d, 0.0019);
                }
            }
        }
        Medium::Floppy => {
            let points = [(-w, -h), (w, -h), (w, h - 0.008), (w - 0.008, h), (-w, h)];
            outlined(form, &points, size.z, 0.0009);
            // The shutter over the disc, at the end that goes in first.
            plate(form, METAL, -0.002, h - 0.017, 0.0, Vec3::new(0.052, 0.032, size.z + 0.0012), 0.0015);
            plate(form, DARK, -0.014, h - 0.018, d + 0.0006, Vec3::new(0.011, 0.022, 0.0004), 0.002);
            form.at(at(0.0, -0.002, -d) * Affine3A::from_rotation_y(PI), |form| {
                form.skin(METAL, Lay::Around);
                form.turned(&[(0.013, 0.0), (0.012, 0.0006), (0.0, 0.0006)], 36);
            });
            plate(form, EDGE, w - 0.006, -h + 0.006, d, Vec3::new(0.0048, 0.0048, 0.0006), 0.0004);
            front(form, medium, d + 0.0003);
        }
        Medium::Box => {
            form.skin(SHELL, Lay::Grain(0));
            form.slab(size, 0.0018, 0.0012);
            front(form, medium, d + 0.0002);
            let real = Vec2::new(size.x, size.y) * 0.95;
            let (corner, sheet) = region(BACK, real);
            form.at(at(0.0, 0.0, -d - 0.0002) * Affine3A::from_rotation_y(PI), |form| {
                stick(form, corner, sheet, real / 2.0);
            });
            let real = Vec2::new(size.z, size.y) * 0.95;
            let (corner, sheet) = region(SPINE, real);
            form.at(at(-w - 0.0002, 0.0, 0.0) * Affine3A::from_rotation_y(-FRAC_PI_2), |form| {
                stick(form, corner, sheet, real / 2.0);
            });
        }
    }
}

/// The back of a shell: a screw in each corner, `x` and `y` from the middle, and a plate with its ridges.
fn back(form: &mut Form, x: f32, y: f32, d: f32) {
    form.at(at(0.0, 0.0, -d) * Affine3A::from_rotation_y(PI), |form| {
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                kit::screw(form, sx * x, sy * y, 0.0, 0.0028);
            }
        }
        plate(form, PALE, 0.0, y * 0.30, 0.0, Vec3::new(x * 1.3, y * 0.70, 0.0007), 0.002);
        for k in 0..4 {
            plate(
                form,
                DARK,
                0.0,
                y * 0.30 + y * 0.20 - y * 0.13 * k as f32,
                0.0004,
                Vec3::new(x, 0.0012, 0.0004),
                0.0004,
            );
        }
        for k in 0..3 {
            plate(form, EDGE, 0.0, -y * 0.45 - 0.005 * k as f32, 0.0, Vec3::new(x * 1.1, 0.0022, 0.0016), 0.001);
        }
    });
}

fn outlined_lip(form: &mut Form, w: f32, h: f32, d: f32) {
    let points = [(-w * 0.72, -h), (w * 0.72, -h), (w * 0.62, -h + 0.014), (-w * 0.62, -h + 0.014)];
    outlined(form, &points, d * 2.0 + 0.0024, 0.0008);
    for x in [-0.020, -0.008, 0.008, 0.020] {
        plate(form, DARK, x, -h + 0.005, d + 0.0012, Vec3::new(0.005, 0.005, 0.0004), 0.0015);
    }
}

/// A game's medium, ready for the card: it is drawn as what is carried (`Standing::remote`). `dvd`: a disc's newer kind.
pub fn build(medium: Medium, dvd: bool, label: &Label<'_>, ways: u32) -> Set {
    let mut form = Form::new(1.0);
    shape(&mut form, medium);
    let canvases = [sheet(medium, label), skin::brushed(5), skin::plain(3)];
    debug_assert!(SIDE == canvases[0].texels.len() / SIDE);
    // The first of a set's forms stands on a floor; only the last, which is carried, is ever drawn.
    from_forms(Tube::default(), skins(medium, dvd, label.title), &canvases, &[form.clone(), form], ways)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_of_the_server_is_read_back() {
        for medium in Medium::ALL {
            assert_eq!(Medium::from_word(medium.word()), medium);
        }
        assert_eq!(Medium::from_word("wax cylinder"), Medium::Cartridge);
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
