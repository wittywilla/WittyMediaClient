//! The app's own screens for downloads: the list of what is kept, and the choice of a size to keep a title at. Drawn with
//! the same pieces on every system.

use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Range, Rect, Role, Scene, Scroller, TextMeasure,
    TextStyle, Theme,
};
use witty_shell::Viewport;

use super::{Button, Choice, MOST, Snapshot, size_words};
use crate::screens::{Chip, base, chip, column, numbered};

/// Asks the server again, from the offline start.
pub const TRY_AGAIN: &str = "downloads/again";
/// Goes to signing in, from the offline start.
pub const SIGN_IN: &str = "downloads/sign-in";
/// The buttons of the rows: this and the row's number and the button's.
const DO: &str = "downloads/do/";
/// Fetches only on a connection that isn't counted, or on any.
pub const WIFI_ONLY: &str = "downloads/wifi";
/// Removes watched copies by themselves, or doesn't.
pub const REMOVE_WATCHED: &str = "downloads/remove-watched";
/// The sizes on offer.
const PICK: &str = "downloads/pick/";
/// The most sizes one title offers.
pub const MOST_SIZES: usize = 40;
const BUTTONS: usize = 7;

fn buttons() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, DO, MOST * BUTTONS)
}

fn sizes() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PICK, MOST_SIZES)
}

const fn slot(button: Button) -> usize {
    match button {
        Button::Play => 0,
        Button::Pause => 1,
        Button::Resume => 2,
        Button::Cancel => 3,
        Button::Delete => 4,
        Button::Save => 5,
        Button::Stop => 6,
    }
}

/// What a button's name says: which row, and what to do to it.
pub fn button_of(name: &str) -> Option<(usize, Button)> {
    let number: usize = name.strip_prefix(DO)?.parse().ok()?;
    let all = [Button::Play, Button::Pause, Button::Resume, Button::Cancel, Button::Delete, Button::Save, Button::Stop];
    let button = all.get(number % BUTTONS)?;
    Some((number / BUTTONS, *button))
}

/// Which size a button of the choice says.
pub fn size_of(name: &str) -> Option<usize> {
    name.strip_prefix(PICK)?.parse().ok()
}

/// What the list remembers between drawings.
pub struct List {
    pub scrolled: Option<f32>,
    /// Just opened: what the last scene had was another screen's.
    pub fresh: bool,
    pub note: Option<String>,
    /// The downloads the last drawing showed, in order, so that a button acts on the one that was drawn.
    pub ids: Vec<String>,
}

impl Default for List {
    fn default() -> Self {
        Self { scrolled: None, fresh: true, note: None, ids: Vec::new() }
    }
}

/// A title being asked about, for the choice of a size.
pub struct Choosing {
    pub item: String,
    pub offer: Option<super::Offer>,
    pub problem: Option<String>,
    pub scrolled: Option<f32>,
}

/// What the list shows besides the downloads.
pub struct View<'a> {
    pub snapshot: &'a Snapshot,
    /// The server can't be reached: what it said. The list is what the device has, and it can try again.
    pub offline: Option<&'a str>,
    /// What came of the last thing asked.
    pub note: Option<&'a str>,
    pub scrolled: Option<f32>,
    /// Whether there is somewhere to go back to.
    pub back: bool,
}

fn words(
    scene: &mut Scene,
    text: &mut dyn TextMeasure,
    (key, x, y, width): (&str, f32, f32, f32),
    said: &str,
    style: TextStyle,
    role: Role,
    scroller: Option<usize>,
) -> f32 {
    let height = text.measure(said, &style, width).height;
    let paint = Paint::Text { text: said.to_owned(), style };
    scene.push(key, Rect::new(x, y, width, height), scroller, paint).access = Some(Access::new(role, said));
    height
}

/// What is kept: how much room it takes, and each download with what can be done to it.
pub fn downloads(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &View<'_>) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new("Downloads", viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let plain = (theme.card, theme.text);
    let mut order = 0_u32;
    let mut next = |group: &str| {
        order += 1;
        Focus { order, group: Some(group.to_owned()) }
    };
    let top = view.back && crate::screens::back_on_top(viewport);
    let mut y = viewport.insets.top + size * if top { 4.0 } else { 1.0 };
    let mut first = None;

    y += words(
        &mut scene,
        text,
        ("downloads/title", x, y, width),
        "Downloads",
        TextStyle::new(size * 1.4, theme.text).bold().lines(2).centered(),
        Role::Heading,
        None,
    );
    y += size * 0.3;
    let free = view.snapshot.free.map_or(String::new(), |free| format!(" · {} free", size_words(free)));
    let used = format!("{} on this device{free}", size_words(view.snapshot.used));
    y += words(
        &mut scene,
        text,
        ("downloads/used", x, y, width),
        &used,
        TextStyle::new(size * 0.9, theme.text_secondary).lines(2).centered(),
        Role::Text,
        None,
    ) + size * 0.6;
    if view.snapshot.allowed {
        let both = [
            (WIFI_ONLY, "Only on Wi-Fi", view.snapshot.wifi_only),
            (REMOVE_WATCHED, "Remove watched", view.snapshot.remove_watched),
        ];
        for (rect, (key, label, on)) in crate::screens::across(x, y, width, chip_h, gap, 2).zip(both) {
            let button = Chip {
                key,
                words: label,
                spoken: label.into(),
                rect,
                works: true,
                chosen: Some(on),
                group: None,
                focus: next("downloads/choices"),
                scroller: None,
                plain,
            };
            chip(&mut scene, theme, size, button);
        }
        y += chip_h + size * 0.6;
    }

    if let Some(why) = view.offline {
        let kept = if view.snapshot.used > 0 { " What is kept on this device is below." } else { "" };
        let said = format!("{why}{kept}");
        y += words(
            &mut scene,
            text,
            ("downloads/offline", x, y, width),
            &said,
            TextStyle::new(size * 0.95, theme.danger).lines(4),
            Role::Alert,
            None,
        ) + size * 0.5;
        for (rect, (key, label)) in
            crate::screens::across(x, y, width, chip_h, gap, 2).zip([(TRY_AGAIN, "Try again"), (SIGN_IN, "Sign in")])
        {
            first = first.or(Some(key));
            let focus = next("downloads/offline");
            let button = Chip {
                key,
                words: label,
                spoken: label.into(),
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
        y += chip_h + size * 0.8;
    }
    if let Some(note) = view.note {
        y += words(
            &mut scene,
            text,
            ("downloads/note", x, y, width),
            note,
            TextStyle::new(size * 0.95, theme.danger).lines(3),
            Role::Alert,
            None,
        ) + size * 0.5;
    }

    let foot = viewport.size.1 - viewport.insets.bottom - size;
    let bar = if top { foot } else { foot - chip_h };
    if top {
        crate::screens::back_at_top(&mut scene, viewport, theme, size, "downloads/back", true);
        if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of("downloads/back")) {
            node.action = Some(Action::Back);
        }
        first = first.or(Some("downloads/back"));
    } else if view.back {
        let focus = Focus { order: 100_000, group: Some("downloads/bar".to_owned()) };
        let back = Chip {
            key: "downloads/back",
            words: "Back",
            spoken: "Back".into(),
            rect: Rect::new(x, bar, width, chip_h),
            works: true,
            chosen: None,
            group: None,
            focus,
            scroller: None,
            plain,
        };
        // Back is the screen's own way out, as everywhere: the key and the button do the same.
        chip(&mut scene, theme, size, back);
        if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of("downloads/back")) {
            node.action = Some(Action::Back);
        }
        first = first.or(Some("downloads/back"));
    }
    let list = Rect::new(x, y, width, (bar - size * 0.6 - y).max(chip_h));

    let rows = &view.snapshot.rows;
    if rows.is_empty() {
        let said = if view.snapshot.allowed {
            "Nothing is kept on this device yet. Choose Download on a title's page while the server is there, and it comes here."
        } else {
            "Downloads are turned off for this profile."
        };
        words(
            &mut scene,
            text,
            ("downloads/empty", list.x, list.y, list.w),
            said,
            TextStyle::new(size, theme.text_secondary).lines(5).centered(),
            Role::Text,
            None,
        );
        scene.default_focus = first.map(NodeId::of);
        return scene;
    }

    let (pad, between) = (size * 0.7, size * 0.6);
    let inner = list.w - pad * 2.0;
    let title_style = TextStyle::new(size, theme.text).bold().lines(2);
    let line_style = TextStyle::new(size * 0.9, theme.text_secondary).lines(2);
    let bar_h = size * 0.5;
    let heights: Vec<(f32, f32)> = rows
        .iter()
        .map(|row| {
            (text.measure(&row.title, &title_style, inner).height, text.measure(&row.line, &line_style, inner).height)
        })
        .collect();
    let height_of = |at: usize| {
        let bar = if rows[at].progress.is_some() { bar_h + gap } else { 0.0 };
        pad * 2.0 + heights[at].0 + heights[at].1 + size * 0.3 + bar + chip_h
    };
    let content: f32 = (0..rows.len()).map(|at| height_of(at) + between).sum();
    let most = (content - list.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("downloads/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset: view.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut top = 0.0;
    for (at, row) in rows.iter().enumerate() {
        let height = height_of(at);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
        scene.push(&format!("downloads/row/{at}"), Rect::new(0.0, top, list.w, height), scroller, paint).access =
            Some(Access::new(Role::Group, row.title.clone()));
        let mut line = top + pad;
        let said = format!("{}, {}", row.title, row.line);
        let paint = Paint::Text { text: row.title.clone(), style: title_style };
        scene
            .push(&format!("downloads/row/{at}/title"), Rect::new(pad, line, inner, heights[at].0), scroller, paint)
            .access = Some(Access::new(Role::Text, said));
        line += heights[at].0;
        let paint = Paint::Text { text: row.line.clone(), style: line_style };
        scene.push(&format!("downloads/row/{at}/line"), Rect::new(pad, line, inner, heights[at].1), scroller, paint);
        line += heights[at].1 + size * 0.3;
        if let Some(done) = row.progress {
            let track = Rect::new(pad, line, inner, bar_h);
            let paint = Paint::Box { fill: Fill::Solid(theme.border), radius: bar_h / 2.0, border: None };
            let node = scene.push(&format!("downloads/row/{at}/track"), track, scroller, paint);
            node.access = Some(
                Access::new(Role::Progress, format!("{} progress", row.title))
                    .value(format!("{:.0}%", done * 100.0))
                    .range(Range::percent((done * 100.0).round())),
            );
            if done > 0.0 {
                let part = Rect { w: (track.w * done as f32).max(bar_h), ..track };
                let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: bar_h / 2.0, border: None };
                scene.push(&format!("downloads/row/{at}/done"), part, scroller, paint);
            }
            line += bar_h + gap;
        }
        let group = format!("downloads/row/{at}");
        for (rect, button) in crate::screens::across(pad, line, inner, chip_h, gap, row.buttons.len()).zip(&row.buttons)
        {
            let Some(key) = buttons().get(at * BUTTONS + slot(*button)).copied() else { continue };
            first = first.or(Some(key));
            let focus = next(&group);
            let paint = Chip {
                key,
                words: button.words(),
                spoken: format!("{} {}", button.words(), row.title),
                rect,
                works: true,
                chosen: None,
                group: None,
                focus,
                scroller,
                plain,
            };
            chip(&mut scene, theme, size, paint);
        }
        top += height + between;
    }
    scene.default_focus = first.map(NodeId::of);
    scene
}

/// What is shown when a title is about to be kept: its sizes, and how much room there is.
pub struct Sizes<'a> {
    pub title: &'a str,
    /// Asking the server.
    pub loading: bool,
    pub problem: Option<&'a str>,
    pub choices: &'a [Choice],
    /// The choices are what to keep of a show, not sizes.
    pub title_is_show: bool,
    pub free: Option<u64>,
    pub scrolled: Option<f32>,
}

/// The choice of a size to keep a title at.
pub fn sizes_screen(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Sizes<'_>) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 30.0);
    let mut scene = Scene::new("KeepSizes", viewport.size, theme);
    let (chip_h, gap) = (size * 2.8, size * 0.6);
    let mut y = viewport.insets.top + size * 2.0;
    y += words(
        &mut scene,
        text,
        ("sizes/title", x, y, width),
        "Keep on this device",
        TextStyle::new(size * 1.5, theme.text).bold().lines(2).centered(),
        Role::Heading,
        None,
    ) + size * 0.3;
    y += words(
        &mut scene,
        text,
        ("sizes/what", x, y, width),
        view.title,
        TextStyle::new(size, theme.text_secondary).lines(3).centered(),
        Role::Text,
        None,
    ) + size * 0.8;
    let mut order = 0;
    let mut first = None;
    if view.loading {
        y += words(
            &mut scene,
            text,
            ("sizes/loading", x, y, width),
            "Asking the server…",
            TextStyle::new(size, theme.text_secondary),
            Role::Text,
            None,
        ) + size;
    }
    if let Some(problem) = view.problem {
        y += words(
            &mut scene,
            text,
            ("sizes/problem", x, y, width),
            problem,
            TextStyle::new(size, theme.danger).lines(4),
            Role::Alert,
            None,
        ) + size;
    }
    let foot = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let free_h = if view.free.is_some() { size * 2.0 } else { 0.0 };
    let shown = view.choices.len().min(MOST_SIZES);
    let content = shown as f32 * (chip_h + gap);
    let list = Rect::new(x, y, width, content.min((foot - gap - free_h - y).max(chip_h)));
    let scroller = (content > list.h).then(|| {
        scene.scrollers.push(Scroller {
            id: NodeId::of("sizes/list"),
            parent: None,
            viewport: list,
            axis: Axis::Vertical,
            content,
            offset: view.scrolled.unwrap_or(0.0).clamp(0.0, content - list.h),
            margin: size * 0.5,
            reversed: false,
            covers: EVERYTHING,
        });
        scene.scrollers.len() - 1
    });
    for (at, choice) in view.choices.iter().take(MOST_SIZES).enumerate() {
        let Some(key) = sizes().get(at).copied() else { continue };
        let label = match choice.bytes {
            Some(bytes) => format!("{} · {}", choice.label, size_words(bytes)),
            None => choice.label.clone(),
        };
        order += 1;
        first = first.or(Some(key));
        let button = Chip {
            key,
            words: &label,
            spoken: if view.title_is_show { label.clone() } else { format!("Keep {label}") },
            rect: match scroller {
                Some(_) => Rect::new(0.0, at as f32 * (chip_h + gap), width, chip_h),
                None => Rect::new(x, y + at as f32 * (chip_h + gap), width, chip_h),
            },
            works: true,
            chosen: None,
            group: None,
            focus: Focus { order, group: Some("sizes".to_owned()) },
            scroller,
            plain: if at == 0 { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) },
        };
        chip(&mut scene, theme, size, button);
    }
    y += if shown > 0 { list.h + gap } else { 0.0 };
    if let Some(free) = view.free {
        y += size * 0.4;
        words(
            &mut scene,
            text,
            ("sizes/free", x, y, width),
            &format!("{} free on this device", size_words(free)),
            TextStyle::new(size * 0.9, theme.text_secondary).centered(),
            Role::Text,
            None,
        );
    }
    let cancel = Chip {
        key: "sizes/cancel",
        words: "Cancel",
        spoken: "Cancel".into(),
        rect: Rect::new(x, viewport.size.1 - viewport.insets.bottom - size - chip_h, width, chip_h),
        works: true,
        chosen: None,
        group: None,
        focus: Focus { order: 100_000, group: Some("sizes/bar".to_owned()) },
        scroller: None,
        plain: (theme.card, theme.text),
    };
    chip(&mut scene, theme, size, cancel);
    if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of("sizes/cancel")) {
        node.action = Some(Action::Back);
    }
    scene.default_focus = Some(NodeId::of(first.unwrap_or("sizes/cancel")));
    scene
}
