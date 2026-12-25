//! The first screen of a new install: nothing but the choice of language, each under its own name and script, the
//! device's first. And the globe, on every page before sign-in, which leads back to it.

use std::sync::LazyLock;

use witty_scene::{
    Access, Action, Axis, EVERYTHING, Enter, Fill, Focus, Keyboard, NodeId, Paint, Rect, Role, Scene, Scroller,
    TextMeasure, TextStyle, Theme,
};
use witty_shell::Viewport;

use super::{safe, search, signing_size};
use crate::words::{self, LANGUAGES, Language, said};

/// A language's button is this and its tag.
pub const CHOICE: &str = "language/pick/";
pub const DONE: &str = "language/continue";
pub const FIND: &str = "language/search";
pub const GLOBE: &str = "language/globe";

/// The names of the buttons, which actions need for as long as the app runs.
static CHOICES: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| LANGUAGES.iter().map(|one| &*format!("{CHOICE}{}", one.tag).leak()).collect());

/// What the screen shows.
pub struct Languages<'a> {
    /// The tag that is spoken.
    pub chosen: &'a str,
    /// What is typed to search.
    pub typed: &'a str,
    pub scrolled: Option<f32>,
}

/// Whether a language is found by what was typed: its own name, its English one or its tag.
fn found(language: &Language, typed: &str) -> bool {
    let all = format!("{} {} {}", language.own, language.english, language.tag).to_lowercase();
    typed.to_lowercase().split_whitespace().all(|word| all.contains(word))
}

/// The groups that are listed: the device's languages, then the rest by name.
fn groups(device: &[&'static Language], typed: &str) -> [(&'static str, Vec<&'static Language>); 2] {
    let mine: Vec<_> = device.iter().copied().filter(|one| found(one, typed)).collect();
    let mut rest: Vec<_> = LANGUAGES
        .iter()
        .filter(|one| !device.iter().any(|mine| mine.tag == one.tag) && found(one, typed))
        .collect();
    rest.sort_by_key(|one| one.own.to_lowercase());
    [("Your device", mine), ("Other languages", rest)]
}

pub fn languages(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    view: &Languages<'_>,
    device: &[&'static Language],
) -> Scene {
    let room = safe(viewport);
    let size = signing_size(viewport);
    let mut scene = Scene::new("Language", viewport.size, theme);
    super::reaching::glow(&mut scene, theme);
    let insets = room.insets;
    let free = viewport.size.0 - insets.left - insets.right;
    let margin = size * 1.25;
    let (avail, gap) = (free - margin * 2.0, size * 0.625);
    let middle = |width: f32| insets.left + (free - width) / 2.0;
    let wide = avail.min(size * 26.0);

    // The globe and the heading. A low window keeps its room for the languages.
    let mut y = insets.top + size * 0.75;
    if viewport.size.1 > size * 32.0 {
        let side = size * 3.0;
        let paint = Paint::Icon { name: crate::settings_icons::named("Globe"), color: theme.accent };
        scene.push("language/mark", Rect::new(middle(side), y, side, side), None, paint);
        y += side + size * 0.5;
    }
    let heading = said("Choose your language");
    let style = TextStyle::new(size * 1.6, theme.text).bold().centered().lines(2);
    let tall = text.measure(heading, &style, wide).height;
    let paint = Paint::Text { text: heading.into(), style };
    scene.push("language/title", Rect::new(middle(wide), y, wide, tall), None, paint).access =
        Some(Access::new(Role::Heading, heading));
    y += tall + size * 0.75;

    let mut order = 0;
    let mut focus = || {
        order += 1;
        Some(Focus { order, group: None })
    };
    // A television is chosen on with its remote alone, with nothing to type.
    if !viewport.tv {
        let words = said("Search languages");
        let rect = Rect::new(middle(wide), y, wide, size * 2.75);
        let border = Some((1.0, theme.text_secondary));
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: rect.h / 2.0, border };
        let node = scene.push(FIND, rect, None, paint);
        node.focus = focus();
        node.action = Some(Action::App(FIND));
        let access = Access::new(Role::TextField, words).value(view.typed.to_owned());
        node.access = Some(access.typing(Keyboard::Words, Enter::default()));
        let (shown, ink) =
            if view.typed.is_empty() { (words, theme.text_secondary) } else { (view.typed, theme.text) };
        let inside = Rect::new(rect.x + size, rect.y + (rect.h - size * 1.3) / 2.0, rect.w - size * 2.0, size * 1.3);
        let style = TextStyle::new(size, ink).lines(1);
        scene.push("language/typed", inside, None, Paint::Text { text: shown.to_owned(), style });
        y += rect.h + size * 0.75;
    }

    // Continue stays at the foot, and the languages scroll between.
    let button = Rect::new(
        middle(avail.min(size * 22.0)),
        viewport.size.1 - insets.bottom - size * 3.75,
        avail.min(size * 22.0),
        size * 3.0,
    );
    let area = Rect::new(insets.left, y, free, (button.y - y - size * 0.75).max(size * 6.0));
    let scroller = Some(scene.scrollers.len());

    // A television has the same grid, with room for the longest names from the sofa.
    let columns = (((avail + gap) / (size * 10.0 + gap)) as usize).clamp(1, 5);
    let cell = ((avail - gap * (columns - 1) as f32) / columns as f32).min(size * 13.0);
    let inner = cell - size;
    let own = |ink| TextStyle::new(size * 1.1, ink).bold().centered().lines(2);
    let note = |ink| TextStyle::new(if viewport.tv { size } else { size * 0.8 }, ink).centered().lines(2);
    let groups = groups(device, view.typed);
    let mut down = size * 0.25;
    let listed = |key: &str, words: &str, down: &mut f32, scene: &mut Scene, text: &mut dyn TextMeasure| {
        let style = TextStyle::new(size * 0.9, theme.text_secondary).bold().centered().lines(2);
        let tall = text.measure(words, &style, wide).height;
        let rect = Rect::new((free - wide) / 2.0, *down, wide, tall);
        let paint = Paint::Text { text: words.to_owned(), style };
        scene.push(key, rect, scroller, paint).access = Some(Access::new(Role::Heading, words));
        *down += tall + gap;
    };
    for (at, (title, group)) in groups.iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        listed(&format!("language/group/{at}"), said(title), &mut down, &mut scene, text);
        for row in group.chunks(columns) {
            let heights: Vec<(f32, f32)> = row
                .iter()
                .map(|one| {
                    let name = text.measure(one.own, &own(theme.text), inner).height;
                    let partly = if one.tag == "en" {
                        0.0
                    } else {
                        text.measure(one.partly, &note(theme.text), inner).height
                    };
                    (name, partly)
                })
                .collect();
            let tall = heights.iter().map(|(name, partly)| name + partly).fold(size * 2.0, f32::max) + size;
            let left = (free - (cell * row.len() as f32 + gap * (row.len() - 1) as f32)) / 2.0;
            for (column, (one, (name, partly))) in row.iter().zip(heights).enumerate() {
                let index = LANGUAGES.iter().position(|known| known.tag == one.tag).unwrap_or_default();
                let key = CHOICES[index];
                let rect = Rect::new(left + column as f32 * (cell + gap), down, cell, tall);
                let chosen = one.tag == view.chosen;
                let border = Some(if chosen { (2.5, theme.accent) } else { (1.0, theme.border) });
                let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border };
                let node = scene.push(key, rect, scroller, paint);
                node.focus = focus();
                node.action = Some(Action::App(key));
                let access = Access::new(Role::Radio, one.own).checked(chosen);
                node.access = Some(if partly > 0.0 { access.value(one.partly.to_owned()) } else { access });
                let top = rect.y + (tall - name - partly) / 2.0;
                let place = Rect::new(rect.x + size * 0.5, top, inner, name);
                let paint = Paint::Text { text: one.own.into(), style: own(theme.text) };
                scene.push(&format!("{key}/name"), place, scroller, paint);
                if partly > 0.0 {
                    let place = Rect::new(place.x, top + name, inner, partly);
                    let paint = Paint::Text { text: one.partly.into(), style: note(theme.text_secondary) };
                    scene.push(&format!("{key}/partly"), place, scroller, paint);
                }
            }
            down += tall + gap;
        }
        down += size * 0.5;
    }
    if groups.iter().all(|(_, group)| group.is_empty()) {
        listed("language/none", said("No language found"), &mut down, &mut scene, text);
    }
    let most = (down - area.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("language/list"),
        parent: None,
        viewport: area,
        axis: Axis::Vertical,
        content: down,
        offset: view.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });

    let words = said("Continue");
    let paint =
        Paint::Box { fill: Fill::Solid(theme.accent), radius: theme.button_radius(button.h, viewport.tv), border: None };
    let node = scene.push(DONE, button, None, paint);
    node.focus = focus();
    node.action = Some(Action::App(DONE));
    node.access = Some(Access::new(Role::Button, words));
    let inside = Rect::new(button.x, button.y + (button.h - size * 1.3) / 2.0, button.w, size * 1.3);
    let style = TextStyle::new(size, theme.on_accent).bold().centered();
    scene.push("language/continue/label", inside, None, Paint::Text { text: words.into(), style });
    // Most often the language is right already: one press and on. A remote starts on the device's own language.
    let mine = groups[0].1.first().and_then(|one| LANGUAGES.iter().position(|known| known.tag == one.tag));
    scene.default_focus = Some(match mine {
        Some(index) if viewport.tv => NodeId::of(CHOICES[index]),
        _ => NodeId::of(DONE),
    });
    if words::mirrored() {
        search::mirror(&mut scene);
    }
    scene
}

/// How much of the top of a page the globe takes.
pub fn globe_room(viewport: &Viewport) -> f32 {
    signing_size(viewport) * 3.0
}

/// The globe with the present language's own name, in the page's top corner: its right one, or its left one in a
/// language read from the right.
pub fn globe(scene: &mut Scene, viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, chosen: Option<&str>) {
    let room = safe(viewport);
    let size = signing_size(viewport);
    let own = words::spoken(chosen).own;
    let mut style = TextStyle::new(size * 0.9, theme.text).bold().lines(1);
    if viewport.comfort.bold_text {
        style.weight = 900;
    }
    let name = text.measure(own, &style, 10_000.0).width + 2.0;
    let (side, pad) = (size * 1.2, size * 0.75);
    let width = pad * 2.0 + side + size * 0.4 + name;
    let x = if words::mirrored() {
        room.insets.left + pad
    } else {
        viewport.size.0 - room.insets.right - pad - width
    };
    let rect = Rect::new(x, room.insets.top + size * 0.4, width, size * 2.5);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: rect.h / 2.0, border: Some((1.0, theme.border)) };
    let node = scene.push(GLOBE, rect, None, paint);
    // Last in order, so that no page starts on it.
    node.focus = Some(Focus { order: 20_000, group: None });
    node.action = Some(Action::App(GLOBE));
    node.access = Some(Access::new(Role::Button, own).value(said("Language").to_owned()));
    let icon = Rect::new(rect.x + pad, rect.y + (rect.h - side) / 2.0, side, side);
    let paint = Paint::Icon { name: crate::settings_icons::named("Globe"), color: theme.text };
    scene.push("language/globe/mark", icon, None, paint);
    let place = Rect::new(icon.right() + size * 0.4, rect.y + (rect.h - size * 1.2) / 2.0, name, size * 1.2);
    scene.push("language/globe/name", place, None, Paint::Text { text: own.into(), style });
}

#[cfg(test)]
mod tests {
    use witty_scene::TextSize;

    use super::*;

    struct Even;

    impl TextMeasure for Even {
        fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextSize {
            let width = text.chars().count() as f32 * style.size * 0.5;
            let height = style.size * 1.3 * (width / max_width).ceil().max(1.0);
            TextSize { width: width.min(max_width), height, lines: 1 }
        }
    }

    fn drawn(size: (f32, f32), tv: bool, typed: &str) -> Scene {
        let viewport = Viewport {
            size,
            scale: 1.0,
            insets: witty_scene::Insets::default(),
            tv,
            comfort: witty_shell::Comfort::USUAL,
        };
        let device: Vec<_> = LANGUAGES.iter().filter(|one| one.tag == "de" || one.tag == "en").collect();
        let view = Languages { chosen: "de", typed, scrolled: None };
        languages(&viewport, &Theme::default(), &mut Even, &view, &device)
    }

    fn choices(scene: &Scene) -> Vec<Rect> {
        let pick = |key: &&str| scene.node(NodeId::of(key)).map(|node| node.rect);
        CHOICES.iter().filter_map(pick).collect()
    }

    #[test]
    fn every_language_is_a_button_and_a_television_has_a_grid_and_no_typing() {
        let phone = drawn((393.0, 852.0), false, "");
        assert_eq!(choices(&phone).len(), LANGUAGES.len());
        assert!(phone.node(NodeId::of(FIND)).is_some());
        assert_eq!(phone.default_focus, Some(NodeId::of(DONE)));
        let tv = drawn((2304.0, 1296.0), true, "");
        assert!(tv.node(NodeId::of(FIND)).is_none());
        let columns: std::collections::BTreeSet<_> = choices(&tv).iter().map(|rect| rect.x as i32).collect();
        assert_eq!(columns.len(), 5 + 1, "five across, and the device's two centred above");
        assert_ne!(tv.default_focus, Some(NodeId::of(DONE)));
    }

    #[test]
    fn the_search_finds_by_either_name() {
        assert_eq!(choices(&drawn((393.0, 852.0), false, "japan")).len(), 1);
        assert_eq!(choices(&drawn((393.0, 852.0), false, "日本")).len(), 1);
        assert_eq!(choices(&drawn((393.0, 852.0), false, "zzz")).len(), 0);
    }
}
