//! Every part the settings are built from, in each of its states, for whoever draws the app: in the theme, the letters
//! and the sizes that are chosen, so that a change to any of them is seen on all of them at once.

use crate::settings::{Chip, Item, Press, Tile, Tone};
use crate::settings_icons;

/// How many states a press goes through.
pub const STATES: usize = 4;

/// The shapes that aren't in the menu's own rows, beside those that are.
const SHAPES: [&str; 12] =
    ["Key", "Shield", "Link", "Tune", "Activity", "Bell", "Remote", "Palette", "Server", "Wand", "Wrench", "Help"];

pub fn items(state: usize) -> Vec<Item> {
    let on = state % 2 == 1;
    let next = || Press::Gallery((state + 1) % STATES);
    let button = |words: &str| Chip::new(words, next());
    let tile = |icon: &str, tint: &str, label: &str| Tile {
        icon: settings_icons::named(icon),
        tint: tint.into(),
        label: label.into(),
        press: Some(next()),
        ..Tile::default()
    };
    let mut items = vec![
        Item::Text("Everything a page of the app can hold. Press for the next choice.".into(), Tone::Quiet),
        Item::Heading("Words".into()),
        Item::Text(
            "What is read. It breaks where the line ends and goes on under itself, however long it is.".into(),
            Tone::Plain,
        ),
        Item::Text("What is said quietly.".into(), Tone::Quiet),
        Item::Text("What went well.".into(), Tone::Good),
        Item::Text("What went wrong.".into(), Tone::Bad),
        Item::Heading("Buttons".into()),
        Item::Chips(vec![
            button("Main").main(),
            button("Usual"),
            button("Takes away").danger(),
            button("Can't be pressed").works(false),
        ]),
        Item::Heading("Choices".into()),
        Item::Chips(
            (0..STATES)
                .map(|at| Chip::new(format!("Choice {}", at + 1), Press::Gallery(at)).chosen(at == state))
                .collect(),
        ),
        Item::Heading("On and off".into()),
        Item::Switch { label: "A switch".into(), on, press: next(), works: true },
        Item::Heading("A row by itself".into()),
        Item::Row { label: "Name".into(), value: format!("Value {}", state + 1), press: next() },
        Item::Heading("Rows together".into()),
        Item::Tile(Tile { value: format!("Value {}", state + 1), ..tile("Settings", "#0a6fb8", "With a value") }),
        Item::Tile(Tile { detail: "More about it".into(), ..tile("Info", "#2e7d3c", "With words under it") }),
        Item::Tile(Tile { here: true, press: None, ..tile("Devices", "#7f46b8", "This one") }),
        Item::Tile(Tile { danger: true, ..tile("Refresh", "", "Takes something away") }),
        Item::Heading("How far something is".into()),
        Item::Progress(Some((state * 33) as i32), "How far".into()),
        Item::Progress(None, "Not known".into()),
        Item::Heading("Words to copy".into()),
        Item::Mono(vec!["ABCDE-FGHIJ".into(), "0123-4567-89".into()]),
        Item::Heading("Shapes".into()),
    ];
    items.extend(SHAPES.into_iter().map(|name| Item::Tile(tile(name, "#5d6474", name))));
    items
}
