//! How the disc player looks: layers over the picture, the controls, the remote in its three styles, the small player in
//! a page's corner, and the disc going in. All of it is drawn from plain values, the same on every system.

use witty_scene::{
    Access, Action, Align, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, TextStyle, Theme,
};
use witty_shell::Viewport;

use super::remote::Key;
use super::sound::LONG;
use crate::screens::{self, Pill, View as Marks, WHITE, base, black, clock, pill};

pub const PICTURE: &str = "disc/picture";
pub const BACK: &str = "disc/back";
pub const SETTINGS: &str = "disc/settings";
pub const FULLSCREEN: &str = "disc/fullscreen";
pub const REMOTE: &str = "disc/remote";
pub const PAGE: &str = "disc/remote/page";
pub const FLAT: &str = "disc/3d/off";
pub const TITLE_MENU: &str = "disc/title-menu";
pub const MENU: &str = "disc/menu";
pub const FILM: &str = "disc/film";
pub const RESUME: &str = "disc/resume";
pub const ONWARD: &str = "disc/onward";
pub const PLAY: &str = "disc/play";
pub const PREVIOUS: &str = "disc/previous";
pub const NEXT: &str = "disc/next";
pub const REWIND: &str = "disc/rewind";
pub const FORWARD: &str = "disc/forward";
pub const AUDIO: &str = "disc/audio";
pub const SUBTITLES: &str = "disc/subtitles";
pub const ANGLE: &str = "disc/angle";
pub const CHAPTERS: &str = "disc/chapters";
pub const TITLES: &str = "disc/titles";
pub const AGAIN: &str = "disc/again";
pub const SKIP_INSERT: &str = "disc/insert/skip";
pub const OPEN: &str = "disc/open";
pub const STOP: &str = "disc/stop";
pub const PANEL_CLOSE: &str = "disc/panel/close";
/// Passes a Java disc's opening clip, with the disc's own key.
pub const PASS: &str = "disc/pass";
pub const HUSH: &str = "disc/hush";

/// The order things are reached in: the menu's buttons first, by their place, then the controls from the top.
const TOP: u32 = 1000;
const BAR_ABOVE: u32 = 1100;
const TIMELINE: u32 = 1200;
const FOOT: u32 = 1300;
const BAR_BELOW: u32 = 1400;
const CARD: u32 = 1500;

/// One button, before it has a place.
pub struct Press {
    pub key: &'static str,
    pub words: String,
    pub spoken: String,
    pub works: bool,
    pub main: bool,
}

impl Press {
    pub fn new(key: &'static str, words: impl Into<String>, spoken: impl Into<String>) -> Self {
        Self { key, words: words.into(), spoken: spoken.into(), works: true, main: false }
    }

    pub const fn main(mut self) -> Self {
        self.main = true;
        self
    }

    pub const fn works(mut self, works: bool) -> Self {
        self.works = works;
        self
    }

    fn wide(&self, size: f32) -> f32 {
        (self.words.chars().count() as f32 * size * 0.62 + size * 1.6).max(size * 3.2)
    }
}

/// How the rows of a group of buttons are filled: each row holds as many as fit.
fn rows(presses: &[Press], size: f32, room: f32) -> Vec<Vec<(usize, f32)>> {
    let gap = size * 0.6;
    let mut rows: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut used = 0.0;
    for (at, press) in presses.iter().enumerate() {
        let wide = press.wide(size).min(room);
        match rows.last_mut() {
            Some(row) if used + gap + wide <= room => {
                used += gap + wide;
                row.push((at, wide));
            }
            _ => {
                used = wide;
                rows.push(vec![(at, wide)]);
            }
        }
    }
    rows
}

/// Draws buttons in rows whose foot is at `bottom`, and says where their top is.
#[expect(clippy::too_many_arguments, reason = "a place, a look and an order, each used once")]
fn flow(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    (left, right): (f32, f32),
    bottom: f32,
    presses: &[Press],
    mut order: u32,
    on_card: bool,
) -> f32 {
    let (tall, gap) = (size * 2.8, size * 0.6);
    let rows = rows(presses, size, right - left);
    let top = bottom - rows.len() as f32 * (tall + gap) + gap;
    let group = order;
    for (line, row) in rows.iter().enumerate() {
        let mut x = left;
        for (at, wide) in row {
            let press = &presses[*at];
            let rect = Rect::new(x, top + line as f32 * (tall + gap), *wide, tall);
            draw(scene, theme, size, press, rect, order, &format!("disc/row/{group}/{line}"), on_card);
            order += 1;
            x += wide + gap;
        }
    }
    top
}

#[expect(clippy::too_many_arguments, reason = "a place, a look and an order, each used once")]
fn draw(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    press: &Press,
    rect: Rect,
    order: u32,
    group: &str,
    on_card: bool,
) {
    let (fill, color) = match (press.main, on_card) {
        (true, _) => (theme.accent, theme.on_accent),
        (false, true) => (theme.background, theme.text),
        (false, false) => (black(150), WHITE),
    };
    let button = Pill {
        off: !press.works,
        key: press.key,
        words: &press.words,
        spoken: &press.spoken,
        rect,
        action: Action::App(press.key),
        fill,
        color,
        focus: Some(Focus { order, group: Some(group.to_owned()) }),
    };
    pill(scene, size, button);
}

/// A picture over the film.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub url: String,
    pub rect: Rect,
}

pub fn layers(scene: &mut Scene, layers: &[Layer]) {
    for (at, layer) in layers.iter().enumerate() {
        let paint = Paint::Image { url: layer.url.clone(), fill: true, radius: 0.0, placeholder: Rgba::TRANSPARENT };
        scene.push(&format!("disc/layer/{at}"), layer.rect, None, paint);
    }
}

/// A line of a disc's subtitles that is words, not a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub text: String,
    pub rect: Rect,
    pub size: f32,
    pub color: Rgba,
    /// Around the letters. Without one they have a shadow.
    pub outline: Option<Rgba>,
    pub align: Align,
    /// 1: at the top of its place, 2: in the middle, 3: at its foot.
    pub down: i64,
    pub bold: bool,
    pub italic: bool,
}

pub fn words(scene: &mut Scene, lines: &[Words]) {
    for (at, line) in lines.iter().enumerate() {
        let count = line.text.lines().count().max(1);
        let high = line.size * 1.25 * count as f32;
        let y = match line.down {
            1 => line.rect.y,
            2 => line.rect.y + (line.rect.h - high) / 2.0,
            _ => line.rect.bottom() - high,
        };
        let edge = (line.size * 0.055).max(1.0);
        let around = match line.outline {
            Some(color) => {
                let offsets = [(-edge, -edge), (edge, -edge), (-edge, edge), (edge, edge)];
                offsets.map(|(x, y)| (x, y, color)).to_vec()
            }
            None => vec![(edge, edge, black(200)), (edge * 2.0, edge * 2.0, black(110))],
        };
        let copies = around.into_iter().chain([(0.0, 0.0, line.color)]);
        for (copy, (dx, dy, color)) in copies.enumerate() {
            for (row, text) in line.text.lines().enumerate() {
                let mut style = TextStyle::new(line.size, color);
                style.align = line.align;
                style.italic = line.italic;
                if line.bold {
                    style = style.bold();
                }
                let rect =
                    Rect::new(line.rect.x + dx, y + dy + row as f32 * line.size * 1.25, line.rect.w, line.size * 1.25);
                let paint = Paint::Text { text: text.to_owned(), style };
                scene.push(&format!("disc/words/{at}/{copy}/{row}"), rect, None, paint);
            }
        }
    }
}

/// The line of time under a film.
pub struct Timeline<'a> {
    pub position: f64,
    pub duration: f64,
    /// Where each scene begins, in parts of the whole. Empty when they aren't to be marked.
    pub ticks: Vec<f32>,
    pub scene: Option<&'a str>,
}

/// The controls over the picture.
pub struct Controls<'a> {
    pub heading: &'a str,
    pub line: &'a str,
    /// 3D is on, in these words.
    pub three_d: Option<&'static str>,
    pub top: Vec<Press>,
    pub timeline: Option<Timeline<'a>>,
    pub foot: Vec<Press>,
    pub hint: &'static str,
    /// The remote's keys, when it is a strip above or below the timeline.
    pub bar: Option<(bool, Vec<Press>)>,
}

/// What stands over a disc's Java menu, whose picture is the disc's: nothing at its foot, and each thing on a dark ground
/// of its own, as the picture under it can be any colour.
pub struct OverMenu<'a> {
    pub heading: &'a str,
    pub line: &'a str,
    /// What stands along the top after Back and the name, and whether all that is up.
    pub top: Vec<Press>,
    pub up: bool,
    /// The menu hasn't come yet, in these words, and what can be done meanwhile.
    pub starting: Option<&'static str>,
    pub meanwhile: Vec<Press>,
    /// The disc's arrows and OK for a pointer or a finger: up, left, OK, right and down. They show with the controls, or
    /// always where they stand beside the picture.
    pub pad: Option<[Press; 5]>,
}

/// Draws that, over a disc's `picture`.
pub fn over_menu(scene: &mut Scene, viewport: &Viewport, theme: &Theme, picture: Rect, shown: &OverMenu<'_>) {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let (left, right) = (size * 2.0 + inset.left, width - size * 2.0 - inset.right);
    let (tall, gap) = (size * 2.8, size * 0.8);
    let ground = || Paint::Box { fill: Fill::Solid(black(170)), radius: size * 0.6, border: None };

    let top = size * 1.4 + inset.top;
    let back = Press::new(BACK, "Back", "Back");
    let name_x = left + back.wide(size) + gap;
    let across: f32 = shown.top.iter().map(|press| press.wide(size) + gap).sum();
    let beside = right - name_x - across > size * 12.0;
    if shown.up {
        draw(scene, theme, size, &back, Rect::new(left, top, back.wide(size), tall), TOP, "disc/top", false);
        let room = if beside { right - across } else { right } - name_x;
        let long = shown.heading.chars().count().max(shown.line.chars().count());
        let name = Rect::new(name_x, top, (long as f32 * size * 0.64 + size * 1.6).min(room), tall);
        scene.push("disc/name", name, None, ground());
        let inside = Rect::new(name.x + size * 0.8, name.y + size * 0.15, name.w - size * 1.6, size * 1.4);
        let style = TextStyle::new(size * 1.05, WHITE).bold();
        let paint = Paint::Text { text: shown.heading.to_owned(), style };
        scene.push("disc/heading", inside, None, paint).access = Some(Access::new(Role::Heading, shown.heading));
        let under = Rect::new(inside.x, inside.y + size * 1.4, inside.w, size * 1.1);
        let paint = Paint::Text { text: shown.line.to_owned(), style: TextStyle::new(size * 0.8, WHITE) };
        scene.push("disc/line", under, None, paint).access = Some(Access::new(Role::Text, shown.line));
        let y = if beside { top } else { top + tall + gap };
        let mut x = right - across + gap;
        for (at, press) in shown.top.iter().enumerate() {
            let rect = Rect::new(x, y, press.wide(size), tall);
            draw(scene, theme, size, press, rect, TOP + 1 + at as u32, "disc/top", false);
            x += rect.w + gap;
        }
    }

    // It stays where it is when the top is put away, so nothing moves under a finger.
    let mut lowest = top + (tall + gap) * if beside { 1.0 } else { 2.0 };
    if shown.starting.is_some() || !shown.meanwhile.is_empty() {
        let pad = size * 0.6;
        let words = shown.starting.map_or(0.0, |words| words.chars().count() as f32 * size * 0.56 + size);
        let buttons: f32 = shown.meanwhile.iter().map(|press| press.wide(size) + gap).sum::<f32>() - gap;
        let buttons = buttons.max(0.0);
        let one_line = words + buttons + pad * 2.0 <= right - left;
        let (wide, high) = if one_line { (words + buttons, tall) } else { (words.max(buttons), tall * 2.0) };
        let card = Rect::new(right - wide - pad * 2.0, lowest, wide + pad * 2.0, high + pad * 2.0);
        scene.push("disc/starting", card, None, ground());
        if let Some(said) = shown.starting {
            let rect =
                Rect::new(card.x + pad + size * 0.4, card.y + pad + (tall - size * 1.3) / 2.0, words, size * 1.3);
            let paint = Paint::Text { text: said.to_owned(), style: TextStyle::new(size, WHITE) };
            scene.push("disc/starting/words", rect, None, paint).access = Some(Access::new(Role::Status, said));
        }
        let mut x = card.right() - pad - buttons;
        for (at, press) in shown.meanwhile.iter().enumerate() {
            let rect = Rect::new(x, card.bottom() - pad - tall, press.wide(size), tall);
            draw(scene, theme, size, press, rect, TOP + 60 + at as u32, "disc/starting", true);
            x += rect.w + gap;
        }
        lowest = card.bottom() + gap;
    }

    let Some(keys) = &shown.pad else { return };
    // No smaller than a finger needs, wherever it is.
    let key = tall.max(48.0);
    let (beside_picture, place) = pad_place(viewport, picture, key * 3.0, size, lowest);
    if !shown.up && !beside_picture {
        return;
    }
    for (press, (column, row)) in keys.iter().zip([(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (1.0, 2.0)]) {
        let rect = Rect::new(place.x + column * key, place.y + row * key, key - 2.0, key - 2.0);
        // No stop for the keyboard, whose arrows are the disc's already.
        let (fill, color) = (black(170), WHITE);
        let (action, focus) = (Action::App(press.key), None);
        let (words, spoken) = (press.words.as_str(), press.spoken.as_str());
        pill(scene, size, Pill { off: false, key: press.key, words, spoken, rect, action, fill, color, focus });
    }
}

/// Where the disc's arrows stand: under the picture where the window has room there, as a phone held upright does, and at
/// its right edge otherwise. Also says whether that is beside the picture.
fn pad_place(viewport: &Viewport, picture: Rect, side: f32, size: f32, lowest: f32) -> (bool, Rect) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let foot = height - inset.bottom;
    let below = foot - picture.bottom();
    if below >= side + size * 2.0 {
        let y = picture.bottom() + (below - side) / 2.0;
        return (true, Rect::new((width - side) / 2.0, y, side, side));
    }
    let y = ((height - side) / 2.0).max(lowest).min(foot - side - size * 0.5);
    (false, Rect::new(width - inset.right - size - side, y, side, side))
}

/// Draws them, and says where the lowest part of the picture they leave free ends.
pub fn controls(scene: &mut Scene, viewport: &Viewport, theme: &Theme, shown: &Controls<'_>) -> f32 {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let (left, right) = (size * 2.0 + inset.left, width - size * 2.0 - inset.right);
    let (tall, gap) = (size * 2.8, size * 0.8);

    let shade = |from, to| Paint::Box { fill: Fill::Vertical(from, to), radius: 0.0, border: None };
    scene.push("shade/top", Rect::new(0.0, 0.0, width, size * 11.0), None, shade(black(190), black(0)));
    let ground = scene.nodes.len();

    // Back on the left, what plays beside it, and the rest on the right: under each other where the window is narrow.
    let top = size * 1.4 + inset.top;
    let back = Press::new(BACK, "Back", "Back");
    let back_w = back.wide(size);
    draw(scene, theme, size, &back, Rect::new(left, top, back_w, tall), TOP, "disc/top", false);
    let across: f32 = shown.top.iter().map(|press| press.wide(size) + gap).sum();
    let beside = right - left - back_w - gap - across > size * 12.0;
    let edge = if beside { right - across } else { right };
    let title = Rect::new(left + back_w + gap, top, edge - left - back_w - gap, tall);
    let style = TextStyle::new(size * 1.05, WHITE).bold();
    let rect = Rect { h: size * 1.4, ..title };
    scene.push("disc/heading", rect, None, Paint::Text { text: shown.heading.to_owned(), style }).access =
        Some(Access::new(Role::Heading, shown.heading));
    let style = TextStyle::new(size * 0.8, WHITE.with_opacity(0.8));
    let rect = Rect::new(title.x, title.y + size * 1.5, title.w, size * 1.1);
    scene.push("disc/line", rect, None, Paint::Text { text: shown.line.to_owned(), style }).access =
        Some(Access::new(Role::Text, shown.line));
    let mut y = top;
    if beside {
        let mut x = edge + gap;
        for (at, press) in shown.top.iter().enumerate() {
            let wide = press.wide(size);
            draw(scene, theme, size, press, Rect::new(x, y, wide, tall), TOP + 1 + at as u32, "disc/top", false);
            x += wide + gap;
        }
    } else if !shown.top.is_empty() {
        let lines = rows(&shown.top, size, right - left).len() as f32;
        let foot = top + tall + lines * (tall + size * 0.6);
        flow(scene, theme, size, (left, right), foot, &shown.top, TOP + 1, false);
        y = foot - tall;
    }
    if let Some(mode) = shown.three_d {
        let y = y + tall + size * 0.5;
        let words = format!("3D: {mode}");
        let wide = words.chars().count() as f32 * size * 0.6 + size * 1.6;
        let chip = Rect::new(left, y, wide, tall);
        let paint = Paint::Box { fill: Fill::Solid(black(150)), radius: tall / 2.0, border: Some((1.0, theme.accent)) };
        scene.push("disc/3d", chip, None, paint).access = Some(Access::new(Role::Text, format!("3D on: {mode}")));
        let style = TextStyle::new(size, WHITE).centered();
        let inside = Rect::new(chip.x, chip.y + (tall - size * 1.3) / 2.0, chip.w, size * 1.3);
        scene.push("disc/3d/words", inside, None, Paint::Text { text: words, style });
        let off = Press::new(FLAT, "Turn off", "Turn 3D off");
        let rect = Rect::new(chip.right() + size * 0.5, y, off.wide(size), tall);
        draw(scene, theme, size, &off, rect, TOP + 50, "disc/top/3d", false);
    }

    // From the foot up.
    let mut bottom = height - inset.bottom - size * 1.6;
    let small = size * 0.85;
    if let Some((true, keys)) = &shown.bar {
        bottom = flow(scene, theme, small, (left, right), bottom, keys, BAR_BELOW, false) - gap;
    }
    if !shown.foot.is_empty() {
        bottom = flow(scene, theme, size, (left, right), bottom, &shown.foot, FOOT, false) - gap;
    }
    if !shown.hint.is_empty() {
        let rect = Rect::new(left, bottom - size * 1.2, right - left, size * 1.2);
        let style = TextStyle::new(size * 0.85, WHITE.with_opacity(0.85));
        scene.push("disc/hint", rect, None, Paint::Text { text: shown.hint.into(), style }).access =
            Some(Access::new(Role::Text, shown.hint));
        bottom = rect.y - gap;
    }
    if let Some(time) = &shown.timeline {
        let track = Rect::new(left, bottom - size * 0.9, right - left, 6.0);
        timeline(scene, theme, size, track, time);
        bottom = track.y - size * 2.4 - gap;
    }
    if let Some((false, keys)) = &shown.bar {
        bottom = flow(scene, theme, small, (left, right), bottom, keys, BAR_ABOVE, false) - gap;
    }
    let from = bottom - size * 2.0;
    scene.push("shade", Rect::new(0.0, from, width, height - from), None, shade(black(0), black(220)));
    // The shade is only as high as what stands on it, which is known last, and it goes under it.
    if let Some(shade) = scene.nodes.pop() {
        scene.nodes.insert(ground, shade);
    }
    bottom
}

fn timeline(scene: &mut Scene, theme: &Theme, size: f32, track: Rect, time: &Timeline<'_>) {
    let half = track.w / 2.0;
    let line = track.y - size * 2.0;
    let gone = clock(time.position);
    let paint = Paint::Text { text: gone.clone(), style: TextStyle::new(size, WHITE) };
    scene.push("time", Rect::new(track.x, line, half, size * 1.3), None, paint).access =
        Some(Access::new(Role::Text, gone.as_str()));
    let left = format!("−{}", clock((time.duration - time.position).max(0.0)));
    let mut style = TextStyle::new(size, WHITE);
    style.align = Align::Right;
    scene
        .push(
            "remaining",
            Rect::new(track.x + half, line, half, size * 1.3),
            None,
            Paint::Text { text: left.clone(), style },
        )
        .access = Some(Access::new(Role::Text, format!("{left} left")));
    let mut said = format!("{gone} of {}", clock(time.duration));
    if let Some(name) = time.scene {
        said = format!("{said}, {name}");
    }
    let range = Range::new(0.0, time.duration, time.position.clamp(0.0, time.duration));
    let part = (time.position / time.duration.max(0.001)).clamp(0.0, 1.0) as f32;
    screens::seek_bar(scene, theme, track, part, (said, range), size);
    if let Some(focus) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of("seek")).map(|n| &mut n.focus) {
        *focus = Some(Focus { order: TIMELINE, group: None });
    }
    screens::marks(scene, theme, track, &Marks { ticks: time.ticks.clone(), ..Marks::default() });
}

/// Words in the middle of the picture, with what can be done about them.
pub fn notice(scene: &mut Scene, viewport: &Viewport, theme: &Theme, words: &str, bad: bool, presses: &[Press]) {
    let size = base(viewport);
    let (left, wide) = screens::column(viewport, size * 30.0);
    let lines = (words.chars().count() as f32 * size * 0.56 / (wide - size * 3.0)).ceil().clamp(1.0, 6.0);
    let inner = (left + size * 1.5, left + wide - size * 1.5);
    let rows = rows(presses, size, inner.1 - inner.0).len() as f32;
    let high = size * 3.0 + lines * size * 1.4 + if rows > 0.0 { rows * size * 3.4 + size } else { 0.0 };
    let card = Rect::new(left, (viewport.size.1 - high) / 2.0, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let role = if bad { Role::Alert } else { Role::Status };
    scene.push("disc/notice", card, None, paint).access = Some(Access::new(role, words));
    let style = TextStyle::new(size, theme.text).lines(6).centered();
    let rect = Rect::new(inner.0, card.y + size * 1.5, inner.1 - inner.0, lines * size * 1.4);
    scene.push("disc/notice/words", rect, None, Paint::Text { text: words.to_owned(), style });
    if let Some(first) = presses.first() {
        flow(scene, theme, size, inner, card.bottom() - size * 1.5, presses, CARD, true);
        scene.default_focus = Some(NodeId::of(first.key));
    }
}

/// A few words for a moment, near the top of the picture.
pub fn passing(scene: &mut Scene, viewport: &Viewport, theme: &Theme, words: &str) {
    screens::toast(scene, viewport, theme, words, false);
}

/// Where the keys of the remote's first page stand, in columns and rows of its card.
const CROSS: [(usize, usize); 19] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (0, 1),
    (1, 1),
    (0, 2),
    (1, 2),
    (2, 2),
    (1, 3),
    (0, 4),
    (1, 4),
    (2, 4),
    (0, 5),
    (0, 6),
    (1, 5),
    (1, 6),
    (1, 7),
    (2, 6),
    (2, 5),
];
const DOWN: usize = 8;

/// Where a key of a page stands. The numbers are three across, with 0 in the middle, and the colours under them.
fn stands(second: bool, at: usize) -> (usize, usize) {
    match (second, at) {
        (false, _) => CROSS.get(at).copied().unwrap_or((0, 0)),
        (true, 0..9) => (at % 3, at / 3),
        (true, 9) => (1, 3),
        (true, 10) => (0, 4),
        (true, 11) => (2, 4),
        (true, 12) => (0, 5),
        (true, _) => (2, 5),
    }
}

/// Whether the remote's card stands over this much of the window's foot at its full size.
pub fn card_fits(viewport: &Viewport, foot: f32) -> bool {
    let inset = viewport.insets;
    viewport.size.1 - inset.top - inset.bottom - foot >= base(viewport) * (DOWN as f32 * 3.0 + 1.2 + 1.6 + 2.0)
}

/// The remote as a card at the side of the window. `keys` are those of the page that is up, and says what they were made
/// of; the last two turn the page and put the card away. `foot` is how much of the window's foot isn't free.
pub fn card(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    keys: &[(Key, Press)],
    (second, note): (bool, Option<&'static str>),
    foot: f32,
) -> Vec<NodeId> {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let size = base(viewport);
    let room = height - inset.top - inset.bottom - foot - size * 2.0;
    let across = width - inset.left - inset.right - size * 2.0;
    let noted = if note.is_some() { 1.6 } else { 0.0 };
    let unit = size.min(room / (DOWN as f32 * 3.0 + 1.2 + noted)).min(across / 20.0);
    let (key_w, key_h, gap) = (unit * 5.8, unit * 2.5, unit * 0.5);
    let card_w = key_w * 3.0 + gap * 2.0 + unit * 1.6;
    let card_h = DOWN as f32 * (key_h + gap) + unit * (1.2 + noted);
    let card = Rect::new(
        width - inset.right - size - card_w,
        (height - inset.bottom - foot - size - card_h).max(inset.top + size),
        card_w,
        card_h,
    );
    let paint = Paint::Box { fill: Fill::Solid(black(225)), radius: unit, border: Some((1.0, theme.border)) };
    let node = scene.push("disc/card", card, None, paint);
    // A press between its keys isn't one on the picture behind it.
    node.action = Some(Action::App("disc/card"));
    node.access = Some(Access::new(Role::Group, "Disc remote"));
    let place = |(column, row): (usize, usize)| {
        let x = card.x + unit * 0.8 + column as f32 * (key_w + gap);
        Rect::new(x, card.y + unit * 0.6 + row as f32 * (key_h + gap), key_w, key_h)
    };
    let mut ids = Vec::new();
    let turn = if second { "Keys" } else { "123" };
    let spoken = if second { "The remote's main keys" } else { "Numbers and colors" };
    let last =
        [(Press::new(PAGE, turn, spoken), (0, 7)), (Press::new(REMOTE, "Close", "Put the remote away").main(), (2, 7))];
    let all = keys.iter().enumerate().map(|(at, (_, press))| (press, stands(second, at)));
    for (at, (press, stand)) in all.chain(last.iter().map(|(press, stand)| (press, *stand))).enumerate() {
        let group = format!("disc/card/{}", stand.1);
        draw(scene, theme, unit * 0.95, press, place(stand), CARD + at as u32, &group, false);
        if press.works {
            ids.push(NodeId::of(press.key));
        }
    }
    for (at, (key, _)) in keys.iter().enumerate() {
        let color = match key {
            Key::Red => Rgba([0xd3, 0x2f, 0x2f, 255]),
            Key::Green => Rgba([0x38, 0x8e, 0x3c, 255]),
            Key::Yellow => Rgba([0xfb, 0xc0, 0x2d, 255]),
            Key::Blue => Rgba([0x19, 0x76, 0xd2, 255]),
            _ => continue,
        };
        let key = place(stands(second, at));
        let line = Rect::new(key.x + key.w * 0.2, key.bottom() - unit * 0.5, key.w * 0.6, unit * 0.25);
        let paint = Paint::Box { fill: Fill::Solid(color), radius: line.h / 2.0, border: None };
        scene.push(&format!("disc/card/colour/{at}"), line, None, paint);
    }
    if let Some(note) = note {
        let rect = Rect::new(card.x + unit, card.bottom() - unit * 1.8, card.w - unit * 2.0, unit * 1.3);
        let style = TextStyle::new(unit * 0.9, WHITE.with_opacity(0.85)).centered();
        scene.push("disc/card/note", rect, None, Paint::Text { text: note.into(), style }).access =
            Some(Access::new(Role::Text, note));
    }
    ids
}

/// The small player in the corner of a page: the picture, and its buttons under it. Says where the picture goes, and
/// which buttons it made in the order they are reached.
pub fn mini(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    (heading, line): (&str, &str),
    presses: &[Press],
    lift: f32,
) -> (Rect, Vec<NodeId>) {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let wide = (size * 24.0).min(width - inset.left - inset.right - size * 2.0);
    let pad = size * 0.5;
    let small = size * 0.85;
    let picture = (wide - pad * 2.0, (wide - pad * 2.0) * 9.0 / 16.0);
    let lines = rows(presses, small, picture.0).len() as f32;
    let foot = lines * small * 3.4;
    let high = picture.1 + size * 2.6 + foot + pad * 3.0;
    let card =
        Rect::new(width - inset.right - size - wide, height - inset.bottom.max(lift) - high - size * 0.6, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    scene.push("mini", card, None, paint).access =
        Some(Access::new(Role::Region, format!("Playing in the corner: {heading}")));
    let picture = Rect::new(card.x + pad, card.y + pad, picture.0, picture.1);
    let paint = Paint::Box { fill: Fill::Solid(black(255)), radius: 0.0, border: None };
    let node = scene.push("mini/ground", picture, None, paint);
    node.action = Some(Action::App(OPEN));
    node.access = Some(Access::new(Role::Button, format!("{heading}. Open the player")));
    let text = Rect::new(picture.x, picture.bottom() + pad * 0.5, picture.w, size * 1.3);
    let style = TextStyle::new(size * 0.95, theme.text).bold();
    scene.push("mini/title", text, None, Paint::Text { text: heading.into(), style });
    let style = TextStyle::new(size * 0.8, theme.text_secondary);
    let text = Rect::new(text.x, text.bottom(), text.w, size * 1.1);
    scene.push("mini/line", text, None, Paint::Text { text: line.into(), style }).access =
        Some(Access::new(Role::Text, line));
    flow(scene, theme, small, (picture.x, picture.right()), card.bottom() - pad, presses, 100_000, true);
    (picture, presses.iter().filter(|press| press.works).map(|press| NodeId::of(press.key)).collect())
}

/// The disc goes in: the tray opens, the disc comes down into it, it closes, and the disc spins up. `at` is how many
/// seconds of [`LONG`] have gone. For someone who asked for less motion it is one still picture.
pub fn insert(scene: &mut Scene, viewport: &Viewport, theme: &Theme, (heading, disc): (&str, &str), at: Option<f32>) {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let paint = Paint::Box { fill: Fill::Solid(black(255)), radius: 0.0, border: None };
    let node = scene.push("disc/insert", Rect::new(0.0, 0.0, width, height), None, paint);
    node.action = Some(Action::App(SKIP_INSERT));
    node.access = Some(Access::new(Role::Button, "Skip the disc's opening"));
    let part = |from: f32, long: f32| {
        let t = at.map_or(1.0, |at| ((at - from) / long).clamp(0.0, 1.0));
        t * t * (3.0 - 2.0 * t)
    };
    let mix = |from: f32, to: f32, t: f32| from + (to - from) * t;
    let unit = (width.min(height * 1.5) / 24.0).min(size * 2.4);
    let (cx, cy) = (width / 2.0, height / 2.0);
    let machine = Rect::new(cx - unit * 8.0, cy - unit * 1.5, unit * 16.0, unit * 3.4);
    // Open from 0 to 0.6 s, closed again from 1.35 to 1.92 s.
    let open = if at.is_none() { 0.0 } else { part(0.0, 0.6) - part(1.35, 0.57) };
    let slab = |fill: Rgba, radius| Paint::Box { fill: Fill::Solid(fill), radius, border: None };
    let grey = |level: u8| Rgba([level, level, level, 255]);
    let tray = Rect::new(cx - unit * 5.0, machine.bottom() - unit * 0.9, unit * 10.0, unit * (0.7 + 2.6 * open));
    let disc_w = unit * 8.4;
    let landed = tray.y + tray.h * 0.55;
    let fall = part(0.6, 0.55);
    if at.is_some_and(|at| at < 1.92) {
        scene.push("disc/insert/tray", tray, None, slab(grey(46), unit * 0.3));
        let y = mix(-unit * 4.0, landed, fall);
        let flat = Rect::new(cx - disc_w / 2.0, y - unit * 0.9, disc_w, unit * 1.8);
        let shine = Fill::Vertical(Rgba([0xe8, 0xec, 0xf4, 255]), Rgba([0x8c, 0x98, 0xb4, 255]));
        let paint = Paint::Box { fill: shine, radius: flat.h / 2.0, border: Some((1.0, WHITE.with_opacity(0.6))) };
        if open > 0.3 {
            scene.push("disc/insert/disc", flat, None, paint);
            let hole = Rect::new(cx - unit * 0.7, y - unit * 0.18, unit * 1.4, unit * 0.36);
            scene.push("disc/insert/hole", hole, None, slab(black(255), hole.h / 2.0));
        }
    }
    let paint =
        Paint::Box { fill: Fill::Vertical(grey(58), grey(28)), radius: unit * 0.35, border: Some((1.0, grey(80))) };
    scene.push("disc/insert/machine", machine, None, paint);
    let screen = Rect::new(cx - unit * 3.6, machine.y + unit * 0.5, unit * 7.2, unit * 1.3);
    scene.push("disc/insert/display", screen, None, slab(Rgba([4, 16, 22, 255]), unit * 0.15));
    let style = TextStyle::new(unit * 0.8, Rgba([0x6f, 0xe3, 0xff, 255])).bold().centered();
    let text = Rect::new(screen.x, screen.y + unit * 0.12, screen.w, unit * 1.05);
    scene.push("disc/insert/loading", text, None, Paint::Text { text: "LOADING".into(), style });
    let style = TextStyle::new(unit * 0.5, grey(170)).bold();
    let text = Rect::new(machine.x + unit * 0.5, machine.y + unit * 0.75, unit * 3.0, unit * 0.7);
    scene.push("disc/insert/kind", text, None, Paint::Text { text: disc.into(), style });
    // The disc spins up behind its window: a light that goes round, faster and faster.
    if let Some(at) = at.filter(|at| *at >= 1.92) {
        let gone = at - 1.92;
        let turn = (gone * gone * 5.0).fract() * std::f32::consts::TAU;
        let (x, y) = (machine.right() - unit * 1.9, machine.y + unit * 1.15);
        let ring = Rect::new(x - unit * 0.6, y - unit * 0.6, unit * 1.2, unit * 1.2);
        let paint = Paint::Box { fill: Fill::Solid(black(255)), radius: unit * 0.6, border: Some((1.5, grey(120))) };
        scene.push("disc/insert/ring", ring, None, paint);
        let dot = Rect::new(
            x + turn.cos() * unit * 0.38 - unit * 0.1,
            y + turn.sin() * unit * 0.38 - unit * 0.1,
            unit * 0.2,
            unit * 0.2,
        );
        scene.push("disc/insert/light", dot, None, slab(Rgba([0x6f, 0xe3, 0xff, 255]), unit * 0.1));
    }
    let words = if heading.is_empty() { "Loading…".to_owned() } else { format!("Loading {heading}…") };
    let rect = Rect::new(size * 2.0, machine.bottom() + unit * 3.6, width - size * 4.0, size * 1.6);
    let style = TextStyle::new(size * 1.1, WHITE).centered();
    scene.push("disc/insert/words", rect, None, Paint::Text { text: words.clone(), style }).access =
        Some(Access::new(Role::Status, &words));
    let skip = Press::new(SKIP_INSERT, "Skip", "Skip the animation").main();
    let wide = skip.wide(size);
    let rect = Rect::new(
        width - viewport.insets.right - size * 2.0 - wide,
        height - viewport.insets.bottom - size * 4.8,
        wide,
        size * 2.8,
    );
    draw(scene, theme, size, &skip, rect, TOP, "disc/top", false);
    scene.default_focus = Some(NodeId::of(SKIP_INSERT));
    debug_assert!(at.is_none_or(|at| at <= LONG + 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disc::remote::{FIRST, SECOND};

    fn viewport(size: (f32, f32)) -> Viewport {
        Viewport {
            size,
            scale: 1.0,
            insets: witty_scene::Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
            tv: false,
            comfort: witty_shell::Comfort::USUAL,
        }
    }

    fn inside(scene: &Scene) {
        for node in scene.nodes.iter().filter(|node| node.focus.is_some()) {
            let rect = node.rect;
            assert!(
                rect.x >= -0.1
                    && rect.y >= -0.1
                    && rect.right() <= scene.size.0 + 0.1
                    && rect.bottom() <= scene.size.1 + 0.1,
                "{:?} at {rect:?} in {:?}",
                node.action,
                scene.size
            );
        }
    }

    fn names() -> &'static [&'static str] {
        static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        screens::numbered(&NAMES, "test/", 40)
    }

    #[test]
    fn both_pages_of_the_remote_fit_every_window_with_no_two_keys_in_one_place() {
        for size in [(393.0, 852.0), (852.0, 393.0), (1920.0, 1080.0)] {
            for (second, keys) in [(false, &FIRST[..]), (true, &SECOND[..])] {
                let viewport = viewport(size);
                let mut scene = Scene::new("Disc", size, &Theme::default());
                let keys: Vec<(Key, Press)> = keys
                    .iter()
                    .enumerate()
                    .map(|(at, key)| (*key, Press::new(names()[at], key.words().0, key.words().1)))
                    .collect();
                let ids = card(&mut scene, &viewport, &Theme::default(), &keys, (second, Some("A note")), 0.0);
                assert_eq!(ids.len(), keys.len() + 2);
                inside(&scene);
                let places: Vec<Rect> = ids.iter().map(|id| scene.node(*id).unwrap().rect).collect();
                for (at, one) in places.iter().enumerate() {
                    for other in &places[at + 1..] {
                        assert!(one.intersect(other).is_empty(), "{one:?} and {other:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_controls_wrap_into_a_narrow_window_and_none_is_out_of_reach() {
        for size in [(393.0, 852.0), (1280.0, 720.0)] {
            let viewport = viewport(size);
            let mut scene = Scene::new("Disc", size, &Theme::default());
            let press = |from: usize, count: usize| -> Vec<Press> {
                (from..from + count).map(|at| Press::new(names()[at], "Some words", "Some words")).collect()
            };
            let shown = Controls {
                heading: "A disc",
                line: "Feature presentation",
                three_d: Some("side by side"),
                top: press(0, 2),
                timeline: Some(Timeline { position: 10.0, duration: 100.0, ticks: vec![0.5], scene: None }),
                foot: press(2, 7),
                hint: "",
                bar: Some((false, press(10, 12))),
            };
            let free = controls(&mut scene, &viewport, &Theme::default(), &shown);
            assert!(free > 0.0 && free < size.1);
            inside(&scene);
            for key in [BACK, FLAT, "seek"] {
                assert!(scene.node(NodeId::of(key)).is_some_and(|node| node.focus.is_some()), "{key}");
            }
        }
    }

    #[test]
    fn what_stands_over_a_java_menu_stays_inside_the_window_and_apart() {
        for size in [(1920.0, 1080.0), (1280.0, 720.0), (393.0, 852.0), (852.0, 393.0), (820.0, 1180.0)] {
            let viewport = viewport(size);
            let picture = super::super::plan::picture_rect(size, "16:9", false);
            let mut scene = Scene::new("Disc", viewport.size, &Theme::default());
            let key = |at: usize| Press::new(names()[at], "↑", "Up");
            let shown = OverMenu {
                heading: "A made-up film with a rather long name",
                line: "Disc menu",
                top: vec![Press::new(HUSH, "Mute", "Mute"), Press::new(FULLSCREEN, "Full screen", "Full screen")],
                up: true,
                starting: Some("Starting the disc's menu…"),
                meanwhile: vec![Press::new(PASS, "Skip", "Skip"), Press::new(FILM, "Play movie", "Play movie")],
                pad: Some([key(0), key(1), key(2), key(3), key(4)]),
            };
            over_menu(&mut scene, &viewport, &Theme::default(), picture, &shown);
            inside(&scene);
            let presses: Vec<_> = scene.nodes.iter().filter(|node| node.action.is_some()).collect();
            assert_eq!(presses.len(), 10);
            for (at, one) in presses.iter().enumerate() {
                for other in &presses[at + 1..] {
                    let (a, b) = (one.rect, other.rect);
                    let apart = a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                    assert!(apart, "{:?} lies on {:?} at {size:?}", one.access, other.access);
                }
            }
        }
    }

    #[test]
    fn the_small_player_and_the_disc_going_in_stay_inside_the_window() {
        let viewport = viewport((393.0, 852.0));
        let mut scene = Scene::new("Page", viewport.size, &Theme::default());
        let presses: Vec<Press> = (0..8).map(|at| Press::new(names()[at], "Button", "Button")).collect();
        let (picture, ids) = mini(&mut scene, &viewport, &Theme::default(), ("A disc", "DVD menu"), &presses, 40.0);
        assert!(picture.y > 0.0 && ids.len() == 8);
        inside(&scene);
        for at in [None, Some(0.0), Some(1.0), Some(2.5)] {
            let mut scene = Scene::new("Disc", viewport.size, &Theme::default());
            insert(&mut scene, &viewport, &Theme::default(), ("A disc", "DVD"), at);
            inside(&scene);
        }
    }

    #[test]
    fn words_of_a_subtitle_have_an_outline_or_a_shadow_behind_them() {
        let line = |outline| Words {
            text: "One\nTwo".into(),
            rect: Rect::new(0.0, 100.0, 400.0, 100.0),
            size: 20.0,
            color: WHITE,
            outline,
            align: Align::Center,
            down: 3,
            bold: false,
            italic: true,
        };
        let drawn = |outline| {
            let mut scene = Scene::new("Disc", (400.0, 200.0), &Theme::default());
            words(&mut scene, &[line(outline)]);
            scene.nodes.len()
        };
        assert_eq!((drawn(Some(Rgba([0, 0, 0, 255]))), drawn(None)), (2 * 5, 2 * 3));
    }
}
