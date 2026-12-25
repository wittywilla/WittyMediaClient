//! The open-source credits, from the sign-in screen and from the settings: a searchable list of everything the app is built
//! from, and a page for each part with its licence's full text. The list's own parts come from the build, so these journeys
//! look for what every build has: the drawing stack.

use super::*;

fn rows(scene: &Scene) -> usize {
    scene
        .nodes
        .iter()
        .filter(|node| {
            node.access.as_ref().is_some_and(|access| {
                access.role == Role::Button && node.focus.is_some() && access.label.contains(", ")
            })
        })
        .count()
}

fn search(sam: &mut Person, words_typed: &str) {
    let id = sam
        .scene
        .nodes
        .iter()
        .find(|node| node.access.as_ref().is_some_and(|access| access.role == Role::SearchField))
        .expect("a search field")
        .id;
    assert!(sam.app.event(Event::Type(id, words_typed.into()), &mut Ask::default()));
    sam.look();
}

fn open_from_the_sign_in() -> Person {
    let mut sam = Person::new();
    sam.at_the_form();
    sam.press("Open-source credits");
    assert!(words(&sam.scene).contains(&"Open-source credits"), "{:?}", words(&sam.scene));
    sam
}

#[test]
fn the_sign_in_screen_opens_the_credits_and_back_returns_to_it() {
    let mut sam = open_from_the_sign_in();
    assert!(words(&sam.scene).iter().any(|said| said.contains("parts")), "{:?}", words(&sam.scene));
    sam.back();
    assert!(words(&sam.scene).contains(&"Connect to your server"), "{:?}", words(&sam.scene));
}

#[test]
fn a_known_crate_is_found_and_its_licence_text_opens() {
    let mut sam = open_from_the_sign_in();
    search(&mut sam, "wgpu");
    let found: Vec<&str> = words(&sam.scene).into_iter().filter(|said| said.starts_with("wgpu ")).collect();
    assert!(!found.is_empty(), "wgpu is not among {:?}", words(&sam.scene));
    assert!(found[0].contains("MIT") || found[0].contains("Apache"), "{}", found[0]);
    sam.press("wgpu ");
    // Its page: the licence, where its source is, and the licence's own words.
    let page = words(&sam.scene).join("\n");
    assert!(page.contains("License: "), "{page}");
    assert!(page.contains("https://"), "{page}");
    assert!(page.contains("Permission is hereby granted") || page.contains("Apache License"), "{page}");
    // Each paragraph can be reached with a key, a remote or a screen reader.
    let texts: Vec<_> = sam
        .scene
        .nodes
        .iter()
        .filter(|node| {
            node.access
                .as_ref()
                .is_some_and(|access| access.role == Role::Text && node.id != NodeId::of("credits/facts"))
        })
        .collect();
    assert!(texts.iter().any(|node| node.focus.is_some()));
    // The source opens in the browser, and the text is copied, when the system can.
    if witty_shell::system::can_open() {
        let action = sam
            .scene
            .nodes
            .iter()
            .find(|node| node.id == NodeId::of("credits/link"))
            .and_then(|node| node.action.clone())
            .expect("a link button");
        let mut ask = Ask::default();
        sam.app.act(action, &mut ask);
        assert!(ask.linking().is_some_and(|url| url.starts_with("https://")), "{:?}", ask.linking());
    }
    if witty_shell::system::can_copy() {
        let action = sam
            .scene
            .nodes
            .iter()
            .find(|node| node.id == NodeId::of("credits/copy"))
            .and_then(|node| node.action.clone())
            .expect("a copy button");
        let mut ask = Ask::default();
        sam.app.act(action, &mut ask);
        assert!(ask.copying().is_some_and(|text| text.len() > 200), "{:?}", ask.copying().map(str::len));
    }
    // Back goes to the list, with what was searched for, and then to the sign-in.
    sam.back();
    assert!(words(&sam.scene).iter().any(|said| said.starts_with("wgpu ")), "{:?}", words(&sam.scene));
    sam.back();
    assert!(words(&sam.scene).contains(&"Connect to your server"));
}

#[test]
fn a_search_that_finds_nothing_says_so_and_erasing_brings_the_list_back() {
    let mut sam = open_from_the_sign_in();
    search(&mut sam, "zzzqqqxxx");
    assert!(words(&sam.scene).iter().any(|said| said.starts_with("No part matches")), "{:?}", words(&sam.scene));
    assert_eq!(rows(&sam.scene), 0);
    let id = sam
        .scene
        .nodes
        .iter()
        .find(|node| node.access.as_ref().is_some_and(|access| access.role == Role::SearchField))
        .unwrap()
        .id;
    for _ in 0..9 {
        sam.app.event(Event::Erase(id), &mut Ask::default());
    }
    sam.look();
    assert!(rows(&sam.scene) > 0);
}

#[test]
fn a_long_list_draws_only_what_is_near_the_screen_and_scrolling_asks_for_more() {
    let mut sam = open_from_the_sign_in();
    let all: usize = words(&sam.scene)
        .iter()
        .find_map(|said| said.strip_suffix(" parts")?.parse().ok())
        .expect("the count of parts");
    assert!(all > 100, "{all}");
    let drawn = rows(&sam.scene);
    assert!(drawn > 0 && drawn < all / 2, "{drawn} of {all} are drawn");
    // Far down: the scene held nothing there, and the app makes another.
    let before = sam.scene.clone();
    assert!(sam.scene.scroll_at(100.0, 400.0, 0.0, 1.0e7));
    assert!(sam.scene.outgrown());
    sam.look();
    assert!(rows(&sam.scene) > 0 && rows(&sam.scene) < all / 2);
    assert_ne!(
        before
            .nodes
            .iter()
            .filter_map(|node| node.access.as_ref())
            .map(|access| access.label.clone())
            .collect::<Vec<_>>(),
        words(&sam.scene).into_iter().map(str::to_owned).collect::<Vec<_>>()
    );
    assert!(sam.scene.scrollers[0].offset > 0.0);
}

#[test]
fn the_settings_reach_the_credits_through_about() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    sam.press("Settings");
    sam.until("the settings", |scene| words(scene).contains(&"Account"));
    // Rows that arrive later move those under them.
    sam.settles();
    sam.press("About and licenses");
    sam.until("About", |scene| {
        words(scene).iter().any(|said| said.contains("Licensed under the GNU General Public License"))
    });
    // The old hand-kept lists of other apps aren't shown here.
    assert!(!words(&sam.scene).iter().any(|said| said.contains("Electron")), "{:?}", words(&sam.scene));
    sam.press("Open-source credits");
    sam.until("the credits", |scene| words(scene).iter().any(|said| said.ends_with(" parts")));
    sam.back();
    sam.until("About again", |scene| {
        words(scene).iter().any(|said| said.contains("Licensed under the GNU General Public License"))
    });
}
