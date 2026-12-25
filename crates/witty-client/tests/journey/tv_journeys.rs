//! TV mode on a computer, and what a page offers on a television.

use super::*;
use witty_shell::{Button, NamedKey};

/// Whether the library's first film is on the screen.
fn film_one(scene: &Scene) -> bool {
    words(scene).iter().any(|words| words.starts_with("Film 1,"))
}

#[test]
fn a_computer_becomes_a_television_and_stays_one_until_back_leaves_home() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    assert!(!sam.app.television());
    sam.press("Settings");
    sam.until("the settings", |scene| words(scene).iter().any(|w| w.starts_with("This device")));
    sam.press("This device,");
    sam.until("TV mode", |scene| words(scene).contains(&"TV mode"));
    let group = sam
        .scene
        .nodes
        .iter()
        .find(|node| node.access.as_ref().is_some_and(|a| a.role == Role::RadioGroup && a.label == "TV mode"))
        .map(|node| node.id);
    let turn_on = sam.scene.nodes.iter().find(|node| {
        node.access.as_ref().is_some_and(|a| a.parent == group && a.label.starts_with("On"))
    });
    let turn_on = turn_on.and_then(|node| node.action.clone()).unwrap_or_else(|| panic!("no On in {:?}", words(&sam.scene)));
    sam.app.act(turn_on, &mut Ask::default());
    sam.look();
    assert!(sam.app.television());
    // The app remembers it, and asks the server for a television's menu and pages.
    sam.restart();
    assert!(sam.app.television());
    sam.view = TV;
    sam.until("a television's Home", |scene| on(scene, "home", "/") && has_frame(scene));
    sam.settles();
    // Back goes to the menu first, and on its first tab asks what to do rather than leaving the app.
    let at = sam.at();
    sam.app.focused(&sam.scene, at);
    assert!(sam.app.goes_back());
    let mut ask = Ask::default();
    assert!(sam.app.event(Event::Back, &mut ask));
    let menu = ask.focusing().expect("Back asks for focus in the menu");
    sam.look();
    sam.app.focused(&sam.scene, menu);
    assert!(sam.app.television() && sam.app.goes_back());
    sam.back();
    for line in ["Back to WittyMediaClient", "Change server", "Manage servers", "Leave TV mode", "Quit WittyMediaClient"] {
        assert!(words(&sam.scene).contains(&line), "{line}");
    }
    // Back closes it, and it can be asked for again.
    sam.back();
    assert!(!drawn(&sam.scene, "Quit WittyMediaClient"));
    sam.back();
    sam.press("Leave TV mode");
    assert!(!sam.app.television());
}

#[test]
fn a_page_for_a_computer_says_where_to_open_it_on_a_television() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    sam.server().libraries_on_tv("desktopOnly");
    sam.press("Films");
    sam.until("the card", |scene| words(scene).iter().any(|w| w.starts_with("To change this, use")));
    let address = format!("{}/library/1", sam.server().url().trim_end_matches('/'));
    let code = sam.scene.nodes.iter().find_map(|node| match &node.paint {
        Paint::Code { text } => Some(text.clone()),
        _ => None,
    });
    assert_eq!(code, Some(address.clone()));
    assert!(words(&sam.scene).contains(&address.as_str()));
    assert!(!film_one(&sam.scene), "nothing of the page itself is shown");
    for n in &sam.scene.nodes { if n.action.is_some() { eprintln!("DBG tvcard {:?} {:?}", n.access.as_ref().map(|a|&a.label), n.action); } }
    sam.press("Back");
    eprintln!("DBG after {} {:?}", sam.scene.title, words(&sam.scene));
    sam.until("Home again", |scene| on(scene, "home", "/"));
}

#[test]
fn a_part_for_a_computer_is_a_card_on_a_television_and_its_page_anywhere_else() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    go(&mut sam, "native:nameAndLogo");
    sam.until("the card", |scene| words(scene).contains(&"Name and logo"));
    let address = format!("{}/settings/appearance#name", sam.server().url().trim_end_matches('/'));
    assert!(words(&sam.scene).contains(&address.as_str()));
    sam.press("Back");
    sam.until("Home again", |scene| on(scene, "home", "/"));

    let mut desk = Person::framed(DESKTOP, "lumen");
    go(&mut desk, "native:nameAndLogo");
    // The journeys have no web view, so the server's page for it is an address to open elsewhere.
    desk.until("the server's page", |scene| drawn(scene, "Open this on another device"));
    let code = desk.scene.nodes.iter().find_map(|node| match &node.paint {
        Paint::Code { text } => Some(text.clone()),
        _ => None,
    });
    assert!(code.is_some_and(|code| code.ends_with("/settings/appearance#name")));
}

#[test]
fn a_settings_page_of_the_server_opens_or_says_where_to_on_a_television() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    go(&mut sam, "/settings/network");
    sam.until("the card", |scene| words(scene).contains(&"Network"));
    assert!(words(&sam.scene).iter().any(|w| w.starts_with("To change this, use")));
    sam.press("Back");
    sam.until("Home again", |scene| on(scene, "home", "/"));
    go(&mut sam, "/settings/playback");
    sam.until("the server's page", |scene| drawn(scene, "Open this on another device"));
}

#[test]
fn a_page_a_television_only_shows_says_so_at_its_top() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    sam.server().libraries_on_tv("view");
    sam.press("Films");
    sam.until("the note", |scene| words(scene).iter().any(|w| w.starts_with("Films: shown only")));
    assert!(film_one(&sam.scene), "the page is still there to look at");
}

#[test]
fn a_computer_that_is_not_a_television_shows_every_page_whole() {
    mock_only!();
    let mut sam = Person::framed(DESKTOP, "lumen");
    sam.server().libraries_on_tv("desktopOnly");
    sam.press("Films");
    sam.until("the library", |scene| on(scene, "library", "/library/1") && film_one(scene));
}

/// Page Up or Page Down, and the tab that focus went to.
fn steps(sam: &mut Person, key: NamedKey) -> Option<NodeId> {
    let mut ask = Ask::default();
    assert!(sam.app.event(Event::Key { key: Key::Named(key), ctrl: false, shift: false, alt: false }, &mut ask));
    sam.look();
    let to = ask.focusing()?;
    sam.app.focused(&sam.scene, to);
    Some(to)
}

#[test]
fn page_keys_step_between_the_tabs_while_the_menu_has_focus() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    let page_down = Event::Key { key: Key::Named(NamedKey::PageDown), ctrl: false, shift: false, alt: false };
    // On the page they are the page's.
    let at = sam.at();
    sam.app.focused(&sam.scene, at);
    assert!(!sam.app.event(page_down, &mut Ask::default()));
    // Back goes up to the menu, on Home's tab, which is the first: there is none before it.
    let mut ask = Ask::default();
    assert!(sam.app.event(Event::Back, &mut ask));
    let home_tab = ask.focusing().unwrap();
    sam.app.focused(&sam.scene, home_tab);
    assert_eq!(steps(&mut sam, NamedKey::PageUp), None);
    let films = steps(&mut sam, NamedKey::PageDown).expect("a tab after Home");
    assert!(sam.in_frame(films) && films != home_tab);
    sam.until("the films", |scene| on(scene, "library", "/library/1"));
    // Focus stays in the menu, so it goes on from there, and back again.
    assert_eq!(steps(&mut sam, NamedKey::PageUp), Some(home_tab));
    sam.until("Home again", |scene| on(scene, "home", "/"));
}

#[test]
fn a_controllers_buttons_step_tabs_search_and_seek() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    let press = |sam: &mut Person, button| {
        let taken = sam.app.event(Event::Button(button), &mut Ask::default());
        sam.look();
        taken
    };
    // The bumpers step only from the menu.
    let at = sam.at();
    sam.app.focused(&sam.scene, at);
    assert!(!press(&mut sam, Button::RightBumper));
    let mut ask = Ask::default();
    assert!(sam.app.event(Event::Back, &mut ask));
    sam.app.focused(&sam.scene, ask.focusing().unwrap());
    assert!(press(&mut sam, Button::RightBumper));
    sam.until("the films", |scene| on(scene, "library", "/library/1"));
    assert!(press(&mut sam, Button::LeftBumper));
    sam.until("Home again", |scene| on(scene, "home", "/"));
    // Paging is the window's.
    assert!(!press(&mut sam, Button::RightTrigger));
    assert!(press(&mut sam, Button::Search));
    // Search is the app's own, with a keyboard on the screen, as a controller can't type.
    sam.until("the search", |scene| words(scene).contains(&"Search your libraries"));
    assert!(words(&sam.scene).contains(&"Keyboard"));
    sam.back();
    sam.until("Home", |scene| on(scene, "home", "/"));
    // In the player the same buttons are the player's.
    sam.press("Play");
    sam.until("the player", |scene| scene.nodes.iter().any(|node| node.paint == Paint::Video));
    assert!(press(&mut sam, Button::RightBumper));
    // Forward goes 10 seconds on.
    assert_eq!(sam.player.status().position, 20.0);
    assert!(press(&mut sam, Button::Menu));
    sam.until("the settings sheet", |scene| words(scene).contains(&"Sound"));
}

#[test]
fn a_field_on_a_television_is_typed_in_with_the_keyboard_on_the_screen() {
    mock_only!();
    let mut sam = Person::framed(TV, "lumen");
    sam.app.event(Event::Back, &mut Ask::default());
    sam.press("Settings");
    sam.until("the settings", |scene| scene.nodes.iter().any(|node| node.action.is_some()));
    let field = |scene: &Scene| {
        let typed = |access: &witty_scene::Access| access.role == Role::TextField;
        scene.nodes.iter().find(|node| node.access.as_ref().is_some_and(typed)).map(|node| node.id)
    };
    let Some(field) = field(&sam.scene) else { return };
    assert!(sam.app.event(Event::Typing(field), &mut Ask::default()));
    sam.look();
    eprintln!("DBG field {field:?} claim {:?} default {:?} {:?}", sam.scene.claim, sam.scene.default_focus, words(&sam.scene));
    assert_eq!(sam.scene.claim, sam.scene.default_focus);
    sam.press("q");
    sam.press("Delete");
    sam.back();
    assert!(sam.scene.node(field).is_some_and(|node| node.focus.is_some()));
}
