//! Casting to the television that stands in a headset's room (`witty-xr`): the strip over a page's foot, which offers it
//! and works what is on it, and the button over a picture in the app's window.

use super::*;

/// Puts the title of the page on screen on the set.
pub const PAGE: &str = "cast/page";
/// Puts what plays now on the set.
pub const THIS: &str = "cast/this";
pub const STOP: &str = "cast/stop";
pub const PAUSE: &str = "cast/pause";
pub const QUIETER: &str = "cast/quieter";
pub const LOUDER: &str = "cast/louder";

/// How high the strip is, and a button on it, in points: 65 mm on a panel a metre away.
pub const HIGH: f32 = 60.0;
const BUTTON: f32 = 44.0;
const APART: f32 = 14.0;

pub struct Strip {
    /// Something is on the set: what it is, and whether it rests.
    pub on: Option<(String, bool)>,
    /// What the main button would put there.
    pub offer: Option<&'static str>,
}

fn button(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    rect: Rect,
    key: &'static str,
    words: &str,
    spoken: &str,
    main: bool,
) {
    let (fill, ink) = if main { (theme.accent, theme.on_accent) } else { (black(153), WHITE) };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: None };
    let node = scene.push(key, rect, None, paint);
    node.focus = Some(Focus { order: 0, group: Some("cast".to_owned()) });
    node.action = Some(Action::App(key));
    node.access = Some(Access::new(Role::Button, spoken));
    let style = TextStyle::new(size, ink).bold().centered();
    let inside = Rect::new(rect.x, rect.y + rect.h / 2.0 - size * 0.65, rect.w, size * 1.3);
    scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.to_owned(), style });
}

fn wide(words: &str, size: f32) -> f32 {
    (words.chars().count() as f32 * size * 0.55 + size * 2.0).max(BUTTON)
}

/// One button that casts what plays, for a corner of the player.
pub fn corner(scene: &mut Scene, viewport: &Viewport, theme: &Theme) {
    let size = base(viewport);
    let words = "Cast to TV";
    let across = wide(words, size);
    let inset = viewport.insets;
    let x = viewport.size.0 - inset.right - size * 2.0 - across;
    button(scene, theme, size, Rect::new(x, inset.top + size, across, BUTTON), THIS, words, words, true);
}

/// The strip over the foot of a page, above `lift`. Returns its buttons, in the order they are reached.
pub fn strip(scene: &mut Scene, viewport: &Viewport, theme: &Theme, strip: &Strip, lift: f32) -> Vec<NodeId> {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let mut row: Vec<(&'static str, &str, &str, bool)> = Vec::new();
    if let Some((_, paused)) = &strip.on {
        row.push((
            PAUSE,
            if *paused { "Play" } else { "Pause" },
            if *paused { "Play on the TV" } else { "Pause the TV" },
            false,
        ));
        row.push((QUIETER, "Vol −", "Quieter", false));
        row.push((LOUDER, "Vol +", "Louder", false));
        row.push((STOP, "Stop casting", "Stop casting", false));
    }
    if let Some(offer) = strip.offer {
        let words = if strip.on.is_some() { "Cast this instead" } else { "Cast to TV" };
        row.push((offer, words, words, true));
    }
    let across: f32 = row.iter().map(|one| wide(one.1, size)).sum::<f32>() + APART * row.len().saturating_sub(1) as f32;
    let full = width - inset.left - inset.right - size * 2.0;
    let (first, second) = match &strip.on {
        Some((title, _)) => ("On the TV".to_owned(), title.clone()),
        None => {
            let what = match strip.offer {
                Some(_) => "Watch this on it",
                None => "Open a movie or a show to cast it",
            };
            ("The TV in the room".to_owned(), what.to_owned())
        }
    };
    // Where the buttons leave no room beside them for the name, it has a line of its own above them.
    let above = full - across - APART - size * 2.0 < size * 10.0;
    let extra = if above { size * 1.7 } else { 0.0 };
    let high = HIGH + extra;
    let rect = Rect::new(inset.left + size, height - inset.bottom.max(lift) - high - size * 0.6, full, high);
    let paint = Paint::Box { fill: Fill::Solid(Rgba([20, 20, 24, 245])), radius: 16.0, border: None };
    scene.push("cast", rect, None, paint);
    let mut x = rect.x + rect.w - APART - across;

    let room = (x - rect.x - size - APART).max(0.0);
    let middle = rect.y + extra + HIGH / 2.0;
    let what = TextStyle::new(size, WHITE);
    let words = if above {
        vec![(
            "cast/what",
            format!("{first}: {second}"),
            what,
            Rect::new(rect.x + size, rect.y + size * 0.6, full - size * 2.0, size * 1.3),
        )]
    } else {
        let at = |top| Rect::new(rect.x + size, top, room, size * 1.3);
        vec![
            ("cast/where", first, TextStyle::new(size, theme.accent).bold(), at(middle - size * 1.3)),
            ("cast/what", second, what, at(middle)),
        ]
    };
    for (key, words, style, at) in words {
        let paint = Paint::Text { text: words.clone(), style };
        scene.push(key, at, None, paint).access = Some(Access::new(Role::Text, words));
    }

    row.into_iter()
        .map(|(key, words, spoken, main)| {
            let across = wide(words, size);
            button(scene, theme, size, Rect::new(x, middle - BUTTON / 2.0, across, BUTTON), key, words, spoken, main);
            x += across + APART;
            NodeId::of(key)
        })
        .collect()
}
