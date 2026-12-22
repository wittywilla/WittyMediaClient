//! The visualizer's controls, drawn from the core's `look::View`: the same boxes, words and icons in the same places as
//! in every other app. A control is one node of the scene, focused and pressed like any other; a slider also has a
//! button at each end, for arrows and OK.

use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Align, Axis, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, Scroller, TextMeasure,
    TextStyle, Theme,
};
use witty_visualizer::core::look::{self, Area, Mark, Tone, View};

use super::numbered;

/// The part of a sheet that scrolls.
pub const SHEET: &str = "viz/sheet";
const AT: &str = "viz/at/";
const LESS: &str = "viz/less/";
const PLUS: &str = "viz/plus/";
/// The most controls a view has: the settings, or all the effects with their hearts.
const MOST: usize = 400;

fn name(prefix: &'static str, table: &'static OnceLock<Vec<&'static str>>, at: usize) -> &'static str {
    numbered(table, prefix, MOST)[at.min(MOST - 1)]
}

fn at_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    name(AT, &NAMES, at)
}

fn less_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    name(LESS, &NAMES, at)
}

fn plus_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    name(PLUS, &NAMES, at)
}

/// The control a name stands for: its place in the view, and -1 or 1 for a slider's ends.
pub fn pressed(name: &str) -> Option<(usize, i32)> {
    [(AT, 0), (LESS, -1), (PLUS, 1)]
        .into_iter()
        .find_map(|(prefix, by)| super::numbered_by(name, prefix).map(|at| (at, by)))
}

fn colour(theme: &Theme, tone: Tone) -> Rgba {
    if let Some([r, g, b, a]) = tone.fixed() {
        return Rgba([r, g, b, a]);
    }
    match tone {
        Tone::Surface => theme.card,
        Tone::Card => theme.background,
        Tone::Line => theme.border,
        Tone::TextSoft => theme.text_secondary,
        Tone::Accent | Tone::AccentText => theme.accent,
        Tone::OnAccent => theme.on_accent,
        Tone::Danger => theme.danger,
        // The tones over the picture have their own colours, above.
        _ => theme.text,
    }
}

fn scene_rect(rect: look::Rect) -> Rect {
    Rect::new(rect.x, rect.y, rect.w, rect.h)
}

fn role(of: look::Role) -> Role {
    match of {
        look::Role::None => Role::Group,
        look::Role::Button => Role::Button,
        look::Role::Switch => Role::Switch,
        look::Role::Radio => Role::Radio,
        look::Role::Slider => Role::Slider,
        look::Role::Heading => Role::Heading,
        look::Role::Text => Role::Text,
        look::Role::Alert => Role::Alert,
    }
}

/// Puts the view over what is in the scene. `unit` is the size of body text, `scrolled` how far the sheet is. While a
/// sheet or a card is up, nothing under it can be reached.
pub fn draw(scene: &mut Scene, theme: &Theme, text: &mut dyn TextMeasure, view: &View, unit: f32, scrolled: f32) {
    let modal = view.sheet.is_some();
    if modal {
        for node in &mut scene.nodes {
            (node.focus, node.action) = (None, None);
        }
    }
    let body = view.sheet.as_ref().filter(|_| view.nodes.iter().any(|node| node.area == Area::Body)).map(|sheet| {
        scene.scrollers.push(Scroller {
            id: NodeId::of(SHEET),
            parent: None,
            viewport: scene_rect(sheet.body),
            axis: Axis::Vertical,
            content: sheet.content,
            offset: scrolled.clamp(0.0, (sheet.content - sheet.body.h).max(0.0)),
            margin: unit,
            reversed: false,
            covers: witty_scene::EVERYTHING,
        });
        scene.scrollers.len() - 1
    });
    // The player's own controls stay, so these do too: a remote can always go to them.
    for (at, node) in view.nodes.iter().enumerate() {
        let scroller = body.filter(|_| node.area == Area::Body);
        for (part, mark) in node.marks.iter().enumerate() {
            let key = format!("viz/{}/{part}", node.key);
            match mark {
                Mark::Box { rect, fill, radius, line } => {
                    let paint = Paint::Box {
                        fill: Fill::Solid(colour(theme, *fill)),
                        radius: *radius,
                        border: line.map(|line| (unit / 16.0, colour(theme, line))),
                    };
                    scene.push(&key, scene_rect(*rect), scroller, paint);
                }
                Mark::Text { rect, words, size, bold, align, tone, lines } => {
                    let words = words.text();
                    let mut style = TextStyle::new(*size, colour(theme, *tone)).lines(*lines as usize);
                    style.line = size * 1.35;
                    if *bold {
                        style.weight = 600;
                    }
                    style.align = match align {
                        look::Align::Start => Align::Start,
                        look::Align::Centre => Align::Center,
                        look::Align::End => Align::Right,
                    };
                    let high = text.measure(&words, &style, rect.w).height.min(rect.h.max(style.line));
                    let place = Rect::new(rect.x, rect.y + (rect.h - high) / 2.0, rect.w, high);
                    scene.push(&key, place, scroller, Paint::Text { text: words, style });
                }
                Mark::Icon { rect, icon, tone } => {
                    let paint = Paint::Icon { name: format!("outline:{}", icon.path), color: colour(theme, *tone) };
                    scene.push(&key, scene_rect(*rect), scroller, paint);
                }
            }
        }
        let label = node.label.text();
        if node.role == look::Role::None || label.is_empty() {
            continue;
        }
        let live =
            node.command.is_some() && !node.disabled && (!modal || matches!(node.area, Area::Sheet | Area::Body));
        let mut access = Access::new(role(node.role), label.clone()).disabled(node.disabled);
        if let Some(value) = &node.value {
            access = access.value(value.text());
        }
        if let Some(on) = node.checked {
            access = access.checked(on);
        }
        access.expanded = node.expanded;
        if let Some(range) = node.range {
            access = access.range(Range { min: range.min, max: range.max, now: range.now, step: Some(range.step) });
        }
        let rect = scene_rect(node.rect);
        let order = 200 + at as u32 * 3;
        let group = (!modal).then(|| "viz/controls".to_owned());
        let drawn = scene.push(&format!("viz/{}", node.key), rect, scroller, Paint::None);
        drawn.access = Some(access);
        // A slider's ends move it; the slider itself only says where it is.
        if live && node.range.is_none() {
            drawn.focus = Some(Focus { order, group: group.clone() });
            drawn.action = Some(Action::App(at_name(at)));
        }
        if live && node.range.is_some() {
            let side = rect.h.min(rect.w / 4.0);
            let ends = [(less_name(at), rect.x, "Less"), (plus_name(at), rect.right() - side, "More")];
            for (step, (key, x, words)) in (1..).zip(ends) {
                let end = scene.push(key, Rect::new(x, rect.y, side, rect.h), scroller, Paint::None);
                end.focus = Some(Focus { order: order + step, group: group.clone() });
                end.action = Some(Action::App(key));
                end.access = Some(Access::new(Role::Button, format!("{words}: {label}")));
            }
        }
    }
    if modal {
        scene.default_focus =
            view.focus.as_deref().or_else(|| view.first()).map(|key| NodeId::of(&format!("viz/{key}")));
    }
}
