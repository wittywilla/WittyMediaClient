//! The server's notice `to-do` on Home, as one slim line under the billboard instead of the page's tall card: what there
//! is to do, cut where it doesn't fit, and its button. The page draws the card; this draws the line over its place and
//! brings what is under it up.

use witty_scene::{Fill, NodeId, Paint, Rect, Scene, TextMeasure, TextStyle, Theme, When};

/// The notice's ID in the server's page.
pub const NOTICE: &str = "to-do";

/// What the notice says.
pub struct Words<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub button: &'a str,
}

/// Redraws the card of the notice as the line. A card without a button is left as the page drew it.
pub fn slim(scene: &mut Scene, theme: &Theme, text: &mut dyn TextMeasure, scale: f32, words: &Words<'_>) {
    let id = NodeId::of(&format!("{NOTICE}#button"));
    let Some(button) = scene.node(id) else { return };
    let (at, scroller) = (button.rect, button.scroller);
    // The card's ground is the smallest box that the button stands well inside of.
    let ground = scene
        .nodes
        .iter()
        .filter(|node| node.scroller == scroller && node.when == When::Always)
        .filter(|node| matches!(node.paint, Paint::Box { .. }))
        .map(|node| node.rect)
        .filter(|rect| rect.x <= at.x && rect.y <= at.y && rect.right() >= at.right() && rect.bottom() >= at.bottom())
        .filter(|rect| rect.w > at.w + 8.0 && rect.h > at.h + 8.0)
        .min_by(|one, other| (one.w * one.h).total_cmp(&(other.w * other.h)));
    let Some(ground) = ground else { return };
    let line = Rect::new(ground.x, ground.y, ground.w, 48.0 * scale);
    if ground.h <= line.h {
        return;
    }
    let Some(found) = scene.nodes.iter().position(|node| node.id == id) else { return };
    let mut press = scene.nodes.remove(found);
    let saved = ground.h - line.h;
    scene.nodes.retain(|node| {
        let (x, y) = (node.rect.x + node.rect.w / 2.0, node.rect.y + node.rect.h / 2.0);
        node.scroller != scroller || x < ground.x || x > ground.right() || y < ground.y || y > ground.bottom()
    });
    for node in &mut scene.nodes {
        if node.scroller == scroller && node.rect.y >= ground.bottom() - 1.0 {
            node.rect.y -= saved;
        }
    }
    if let Some(page) = scroller {
        for row in &mut scene.scrollers {
            if row.parent == Some(page) && row.viewport.y >= ground.bottom() - 1.0 {
                row.viewport.y -= saved;
            }
        }
        if let Some(page) = scene.scrollers.get_mut(page) {
            page.content -= saved;
            page.offset = page.offset.min((page.content - page.viewport.h).max(0.0));
        }
    }

    let (size, pad) = (14.0 * scale, 12.0 * scale);
    let radius = 10.0 * scale;
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, theme.border)) };
    scene.push("to-do/line", line, scroller, paint);

    let strong = TextStyle::new(size, theme.text).bold().lines(1);
    let soft = TextStyle::new(size, theme.text_secondary).lines(1);
    let wide = (text.measure(words.button, &strong, 10_000.0).width + 24.0 * scale).min(line.w / 2.0);
    let button = Rect::new(line.right() - 4.0 * scale - wide, line.y + 4.0 * scale, wide, 40.0 * scale);
    let (high, mut x) = (size * 1.3, line.x + pad);
    let room = (button.x - pad - x).max(0.0);
    let y = line.y + (line.h - high) / 2.0;
    let title = if words.title.is_empty() { 0.0 } else { text.measure(words.title, &strong, 10_000.0).width.min(room) };
    if title > 0.0 {
        let paint = Paint::Text { text: words.title.to_owned(), style: strong };
        scene.push("to-do/title", Rect::new(x, y, title + 1.0, high), scroller, paint);
        x += title + 8.0 * scale;
    }
    let left = button.x - pad - x;
    if left > size * 2.0 {
        let paint = Paint::Text { text: words.text.to_owned(), style: soft };
        scene.push("to-do/text", Rect::new(x, y, left, high), scroller, paint);
    }
    // The words are read whole, however much of them is seen.
    let said = [words.title, words.text].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(". ");
    let spoken = scene.push("to-do/said", line, scroller, Paint::None);
    spoken.access = Some(witty_scene::Access::new(witty_scene::Role::Text, said));

    press.rect = button;
    press.paint = Paint::Box { fill: Fill::Solid(theme.accent), radius, border: None };
    scene.nodes.push(press);
    let label = TextStyle::new(size, theme.on_accent).bold().centered().lines(1);
    let inside = Rect::new(button.x, button.y + (button.h - high) / 2.0, button.w, high);
    let paint = Paint::Text { text: words.button.to_owned(), style: label };
    scene.push("to-do/label", inside, scroller, paint);
    let ring = Paint::Box { fill: Fill::Solid(witty_scene::Rgba([0; 4])), radius, border: Some((3.0, theme.text)) };
    scene.push("to-do/ring", button, scroller, ring).when = When::Focused(id);
}
