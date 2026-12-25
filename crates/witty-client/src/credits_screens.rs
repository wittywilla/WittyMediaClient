//! The open-source credits, drawn: a searchable list of everything the app is built from, and a page for each part with
//! its licence's full text. The same on every platform. Both hold only what is on the screen, and a little more: the
//! list has a row for each credit and the text a node for each paragraph, but only those near what is in sight are in
//! the scene, and scrolling past them asks for another scene (see `Scroller::covers`).

use std::sync::OnceLock;

use witty_app_credits::Entry;
use witty_scene::{
    Access, Action, Axis, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextMeasure, TextStyle, Theme,
};
use witty_shell::Viewport;

use crate::credits::{Credits, MOST_PARTS, kind_words, line_of};
use crate::screens::{Chip, across, base, chip, column, numbered};

/// The button on the sign-in screen that opens the credits.
pub const OPEN: &str = "credits/open";
pub const SEARCH: &str = "credits/search";
pub const BACK: &str = "credits/back";
/// Copies the licence text.
pub const COPY: &str = "credits/copy";
/// Opens the part's source in the system's browser.
pub const LINK: &str = "credits/link";
const ROW: &str = "credits/row/";
/// What the list's scene is called: the same for every search, so that the scroll is kept from one to the next.
pub const LIST: &str = "Open-source credits";

fn rows() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, ROW, MOST_PARTS)
}

pub fn row_name(at: usize) -> Option<&'static str> {
    rows().get(at).copied()
}

/// Which row of the list a button is.
pub fn row_of(name: &str) -> Option<usize> {
    name.strip_prefix(ROW)?.parse().ok()
}

/// What the list shows.
pub struct ListView<'a> {
    pub credits: &'a Credits,
    /// The entries that match the search, in order.
    pub shown: &'a [usize],
    pub query: &'a str,
    pub scrolled: Option<f32>,
}

/// The rows to draw of a list that scrolls, and the offsets the scene is good for: those in sight, and a screen
/// of them on each side.
pub(crate) fn window(offset: f32, view_h: f32, pitch: f32, count: usize) -> (usize, usize, (f32, f32)) {
    let first = ((offset - view_h) / pitch).floor().max(0.0) as usize;
    let last = (((offset + view_h * 2.0) / pitch).ceil() as usize).min(count);
    let from = if first == 0 { 0.0 } else { first as f32 * pitch };
    let to = if last >= count { f32::INFINITY } else { last as f32 * pitch - view_h };
    (first.min(count), last, (from, to))
}

/// The way back: at the top left, or the pill at `foot` on a television and in a headset.
fn way_back(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, foot: Rect, plain: (Rgba, Rgba)) {
    if crate::screens::back_on_top(viewport) {
        crate::screens::back_at_top(scene, viewport, theme, size, BACK, true);
    } else {
        let back = Chip {
            key: BACK,
            words: "Back",
            spoken: "Back".into(),
            rect: foot,
            works: true,
            chosen: None,
            group: None,
            focus: Focus { order: 1_000_000, group: Some("credits/bar".into()) },
            scroller: None,
            plain,
        };
        chip(scene, theme, size, back);
    }
    if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of(BACK)) {
        node.action = Some(Action::Back);
    }
}

pub fn list(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &ListView<'_>) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new(LIST, viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.4);
    let top = crate::screens::back_on_top(viewport);
    let mut y = viewport.insets.top + size * if top { 4.0 } else { 1.0 };

    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(LIST, &style, width).height;
    let node =
        scene.push("credits/title", Rect::new(x, y, width, height), None, Paint::Text { text: LIST.into(), style });
    let mut access = Access::new(Role::Heading, LIST);
    access.level = 1;
    node.access = Some(access);
    y += height + size * 0.4;

    let intro =
        "Everything this app is built from, and the license each part is under. Open a part to read its license.";
    let style = TextStyle::new(size * 0.9, theme.text_secondary).lines(3);
    let height = text.measure(intro, &style, width).height;
    scene
        .push("credits/intro", Rect::new(x, y, width, height), None, Paint::Text { text: intro.into(), style })
        .access = Some(Access::new(Role::Text, intro));
    y += height + size * 0.7;

    // The search.
    let field = Rect::new(x, y, width, size * 2.6);
    let paint = Paint::Box { fill: Fill::Solid(theme.background), radius: 10.0, border: Some((1.0, theme.border)) };
    let node = scene.push(SEARCH, field, None, paint);
    node.focus = Some(Focus { order: 1, group: Some("credits/search".into()) });
    node.action = Some(Action::App(SEARCH));
    node.access = Some(
        Access::new(Role::SearchField, "Search by name or license")
            .value(view.query)
            .typing(witty_scene::Keyboard::Words, witty_scene::Enter::Search),
    );
    let shown = if view.query.is_empty() { "Search by name or license" } else { view.query };
    let ink = if view.query.is_empty() { theme.text_secondary } else { theme.text };
    let inside =
        Rect::new(field.x + size * 0.8, field.y + (field.h - size * 1.3) / 2.0, field.w - size * 1.6, size * 1.3);
    scene.push(
        "credits/search/words",
        inside,
        None,
        Paint::Text { text: shown.into(), style: TextStyle::new(size, ink) },
    );
    y += field.h + size * 0.5;

    let count = view.shown.len();
    let said = match (view.query.trim().is_empty(), count) {
        (_, 0) => format!("No part matches “{}”.", view.query.trim()),
        (true, all) => format!("{all} parts"),
        (false, found) => format!("{found} of {} parts", view.credits.len()),
    };
    let style = TextStyle::new(size * 0.9, theme.text_secondary).lines(2);
    let height = text.measure(&said, &style, width).height;
    let access = Access::new(Role::Status, said.clone());
    scene.push("credits/count", Rect::new(x, y, width, height), None, Paint::Text { text: said, style }).access =
        Some(access);
    y += height + size * 0.5;

    // The room the way back takes at the foot, where it stands there.
    let bar_y = viewport.size.1 - viewport.insets.bottom - size - if top { 0.0 } else { chip_h };
    way_back(&mut scene, viewport, theme, size, Rect::new(x, bar_y, width, chip_h), (theme.card, theme.text));

    let region = Rect::new(x, y, width, (bar_y - size * 0.6 - y).max(chip_h));
    let (pad, row_h) = (size * 0.7, size * 3.4);
    let pitch = row_h + gap;
    let content = (count as f32 * pitch - gap).max(0.0);
    let offset = view.scrolled.unwrap_or(0.0).clamp(0.0, (content - region.h).max(0.0));
    let (first, last, covers) = window(offset, region.h, pitch, count);
    scene.scrollers.push(Scroller {
        id: NodeId::of("credits/list"),
        parent: None,
        viewport: region,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 0.5,
        reversed: false,
        covers,
    });
    let scroller = Some(0);
    let (name_style, line_style) =
        (TextStyle::new(size, theme.text).bold(), TextStyle::new(size * 0.85, theme.text_secondary));
    for (row, at) in view.shown.iter().enumerate().take(last).skip(first) {
        let Some(entry) = view.credits.entry(*at) else { continue };
        let Some(key) = row_name(row) else { break };
        let top = row as f32 * pitch;
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
        let node = scene.push(key, Rect::new(0.0, top, region.w, row_h), scroller, paint);
        node.focus = Some(Focus { order: 100 + row as u32, group: None });
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Button, format!("{} {}, {}", entry.name, entry.version, entry.licence)));
        let inner = region.w - pad * 2.0;
        let paint = Paint::Text { text: entry.name.clone(), style: name_style };
        scene.push(&format!("{key}/name"), Rect::new(pad, top + pad * 0.8, inner, size * 1.3), scroller, paint);
        let paint = Paint::Text { text: line_of(entry), style: line_style };
        scene.push(
            &format!("{key}/line"),
            Rect::new(pad, top + pad * 0.8 + size * 1.5, inner, size * 1.1),
            scroller,
            paint,
        );
    }
    scene.default_focus = Some(NodeId::of(SEARCH));
    scene
}

/// What a part's page remembers of the measuring of its text, which is slow and only changes with the width.
#[derive(Default)]
pub struct Measured {
    key: [u32; 3],
    heights: Vec<f32>,
}

/// What a part's page shows.
pub struct DetailView<'a> {
    pub entry: &'a Entry,
    pub paragraphs: &'a [String],
    pub scrolled: Option<f32>,
    /// A browser and a clipboard are there to use.
    pub can_open: bool,
    pub can_copy: bool,
}

pub fn detail(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    view: &DetailView<'_>,
    measured: &mut Measured,
) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let entry = view.entry;
    let title = format!("{} {}", entry.name, entry.version);
    let mut scene = Scene::new(&title, viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let top = crate::screens::back_on_top(viewport);
    let mut y = viewport.insets.top + size * if top { 4.0 } else { 1.0 };

    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(3);
    let height = text.measure(&title, &style, width).height;
    let node =
        scene.push("credits/title", Rect::new(x, y, width, height), None, Paint::Text { text: title.clone(), style });
    let mut access = Access::new(Role::Heading, title.clone());
    access.level = 1;
    node.access = Some(access);
    y += height + size * 0.3;

    let mut facts = format!("{} · License: {}", kind_words(entry.kind), entry.licence);
    if !entry.note.is_empty() {
        facts.push('\n');
        facts.push_str(&entry.note);
    }
    let style = TextStyle::new(size * 0.9, theme.text_secondary).lines(6);
    let height = text.measure(&facts, &style, width).height;
    let access = Access::new(Role::Text, facts.clone());
    scene.push("credits/facts", Rect::new(x, y, width, height), None, Paint::Text { text: facts, style }).access =
        Some(access);
    y += height + size * 0.3;

    // Where the source is, as words to read even where there is no browser to open it in.
    let style = TextStyle::new(size * 0.85, theme.accent).lines(3);
    let height = text.measure(&entry.source, &style, width).height;
    let node = scene.push(
        "credits/source",
        Rect::new(x, y, width, height),
        None,
        Paint::Text { text: entry.source.clone(), style },
    );
    node.access = Some(Access::new(Role::Text, format!("Source: {}", entry.source)));
    y += height + size * 0.6;

    let mut buttons: Vec<(&'static str, &str, String)> = Vec::new();
    if view.can_open {
        buttons.push((LINK, "Open source page", format!("Open the source page of {}", entry.name)));
    }
    if view.can_copy {
        buttons.push((COPY, "Copy license text", format!("Copy the license text of {}", entry.name)));
    }
    let plain = (theme.card, theme.text);
    for (at, (rect, (key, words, spoken))) in
        across(x, y, width, chip_h, gap, buttons.len()).zip(buttons.iter()).enumerate()
    {
        let focus = Focus { order: 10 + at as u32, group: Some("credits/buttons".into()) };
        let button = Chip {
            key,
            words,
            spoken: spoken.clone(),
            rect,
            works: true,
            chosen: None,
            group: None,
            focus,
            scroller: None,
            plain,
        };
        chip(&mut scene, theme, size, button);
    }
    if !buttons.is_empty() {
        y += chip_h + size * 0.6;
    }

    // The room the way back takes at the foot, where it stands there.
    let bar_y = viewport.size.1 - viewport.insets.bottom - size - if top { 0.0 } else { chip_h };
    way_back(&mut scene, viewport, theme, size, Rect::new(x, bar_y, width, chip_h), plain);

    // The text.
    let region = Rect::new(x, y, width, (bar_y - size * 0.6 - y).max(chip_h));
    let pad = size * 0.7;
    let inner = region.w - pad * 2.0;
    let style = TextStyle::new(size * 0.9, theme.text).lines(100_000);
    let key = [inner.to_bits(), size.to_bits(), view.paragraphs.len() as u32];
    if measured.key != key || measured.heights.len() != view.paragraphs.len() {
        measured.heights = view.paragraphs.iter().map(|each| text.measure(each, &style, inner).height).collect();
        measured.key = key;
    }
    let between = size * 0.6;
    let mut tops = Vec::with_capacity(measured.heights.len());
    let mut at = pad;
    for height in &measured.heights {
        tops.push(at);
        at += height + between;
    }
    let content = at + pad - between;
    let offset = view.scrolled.unwrap_or(0.0).clamp(0.0, (content - region.h).max(0.0));
    // The paragraphs that are in sight, and a screen of them on each side.
    let first = tops.partition_point(|top| *top < offset - region.h).saturating_sub(1);
    let last = tops.partition_point(|top| *top < offset + region.h * 2.0);
    let from = if first == 0 { 0.0 } else { tops[first] };
    let to = if last >= tops.len() { f32::INFINITY } else { tops[last] - region.h };
    scene.scrollers.push(Scroller {
        id: NodeId::of("credits/text"),
        parent: None,
        viewport: region,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 0.5,
        reversed: false,
        covers: (from, to),
    });
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
    scene.push("credits/text/card", Rect::new(0.0, 0.0, region.w, content.max(region.h)), Some(0), paint);
    for index in first..last.min(tops.len()) {
        let paint = Paint::Text { text: view.paragraphs[index].clone(), style };
        let rect = Rect::new(pad, tops[index], inner, measured.heights[index]);
        let node = scene.push(&format!("credits/text/{index}"), rect, Some(0), paint);
        // Each paragraph is somewhere to go to with the keys, a remote or a screen reader, which is how it scrolls.
        node.focus = Some(Focus { order: 100 + index as u32, group: None });
        node.access = Some(Access::new(Role::Text, view.paragraphs[index].clone()));
    }
    scene.default_focus = Some(NodeId::of(if view.can_open {
        LINK
    } else if view.can_copy {
        COPY
    } else {
        BACK
    }));
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_of_rows_covers_what_is_in_sight_with_a_screen_each_side() {
        // 1000 rows of 10, a view of 100.
        let (first, last, (from, to)) = window(0.0, 100.0, 10.0, 1000);
        assert_eq!((first, last, from), (0, 20, 0.0));
        assert_eq!(to, 20.0 * 10.0 - 100.0);
        let (first, last, (from, to)) = window(5_000.0, 100.0, 10.0, 1000);
        assert_eq!((first, last), (490, 520));
        assert!(from <= 5_000.0 - 100.0 && to >= 5_000.0, "{from} {to}");
        // The end is open, and few rows are all there.
        assert_eq!(window(9_900.0, 100.0, 10.0, 1000).2.1, f32::INFINITY);
        assert_eq!(window(0.0, 100.0, 10.0, 3), (0, 3, (0.0, f32::INFINITY)));
    }
}
