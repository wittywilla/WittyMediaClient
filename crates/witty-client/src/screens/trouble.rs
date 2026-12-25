//! A page that couldn't be had: what went wrong, and every way on from it.

use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Rect, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

use super::{base, column, message};
use crate::words::tr;

/// Runs the connection check.
const CHECK: &str = "native:connection-check";

/// `words` with Retry and Back, and under them the way home (when this isn't it) and the connection check.
pub fn failed(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, words: &str, deeper: bool) -> Scene {
    let mut scene = message(viewport, theme, text, words, true, true);
    let size = base(viewport);
    let (x, width) = column(viewport, size * 32.0);
    if let Some(top) = scene.node(NodeId::of("message")).map(|node| node.rect.y) {
        let title = tr("This page didn't open");
        let style = TextStyle::new(size * 1.5, theme.text).bold().lines(2).centered();
        let height = text.measure(&title, &style, width).height;
        let place = Rect::new(x, top - height - size * 0.8, width, height);
        let mut access = Access::new(Role::Heading, title.as_str());
        access.level = 1;
        scene.push("failed/title", place, None, Paint::Text { text: title.clone(), style }).access = Some(access);
    }
    let under = scene.nodes.iter().filter(|node| node.action.is_some()).map(|node| node.rect.y + node.rect.h);
    let y = under.fold(viewport.size.1 / 2.0, f32::max) + size;
    let ways: Vec<(&str, &str, &str)> =
        [(deeper, "failed/home", "Back to home", "/"), (true, "failed/check", "Check the connection", CHECK)]
            .into_iter()
            .filter_map(|(there, key, label, to)| there.then_some((key, label, to)))
            .collect();
    let (button, gap) = ((width / 2.0 - size / 2.0).min(size * 13.0), size);
    let bold = TextStyle::new(size, theme.text).bold();
    let stacked = ways.iter().any(|way| text.measure(way.1, &bold, f32::MAX).width > button - size);
    let button = if stacked { width } else { button };
    let across = if stacked { 1 } else { ways.len() };
    // Retry and Back are as wide as the ways under them, so the four stand as two columns.
    let pair: Vec<NodeId> = ["retry", "back"].map(NodeId::of).into();
    if ways.len() == 2 && !stacked {
        let left = x + width / 2.0 - button - gap / 2.0;
        for (at, id) in pair.iter().enumerate() {
            let Some(node) = scene.nodes.iter_mut().find(|node| node.id == *id) else { continue };
            (node.rect.x, node.rect.w) = (left + at as f32 * (button + gap), button);
            let rect = node.rect;
            let label = NodeId::of(&format!("{}/label", ["retry", "back"][at]));
            if let Some(words) = scene.nodes.iter_mut().find(|node| node.id == label) {
                (words.rect.x, words.rect.w) = (rect.x, rect.w);
            }
        }
    }
    let all = across as f32 * button + across.saturating_sub(1) as f32 * gap;
    for (at, (key, label, to)) in ways.into_iter().enumerate() {
        let (column, line) = if stacked { (0, at) } else { (at, 0) };
        let left = x + width / 2.0 - all / 2.0 + column as f32 * (button + gap);
        let rect = Rect::new(left, y + line as f32 * size * 3.4, button, size * 2.6);
        let paint = Paint::Box {
            fill: Fill::Solid(theme.card),
            radius: theme.button_radius(rect.h, viewport.tv),
            border: None,
        };
        let node = scene.push(key, rect, None, paint);
        node.focus = Some(Focus { order: at as u32 + 3, group: None });
        node.action = Some(Action::Navigate(to.into()));
        node.access = Some(Access::new(Role::Button, label));
        let style = TextStyle::new(size, theme.text).bold().lines(1).centered();
        let inside = Rect::new(rect.x, rect.y + size * 0.65, rect.w, size * 1.3);
        scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: label.into(), style });
    }
    scene.default_focus = scene.default_focus.or_else(|| Some(NodeId::of("failed/check")));
    scene
}
