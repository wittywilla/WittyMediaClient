//! Game consoles that stand by the television, each on its own little table with a rack of the person's games: a cartridge,
//! a disc, a tape, whatever the game came on. It is picked up, put in by hand, and the game plays on the set's glass.
//!
//! All of it is ours: the shapes, the names and the labels. None is a copy of anybody's console, controller or cartridge.
//! Each console and each game's medium is a [`Set`] like a television (`sets/`), drawn by the same renderer. What the hands
//! do with them is `play.rs`.
//!
//! A console's set has its origin on the floor under the table's middle and looks along +z. A medium's set has its origin
//! in the medium's middle, its label towards +z and its top towards +y.

use glam::{Affine3A, Mat4, Quat, Vec3};

use crate::sets::form::Form;
use crate::sets::skin::Canvas;
use crate::sets::{PARTS, Part, Set, Skin};

pub mod bake;
mod cabinet;
mod kit;
mod labels;
pub mod media;
mod micro;
mod orbit;
pub mod play;
mod porthole;
pub mod stand;
mod stepper;
mod today;

pub use labels::{Art, Label};
pub use media::Medium;
pub use play::Play;

/// How high the table's top is.
pub const TOP: f32 = 0.50;
/// Where on the table the console stands, and the rack of games.
pub const CONSOLE_X: f32 = -0.17;
pub const RACK_X: f32 = 0.235;

/// A flat thing lying down, its label up and its top away from the person.
pub const LYING: Quat = Quat::from_xyzw(-std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2);

/// Where a medium sits in a console.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    pub medium: Medium,
    /// Its middle when it is in, and how it is turned.
    pub at: Vec3,
    pub turn: Quat,
    /// From there to where it starts on its way in.
    pub approach: Vec3,
    /// The lid or tray has to be open for it, and shut for the game to start.
    pub door: bool,
}

/// How a console's lid, tray or flap moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Door {
    None,
    /// It swings about a line, so far in radians, when its button is pressed.
    Lid {
        about: Vec3,
        along: Vec3,
        far: f32,
    },
    /// It slides out, carrying the disc, when its button is pressed.
    Tray {
        out: Vec3,
    },
    /// A dust flap that gives way by itself to what comes in.
    Flap {
        about: Vec3,
        along: Vec3,
        far: f32,
    },
}

/// What can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Power,
    /// Opens or shuts the lid or tray.
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub control: Control,
    pub at: Vec3,
    pub radius: f32,
    /// How it goes when pressed or switched.
    pub travel: Vec3,
}

/// The numbers of the parts that move.
pub(crate) const DOOR: u8 = 1;
pub(crate) const POWER: u8 = 2;
pub(crate) const OPEN: u8 = 3;
/// The lit face of the power lamp: it is inside the case while the lamp is off.
pub(crate) const LIT: u8 = 4;

/// What a console is, beside its shape.
pub struct About {
    pub name: &'static str,
    pub docks: &'static [Dock],
    pub door: Door,
    pub buttons: &'static [Button],
    /// Into the case from the lamp.
    pub lamp_hides: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    /// 1977: a round cream and orange pod with a cartridge slot on its crown.
    Orbit,
    /// 1987: a stepped black box with a dust flap, for the wide and the notched cartridges.
    Stepper,
    /// 1984: a home computer with a tape door and a floppy slot.
    Micro,
    /// 1996: a blue disc player whose lid, with its round window, opens like a book.
    Porthole,
    /// Today: oak and pale stone, with a disc tray, a card slot and a reader on top for boxed games.
    Today,
    /// A table arcade cabinet that takes a game's marquee.
    Cabinet,
}

impl Model {
    pub const ALL: [Self; 6] = [Self::Orbit, Self::Stepper, Self::Micro, Self::Porthole, Self::Today, Self::Cabinet];

    pub const fn file(self) -> &'static str {
        match self {
            Self::Orbit => "orbit",
            Self::Stepper => "stepper",
            Self::Micro => "micro",
            Self::Porthole => "porthole",
            Self::Today => "today",
            Self::Cabinet => "cabinet",
        }
    }

    pub fn about(self) -> About {
        match self {
            Self::Orbit => orbit::about(),
            Self::Stepper => stepper::about(),
            Self::Micro => micro::about(),
            Self::Porthole => porthole::about(),
            Self::Today => today::about(),
            Self::Cabinet => cabinet::about(),
        }
    }

    pub fn accepts(self, medium: Medium) -> bool {
        self.about().docks.iter().any(|dock| dock.medium == medium)
    }

    /// The console that stands there for a game on this medium. `dvd`: a disc that is a newer console's.
    pub fn for_medium(medium: Medium, dvd: bool) -> Self {
        match medium {
            Medium::Cartridge => Self::Orbit,
            Medium::CartridgeNotched | Medium::CartridgeWide => Self::Stepper,
            Medium::Tape | Medium::Floppy => Self::Micro,
            Medium::Disc if !dvd => Self::Porthole,
            Medium::Disc | Medium::Card | Medium::Box => Self::Today,
            Medium::Marquee => Self::Cabinet,
        }
    }

    /// Where each part is, with the door so far open (0 to 1), the power switched or not, and the open button pressed so far.
    pub fn moved(self, door: f32, power: bool, pressed: f32) -> Vec<Mat4> {
        let about = self.about();
        let mut moved = vec![Mat4::IDENTITY; PARTS];
        let turned = |at: Vec3, along: Vec3, angle: f32| {
            Mat4::from_translation(at) * Mat4::from_axis_angle(along, angle) * Mat4::from_translation(-at)
        };
        moved[usize::from(DOOR)] = match about.door {
            Door::None => Mat4::IDENTITY,
            Door::Lid { about, along, far } | Door::Flap { about, along, far } => turned(about, along, far * door),
            // A tray is made pulled out, so that its soft shadows are those of where it is seen.
            Door::Tray { out } => Mat4::from_translation(out * (door - 1.0)),
        };
        for button in about.buttons {
            let (part, much) = match button.control {
                Control::Power => (POWER, f32::from(u8::from(power))),
                Control::Open => (OPEN, pressed),
            };
            moved[usize::from(part)] = Mat4::from_translation(button.travel * much);
        }
        if !power {
            moved[usize::from(LIT)] = Mat4::from_translation(about.lamp_hides);
        }
        moved
    }

    /// Its skins, its sheets and what shapes it.
    fn made(self) -> (Vec<Skin>, Vec<Canvas>, fn(&mut Form)) {
        match self {
            Self::Orbit => orbit::made(),
            Self::Stepper => stepper::made(),
            Self::Micro => micro::made(),
            Self::Porthole => porthole::made(),
            Self::Today => today::made(),
            Self::Cabinet => cabinet::made(),
        }
    }

    /// The console with its table and rack, from its baked file and freshly painted. `None` if the program's own file can't
    /// be read. Takes a moment: not for the thread that draws.
    pub fn load(self) -> Option<Set> {
        let shape = bake::console(self)?;
        let (skins, canvases, _) = self.made();
        Some(shape.into_set(skins, canvases.iter().map(Canvas::finish).collect()))
    }
}

/// The rack's rows.
const ROWS: usize = 3;

/// Too wide to have another beside it.
fn alone(medium: Medium) -> bool {
    medium.size().x > 0.125
}

/// Which row and column each of these gets, in their order: the low ones in front, so that nothing hides a label, two beside
/// each other where they are narrow, and none for what the rack has no room for.
pub fn places(media: &[Medium]) -> Vec<Option<(usize, usize)>> {
    let mut order: Vec<usize> = (0..media.len()).collect();
    order.sort_by(|&a, &b| media[a].size().y.total_cmp(&media[b].size().y));
    let mut places = vec![None; media.len()];
    let (mut row, mut column) = (0, 0);
    for k in order {
        if alone(media[k]) && column > 0 {
            (row, column) = (row + 1, 0);
        }
        if row >= ROWS {
            continue;
        }
        places[k] = Some((row, column));
        column += 1;
        if alone(media[k]) || column == 2 {
            (row, column) = (row + 1, 0);
        }
    }
    places
}

/// Where a game stands in its place in the rack.
pub fn home(medium: Medium, (row, column): (usize, usize)) -> (Vec3, Quat) {
    let size = medium.size();
    let x = RACK_X + if alone(medium) { 0.0 } else { (column as f32 - 0.5) * 0.135 };
    let step = kit::step(row);
    // Leaning back a little, on its step.
    let turn = Quat::from_rotation_x(-0.16);
    let at = Vec3::new(x, step.y, step.z) + turn * Vec3::Y * (size.y / 2.0);
    (at, turn)
}

pub(crate) fn place(at: Vec3, turn: Quat) -> Affine3A {
    Affine3A::from_rotation_translation(turn, at)
}

pub(crate) const fn part(name: &'static str) -> Part {
    Part { name, about: Vec3::ZERO, along: Vec3::Y, slides: 0.0 }
}

/// The parts a console's set has, by number.
pub const fn parts() -> &'static [Part] {
    const PARTS: &[Part] = &[part("body"), part("door"), part("power"), part("open"), part("lit lamp")];
    PARTS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_medium_has_a_console_that_takes_it() {
        for medium in Medium::ALL {
            for dvd in [false, true] {
                assert!(Model::for_medium(medium, dvd).accepts(medium), "{medium:?}");
            }
        }
    }

    #[test]
    fn a_lamp_that_is_off_is_inside_its_case() {
        for model in Model::ALL {
            let off = model.moved(0.0, false, 0.0)[usize::from(LIT)];
            assert_ne!(off, Mat4::IDENTITY, "{model:?}");
            assert_eq!(model.moved(0.0, true, 0.0)[usize::from(LIT)], Mat4::IDENTITY);
        }
    }

    #[test]
    fn the_low_ones_stand_in_front() {
        let places = places(&[Medium::Box, Medium::Disc, Medium::Card]);
        assert_eq!(places, [Some((1, 0)), Some((0, 1)), Some((0, 0))]);
    }

    #[test]
    fn games_in_the_rack_keep_apart() {
        for medium in Medium::ALL {
            let media = [medium, Medium::Box, medium, Medium::Card, medium];
            let spots: Vec<Vec3> =
                places(&media).iter().zip(media).filter_map(|(place, m)| place.map(|p| home(m, p).0)).collect();
            for (k, a) in spots.iter().enumerate() {
                assert!(spots[k + 1..].iter().all(|b| a.distance(*b) > 0.05), "{medium:?}");
            }
        }
    }
}
