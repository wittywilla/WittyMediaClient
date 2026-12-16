//! What a person's settings do to painting: a ring that always shows, and heavier letters.

use witty_page::{Space, parse, still};
use witty_paint::{Marks, Pictures, Text, render, ring_of};
use witty_scene::TextMeasure;
use witty_scene::{Fill, Insets, Paint, Rect, Rgba, Scene, TextStyle, Theme};
use witty_screens::scene::Theme as PageTheme;

fn home() -> (Scene, Text) {
    let mut text = Text::default();
    let space = Space { size: (393.0, 852.0), insets: Insets::default(), text_scale: 1.0, right_to_left: false };
    let json = include_str!("../../witty-mock-server/fixtures/home-phone.json");
    (still(parse(json.as_bytes()).unwrap(), space, &PageTheme::sample(), &mut text), text)
}

fn width(text: &mut Text, words: &str, style: &TextStyle) -> f32 {
    text.measure(words, style, 10_000.0).width
}

fn differing(one: &witty_paint::Pixmap, other: &witty_paint::Pixmap) -> usize {
    one.data().iter().zip(other.data()).filter(|(a, b)| a != b).count()
}

#[test]
fn contrast_gives_the_ring_a_heavier_line_with_an_edge() {
    let mut scene = Scene::new("Test", (100.0, 100.0), &Theme::default());
    scene.ring = Some(Rgba([10, 20, 30, 255]));
    let usual = ring_of(&scene, Marks::default()).unwrap();
    let strong = ring_of(&scene, Marks { strong: true, ..Marks::default() }).unwrap();
    assert_eq!((usual.line, usual.edge), (Rgba([10, 20, 30, 255]), None));
    assert!(strong.width > usual.width && strong.edge.is_some_and(|edge| edge != strong.line));

    // The line is the plainest shade against the background, and the edge is the other.
    for (background, line) in
        [(Rgba([0, 0, 0, 255]), Rgba([255; 4])), (Rgba([250, 250, 250, 255]), Rgba([0, 0, 0, 255]))]
    {
        scene.background = background;
        let look = ring_of(&scene, Marks { strong: true, ..Marks::default() }).unwrap();
        assert_eq!(look.line, line);
    }
    // Over a film, there's no background to go by: white with black along it.
    scene.background = Rgba::TRANSPARENT;
    assert_eq!(ring_of(&scene, Marks { strong: true, ..Marks::default() }).unwrap().line, Rgba([255; 4]));
}

#[test]
fn a_page_that_draws_its_own_focus_gets_a_ring_when_contrast_is_asked_for() {
    let (mut scene, mut text) = home();
    assert!(scene.ring.is_none(), "a page draws focus itself");
    assert!(ring_of(&scene, Marks::default()).is_none());
    let focused = scene.default_focus;
    let pictures = Pictures::default();
    let page = render(&scene, 1.0, Marks { focused, ..Marks::default() }, &mut text, &pictures, None);
    let strong = Marks { focused, strong: true, ..Marks::default() };
    let drawn = render(&scene, 1.0, strong, &mut text, &pictures, None);
    // The page's own focus is there either way. What contrast adds is a ring that is not only a colour: two shades,
    // on both sides of the line.
    assert!(differing(&page, &drawn) > 200, "{}", differing(&page, &drawn));
    // Nothing focused, nothing drawn.
    scene.default_focus = None;
    let unfocused = render(&scene, 1.0, Marks { strong: true, ..Marks::default() }, &mut text, &pictures, None);
    let plain = render(&scene, 1.0, Marks::default(), &mut text, &pictures, None);
    assert_eq!(differing(&unfocused, &plain), 0);
}

#[test]
fn the_ring_is_a_line_around_the_node_and_not_a_colour_in_it() {
    let mut scene = Scene::new("Test", (100.0, 100.0), &Theme::default());
    scene.background = Rgba([0, 0, 0, 255]);
    scene.ring = Some(Rgba([0, 0, 255, 255]));
    let button = Rect::new(30.0, 30.0, 40.0, 40.0);
    let node = scene.push(
        "button",
        button,
        None,
        Paint::Box { fill: Fill::Solid(Rgba([0, 0, 255, 255])), radius: 0.0, border: None },
    );
    let id = node.id;
    let mut text = Text::default();
    let pictures = Pictures::default();
    // Blue on a blue button: a ring of only colour would be invisible.
    let ringed = render(&scene, 1.0, Marks { focused: Some(id), ..Marks::default() }, &mut text, &pictures, None);
    let bare = render(&scene, 1.0, Marks::default(), &mut text, &pictures, None);
    let outside = |pixels: &witty_paint::Pixmap| pixels.data()[(27 * 100 + 50) as usize];
    // 3 points out from the button's edge, the ring has been drawn, whatever its colour.
    assert_ne!(outside(&ringed), outside(&bare));
    let strong = Marks { focused: Some(id), strong: true, ..Marks::default() };
    let heavy = render(&scene, 1.0, strong, &mut text, &pictures, None);
    // Against black, contrast draws white.
    let seen = heavy.data()[(27 * 100 + 50) as usize];
    assert!(seen.r > 200 && seen.g > 200 && seen.b > 200, "{seen:?}");
}

#[test]
fn bold_text_is_heavier_and_wider() {
    let mut text = Text::default();
    let style = TextStyle::new(20.0, Rgba([255; 4]));
    let words = "Heavier letters are wider letters";
    let usual = width(&mut text, words, &style);
    text.set_bolder(true);
    let bolder = width(&mut text, words, &style);
    assert!(bolder > usual, "{usual} and {bolder}");
    // What was already bold stays as bold as the font goes.
    assert_eq!(text.weight(700), 900);
    assert_eq!(text.weight(400), 600);
    text.set_bolder(false);
    assert_eq!(width(&mut text, words, &style), usual);
}
