//! The settings pages, drawn: a title, what the page holds, in a list that scrolls, and a button to go back.
//! What a page holds is `settings::Item`; this only lays it out. Every button and line is named by [`ACT`] and its place
//! in the page, so the app maps a press to what [`crate::settings::acts_of`] says is there.

use std::borrow::Cow;
use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, Scroller,
    TextMeasure, TextStyle, Theme,
};
use witty_screens::ServerName;
use witty_shell::Viewport;

use crate::brand;
use crate::screens::{Chip as Button, Typed, base, chip, choices, colour_of, column, numbered, safe, sample, split, typed};
use crate::settings::{Act, Card, Chip, Field, Item, Letter, Note, Press, Slot, Tile, Tone, Wire};
use crate::words::tr;

/// What a button or line is named, with its place among the page's.
pub const ACT: &str = "pref/";
/// The most buttons and lines one page has: a name has eighty letters, and the colours and the badge add about a
/// hundred more.
pub const MOST_ACTS: usize = 320;
/// Goes back, or ends settings from the first page.
pub const BACK: &str = "pref/back";

pub fn act_name(at: usize) -> Option<&'static str> {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, ACT, MOST_ACTS).get(at).copied()
}

/// What a place along a page's bars is named, with its number: a hundred to each bar, in the order the page has them.
const SLIDE: &str = "pref/slide/";
const PLACES: usize = 100;
const MOST_BARS: usize = 4;

fn slide_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, SLIDE, PLACES * MOST_BARS)
}

/// Which bar of the page was pressed, and how far along it: 0 at its start and 1 at its end.
pub fn slid(name: &str) -> Option<(usize, f64)> {
    let at = crate::screens::numbered_by(name, SLIDE)?;
    Some((at / PLACES, (at % PLACES) as f64 / (PLACES - 1) as f64))
}

/// The surface of a remote to move a finger over.
pub const PAD: &str = "pref/pad";

/// The bar of the page that a node is of, by its number, and where it is in the window.
pub fn bar_of(scene: &Scene, id: NodeId) -> Option<(usize, Rect)> {
    let at = slide_names().iter().position(|name| NodeId::of(name) == id)?;
    let bar = at / PLACES;
    let place = |at: usize| Some(scene.on_screen(scene.node(NodeId::of(slide_names()[at]))?).0);
    let (first, last) = (place(bar * PLACES)?, place(bar * PLACES + PLACES - 1)?);
    Some((bar, Rect::new(first.x, first.y, last.right() - first.x, first.h)))
}

/// What a page is drawn from.
pub struct Show<'a> {
    pub title: &'a str,
    pub items: &'a [Item],
    pub note: Option<&'a Note>,
    pub busy: bool,
    pub scrolled: Option<f32>,
    pub fresh: bool,
    /// What the frame draws the server's name with.
    pub names: &'a witty_screens::scene::Theme,
    /// What the button at the foot says.
    pub leaving: &'static str,
    /// The way to the page, in small words over its title. Empty on a first page.
    pub over: &'a str,
}

/// Some words with their first letter large, as a heading has it.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn rgba(colour: witty_screens::scene::Colour) -> Rgba {
    Rgba(colour.parts())
}

/// A colour `part` of the way from `ground` to `over`.
fn blend(ground: Rgba, over: Rgba, part: f32) -> Rgba {
    let mix = |at: usize| (f32::from(ground.0[at]) * (1.0 - part) + f32::from(over.0[at]) * part).round() as u8;
    Rgba([mix(0), mix(1), mix(2), 255])
}

/// How wide some words are, with the room a space takes when they begin or end with one.
fn wide(text: &mut dyn TextMeasure, words: &str, style: &TextStyle) -> f32 {
    let measure = |text: &mut dyn TextMeasure, words: &str| text.measure(words, style, 10_000.0).width;
    if words.trim() == words {
        return measure(text, words);
    }
    measure(text, &format!("|{words}|")) - measure(text, "||")
}

/// Where the columns of a page of several groups go: how many, the left edge of the first, how wide each is and how far
/// it is from one to the next. None where one column is all there is room for.
fn columns(viewport: &Viewport, size: f32, most: usize) -> Option<(usize, f32, f32, f32)> {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let (gutter, avail) = (size * 1.5, free - size * 2.5);
    let each = (avail - gutter * 2.0) / 3.0;
    if most > 2 && each >= size * 18.0 {
        let each = each.min(size * 28.0);
        let left = viewport.insets.left + (free - each * 3.0 - gutter * 2.0) / 2.0;
        return Some((3, left, each, each + gutter));
    }
    split(viewport, size).map(|(left, second, each)| (2, left, each, second - left))
}

const TICK: &str = "outline:M9.2 19.2L2.8 12.8L5 10.6L9.2 14.8L19 5L21.2 7.2z";

/// Has the button that does this in focus first, where that isn't simply the first one.
pub fn start_on(scene: &mut Scene, items: &[Item], press: Option<Press>) {
    let at = press.and_then(|press| {
        let act = Act::Press(press);
        crate::settings::acts_of(items).iter().position(|one| *one == act)
    });
    if let Some(name) = at.and_then(act_name) {
        scene.default_focus = Some(NodeId::of(name));
    }
}

/// The page is one question or one thing to compare, whose words stand in the middle with it.
fn asks(items: &[Item]) -> bool {
    let shows = items.iter().any(|item| matches!(item, Item::Compare { .. } | Item::Digits(_) | Item::Big { .. }));
    let answers = matches!(items.last(), Some(Item::Chips(chips)) if chips.len() <= 3);
    (shows || answers)
        && items.iter().all(|item| match item {
            Item::Text(..) | Item::Chips(_) | Item::Compare { .. } | Item::Digits(_) | Item::Big { .. } => true,
            Item::Heading(_) | Item::Code(..) => shows,
            _ => false,
        })
}

/// The page stands in the middle of the window: a question, or one that wants a single line typed first.
fn stands_in_the_middle(items: &[Item]) -> bool {
    let lines = items.iter().filter(|item| matches!(item, Item::Field { .. })).count();
    let others: Vec<Item> = items.iter().filter(|item| !matches!(item, Item::Field { .. })).cloned().collect();
    lines <= 1 && asks(&others)
}

/// The body text of these pages. Across a room it is 28 of a television's 1080.
fn lettering(viewport: &Viewport) -> f32 {
    base(viewport) * if viewport.tv { 34.0 / 29.0 } else { 1.0 }
}

/// Smaller words than the body text, `part` of it; on a television none are smaller.
fn lesser(tv: bool, size: f32, part: f32) -> f32 {
    if tv { size } else { size * part }
}

pub fn page(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, show: &Show<'_>) -> Scene {
    if shape(show) != Shape::Plain {
        return drawn(viewport, theme, text, show, 2);
    }
    // "This device" is two groups beside two or three, and stays so.
    if show.title == "This device" {
        return drawn(viewport, theme, text, show, 2);
    }
    // Two columns where they hold it all, and a third where they don't and there is room for it.
    let two = drawn(viewport, theme, text, show, 2);
    match two.scrollers.first() {
        Some(list) if list.content > list.viewport.h => drawn(viewport, theme, text, show, 3),
        _ => two,
    }
}

/// How a page is put together.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Plain,
    /// The first page of the settings: the person across the top, over two columns.
    Home,
    /// What the page says first across the top, over two cards side by side.
    Cards,
}

fn shape(show: &Show<'_>) -> Shape {
    if matches!(show.items.first(), Some(Item::Header { .. })) {
        return Shape::Home;
    }
    let headings = show.items.iter().filter(|item| matches!(item, Item::Heading(_))).count();
    if show.title == "Watch party" && headings > 1 { Shape::Cards } else { Shape::Plain }
}

/// Two columns that are no wider together than a page of settings or of two cards is: 1080, and 1500 of a television's
/// 1920. None where each would be under 22 sizes of text.
/// `cards`: each column stands in a card of its own, which takes room round it.
fn pair(viewport: &Viewport, size: f32, cards: bool) -> Option<(usize, f32, f32, f32)> {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let widest = if viewport.tv { 1500.0 * viewport.size.0 / 1920.0 } else { (size * 54.0).max(1080.0) };
    let (gutter, edges) = if cards { (size * 2.4, size * 3.4) } else { (size * 1.5, size * 2.5) };
    let each = ((free - edges - gutter) / 2.0).min((widest - gutter) / 2.0);
    let left = viewport.insets.left + (free - each * 2.0 - gutter) / 2.0;
    (each >= size * 22.0).then_some((2, left, each, each + gutter))
}

/// What the item `at` says about the switch before it, where that is what it is.
fn about(items: &[Item], at: usize) -> Option<&str> {
    let before = at.checked_sub(1).and_then(|before| items.get(before));
    match (before, items.get(at)) {
        (Some(Item::Switch { .. }), Some(Item::Text(words, Tone::Quiet))) => Some(words),
        _ => None,
    }
}

fn drawn(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, show: &Show<'_>, most_columns: usize) -> Scene {
    let viewport = &safe(viewport);
    let title = tr(show.title);
    let size = lettering(viewport);
    // A page of several groups stands in two columns where the window has room for them.
    let groups = show.items.iter().filter(|item| matches!(item, Item::Heading(_))).count();
    let kind = shape(show);
    let several = if kind == Shape::Plain { columns(viewport, size, most_columns) } else { pair(viewport, size, kind == Shape::Cards) };
    let several = several.filter(|_| groups > 1 || kind == Shape::Home);
    // A grid of looks takes up to 1200 points; other pages of one column are as narrow as is comfortably read.
    let grid = show.items.iter().any(|item| matches!(item, Item::Cards(_)));
    let (x, width) = match several {
        Some((count, left, each, across)) => (left, across * (count - 1) as f32 + each),
        // A headset's panel is wide and low: pictures to choose from stand in one row there, with what goes on after
        // them in view.
        None if crate::host::in_headset() && grid => column(viewport, size * 52.0),
        None => column(viewport, size * if grid { 66.0 } else { 34.0 }),
    };
    let mut scene = Scene::new(show.title, viewport.size, theme);
    let chip_h = size * 2.6;
    let mut y = viewport.insets.top + size;

    // Where the way back is: at the top left, and on a television and in a headset along the foot.
    let leaves = matches!(show.leaving, "Back" | "Done");
    let at_top = leaves && crate::screens::back_on_top(viewport);
    // A page that is one large picture and a few words says its piece itself.
    let pictured = show.items.iter().any(|item| matches!(item, Item::Big { .. }));
    let stage = crate::built::stage(crate::built::VERSION).filter(|_| !pictured);
    // The stage's word stands inside the safe area: beside the way back, or on a line over the title.
    let word_at = if at_top { viewport.insets.top + size * 1.7 } else { y };
    if at_top {
        crate::screens::back_at_top(&mut scene, viewport, theme, size, BACK, true);
        y = viewport.insets.top + size * 4.0;
    } else if stage.is_some() {
        y += size;
    }

    let title_y = y;
    // Where the way here and the title would hold much of a short window, or of one with large text, they scroll away
    // with the list rather than stand over it. A television keeps them.
    let style = TextStyle::new(size * 1.4, theme.text).bold().centered().lines(2);
    let height = if pictured { 0.0 } else { text.measure(&title, &style, width).height };
    let over_high = if pictured || show.over.is_empty() { 0.0 } else { size * 1.3 };
    let room = viewport.size.1 - viewport.insets.top - viewport.insets.bottom;
    let rides = !viewport.tv && !pictured && y + over_high + height - viewport.insets.top > room * 0.25;
    // In the list's own places, where they go with it: from its corner.
    let (head_x, head_y, head_in) = if rides { (0.0, 0.0, Some(0)) } else { (x, y, None) };
    // The way here, over the title.
    if !pictured && !show.over.is_empty() {
        let style = TextStyle::new(lesser(viewport.tv, size, 0.8), theme.text_secondary).bold().centered().lines(1);
        let paint = Paint::Text { text: show.over.to_owned(), style };
        let at = Rect::new(head_x, head_y, width, size * 1.1);
        scene.push("pref/over", at, head_in, paint).access = Some(Access::new(Role::Text, show.over));
    }

    if !pictured {
        let paint = Paint::Text { text: title.clone(), style };
        let at = Rect::new(head_x, head_y + over_high, width, height);
        let node = scene.push("pref/title", at, head_in, paint);
        let mut access = Access::new(Role::Heading, title);
        access.level = 1;
        node.access = Some(access);
    }
    // How far along the app is, over the end of the title's line: a long title reaches to the column's edge.
    if let Some(word) = stage {
        let style = TextStyle::new(lesser(viewport.tv, size, 0.7), theme.text_secondary).bold().lines(1);
        let style = TextStyle { align: witty_scene::Align::Right, ..style };
        // Beside the way back it is as far from its edge of the window as that is from the other.
        let end = if at_top { viewport.size.0 - viewport.insets.right - size * 1.45 } else { x + width };
        let at = Rect::new(end - size * 7.0, word_at, size * 7.0, size * 0.9);
        let paint = Paint::Text { text: word.into(), style };
        scene.push("pref/stage", at, None, paint).access = Some(Access::new(Role::Text, word));
    }
    let head = over_high + height + size * 0.8;
    if !rides {
        y += head;
    }

    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    // The first time round, the way on is pinned at the foot: under more cards than a screen holds, a television
    // would show only the way out.
    let on = match show.items.last() {
        Some(Item::Chips(chips)) => chips.first().filter(|chip| {
            chips.len() == 1 && matches!(chip.press, Press::FirstNext | Press::FirstUse)
        }),
        _ => None,
    };
    let barred = on.is_some() || !(at_top || show.leaving.is_empty());
    let mut foot = if barred { bar_y } else { viewport.size.1 - viewport.insets.bottom };
    // In a headset the way back at the foot has room of its own: a ray that means what is over it doesn't meet it.
    if crate::host::in_headset() && !at_top && !show.leaving.is_empty() {
        foot -= size;
    }
    let said = match (show.note, show.busy) {
        (Some(note), _) => Some((note.words.as_str(), if note.bad { theme.danger } else { theme.text }, note.bad)),
        (None, true) => Some(("Working…", theme.text_secondary, false)),
        (None, false) => None,
    };
    if let Some((words, ink, alert)) = said {
        let style = TextStyle::new(lesser(viewport.tv, size, 0.95), ink).lines(4);
        let height = text.measure(words, &style, width).height;
        foot -= height + size * 0.6;
        let paint = Paint::Text { text: words.to_owned(), style };
        let node = scene.push("pref/note", Rect::new(x, foot, width, height), None, paint);
        node.access = Some(Access::new(if alert { Role::Alert } else { Role::Status }, words));
    }
    let back = &*tr(show.leaving);
    let focus = Focus { order: 1_000_000, group: Some("pref/bar".into()) };
    let button = Button {
        key: BACK,
        words: back,
        spoken: back.into(),
        rect: {
            let wide = width.min(size * 34.0);
            // A television's remote goes back by itself, so its way on stands alone.
            let each = if on.is_some() && !at_top && !viewport.tv { (wide - size * 0.8) / 2.0 } else { wide };
            let each = if on.is_some() && show.leaving == "Follow the server" { (wide - size * 0.8) / 2.0 } else { each };
            Rect::new(x + (width - wide) / 2.0, bar_y, each, chip_h)
        },
        works: true,
        chosen: None,
        group: None,
        focus,
        scroller: None,
        plain: (theme.card, theme.text),
    };
    let bare = show.leaving.is_empty();
    let beside = button.rect;
    // Where the way out is left to the remote, or stands at the top, the way on has the foot to itself.
    let alone = on.is_some() && leaves && (at_top || viewport.tv);
    if !at_top && !bare && !alone {
        chip(&mut scene, theme, size, button);
    }
    let last = show.items.len().saturating_sub(1);
    if let Some(on) = on
        && let Some(key) = act_name(crate::settings::acts_of(&show.items[..last]).len())
    {
        let words = &*tr(&on.words);
        let button = Button {
            key,
            words,
            spoken: words.into(),
            rect: if alone || at_top { beside } else { Rect { x: beside.right() + size * 0.8, ..beside } },
            works: on.works,
            chosen: None,
            group: None,
            focus: Focus { order: 1_000_001, group: Some("pref/bar".into()) },
            scroller: None,
            plain: (theme.accent, theme.on_accent),
        };
        chip(&mut scene, theme, size, button);
    }

    let list = Rect::new(x, y, width, (foot - size * 0.6 - y).max(chip_h));
    scene.scrollers.push(Scroller {
        id: NodeId::of(&format!("pref/list/{}", show.title)),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut laid = Laying {
        scene: &mut scene,
        theme,
        text,
        size,
        width: several.map_or(list.w, |(_, _, each, _)| each),
        marks: Vec::new(),
        card_node: 0,
        row: if several.is_some() { 2.9 } else { 3.2 },
        scroller,
        top: if rides { head } else { 0.0 },
        base: if rides { head } else { 0.0 },
        act: 0,
        bars: 0,
        order: 0,
        first: None,
        heading: String::new(),
        names: show.names,
        groups: 0,
        shape: viewport.size.1 / viewport.size.0.max(1.0),
        tv: viewport.tv,
        question: asks(show.items),
        begun: matches!(kind, Shape::Home),
    };
    // What stands across the top, over the columns.
    let lead = match kind {
        // What a page of several columns says before its first group is about all of them.
        Shape::Plain if several.is_some() && matches!(show.items.first(), Some(Item::Text(..))) => {
            show.items.iter().position(|item| matches!(item, Item::Heading(_))).unwrap_or(0)
        }
        Shape::Plain => 0,
        _ if several.is_none() && kind == Shape::Cards => 0,
        Shape::Home => show.items.iter().position(|item| matches!(item, Item::Heading(_))).unwrap_or(show.items.len()),
        Shape::Cards => show.items.iter().position(|item| matches!(item, Item::Heading(_))).unwrap_or(0),
    };
    let column_wide = laid.width;
    laid.width = several.map_or(column_wide, |(count, _, each, across)| across * (count - 1) as f32 + each);
    for (at, item) in show.items.iter().enumerate() {
        if on.is_some() && at == last {
            continue;
        }
        if at == lead {
            laid.width = column_wide;
        }
        laid.begun |= !matches!(item, Item::Text(_, Tone::Quiet | Tone::Lead) | Item::Avatar(..));
        if let Item::Header { avatar, label, value } = item {
            let buttons = match show.items.get(at + 1) {
                Some(Item::Chips(chips)) => &chips[..],
                _ => &[],
            };
            laid.header(at, avatar, label, value, buttons);
            continue;
        }
        if matches!(item, Item::Chips(_)) && at > 0 && matches!(show.items.get(at - 1), Some(Item::Header { .. })) {
            continue;
        }
        if at < lead {
            match item {
                Item::Person { avatar, label, value, .. } => laid.person(at, avatar, label, value, viewport.size.0),
                _ => laid.item(at, item),
            }
            continue;
        }
        let is_tile = |item: Option<&Item>| matches!(item, Some(Item::Tile(_)));
        if let Item::Tile(tile) = item {
            let tile = &*laid.fitted(tile);
            // Lines that follow each other stand on one card.
            if at == 0 || !is_tile(show.items.get(at - 1)) {
                let together = show.items[at..].iter().map_while(|item| match item {
                    Item::Tile(tile) => Some(laid.fitted(tile)),
                    _ => None,
                });
                let together: Vec<_> = together.collect();
                laid.card(at, &together.iter().map(|tile| &**tile).collect::<Vec<_>>());
            }
            // A long group may go on in the next column, with two lines of it at least on each side.
            let lines = |from: usize, step: isize| {
                (0..2).all(|more| is_tile(from.checked_add_signed(step * more).and_then(|at| show.items.get(at))))
            };
            if at >= 2 && lines(at - 1, -1) && lines(at, 1) {
                laid.mark(Some(at));
            }
            laid.tile(at, tile, is_tile(show.items.get(at + 1)));
            continue;
        }
        // What a switch does is said on its own line, not under it.
        if about(show.items, at).is_some() {
            continue;
        }
        if let Item::Switch { label, on, .. } = item {
            let hint = about(show.items, at + 1).map(tr);
            laid.row(at, label, "", Some(*on), hint.as_deref());
            continue;
        }
        // Buttons under a sentence don't touch it: the ring round one has room. Choices stay close to their name.
        let after_words = at > 0 && matches!(show.items.get(at - 1), Some(Item::Text(..)));
        if after_words && matches!(item, Item::Chips(chips) if !chips.iter().all(|chip| chip.radio)) {
            laid.top += size * 0.4;
        }
        laid.item(at, item);
    }
    let lead_end = laid.marks.first().map_or(laid.scene.nodes.len(), |mark| mark.node);
    // The columns start level, where the first heading is.
    if kind != Shape::Plain || lead > 0 {
        laid.base = laid.marks.first().map_or(0.0, |mark| mark.top);
    }
    let height = match several {
        Some((count, _, _, across)) => {
            let height = laid.flow(count, across);
            if kind == Shape::Cards {
                laid.behind(lead_end, count, across);
            }
            height
        }
        None => laid.top,
    };
    let (content, first) = (height + size, laid.first);
    // A little room round the list, so that the ring round what has focus is whole.
    // On a television 24 of its 1080.
    let least = if viewport.tv { (viewport.size.1 * 24.0 / 1296.0).ceil() } else { 12.0 };
    let edge = (size * 0.75).round().max(least);
    // The list's own region: a sample on the page has one of its own, made after it.
    let inside = scroller.unwrap_or_default();
    // A television's remote goes back by itself. A page with nothing to press keeps the button, to have the focus.
    if leaves && viewport.tv && first.is_some() && on.is_none() {
        let bar = scene.node(NodeId::of(BACK)).map(|node| node.rect);
        if let Some(bar) = bar {
            scene.nodes.retain(|node| node.scroller.is_some() || node.rect.y < bar.y || node.rect.bottom() > bar.bottom());
            scene.scrollers[inside].viewport.h += bar.h + size * 0.6;
        }
    }
    for node in scene.nodes.iter_mut().filter(|node| node.scroller == Some(inside)) {
        node.rect.x += edge;
        node.rect.y += edge;
    }
    // What has a region of its own in the list, such as a sample of a look, moves with it.
    for own in scene.scrollers.iter_mut().filter(|own| own.parent == Some(inside)) {
        own.viewport.x += edge;
        own.viewport.y += edge;
    }
    let content = content + edge;
    let wider = &mut scene.scrollers[inside].viewport;
    (wider.x, wider.y, wider.w, wider.h) = (wider.x - edge, wider.y - edge, wider.w + edge * 2.0, wider.h + edge);
    if asks(show.items) {
        for at in (0..show.items.len()).filter(|at| matches!(show.items[*at], Item::Text(..))) {
            let line = NodeId::of(&format!("pref/item/{at}"));
            if let Some(Paint::Text { style, .. }) = scene.nodes.iter_mut().find(|node| node.id == line).map(|node| &mut node.paint) {
                *style = style.clone().centered();
            }
        }
    }
    // A page that only has something to say doesn't leave all its room under it, and a question stands in the middle.
    let middle = stands_in_the_middle(show.items);
    let says = matches!(show.items.first(), Some(Item::Text(_, Tone::Lead))) && show.note.is_none();
    if middle || says {
        let list = scene.scrollers[inside].viewport;
        let spare = (list.h - content).max(0.0);
        let down = if middle {
            let under = if at_top || bare || viewport.tv && first.is_some() { 0.0 } else { chip_h };
            let whole = list.y - title_y + content + under;
            let (top, bottom) = (viewport.insets.top, viewport.size.1 - viewport.insets.bottom);
            (top + (bottom - top - whole) / 2.0 - title_y).clamp(0.0, spare)
        } else {
            spare * 0.35
        };
        // What rides in the list moves with the list.
        let head = |id| (!rides).then_some(id);
        let moves = [head("pref/title"), head("pref/over"), (middle && !at_top).then_some("pref/stage")];
        for id in moves.into_iter().flatten().map(NodeId::of) {
            if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == id) {
                node.rect.y += down;
            }
        }
        let list = &mut scene.scrollers[inside].viewport;
        (list.y, list.h) = (list.y + down, list.h - down);
        // The way back stands with it, not alone at the foot.
        let (end, foot) = (list.y + content, list.bottom());
        let back = scene.nodes.iter().find(|node| node.id == NodeId::of(BACK)).map(|node| node.rect);
        if let Some(back) = back.filter(|back| back.y > end) {
            for node in scene.nodes.iter_mut().filter(|node| node.scroller.is_none()) {
                if node.rect.y >= back.y && node.rect.bottom() <= back.bottom() {
                    node.rect.y -= back.y - end;
                }
            }
            scene.scrollers[inside].viewport.h -= foot - end;
        }
    }
    let list = scene.scrollers[inside].viewport;
    let most = (content - list.h).max(0.0);
    scene.scrollers[0].content = content;
    scene.scrollers[0].offset = show.scrolled.filter(|_| !show.fresh).unwrap_or(0.0).clamp(0.0, most);
    scene.default_focus = first.or((!bare).then_some(BACK)).map(NodeId::of);
    scene
}

#[derive(Clone)]
struct Mark {
    /// The first node of what may begin a column, and how far down the page it was laid.
    node: usize,
    top: f32,
    /// Set where this is in the middle of a group.
    cut: Option<Cut>,
}

#[derive(Clone)]
struct Cut {
    /// The item that goes to the next column first.
    at: usize,
    /// The node of its group's heading, how much room that takes, and the node of the card being broken.
    heading: usize,
    head: f32,
    card: usize,
}

struct Laying<'a> {
    scene: &'a mut Scene,
    theme: &'a Theme,
    text: &'a mut dyn TextMeasure,
    size: f32,
    width: f32,
    scroller: Option<usize>,
    top: f32,
    /// Where the columns begin, under what stands across them.
    base: f32,
    /// Where a column may begin.
    marks: Vec<Mark>,
    /// The node of the card that the lines being laid stand on.
    card_node: usize,
    /// How tall a line of one card is, in sizes of text.
    row: f32,
    /// How many buttons and lines the items had so far.
    act: usize,
    /// How many bars they had.
    bars: usize,
    order: u32,
    first: Option<&'static str>,
    /// The words of the last heading, which name the choices under it.
    heading: String,
    names: &'a witty_screens::scene::Theme,
    groups: usize,
    /// How tall the window is for its width.
    shape: f32,
    /// A television: long words take focus, as that is what scrolls to them.
    tv: bool,
    /// The page is one question, whose words stand in its middle.
    question: bool,
    /// Something but what the page says first has been laid.
    begun: bool,
}

impl Laying<'_> {
    /// A column may begin here: at a heading, or at the line of a group that is the item `at`.
    fn mark(&mut self, at: Option<usize>) {
        let cut = at.map(|at| {
            let head = self.marks.iter().rev().find(|mark| mark.cut.is_none());
            let (node, top) = head.map_or((0, self.top), |mark| (mark.node, mark.top));
            // The heading is said again over the lines that go on, so their cards line up with the others.
            let height = self.scene.nodes.get(node).map_or(0.0, |node| node.rect.h) + self.size * 0.4;
            Cut { at, heading: node, head: height.min(self.top - top), card: self.card_node }
        });
        self.marks.push(Mark { node: self.scene.nodes.len(), top: self.top, cut });
    }

    /// Takes what comes later to the next columns, `across` to the right of one another, so that the tallest of them is
    /// as short as it can be. Breaking a group costs a little, so groups stay whole where that is about as even.
    /// Returns how tall the page is then.
    fn flow(&mut self, columns: usize, across: f32) -> f32 {
        let (total, size, base) = (self.top, self.size, self.base);
        let marks = &self.marks;
        let extra = |mark: &Mark| mark.cut.as_ref().map_or(0.0, |cut| cut.head);
        let tall = |from: Option<&Mark>, to: Option<&Mark>| {
            to.map_or(total, |mark| mark.top) - from.map_or(base, |mark| mark.top) + from.map_or(0.0, extra)
        };
        let cost = |cuts: &[usize]| {
            let mut from = None;
            let mut most = 0.0_f32;
            for &at in cuts {
                most = most.max(tall(from, Some(&marks[at])));
                from = Some(&marks[at]);
            }
            let broken = cuts.iter().filter(|&&at| marks[at].cut.is_some()).count();
            most.max(tall(from, None)) + broken as f32 * size * 1.5
        };
        let mut best: (f32, Vec<usize>) = (total - base, Vec::new());
        for first in 1..marks.len() {
            let mut tried = vec![vec![first]];
            if columns > 2 {
                tried.extend((first + 1..marks.len()).map(|second| vec![first, second]));
            }
            for cuts in tried {
                let cost = cost(&cuts);
                if cost < best.0 {
                    best = (cost, cuts);
                }
            }
        }
        let cuts: Vec<Mark> = best.1.iter().map(|&at| marks[at].clone()).collect();
        if cuts.is_empty() {
            return total;
        }
        let mut height = tall(None, cuts.first());
        for (column, mark) in cuts.iter().enumerate() {
            let next = cuts.get(column + 1);
            height = height.max(tall(Some(mark), next));
            let end = next.map_or(self.scene.nodes.len(), |next| next.node);
            for node in &mut self.scene.nodes[mark.node..end] {
                node.rect.x += across * (column + 1) as f32;
                node.rect.y -= mark.top - base - extra(mark);
            }
        }
        // A card that was broken ends where its column does, and goes on in the next. Later ones first, so that the
        // places of the earlier ones still hold as nodes are put in.
        let mut ends: Vec<(usize, f32)> = Vec::new();
        for (column, mark) in cuts.iter().enumerate().rev() {
            let Some(cut) = mark.cut.clone() else { continue };
            let card = self.scene.nodes[cut.card].clone();
            let end = ends.iter().find(|(card, _)| *card == cut.card).map(|end| end.1);
            // How far down the card ends on the page as it was laid, before anything moved.
            let started = cuts.iter().rev().find(|before| before.node <= cut.card);
            let moved = started.map_or(0.0, |mark| mark.top - base - extra(mark));
            let bottom = end.unwrap_or(card.rect.y + moved + card.rect.h);
            ends.retain(|(card, _)| *card != cut.card);
            ends.push((cut.card, mark.top));
            let rule = NodeId::of(&format!("pref/item/{}/rule", cut.at - 1));
            if let Some(rule) = self.scene.nodes.iter_mut().find(|node| node.id == rule) {
                rule.paint = Paint::None;
            }
            let x = across * (column + 1) as f32;
            let mut heading = self.scene.nodes[cut.heading].clone();
            let again = format!("pref/again/{column}");
            (heading.rect.x, heading.rect.y) = (x, base);
            // Seen, and not heard twice.
            self.scene.push(&again, heading.rect, self.scroller, heading.paint);
            let repeated = self.scene.nodes.pop();
            let rect = Rect::new(x, base + cut.head, self.width, bottom - mark.top);
            self.scene.push(&format!("pref/card/{}", cut.at), rect, self.scroller, card.paint);
            let piece = self.scene.nodes.pop();
            for node in [piece, repeated].into_iter().flatten() {
                self.scene.nodes.insert(mark.node, node);
            }
            self.scene.nodes[cut.card].rect.h -= bottom - mark.top;
        }
        base + height
    }

    /// A card behind each column, from the node `from` on.
    fn behind(&mut self, from: usize, columns: usize, across: f32) {
        let pad = self.size * 0.7;
        // Side by side they are as tall as the tallest.
        let foot = self.scene.nodes[from..].iter().map(|node| node.rect.bottom()).fold(0.0, f32::max);
        for column in (0..columns).rev() {
            let x = across * column as f32;
            let inside = |node: &witty_scene::Node| node.rect.x >= x - 1.0 && node.rect.x < x + self.width;
            if !self.scene.nodes[from..].iter().any(inside) {
                continue;
            }
            let rect = Rect::new(x - pad, self.base - pad, self.width + pad * 2.0, foot - self.base + pad * 2.0);
            let paint = Paint::Box {
                fill: Fill::Solid(Rgba::TRANSPARENT),
                radius: self.size * 0.8,
                border: Some((1.0, self.theme.border)),
            };
            self.scene.push(&format!("pref/pane/{column}"), rect, self.scroller, paint);
            if let Some(pane) = self.scene.nodes.pop() {
                self.scene.nodes.insert(from, pane);
            }
        }
    }

    /// Who is signed in: the picture, the names, and the buttons beside them, or under them where there is no room.
    fn header(&mut self, at: usize, avatar: &crate::people::avatar::Avatar, label: &str, value: &str, buttons: &[Chip]) {
        let size = self.size;
        let (pad, side, high) = (size * 1.1, size * 3.4, size * 2.4);
        let style = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text).bold();
        let widths: Vec<f32> =
            buttons.iter().map(|chip| wide(self.text, &tr(&chip.words), &style) + size * 2.0).collect();
        let all = widths.iter().sum::<f32>() + size * 0.5 * buttons.len().saturating_sub(1) as f32;
        let beside = self.width - side - pad * 4.0 - all >= size * 10.0;
        // With very large text the buttons stand one under the other, as wide as the card.
        let stacked = !beside && all > self.width - pad * 2.0;
        let lines = if stacked { buttons.len() as f32 } else { 1.0 };
        let under = lines * high + (lines - 1.0) * size * 0.5 + pad * 0.7;
        // With no room for the names beside the picture, as with very large text on a phone, they stand under it.
        let name_style = TextStyle::new(size * 1.2, self.theme.text).bold().lines(1);
        let style_under = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary).lines(1);
        let longest = wide(self.text, label, &name_style).max(wide(self.text, value, &style_under));
        let over = !beside && longest > self.width - side - pad * 3.0;
        let lower = if over { size * 3.5 } else { 0.0 };
        let height = pad * 2.0 + side + lower + if beside { 0.0 } else { under };
        let rect = Rect::new(0.0, self.top, self.width, height);
        let paint = Paint::Box {
            fill: Fill::Solid(self.theme.card),
            radius: size * 0.8,
            border: Some((1.0, self.theme.border)),
        };
        self.scene.push("pref/person", rect, self.scroller, paint);
        let face = if over { (self.width - side) / 2.0 } else { pad };
        avatar.draw(self.scene, "pref/person/avatar", Rect::new(face, self.top + pad, side, side), self.scroller, None);
        let left = if over { pad } else { pad * 2.0 + side };
        let room = (self.width - left - pad - if beside { all + pad } else { 0.0 }).max(size * 4.0);
        let top = self.top + pad + if over { side + size * 0.25 } else { size * 0.25 };
        let name = Rect::new(left, top, room, size * 1.6);
        let (name_style, style_under) = if over {
            (name_style.centered(), style_under.centered())
        } else {
            (name_style, style_under)
        };
        let paint = Paint::Text { text: label.to_owned(), style: name_style };
        self.scene.push(&format!("pref/item/{at}/label"), name, self.scroller, paint).access =
            Some(Access::new(Role::Text, format!("{label}, {value}")));
        let under = Rect::new(left, name.bottom() + size * 0.1, room, size * 1.3);
        let paint = Paint::Text { text: value.to_owned(), style: style_under };
        self.scene.push(&format!("pref/item/{at}/value"), under, self.scroller, paint);
        let mut x = if beside { self.width - pad - all } else { pad };
        let mut y = if beside { self.top + (height - high) / 2.0 } else { self.top + pad * 1.7 + side + lower };
        self.groups += 1;
        let group = format!("pref/chips/{}/0", self.groups);
        for (chip_of, wanted) in buttons.iter().zip(widths) {
            let Some(key) = self.take() else { continue };
            let focus = self.focus(Some(group.clone()));
            let words = tr(&chip_of.words);
            let button = Button {
                key,
                words: &words,
                spoken: tr(&chip_of.spoken).into(),
                rect: Rect::new(x, y, if stacked { self.width - pad * 2.0 } else { wanted }, high),
                works: chip_of.works,
                chosen: None,
                group: None,
                focus,
                scroller: self.scroller,
                plain: (self.theme.background, self.theme.text),
            };
            chip(self.scene, self.theme, size, button);
            if stacked {
                y += high + size * 0.5;
            } else {
                x += wanted + size * 0.5;
            }
        }
        self.top += height + size * 0.8;
    }

    /// The person, in a card across the top: the picture, and beside it the name and what a press on it does.
    fn person(&mut self, at: usize, avatar: &crate::people::avatar::Avatar, label: &str, value: &str, window: f32) {
        let size = self.size;
        let Some(key) = self.take() else { return };
        // The picture doesn't grow with very large text past what leaves the words their room.
        let side = (size * if window < 600.0 { 4.0 } else { 4.5 }).min(self.width * 0.22);
        let pad = size * 0.9;
        let height = side + pad * 2.0;
        let rect = Rect::new(0.0, self.top, self.width, height);
        let focus = self.focus(None);
        let paint = Paint::Box {
            fill: Fill::Solid(self.theme.card),
            radius: size * 0.8,
            border: Some((1.0, self.theme.border)),
        };
        let card = self.scene.nodes.len();
        let node = self.scene.push(key, rect, self.scroller, paint);
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Button, format!("{label}, {}", tr(value))));
        let picture = Rect::new(pad, self.top + pad, side, side);
        avatar.draw(self.scene, &format!("{key}/avatar"), picture, self.scroller, None);
        let (left, line) = (picture.right() + pad, size * 1.4);
        let room = self.width - left - pad;
        let style = TextStyle::new(size * 1.2, self.theme.text).bold().lines(2);
        // A long name, or large text, takes a second line: the card grows with it rather than cut it.
        let tall = self.text.measure(label, &style, room).height.max(line);
        let height = height.max(tall + line + size * 0.2 + pad * 2.0);
        let top = self.top + (height - tall - line - size * 0.2) / 2.0;
        let words = Paint::Text { text: label.to_owned(), style };
        let name = Rect::new(left, top, room, tall + size * 0.2);
        if let Some(node) = self.scene.nodes.get_mut(card) {
            node.rect.h = height;
        }
        self.scene.push(&format!("pref/item/{at}/label"), name, self.scroller, words);
        let style = TextStyle::new(lesser(self.tv, size, 0.95), self.theme.text_secondary).lines(1);
        let words = Paint::Text { text: format!("{}  ›", tr(value)), style };
        let under = Rect::new(left, name.bottom(), room, line);
        self.scene.push(&format!("pref/item/{at}/value"), under, self.scroller, words);
        self.top += height + size * 0.8;
    }

    fn focus(&mut self, group: Option<String>) -> Focus {
        self.order += 1;
        Focus { order: 1_000 + self.order, group }
    }

    /// The next button or line's name.
    fn take(&mut self) -> Option<&'static str> {
        let name = act_name(self.act);
        self.act += 1;
        if self.first.is_none() {
            self.first = name;
        }
        name
    }

    fn words(&mut self, key: &str, words: &str, style: TextStyle, role: Role, level: u8) -> f32 {
        // A centred sentence keeps to about 60 letters a line, however wide the page is.
        let most = if crate::host::in_headset() { 26.0 } else { 30.0 };
        let width = if style.align == witty_scene::Align::Center { self.width.min(self.size * most) } else { self.width };
        let height = self.text.measure(words, &style, width).height;
        let rect = Rect::new((self.width - width) / 2.0, self.top, width, height);
        let node = self.scene.push(key, rect, self.scroller, Paint::Text { text: words.to_owned(), style });
        let mut access = Access::new(role, words);
        access.level = level;
        node.access = Some(access);
        if self.tv && role == Role::Text {
            let focus = self.focus(None);
            if let Some(node) = self.scene.nodes.last_mut() {
                node.focus = Some(focus);
            }
        }
        height
    }

    fn item(&mut self, at: usize, item: &Item) {
        let size = self.size;
        match item {
            Item::Heading(words) => {
                let words = &capital(&tr(words));
                self.heading.clone_from(words);
                if at > 0 {
                    self.top += size * 0.9;
                }
                self.mark(None);
                let style = TextStyle::new(lesser(self.tv, size, 0.75), self.theme.text_secondary).bold().lines(2);
                // Small capitals at the start of the column, but over a question, which stands in its middle.
                let (shown, style) = match self.question {
                    true => (words.clone(), TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary).bold().centered().lines(2)),
                    false => (words.to_uppercase(), style),
                };
                let key = format!("pref/item/{at}");
                self.top += self.words(&key, &shown, style, Role::Heading, 2) + size * 0.4;
                // A screen reader has the words as they are.
                let id = NodeId::of(&key);
                if let Some(access) = self.scene.nodes.iter_mut().find(|node| node.id == id).and_then(|node| node.access.as_mut()) {
                    access.label.clone_from(words);
                }
            }
            Item::Text(words, tone) => {
                let words = &tr(words);
                let ink = match tone {
                    Tone::Plain | Tone::Lead => self.theme.text,
                    Tone::Quiet => self.theme.text_secondary,
                    Tone::Bad => self.theme.danger,
                    Tone::Good => self.theme.accent,
                };
                let style = TextStyle::new(lesser(self.tv, size, 0.95), ink).lines(60);
                // What a page says first stands in the middle, under its title. Further down everything starts at the
                // left edge, the headings and the lines beside it too, and so do quiet words.
                let middle = *tone == Tone::Lead || *tone == Tone::Quiet && (self.question || !self.begun);
                let style = if middle { style.centered() } else { style };
                let role = Role::Text;
                self.top += self.words(&format!("pref/item/{at}"), words, style, role, 0) + if *tone == Tone::Lead { size * 1.2 } else { size * 0.5 };
            }
            Item::Row { label, value, press: _ } => self.row(at, label, value, None, None),
            Item::Person { avatar, label, value, press: _ } => {
                let (top, key) = (self.top, act_name(self.act));
                self.row(at, label, value, None, None);
                if let Some(key) = key {
                    let side = size * 2.0;
                    let rect = Rect::new(size * 0.6, top + size * 0.5, side, side);
                    avatar.draw(self.scene, &format!("{key}/avatar"), rect, self.scroller, None);
                    // The words make room for the picture.
                    let label = NodeId::of(&format!("pref/item/{at}/label"));
                    if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == label) {
                        node.rect.x = size * 3.2;
                    }
                }
            }
            // Drawn by the page, which knows its neighbours.
            Item::Tile(_) | Item::Header { .. } => {}
            Item::Avatar(avatar, whose) => {
                let side = size * 6.0;
                let rect = Rect::new((self.width - side) / 2.0, self.top, side, side);
                let key = format!("pref/item/{at}");
                avatar.draw(self.scene, &key, rect, self.scroller, None);
                if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(&key)) {
                    node.access = Some(Access::new(Role::Image, whose.clone()));
                }
                self.top += side + size * 0.8;
            }
            Item::Switch { label, on, .. } => self.row(at, label, "", Some(*on), None),
            Item::Chips(chips) => self.chips(at, chips),
            Item::Map(slots) => self.map(at, slots),
            Item::Choice { label, chips } => self.choice(at, label, chips),
            Item::Picture(url) => {
                let side = size * 9.0;
                let rect = Rect::new(0.0, self.top, side, side);
                let paint = Paint::Image {
                    url: url.clone(),
                    fill: false,
                    radius: size * 0.4,
                    placeholder: self.theme.background,
                };
                self.scene.push(&format!("pref/item/{at}"), rect, self.scroller, paint);
                self.top += side + size * 0.6;
            }
            Item::Pad => {
                let rect = Rect::new(0.0, self.top, self.width, size * 12.0);
                let paint = Paint::Box {
                    fill: Fill::Solid(self.theme.card),
                    radius: size,
                    border: Some((1.0, self.theme.border)),
                };
                // No stop for the keys, and nothing for a screen reader: the buttons under it say what they are.
                let pad = self.scene.push(PAD, rect, self.scroller, paint);
                pad.action = Some(Action::App(PAD));
                pad.access = Some(Access::hidden());
                let style = TextStyle { align: witty_scene::Align::Center, ..TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary) };
                let words = Paint::Text { text: "Swipe to move, tap for OK".into(), style };
                let middle = Rect::new(0.0, self.top + size * 5.3, self.width, size * 1.4);
                self.scene.push("pref/pad/words", middle, self.scroller, words);
                self.top += size * 12.8;
            }
            Item::Slider { label, value, range, .. } => self.slider(at, label, value, *range),
            Item::Letters(letters) => self.letters(at, letters),
            Item::Field { field, label, value } => self.field(at, *field, label, value),
            Item::Code(words, spoken) => {
                let side = self.width.min(size * 15.0);
                let rect = Rect::new((self.width - side) / 2.0, self.top, side, side);
                let node = self.scene.push(
                    &format!("pref/item/{at}"),
                    rect,
                    self.scroller,
                    Paint::Code { text: words.clone() },
                );
                node.access = Some(Access::new(Role::Image, tr(spoken)));
                self.top += side + size * 0.6;
            }
            Item::Compare { picture, digits } => self.compare(at, picture, digits),
            Item::Big { outline, words } => self.big(at, outline, words),
            Item::Digits(digits) => {
                self.digits(at, digits, None);
            }
            Item::Mono(lines) => {
                for (number, line) in lines.iter().enumerate() {
                    let style = TextStyle::new(size * 1.15, self.theme.text).bold().lines(3);
                    self.top +=
                        self.words(&format!("pref/item/{at}/{number}"), line, style, Role::Text, 0) + size * 0.3;
                }
                self.top += size * 0.3;
            }
            Item::Progress(percent, what) => {
                let bar = Rect::new(0.0, self.top, self.width, size * 0.5);
                let paint = |fill| Paint::Box { fill: Fill::Solid(fill), radius: size * 0.25, border: None };
                let node = self.scene.push(&format!("pref/item/{at}"), bar, self.scroller, paint(self.theme.border));
                let mut access = Access::new(Role::Progress, what.clone());
                access.value = percent.map(|percent| format!("{percent}%"));
                access.range = percent.map(|now| witty_scene::Range { now: now.into(), min: 0.0, max: 100.0, step: None });
                node.access = Some(access);
                if let Some(percent) = percent {
                    let done = Rect { w: self.width * (*percent).clamp(0, 100) as f32 / 100.0, ..bar };
                    self.scene.push(&format!("pref/item/{at}/done"), done, self.scroller, paint(self.theme.accent));
                }
                self.top += size * 1.1;
            }
            Item::Name(server, logo) => self.name(at, server, logo),
            Item::Cards(cards) => self.cards(at, cards),
            Item::Sample(small, label) => {
                // As wide as the page, unless that makes it taller than what can be seen at once.
                let tall = small.size.1 / small.size.0.max(1.0);
                let width = self.width.min(self.size * 22.0 / tall.max(0.01));
                let at_ = Rect::new((self.width - width) / 2.0, self.top, width, width * tall);
                self.scene.embed(&format!("pref/item/{at}"), small, at_, self.scroller, label);
                self.top += at_.h + self.size * 0.8;
            }
        }
    }

    /// The picture, its word and the digits, one under the other. A television's are seen from across a room.
    fn compare(&mut self, at: usize, picture: &str, digits: &str) {
        let size = self.size;
        let side = if self.tv { self.scene.size.1 * 0.26 } else { size * 10.0 };
        let rect = Rect::new((self.width - side) / 2.0, self.top, side, side);
        if let Some(name) = crate::away::pictures::icon(picture) {
            let paint = Paint::Icon { name, color: self.theme.text };
            self.scene.push(&format!("pref/item/{at}/picture"), rect, self.scroller, paint);
        }
        self.top += side + size * 0.3;
        let word = tr(picture);
        let style = TextStyle::new(size * if self.tv { 1.6 } else { 1.3 }, self.theme.text).bold().centered().lines(1);
        let height = self.text.measure(&word, &style, self.width).height;
        let rect = Rect::new(0.0, self.top, self.width, height);
        let paint = Paint::Text { text: word.to_string(), style };
        self.scene.push(&format!("pref/item/{at}/word"), rect, self.scroller, paint);
        self.top += height + size * 0.1;
        self.digits(at, digits, Some(&word));
    }

    fn big(&mut self, at: usize, outline: &str, words: &str) {
        let size = self.size;
        let side = if self.tv { self.scene.size.1 * 0.26 } else { size * 8.0 };
        let rect = Rect::new((self.width - side) / 2.0, self.top, side, side);
        let paint = Paint::Icon { name: format!("outline:{outline}"), color: self.theme.accent };
        self.scene.push(&format!("pref/item/{at}/picture"), rect, self.scroller, paint);
        self.top += side + size * 0.5;
        let style = TextStyle::new(size * if self.tv { 2.4 } else { 2.0 }, self.theme.text).bold().centered().lines(2);
        let height = self.text.measure(words, &style, self.width).height;
        let rect = Rect::new(0.0, self.top, self.width, height);
        let node = self.scene.push(&format!("pref/item/{at}"), rect, self.scroller, Paint::Text { text: words.to_owned(), style });
        node.access = Some(Access::new(Role::Text, words));
        self.top += height + size * 0.6;
    }

    /// Digits as large as they fit, heard one by one, after the word of a picture where there is one.
    fn digits(&mut self, at: usize, digits: &str, word: Option<&str>) {
        let size = self.size;
        let mut style = TextStyle::new(size * if self.tv { 3.6 } else { 3.0 }, self.theme.text).bold().centered().lines(1);
        let wanted = self.text.measure(digits, &style, 10_000.0).width;
        if wanted > self.width {
            style.size *= self.width / wanted * 0.98;
        }
        let height = self.text.measure(digits, &style, self.width).height;
        let rect = Rect::new(0.0, self.top, self.width, height);
        let one_by_one: Vec<String> = digits.chars().filter(|c| c.is_alphanumeric()).map(String::from).collect();
        let spoken = word.into_iter().map(str::to_owned).chain([one_by_one.join(" ")]).collect::<Vec<_>>().join(", ");
        let key = format!("pref/item/{at}");
        let node = self.scene.push(&key, rect, self.scroller, Paint::Text { text: digits.to_owned(), style });
        node.access = Some(Access::new(Role::Text, spoken));
        self.top += height + size * 0.5;
    }

    /// A line as it fits: what it holds goes under its name where it doesn't fit beside it.
    fn fitted<'t>(&mut self, tile: &'t Tile) -> Cow<'t, Tile> {
        if tile.value.is_empty() || !tile.detail.is_empty() {
            return Cow::Borrowed(tile);
        }
        let size = self.size;
        let name = TextStyle::new(size, self.theme.text).bold();
        let held = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary);
        // The square, the arrow and the room round them.
        let taken = size * 6.5 + if tile.here { size * 6.0 } else { 0.0 };
        let wanted = self.text.measure(&tr(&tile.label), &name, 10_000.0).width
            + self.text.measure(&tile.value, &held, 10_000.0).width;
        if wanted + taken <= self.width {
            return Cow::Borrowed(tile);
        }
        let mut under = tile.clone();
        under.detail = std::mem::take(&mut under.value);
        Cow::Owned(under)
    }

    fn tile_height(&mut self, tile: &Tile) -> f32 {
        let line = if self.wraps(tile) { 1.35 } else { 0.0 };
        self.size * (line + if tile.detail.is_empty() { self.row } else { 4.2 })
    }

    /// Whether a line's name takes two lines: it is wrapped, not cut.
    fn wraps(&mut self, tile: &Tile) -> bool {
        let name = TextStyle::new(self.size, self.theme.text).bold();
        // The square, the arrow and the room round them, and "This device" where the line says it.
        let badge = if tile.here { self.badge_width() + self.size * 0.8 } else { 0.0 };
        self.text.measure(&tr(&tile.label), &name, 10_000.0).width > self.width - self.size * 5.3 - badge
    }

    fn badge_width(&mut self) -> f32 {
        let style = TextStyle::new(lesser(self.tv, self.size, 0.75), self.theme.on_accent).bold().lines(1);
        self.text.measure(&tr("This device"), &style, 10_000.0).width + self.size * 0.9
    }

    /// The card under lines that belong together.
    fn card(&mut self, at: usize, tiles: &[&Tile]) {
        let mut height = 0.0;
        for tile in tiles {
            height += self.tile_height(tile);
        }
        let paint = Paint::Box {
            fill: Fill::Solid(self.theme.card),
            radius: self.size * 0.8,
            border: Some((1.0, self.theme.border)),
        };
        self.card_node = self.scene.nodes.len();
        self.scene.push(&format!("pref/card/{at}"), Rect::new(0.0, self.top, self.width, height), self.scroller, paint);
    }

    fn tile(&mut self, at: usize, tile: &Tile, more: bool) {
        let (size, height) = (self.size, self.tile_height(tile));
        let label = tr(&tile.label);
        let rect = Rect::new(0.0, self.top, self.width, height);
        let key = if tile.press.is_some() { self.take() } else { None };
        let mut spoken = label.clone();
        for more in [&tile.detail, &tile.value] {
            if !more.is_empty() {
                spoken = format!("{spoken}, {more}");
            }
        }
        if tile.here {
            spoken = format!("{spoken}, {}", tr("This device"));
        }
        let name = format!("pref/item/{at}");
        let clear = Paint::Box { fill: Fill::Solid(Rgba::TRANSPARENT), radius: size * 0.8, border: None };
        let focus = key.map(|_| self.focus(None));
        let node = self.scene.push(key.unwrap_or(&name), rect, self.scroller, clear);
        node.focus = focus;
        node.action = key.map(Action::App);
        node.access = Some(Access::new(if key.is_some() { Role::Button } else { Role::Text }, spoken));

        let (pad, side) = (size * 0.8, size * 1.8);
        let square = Rect::new(pad, self.top + (height - side) / 2.0, side, side);
        let tint = colour_of(&tile.tint).unwrap_or(if tile.danger { self.theme.danger } else { self.theme.accent });
        let ground = blend(self.theme.card, tint, 0.22);
        let paint = Paint::Box { fill: Fill::Solid(ground), radius: size * 0.45, border: None };
        self.scene.push(&format!("{name}/tint"), square, self.scroller, paint);
        let inner = Rect::new(square.x + side * 0.2, square.y + side * 0.2, side * 0.6, side * 0.6);
        let paint = Paint::Icon { name: tile.icon.clone(), color: blend(self.theme.text, tint, 0.65) };
        self.scene.push(&format!("{name}/icon"), inner, self.scroller, paint);

        let left = square.right() + pad;
        let ink = if tile.danger { self.theme.danger } else { self.theme.text };
        let lines = if self.wraps(tile) { 2_u8 } else { 1 };
        let style = TextStyle::new(size, ink).bold().lines(lines.into());
        let end = self.width - pad - if key.is_some() { size * 1.1 } else { 0.0 };
        // The badge has its own room at the end: the name stops short of it.
        let badge = if tile.here { self.badge_width() + size * 0.4 } else { 0.0 };
        let room = (end - left - badge).max(size * 4.0);
        // Its own name comes first: what it holds gets what is left.
        let label_w = self.text.measure(&label, &style, 10_000.0).width.min(room);
        let line = size * 1.35 * f32::from(lines);
        let top = self.top + if tile.detail.is_empty() { (height - line) / 2.0 } else { size * 0.75 };
        let paint = Paint::Text { text: label, style };
        self.scene.push(&format!("{name}/label"), Rect::new(left, top, label_w + 2.0, line), self.scroller, paint);
        if !tile.detail.is_empty() {
            let style = TextStyle::new(lesser(self.tv, size, 0.85), self.theme.text_secondary).lines(1);
            let paint = Paint::Text { text: tile.detail.clone(), style };
            let under = Rect::new(left, top + line + size * 0.1, room, size * 1.2);
            self.scene.push(&format!("{name}/detail"), under, self.scroller, paint);
        }
        let mut right = end;
        if tile.here {
            let words = tr("This device");
            let style = TextStyle::new(lesser(self.tv, size, 0.75), self.theme.on_accent).bold().lines(1).centered();
            let wide = self.badge_width();
            let badge = Rect::new(right - wide, self.top + (height - size * 1.3) / 2.0, wide, size * 1.3);
            let paint = Paint::Box { fill: Fill::Solid(self.theme.accent), radius: size * 0.65, border: None };
            self.scene.push(&format!("{name}/here"), badge, self.scroller, paint);
            let words_at = Rect { y: badge.y + size * 0.16, h: size, ..badge };
            let paint = Paint::Text { text: words, style };
            self.scene.push(&format!("{name}/here/words"), words_at, self.scroller, paint);
            right = badge.x - size * 0.4;
        }
        let free = right - left - label_w - pad;
        if !tile.value.is_empty() && free > size * 2.0 {
            let style = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary).lines(1);
            let style = TextStyle { align: witty_scene::Align::Right, ..style };
            let value = Rect::new(right - free, self.top + (height - size * 1.2) / 2.0, free, size * 1.3);
            let paint = Paint::Text { text: tile.value.clone(), style };
            self.scene.push(&format!("{name}/value"), value, self.scroller, paint);
        }
        if key.is_some() {
            let arrow = Rect::new(self.width - pad - size * 0.9, self.top + (height - size * 0.9) / 2.0, size * 0.9, size * 0.9);
            let color = self.theme.text_secondary;
            let paint = Paint::Icon { name: "outline:M8.5 4L7 5.5L13.5 12L7 18.5L8.5 20l8-8z".into(), color };
            self.scene.push(&format!("{name}/more"), arrow, self.scroller, paint);
        }
        if more {
            let rule = Rect::new(left, self.top + height - 1.0, self.width - left, 1.0);
            let paint = Paint::Box { fill: Fill::Solid(self.theme.border), radius: 0.0, border: None };
            self.scene.push(&format!("{name}/rule"), rule, self.scroller, paint);
        }
        self.top += height + if more { 0.0 } else { size * 0.6 };
    }

    /// The mark of a switch: a track with a knob at its end when it is on, which tells it apart without a colour.
    fn knob(&mut self, key: &str, on: bool, right: f32, middle: f32) {
        let (wide, tall) = (self.size * 2.4, self.size * 1.35);
        let track = Rect::new(right - wide, middle - tall / 2.0, wide, tall);
        let (fill, line, dot) = if on {
            (self.theme.accent, self.theme.accent, self.theme.on_accent)
        } else {
            (self.theme.background, self.theme.text_secondary, self.theme.text_secondary)
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: tall / 2.0, border: Some((1.5, line)) };
        self.scene.push(&format!("{key}/track"), track, self.scroller, paint);
        let side = tall * if on { 0.66 } else { 0.5 };
        let end = (tall - side) / 2.0;
        let x = if on { track.right() - end - side } else { track.x + end };
        let place = Rect::new(x, middle - side / 2.0, side, side);
        let paint = Paint::Box { fill: Fill::Solid(dot), radius: side / 2.0, border: None };
        self.scene.push(&format!("{key}/knob"), place, self.scroller, paint);
    }

    /// A line to press: what it is, what it holds or the mark of a switch, and what it is about under it.
    fn row(&mut self, at: usize, label: &str, value: &str, state: Option<bool>, about: Option<&str>) {
        let label = &*tr(label);
        let size = self.size;
        let Some(key) = self.take() else { return };
        let pad = size * 0.9;
        let more = if value.is_empty() { "›".to_owned() } else { format!("{value}  ›") };
        let small = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary);
        // What it holds takes the room it needs, up to under half; the words wrap in what is left.
        let wanted = self.text.measure(&more, &small, 10_000.0).width;
        // Where that is more than half, it goes under the words instead, and only the arrow stays beside them.
        let under = match about {
            Some(about) => Some((about.to_owned(), small.clone().lines(6))),
            None => (wanted > self.width * 0.45).then(|| (value.to_owned(), small.clone().lines(3))),
        };
        let more = if under.is_some() { "›".to_owned() } else { more };
        let value_w = match state {
            Some(_) => size * 2.4,
            None => self.text.measure(&more, &small, 10_000.0).width + 4.0,
        };
        let style = TextStyle::new(size, self.theme.text).bold().lines(3);
        let label_room = (self.width - pad * 3.0 - value_w).max(size * 4.0);
        let measured = self.text.measure(label, &style, label_room);
        let label_h = measured.height.max(size * 1.3);
        let under_h = under.as_ref().map_or(0.0, |(words, style)| self.text.measure(words, style, label_room).height);
        let height = (label_h + under_h + size * 1.4).max(size * 3.0);
        let rect = Rect::new(0.0, self.top, self.width, height);
        let focus = self.focus(None);
        let paint = Paint::Box {
            fill: Fill::Solid(self.theme.card),
            radius: size * 0.8,
            border: Some((1.0, self.theme.border)),
        };
        let node = self.scene.push(key, rect, self.scroller, paint);
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(match state {
            Some(on) => {
                let said = about.map_or_else(|| label.to_owned(), |about| format!("{label}. {about}"));
                Access::new(Role::Switch, said).checked(on)
            }
            None => {
                Access::new(Role::Button, if value.is_empty() { label.to_owned() } else { format!("{label}, {value}") })
            }
        });
        let mid = (height - size * 1.3) / 2.0;
        let inner = Rect::new(pad, self.top + (height - label_h - under_h) / 2.0, label_room, label_h);
        self.scene.push(
            &format!("pref/item/{at}/label"),
            inner,
            self.scroller,
            Paint::Text { text: label.into(), style },
        );
        let quiet = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text_secondary).lines(1);
        if let Some((words, style)) = under {
            let place = Rect::new(pad, inner.bottom(), label_room, under_h);
            let paint = Paint::Text { text: words, style };
            self.scene.push(&format!("pref/item/{at}/under"), place, self.scroller, paint);
        }
        if let Some(on) = state {
            self.knob(key, on, self.width - pad, self.top + height / 2.0);
            self.top += height + size * 0.5;
            return;
        }
        let room = value_w;
        let right = Rect::new(self.width - pad - room, self.top + mid, room, size * 1.3);
        let quiet = TextStyle { align: witty_scene::Align::Right, ..quiet };
        self.scene.push(
            &format!("pref/item/{at}/value"),
            right,
            self.scroller,
            Paint::Text { text: more, style: quiet },
        );
        self.top += height + size * 0.5;
    }

    /// A bar with what it says above it, a knob, and a hundred places to press.
    fn slider(&mut self, at: usize, label: &str, value: &str, range: Range) {
        let size = self.size;
        let style = TextStyle::new(lesser(self.tv, size, 0.95), self.theme.text).bold().lines(1);
        let rect = Rect::new(0.0, self.top, self.width, size * 1.3);
        let words = Paint::Text { text: format!("{label} · {value}"), style };
        self.scene.push(&format!("pref/item/{at}"), rect, self.scroller, words);
        self.top += size * 1.5;
        let Some(key) = self.take() else { return };
        let (tall, knob, thick) = (size * 2.4, size * 1.1, size * 0.35);
        let along = ((range.now - range.min) / (range.max - range.min).max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
        let track = Rect::new(knob / 2.0, self.top + (tall - thick) / 2.0, self.width - knob, thick);
        let line = |color| Paint::Box { fill: Fill::Solid(color), radius: thick / 2.0, border: None };
        self.scene.push(&format!("{key}/track"), track, self.scroller, line(self.theme.border));
        let done = Rect { w: track.w * along, ..track };
        self.scene.push(&format!("{key}/done"), done, self.scroller, line(self.theme.accent));
        let there = Rect::new(track.x + track.w * along - knob / 2.0, self.top + (tall - knob) / 2.0, knob, knob);
        let round = Paint::Box { fill: Fill::Solid(self.theme.text), radius: knob / 2.0, border: None };
        self.scene.push(&format!("{key}/knob"), there, self.scroller, round);
        // A stop of its own, so that left and right move it and not the highlight.
        let focus = self.focus(None);
        let hit = Rect::new(0.0, self.top, self.width, tall);
        let node = self.scene.push(key, hit, self.scroller, Paint::None);
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Slider, label).value(value).range(range));
        let part = track.w / PLACES as f32;
        for (place, name) in slide_names().iter().skip(self.bars * PLACES).take(PLACES).enumerate() {
            let rect = Rect::new(track.x + part * place as f32, self.top, part, tall);
            // For a pointer only: a screen reader has the slider whole.
            let node = self.scene.push(name, rect, self.scroller, Paint::None);
            node.action = Some(Action::App(name));
            node.access = Some(Access::hidden());
        }
        self.bars += 1;
        self.top += tall + size * 0.4;
    }

    /// A setting's name with its choices: on one line where they fit, and otherwise under it.
    fn choice(&mut self, at: usize, label: &str, chips: &[Chip]) {
        let size = self.size;
        let label = tr(label);
        let (height, gap) = (size * 2.6, size * 0.5);
        let style = TextStyle::new(lesser(self.tv, size, 0.95), self.theme.text).bold().lines(1);
        let small = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text).bold();
        let name = wide(self.text, &label, &style);
        let all: f32 = chips.iter().map(|chip| self.inline_wide(chip, &small)).sum::<f32>()
            + gap * chips.len().saturating_sub(1) as f32;
        let beside = name + size * 0.75 + all <= self.width;
        let place = Rect::new(0.0, self.top + if beside { (height - size * 1.3) / 2.0 } else { 0.0 }, name + 2.0, size * 1.3);
        let paint = Paint::Text { text: label.to_string(), style };
        let node = self.scene.push(&format!("pref/item/{at}/label"), place, self.scroller, paint);
        node.access = Some(Access::new(Role::Text, &*label));
        let under = std::mem::replace(&mut self.heading, label.to_string());
        if beside {
            self.chips_in(at, chips, Some((self.width - all, all)));
        } else {
            self.top += size * 1.6;
            // One line under the name, across the column, where that holds them.
            self.chips_in(at, chips, (all <= self.width).then_some((0.0, self.width)));
        }
        self.heading = under;
    }

    /// How wide a choice is in a line of them: the chosen one has room for its tick.
    fn inline_wide(&mut self, chip: &Chip, style: &TextStyle) -> f32 {
        let pad = if chip.chosen { 2.9 } else { 1.6 };
        (wide(self.text, &tr(&chip.words), style) + self.size * pad).max(self.size * 3.0)
    }

    /// The window drawn small: what is at the top across it, what is at the sides and in the middle beside each other,
    /// what is at the foot, and under them what stands inside another part. Narrow, they stand one under another.
    fn map(&mut self, at: usize, slots: &[Slot]) {
        const ROWS: [&[&str]; 4] = [&["top"], &["start", "center", "end", "side"], &["bottom"], &["nav", "dock", "floating"]];
        let size = self.size;
        let (gap, pad) = (size * 0.5, size * 0.4);
        for (row, places) in ROWS.iter().enumerate() {
            let here: Vec<&Slot> = slots.iter().filter(|slot| places.contains(&slot.at.as_str())).collect();
            if here.is_empty() {
                continue;
            }
            let narrow = (self.width - gap * (here.len() - 1) as f32) / (here.len() as f32) < size * 9.0;
            let each = if narrow { self.width } else { (self.width - gap * (here.len() - 1) as f32) / here.len() as f32 };
            let row_top = self.top;
            let (mut top, mut left, mut foot) = (row_top, 0.0, row_top);
            let mut boxes = Vec::new();
            for slot in here {
                let first = self.scene.nodes.len();
                let style = TextStyle::new(lesser(self.tv, size, 0.8), self.theme.text_secondary).bold().centered().lines(1);
                let words = tr(&slot.words);
                let head = Rect::new(left + pad, top + pad, each - pad * 2.0, size * 1.2);
                let paint = Paint::Text { text: words.to_string(), style };
                let node = self.scene.push(&format!("pref/map/{}", slot.at), head, self.scroller, paint);
                node.access = Some(Access::new(Role::Heading, words.to_string()));
                self.top = top + pad + size * 1.5;
                for chip in &slot.chips {
                    self.chips_in(at, std::slice::from_ref(chip), Some((left + pad, each - pad * 2.0)));
                }
                // A place with nothing in it is still a place.
                let end = self.top.max(top + size * 3.2);
                boxes.push((first, Rect::new(left, top, each, end - top), slot.at.clone()));
                foot = foot.max(end);
                if narrow {
                    top = end + gap;
                } else {
                    left += each + gap;
                }
            }
            // From the last, so that the places found before stay where they are.
            for (first, mut rect, name) in boxes.into_iter().rev() {
                // Beside each other they are as tall as the tallest.
                if !narrow {
                    rect.h = foot - rect.y;
                }
                let paint = Paint::Box {
                    fill: Fill::Solid(self.theme.background),
                    radius: size * 0.6,
                    border: Some((1.0, self.theme.border)),
                };
                self.scene.push(&format!("pref/map/{row}/{name}/box"), rect, self.scroller, paint);
                // Under what stands in it.
                if let Some(drawn) = self.scene.nodes.pop() {
                    self.scene.nodes.insert(first, drawn);
                }
            }
            self.top = foot + gap;
        }
        self.top += size * 0.4;
    }

    fn chips(&mut self, at: usize, chips: &[Chip]) {
        self.chips_in(at, chips, None);
    }

    /// Choices across the column, or on one line from `beside`'s left edge in that much room.
    fn chips_in(&mut self, at: usize, chips: &[Chip], beside: Option<(f32, f32)>) {
        let size = self.size;
        let (start, room) = beside.unwrap_or((0.0, self.width));
        let (height, gap) = (size * 2.6, size * 0.5);
        let style = TextStyle::new(lesser(self.tv, size, 0.9), self.theme.text).bold();
        let mut left = 0.0;
        let mut line = 0;
        // Each line of them stands in the middle of the column.
        let mut first_node = None;
        self.groups += 1;
        let mut group = format!("pref/chips/{}/{line}", self.groups);
        // Choices of which one is chosen are told as a group, named by the heading above them.
        let choosing = !chips.is_empty() && chips.iter().all(|chip| chip.radio);
        let choices_of = choosing.then(|| {
            let rect = Rect::new(start, self.top, room, height);
            choices(self.scene, &format!("pref/choices/{at}"), rect, self.scroller, self.heading.clone())
        });
        // Choices in words are all as wide as the widest of them, so that several lines stand in columns.
        let plain_words = |chip: &Chip| chip.swatches.is_empty() && chip.shape.is_none();
        let even = (beside.is_none() && choosing && chips.len() > 1 && chips.iter().all(plain_words)).then(|| {
            let widest = chips.iter().map(|chip| wide(self.text, &tr(&chip.words), &style)).fold(0.0, f32::max);
            // Across a room the chosen one's tick needs room of its own.
            let pad = if self.tv { 2.8 } else { 1.9 };
            let least = (widest + size * pad).max(size * 3.0).min(self.width);
            let fit = (((self.width + gap) / (least + gap)).floor() as usize).clamp(1, chips.len());
            // As even as the lines can be: six of which five fit are three and three.
            let per = chips.len().div_ceil(chips.len().div_ceil(fit));
            (((self.width - gap * (per - 1) as f32) / per as f32).max(least), per)
        });
        // What a line leaves over is shared out among its choices.
        let spare = beside.map_or(0.0, |_| {
            let taken: f32 = chips.iter().map(|chip| self.inline_wide(chip, &style)).sum();
            ((room - taken - gap * chips.len().saturating_sub(1) as f32) / chips.len().max(1) as f32).max(0.0)
        });
        for (nth, chip_of) in chips.iter().enumerate() {
            let words = tr(&chip_of.words);
            let swatch = if !chip_of.swatches.is_empty() || chip_of.shape.is_some() {
                size * (1.76 + 0.7 * chip_of.swatches.len().saturating_sub(1) as f32)
            } else {
                0.0
            };
            let wanted = match beside {
                Some(_) => self.inline_wide(chip_of, &style) + spare,
                None => {
                    // A choice keeps room for the tick it shows when chosen.
                    let tick = if self.tv && choosing && plain_words(chip_of) { size * 1.2 } else { 0.0 };
                    (wide(self.text, &words, &style) + size * 1.6 + swatch + tick).max(size * 3.0).min(room)
                }
            };
            let ends = even.map_or(left + wanted > self.width, |(_, per)| nth % per == 0);
            let wanted = even.map_or(wanted, |(all, _)| all);
            if beside.is_none() && left > 0.0 && ends {
                self.centre(first_node.take(), left - gap);
                left = 0.0;
                line += 1;
                self.top += height + gap;
                self.groups += 1;
                group = format!("pref/chips/{}/{line}", self.groups);
            }
            let Some(key) = self.take() else { return };
            let focus = self.focus(Some(group.clone()));
            let rect = Rect::new(start + left, self.top, wanted, height);
            let plain = match (chip_of.main && chip_of.works, chip_of.danger) {
                (true, _) => (self.theme.accent, self.theme.on_accent),
                (false, true) => (self.theme.card, self.theme.danger),
                (false, false) => (self.theme.card, self.theme.text),
            };
            let button = Button {
                key,
                words: &words,
                spoken: tr(&chip_of.spoken),
                rect,
                works: chip_of.works,
                chosen: chip_of.radio.then_some(chip_of.chosen),
                group: choices_of,
                focus,
                scroller: self.scroller,
                plain,
            };
            first_node.get_or_insert(self.scene.nodes.len());
            chip(self.scene, self.theme, size, button);
            // The words stand beside the colours or the picture, not under them.
            if swatch > 0.0
                && let Some(label) = self.scene.nodes.last_mut()
            {
                let taken = swatch.min(wanted * 0.6);
                (label.rect.x, label.rect.w) = (rect.x + taken, wanted - taken);
            }
            // What is chosen has a tick too, for whom its colour says nothing.
            if choosing && chip_of.chosen && plain_words(chip_of) {
                let (side, space) = (size * 0.9, size * 0.3);
                let long = wide(self.text, &words, &style).min(wanted);
                if let Some(label) = self.scene.nodes.last_mut() {
                    label.rect.x += (side + space) / 2.0;
                }
                let left = rect.x + (wanted - long - side - space) / 2.0;
                let square = Rect::new(left, rect.y + (height - side) / 2.0, side, side);
                let paint = Paint::Icon { name: TICK.into(), color: self.theme.on_accent };
                self.scene.push(&format!("{key}/tick"), square, self.scroller, paint);
            }
            for (nth, hex) in chip_of.swatches.iter().enumerate() {
                let left = rect.x + size * (0.5 + 0.7 * nth as f32);
                let square = Rect::new(left, rect.y + (height - size * 1.1) / 2.0, size * 1.1, size * 1.1);
                sample(self.scene, &format!("{key}/swatch{nth}"), square, hex, self.theme, self.scroller);
            }
            if let Some(outline) = chip_of.shape {
                let square =
                    Rect::new(rect.x + size * 0.5, rect.y + (height - size * 1.1) / 2.0, size * 1.1, size * 1.1);
                let color = if chip_of.chosen { self.theme.on_accent } else { self.theme.text };
                let paint = Paint::Icon { name: format!("outline:{outline}"), color };
                self.scene.push(&format!("{key}/shape"), square, self.scroller, paint);
            }
            left += wanted + gap;
        }
        if beside.is_none() {
            self.centre(first_node, left - gap);
        }
        self.top += height + size * 0.6;
    }

    /// Moves a line, from its first node to the last laid and `used` wide, to the middle of the column.
    fn centre(&mut self, first: Option<usize>, used: f32) {
        let Some(first) = first else { return };
        let across = ((self.width - used) / 2.0).max(0.0);
        for node in &mut self.scene.nodes[first..] {
            node.rect.x += across;
        }
    }

    /// Choices with a picture each, two beside each other, or more where the window is taller than it is wide.
    fn cards(&mut self, at: usize, cards: &[Card]) {
        let size = self.size;
        let (gap, pad) = (size * 0.8, size * 0.6);
        // As many as fit at 260 points each or more (16 sizes of text), and never fewer than two. A headset keeps to
        // the one row its low panel has room for.
        let per = match () {
            () if crate::host::in_headset() && self.width > size * 44.0 => 4,
            () if crate::host::in_headset() => 2,
            () => (((self.width + gap) / (size * 16.0 + gap)).floor() as usize).max(2),
        };
        let width = (self.width - gap * (per - 1) as f32) / per as f32;
        // A wireframe is read as well on a picture that is no taller than it is a little wide, on a phone too.
        let shape = if cards.iter().any(|card| card.wire.is_some()) { self.shape.min(1.2) } else { self.shape };
        let picture = (width - pad * 2.0, (width - pad * 2.0) * shape);
        let bold = TextStyle::new(size, self.theme.text).bold();
        let quiet = TextStyle::new(lesser(self.tv, size, 0.85), self.theme.text_secondary).lines(3);
        let rows = cards.len().div_ceil(per);
        let whole = Rect::new(0.0, self.top, self.width, 0.0);
        let group = choices(self.scene, &format!("pref/choices/{at}"), whole, self.scroller, self.heading.clone());
        for (row, line) in cards.chunks(per).enumerate() {
            let tall = |text: &mut dyn TextMeasure, words: &str, style: &TextStyle| {
                if words.is_empty() { 0.0 } else { text.measure(words, style, picture.0).height }
            };
            let words_h = line.iter().map(|card| tall(self.text, &card.words, &bold)).fold(0.0, f32::max);
            let detail_h = line.iter().map(|card| tall(self.text, &card.detail, &quiet)).fold(0.0, f32::max);
            let height = pad * 3.0 + picture.1 + words_h + detail_h;
            for (number, card) in line.iter().enumerate() {
                let Some(key) = self.take() else { return };
                if card.chosen {
                    self.first = Some(key);
                }
                let rect = Rect::new(number as f32 * (width + gap), self.top, width, height);
                let focus = self.focus(Some(format!("pref/cards/{at}/{row}")));
                let border = if card.chosen { (size * 0.18, self.theme.accent) } else { (1.0, self.theme.border) };
                let fill = Fill::Solid(self.theme.card);
                let paint = Paint::Box { fill, radius: size * 0.8, border: Some(border) };
                let node = self.scene.push(key, rect, self.scroller, paint);
                node.focus = Some(focus);
                node.action = card.works.then_some(Action::App(key));
                let spoken = [card.words.as_str(), card.detail.as_str()];
                let spoken: Vec<&str> = spoken.into_iter().filter(|words| !words.is_empty()).collect();
                let access = Access::new(Role::Radio, spoken.join(". ")).checked(card.chosen).inside(group);
                node.access = Some(access.disabled(!card.works));
                let (x, y) = (rect.x + pad, rect.y + pad);
                let there = Rect::new(x, y, picture.0, picture.1);
                let name = format!("{key}/picture");
                match &card.scene {
                    Some(small) => {
                        self.scene.embed(&name, small, there, self.scroller, "");
                        // The card says what it is a picture of.
                        if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(&name)) {
                            node.access = None;
                        }
                    }
                    None => match &card.wire {
                        Some(wire) => self.wire(&name, there, wire),
                        None => {
                            let paint =
                                Paint::Box { fill: Fill::Solid(self.theme.border), radius: size * 0.4, border: None };
                            self.scene.push(&name, there, self.scroller, paint);
                        }
                    },
                }
                let under = y + picture.1 + pad;
                let words = Paint::Text { text: card.words.clone(), style: bold };
                self.scene.push(&format!("{key}/label"), Rect::new(x, under, picture.0, words_h), self.scroller, words);
                if !card.detail.is_empty() {
                    let words = Paint::Text { text: card.detail.clone(), style: quiet };
                    let rect = Rect::new(x, under + words_h, picture.0, detail_h);
                    self.scene.push(&format!("{key}/detail"), rect, self.scroller, words);
                }
            }
            self.top += height + if row + 1 < rows { gap } else { size * 0.8 };
        }
    }

    /// A look's layout in shapes: the menu where it is, how Home starts, what its cards are and its dock.
    fn wire(&mut self, key: &str, rect: Rect, wire: &Wire) {
        let mut shapes: Vec<(Rect, Rgba, f32)> = Vec::new();
        let (w, h) = (rect.w, rect.h);
        let square = matches!(wire.style.as_str(), "cable" | "tele" | "bevel");
        let round = if square { 0.0 } else { (h * 0.03).max(2.0) };
        let faint = blend(wire.ground, wire.ink, 0.3);
        let mut put = |x: f32, y: f32, wide: f32, high: f32, colour: Rgba, radius: f32| {
            shapes.push((Rect::new(rect.x + x, rect.y + y, wide.max(0.0), high.max(0.0)), colour, radius));
        };
        put(0.0, 0.0, w, h, wire.ground, round);
        // The menu, and what it takes from the page. Its first entry is the one that is open.
        let (mut left, mut top, mut foot) = (0.0, 0.0, 0.0);
        let bar = (h * 0.11).min(w * 0.11);
        let entry = |at: usize| if at == 0 { wire.accent } else { faint };
        match wire.nav.as_str() {
            "side" => {
                left = w * if wire.open { 0.24 } else { 0.13 };
                put(0.0, 0.0, left, h, wire.surface, 0.0);
                put(left * 0.15, h * 0.05, left * 0.55, bar * 0.45, wire.accent, round);
                for at in 0..5 {
                    put(left * 0.15, h * (0.2 + 0.09 * at as f32), left * 0.7, h * 0.04, entry(at), round);
                }
            }
            "rail" => {
                left = w * 0.09;
                put(0.0, 0.0, left, h, wire.surface, 0.0);
                put(left * 0.25, h * 0.05, left * 0.5, left * 0.5, wire.accent, round);
                for at in 0..5 {
                    put(left * 0.3, h * 0.2 + left * 0.75 * at as f32, left * 0.4, left * 0.4, entry(at), round);
                }
            }
            "bottom" => {
                foot = bar * 1.4;
                put(w * 0.08, h - bar * 1.25, w * 0.84, bar, wire.surface, bar * 0.5);
                for at in 0..4 {
                    put(w * (0.19 + 0.18 * at as f32), h - bar, w * 0.08, bar * 0.5, entry(at), bar * 0.25);
                }
            }
            "top" => {
                top = bar;
                put(0.0, 0.0, w, bar, wire.surface, 0.0);
                put(w * 0.04, bar * 0.28, w * 0.14, bar * 0.44, wire.accent, round);
                for at in 0..5 {
                    put(w * (0.28 + 0.13 * at as f32), bar * 0.32, w * 0.09, bar * 0.36, entry(at), round);
                }
            }
            // The categories are part of the page.
            _ => {
                top = bar * 1.3;
                put(0.0, 0.0, w, top, wire.surface, 0.0);
                for at in 0..6 {
                    let big = if at == 2 { w * 0.11 } else { w * 0.07 };
                    let colour = if at == 2 { wire.accent } else { faint };
                    put(w * (0.1 + 0.14 * at as f32), bar * 0.3, big, bar * 0.7, colour, round);
                }
            }
        }
        if wire.dock {
            for at in 0..4 {
                put(w * (0.3 + 0.1 * at as f32), h - h * 0.07, w * 0.07, h * 0.035, faint, round);
            }
            foot = f32::max(foot, h * 0.09);
        }
        // Home, in what is left.
        let gap = w * 0.03;
        let (x, wide) = (left + gap, w - left - gap * 2.0);
        let (y, end) = (top + gap, h - foot - gap);
        let high = (end - y).max(0.0);
        let ratio = match wire.cards.as_str() {
            "poster" => 1.5,
            "landscape" => 0.56,
            _ => 0.75,
        };
        let row = |put: &mut dyn FnMut(f32, f32, f32, f32, Rgba, f32), y: f32, count: usize| {
            let each = (wide - gap * (count - 1) as f32) / count as f32;
            let tall = (each * ratio).min(end - y);
            if tall > 2.0 {
                for at in 0..count {
                    put(x + (each + gap) * at as f32, y, each, tall, wire.surface, round);
                }
            }
        };
        match wire.home.as_str() {
            "hero" => {
                row(&mut put, y + high * 0.55 + gap, 5);
                put(x, y, wide, high * 0.55, wire.surface, round);
                put(x + gap, y + high * 0.43, wide * 0.22, high * 0.07, wire.accent, round);
            }
            "banner" => {
                row(&mut put, y + high * 0.28 + gap, 5);
                row(&mut put, y + high * 0.65 + gap, 5);
                put(x, y, wide, high * 0.28, wire.surface, round);
            }
            "carousel" => {
                for (at, (from, across, down)) in
                    [(0.0, 0.2, 0.55), (0.24, 0.52, 0.72), (0.8, 0.2, 0.55)].into_iter().enumerate()
                {
                    let colour = if at == 1 { blend(wire.surface, wire.accent, 0.4) } else { wire.surface };
                    put(x + wide * from, y + high * (0.72 - down) / 2.0, wide * across, high * down, colour, round);
                }
                row(&mut put, y + high * 0.72 + gap, 6);
            }
            "cross" => {
                row(&mut put, y + high * 0.12, 5);
                for at in 0..3 {
                    let from = y + high * (0.62 + 0.12 * at as f32);
                    put(x + wide * 0.2, from, wide * 0.45, high * 0.08, entry(at), round);
                }
            }
            "tiles" | "widgets" => {
                let each = (wide - gap * 2.0) / 3.0;
                let tall = (high - gap) / 2.0;
                for at in 0..6 {
                    let (column, line) = ((at % 3) as f32, (at / 3) as f32);
                    let colour = if at == 0 { blend(wire.surface, wire.accent, 0.4) } else { wire.surface };
                    put(x + (each + gap) * column, y + (tall + gap) * line, each, tall, colour, round);
                }
            }
            // A list.
            _ => {
                for at in 0..5 {
                    let from = y + high * 0.2 * at as f32;
                    put(x, from, wide, high * 0.14, if at == 0 { wire.accent } else { wire.surface }, round);
                }
            }
        }
        for (number, (at, colour, radius)) in shapes.into_iter().enumerate() {
            let paint = Paint::Box { fill: Fill::Solid(colour), radius, border: None };
            let key = if number == 0 { key.to_owned() } else { format!("{key}/{number}") };
            self.scene.push(&key, at, self.scroller, paint);
        }
    }

    fn letters(&mut self, at: usize, letters: &[Letter]) {
        let size = self.size;
        let (side, gap) = (size * 2.4, size * 0.35);
        let per = (((self.width + gap) / (side + gap)).floor() as usize).max(1);
        for (line, row) in letters.chunks(per).enumerate() {
            self.groups += 1;
            let group = format!("pref/letters/{at}/{line}");
            for (number, letter) in row.iter().enumerate() {
                let Some(key) = self.take() else { return };
                let focus = self.focus(Some(group.clone()));
                let rect = Rect::new(number as f32 * (side + gap), self.top, side, side);
                let shown = if letter.letter.is_whitespace() { "␣".to_owned() } else { letter.letter.to_string() };
                let spoken = if letter.letter.is_whitespace() { "space".to_owned() } else { letter.letter.to_string() };
                let spoken = format!("{spoken}, letter {}", letter.at + 1);
                let button = Button {
                    key,
                    words: &shown,
                    spoken: spoken.clone(),
                    rect,
                    works: true,
                    chosen: Some(letter.chosen),
                    group: None,
                    focus,
                    scroller: self.scroller,
                    plain: (self.theme.card, self.theme.text),
                };
                chip(self.scene, self.theme, size, button);
                // A letter is picked or not, which is a tick box and not one of several choices.
                if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(key)) {
                    node.access = Some(Access::new(Role::Checkbox, spoken).checked(letter.chosen));
                }
            }
            self.top += side + gap;
        }
        self.top += size * 0.4;
    }

    fn field(&mut self, at: usize, field: Field, label: &str, value: &str) {
        let size = self.size;
        let Some(key) = self.take() else { return };
        if field == Field::Find {
            return self.search(at, key, label, value);
        }
        let style = TextStyle::new(lesser(self.tv, size, 0.85), self.theme.text_secondary).lines(2);
        let label_h = self.text.measure(label, &style, self.width).height;
        let rect = Rect::new(0.0, self.top, self.width, label_h);
        self.scene.push(
            &format!("pref/item/{at}/label"),
            rect,
            self.scroller,
            Paint::Text { text: label.into(), style },
        );
        // The ring round a field on a television stands further out.
        self.top += label_h + size * if self.tv { 0.5 } else { 0.25 };
        let focus = self.focus(None);
        let rect = Rect::new(0.0, self.top, self.width, size * 2.6);
        let count = value.chars().count();
        // A secret never says what it holds, only how much.
        let (shown, spoken) = if field.secret() {
            ("•".repeat(count), format!("{count} characters"))
        } else {
            (value.to_owned(), value.to_owned())
        };
        let line = Typed { key, label, shown: &shown, spoken, rect, focus, scroller: self.scroller };
        typed(self.scene, self.theme, size, line);
        self.top += rect.h + size * 0.7;
    }

    /// The search over the rows, in the middle: what it is for stands in it until something is typed.
    fn search(&mut self, at: usize, key: &'static str, label: &str, value: &str) {
        let size = self.size;
        let width = self.width.min(size * 36.0);
        let rect = Rect::new((self.width - width) / 2.0, self.top, width, size * 2.6);
        let focus = self.focus(None);
        let line = Typed { key, label, shown: value, spoken: value.to_owned(), rect, focus, scroller: self.scroller };
        typed(self.scene, self.theme, size, line);
        if value.is_empty() {
            let inside = Rect::new(rect.x + size * 0.8, rect.y + size * 0.65, rect.w - size * 1.6, size * 1.3);
            let style = TextStyle::new(size, self.theme.text_secondary).lines(1);
            let paint = Paint::Text { text: tr(label), style };
            self.scene.push(&format!("pref/item/{at}/hint"), inside, self.scroller, paint);
        }
        self.top += rect.h + size * 0.4;
    }

    /// The server's name as the frame draws it: its badge, then the name run by run.
    fn name(&mut self, at: usize, server: &ServerName, logo: &str) {
        let size = self.size;
        let names = self.names;
        let pad = size * 0.8;
        let badge = size * 3.0;
        let height = badge + pad * 2.0;
        let card = Rect::new(0.0, self.top, self.width, height);
        let fill = rgba(names.role("Frame", "background"));
        let border = rgba(names.role("Frame", "border"));
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.8, border: Some((1.0, border)) };
        let key = format!("pref/item/{at}");
        let node = self.scene.push(&key, card, self.scroller, paint);
        node.access = Some(Access::new(Role::Text, format!("Preview of the name: {}", server.name)));
        let badge_rect = Rect::new(pad, self.top + pad, badge, badge);
        let surface = rgba(names.role("Frame", "surface"));
        let paint = Paint::Box { fill: Fill::Solid(surface), radius: badge / 4.0, border: Some((1.0, border)) };
        self.scene.push(&format!("{key}/badge"), badge_rect, self.scroller, paint);
        if server.mark.is_empty() {
            let paint = Paint::Image { url: logo.to_owned(), fill: false, radius: badge / 4.0, placeholder: surface };
            self.scene.push(&format!("{key}/mark"), badge_rect, self.scroller, paint);
        } else {
            let style = TextStyle::new((badge * 0.5).round(), rgba(names.role("Frame", "brand"))).bold().centered();
            let inside = Rect::new(badge_rect.x, badge_rect.y + (badge - badge * 0.62) / 2.0, badge, badge * 0.62);
            let paint = Paint::Text { text: server.mark.clone(), style };
            self.scene.push(&format!("{key}/mark"), inside, self.scroller, paint);
        }
        let mut left = pad + badge + pad;
        for (number, run) in brand::runs(server, names).into_iter().enumerate() {
            let mut style = TextStyle::new(size * 1.35, Rgba(run.colour));
            style.weight = if run.bold { 800 } else { 600 };
            let w = wide(self.text, &run.text, &style);
            let room = (self.width - left - pad).max(0.0);
            if room <= 0.0 {
                break;
            }
            let rect = Rect::new(left, self.top + (height - size * 1.7) / 2.0, w.min(room) + 2.0, size * 1.7);
            self.scene.push(&format!("{key}/run/{number}"), rect, self.scroller, Paint::Text { text: run.text, style });
            left += w;
        }
        self.top += height + size * 0.5;
        self.name_places(&key, server, logo);
    }

    /// Small pictures of where else the name is seen: the menus, the sign-in, and a light and a black theme.
    fn name_places(&mut self, key: &str, server: &ServerName, logo: &str) {
        let size = self.size;
        let themed = |id: &str| witty_screens::themes::built_in(id).map(|theme| self.names.with(&theme.colours));
        let here = self.names.clone();
        let light = themed("light").unwrap_or_else(|| here.clone());
        let black = themed("oled").unwrap_or_else(|| here.clone());
        let places = [
            (Place::Side, "Side menu", &here),
            (Place::Top, "Top bar", &here),
            (Place::Rail, "Rail", &here),
            (Place::SignIn, "Sign-in", &here),
            (Place::Alone, "Light theme", &light),
            (Place::Alone, "Black", &black),
        ];
        let across = if self.width >= size * 30.0 { 3 } else { 2 };
        let gap = size * 0.6;
        let wide = (self.width - gap * (across - 1) as f32) / across as f32;
        let (high, under) = (size * 5.0, size * 1.3);
        for (at, (place, caption, theme)) in places.into_iter().enumerate() {
            let x = (wide + gap) * (at % across) as f32;
            let y = self.top + (high + under + gap) * (at / across) as f32;
            let rect = Rect::new(x, y, wide, high);
            let key = format!("{key}/place/{at}");
            self.name_place(&key, rect, place, (server, logo), theme);
            let style = TextStyle::new(lesser(self.tv, size, 0.75), self.theme.text_secondary).centered().lines(1);
            let below = Rect::new(x, y + high + size * 0.15, wide, under);
            let paint = Paint::Text { text: tr(caption).into(), style };
            let node = self.scene.push(&format!("{key}/caption"), below, self.scroller, paint);
            node.access = Some(Access::new(Role::Text, format!("{}: {}", tr(caption), server.name)));
        }
        self.top += (high + under + gap) * places.len().div_ceil(across) as f32;
    }

    fn name_place(
        &mut self,
        key: &str,
        rect: Rect,
        place: Place,
        (server, logo): (&ServerName, &str),
        theme: &witty_screens::scene::Theme,
    ) {
        let size = self.size;
        let ground = rgba(theme.role("Frame", "background"));
        let surface = rgba(theme.role("Frame", "surface"));
        let border = rgba(theme.role("Frame", "border"));
        let flat = |colour: Rgba, radius: f32| Paint::Box { fill: Fill::Solid(colour), radius, border: None };
        let paint = Paint::Box { fill: Fill::Solid(ground), radius: size * 0.6, border: Some((1.0, border)) };
        self.scene.push(key, rect, self.scroller, paint);
        let inner = Rect::new(rect.x + size * 0.4, rect.y + size * 0.4, rect.w - size * 0.8, rect.h - size * 0.8);
        let bar = |scene: &mut Scene, at: usize, x: f32, y: f32, w: f32, scroller| {
            scene.push(&format!("{key}/bar/{at}"), Rect::new(x, y, w, size * 0.35), scroller, flat(border, size * 0.17));
        };
        // Where the name stands, whether it is in the middle there, and how large it is.
        let (room, middle, points) = match place {
            Place::Side => {
                let menu = Rect::new(inner.x, inner.y, inner.w * 0.62, inner.h);
                self.scene.push(&format!("{key}/surface"), menu, self.scroller, flat(surface, size * 0.4));
                for at in 0..3 {
                    let y = menu.y + size * (1.8 + 0.7 * at as f32);
                    bar(&mut self.scene, at, menu.x + size * 0.4, y, menu.w * 0.6, self.scroller);
                }
                (Rect::new(menu.x + size * 0.3, menu.y + size * 0.2, menu.w - size * 0.6, size * 1.3), false, 0.8)
            }
            Place::Top => {
                let top = Rect::new(inner.x, inner.y, inner.w, size * 1.6);
                self.scene.push(&format!("{key}/surface"), top, self.scroller, flat(surface, size * 0.4));
                bar(&mut self.scene, 0, inner.x, inner.y + size * 2.3, inner.w * 0.7, self.scroller);
                (Rect::new(top.x + size * 0.3, top.y + size * 0.15, top.w * 0.7, size * 1.3), false, 0.8)
            }
            Place::Rail => {
                let rail = Rect::new(inner.x, inner.y, size * 2.0, inner.h);
                self.scene.push(&format!("{key}/surface"), rail, self.scroller, flat(surface, size * 0.4));
                for at in 0..3 {
                    let y = rail.y + size * (2.0 + 0.7 * at as f32);
                    bar(&mut self.scene, at, rail.x + size * 0.45, y, size * 1.1, self.scroller);
                }
                // A rail has room for the badge only.
                let key = format!("{key}/mark");
                if server.mark.is_empty() {
                    let side = size * 1.3;
                    let at = Rect::new(rail.x + (rail.w - side) / 2.0, rail.y + size * 0.3, side, side);
                    let paint = Paint::Image { url: logo.to_owned(), fill: false, radius: side / 4.0, placeholder: surface };
                    self.scene.push(&key, at, self.scroller, paint);
                } else {
                    let style = TextStyle::new(lesser(self.tv, size, 0.8), rgba(theme.role("Frame", "brand"))).bold().centered().lines(1);
                    let at = Rect::new(rail.x, rail.y + size * 0.4, rail.w, size * 1.1);
                    let paint = Paint::Text { text: server.mark.clone(), style };
                    self.scene.push(&key, at, self.scroller, paint);
                }
                return;
            }
            Place::SignIn => {
                bar(&mut self.scene, 0, inner.x + inner.w * 0.2, inner.y + size * 2.5, inner.w * 0.6, self.scroller);
                (Rect::new(inner.x, inner.y + size * 0.5, inner.w, size * 1.6), true, 1.0)
            }
            Place::Alone => (Rect::new(inner.x, inner.y + (inner.h - size * 1.6) / 2.0, inner.w, size * 1.6), true, 1.0),
        };
        let runs = brand::runs(server, theme);
        let style = |run: &brand::Run, points: f32| {
            let mut style = TextStyle::new(points, Rgba(run.colour));
            style.weight = if run.bold { 800 } else { 600 };
            style
        };
        // Smaller where the whole name wouldn't go in.
        let large = size * points;
        let all: f32 = runs.iter().map(|run| wide(self.text, &run.text, &style(run, large))).sum();
        let points = large * (room.w / all.max(1.0)).clamp(0.5, 1.0);
        let all = all * points / large;
        let mut left = room.x + if middle { ((room.w - all) / 2.0).max(0.0) } else { 0.0 };
        for (number, run) in runs.into_iter().enumerate() {
            let style = style(&run, points);
            let w = wide(self.text, &run.text, &style);
            let free = room.right() - left;
            if free <= 1.0 {
                break;
            }
            let at = Rect::new(left, room.y, w.min(free) + 2.0, room.h);
            self.scene.push(&format!("{key}/run/{number}"), at, self.scroller, Paint::Text { text: run.text, style });
            left += w;
        }
    }
}

/// Where the server's name is seen, for the small pictures of it.
#[derive(Clone, Copy)]
enum Place {
    Side,
    Top,
    Rail,
    SignIn,
    /// The name by itself on a theme's ground.
    Alone,
}

/// The name of the button or line at a place among the page's, or none if there are too many.
pub fn which(name: &str) -> Option<usize> {
    crate::screens::numbered_by(name, ACT)
}
