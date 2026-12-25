//! What the app does with every film on this device, chosen in the settings: the size of the picture, how the subtitles
//! look, what is skipped, and Back keeping a film in the corner. The player's own menu changes the same choices.

use crate::engine::{SubtitleColor, SubtitleSize, SubtitleStyle};
use crate::settings::{Chip, Item, Press, Tone};
use crate::video::quality::Quality;
use crate::video::segments::{Kind, Skip};
use crate::video::viewing::{Change, Kept, Scope};

/// One choice, for every title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Look(Change),
    Skip(Kind, Skip),
    AutoDrop(bool),
    Corner(bool),
}

const SIZES: [(SubtitleSize, &str); 4] = [
    (SubtitleSize::Small, "Small"),
    (SubtitleSize::Normal, "Normal"),
    (SubtitleSize::Large, "Large"),
    (SubtitleSize::Huge, "Huge"),
];
const STYLES: [(SubtitleStyle, &str); 4] = [
    (SubtitleStyle::Plain, "Plain"),
    (SubtitleStyle::Outline, "Outline"),
    (SubtitleStyle::Shadow, "Shadow"),
    (SubtitleStyle::Box, "On a dark box"),
];
const COLORS: [(SubtitleColor, &str, &str); 4] = [
    (SubtitleColor::White, "White", "#ffffff"),
    (SubtitleColor::Yellow, "Yellow", "#ffe600"),
    (SubtitleColor::Cyan, "Cyan", "#00e5ff"),
    (SubtitleColor::Green, "Green", "#4cff4c"),
];

/// The choices with one of them changed. What a title has of its own stays.
pub fn with(kept: &Kept, set: Set) -> Kept {
    let mut kept = kept.clone();
    match set {
        Set::Look(change) => kept.change(Scope::Everything, "", change),
        Set::Skip(kind, skip) => kept.skips.set(kind, skip),
        Set::AutoDrop(on) => kept.auto_drop = on,
        Set::Corner(on) => kept.corner_on_back = on,
    }
    kept
}

fn chip(words: impl Into<String>, set: Set, now: bool) -> Chip {
    Chip::new(words, Press::Watching(set)).chosen(now)
}

fn switch(label: &str, on: bool, set: Set) -> Item {
    Item::Switch { label: label.to_owned(), on, press: Press::Watching(set), works: true }
}

/// The part of "While watching" about the picture, the subtitles' look and skipping. The picture's quality is
/// for adults to choose: anyone else, or an account not yet known, isn't offered it.
pub fn items(kept: &Kept, adult: bool) -> Vec<Item> {
    let now = kept.device;
    let heading = |words: &str| Item::Heading(words.to_owned());
    let look = Set::Look;
    let mut items = vec![
        switch("Back keeps the movie playing in the corner", kept.corner_on_back, Set::Corner(!kept.corner_on_back)),
        heading("Size of the subtitles"),
        Item::Chips(
            SIZES.iter().map(|(one, words)| chip(*words, look(Change::Size(*one)), now.look.size == *one)).collect(),
        ),
        heading("Edge of the letters"),
        Item::Chips(
            STYLES.iter().map(|(one, words)| chip(*words, look(Change::Style(*one)), now.look.style == *one)).collect(),
        ),
        heading("Color of the subtitles"),
        Item::Chips(
            COLORS
                .iter()
                .map(|(one, words, hex)| chip(*words, look(Change::Color(*one)), now.look.color == *one).swatch(hex))
                .collect(),
        ),
        heading("Skipping"),
        Item::Text("What happens when one of these parts begins.".into(), Tone::Quiet),
    ];
    if adult {
        items.splice(
            0..0,
            [
                heading("Picture quality"),
                Item::Chips(
                    Quality::ALL
                        .iter()
                        .map(|one| chip(one.words(), look(Change::Quality(*one)), now.quality == *one))
                        .collect(),
                ),
                switch(
                    "Go down a size when the picture keeps stopping",
                    kept.auto_drop,
                    Set::AutoDrop(!kept.auto_drop),
                ),
            ],
        );
    }
    for kind in Kind::ALL {
        items.push(Item::Heading(kind.name().to_owned()));
        let chips = Skip::ALL.iter().map(|one| {
            chip(one.words(), Set::Skip(kind, *one), kept.skips.get(kind) == *one).spoken(format!(
                "{}: {}",
                kind.name(),
                one.words()
            ))
        });
        items.push(Item::Chips(chips.collect()));
    }
    items
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_adults_are_offered_the_picture_quality() {
        let offers = |adult| {
            super::items(&Default::default(), adult)
                .iter()
                .any(|item| matches!(item, crate::settings::Item::Heading(words) if words == "Picture quality"))
        };
        assert!(offers(true));
        assert!(!offers(false));
    }

    use super::*;

    #[test]
    fn a_choice_is_for_every_title_and_leaves_what_one_has_of_its_own() {
        let mut kept = Kept::default();
        kept.change(Scope::ThisTitle, "7", Change::Size(SubtitleSize::Huge));
        let kept = with(&kept, Set::Look(Change::Size(SubtitleSize::Large)));
        assert_eq!(kept.of("8").look.size, SubtitleSize::Large);
        assert_eq!(kept.of("7").look.size, SubtitleSize::Huge);
        let kept = with(&kept, Set::Skip(Kind::Intro, Skip::Auto));
        assert_eq!((kept.skips.get(Kind::Intro), kept.skips.get(Kind::Credits)), (Skip::Auto, Skip::AsTitle));
    }
}
