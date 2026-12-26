//! The video player's quality menu and its big picker for sound tracks and subtitles.
//!
//! Both take the sheet's own rows ([`Row`]) and answer with the sheet's own names (`choose/N`, [`CLOSE`]), so what the
//! app already does when one is pressed stays as it is: the sheet is opened as before, and only its drawing changes.

use super::*;
use crate::tracks::{COMMENTARY, SDH};
use crate::video::quality::Quality;

/// The scrolling list of each, by name.
const QUALITY_LIST: &str = "quality-menu/list";
const PICKER_LIST: &str = "picker/list";

/// One line of the quality menu.
pub struct QualityChoice {
    pub key: &'static str,
    pub label: String,
    pub note: String,
    pub recommended: bool,
    pub chosen: bool,
    /// Goes on to more choices rather than being one of them.
    pub more: bool,
}

/// One tile of the picker.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub key: &'static str,
    /// The language by name, or "Off".
    pub title: String,
    /// The speakers, or what else is said first of it.
    pub sub: Option<String>,
    /// Forced, what the file calls it, what kind of subtitles.
    pub detail: Option<String>,
    /// "SDH" and "Commentary", drawn as small marks.
    pub marks: Vec<&'static str>,
    pub chosen: bool,
    pub works: bool,
}

/// A data rate in words: "800 kbps", "4 Mbps", "1.5 Mbps".
pub fn rate_words(kbps: u32) -> String {
    if kbps < 1000 { format!("{kbps} kbps") } else { format!("{} Mbps", tenths((kbps + 50) / 100)) }
}

/// What an hour of watching weighs: "3.6 GB an hour", "360 MB an hour".
pub fn hour_words(kbps: u32) -> String {
    let megabytes = (u64::from(kbps) * 3600 + 4000) / 8000;
    match megabytes {
        0..=999 => format!("{megabytes} MB an hour"),
        1000..=9999 => format!("{} GB an hour", tenths(((megabytes + 50) / 100) as u32)),
        _ => format!("{} GB an hour", (megabytes + 500) / 1000),
    }
}

fn tenths(count: u32) -> String {
    if count % 10 == 0 { format!("{}", count / 10) } else { format!("{}.{}", count / 10, count % 10) }
}

/// The height and data rate of a size, out of what a request to play says of it (`h720-b4000`).
fn rung(code: &str) -> Option<(u32, u32)> {
    let (height, kbps) = code.strip_prefix('h')?.split_once("-b")?;
    Some((height.parse().ok()?, kbps.parse().ok()?))
}

/// The menu's lines, from the rows of More's Quality page. `source_kbps` is the file's own data rate, when known, and
/// `ladder` the title's own sizes, whose data rates are said in place of the fixed ones.
pub fn quality_choices(rows: &[Row], source_kbps: Option<u32>, ladder: &[(u32, u32)]) -> Vec<QualityChoice> {
    let mut list = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let Some(key) = choose_name(at) else { break };
        let Some(quality) = Quality::ALL.iter().find(|quality| row.look == Look::Radio && quality.words() == row.label)
        else {
            continue;
        };
        let own = quality.code().and_then(rung).map(|(height, fixed)| {
            (height, ladder.iter().find(|one| one.0 == height).map_or(fixed, |one| one.1))
        });
        let (label, note) = match own {
            Some((height, kbps)) => (format!("{height}p"), format!("about {} · {}", rate_words(kbps), hour_words(kbps))),
            None if *quality == Quality::Auto => ("Auto".into(), "Adjusts to your connection and settings".into()),
            None => (
                "Original".into(),
                source_kbps.filter(|kbps| *kbps > 0).map_or_else(
                    || "Full quality".into(),
                    |kbps| format!("Full quality · about {}", rate_words(kbps)),
                ),
            ),
        };
        let recommended = *quality == Quality::Auto;
        list.push(QualityChoice { key, label, note, recommended, chosen: row.chosen, more: false });
    }
    // Whom the choice is for, and the way to the rest.
    for (at, row) in rows.iter().enumerate().take(2) {
        let Some(key) = choose_name(at) else { break };
        if row.look != Look::Link {
            continue;
        }
        let (label, note) = match &row.detail {
            Some(detail) => (row.label.clone(), detail.clone()),
            None => ("Advanced…".into(), String::new()),
        };
        list.push(QualityChoice { key, label, note, recommended: false, chosen: false, more: true });
    }
    list
}

/// The tiles for the sheet's rows of sound tracks or of subtitles. A track's words come apart at the dots: the
/// language, then the speakers, then the rest.
pub fn tiles(rows: &[Row]) -> Vec<Tile> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| row.look == Look::Radio)
        .filter_map(|(at, row)| {
            let key = choose_name(at)?;
            let mut marks = Vec::new();
            let mut parts = row.label.split(" · ").filter(|part| {
                let mark = [SDH, COMMENTARY].into_iter().find(|word| part.eq_ignore_ascii_case(word));
                marks.extend(mark);
                mark.is_none()
            });
            let title = parts.next().unwrap_or_default().to_owned();
            let sub = parts.next().map(str::to_owned);
            let rest = parts.collect::<Vec<_>>().join(" · ");
            let detail = (!rest.is_empty()).then_some(rest).or_else(|| row.detail.clone());
            Some(Tile { key, title, sub, detail, marks, chosen: row.chosen, works: row.works })
        })
        .collect()
}

/// Words on one line or more, which a screen reader leaves to the button they are on.
fn words(scene: &mut Scene, key: &str, rect: Rect, scroller: Option<usize>, text: &str, style: TextStyle) {
    scene.push(key, rect, scroller, Paint::Text { text: text.to_owned(), style });
}

/// What is behind a menu: the whole window, a press on which puts the menu away.
fn behind(scene: &mut Scene, viewport: &Viewport, paint: Paint, label: &str) {
    let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    let node = scene.push("picture", everything, None, paint);
    node.action = Some(Action::App(CLOSE));
    node.access = Some(Access::new(Role::Button, label));
}

fn scrolling(scene: &mut Scene, id: &str, view: Rect, content: f32, offset: f32, size: f32) -> Option<usize> {
    scene.scrollers.push(Scroller {
        id: NodeId::of(id),
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    Some(scene.scrollers.len() - 1)
}

/// The quality menu: a small box over its own chip, with the film going on beside it undimmed.
pub fn quality_menu(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    size: f32,
    anchor: Rect,
    choices_list: &[QualityChoice],
) {
    behind(scene, viewport, Paint::None, "Close quality");
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let pad = size * 0.6;
    let head_h = size * 2.8;
    let row_h = |choice: &QualityChoice| if choice.note.is_empty() { size * 2.8 } else { size * 3.4 };
    let gap = size * 0.15;
    let content: f32 = choices_list.iter().map(|choice| row_h(choice) + gap).sum();

    let wide = (size * 22.0).min(width - inset.left - inset.right - size * 2.0);
    let above = anchor.y - inset.top - size;
    let tall = (content + head_h + pad * 2.0).min(above.max(height * 0.6)).min(height - inset.top - inset.bottom - size);
    // Its end lines up with the chip's, kept inside the window.
    let least = inset.left + size;
    let x = (anchor.right() - wide).min(width - inset.right - size - wide).max(least);
    let y = (anchor.y - size * 0.5 - tall).max(inset.top + size * 0.5);
    let panel = Rect::new(x, y, wide, tall);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
    let node = scene.push("sheet", panel, None, paint);
    node.action = Some(Action::App(SHEET));
    node.access = Some(Access::new(Role::Group, "Quality"));

    let heading = TextStyle::new(size * 1.1, theme.text).bold();
    let rect = Rect::new(panel.x + pad * 2.0, panel.y + pad + (head_h - size * 1.45) / 2.0, wide * 0.6, size * 1.45);
    scene.push("quality-menu/heading", rect, None, Paint::Text { text: "Quality".into(), style: heading }).access =
        Some(Access::new(Role::Heading, "Quality"));
    let shut = size * 5.0;
    let button = Pill {
        off: false,
        key: CLOSE,
        words: "Close",
        spoken: "Close quality",
        rect: Rect::new(panel.right() - pad - shut, panel.y + pad, shut, size * 2.4),
        action: Action::App(CLOSE),
        fill: theme.background,
        color: theme.text,
        focus: Some(Focus { order: 1, group: None }),
    };
    pill(scene, size * 0.9, button);

    let list = Rect::new(panel.x + pad, panel.y + pad + head_h, wide - pad * 2.0, tall - head_h - pad * 2.0);
    // What is chosen is kept in sight.
    let mut chosen_top = 0.0;
    for choice in choices_list.iter().take_while(|choice| !choice.chosen) {
        chosen_top += row_h(choice) + gap;
    }
    let offset = (chosen_top - list.h / 2.0).clamp(0.0, (content - list.h).max(0.0));
    let scroller = scrolling(scene, QUALITY_LIST, list, content, offset, size);
    let group = choices(scene, "quality-menu/choices", list, None, "Quality");
    let count = choices_list.iter().filter(|choice| !choice.more).count();
    let mut top = 0.0;
    let mut first = None;
    for (at, choice) in choices_list.iter().enumerate() {
        let key = choice.key;
        let rect = Rect::new(0.0, top, list.w, row_h(choice));
        top += rect.h + gap;
        let fill = if choice.chosen { theme.accent } else { theme.card };
        let color = if choice.chosen { theme.on_accent } else { theme.text };
        let soft = if choice.chosen { theme.on_accent } else { theme.text_secondary };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.5, border: None };
        let node = scene.push(key, rect, scroller, paint);
        node.focus = Some(Focus { order: at as u32 + 2, group: None });
        node.action = Some(Action::App(key));
        let badge = if choice.recommended { ", recommended" } else { "" };
        let spoken = format!("{}{badge}", choice.label);
        let mut access = if choice.more {
            Access::new(Role::Button, spoken)
        } else {
            Access::new(Role::Radio, spoken).checked(choice.chosen).inside(group).at(at + 1, count)
        };
        if !choice.note.is_empty() {
            access = access.value(choice.note.as_str());
        }
        node.access = Some(access);
        if choice.chosen {
            first = Some(key);
        }
        let inner_w = rect.w - size * 3.0;
        let label = if choice.recommended { format!("{}  · Recommended", choice.label) } else { choice.label.clone() };
        let note = !choice.note.is_empty();
        let label_y = if note { rect.y + size * 0.3 } else { rect.y + (rect.h - size * 1.3) / 2.0 };
        let inside = Rect::new(rect.x + size * 0.8, label_y, inner_w, size * 1.3);
        words(scene, &format!("{key}/label"), inside, scroller, &label, TextStyle::new(size, color).bold());
        if note {
            let inside = Rect::new(rect.x + size * 0.8, rect.y + size * 1.8, inner_w, size * 1.2);
            words(scene, &format!("{key}/detail"), inside, scroller, &choice.note, TextStyle::new(size * 0.85, soft));
        }
        if choice.chosen {
            let inside = Rect::new(rect.right() - size * 2.0, rect.y + (rect.h - size * 1.4) / 2.0, size * 1.4, size * 1.4);
            words(scene, &format!("{key}/mark"), inside, scroller, "✓", TextStyle::new(size, color).bold().centered());
        }
    }
    scene.default_focus = Some(NodeId::of(first.unwrap_or(CLOSE)));
}

/// How many tiles stand side by side in this much room, and how wide each is.
fn across(room: f32, size: f32, count: usize) -> (usize, f32) {
    let (ideal, gap) = (size * 10.0, size);
    let fits = ((room + gap) / (ideal + gap)).floor() as usize;
    // Two on a narrow window, as long as two can be read there.
    let least = if room >= size * 16.0 { 2 } else { 1 };
    let columns = fits.max(least).min(count.max(1));
    let tile = ((room - gap * (columns - 1) as f32) / columns as f32).min(ideal * 1.125);
    (columns, tile)
}

/// The big picker for sound tracks and subtitles: large tiles over the dimmed picture, the one in use ticked.
/// What a subtitle size is called under its words, which is how the grid tells it from a track.
pub const SIZE_WORDS: &str = "Subtitle size";

pub fn tile_picker(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    size: f32,
    title: &str,
    list_of: &[Tile],
    scrolled: Option<f32>,
) {
    let dim = Paint::Box { fill: Fill::Solid(black(200)), radius: 0.0, border: None };
    behind(scene, viewport, dim, "Close");
    let (width, height) = viewport.size;
    let inset = safe(viewport).insets;
    let margin = if viewport.tv { 0.0 } else { size * 1.25 };
    let room = (width - inset.left - inset.right - margin * 2.0).min(size * 56.0);
    let left = inset.left + (width - inset.left - inset.right - room) / 2.0;
    let (columns, tile) = across(room, size, list_of.len());
    let gap = size;
    // Square, but never so tall that a small window shows none whole.
    let head_h = size * 3.0;
    let foot_h = size * 2.6;
    let most_h = height - inset.top - inset.bottom - margin * 2.0 - head_h - foot_h - gap * 2.0;
    let tile_h = tile.min(most_h.max(size * 6.0));
    // Subtitle sizes are not tracks, so they stand under them, lower and under a name of their own.
    let columns = columns.max(1);
    let tracks = list_of.iter().position(|one| one.sub.as_deref() == Some(SIZE_WORDS)).unwrap_or(list_of.len());
    let sizes_top = tracks.div_ceil(columns) as f32 * (tile_h + gap);
    let (sizes_head, small_h) = (size * 2.2, (size * 4.0).min(tile_h));
    let place = |at: usize| match at.checked_sub(tracks) {
        None => (at % columns, (at / columns) as f32 * (tile_h + gap), tile_h),
        Some(nth) => (nth % columns, sizes_top + sizes_head + (nth / columns) as f32 * (small_h + gap), small_h),
    };
    let content = list_of.len().checked_sub(1).map_or(0.0, |last| place(last).1 + place(last).2);
    let view_h = content.min(most_h).max(tile_h.min(most_h.max(0.0)));
    let top = inset.top + margin + ((most_h - view_h) / 2.0).max(0.0);

    let heading = TextStyle::new(size * 1.6, WHITE).bold().centered();
    let rect = Rect::new(left, top, room, size * 2.1);
    scene.push("picker/heading", rect, None, Paint::Text { text: title.to_owned(), style: heading }).access =
        Some(Access::new(Role::Heading, title));

    let view = Rect::new(left, top + head_h, room, view_h);
    let chosen = list_of.iter().position(|one| one.chosen).unwrap_or(0);
    let chosen_top = if list_of.is_empty() { 0.0 } else { place(chosen).1 };
    let offset = scrolled.unwrap_or(chosen_top - (view.h - tile_h) / 2.0).clamp(0.0, (content - view.h).max(0.0));
    // The list keeps the sheet's name, so that what the app knows of its scrolling still holds.
    let scroller = scrolling(scene, "sheet/list", view, content, offset, size);
    let group = choices(scene, PICKER_LIST, view, None, title);
    let used = columns as f32 * tile + (columns.saturating_sub(1)) as f32 * gap;
    if tracks < list_of.len() {
        let style = TextStyle::new(size * 1.1, WHITE).bold().centered();
        let rect = Rect::new(0.0, sizes_top, room, size * 1.6);
        words(scene, "picker/sizes", rect, scroller, SIZE_WORDS, style);
    }
    for (at, one) in list_of.iter().enumerate() {
        let key = one.key;
        let (column, y, high) = place(at);
        // A row that isn't full stands in the middle.
        let end = if at < tracks { tracks } else { list_of.len() };
        let held = columns.min(end - (at - column));
        let row_wide = held as f32 * (tile + gap) - gap;
        let rect = Rect::new((room - row_wide.min(used)) / 2.0 + column as f32 * (tile + gap), y, tile, high);
        // Its name is over the row, so a size's tile says only the size.
        let second = one.sub.as_ref().filter(|sub| sub.as_str() != SIZE_WORDS);
        let fill = if one.chosen { theme.accent } else { theme.card };
        let color = match (one.chosen, one.works) {
            (true, _) => theme.on_accent,
            (false, true) => theme.text,
            (false, false) => theme.text_secondary,
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.8, border: Some((2.0, theme.border)) };
        let node = scene.push(key, rect, scroller, paint);
        node.focus = Some(Focus { order: at as u32 + 1, group: None });
        node.action = one.works.then_some(Action::App(key));
        let said: Vec<&str> = [Some(one.title.as_str()), one.sub.as_deref(), one.detail.as_deref()]
            .into_iter()
            .flatten()
            .chain(one.marks.iter().copied())
            .collect();
        let access = Access::new(Role::Radio, said.join(", ")).checked(one.chosen).disabled(!one.works);
        node.access = Some(access.inside(group).at(at + 1, list_of.len()));
        // The words stand together in the middle of the tile.
        let (edge, wide) = (rect.x + size * 0.5, rect.w - size);
        let marked = if one.marks.is_empty() { 0.0 } else { 1.3 };
        let under = [second, one.detail.as_ref()].into_iter().flatten().count() as f32 + marked;
        let label_h = if at < tracks { size * 2.8 } else { size * 1.5 };
        let mut y = rect.y + ((rect.h - label_h - under * size * 1.3) / 2.0).max(size * 0.3);
        let style = TextStyle::new(size * 1.2, color).bold().centered().lines(2);
        words(scene, &format!("{key}/label"), Rect::new(edge, y, wide, label_h), scroller, &one.title, style);
        y += label_h;
        for (part, text) in [("sub", second), ("detail", one.detail.as_ref())] {
            let Some(text) = text else { continue };
            let style = TextStyle::new(size * 0.85, color).centered();
            words(scene, &format!("{key}/{part}"), Rect::new(edge, y, wide, size * 1.3), scroller, text, style);
            y += size * 1.3;
        }
        // The marks stand side by side under the words, each in its own outline.
        let letters = (size * 0.7).max(least_letters(viewport));
        let widths: Vec<f32> = one.marks.iter().map(|word| size * 1.2 + word.len() as f32 * letters * 0.64).collect();
        let space = size * 0.3;
        let all = widths.iter().sum::<f32>() + space * widths.len().saturating_sub(1) as f32;
        let mut x = rect.x + (rect.w - all) / 2.0;
        for (word, mark_w) in one.marks.iter().zip(widths) {
            let around = Rect::new(x, y + size * 0.2, mark_w, (letters * 1.5).max(size * 1.3));
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.3, border: Some((1.0, color)) };
            scene.push(&format!("{key}/{word}"), around, scroller, paint);
            let inside = Rect::new(x, around.y + (around.h - letters * 1.3) / 2.0, mark_w, letters * 1.3);
            let style = TextStyle::new(letters, color).bold().centered();
            words(scene, &format!("{key}/{word}/word"), inside, scroller, word, style);
            x += mark_w + space;
        }
        if one.chosen {
            let inside = Rect::new(rect.right() - size * 1.8, rect.y + size * 0.4, size * 1.4, size * 1.4);
            words(scene, &format!("{key}/mark"), inside, scroller, "✓", TextStyle::new(size, color).bold().centered());
        }
    }
    let shut = size * 8.0;
    let button = Pill {
        off: false,
        key: CLOSE,
        words: "Close",
        spoken: "Close",
        rect: Rect::new(left + (room - shut) / 2.0, view.bottom() + gap, shut, foot_h),
        action: Action::App(CLOSE),
        fill: theme.card,
        color: theme.text,
        focus: Some(Focus { order: list_of.len() as u32 + 1, group: None }),
    };
    pill(scene, size, button);
    let first = list_of.get(chosen).map_or(CLOSE, |one| one.key);
    scene.default_focus = Some(NodeId::of(first));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_and_hours_in_words() {
        assert_eq!(rate_words(800), "800 kbps");
        assert_eq!(rate_words(4000), "4 Mbps");
        assert_eq!(rate_words(12_000), "12 Mbps");
        assert_eq!(rate_words(1500), "1.5 Mbps");
        assert_eq!(hour_words(12_000), "5.4 GB an hour");
        assert_eq!(hour_words(800), "360 MB an hour");
        assert_eq!(hour_words(8000), "3.6 GB an hour");
        assert_eq!(hour_words(40_000), "18 GB an hour");
    }

    #[test]
    fn a_track_comes_apart_into_a_tile() {
        let row = Row { label: "English · 5.1 · Commentary".into(), chosen: true, works: true, ..Row::default() };
        let made = tiles(&[row]);
        assert_eq!(made[0].title, "English");
        assert_eq!(made[0].sub.as_deref(), Some("5.1"));
        assert_eq!(made[0].detail, None);
        assert_eq!(made[0].marks, ["Commentary"]);
    }

    #[test]
    fn a_size_is_read_from_its_code() {
        assert_eq!(rung("h720-b4000"), Some((720, 4000)));
        assert_eq!(rung("original"), None);
    }
}
