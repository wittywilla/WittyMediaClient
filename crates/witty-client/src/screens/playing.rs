//! What stands over the picture when it isn't simply going: the note that it waits for data, why it stopped with a way
//! to try again, what to watch next once it is over, and the on-screen remote for a film. The same everywhere, and
//! every button can be reached by key, remote and screen reader.

use std::time::Duration;

use super::*;
use crate::video::shortcuts::Command;
use crate::video::viewing::Pad;
use crate::video::{Offered, Over};

/// Starts what stopped again.
pub const TRY_AGAIN: &str = "video/again";
/// The title from its start, once it is over.
pub const WATCH_AGAIN: &str = "video/over/again";
/// The titles offered once it is over, by their place.
pub const OFFERED: &str = "video/over/title/";
/// The keys of the on-screen remote, by their place in [`PAD`]. Its card can be held and moved.
pub const PAD_KEYS: &str = "video/pad/";
pub const PAD_CARD: &str = "video/pad";
/// Changes the floating remote between its keys and its numbers.
pub const PAD_NUMBERS: &str = "video/numbers";
/// The floating remote's corners, which are pulled to make it bigger or smaller: top left, top right, bottom left,
/// bottom right.
pub const PAD_CORNERS: [&str; 4] = ["video/corner/0", "video/corner/1", "video/corner/2", "video/corner/3"];
const DIGIT_KEYS: &str = "video/digit/";
/// Sound off and on, and the whole screen, along the foot where there is room.
pub const HUSH: &str = "video/hush";
pub const FULL: &str = "video/full";
/// The buttons along the foot that open one list, where there is room for them, and the one that turns a phone.
pub const OPEN_AUDIO: &str = "video/open/audio";
pub const OPEN_SUBTITLES: &str = "video/open/subtitles";
pub const OPEN_SPEED: &str = "video/open/speed";
pub const OPEN_QUALITY: &str = "video/open/quality";
pub const OPEN_SCENES: &str = "video/open/scenes";
pub const OPEN_INFO: &str = "video/open/info";
pub const OPEN_KEYS: &str = "video/open/keys";
pub const FRAME_BACK: &str = "video/frame/back";
pub const FRAME_ON: &str = "video/frame/on";
pub const ROTATE: &str = "video/rotate";
pub const SMALL: &str = "video/small";
/// The system's own player, for AirPlay.
pub const AIRPLAY: &str = "video/airplay";
/// The field for words to look for, in the tracks and in the subtitles.
pub const FIND: &str = "video/find";
/// Back a little, with subtitles.
pub const SAID: &str = "video/said";
/// The answers to "Are you still watching?".
pub const KEEP_WATCHING: &str = "video/still/yes";
pub const STOP_HERE: &str = "video/still/no";

/// What the remote has, in the order it is reached.
pub const PAD: [(Command, &str, &str); 16] = [
    (Command::MinuteBack, "−1 min", "Back a minute"),
    (Command::PlayPause, "Play", "Play or pause"),
    (Command::MinuteOn, "+1 min", "On a minute"),
    (Command::Back, "−", "Back a step"),
    (Command::Stop, "Stop", "Stop"),
    (Command::Forward, "+", "On a step"),
    (Command::Audio, "Audio", "The next sound track"),
    (Command::Subtitles, "Subs", "The next subtitles, then off"),
    (Command::Info, "Info", "How this is playing"),
    (Command::PreviousScene, "Prev", "The scene before"),
    (Command::Scenes, "Scenes", "The scenes"),
    (Command::NextScene, "Next", "The next scene"),
    (Command::VolumeDown, "Vol −", "Quieter"),
    (Command::Mute, "Mute", "Sound off or on"),
    (Command::VolumeUp, "Vol +", "Louder"),
    (Command::Remote, "Close", "Put the remote away"),
];

fn pad_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PAD_KEYS, PAD.len())
}

/// The numbers, each a tenth of the way in, with the titles before and after beside the 0.
const DIGITS: [(Command, &str, &str); 12] = [
    (Command::Tenth(1), "1", "Go to 10 percent"),
    (Command::Tenth(2), "2", "Go to 20 percent"),
    (Command::Tenth(3), "3", "Go to 30 percent"),
    (Command::Tenth(4), "4", "Go to 40 percent"),
    (Command::Tenth(5), "5", "Go to 50 percent"),
    (Command::Tenth(6), "6", "Go to 60 percent"),
    (Command::Tenth(7), "7", "Go to 70 percent"),
    (Command::Tenth(8), "8", "Go to 80 percent"),
    (Command::Tenth(9), "9", "Go to 90 percent"),
    (Command::Previous, "|<", "The title before"),
    (Command::Tenth(0), "0", "Go to the start"),
    (Command::Next, ">|", "The next title"),
];

fn digit_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, DIGIT_KEYS, DIGITS.len())
}

fn offered_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, OFFERED, 8)
}

pub fn pad_command(name: &str) -> Option<Command> {
    let key = match numbered_by(name, DIGIT_KEYS) {
        Some(at) => DIGITS.get(at),
        None => PAD.get(numbered_by(name, PAD_KEYS)?),
    };
    key.map(|(command, ..)| *command)
}

/// The volume's slider, and the places along it a pointer can press, from silent to full.
pub const VOLUME: &str = "video/volume";
pub const VOLUME_STEPS: [&str; 11] = [
    "video/volume/0",
    "video/volume/1",
    "video/volume/2",
    "video/volume/3",
    "video/volume/4",
    "video/volume/5",
    "video/volume/6",
    "video/volume/7",
    "video/volume/8",
    "video/volume/9",
    "video/volume/10",
];

/// Whether a press on this holds the knob of the seek bar.
pub fn is_seek(id: NodeId) -> bool {
    id == NodeId::of("seek") || seek_names().iter().any(|name| NodeId::of(name) == id)
}

/// Where in the length the part of the seek bar under the pointer is, as a press on it would go.
pub fn seek_part(id: NodeId) -> Option<f32> {
    let at = seek_names().iter().position(|name| NodeId::of(name) == id)?;
    Some((at as f32 + 0.5) / SEEK_PARTS as f32)
}

/// Said while the server is still converting what is to be shown.
pub const PREPARING: &str = "The server is preparing this video…";

/// A title that stopped by itself.
pub struct Stopped<'a> {
    pub why: &'a str,
    pub detail: Option<&'a str>,
    /// It is being started again without anyone asking.
    pub trying: bool,
    /// No picture ever came.
    pub never: bool,
    /// Another size of it can be asked for.
    pub quality: bool,
}

/// The words in the middle while the picture waits for data: more is said the longer it takes.
pub(super) fn waiting(scene: &mut Scene, viewport: &Viewport, size: f32, waited: Duration, preparing: bool) {
    let words = match waited.as_secs() {
        0..15 if preparing => PREPARING,
        0..3 => "Waiting for data…",
        3..15 => "Getting this ready…",
        _ => "Still working. The server may be slow at converting this file.",
    };
    let (width, height) = viewport.size;
    let wide = (size
        * if waited.as_secs() >= 15 {
            34.0
        } else if preparing {
            25.0
        } else {
            14.0
        })
    .min(width - size * 2.0);
    let style = TextStyle::new(size, WHITE).centered().lines(2);
    // Two lines only where a narrow window needs them.
    let high = if wide < size * 34.0 && waited.as_secs() >= 15 { size * 4.3 } else { size * 2.8 };
    // A phone's buttons are in the middle of the picture: the words stand over them.
    let down = if width < 600.0 { 0.34 } else { 0.42 };
    let rect = Rect::new((width - wide) / 2.0, height * down, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(black(170)), radius: size * 1.4, border: None };
    scene.push("video/waiting", rect, None, paint).access = Some(Access::new(Role::Status, words));
    let inside = Rect::new(rect.x + size * 0.5, rect.y + size * 0.75, rect.w - size, high - size * 1.5);
    scene.push("video/waiting/words", inside, None, Paint::Text { text: words.into(), style });
}

/// Why it stopped, in the middle.
pub(super) fn stopped(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, stopped: &Stopped<'_>) {
    let head = match (stopped.trying, stopped.never) {
        (true, _) => "Starting it again…",
        (false, true) => "This video can’t play",
        (false, false) => "This title stopped",
    };
    let detail = stopped.detail.filter(|_| !stopped.trying);
    let role = if stopped.trying { Role::Status } else { Role::Alert };
    let mut asking = Asking::new(viewport, size * 32.0, size);
    asking.line("video/stopped/head", head, TextStyle::new(size * 1.3, theme.text).bold(), 2);
    asking.line("video/stopped/why", stopped.why, TextStyle::new(size, theme.text), 4);
    if let Some(detail) = detail {
        asking.line("video/stopped/detail", detail, TextStyle::new(size * 0.85, theme.text_secondary), 3);
    }
    let mut buttons = Vec::new();
    if !stopped.trying {
        buttons.push((TRY_AGAIN, "Try again", Action::App(TRY_AGAIN)));
        if stopped.quality {
            buttons.push((OPEN_QUALITY, "Other quality", Action::App(OPEN_QUALITY)));
        }
        buttons.push(("video/stopped/back", "Back", Action::Back));
    }
    asking.draw(scene, theme, "video/stopped", (role, format!("{head} {}", stopped.why)), buttons);
}

/// Whether anyone is still there, asked before autoplay goes on. `title`: what was playing.
pub(super) fn still_watching(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, title: &str) {
    let asked = "Are you still watching?";
    let why = format!("{title} is over. Nothing was pressed for a while.");
    let mut asking = Asking::new(viewport, size * 30.0, size);
    asking.line("video/still/head", asked, TextStyle::new(size * 1.4, theme.text).bold(), 2);
    asking.line("video/still/why", &why, TextStyle::new(size, theme.text_secondary), 3);
    let buttons = vec![
        (KEEP_WATCHING, "Keep watching", Action::App(KEEP_WATCHING)),
        (STOP_HERE, "Stop here", Action::App(STOP_HERE)),
    ];
    asking.draw(scene, theme, "video/still", (Role::Alert, format!("{asked} {why}")), buttons);
}

/// A card in the middle of the darkened picture that says something and waits for an answer: as tall as its words, the
/// likeliest answer first and in the accent.
struct Asking<'a> {
    viewport: &'a Viewport,
    size: f32,
    /// The left edge and width of the words.
    room: (f32, f32),
    lines: Vec<(&'static str, String, TextStyle, f32)>,
}

impl<'a> Asking<'a> {
    fn new(viewport: &'a Viewport, widest: f32, size: f32) -> Self {
        let (left, wide) = column(viewport, widest);
        let pad = size * 1.6;
        Self { viewport, size, room: (left + pad, wide - pad * 2.0), lines: Vec::new() }
    }

    fn line(&mut self, key: &'static str, words: &str, style: TextStyle, most: usize) {
        let lines = (about_wide(words, style.size) / self.room.1).ceil().clamp(1.0, most as f32);
        let high = lines * style.size * 1.35;
        self.lines.push((key, words.to_owned(), style.centered().lines(most), high));
    }

    fn draw(
        self,
        scene: &mut Scene,
        theme: &Theme,
        key: &str,
        (role, said): (Role, String),
        buttons: Vec<(&'static str, &'static str, Action)>,
    ) {
        let Self { viewport, size, room: (x, wide), lines } = self;
        let (pad, gap, tall) = (size * 1.6, size * 0.6, size * 2.8);
        let words_h = lines.iter().map(|(.., high)| high + gap).sum::<f32>() - gap;
        // Side by side where all fit, else each on a line of its own.
        let count = buttons.len();
        let longest = buttons.iter().map(|(_, words, _)| about_wide(words, size) + size * 1.6).fold(0.0, f32::max);
        let each = (wide - gap * count.saturating_sub(1) as f32) / count.max(1) as f32;
        let beside = each >= longest;
        let rows = if beside { 1 } else { count } as f32;
        let buttons_h = if count == 0 { 0.0 } else { size * 1.4 + rows * (tall + gap) - gap };
        let high = pad * 2.0 + words_h + buttons_h;
        dimmed(scene, viewport, &format!("{key}/dim"));
        let card = Rect::new(x - pad, (viewport.size.1 - high) / 2.0, wide + pad * 2.0, high);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
        scene.push(key, card, None, paint).access = Some(Access::new(role, said));
        let mut y = card.y + pad;
        for (key, text, style, high) in lines {
            scene.push(key, Rect::new(x, y, wide, high), None, Paint::Text { text, style });
            y += high + gap;
        }
        y += size * 1.4 - gap;
        for (at, (name, words, action)) in buttons.into_iter().enumerate() {
            let rect = if beside {
                Rect::new(x + at as f32 * (each + gap), y, each, tall)
            } else {
                Rect::new(x, y + at as f32 * (tall + gap), wide, tall)
            };
            let (fill, color) = if at == 0 { (theme.accent, theme.on_accent) } else { (raised(theme), theme.text) };
            if at == 0 {
                scene.default_focus = Some(NodeId::of(name));
            }
            let focus = Some(Focus { order: at as u32 + 1, group: Some(key.to_owned()) });
            pill(scene, size, Pill { off: false, key: name, words, spoken: words, rect, action, fill, color, focus });
        }
    }
}

/// What to watch next, over the picture the title ended with: in the middle, and as large as there is room for.
pub(super) fn over(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, title: &str, over: &Over) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let dim = Paint::Box { fill: Fill::Solid(black(190)), radius: 0.0, border: None };
    scene.push("video/over", Rect::new(0.0, 0.0, width, height), None, dim);
    let (left, right) = (inset.left + size * 2.0, width - inset.right - size * 2.0);
    let (top, bottom) = (inset.top + size, height - inset.bottom - size);
    // Half as large again as the rest, where the window has the room for that.
    let large = (size * 1.5).min((right - left) / 32.0).min((bottom - top) / 24.0).max(size);
    let row_high = large * 2.8;
    let ask = large * 3.4 + row_high;
    // What comes next takes its own height below, and the whole stands in the middle.
    let wide = cards(large, right - left, over.next.len()).1;
    let shown = if over.next.is_empty() { 0.0 } else { large * 5.4 + wide * 9.0 / 16.0 + large * 3.2 };
    let start = top + ((bottom - top - ask - shown) / 2.0).max(0.0);
    let head = format!("{title} is over");
    let style = TextStyle::new(large * 1.8, WHITE).bold().centered();
    scene
        .push(
            "video/over/head",
            Rect::new(left, start, right - left, large * 2.4),
            None,
            Paint::Text { text: head.clone(), style },
        )
        .access = Some(Access::new(Role::Heading, &head));
    let each = ((right - left - large) / 2.0).min(large * 12.0);
    let (row, first) = (start + large * 3.4, (left + right - each * 2.0 - large) / 2.0);
    let buttons = [
        (WATCH_AGAIN, "Watch again", Action::App(WATCH_AGAIN), black(150), WHITE),
        ("video/over/back", "Back", Action::Back, theme.accent, theme.on_accent),
    ];
    for (at, (key, words, action, fill, color)) in buttons.into_iter().enumerate() {
        let rect = Rect::new(first + at as f32 * (each + large), row, each, row_high);
        let focus = Some(Focus { order: at as u32 + 1, group: Some("video/over/row".into()) });
        pill(scene, large, Pill { off: false, key, words, spoken: words, rect, action, fill, color, focus });
    }
    scene.default_focus = Some(NodeId::of("video/over/back"));
    if over.next.is_empty() {
        return;
    }
    let y = row + row_high + large * 1.8;
    let because = if over.because.is_empty() { "Watch next" } else { over.because.as_str() };
    let style = TextStyle::new(large * 1.2, WHITE).bold().centered();
    scene
        .push(
            "video/over/because",
            Rect::new(left, y, right - left, large * 1.6),
            None,
            Paint::Text { text: because.into(), style },
        )
        .access = Some(Access::new(Role::Heading, because));
    let under = y + large * 2.4;
    offered(scene, large, Rect::new(left, under, right - left, bottom - under), theme, &over.next);
}

/// How many of the titles fit beside each other, and how wide each is.
fn cards(size: f32, room: f32, have: usize) -> (usize, f32) {
    let fit = ((room + size) / (size * 14.0)).floor().max(2.0) as usize;
    let count = fit.min(have);
    let wide = ((room - size * (count.max(2) - 1) as f32) / count.max(2) as f32).min(size * 20.0);
    (count, wide)
}

/// As many of the titles as fit beside each other, in the middle, with a picture, a name and a year each.
fn offered(scene: &mut Scene, size: f32, area: Rect, theme: &Theme, next: &[Offered]) {
    let gap = size;
    let (count, wide) = cards(size, area.w, next.len());
    let picture_h = (wide * 9.0 / 16.0).min((area.h - size * 3.4).max(size * 2.0));
    let left = area.x + (area.w - wide * count as f32 - gap * count.saturating_sub(1) as f32) / 2.0;
    for (at, one) in next.iter().take(count).enumerate() {
        let Some(name) = offered_names().get(at).copied() else { break };
        let rect = Rect::new(left + at as f32 * (wide + gap), area.y, wide, picture_h + size * 3.2);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border: Some((1.0, theme.border)) };
        let node = scene.push(name, rect, None, paint);
        node.focus = Some(Focus { order: 10 + at as u32, group: Some("video/over/titles".into()) });
        node.action = Some(Action::App(name));
        let spoken = one.line.as_ref().map_or_else(|| one.title.clone(), |line| format!("{}, {line}", one.title));
        node.access = Some(Access::new(Role::Button, format!("Play {spoken}")));
        if let Some(url) = &one.picture {
            let paint = Paint::Image { url: url.clone(), fill: true, radius: size * 0.6, placeholder: theme.border };
            scene.push(&format!("{name}/picture"), Rect::new(rect.x, rect.y, wide, picture_h), None, paint);
        }
        let style = TextStyle::new(size * 0.95, theme.text).bold();
        let inside = Rect::new(rect.x + size * 0.5, rect.y + picture_h + size * 0.4, wide - size, size * 1.3);
        scene.push(&format!("{name}/title"), inside, None, Paint::Text { text: one.title.clone(), style });
        if let Some(line) = &one.line {
            let style = TextStyle::new(size * 0.8, theme.text_secondary);
            let inside = Rect::new(inside.x, inside.y + size * 1.4, inside.w, size * 1.1);
            scene.push(&format!("{name}/line"), inside, None, Paint::Text { text: line.clone(), style });
        }
    }
}

/// The on-screen remote for a film. It stays while the controls go, and can be held by its edge and put elsewhere.
pub(super) fn remote(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, pad: &Pad, paused: bool) {
    if pad.strip {
        return remote_strip(scene, viewport, theme, size, pad, paused);
    }
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    // The last row is the change to numbers and back, and Close.
    let keys: Vec<_> = match pad.numbers {
        true => DIGITS.iter().zip(digit_names()).collect(),
        false => PAD[..PAD.len() - 1].iter().zip(pad_names()).collect(),
    };
    let rows = (keys.len().div_ceil(3) + 1) as f32;
    // As big as was chosen, and no bigger than the window has room for.
    let room = (width - inset.left - inset.right - size).min((height - inset.top - inset.bottom - size) * 0.95);
    let unit = (size * f32::from(pad.size) / 100.0).min((height - size) / (rows * 3.2 + 2.8)).min(room / 16.4);
    let (key_w, key_h, gap) = (unit * 4.6, unit * 2.6, unit * 0.6);
    let edge = unit * 1.1;
    let (wide, high) = (key_w * 3.0 + gap * 2.0 + edge * 2.0, key_h * rows + gap * (rows - 1.0) + edge * 2.0);
    let (x, y) = match pad.at {
        Some((x, y)) => (width * x - wide / 2.0, height * y - high / 2.0),
        None => (width - inset.right - size * 2.0 - wide, (height - high) / 2.0),
    };
    let x = x.clamp(inset.left, (width - inset.right - wide).max(inset.left));
    let y = y.clamp(inset.top, (height - inset.bottom - high).max(inset.top));
    let (card_ink, key_ink) = match pad.clear {
        0 => (225, 255),
        1 => (120, 170),
        _ => (40, 90),
    };
    let paint =
        Paint::Box { fill: Fill::Solid(black(card_ink)), radius: unit * 1.4, border: Some((1.0, theme.border)) };
    let node = scene.push(PAD_CARD, Rect::new(x, y, wide, high), None, paint);
    node.action = Some(Action::App(PAD_CARD));
    node.access = Some(Access::new(Role::Group, "Remote"));
    let close = (&PAD[PAD.len() - 1], &pad_names()[PAD.len() - 1]);
    let change = match pad.numbers {
        true => ((Command::Remote, "Keys", "Back to the remote's keys"), &PAD_NUMBERS),
        false => ((Command::Remote, "123", "Numbers"), &PAD_NUMBERS),
    };
    let last_row = keys.len().div_ceil(3);
    let places = keys.iter().enumerate().map(|(at, (key, name))| (at % 3, at / 3, 1.0, **key, **name));
    let foot = [(0, last_row, 1.0, change.0, *change.1), (1, last_row, 2.0, *close.0, *close.1)];
    for (order, (column, row, across, (command, words, spoken), key)) in places.chain(foot).enumerate() {
        let rect = Rect::new(
            x + edge + column as f32 * (key_w + gap),
            y + edge + row as f32 * (key_h + gap),
            key_w * across + gap * (across - 1.0),
            key_h,
        );
        let main = command == Command::PlayPause;
        let words = if main && !paused { "Pause" } else { words };
        let (fill, color) = if main {
            (theme.accent.with_opacity(f32::from(key_ink as u8) / 255.0), theme.on_accent)
        } else {
            (Rgba([60, 60, 60, key_ink as u8]), WHITE)
        };
        let button = Pill {
            off: false,
            key,
            words,
            spoken,
            rect,
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: 40 + order as u32, group: Some("player/pad".into()) }),
        };
        pill(scene, unit * 0.9, button);
    }
    let corners = [(x, y), (x + wide, y), (x, y + high), (x + wide, y + high)];
    for (name, (cx, cy)) in PAD_CORNERS.into_iter().zip(corners) {
        let reach = edge * 2.0;
        let node = scene.push(name, Rect::new(cx - reach / 2.0, cy - reach / 2.0, reach, reach), None, Paint::None);
        node.action = Some(Action::App(name));
        let dot = unit * 0.5;
        // The mark sits inside the rounded corner.
        let (mx, my) =
            (cx + if cx > x { -edge * 0.7 } else { edge * 0.7 }, cy + if cy > y { -edge * 0.7 } else { edge * 0.7 });
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.45)), radius: dot / 2.0, border: None };
        scene.push(&format!("{name}/mark"), Rect::new(mx - dot / 2.0, my - dot / 2.0, dot, dot), None, paint);
    }
}

/// The remote as one row of keys above the seek bar, in the same order as the floating one.
fn remote_strip(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, pad: &Pad, paused: bool) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let gap = size * 0.3;
    let room = width - inset.left - inset.right - size * 4.0;
    let each = ((room - gap * (PAD.len() - 1) as f32) / PAD.len() as f32).min(size * 5.0);
    let unit = size.min(each / 4.2);
    let ink = match pad.clear {
        0 => 230_u8,
        1 => 160,
        _ => 100,
    };
    let all = each * PAD.len() as f32 + gap * (PAD.len() - 1) as f32;
    let (left, top) = ((width - all) / 2.0, height - inset.bottom - size * 11.6);
    let card = Rect::new(left - gap, top - gap, all + gap * 2.0, unit * 2.8 + gap * 2.0);
    let node = scene.push(PAD_CARD, card, None, Paint::None);
    node.access = Some(Access::new(Role::Group, "Remote"));
    for (at, (command, words, spoken)) in PAD.iter().enumerate() {
        let main = *command == Command::PlayPause;
        let words = if main && !paused { "Pause" } else { words };
        let (fill, color) = if main { (theme.accent, theme.on_accent) } else { (Rgba([60, 60, 60, ink]), WHITE) };
        let key = pad_names()[at];
        let button = Pill {
            off: false,
            key,
            words,
            spoken,
            rect: Rect::new(left + at as f32 * (each + gap), top, each, unit * 2.8),
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: 40 + at as u32, group: Some("player/pad".into()) }),
        };
        pill(scene, unit * 0.9, button);
    }
}

/// A title whose page can't be had, with a way to the libraries.
pub fn no_title(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, words: &str) -> Scene {
    let words = format!("This title couldn't be loaded.\n{words}");
    let mut scene = super::message(viewport, theme, text, &words, true, true);
    let size = super::base(viewport);
    let below = scene.nodes.iter().map(|node| node.rect.y + node.rect.h).fold(0.0, f32::max);
    let rect = Rect::new((viewport.size.0 - size * 12.0) / 2.0, below + size, size * 12.0, size * 2.6);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: rect.h / 2.0, border: None };
    let node = scene.push("library", rect, None, paint);
    node.focus = Some(Focus { order: 3, group: None });
    node.action = Some(Action::Navigate("/libraries".into()));
    node.access = Some(Access::new(Role::Button, "Back to library"));
    let style = TextStyle::new(size, theme.text).bold().centered();
    let inside = Rect::new(rect.x, rect.y + size * 0.65, rect.w, size * 1.3);
    scene.push("library/label", inside, None, Paint::Text { text: "Back to library".into(), style });
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_keys_go_where_their_figure_says() {
        assert_eq!(pad_command("video/digit/0"), Some(Command::Tenth(1)));
        assert_eq!(pad_command("video/digit/10"), Some(Command::Tenth(0)));
        assert_eq!(pad_command("video/digit/11"), Some(Command::Next));
        assert_eq!(pad_command("video/pad/0"), Some(Command::MinuteBack));
    }

    #[test]
    fn what_stands_at_a_title_s_end_is_in_the_middle_and_large() {
        let viewport = Viewport {
            size: (1254.0, 705.0),
            scale: 1.0,
            insets: witty_scene::Insets::default(),
            tv: false,
            comfort: witty_shell::Comfort::USUAL,
        };
        let theme = Theme::default();
        let next = (0..3)
            .map(|at| Offered { item: at.to_string(), title: "Sample".into(), line: None, picture: None })
            .collect();
        let size = crate::screens::base(&viewport);
        let mut scene = Scene::new("Player", viewport.size, &theme);
        super::over(&mut scene, &viewport, &theme, size, "A title", &Over { because: String::new(), next });
        let rect = |key: &str| scene.nodes.iter().find(|node| node.id == NodeId::of(key)).unwrap().rect;
        let middle = viewport.size.0 / 2.0;
        let (again, back) = (rect(WATCH_AGAIN), rect("video/over/back"));
        assert!(((again.x + back.x + back.w) / 2.0 - middle).abs() < 1.0);
        let (first, last) = (rect(offered_names()[0]), rect(offered_names()[2]));
        assert!(((first.x + last.x + last.w) / 2.0 - middle).abs() < 1.0);
        assert!(back.h >= size * 4.0, "{back:?} {size}");
        assert!(rect("video/over/head").y > size * 2.0 && first.y + first.h <= viewport.size.1);
    }
}
