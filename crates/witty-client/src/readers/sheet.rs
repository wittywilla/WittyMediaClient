//! The panel at the side of a reader (over the whole width of a phone): a title and lines under each other, that scroll.

use witty_scene::{
    Access, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Rect, Role, Scene, Scroller, TextMeasure, TextStyle, Theme,
};
use witty_shell::Viewport;

use super::does;

const LIST: &str = "reader/list";

pub enum Line {
    /// The name of what is under it.
    Title(String),
    /// Words to read.
    Words(String),
    Row {
        label: String,
        /// Smaller words under it.
        note: String,
        part: String,
        on: bool,
        inset: usize,
        /// Buttons at its end, with their parts.
        more: Vec<(&'static str, String)>,
    },
    Chips {
        label: String,
        options: Vec<(String, String, bool)>,
    },
    Step {
        label: String,
        value: String,
        less: String,
        more: String,
    },
    /// A field: its Return key does what `part` says.
    Field {
        id: &'static str,
        label: &'static str,
        value: String,
        part: &'static str,
    },
}

impl Line {
    pub fn row(label: impl Into<String>, part: impl Into<String>) -> Self {
        Self::Row { label: label.into(), note: String::new(), part: part.into(), on: false, inset: 0, more: Vec::new() }
    }
}

/// The screen while there is no book on it: what is going on, or what went wrong.
pub fn message(viewport: &Viewport, theme: &Theme, words: &str, role: Role) -> Scene {
    let (width, height) = viewport.size;
    let size = super::letters(viewport);
    let mut scene = Scene::new("Reader", viewport.size, theme);
    let room = (width - size * 4.0).min(size * 40.0);
    let at = Rect::new((width - room) / 2.0, height * 0.42, room, size * 7.0);
    let style = TextStyle::new(size, theme.text).centered().lines(5);
    scene.push("reader/words", at, None, Paint::Text { text: words.into(), style }).access =
        Some(Access::new(role, words));
    let back = Rect::new((width - size * 8.0) / 2.0, height * 0.42 + size * 8.0, size * 8.0, size * 2.5);
    button(&mut scene, theme, size, "reader/leave", "Back", back, "back", false, (1, "leave"));
    scene.default_focus = Some(NodeId::of("reader/leave"));
    scene
}

/// A button with words, of the menu or of a panel.
#[expect(clippy::too_many_arguments, reason = "what a button is")]
pub fn button(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    key: &str,
    words: &str,
    rect: Rect,
    part: &str,
    on: bool,
    (order, group): (u32, &str),
) {
    button_in(scene, theme, size, key, words, rect, None, part, on, (order, group));
}

#[expect(clippy::too_many_arguments, reason = "what a button is")]
fn button_in(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    key: &str,
    words: &str,
    rect: Rect,
    scroller: Option<usize>,
    part: &str,
    on: bool,
    (order, group): (u32, &str),
) {
    let fill = Fill::Solid(if on { theme.accent } else { theme.background });
    let paint = Paint::Box { fill, radius: size * 0.5, border: Some((1.0, theme.border)) };
    let node = scene.push(key, rect, scroller, paint);
    node.focus = Some(Focus { order, group: Some(format!("reader/{group}")) });
    node.action = Some(does(part));
    node.access = Some(Access::new(Role::Button, words).selected(on));
    let style = TextStyle::new(size, if on { theme.on_accent } else { theme.text }).centered();
    let at = Rect::new(rect.x + size * 0.3, rect.y + (rect.h - size * 1.3) / 2.0, rect.w - size * 0.6, size * 1.3);
    scene.push(&format!("{key}/words"), at, scroller, Paint::Text { text: words.into(), style });
}

/// Draws the panel, and gives back where it is.
#[expect(clippy::too_many_arguments, reason = "what a panel is")]
pub fn draw(
    scene: &mut Scene,
    viewport: &Viewport,
    before: Option<&Scene>,
    text: &mut dyn TextMeasure,
    theme: &Theme,
    size: f32,
    title: &str,
    lines: &[Line],
) -> Rect {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let wide = (size * 26.0 + insets.right).min(width);
    let panel = Rect::new(width - wide, 0.0, wide, height);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: Some((1.0, theme.border)) };
    let node = scene.push("reader/panel", panel, None, paint);
    node.action = Some(does("nothing"));
    node.access = Some(Access::new(Role::Region, title));
    let pad = size;
    let left = panel.x + pad + if wide >= width { insets.left } else { 0.0 };
    let room = panel.right() - insets.right - pad - left;
    let head = Rect::new(left, insets.top + size, room - size * 5.5, size * 1.8);
    let style = TextStyle::new(size * 1.3, theme.text).bold();
    scene.push("reader/panel/title", head, None, Paint::Text { text: title.into(), style }).access =
        Some(Access::new(Role::Heading, title));
    let close = Rect::new(left + room - size * 5.0, insets.top + size * 0.7, size * 5.0, size * 2.3);
    button(scene, theme, size, "reader/panel/close", "Close", close, "close", false, (99, "panel-head"));

    let view = Rect::new(panel.x, head.bottom() + size * 0.7, panel.w, 0.0);
    let view = Rect::new(view.x, view.y, view.w, (height - view.y).max(1.0));
    // The list stays where it was, as long as it is the same list.
    let id = NodeId::of(&format!("{LIST}/{title}"));
    let offset = before
        .and_then(|before| before.scrollers.iter().find(|scroller| scroller.id == id))
        .map(|scroller| scroller.offset);
    scene.scrollers.push(Scroller {
        id,
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: size * 3.0,
        reversed: false,
        covers: EVERYTHING,
    });
    let list = Some(scene.scrollers.len() - 1);
    let left = left - panel.x;
    let mut y = size * 0.3;
    let mut order = 100;
    let mut first = None;
    let mut current = None;
    for (number, line) in lines.iter().enumerate() {
        let key = format!("{LIST}/{title}/{number}");
        let group = format!("row/{number}");
        order += 10;
        match line {
            Line::Title(words) => {
                y += size * 0.6;
                let style = TextStyle::new(size * 0.95, theme.text_secondary).bold();
                let at = Rect::new(left, y, room, size * 1.4);
                scene.push(&key, at, list, Paint::Text { text: words.clone(), style }).access =
                    Some(Access::new(Role::Heading, words.clone()));
                y += size * 1.8;
            }
            Line::Words(words) => {
                let style = TextStyle::new(size, theme.text).lines(60);
                let high = text.measure(words, &style, room).height;
                scene
                    .push(&key, Rect::new(left, y, room, high), list, Paint::Text { text: words.clone(), style })
                    .access = Some(Access::new(Role::Text, words.clone()));
                y += high + size * 0.6;
            }
            Line::Row { label, note, part, on, inset, more } => {
                let ends: f32 = more.iter().map(|(words, _)| words.len() as f32 * size * 0.56 + size * 1.7).sum();
                let row = room - ends;
                let left_in = size * 0.7 + *inset as f32 * size;
                let left_in = left_in.min(row * 0.4);
                let style = TextStyle::new(size, theme.text).lines(3);
                let style = if *on { TextStyle { color: theme.accent, ..style }.bold() } else { style };
                let small = TextStyle::new(size * 0.85, theme.text_secondary).lines(4);
                let words_room = row - left_in - size * 0.7;
                // Only what can take more than a line is measured: a table of contents can have thousands of lines.
                let measured = |text: &mut dyn TextMeasure, words: &str, style: &TextStyle| match words.is_empty() {
                    true => 0.0,
                    false if words.chars().count() as f32 * style.size * 0.4 < words_room => style.size * 1.35,
                    false => text.measure(words, style, words_room).height,
                };
                let label_high = measured(text, label, &style);
                let note_high = measured(text, note, &small);
                let high = (label_high + note_high + size).max(size * 2.6);
                let rect = Rect::new(left, y, row - size * 0.4, high);
                let node = scene.push(
                    &key,
                    rect,
                    list,
                    Paint::Box { fill: Fill::Solid(theme.background), radius: size * 0.5, border: None },
                );
                node.focus = Some(Focus { order, group: Some(format!("reader/{group}")) });
                node.action = Some(does(part.clone()));
                let said = if note.is_empty() { label.clone() } else { format!("{label}. {note}") };
                node.access = Some(Access::new(Role::Button, said).selected(*on));
                first.get_or_insert(NodeId::of(&key));
                if *on {
                    current = Some(NodeId::of(&key));
                }
                let top = y + (high - label_high - note_high) / 2.0;
                let at = Rect::new(left + left_in, top, words_room, label_high);
                scene.push(&format!("{key}/label"), at, list, Paint::Text { text: label.clone(), style });
                if !note.is_empty() {
                    let at = Rect::new(left + left_in, top + label_high, words_room, note_high);
                    scene.push(&format!("{key}/note"), at, list, Paint::Text { text: note.clone(), style: small });
                }
                let mut x = left + row;
                for (at, (words, part)) in more.iter().enumerate() {
                    let wide = words.len() as f32 * size * 0.56 + size * 1.3;
                    let rect = Rect::new(x, y + (high - size * 2.2) / 2.0, wide, size * 2.2);
                    let place = (order + 1 + at as u32, group.as_str());
                    button_in(scene, theme, size * 0.9, &format!("{key}/{at}"), words, rect, list, part, false, place);
                    x += wide + size * 0.4;
                }
                y += high + size * 0.35;
            }
            Line::Chips { label, options } => {
                let style = TextStyle::new(size * 0.95, theme.text_secondary);
                let at = Rect::new(left, y, room, size * 1.4);
                scene.push(&key, at, list, Paint::Text { text: label.clone(), style });
                y += size * 1.6;
                let mut x = left;
                for (at, (words, part, on)) in options.iter().enumerate() {
                    let wide = words.chars().count() as f32 * size * 0.56 + size * 1.5;
                    if x + wide > left + room && x > left {
                        (x, y) = (left, y + size * 2.7);
                    }
                    let rect = Rect::new(x, y, wide, size * 2.3);
                    let chip = format!("{key}/{at}");
                    let place = (order + at as u32, group.as_str());
                    button_in(scene, theme, size * 0.95, &chip, words, rect, list, part, *on, place);
                    if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of(&chip)) {
                        node.access = Some(Access::new(Role::Radio, format!("{label}: {words}")).checked(*on));
                    }
                    first.get_or_insert(NodeId::of(&chip));
                    x += wide + size * 0.4;
                }
                y += size * 3.0;
            }
            Line::Step { label, value, less, more } => {
                let high = size * 2.3;
                let side = size * 2.6;
                let style = TextStyle::new(size, theme.text);
                let at = Rect::new(left, y + (high - size * 1.35) / 2.0, room - side * 2.0 - size * 4.5, size * 1.35);
                scene.push(&key, at, list, Paint::Text { text: label.clone(), style });
                let x = left + room - side * 2.0 - size * 4.0;
                let less_key = format!("{key}/less");
                let more_key = format!("{key}/more");
                let rect = Rect::new(x, y, side, high);
                button_in(scene, theme, size, &less_key, "−", rect, list, less, false, (order, &group));
                let at = Rect::new(x + side, y + (high - size * 1.35) / 2.0, size * 4.0, size * 1.35);
                let style = style.centered();
                scene.push(&format!("{key}/value"), at, list, Paint::Text { text: value.clone(), style }).access =
                    Some(Access::new(Role::Status, format!("{label}: {value}")));
                let rect = Rect::new(x + side + size * 4.0, y, side, high);
                button_in(scene, theme, size, &more_key, "+", rect, list, more, false, (order + 1, &group));
                for (key, words) in [(&less_key, "Less"), (&more_key, "More")] {
                    if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of(key)) {
                        node.access = Some(Access::new(Role::Button, format!("{words}: {label}")).value(value.clone()));
                    }
                }
                first.get_or_insert(NodeId::of(&less_key));
                y += high + size * 0.5;
            }
            Line::Field { id, label, value, part } => {
                let high = size * 2.6;
                let paint = Paint::Box {
                    fill: Fill::Solid(theme.background),
                    radius: size * 0.5,
                    border: Some((1.0, theme.border)),
                };
                let node = scene.push(id, Rect::new(left, y, room, high), list, paint);
                node.focus = Some(Focus { order, group: Some(format!("reader/{group}")) });
                node.action = Some(does(*part));
                let access = Access::new(Role::TextField, *label).value(value.clone());
                node.access = Some(access.typing(witty_scene::Keyboard::Words, witty_scene::Enter::default()));
                first.get_or_insert(NodeId::of(id));
                let color = if value.is_empty() { theme.text_secondary } else { theme.text };
                let words = if value.is_empty() { (*label).to_owned() } else { format!("{value}▏") };
                let at = Rect::new(left + size * 0.8, y + (high - size * 1.35) / 2.0, room - size * 1.6, size * 1.35);
                scene.push(
                    &format!("{id}/value"),
                    at,
                    list,
                    Paint::Text { text: words, style: TextStyle::new(size, color) },
                );
                y += high + size * 0.5;
            }
        }
    }
    let content = y + size + insets.bottom;
    let most = (content - view.h).max(0.0);
    let start = current.or(first).unwrap_or(NodeId::of("reader/panel/close"));
    scene.default_focus = Some(start);
    if let Some(list) = scene.scrollers.last_mut() {
        list.content = content;
        list.offset = offset.unwrap_or(0.0).min(most);
    }
    if offset.is_none() && current.is_some() {
        scene.reveal(start);
    }
    panel
}
