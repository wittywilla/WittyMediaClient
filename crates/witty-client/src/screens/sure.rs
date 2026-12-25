//! The question that takes the password again: a card in the middle, over the page it was asked on.

use super::*;

/// The fields and buttons of the card. Return in a field goes on to the next, and confirms after the last.
pub const SURE_PASSWORD: &str = "sure/password";
pub const SURE_CODE: &str = "sure/code";
pub const SURE_GO: &str = "sure/go";
pub const SURE_CANCEL: &str = "sure/cancel";

/// What the card shows.
pub struct Sure<'a> {
    pub title: &'a str,
    pub words: &'a str,
    pub password: &'a str,
    pub secrecy: Secrecy,
    /// The code of an authenticator app, once the server wants one.
    pub code: Option<&'a str>,
    pub problem: Option<&'a str>,
    pub busy: bool,
}

/// The card over a scene, which is seen and can't be reached.
pub fn sure(mut under: Scene, viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, ask: &Sure<'_>) -> Scene {
    let size = base(viewport);
    let pad = size * 1.5;
    let (left, wide) = column(viewport, size * 28.0);
    let mut form = Form {
        scene: Scene::new("Sure", viewport.size, theme),
        text,
        x: left + pad,
        width: wide - pad * 2.0,
        y: pad,
        order: 0,
        size,
        corner: theme.button_radius(size * 2.8, viewport.tv),
    };
    form.line("sure/title", ask.title, TextStyle::new(size * 1.35, theme.text).bold().lines(3), Role::Heading);
    form.y += size * 0.6;
    form.line("sure/words", ask.words, TextStyle::new(size * 0.95, theme.text_secondary).lines(5), Role::Text);
    form.y += size;
    let mut fields =
        vec![Field { key: SURE_PASSWORD, label: "Your password", value: ask.password, secrecy: ask.secrecy }];
    if let Some(value) = ask.code {
        fields.push(Field {
            key: SURE_CODE,
            label: "Code from your authenticator app, or a recovery code",
            value,
            secrecy: Secrecy::Open,
        });
    }
    field_rows(&mut form, theme, &fields);
    if let Some(problem) = ask.problem {
        form.line("sure/problem", problem, TextStyle::new(size * 0.95, theme.danger).lines(4), Role::Alert);
        form.y += size * 0.8;
    }
    let each = (form.width - size * 0.8) / 2.0;
    let (first, second) = ((form.x, each), (form.x + each + size * 0.8, each));
    let go = if ask.busy { "Checking…" } else { "Confirm" };
    let focus = form.focus();
    form.button_in(SURE_GO, go, (theme.accent, theme.on_accent), !ask.busy, first, focus);
    let focus = form.focus();
    form.button_in(SURE_CANCEL, "Cancel", (theme.background, theme.text), true, second, focus);
    let height = form.y + size * 2.8 + pad;

    // In the middle of what is free; higher where a keyboard comes up from the foot of the screen.
    let room = viewport.size.1 - viewport.insets.top - viewport.insets.bottom - height;
    let part = if viewport.tv || viewport.size.0 < 600.0 { 0.25 } else { 0.5 };
    let top = viewport.insets.top + (room * part).max(0.0);
    let mut card = form.scene;
    for node in &mut card.nodes {
        node.rect.y += top;
    }

    // A view in the page is drawn by the system over everything, so it would cover the card.
    under
        .nodes
        .retain(|node| !matches!(node.paint, Paint::View { .. }) && !card.nodes.iter().any(|mine| mine.id == node.id));
    for node in &mut under.nodes {
        (node.focus, node.action, node.access) = (None, None, None);
    }
    (under.id, under.title) = (card.id, card.title);
    let shade = Paint::Box { fill: Fill::Solid(Rgba([0, 0, 0, 150])), radius: 0.0, border: None };
    under.push("sure/shade", Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1), None, shade);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    under.push("sure/card", Rect::new(left, top, wide, height), None, paint);
    under.nodes.append(&mut card.nodes);
    under.default_focus = Some(NodeId::of(SURE_PASSWORD));
    under.claim = None;
    under
}
