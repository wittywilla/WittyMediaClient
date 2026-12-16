//! The sign-in screen as a screen reader gets it, and what a person's settings do to the app's own screens.

use accesskit::{Action, Role as Says};
use witty_client::Client;
use witty_paint::Text;
use witty_scene::{Insets, Paint, Scene};
use witty_shell::{App, Comfort, Viewport, Waker, tree, unnamed};

fn view(comfort: Comfort) -> Viewport {
    Viewport { size: (393.0, 852.0), scale: 1.0, insets: Insets::default(), tv: false, comfort }
}

fn sign_in(comfort: Comfort) -> Scene {
    let mut app = Client::new(&Waker::new(|| {}), Err("no film plays in this test".into()), None);
    app.scene(&view(comfort), None, &mut Text::default())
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

#[test]
fn contrast_reaches_the_apps_own_screens() {
    let colours = |scene: &Scene| {
        let border = scene.nodes.iter().find_map(|node| match &node.paint {
            Paint::Box { border: Some((_, line)), .. } => Some(*line),
            _ => None,
        });
        (border, scene.ring)
    };
    let usual = colours(&sign_in(Comfort::USUAL));
    let strong = colours(&sign_in(Comfort { high_contrast: true, ..Comfort::USUAL }));
    assert_ne!(usual, strong);
    // The edge of a field and the ring around focus are the colour of the words in it.
    let plain = sign_in(Comfort::USUAL).nodes.iter().find_map(|node| match &node.paint {
        Paint::Text { style, .. } if style.size > 30.0 => Some(style.color),
        _ => None,
    });
    assert_eq!((strong.0, strong.1), (plain, plain));
}
