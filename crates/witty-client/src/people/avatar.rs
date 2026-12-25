//! What stands for a profile where there is room for a picture: a shape somebody chose, or the first letter of the name,
//! on a colour. The shapes are the same paths every app and the web page draw, so a person looks the same everywhere,
//! and the colour of somebody who chose none comes from the name by the same rule. No picture is ever uploaded.

use witty_client_api::types::{Account, Picture, PictureColour, PictureShape};
use witty_scene::{Fill, NodeId, Paint, Rect, Rgba, Scene, TextStyle};

/// Each shape with its name, as an outline on a grid of 24.
pub const SHAPES: [(PictureShape, &str, &str); 15] = [
    (
        PictureShape::Star,
        "Star",
        "M12 2.5l2.9 6.2 6.6.8-4.9 4.6 1.3 6.6L12 17.4l-5.9 3.3 1.3-6.6L2.5 9.5l6.6-.8z",
    ),
    (
        PictureShape::Heart,
        "Heart",
        "M12 20.5C6.5 16.3 3 13 3 9.2 3 6.6 5 4.6 7.5 4.6c1.7 0 3.4.9 4.5 2.4 1.1-1.5 2.8-2.4 4.5-2.4C19 4.6 21 6.6 21 9.2c0 3.8-3.5 7.1-9 11.3z",
    ),
    (PictureShape::Moon, "Moon", "M20 14.5A8.5 8.5 0 019.5 4a8.5 8.5 0 1010.5 10.5z"),
    (
        PictureShape::Sun,
        "Sun",
        "M12 7a5 5 0 100 10 5 5 0 000-10zM11 1h2v4h-2zM11 19h2v4h-2zM1 11h4v2H1zM19 11h4v2h-4zM4.2 5.6l1.4-1.4 2.8 2.8L7 8.4zM15.6 17l1.4-1.4 2.8 2.8-1.4 1.4zM4.2 18.4L7 15.6 8.4 17l-2.8 2.8zM15.6 7l2.8-2.8 1.4 1.4L17 8.4z",
    ),
    (PictureShape::Bolt, "Bolt", "M13.5 2L5 13.5h5.5L9.5 22 19 10h-5.5z"),
    (PictureShape::Diamond, "Diamond", "M12 2.5l8.5 9.5-8.5 9.5L3.5 12z"),
    (PictureShape::Crown, "Crown", "M4 18.5h16v2H4zM3 7.5l4.8 3.8L12 4.5l4.2 6.8L21 7.5l-1.6 9H4.6z"),
    (
        PictureShape::Flower,
        "Flower",
        "M12 9.2a2.8 2.8 0 100 5.6 2.8 2.8 0 000-5.6zM12 2a3 3 0 100 6 3 3 0 000-6zM12 16a3 3 0 100 6 3 3 0 000-6zM5 9a3 3 0 100 6 3 3 0 000-6zM19 9a3 3 0 100 6 3 3 0 000-6z",
    ),
    (PictureShape::Music, "Music", "M10 3.5v10.2a3.5 3.5 0 102 3.1V7.5h5v-4z"),
    (PictureShape::Planet, "Planet", "M12 6a6 6 0 100 12 6 6 0 000-12zM2.6 15.6l.9 1.7 17.9-8.9-.9-1.7z"),
    (
        PictureShape::Paw,
        "Paw",
        "M12 12c-3 0-5.5 2.5-5.5 5 0 1.7 1.4 2.5 2.8 2.5 1 0 1.8-.5 2.7-.5s1.7.5 2.7.5c1.4 0 2.8-.8 2.8-2.5 0-2.5-2.5-5-5.5-5zM6.5 7.7a1.8 1.8 0 100 3.6 1.8 1.8 0 000-3.6zM10 4.2a1.8 1.8 0 100 3.6 1.8 1.8 0 000-3.6zM14 4.2a1.8 1.8 0 100 3.6 1.8 1.8 0 000-3.6zM17.5 7.7a1.8 1.8 0 100 3.6 1.8 1.8 0 000-3.6z",
    ),
    (PictureShape::Tree, "Tree", "M12 2l7 10h-4l4 6h-6v4h-2v-4H5l4-6H5z"),
    (
        PictureShape::Rocket,
        "Rocket",
        "M12 2c3 2.5 4.5 6 4.5 10v5h-9v-5C7.5 8 9 4.5 12 2zM7.5 13L4 17v3l3.5-2zM16.5 13l3.5 4v3l-3.5-2zM10.5 18h3L12 22z",
    ),
    (
        PictureShape::Gamepad,
        "Gamepad",
        "M7 7h10a5 5 0 015 5v3.5a3.5 3.5 0 01-6.3 2.1L14.5 16h-5l-1.2 1.6A3.5 3.5 0 012 15.5V12a5 5 0 015-5zM7 10v1.5H5.5v2H7V15h2v-1.5h1.5v-2H9V10zM16 10a1.25 1.25 0 100 2.5 1.25 1.25 0 000-2.5zM18.5 12.5a1.25 1.25 0 100 2.5 1.25 1.25 0 000-2.5z",
    ),
    (PictureShape::Book, "Book", "M5 3h12a2 2 0 012 2v16H7a2 2 0 01-2-2zM7 17v2h10v-2zM8 6v2h8V6z"),
];

/// The colours of names, all dark enough for white words.
const NAMES: [[u8; 3]; 10] = [
    [0xc9, 0x30, 0x2f],
    [0xb8, 0x50, 0x0d],
    [0x99, 0x69, 0x0a],
    [0x2e, 0x7d, 0x3c],
    [0x0e, 0x7c, 0x6f],
    [0x0a, 0x6f, 0xb8],
    [0x3e, 0x5b, 0xd0],
    [0x7f, 0x46, 0xb8],
    [0xbd, 0x2f, 0x85],
    [0x8d, 0x64, 0x44],
];

/// The colours to pick from, with their names and where each is among [`NAMES`].
pub const COLOURS: [(PictureColour, &str, usize); 8] = [
    (PictureColour::Red, "Red", 0),
    (PictureColour::Orange, "Orange", 1),
    (PictureColour::Yellow, "Yellow", 2),
    (PictureColour::Green, "Green", 3),
    (PictureColour::Teal, "Teal", 4),
    (PictureColour::Blue, "Blue", 5),
    (PictureColour::Purple, "Purple", 7),
    (PictureColour::Pink, "Pink", 8),
];

const WHITE: Rgba = Rgba([255; 4]);
/// What an icon's name starts with when the rest of it is the outline itself.
const OUTLINE: &str = "outline:";

/// What stands for somebody.
#[derive(Clone, Debug, PartialEq)]
pub struct Avatar {
    pub colour: Rgba,
    /// The outline of the shape, or none for the letter.
    shape: Option<&'static str>,
    letter: String,
}

fn solid(at: usize) -> Rgba {
    let [r, g, b] = NAMES[at % NAMES.len()];
    Rgba([r, g, b, 255])
}

/// The colour of a name: the rule of the web page, which counts in UTF-16.
pub fn colour_of_name(name: &str) -> Rgba {
    let hash = name.chars().fold(0u32, |hash, letter| {
        let mut units = [0u16; 2];
        let first = letter.encode_utf16(&mut units)[0];
        hash.wrapping_mul(31).wrapping_add(u32::from(first))
    });
    solid(hash as usize % NAMES.len())
}

/// The colour as `#rrggbb`, for a sample of it.
pub fn hex(colour: &PictureColour) -> String {
    let at = COLOURS.iter().find(|(known, ..)| known == colour).map_or(5, |(.., at)| *at);
    let [r, g, b] = NAMES[at];
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Avatar {
    /// A picture this app doesn't know is the letter, as for somebody who chose none.
    pub fn new(name: &str, picture: Option<&Picture>) -> Self {
        let letter = name.trim().chars().next().map(|letter| letter.to_uppercase().collect()).unwrap_or_default();
        let known = picture.and_then(|picture| {
            let shape = SHAPES.iter().find(|(shape, ..)| *shape == picture.shape)?.2;
            let colour = COLOURS.iter().find(|(colour, ..)| *colour == picture.colour)?.2;
            Some((shape, solid(colour)))
        });
        match known {
            Some((shape, colour)) => Self { colour, shape: Some(shape), letter },
            None => Self { colour: colour_of_name(name.trim()), shape: None, letter },
        }
    }

    pub fn of(account: &Account) -> Self {
        Self::new(called(account), account.picture.as_ref())
    }

    /// Draws it round, as large as `at` is wide.
    pub fn draw(&self, scene: &mut Scene, key: &str, at: Rect, scroller: Option<usize>, ring: Option<(f32, Rgba)>) {
        let paint = Paint::Box { fill: Fill::Solid(self.colour), radius: at.w * 0.22, border: ring };
        scene.push(key, at, scroller, paint);
        match self.shape {
            Some(shape) => {
                let side = at.w * 0.58;
                let inside = Rect::new(at.x + (at.w - side) / 2.0, at.y + (at.h - side) / 2.0, side, side);
                let paint = Paint::Icon { name: format!("{OUTLINE}{shape}"), color: WHITE };
                scene.push(&format!("{key}/shape"), inside, scroller, paint);
            }
            None => {
                let inside = Rect::new(at.x, at.y + at.h * 0.22, at.w, at.h * 0.56);
                let style = TextStyle::new(at.w * 0.42, WHITE).bold().centered();
                let paint = Paint::Text { text: self.letter.clone(), style };
                scene.push(&format!("{key}/letter"), inside, scroller, paint);
            }
        }
        debug_assert!(scene.nodes.iter().any(|node| node.id == NodeId::of(key)));
    }
}

/// What to call somebody: the profile's name, or the name they sign in with.
pub fn called(account: &Account) -> &str {
    account.display_name.as_deref().filter(|name| !name.trim().is_empty()).unwrap_or(&account.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_names_colour_is_the_web_pages() {
        // Worked out by the web page's own rule: h = h * 31 + code, modulo ten.
        assert_eq!(colour_of_name("A"), solid(65 % 10));
        assert_eq!(colour_of_name("AB"), solid((65 * 31 + 66) % 10));
        assert_eq!(colour_of_name(""), solid(0));
    }

    #[test]
    fn a_picture_from_a_newer_server_is_the_letter() {
        let picture = Picture { shape: PictureShape::Unknown, colour: PictureColour::Red };
        let avatar = Avatar::new("mara", Some(&picture));
        assert_eq!((avatar.shape, avatar.letter.as_str()), (None, "M"));
        let picture = Picture { shape: PictureShape::Star, colour: PictureColour::Red };
        assert_eq!(Avatar::new("mara", Some(&picture)).colour, solid(0));
    }
}
