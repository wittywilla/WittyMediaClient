//! The sign-in screen as a screen reader gets it, and what a person's settings do to the app's own screens.

use accesskit::{Action, Role as Says};
use witty_client::Client;
use witty_paint::Text;
use witty_scene::{Insets, Paint, Scene};
use witty_shell::{App, Comfort, Viewport, Waker, tree, unnamed};

/// Draws the screen, and fails on anything on it that a screen reader would have no words for, so that every screen
/// these tests come to is held to that.
fn read(app: &mut Client, view: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
    let scene = app.scene(view, before, text);
    let spoken = app.dress(scene.clone(), view, before, text);
    let nameless: Vec<_> = witty_shell::unnamed(&spoken)
        .into_iter()
        .filter_map(|id| spoken.node(id).map(|node| (node.rect, node.action.clone())))
        .collect();
    assert!(nameless.is_empty(), "{} has things with no words for a screen reader: {nameless:?}", spoken.title);
    scene
}

fn view(comfort: Comfort) -> Viewport {
    Viewport { size: (393.0, 852.0), scale: 1.0, insets: Insets::default(), tv: false, comfort }
}

fn sign_in(comfort: Comfort) -> Scene {
    let mut app = Client::new(&Waker::new(|| {}), Err("no film plays in this test".into()), None);
    // A new install opens the start page: the sign-in form is one press from it.
    app.act(witty_scene::Action::App("enter-address"), &mut witty_shell::Ask::default());
    read(&mut app, &view(comfort), None, &mut Text::default())
}

/// The biggest letters on a screen, which are its title's.
fn title_size(scene: &Scene) -> f32 {
    scene
        .nodes
        .iter()
        .filter_map(|node| match &node.paint {
            Paint::Text { style, .. } => Some(style.size),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[test]
fn the_sign_in_screen_is_read_field_by_field() {
    let scene = sign_in(Comfort::USUAL);
    assert!(unnamed(&scene).is_empty());
    let update = tree(&scene, 1.0, scene.default_focus);

    let says = |role: Says, label: &str| {
        update.nodes.iter().find(|(_, node)| node.role() == role && node.label() == Some(label)).map(|(_, node)| node)
    };
    let heading = says(Says::Heading, "Connect to your server").expect("the page has a title that is a heading");
    assert_eq!(heading.level(), Some(1));
    for field in ["Server address", "Name", "Password"] {
        let field = says(Says::TextInput, field).unwrap_or_else(|| panic!("no field {field}"));
        assert!(field.supports_action(Action::Focus), "a field can be reached");
    }
    // A password says how long it is and nothing else.
    assert_eq!(says(Says::TextInput, "Password").and_then(|node| node.value()), Some("0 characters"));
    for button in ["Sign in", "Use a code instead"] {
        assert!(says(Says::Button, button).is_some_and(|node| node.supports_action(Action::Click)), "{button}");
    }
    // Focus starts on the first field, so it's the first thing read.
    let first = update.focus;
    let focused = update.nodes.iter().find(|(id, _)| *id == first).unwrap();
    assert_eq!((focused.1.role(), focused.1.label()), (Says::TextInput, Some("Server address")));
}

#[test]
fn larger_text_reaches_the_apps_own_screens() {
    let usual = title_size(&sign_in(Comfort::USUAL));
    let larger = title_size(&sign_in(Comfort { text_scale: 1.5, ..Comfort::USUAL }));
    assert!((larger / usual - 1.5).abs() < 0.01, "{usual} became {larger}");
}

/// Each piece of text on a screen: its weight and colour.
fn inks(scene: &Scene) -> Vec<(u16, witty_scene::Rgba)> {
    scene
        .nodes
        .iter()
        .filter_map(|node| match &node.paint {
            Paint::Text { style, .. } => Some((style.weight, style.color)),
            _ => None,
        })
        .collect()
}

#[test]
fn bold_text_makes_the_apps_own_words_heavier() {
    let usual = inks(&sign_in(Comfort::USUAL));
    let bold = inks(&sign_in(Comfort { bold_text: true, ..Comfort::USUAL }));
    assert_eq!(usual.len(), bold.len());
    for ((before, _), (after, _)) in usual.iter().zip(&bold) {
        assert_eq!(*after, (before + 200).min(900), "every word is 200 heavier");
    }
}

#[test]
fn high_contrast_draws_the_apps_own_words_in_one_full_ink() {
    let colours = |scene: &Scene| {
        let mut colours: Vec<_> = inks(scene).into_iter().map(|(_, colour)| colour).collect();
        colours.dedup();
        colours.sort_by_key(|colour| format!("{colour:?}"));
        colours.dedup();
        colours.len()
    };
    let usual = colours(&sign_in(Comfort::USUAL));
    let high = colours(&sign_in(Comfort { high_contrast: true, ..Comfort::USUAL }));
    assert!(high < usual, "the softer ink is gone: {usual} colours became {high}");
}
