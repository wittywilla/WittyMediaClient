//! What games come on, each in our own shape: cartridges of three kinds, a card, a disc, a tape, a floppy, a cabinet's
//! marquee and a box. Their shapes are baked (`bake.rs`); the games beside a console are put together from them into one
//! [`Set`] with one sheet of labels, each game a part of it that moves by itself.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, Mat4, Quat, Vec2, Vec3};

use super::bake::Geometry;
use super::kit;
use super::labels::{self, Face, Label, colours, region};
use crate::sets::form::{Corner, Form, Lay, at};
use crate::sets::skin;
use crate::sets::{Level, PARTS, SHADE, Set, Skin, Tube, from_forms};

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
    pub(super) fn label(self) -> (Vec2, Vec2) {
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

// The skins of the games' set: what all share, and after them each game's own shell and its darker edge.
const LABEL: u8 = 0;
const METAL: u8 = 1;
const MIRROR: u8 = 2;
const DARK: u8 = 3;
const GOLD: u8 = 4;
const CLEAR: u8 = 5;
const PALE: u8 = 6;
const SHELL: u8 = 8;
const EDGE: u8 = 9;
// Its two sheets: the labels, and the plain one.
const ART: u8 = 0;
const PLAIN: u8 = 1;
/// How far apart the games are built, so that none shades another; [`moved`] takes it back.
const APART: f32 = 0.6;

fn plain(tint: [f32; 3], rough: [f32; 2]) -> Skin {
    Skin { relief: 2.0, ..Skin::new(PLAIN, tint, rough) }
}

/// A game's shell and edge, coloured by what it is and its title.
fn shells(medium: Medium, title: &str) -> [Skin; 2] {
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
    [shell(body), shell(body.map(|c| c * 0.55 + 0.004))]
}

/// The skins of a set with these games. `dvd`: the discs' newer kind.
fn skins(games: &[(Medium, Label<'_>)], dvd: bool) -> Vec<Skin> {
    let under = if dvd { [0.62, 0.50, 0.78] } else { [0.80, 0.82, 0.86] };
    let metal = |tint, rough| Skin { metal: 1.0, relief: 0.5, ..plain(tint, rough) };
    let mut skins = vec![
        Skin { often: [0.0; 2], coat: 0.6, coat_rough: 0.10, ..Skin::new(ART, [1.0; 3], [0.25, 0.7]) },
        metal([0.66, 0.66, 0.68], [0.18, 0.42]),
        Skin { spun: 0.85, ..metal(under, [0.04, 0.22]) },
        plain([0.008, 0.008, 0.009], [0.5, 0.8]),
        metal([0.90, 0.62, 0.22], [0.12, 0.3]),
        Skin { clear: 0.65, coat: 1.0, coat_rough: 0.02, ..plain([0.10, 0.12, 0.14], [0.02, 0.1]) },
        plain([0.62, 0.60, 0.55], [0.4, 0.6]),
        plain([0.0; 3], [0.5, 0.5]),
    ];
    for (medium, label) in games {
        skins.extend(shells(*medium, label.title));
    }
    skins
}

/// The label, facing +z of where it is put.
fn front(form: &mut Form, medium: Medium, z: f32) {
    let (middle, real) = medium.label();
    let (corner, size) = region(medium, Face::Front, real);
    form.at(at(middle.x, middle.y, z), |form| stick(form, corner, size, real / 2.0));
}

fn stick(form: &mut Form, corner: Vec2, size: Vec2, half: Vec2) {
    form.skin(LABEL, Lay::Art { corner, size, from: -half, to: half });
    let put = |x: f32, y: f32| Corner { at: Vec3::new(x * half.x, y * half.y, 0.0), uv: Vec2::ZERO };
    form.four([put(-1.0, -1.0), put(1.0, -1.0), put(1.0, 1.0), put(-1.0, 1.0)]);
}

/// A screw head on what looks along +z, in the media's own skins.
fn screw(form: &mut Form, x: f32, y: f32, z: f32, size: f32) {
    form.at(at(x, y, z), |form| {
        form.skin(METAL, Lay::Around);
        form.turned(&[(size, 0.0), (size * 0.9, size * 0.3), (size * 0.55, size * 0.45), (0.0, size * 0.5)], 16);
        plate(form, DARK, 0.0, 0.0, size * 0.45, Vec3::new(size * 1.3, size * 0.22, size * 0.2), 0.0001);
    });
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
                form.at(at(x * (w - 0.009), h - 0.022, d), |form| screw(form, 0.0, 0.0, 0.0, 0.0028));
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
            let (corner, sheet) = region(medium, Face::Front, medium.label().1);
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
                    screw(form, x * (w - 0.0025), y * (h - 0.0025), d, 0.0018);
                }
            }
            front(form, medium, 0.0018);
            // Its back: a card with the maker's lines, and the two springs that hold it in the header.
            form.at(at(0.0, 0.0, -0.0027) * Affine3A::from_rotation_y(PI), |form| {
                plate(form, PALE, 0.0, 0.0, 0.0, Vec3::new(0.070, 0.030, 0.0006), 0.002);
                for k in 0..4 {
                    let long = if k == 3 { 0.034 } else { 0.056 };
                    plate(form, DARK, 0.0, 0.009 - 0.006 * k as f32, 0.0004, Vec3::new(long, 0.0016, 0.0004), 0.0004);
                }
                for x in [-0.064, 0.064] {
                    plate(form, METAL, x, 0.0, 0.0008, Vec3::new(0.016, 0.040, 0.0016), 0.002);
                    screw(form, x, 0.012, 0.0016, 0.0024);
                    screw(form, x, -0.012, 0.0016, 0.0024);
                }
            });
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
                    screw(form, x * (w - 0.0055), y * (h - 0.0055), d, 0.0019);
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
            let (corner, sheet) = region(medium, Face::Back, real);
            form.at(at(0.0, 0.0, -d - 0.0002) * Affine3A::from_rotation_y(PI), |form| {
                stick(form, corner, sheet, real / 2.0);
            });
            let real = Vec2::new(size.z, size.y) * 0.95;
            let (corner, sheet) = region(medium, Face::Spine, real);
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
                screw(form, sx * x, sy * y, 0.0, 0.0028);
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

/// One medium's shape with its soft shadows, for the bake: `ways` rays to a point.
pub(super) fn shaped(medium: Medium, ways: u32) -> Geometry {
    let mut form = Form::new(1.0);
    shape(&mut form, medium);
    // The first of a set's forms stands on a floor and is not wanted here.
    let mut floor = Form::new(1.0);
    floor.slab(Vec3::splat(0.001), 0.0002, 0.0001);
    let template = [(medium, Label { title: "", console: "", art: labels::Art::default() })];
    let set = from_forms(Tube::default(), skins(&template, false), &[], &[floor, form], ways);
    Geometry::of_last(set)
}

/// The games beside a console as one set, drawn once as what is carried (`Standing::remote`), its parts placed by
/// [`moved`]. At most six; `None` if the program's own files can't be read. Takes a moment: not for the thread that draws.
pub fn rack(games: &[(Medium, Label<'_>)], dvd: bool) -> Option<Set> {
    let games = &games[..games.len().min(labels::MOST)];
    let mut vertices = Vec::new();
    let (mut solid, mut clear) = (Vec::new(), Vec::new());
    for (k, (medium, _)) in games.iter().enumerate() {
        let shape = super::bake::medium(*medium)?;
        let base = vertices.len() as u32;
        let cell = labels::cell(k);
        vertices.extend(shape.vertices.into_iter().map(|mut p| {
            p.at[0] += APART * k as f32;
            if p.kind[0] == LABEL {
                p.uv = [p.uv[0] + cell.x, p.uv[1] + cell.y];
            } else if p.kind[0] >= SHELL {
                p.kind[0] += 2 * k as u8;
            }
            p.kind[1] = part(k);
            p
        }));
        let level = shape.levels.first()?;
        let range = |(from, to): (u32, u32)| shape.corners[from as usize..to as usize].iter().map(move |&c| base + c);
        solid.extend(range(level.solid));
        clear.extend(range(level.clear));
    }
    let ends = solid.len() as u32;
    let mut corners = solid;
    corners.extend(clear);
    let level = Level { solid: (0, ends), screen: (ends, ends), clear: (ends, corners.len() as u32) };
    Some(Set {
        tube: Tube::default(),
        vertices,
        corners,
        // It is only ever carried, which draws the last; the first is what a screen would be looked for in.
        levels: vec![level, level],
        skins: skins(games, dvd),
        sheets: [labels::sheet(games), skin::plain(3)].iter().map(skin::Canvas::finish).collect(),
        shade: vec![255; SHADE * SHADE],
        reach: Vec2::ONE,
    })
}

/// The number of the `k`th game's part.
fn part(k: usize) -> u8 {
    k as u8 + 1
}

/// `Standing::moved` for the games' set: where each game is now, in the console's own places, in the order given to [`rack`].
pub fn moved(poses: &[(Vec3, Quat)]) -> Vec<Mat4> {
    let mut moved = vec![Mat4::IDENTITY; PARTS];
    for (k, &(pos, turn)) in poses.iter().take(labels::MOST).enumerate() {
        moved[usize::from(part(k))] =
            Mat4::from_rotation_translation(turn, pos) * Mat4::from_translation(Vec3::X * -APART * k as f32);
    }
    moved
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
    fn six_games_are_one_set_that_takes_little_memory() {
        let games: Vec<(Medium, Label<'_>)> = Medium::ALL
            .into_iter()
            .take(6)
            .map(|m| (m, Label { title: "Comet Courier", console: "Orbit", art: labels::Art::default() }))
            .collect();
        let set = rack(&games, false).expect("the games' set");
        assert_eq!(set.sheets.len(), 2);
        let bytes: usize = set.sheets.iter().flatten().flatten().map(Vec::len).sum();
        assert!(bytes < 24 << 20, "{bytes}");
        assert!(set.skins.len() <= crate::sets::SKINS);
        assert_eq!(set.vertices.iter().map(|p| p.kind[1]).max(), Some(6));
        assert!(set.corners.iter().all(|&c| (c as usize) < set.vertices.len()));
        // No shape uses a skin that is another game's, or none.
        for medium in Medium::ALL {
            let own = super::super::bake::medium(medium).expect("its file").vertices;
            assert!(own.iter().all(|p| p.kind[0] <= EDGE), "{medium:?}");
        }
        // Each comes to stand where it is told to, wherever it was built.
        let to = Vec3::new(0.2, 0.6, 0.1);
        let moved = moved(&[(to, Quat::IDENTITY); 6]);
        for k in 0..6 {
            let own = set.vertices.iter().filter(|p| p.kind[1] == part(k));
            let middle = own.map(|p| moved[usize::from(part(k))].transform_point3(Vec3::from_array(p.at)));
            assert!(middle.into_iter().all(|p| p.distance(to) < 0.13), "{k}");
        }
    }
}
