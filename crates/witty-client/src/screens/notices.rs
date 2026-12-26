//! The bell's count, and the card of a notification in the upper corner, away from subtitles. Neither takes focus by
//! itself: the arrows, Tab, a finger or the key for it go there.

use witty_scene::{
    Access, Action, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme,
};
use witty_shell::Viewport;

use super::{base, raised, stage};

const BELL: &str = "M12 3a1.5 1.5 0 0 1 1.5 1.5v.7A6 6 0 0 1 18 11v5l2 2v1H4v-1l2-2v-5a6 6 0 0 1 4.5-5.8v-.7A1.5 1.5 0 0 1 12 3zM10 20h4a2 2 0 0 1-4 0z";

/// The card's buttons, in order.
pub const BUTTONS: [&str; 3] = ["notice/go", "notice/second", "notice/third"];
/// Where the card's stops are in the Tab order: after the screen's own.
const ORDER: u32 = 900_000;

pub struct Card<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// What the buttons say, the main one first: three at most.
    pub buttons: &'a [&'a str],
}

/// `top` is what already stands there, such as the app's title bar.
pub fn card(scene: &mut Scene, viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, card: &Card<'_>, top: f32) {
    // Across a room its words are read at a glance.
    let size = base(viewport) * if viewport.tv { 1.17 } else { 1.0 };
    let viewport = &stage(viewport);
    let margin = if viewport.tv { size * 3.0 } else { size };
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    // Narrower on a television, where a wide card reaches the title in the middle of the page.
    let widest = if viewport.tv { 17.0 } else { 22.0 };
    let width = (size * widest).min(free - margin * 2.0);
    let inner = width - size * 1.6;
    let title = TextStyle::new(size, theme.text).bold().lines(3);
    let body = TextStyle::new(size * 0.85, theme.text_secondary).lines(2);
    // The bell stands before the title, so that the card says what it is.
    let bell = size * 1.3;
    let beside = bell + size * 0.6;
    let high = text.measure(card.title, &title, inner - beside).height;
    let low = if card.body.is_empty() { 0.0 } else { text.measure(card.body, &body, inner).height + size * 0.2 };
    let button = (size * 2.4).max(44.0);
    // Side by side while each one's words fit, else one under the other, so none is cut.
    let gap = size * 0.5;
    let count = card.buttons.len().clamp(1, BUTTONS.len());
    let each = (inner - gap * (count - 1) as f32) / count as f32;
    let label = |ink| TextStyle::new(size * 0.9, ink).bold().centered().lines(1);
    let plain = label(theme.text);
    let stacked = count > 1
        && card.buttons.iter().take(count).any(|words| text.measure(words, &plain, 10_000.0).width > each - size);
    let rows = if stacked { count as f32 } else { 1.0 };
    let height = size * 1.6 + high + low + size * 0.6 + button * rows + gap * (rows - 1.0);
    let x = if crate::words::mirrored() {
        viewport.insets.left + margin
    } else {
        viewport.size.0 - viewport.insets.right - margin - width
    };
    let at = Rect::new(x, viewport.insets.top + top + margin, width, height);
    let paint = Paint::Box {
        fill: Fill::Solid(theme.card),
        radius: size * 0.8,
        border: Some((1.0, theme.border)),
    };
    let spoken = format!("{}. {}", card.title, card.body);
    scene.push("notice", at, None, paint).access = Some(Access::new(Role::Status, spoken));
    let (left, mut y) = (at.x + size * 0.8, at.y + size * 0.8);
    let paint = Paint::Text { text: card.title.into(), style: title };
    scene.push("notice/title", Rect::new(left + beside, y, inner - beside, high), None, paint);
    let paint = Paint::Icon { name: format!("outline:{BELL}"), color: theme.accent };
    scene.push("notice/bell", Rect::new(left, y, bell, bell), None, paint);
    y += high;
    if !card.body.is_empty() {
        let paint = Paint::Text { text: card.body.into(), style: body };
        scene.push("notice/body", Rect::new(left, y + size * 0.2, inner, low), None, paint);
        y += low;
    }
    y += size * 0.6;
    for (number, (key, words)) in BUTTONS.into_iter().zip(card.buttons.iter().copied()).enumerate() {
        let (fill, ink) = if number == 0 { (theme.accent, theme.on_accent) } else { (raised(theme), theme.text) };
        let rect = if stacked {
            Rect::new(left, y + (button + gap) * number as f32, inner, button)
        } else {
            Rect::new(left + (each + gap) * number as f32, y, each, button)
        };
        let paint = Paint::Box {
            fill: Fill::Solid(fill),
            radius: theme.button_radius(button, viewport.tv),
            border: None,
        };
        let node = scene.push(key, rect, None, paint);
        node.focus = Some(Focus { order: ORDER + number as u32, group: Some("notice".into()) });
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Button, words));
        let style = label(ink);
        let line = Rect::new(rect.x, rect.y + (rect.h - size * 1.2) / 2.0, rect.w, size * 1.2);
        scene.push(&format!("{key}/label"), line, None, Paint::Text { text: words.into(), style });
    }
}

/// How many are unread, on the upper end corner of the bell.
pub fn count(scene: &mut Scene, theme: &Theme, bell: NodeId, unread: i64) {
    let Some(node) = scene.node(bell) else { return };
    let (at, _) = scene.on_screen(node);
    let words = if unread > 99 { "99+".to_owned() } else { unread.to_string() };
    let side = (at.h * 0.42).clamp(14.0, 30.0);
    let width = side + (words.len() as f32 - 1.0) * side * 0.4;
    // On a row of a list the count stands on the row, at its far end; on a bell of its own, on the bell's corner.
    let row = at.w > at.h * 3.5;
    let in_from = if row { side * 0.6 } else { 0.0 };
    // A bell with its name beside it is wider than it is high: the count hangs over the corner, clear of the word.
    let over = !row && at.w > at.h * 1.2;
    let inside = if over { width * 0.65 } else { width };
    let x = if crate::words::mirrored() { at.x + in_from - (width - inside) } else { at.right() - inside - in_from };
    let y = match () {
        () if row => at.y + (at.h - side) / 2.0,
        () if over => (at.y - side * 0.1).max(0.0),
        () => at.y,
    };
    let rect = Rect::new(x, y, width, side);
    let paint = Paint::Box { fill: Fill::Solid(theme.danger), radius: side / 2.0, border: None };
    scene.push("bell/count", rect, None, paint);
    let style = TextStyle::new(side * 0.65, Rgba([255; 4])).bold().centered().lines(1);
    let line = Rect::new(x, y + side * 0.08, width, side * 0.85);
    scene.push("bell/words", line, None, Paint::Text { text: words, style });
    if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == bell)
        && let Some(access) = &mut node.access
    {
        access.label = format!("Notifications, {unread} unread").into();
    }
}
