//! The "Keyboard shortcuts" page: every key, remote and controller press the app takes, in one place.

use std::cell::Cell;

use crate::settings::{Item, Tone};

// Kept by the thread that draws, which is also the one that hears the keys: two windows in one process, as two journeys
// run side by side are, must not move each other's rows between a look and a press.
thread_local! {
    /// A phone or a television, and whether a keyboard has been typed on: neither has one unless it is attached.
    static SMALL: Cell<bool> = const { Cell::new(false) };
    static TYPED: Cell<bool> = const { Cell::new(false) };
}

pub fn small(small: bool) {
    SMALL.set(small);
}

/// A keyboard's own key was pressed.
pub fn typed() {
    TYPED.set(true);
}

/// Whether the list of keys is offered here.
pub fn offered() -> bool {
    !SMALL.get() || TYPED.get()
}
use crate::video::shortcuts;

/// The keys that work everywhere, then those of pages, and of arranging.
const ANYWHERE: &[(&str, &str)] = &[
    ("Question mark", "This list"),
    ("Arrows", "Move between things"),
    ("Tab and Shift Tab", "Next and previous thing"),
    ("Enter or Space", "Press what has focus"),
    ("Escape or Backspace", "Back"),
    ("Menu key or Shift F10", "What can be done with this"),
    ("Page Up, Page Down, Home", "Scroll"),
    ("Ctrl or Cmd with comma", "Settings"),
    ("Ctrl or Cmd with plus, minus, 0", "Larger, smaller and usual text"),
    ("F11", "Full screen"),
];

const PAGES: &[(&str, &str)] = &[
    ("Slash, or Ctrl or Cmd with K or F", "Search"),
    ("Ctrl or Cmd with 1 to 9", "Go to that place of the menu"),
    ("Ctrl with [ and ]", "Previous and next tab (on a Mac, Cmd with [ goes back)"),
    (".", "Open or close a menu that folds"),
    ("C", "Arrange this page"),
    ("F5", "Ask for the page again"),
];

const REMOTES: &[(&str, &str)] = &[
    ("Remote: OK, Back", "Press, and go back"),
    ("Remote: hold OK", "What can be done with this"),
    ("Controller: A, B, X, Y", "Press, back, options and search"),
    ("Controller: bumpers", "Previous and next tab, from the menu"),
    ("Controller: triggers", "Page up and down"),
    ("N, or the arrows", "Go to the card of a notification; Back closes it"),
];

pub fn items() -> Vec<Item> {
    let mut items = Vec::new();
    let mut group = |title: &str, lines: &mut dyn Iterator<Item = (&str, &str)>| {
        items.push(Item::Heading(title.into()));
        items.extend(lines.map(|(keys, does)| Item::Text(format!("{keys}: {does}"), Tone::Plain)));
    };
    group("Anywhere", &mut ANYWHERE.iter().copied());
    group("On pages", &mut PAGES.iter().copied());
    group("While watching", &mut shortcuts::LINES.iter().map(|line| (line.keys, line.does)));
    group("Remotes and controllers", &mut REMOTES.iter().copied());
    items
}
