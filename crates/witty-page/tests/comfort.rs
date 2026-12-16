//! What a person's settings do to a page: larger text goes to WittyScreens' window, and contrast goes to its theme.

use witty_page::{Page, Space, parse, stronger};
use witty_scene::{Insets, Paint, Scene};
use witty_screens::scene::Theme;
use witty_text::Text;

const HOME: &[u8] = include_bytes!("../../witty-mock-server/fixtures/home-phone.json");

fn space(text_scale: f32) -> Space {
    Space { size: (393.0, 852.0), insets: Insets::default(), text_scale, right_to_left: false }
}

fn biggest(scene: &Scene) -> f32 {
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
fn larger_text_reaches_the_window_wittyscreens_lays_out() {
    let mut text = Text::default();
    let mut sizes = Vec::new();
    for scale in [1.0, 1.5, 2.0] {
        let space = space(scale);
        let mut page = Page::new(parse(HOME).unwrap(), space.clone(), &Theme::sample(), &mut text);
        sizes.push(biggest(&page.scene(&space, None, &mut text)));
    }
    assert!((sizes[1] / sizes[0] - 1.5).abs() < 0.01 && (sizes[2] / sizes[0] - 2.0).abs() < 0.01, "{sizes:?}");
}

#[test]
fn a_change_of_text_size_lays_a_kept_page_out_again() {
    let mut text = Text::default();
    let mut page = Page::new(parse(HOME).unwrap(), space(1.0), &Theme::sample(), &mut text);
    let before = biggest(&page.scene(&space(1.0), None, &mut text));
    let after = biggest(&page.scene(&space(1.3), None, &mut text));
    assert!(after > before * 1.29, "{before} then {after}");
}

#[test]
fn contrast_reaches_the_theme_pages_are_drawn_with() {
    let theme = Theme::sample();
    let strong = stronger(&theme);
    for token in ["border", "fg2", "focus"] {
        assert_eq!(strong.colour(token), theme.colour("fg"), "{token}");
    }
    // What the server chose to stand on, and to accent with, stays.
    for token in ["bg", "accent", "accentFg"] {
        assert_eq!(strong.colour(token), theme.colour(token), "{token}");
    }
    assert_eq!(stronger(&strong), strong);

    let mut text = Text::default();
    let mut page = Page::new(parse(HOME).unwrap(), space(1.0), &theme, &mut text);
    let borders = |scene: &Scene| {
        scene
            .nodes
            .iter()
            .filter_map(|node| match &node.paint {
                Paint::Box { border: Some((_, line)), .. } => Some(*line),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let before = page.scene(&space(1.0), None, &mut text);
    page.set_theme(&strong, &mut text);
    let after = page.scene(&space(1.0), Some(&before), &mut text);
    let plain = witty_scene::Rgba(theme.colour("fg").parts());
    // Some lines are the page's own choice, such as a pale one over a picture. The rest are now plain.
    let plain_ones = |scene: &Scene| borders(scene).iter().filter(|line| **line == plain).count();
    assert!(plain_ones(&after) > plain_ones(&before), "{} then {}", plain_ones(&before), plain_ones(&after));
}
