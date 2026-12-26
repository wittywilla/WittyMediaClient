//! Television sets that stand in a room and can be walked around, each of its own time, with the remote that came with it.
//! All of it is ours: the shapes (`form.rs`), what they are covered with (`skin.rs`), the names on them (`letters.rs`), and
//! the sounds they make (`sound.rs`).
//!
//! A set's front looks along +z; its origin is the floor under its middle. Whatever moves is a part of its own.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

mod around;
mod bits;
pub mod draw;
mod eighties;
mod fifties;
pub mod form;
pub mod letters;
mod nineties;
pub mod probe;
pub mod rays;
mod seventies;
pub mod skin;
pub mod sound;
mod stored;
pub(crate) mod today;

use form::Form;
use rays::Rays;

/// When a set is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Era {
    /// 1955: a wooden console on legs.
    Fifties,
    /// 1974: printed walnut with two dials, on a chrome stand.
    Seventies,
    /// 1984: a black box on a rack.
    Eighties,
    /// 1998: a silver pebble around a nearly flat tube.
    Nineties,
    /// A sheet of glass on an oak easel.
    Today,
}

impl Era {
    pub const ALL: [Self; 5] = [Self::Fifties, Self::Seventies, Self::Eighties, Self::Nineties, Self::Today];

    /// The name on its badge.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fifties => "Wittyvision",
            Self::Seventies => "WittyTone De Luxe",
            Self::Eighties => "WITTYTRON 2000",
            Self::Nineties => "Wittron SuperCurve",
            Self::Today => "witty.",
        }
    }

    /// How high it is, without its aerial.
    pub const fn high(self) -> f32 {
        match self {
            Self::Fifties => 0.875,
            Self::Seventies => 0.927,
            Self::Eighties => 0.954,
            Self::Nineties => 1.086,
            Self::Today => 1.334,
        }
    }

    /// It knows no colours.
    pub const fn tube_is_grey(self) -> bool {
        matches!(self, Self::Fifties)
    }

    /// It has a tube, and all that comes with one: static, a whine, a glass that is charged.
    pub const fn has_tube(self) -> bool {
        !matches!(self, Self::Today)
    }

    /// The name its file has.
    pub const fn file(self) -> &'static str {
        match self {
            Self::Fifties => "fifties",
            Self::Seventies => "seventies",
            Self::Eighties => "eighties",
            Self::Nineties => "nineties",
            Self::Today => "today",
        }
    }
}

/// How something is made to look, as the shader has it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Skin {
    /// Times what its sheet has.
    pub tint: [f32; 3],
    /// How much clear lacquer is over it.
    pub coat: f32,
    /// Which sheet, how often it is on a metre each way (0: it is laid out already), and how deep its relief is.
    pub sheet: f32,
    pub often: [f32; 2],
    pub relief: f32,
    /// The least and the most rough it gets.
    pub rough: [f32; 2],
    pub metal: f32,
    /// How much cloth catches light along its edges.
    pub sheen: f32,
    pub glow: [f32; 3],
    /// What it mirrors when looked at straight.
    pub mirror: f32,
    pub coat_rough: f32,
    /// How much its mirroring is drawn out across its grain, as on spun or brushed metal.
    pub spun: f32,
    /// How much its edges are worn, and how much dust lies on it.
    pub worn: f32,
    pub dust: f32,
    /// 1: every second leaf is turned over, as veneer is laid.
    pub matched: f32,
    /// How much is seen through it: 0 is nothing.
    pub clear: f32,
    pub spare: [f32; 2],
}

impl Skin {
    pub const fn new(sheet: u8, tint: [f32; 3], rough: [f32; 2]) -> Self {
        Self {
            tint,
            coat: 0.0,
            sheet: sheet as f32,
            often: [4.0; 2],
            relief: 1.0,
            rough,
            metal: 0.0,
            sheen: 0.0,
            glow: [0.0; 3],
            mirror: 0.04,
            coat_rough: 0.08,
            spun: 0.0,
            worn: 0.0,
            dust: 0.0,
            matched: 0.0,
            clear: 0.0,
            spare: [0.0; 2],
        }
    }
}

/// How many skins and moving parts a set can have.
pub const SKINS: usize = 32;
pub const PARTS: usize = 32;

/// What a part does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub name: &'static str,
    /// What it turns about or slides along.
    pub about: Vec3,
    pub along: Vec3,
    /// It slides so far; 0: it turns.
    pub slides: f32,
}

/// A point as the graphics card has it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub at: [f32; 3],
    pub uv: [f32; 2],
    /// Folded into a square.
    pub normal: [i16; 2],
    pub along: [i8; 4],
    /// Which skin, which part, how open it is, and how much of an edge.
    pub kind: [u8; 4],
}

/// Triangles that follow each other: what is solid, the picture, and what is seen through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub solid: (u32, u32),
    pub screen: (u32, u32),
    pub clear: (u32, u32),
}

/// One sheet's two pictures, in every size.
pub type Sheet = [Vec<Vec<u8>>; 2];

/// How a set draws its picture.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Tube {
    /// 1: it has no colours.
    pub grey: f32,
    /// How clearly its lines are seen.
    pub lines: f32,
    /// How far the picture is behind the front of its glass, in metres.
    pub deep: f32,
    /// 1: the channel's number is green.
    pub green: f32,
}

/// A set and its remote, ready to be handed to the graphics card.
pub struct Set {
    pub tube: Tube,
    pub vertices: Vec<Vertex>,
    pub corners: Vec<u32>,
    /// The set, from the finest to the coarsest, then the remote.
    pub levels: Vec<Level>,
    pub skins: Vec<Skin>,
    pub sheets: Vec<Sheet>,
    /// How dark the floor is under it, `SHADE` by `SHADE`, over `reach` to each side.
    pub shade: Vec<u8>,
    pub reach: Vec2,
}

pub const SHADE: usize = 96;
/// How finely the levels are made.
const FINE: [f32; 3] = [1.0, 0.55, 0.28];

/// What a set is made from. The fourth canvas is always the plain one: its marks are used on all the others.
pub(crate) struct Made {
    pub tube: Tube,
    pub skins: Vec<Skin>,
    pub canvases: Vec<skin::Canvas>,
    pub build: fn(&mut Form),
    pub remote: fn(&mut Form),
}

/// How much of a channel's number is seen, so many seconds after the set was switched to it: all of it at once, for a moment,
/// and then none. For [`draw::Standing::channel`].
pub fn number_seen(since: f32) -> f32 {
    if since < 0.0 { 0.0 } else { 1.0 - skin::smooth(1.8, 2.3, since) }
}

/// Which of a set's levels does for an eye this far from it. `light`: on a headset's own chip, which never draws the finest.
pub fn level_at(far: f32, light: bool) -> usize {
    match far {
        far if far > 3.2 => 2,
        far if light || far > 1.6 => 1,
        _ => 0,
    }
}

/// The skin of the picture.
pub const SCREEN: u8 = 31;

fn made(era: Era) -> Made {
    match era {
        Era::Fifties => fifties::made(),
        Era::Seventies => seventies::made(),
        Era::Eighties => eighties::made(),
        Era::Nineties => nineties::made(),
        Era::Today => today::made(),
    }
}

pub fn parts(era: Era) -> &'static [Part] {
    match era {
        Era::Fifties => fifties::PARTS,
        Era::Seventies => seventies::PARTS,
        Era::Eighties => eighties::PARTS,
        Era::Nineties => nineties::PARTS,
        Era::Today => today::PARTS,
    }
}

fn folded(n: Vec3) -> [i16; 2] {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-9);
    let sign = |x: f32| if x >= 0.0 { 1.0 } else { -1.0 };
    let (x, y) = if n.z >= 0.0 { (n.x, n.y) } else { ((1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y)) };
    [x, y].map(|x| (x * 32767.0).round() as i16)
}

/// Builds a set with all its soft shadows, `ways` rays to a point.
pub fn build(era: Era, ways: u32) -> Set {
    let made = made(era);
    from_forms(made.tube, made.skins.clone(), &made.canvases, &forms(&made), ways)
}

fn forms(made: &Made) -> Vec<Form> {
    let mut forms: Vec<Form> = FINE
        .into_iter()
        .map(|fine| {
            let mut form = Form::new(fine);
            (made.build)(&mut form);
            form
        })
        .collect();
    let mut remote = Form::new(1.0);
    (made.remote)(&mut remote);
    forms.push(remote);
    forms
}

/// The same from any forms: the levels of what stands on the floor, and last what is carried.
pub fn from_forms(tube: Tube, skins: Vec<Skin>, canvases: &[skin::Canvas], forms: &[Form], ways: u32) -> Set {
    let mut out = Set {
        tube,
        vertices: Vec::new(),
        corners: Vec::new(),
        levels: Vec::new(),
        sheets: canvases.iter().map(skin::Canvas::finish).collect(),
        skins,
        shade: Vec::new(),
        reach: Vec2::ZERO,
    };
    let ways = rays::spread(ways);
    for (n, form) in forms.iter().enumerate() {
        let remote = n > 0 && n == forms.len() - 1;
        let (points, corners) = form.finish();
        let rays = Rays::new(corners.as_chunks::<3>().0.iter().map(|three| three.map(|k| points[k as usize].at)));
        // The remote is held, so there is nothing under it.
        let floor = !remote;
        let shut_in = |at: Vec3, normal: Vec3, far: f32| {
            let side = normal.any_orthonormal_vector();
            let other = normal.cross(side);
            let start = at + normal * 0.0006;
            let sum: f32 = ways
                .iter()
                .map(|way| {
                    let way = side * way.x + other * way.y + normal * way.z;
                    let down = if floor && way.y < -1e-3 { -at.y / way.y } else { f32::INFINITY };
                    match rays.meet(start, way, far, false) {
                        Some(hit) => (hit.far / far).powi(2) * 0.6,
                        // The floor gives back some of what falls on it, less where the set is over it.
                        None if down < far => 0.45 + 0.55 * (down / far),
                        None => 1.0,
                    }
                })
                .sum();
            sum / ways.len() as f32
        };
        let open =
            rays::each(points.len(), |k| shut_in(points[k].at, points[k].normal, if remote { 0.05 } else { 0.55 }));
        if n == 0 {
            let most = points.iter().fold(Vec3::ZERO, |most, p| most.max(p.at.abs()));
            out.reach = Vec2::new(most.x, most.z).min(Vec2::splat(0.62)) + 0.30;
            let reach = out.reach;
            out.shade = rays::each(SHADE * SHADE, |k| {
                let on = Vec2::new((k % SHADE) as f32 + 0.5, (k / SHADE) as f32 + 0.5) / SHADE as f32 * 2.0 - 1.0;
                let side = Vec3::new(on.x * reach.x, 0.0005, on.y * reach.y);
                let edge = skin::smooth(1.0, 0.75, on.x.abs().max(on.y.abs()));
                let open = {
                    let normal = Vec3::Y;
                    let sum = ways.iter().filter(|way| {
                        let way = Vec3::new(way.x, way.z, way.y);
                        rays.meet(side + normal * 0.0005, way, 1.6, true).is_none()
                    });
                    sum.count() as f32 / ways.len() as f32
                };
                ((1.0 - (1.0 - open) * edge) * 255.0).round() as u8
            });
        }
        let base = out.vertices.len() as u32;
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.vertices.extend(points.iter().zip(&open).map(|(p, open)| {
            let along = (p.along * 127.0).round();
            Vertex {
                at: p.at.to_array(),
                uv: p.uv.to_array(),
                normal: folded(p.normal),
                along: [along.x as i8, along.y as i8, along.z as i8, if p.flip { -127 } else { 127 }],
                kind: [p.skin, p.part, byte(*open), byte(p.edge)],
            }
        }));
        let mut level = [(0, 0); 3];
        for (which, range) in level.iter_mut().enumerate() {
            range.0 = out.corners.len() as u32;
            for three in corners.as_chunks::<3>().0 {
                let skin = points[three[0] as usize].skin;
                let is = if skin == SCREEN {
                    1
                } else if out.skins.get(skin as usize).is_some_and(|skin| skin.clear > 0.0) {
                    2
                } else {
                    0
                };
                if is == which {
                    out.corners.extend(three.map(|k| base + k));
                }
            }
            range.1 = out.corners.len() as u32;
        }
        out.levels.push(Level { solid: level[0], screen: level[1], clear: level[2] });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_there_for_a_moment_only() {
        assert_eq!(number_seen(-1.0), 0.0);
        assert_eq!(number_seen(0.0), 1.0);
        assert_eq!(number_seen(1.5), 1.0);
        assert_eq!(number_seen(2.5), 0.0);
    }

    #[test]
    fn a_headset_never_draws_the_finest() {
        assert_eq!([0.5, 2.0, 5.0].map(|far| level_at(far, false)), [0, 1, 2]);
        assert_eq!([0.5, 2.0, 5.0].map(|far| level_at(far, true)), [1, 1, 2]);
    }
}
