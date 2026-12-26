//! A channel being watched: the picture under the whole window, the words about the channel, the controls, the panels
//! over them, and the pages that say why a channel can't be watched. The same on every device: what differs is the size
//! of the window, and that a remote moves between the buttons where a finger presses them.

use witty_scene::{
    Access, Action, Align, Axis, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, Scroller, TextStyle, Theme,
};
use witty_shell::Viewport;

use super::player_bar::{self as bar, Control, row_width};
use super::video::{self, View, marks};
use super::{
    Captions, Pill, WHITE, about_wide, base, black, column, dimmed, pill, raised, safe, seek_bar, stage, toast_over_picture,
    watched,
};
use crate::engine::State;
use crate::livetv::banner::Banner;
use crate::livetv::watch::{Panel, Watch, When};
use crate::livetv::{Channel, Programme, Refusal, Reminder, times, wall};

pub const PICTURE: &str = "live/picture";
pub const BACK: &str = "live/back";
pub const PLAY: &str = "live/play";
pub const REWIND: &str = "live/rewind";
pub const FORWARD: &str = "live/forward";
pub const OVER: &str = "live/over";
pub const LIVE: &str = "live/now";
pub const SKIP: &str = "live/skip";
pub const RECORD: &str = "live/record";
pub const CHANNELS: &str = "live/channels";
pub const INFO: &str = "live/info";
pub const MINI: &str = "live/mini-guide";
pub const RECENT: &str = "live/recent";
pub const TITLE: &str = "live/open-title";
pub const GUIDE: &str = "live/guide";
pub const SETTINGS: &str = "live/settings";
/// The guide's choice of how live TV looks, from the channel.
pub const DRESS: &str = "live/dress";
pub const UP: &str = "live/up";
pub const DOWN: &str = "live/down";
pub const LAST: &str = "live/last";
pub const FAVOURITE: &str = "live/favourite";
pub const REMIND: &str = "live/remind";
pub const MUTE: &str = "live/mute";
pub const FULLSCREEN: &str = "live/fullscreen";
pub const CORNER: &str = "live/corner";
pub const CLOSE: &str = "live/close";
pub const RETRY: &str = "live/retry";
pub const INSTEAD: &str = "live/instead";
pub const SET: &str = "live/set";
pub const SET_BEFORE: &str = "live/set/before";
pub const SET_AFTER: &str = "live/set/after";
/// The field of the list of channels that finds one by name or number, and what stands by it.
pub const FIND: &str = "live/list/find";
pub const EVERY: &str = "live/list/every";
pub const PROGRAMMES: &str = "live/list/programmes";
/// The small player's own buttons.
pub const OPEN: &str = "live/mini/open";
pub const MINI_PLAY: &str = "live/mini/play";
pub const STOP: &str = "live/mini/stop";
/// The card of a reminder.
pub const REMINDER_WATCH: &str = "live/reminder/watch";
pub const REMINDER_DISMISS: &str = "live/reminder/dismiss";
/// The buttons of the box in the guide that the highlighted channel plays in.
pub const PREVIEW_OPEN: &str = "live/preview/open";
pub const PREVIEW_SOUND: &str = "live/preview/sound";
pub const PREVIEW_SMALLER: &str = "live/preview/smaller";
pub const PREVIEW_LARGER: &str = "live/preview/larger";
pub const PREVIEW_HIDE: &str = "live/preview/hide";
pub const PREVIEW_SHOW: &str = "live/preview/show";
/// The guide's menu, beside the times.
pub const TOOLS: &str = "live/guide/tools";

/// The scene of a channel, by which the app knows its own last one.
pub const SCENE: &str = "Live TV";
/// The scroller of the list of channels.
pub const LIST: &str = "live/list/rows";

/// Outlines on a 24 by 24 grid, of what a film's controls have none for.
const CHANNELS_ICON: &str = "M4 5h16v3H4zM4 10.5h16v3H4zM4 16h16v3H4z";
const INFO_ICON: &str = "M10.7 5h2.6v2.6h-2.6zM10.7 10h2.6v9h-2.6z";
const GUIDE_ICON: &str =
    "M3 5h6v4H3zM10.5 5H21v4H10.5zM3 10.5h10v4H3zM14.5 10.5H21v4h-6.5zM3 16h6v4H3zM10.5 16H21v4H10.5z";
const RECORD_ICON: &str = "M12 6a6 6 0 1 0 0 12a6 6 0 0 0 0-12z";
const WARNING: &str = "M12 3L22 20H2zM12 6.9L5.5 18H18.5zM11 10h2v4h-2zM11 15h2v2h-2z";
const STAR: &str = "M12 2L15 8.5L22 9.3L16.8 14.1L18.2 21.1L12 17.6L5.8 21.1L7.2 14.1L2 9.3L9 8.5z";
const STAR_LINE: &str = "M12 2L15 8.5L22 9.3L16.8 14.1L18.2 21.1L12 17.6L5.8 21.1L7.2 14.1L2 9.3L9 8.5zM10.2 10.1L6 10.5L9.1 13.4L8.3 17.6L12 15.5L15.7 17.6L14.9 13.4L18 10.5L13.8 10.1L12 6.2z";

/// Where live TV's own things go in a window: clear of a television's cut edges, and together in the middle of a very
/// wide one.
fn placed(viewport: &Viewport) -> Viewport {
    stage(&safe(viewport))
}

/// Whether the controls have room for only the first of what can be done. The rest is in the Settings panel.
pub fn tight(viewport: &Viewport) -> bool {
    let placed = placed(viewport);
    placed.size.0 - placed.insets.left - placed.insets.right < base(viewport) * 66.0
}

/// One button before it has a place.
struct Press {
    key: &'static str,
    words: String,
    spoken: String,
    works: bool,
    main: bool,
}

fn press(key: &'static str, words: impl Into<String>, spoken: impl Into<String>) -> Press {
    Press { key, words: words.into(), spoken: spoken.into(), works: true, main: false }
}

impl Press {
    fn main(mut self) -> Self {
        self.main = true;
        self
    }

    fn wide(&self, size: f32) -> f32 {
        (self.words.chars().count() as f32 * size * 0.62 + size * 1.6).max(size * 3.4)
    }
}

/// How buttons are put in rows: as many to a row as fit.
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

fn rows_high(presses: &[Press], size: f32, room: f32) -> f32 {
    let count = rows(presses, size, room).len() as f32;
    if count > 0.0 { count * size * 3.4 - size * 0.6 } else { 0.0 }
}

/// Where a group of buttons goes, and what it is called.
struct Spot<'a> {
    left: f32,
    top: f32,
    room: f32,
    order: u32,
    group: &'a str,
    /// On a card of the theme's, and not on the picture.
    card: bool,
    side: Side,
}

/// How rows of buttons stand in their room.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Middle,
    Right,
    /// Each row is as wide as the room.
    Fill,
}

/// Draws buttons in rows from a top down.
fn flow(scene: &mut Scene, theme: &Theme, size: f32, spot: &Spot<'_>, presses: &[Press]) {
    let (tall, gap) = (size * 2.8, size * 0.6);
    let mut order = spot.order;
    for (line, row) in rows(presses, size, spot.room).iter().enumerate() {
        let across = row.iter().map(|(_, wide)| wide + gap).sum::<f32>() - gap;
        let spare = spot.room - across;
        let more = if spot.side == Side::Fill { spare / row.len() as f32 } else { 0.0 };
        let mut x = match spot.side {
            Side::Left | Side::Fill => spot.left,
            Side::Middle => spot.left + spare / 2.0,
            Side::Right => spot.left + spare,
        };
        for (at, wide) in row {
            let wide = wide + more;
            let press = &presses[*at];
            let (fill, color) = match (press.main, spot.card) {
                (true, _) => (theme.accent, theme.on_accent),
                (false, true) => (raised(theme), theme.text),
                (false, false) => (black(160), WHITE),
            };
            let button = Pill {
                off: !press.works,
                key: press.key,
                words: &press.words,
                spoken: &press.spoken,
                rect: Rect::new(x, spot.top + line as f32 * (tall + gap), wide, tall),
                action: Action::App(press.key),
                fill,
                color,
                focus: Some(Focus { order, group: Some(format!("{}/{line}", spot.group)) }),
            };
            pill(scene, size, button);
            order += 1;
            x += wide + gap;
        }
    }
}

/// Words on their own, which a screen reader reads where they stand.
fn say(scene: &mut Scene, key: &str, rect: Rect, scroller: Option<usize>, words: &str, style: TextStyle, role: Role) {
    if words.is_empty() {
        return;
    }
    let node = scene.push(key, rect, scroller, Paint::Text { text: words.to_owned(), style });
    node.access = Some(Access::new(role, words));
}

fn boxed(color: Rgba, radius: f32, border: Option<(f32, Rgba)>) -> Paint {
    Paint::Box { fill: Fill::Solid(color), radius, border }
}

fn logo(scene: &mut Scene, key: &str, rect: Rect, scroller: Option<usize>, url: &str) {
    let paint = Paint::Image { url: url.to_owned(), fill: false, radius: 0.0, placeholder: Rgba::TRANSPARENT };
    scene.push(key, rect, scroller, paint);
}

/// Everything over the picture that isn't in the session itself.
pub struct Over<'a> {
    /// The theme of the banner and of what is on next, in live TV's look.
    pub tv: &'a Theme,
    pub watch: &'a Watch,
    pub channel: Option<&'a Channel>,
    /// The channel's number and name.
    pub heading: &'a str,
    /// The number being typed, and the channel it means so far.
    pub typed: &'a str,
    pub typed_name: &'a str,
    pub captions: Captions<'a>,
    pub muted: bool,
    pub fullscreen: bool,
    /// There is a channel that was watched before this one.
    pub last: bool,
    /// The guide offers a choice of looks, and this is a television.
    pub dress: bool,
    pub can_record: bool,
    /// What is on is being recorded, or will be.
    pub recording: bool,
    pub reminded: bool,
    /// What the banner says.
    pub banner: &'a Banner,
    /// A finger or a mouse is in hand, so the banner has a button of its own.
    pub pointer: bool,
    /// When the programme is on again, in words.
    pub again: &'a str,
    pub toast: Option<(&'a str, bool)>,
}

/// `4.1 A channel`.
pub fn named(number: &str, name: &str) -> String {
    [number, name].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Whether what is on can be gone back to the start of.
fn goes_over(over: &Over<'_>) -> bool {
    let start = over.watch.programme(over.channel).map(|now| now.start as f64);
    over.watch.starts_over() || start.zip(over.watch.kept()).is_some_and(|(start, (kept, _))| start >= kept)
}

/// The picture, and what is over it now.
pub fn channel(viewport: &Viewport, theme: &Theme, over: &Over<'_>) -> Scene {
    let (width, height) = viewport.size;
    let size = base(viewport);
    let watch = over.watch;
    let mut scene = Scene::new(SCENE, viewport.size, theme);
    if let Some(refusal) = &watch.refusal {
        if watch.panel.is_none() {
            problem(&mut scene, viewport, theme, over, refusal);
        }
        number(&mut scene, viewport, over);
        if let Some((words, bad)) = over.toast {
            toast_over_picture(&mut scene, viewport, theme, words, bad);
        }
        return scene;
    }
    scene.background = Rgba::TRANSPARENT;
    let everything = Rect::new(0.0, 0.0, width, height);
    scene.push("video", everything, None, Paint::Video);
    let panel = watch.panel.is_some();
    let node = scene.push("picture", everything, None, Paint::None);
    node.action = Some(Action::App(PICTURE));
    node.access = Some(Access::new(Role::Button, if panel { "Close" } else { "Show or hide the controls" }));
    bug(&mut scene, viewport, over);

    if !watch.started {
        starting(&mut scene, viewport, theme, over);
    } else if watch.status.state == State::Loading {
        let rect = Rect::new((width - size * 12.0) / 2.0, (height - size * 2.8) / 2.0, size * 12.0, size * 2.8);
        chip(&mut scene, "live/waiting", rect, size, "One moment…");
    }
    if watch.controls() {
        controls(&mut scene, viewport, theme, over);
    } else if !panel {
        if watch.banner_until.is_some() {
            banner(&mut scene, viewport, over.tv, over, false);
        } else if watch.up_next() {
            banner(&mut scene, viewport, over.tv, over, true);
        }
        if watch.break_now().is_some() {
            let presses = [press(SKIP, "Skip break", "Skip this break").main()];
            let wide = presses[0].wide(size);
            let inset = placed(viewport).insets;
            let spot = Spot {
                left: width - inset.right - if viewport.tv { 0.0 } else { size * 2.0 } - wide,
                top: height - inset.bottom - size * 17.0,
                room: wide,
                order: 5,
                group: "live/skip",
                card: false,
                side: Side::Right,
            };
            flow(&mut scene, theme, size, &spot, &presses);
            scene.default_focus = Some(NodeId::of(SKIP));
        }
    }
    // Subtitles move up above whatever is at the foot, and stand on its shade.
    let foot = if watch.panel == Some(Panel::Mini) {
        Some(placed(viewport).insets.bottom + mini_high(&placed(viewport)) + size)
    } else {
        let top = ["live/heading", "live/banner"].iter().find_map(|key| scene.node(NodeId::of(key)));
        top.map(|node| height - node.rect.y + size)
    };
    super::captions(&mut scene, viewport, size, &over.captions, foot);
    number(&mut scene, viewport, over);
    if let Some((words, bad)) = over.toast {
        toast_over_picture(&mut scene, viewport, theme, words, bad);
    }
    scene
}

/// The number being typed, and the channels it may mean.
fn number(scene: &mut Scene, viewport: &Viewport, over: &Over<'_>) {
    if over.typed.is_empty() {
        return;
    }
    let size = watched(viewport);
    let inset = placed(viewport).insets;
    // The number large, and beside it smaller what it means so far.
    let (large, small) = (size * 1.9, size * 1.05);
    let (digits, names) = (about_wide(over.typed, large) + size * 0.4, about_wide(over.typed_name, small));
    let most = viewport.size.0 - inset.left - inset.right - size * 3.0;
    let between = if over.typed_name.is_empty() { 0.0 } else { size };
    let wide = (digits + between + names + size * 2.8).min(most);
    let rect = Rect::new(viewport.size.0 - inset.right - size * 1.5 - wide, inset.top + size * 5.5, wide, size * 4.0);
    let node = scene.push("live/number", rect, None, boxed(black(215), size, None));
    node.access = Some(Access::new(Role::Status, format!("{} {}", over.typed, over.typed_name).trim_end()));
    let mut put = |key: &str, x: f32, wide: f32, words: &str, style: TextStyle| {
        let high = style.size * 1.3;
        let at = Rect::new(x, rect.y + (rect.h - high) / 2.0, wide, high);
        scene.push(key, at, None, Paint::Text { text: words.to_owned(), style });
    };
    let x = rect.x + size * 1.4;
    put("live/number/digits", x, digits, over.typed, TextStyle::new(large, WHITE).bold());
    let x = x + digits + between;
    let style = TextStyle::new(small, WHITE.with_opacity(0.85));
    put("live/number/names", x, (rect.right() - size * 1.4 - x).max(0.0), over.typed_name, style);
}

fn chip(scene: &mut Scene, key: &str, rect: Rect, size: f32, words: &str) {
    let node = scene.push(key, rect, None, boxed(black(200), rect.h / 2.0, None));
    node.access = Some(Access::new(Role::Status, words));
    let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.3) / 2.0, rect.w, size * 1.3);
    let style = TextStyle::new(size, WHITE).bold().centered();
    scene.push(&format!("{key}/words"), inside, None, Paint::Text { text: words.to_owned(), style });
}

/// On its way: which channel, over nothing yet.
fn starting(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>) {
    let size = watched(viewport);
    let (left, wide) = column(viewport, size * 30.0);
    let middle = viewport.size.1 / 2.0;
    dimmed(scene, viewport, "live/starting/dim");
    let words = if over.heading.is_empty() { "Tuning…".to_owned() } else { format!("Tuning to {}…", over.heading) };
    let style = TextStyle::new(size * 1.3, WHITE).bold().centered();
    say(scene, "live/starting", Rect::new(left, middle - size, wide, size * 1.8), None, &words, style, Role::Status);
    // One of three marks is lit, the next one each time this is drawn.
    let lit = (crate::livetv::seconds() * 2.0) as u64 % 3;
    for dot in 0..3_u8 {
        let color = if u64::from(dot) == lit { theme.accent } else { WHITE.with_opacity(0.4) };
        let x = viewport.size.0 / 2.0 + (f32::from(dot) - 1.0) * size * 1.4 - size * 0.35;
        let rect = Rect::new(x, middle + size * 1.6, size * 0.7, size * 0.7);
        scene.push(&format!("live/starting/{dot}"), rect, None, boxed(color, size * 0.35, None));
    }
}

/// The channel's own logo in a corner of the picture, where the channel has it so.
fn bug(scene: &mut Scene, viewport: &Viewport, over: &Over<'_>) {
    let watch = over.watch;
    let Some(tuned) = watch.tuned.as_ref().filter(|_| watch.started && watch.bug()) else { return };
    let url = [&tuned.logo, &tuned.made].into_iter().find(|url| !url.is_empty());
    let (Some(bug), Some(url)) = (&tuned.bug, url) else { return };
    let (width, height) = viewport.size;
    let high = height * (bug.size.clamp(3, 30) as f32) / 100.0;
    let (wide, edge) = (high * 1.8, height * 0.05);
    let x = if bug.corner.ends_with("left") { edge } else { width - edge - wide };
    let y = if bug.corner.starts_with("top") { edge } else { height - edge - high };
    logo(scene, "live/bug", Rect::new(x, y, wide, high), None, url);
}

/// How far a programme is, as a thin line.
fn progress(scene: &mut Scene, key: &str, theme: &Theme, track: Rect, scroller: Option<usize>, part: f32, dark: bool) {
    // A look whose lines are bright would otherwise look like a programme already over.
    let ground = if dark { WHITE.with_opacity(0.3) } else { theme.border.with_opacity(0.3) };
    scene.push(key, track, scroller, boxed(ground, track.h / 2.0, None));
    let gone = Rect { w: track.w * part, ..track };
    if gone.w > track.h {
        scene.push(&format!("{key}/gone"), gone, scroller, boxed(theme.accent, track.h / 2.0, None));
    }
}

/// What is really on a channel, when that isn't what the guide says is on, such as in a break.
fn really(watch: &Watch) -> Option<String> {
    let tuned = watch.tuned.as_ref().filter(|_| !watch.when.past())?;
    let playing = tuned.playing.as_ref().filter(|playing| playing.on_at(watch.at()))?;
    let same = tuned.now.as_ref().is_some_and(|now| now.title == playing.title);
    (!same && !playing.title.is_empty()).then(|| format!("Playing: {}", playing.title))
}

fn joined(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("  ·  ")
}

fn coming(next: &Programme) -> String {
    format!("Next: {} {}", wall(next.start).unwrap_or_default(), next.title)
}

/// Where something at the foot of the picture goes: centred over it, and never wider than is read at a glance.
fn foot(viewport: &Viewport, high: f32) -> Rect {
    let size = base(viewport);
    let placed = placed(viewport);
    let inset = placed.insets;
    let edge = if viewport.tv { 0.0 } else { size };
    let room = viewport.size.0 - inset.left - inset.right - edge * 2.0;
    let wide = if viewport.tv { room } else { room.min(size * 60.0) };
    let x = inset.left + edge + (room - wide) / 2.0;
    Rect::new(x, viewport.size.1 - inset.bottom - edge - high, wide, high)
}

/// The channel and what is on it, along the whole foot of the picture, on a shade. `next`: it is about what comes
/// after.
fn banner(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>, next: bool) {
    let size = base(viewport);
    let shown = over.banner;
    let after = over.watch.next(over.channel).filter(|_| next);
    if next && after.is_none() {
        return;
    }
    let channel = named(&shown.number, &shown.name);
    let bare = !next && shown.title.is_empty();
    let title = match after {
        Some(after) => after.title.as_str(),
        None if bare => "No program information",
        None => shown.title.as_str(),
    };
    let line = match after {
        Some(after) => joined([after.line(), after.rating.clone()]),
        None => joined([shown.line.clone(), shown.rating.clone()]),
    };
    let hours = after.map_or_else(|| shown.times.clone(), times);
    let part = shown.part.filter(|_| !next);
    // Across a room the lines that are read are no smaller than 28 on a screen 1080 high.
    let small = if viewport.tv { size * 1.16 } else { size * 0.95 };
    let badges = if next { String::new() } else { shown.badges.join("  ·  ") };
    let coming = if next { "" } else { shown.next.as_str() };

    // The words keep to the safe part; the shade under them reaches the edges.
    let inset = placed(viewport).insets;
    let edge = if viewport.tv { 0.0 } else { size };
    let (width, height) = viewport.size;
    let mut card = Rect::new(inset.left + edge, 0.0, width - inset.left - inset.right - edge * 2.0, 0.0);
    // A television's title is 40 of its 1080.
    let title_size = if viewport.tv { height / 27.0 } else { size * 1.6 };
    let narrow = card.w < size * 36.0;
    let url = shown.logo.as_deref().filter(|_| !narrow);
    let button = press(INFO, "More info", "About this program");
    let button_wide = if over.pointer && !next && !bare { button.wide(size) } else { 0.0 };
    // What stands under each other, each with its own height, so that nothing missing leaves a hole.
    let line_h = if line.is_empty() { 0.0 } else { size * 1.7 };
    let hours_h = if hours.is_empty() { 0.0 } else { size * 1.8 };
    let coming_h = if coming.is_empty() && (narrow || badges.is_empty()) { 0.0 } else { size * 1.7 };
    // On a phone the badges and the button share a row of their own.
    let foot_h = match () {
        () if !narrow => 0.0,
        () if button_wide > 0.0 => size * 3.4,
        () if !badges.is_empty() => size * 1.7,
        () => 0.0,
    };
    let least = if button_wide > 0.0 && !narrow { size * 5.2 } else { 0.0 };
    let title_h = title_size * 1.5;
    let high = (size * 1.7 + title_h + line_h + hours_h + coming_h + foot_h).max(least) - size * 0.3;
    card = Rect::new(card.x, height - inset.bottom - edge - size * 0.5 - high, card.w, high);

    let label = if next { format!("Up next on {channel}") } else { channel };
    let said = joined([label.clone(), title.to_owned(), hours.clone(), coming.to_owned()]);
    // Dark enough behind the top line for white words over a white picture, and darker towards the foot.
    let from = (card.y - size * 5.0).max(0.0);
    let ground = |top, foot| Paint::Box { fill: Fill::Vertical(black(top), black(foot)), radius: 0.0, border: None };
    // A television's banner is no card either: the same fade from the foot, in the colour of its look's ground.
    let tv = viewport.tv;
    let node = if tv {
        let fade = |top: f32, foot: f32| Paint::Box {
            fill: Fill::Vertical(theme.card.with_opacity(top), theme.card.with_opacity(foot)),
            radius: 0.0,
            border: None,
        };
        scene.push("shade/soft", Rect::new(0.0, from, width, card.y - from), None, fade(0.0, 0.84));
        scene.push("live/banner", Rect::new(0.0, card.y, width, height - card.y), None, fade(0.84, 0.97))
    } else {
        scene.push("shade/soft", Rect::new(0.0, from, width, card.y - from), None, ground(0, 190));
        scene.push("live/banner", Rect::new(0.0, card.y, width, height - card.y), None, ground(190, 235))
    };
    let (ink, faint) = if tv { (theme.text, theme.text_secondary) } else { (WHITE, WHITE.with_opacity(0.85)) };
    node.access = Some(Access::new(Role::Status, said));
    node.action = Some(Action::App(super::SHEET));
    let mut x = card.x;
    if let Some(url) = url {
        let at = Rect::new(x, card.y + (card.h - size * 5.0) / 2.0, size * 7.0, size * 5.0);
        logo(scene, "live/banner/logo", at, None, url);
        x += size * 8.4;
    }
    let right = card.right();
    let room = right - x;
    let aside = if narrow || button_wide == 0.0 { 0.0 } else { button_wide + size };
    let soft = TextStyle::new(small, faint);
    let mut put = |key: &str, x: f32, y: f32, wide: f32, style: TextStyle, words: &str| {
        if !words.is_empty() {
            let high = style.size * 1.4;
            let paint = Paint::Text { text: words.to_owned(), style };
            scene.push(key, Rect::new(x, y, wide, high), None, paint);
        }
    };
    let ends = |style: &TextStyle| TextStyle { align: Align::Right, ..*style };
    let mut y = card.y;
    put("live/banner/channel", x, y, room - size * 6.0, soft.bold(), &label);
    put("live/banner/clock", right - size * 5.5, y, size * 5.5, ends(&soft), &shown.clock);
    y += size * 1.7;
    let style = if bare { TextStyle::new(size * 1.2, ink) } else { TextStyle::new(title_size, ink).bold() };
    put("live/banner/title", x, y, room - aside, style, title);
    let title_y = y;
    y += title_h;
    put("live/banner/line", x, y, room - aside, soft, &line);
    y += line_h;
    // The hours stand at the two ends of the line of time.
    let (from, to) = hours.split_once('–').unwrap_or((hours.as_str(), ""));
    let ends_w = |words: &str| about_wide(words, small) + size * 0.8;
    let mut track = None;
    if part.is_some() && !to.is_empty() {
        put("live/banner/times", x, y, ends_w(from), soft, from);
        put("live/banner/until", right - ends_w(to), y, ends_w(to), ends(&soft), to);
        let wide = room - ends_w(from) - ends_w(to);
        track = Some(Rect::new(x + ends_w(from), y + small * 0.7 - 2.5, wide.max(size), 5.0));
    } else {
        put("live/banner/times", x, y, room, soft, &hours);
    }
    y += hours_h;
    let badge_wide = if narrow || badges.is_empty() { 0.0 } else { about_wide(&badges, small) + size };
    put("live/banner/next", x, y, room - badge_wide - size, soft, coming);
    if narrow {
        let y = y + coming_h + (foot_h - small * 1.4).max(0.0) / 2.0;
        put("live/banner/badges", x, y, room - button_wide - size, soft, &badges);
    } else {
        put("live/banner/badges", right - badge_wide, y, badge_wide, ends(&soft), &badges);
    }
    if let (Some(part), Some(track)) = (part, track) {
        progress(scene, "live/banner/progress", theme, track, None, part, !tv);
        let done = f64::from(part.clamp(0.0, 1.0)) * 100.0;
        if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of("live/banner/progress")) {
            node.access =
                Some(Access::new(Role::Progress, "How far the program is").range(Range::percent(done.round())));
        }
    }
    if button_wide > 0.0 {
        let top = if narrow { card.bottom() - size * 2.8 } else { title_y + size * 0.2 };
        let left = right - button_wide;
        let group = "live/banner/more";
        let spot = Spot { left, top, room: button_wide, order: 2, group, card: true, side: Side::Right };
        flow(scene, theme, size, &spot, &[button]);
    }
}

/// Whether these, filled as `lines` fills them, take a third row.
fn too_many(controls: &[Control<'_>], gap: f32, room: f32) -> bool {
    let (mut rows, mut used) = (1, -gap);
    for control in controls {
        if used + gap + control.wide > room && used > 0.0 {
            (rows, used) = (rows + 1, control.wide);
        } else {
            used += gap + control.wide;
        }
    }
    rows > 2
}

/// How rows of controls are filled: as many to a row as fit.
fn lines<'a>(controls: Vec<Control<'a>>, gap: f32, room: f32) -> Vec<Vec<Control<'a>>> {
    let mut lines: Vec<Vec<Control<'a>>> = Vec::new();
    for control in controls {
        match lines.last_mut() {
            Some(line) if row_width(line, gap) + gap + control.wide <= room => line.push(control),
            _ => lines.push(vec![control]),
        }
    }
    // One left over on its own takes another down to it.
    if let [.., before, last] = lines.as_mut_slice()
        && last.len() == 1
        && before.len() > 2
        && let Some(control) = before.pop()
    {
        last.insert(0, control);
    }
    lines
}

/// The controls, laid out as a film's: the way back and what opens something else along the top, and at the foot what is
/// on, the line of time, the transport in the middle, and under it what else can be done.
fn controls(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>) {
    let size = watched(viewport);
    let (width, height) = viewport.size;
    let watch = over.watch;
    let inset = placed(viewport).insets;
    // The banner's sizes, which this stands in the place of.
    let (small, title_size) = if viewport.tv { (size, height / 27.0) } else { (size * 0.9, size * 1.6) };
    let phone = width < 600.0;
    // A finger needs more to hit than a pointer.
    let u = if phone { size.max(18.0) } else { size };
    let edge = if viewport.tv { 0.0 } else { size };
    let (left, right) = (inset.left + edge, width - inset.right - edge);
    let room = right - left;
    let late = watch.behind();
    let ready = watch.started;
    let few = tight(viewport);
    let named = |words: &'static str| (!phone).then_some(words);

    let mut top = vec![
        Control::chip(CHANNELS, Some(CHANNELS_ICON), named("Channels"), "Channels, and what is on them", u),
        Control::chip(INFO, Some(INFO_ICON), named("Info"), "About this program", u),
        Control::chip(SETTINGS, Some(bar::MORE), named("Settings"), "Sound, subtitles and quality", u),
    ];
    // With no pointer there's nothing to reach a corner or a window with.
    if !viewport.tv {
        top.push(Control::chip(CORNER, Some(bar::MINI_ICON), named("Mini"), "Play in the corner of the page", u));
        let (mark, spoken) =
            if over.fullscreen { (bar::WINDOW_ICON, "Leave full screen") } else { (bar::FULL_ICON, "Full screen") };
        top.push(Control::chip(FULLSCREEN, Some(mark), None, spoken, u));
    }

    let (mark, word) =
        if watch.status.state == State::Paused { (bar::PLAY, "Play") } else { (bar::PAUSE, "Pause") };
    let mut play = Control::icon(PLAY, mark, word, u);
    (play.wide, play.on, play.off) = (u * 3.0, true, !ready);
    let mut rewind = Control::chip(REWIND, None, Some("−10"), "Back 10 seconds", u);
    rewind.off = !ready;
    let mut forward = Control::chip(FORWARD, None, Some("+30"), "On 30 seconds", u);
    forward.off = !ready || late.is_none();
    let transport = vec![
        Control::chip(DOWN, None, Some("Ch −"), "Channel down", u),
        rewind,
        play,
        forward,
        Control::chip(UP, None, Some("Ch +"), "Channel up", u),
    ];

    let mut more = Vec::new();
    if goes_over(over) {
        more.push(Control::chip(OVER, None, Some("Start over"), "Watch this program from its start", u));
    }
    if late.is_some() || watch.when.past() {
        more.push(Control::chip(LIVE, None, Some("Back to live"), "Go back to what is on now", u));
    }
    if watch.break_now().is_some() {
        more.push(Control::chip(SKIP, None, Some("Skip break"), "Skip this break", u));
    }
    if over.can_record {
        let (words, spoken) =
            if over.recording { ("Recording", "Recording. Change it") } else { ("Record", "Record this") };
        let mut record = Control::chip(RECORD, Some(RECORD_ICON), Some(words), spoken, u);
        record.on = over.recording;
        more.push(record);
    }
    more.push(Control::chip(GUIDE, Some(GUIDE_ICON), Some("Guide"), "TV guide", u));
    more.push(Control::chip(MINI, None, Some("Mini guide"), "Mini guide", u));
    if over.dress {
        more.push(Control::chip(DRESS, None, Some("Look"), "How live TV looks", u));
    }
    // What is seldom pressed comes where the window is wide, and otherwise where it takes no third row.
    let rows = more.len();
    {
        more.push(Control::chip(RECENT, None, Some("Recent"), "Channels watched lately", u));
        if over.last {
            more.push(Control::chip(LAST, None, Some("Last channel"), "The channel watched before this one", u));
        }
        if let Some(channel) = over.channel {
            let (mark, spoken) = if channel.favourite {
                (STAR, "Remove from favorites")
            } else {
                (STAR_LINE, "Add to favorites")
            };
            more.push(Control::chip(FAVOURITE, Some(mark), Some("Favorite"), spoken, u));
        }
        let (mark, spoken) = if over.muted { (bar::MUTED, "Sound on") } else { (bar::SOUND, "Mute") };
        more.push(Control::chip(MUTE, Some(mark), None, spoken, u));
    }

    let gap = u * 0.5;
    if few && (phone || height < 600.0 || row_width(&more, gap) > room * 2.0 || too_many(&more, gap, room)) {
        more.truncate(rows);
    }
    let more = lines(more, gap, room);
    let (chip_h, apart) = (u * 2.35, u * 0.55);
    let more_h = more.len() as f32 * (chip_h + apart) - apart;
    let more_y = height - inset.bottom - edge - more_h;
    let row = more_y - u * 0.8 - u * 1.5;
    let now = watch.programme(over.channel);
    let security = watch.tuned.as_ref().and_then(|tuned| tuned.security.as_ref());
    let badges = over.banner.badges.join("  ·  ");
    // Where it's narrow, what the stream has goes under what is next, still at the end.
    let narrow = room < size * 36.0;
    let words = joined([
        now.map(Programme::line).unwrap_or_default(),
        over.banner.rating.clone(),
        really(watch).unwrap_or_default(),
        security.map(|security| security.label.clone()).unwrap_or_default(),
    ]);
    let below = if narrow && !badges.is_empty() { size * 3.0 } else { size * 1.7 };
    let track = Rect::new(left, row - u * 1.5 - u * 1.2 - below, room, 6.0);
    let folds = if about_wide(&words, small) > room { 2.0 } else { 1.0 };
    let head_y = track.y - size * (4.8 + folds * 1.25);

    let shade = |from, to| Paint::Box { fill: Fill::Vertical(from, to), radius: 0.0, border: None };
    let from = head_y - size * 5.0;
    scene.push("shade", Rect::new(0.0, from, width, head_y - from), None, shade(black(0), black(190)));
    scene.push("shade/low", Rect::new(0.0, head_y, width, height - head_y), None, shade(black(190), black(235)));
    let top_h = inset.top + size * 7.0;
    scene.push("shade/top", Rect::new(0.0, 0.0, width, top_h), None, shade(black(190), black(0)));

    // The way back on the left, and what opens something else on the right.
    let middle = inset.top + edge + u * 1.25;
    let mut back = Control::icon(BACK, bar::BACK, "Back", u);
    back.order = 1000;
    back.draw(scene, theme, u, left, middle, "live/top");
    let mut x = right - row_width(&top, gap);
    for (at, mut control) in top.into_iter().enumerate() {
        control.order = 1001 + at as u32;
        let wide = control.wide;
        control.draw(scene, theme, u, x, middle, "live/top");
        x += wide + gap;
    }

    // What is on, above the line of time.
    let style = TextStyle::new(size, WHITE.with_opacity(0.85)).bold();
    say(scene, "live/heading", Rect::new(left, head_y, room, size * 1.4), None, over.heading, style, Role::Heading);
    let title = now.map_or("No program information", |now| now.title.as_str());
    let style = TextStyle::new(title_size, WHITE).bold();
    say(scene, "live/title", Rect::new(left, head_y + size * 1.5, room, size * 2.2), None, title, style, Role::Text);
    let style = TextStyle::new(small, WHITE.with_opacity(0.85)).lines(2);
    let at = Rect::new(left, head_y + size * 3.8, room, small * 1.4 * folds);
    say(scene, "live/line", at, None, &words, style, Role::Text);

    timeline(scene, theme, size, (track, head_y, small), over, late.as_deref());
    let under_y = track.y + size * 1.1;
    let style = TextStyle::new(small, WHITE.with_opacity(0.85)).lines(1);
    let badge_wide = match () {
        () if badges.is_empty() => 0.0,
        () if narrow => room,
        () => (about_wide(&badges, small) + size).min(room * 0.5),
    };
    let next_wide = if narrow || badge_wide == 0.0 { room } else { room - badge_wide - size };
    let at = Rect::new(left, under_y, next_wide, small * 1.4);
    say(scene, "live/next", at, None, &over.banner.next, style, Role::Text);
    let badge_y = if narrow { under_y + size * 1.3 } else { under_y };
    let at = Rect::new(right - badge_wide, badge_y, badge_wide, small * 1.4);
    say(scene, "live/badges", at, None, &badges, TextStyle { align: Align::Right, ..style }, Role::Text);
    let under = more.into_iter().enumerate();
    let under = under.map(|(at, line)| (line, more_y + at as f32 * (chip_h + apart) + chip_h / 2.0));
    let mut order = 1300;
    for (at, (line, middle)) in std::iter::once((transport, row)).chain(under).enumerate() {
        // The picture's middle, which is the controls' too.
        let mut x = left + (room - row_width(&line, gap)) / 2.0;
        for mut control in line {
            control.order = order;
            order += 1;
            let wide = control.wide;
            control.draw(scene, theme, u, x, middle, &format!("live/foot/{at}"));
            x += wide + gap;
        }
    }
    scene.default_focus = Some(NodeId::of(if ready { PLAY } else { CHANNELS }));
}

/// The times the line of time stands for: the programme's, or what is kept where nothing is known of it.
pub fn span(watch: &Watch, channel: Option<&Channel>) -> Option<(f64, f64)> {
    match watch.programme(channel) {
        Some(now) if now.end > now.start => Some((now.start as f64, now.end as f64)),
        _ => watch.kept(),
    }
}

/// The programme as a line: where the picture is, what can be gone back to, where the breaks are and where now is.
/// `state_y`: how high the word for whether it is live goes, at the line's end.
fn timeline(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    (track, state_y, points): (Rect, f32, f32),
    over: &Over<'_>,
    late: Option<&str>,
) {
    let watch = over.watch;
    let Some((start, end)) = span(watch, over.channel) else { return };
    let whole = (end - start).max(1.0);
    let part = |at: f64| ((at - start) / whole).clamp(0.0, 1.0) as f32;
    let state = match (late, watch.when) {
        (Some(late), _) => late.to_owned(),
        (None, When::Now) => "● Live".to_owned(),
        (None, When::Past { .. }) => String::new(),
    };
    let (begins, ends) = (wall(start as i64).unwrap_or_default(), wall(end as i64).unwrap_or_default());
    let small = TextStyle::new(points, WHITE);
    let wide = about_wide("00:00 am", points) + size * 0.4;
    let middle = track.y + track.h / 2.0 - size * 0.6;
    let rect = Rect::new(track.x, middle, wide, size * 1.2);
    say(scene, "live/begins", rect, None, &begins, small, Role::Text);
    let rect = Rect::new(track.right() - wide, middle, wide, size * 1.2);
    say(scene, "live/ends", rect, None, &ends, TextStyle { align: Align::Right, ..small }, Role::Text);
    let rect = Rect::new(track.right() - track.w / 3.0, state_y, track.w / 3.0, size * 1.2);
    say(scene, "live/state", rect, None, &state, TextStyle { align: Align::Right, ..small }, Role::Status);
    let track = Rect::new(track.x + wide + size * 0.5, track.y, (track.w - (wide + size * 0.5) * 2.0).max(size), track.h);

    let gone = (watch.at() - start).clamp(0.0, whole);
    let mut said = format!("{} of {}", super::clock(gone), super::clock(whole));
    if let Some(late) = late {
        said = format!("{said}, {late}");
    }
    seek_bar(scene, theme, track, part(watch.at()), (said, Range::new(0.0, whole, gone)), size);
    if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of("seek")) {
        node.focus = Some(Focus { order: 1200, group: None });
        node.action = Some(Action::App(PLAY));
    }
    let spans = watch.kept().map(|(from, to)| (part(from), part(to))).into_iter().collect();
    let breaks = watch.timeline().map(|timeline| timeline.breaks.as_slice()).unwrap_or_default();
    let edges = breaks.iter().flat_map(|span| [span.start as f64, span.end as f64]);
    // Now is marked too, when the picture isn't there.
    let edges = edges.chain(late.map(|_| watch.server_now())).filter(|edge| start < *edge && *edge < end);
    marks(scene, theme, track, &View { spans, ticks: edges.map(part).collect(), ..View::default() });
}

/// Why a channel can't be watched, and every way on from there.
fn problem(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>, refusal: &Refusal) {
    let size = watched(viewport);
    let mut presses = Vec::new();
    if refusal.may_change() {
        presses.push(press(RETRY, "Try again", "Try again"));
    }
    if over.watch.when.past() {
        presses.push(press(LIVE, "Watch live", "Watch what is on now"));
    }
    if let Refusal::Encrypted { instead: Some(other), .. } = refusal {
        let words = format!("Watch {} instead", named(&other.number, &other.name));
        presses.push(press(INSTEAD, words.clone(), words));
    }
    presses.push(press(UP, "Next channel", "Next channel"));
    if over.last {
        presses.push(press(LAST, "Last channel", "The channel watched before this one"));
    }
    presses.push(press(CHANNELS, "Channels", "Channels, and what is on them"));
    presses.push(press(GUIDE, "Back to the guide", "Back to the TV guide"));
    presses[0].main = true;
    let (left, wide) = column(viewport, size * 46.0);
    let pad = size * 2.0;
    let room = wide - pad * 2.0;
    let lines = (about_wide(refusal.words(), size) / room).ceil().clamp(1.0, 7.0);
    let (first, rest) = presses.split_at(1);
    let side = size * 3.2;
    let under = pad + side + size * 0.6;
    let folds = if about_wide(refusal.heading(), size * 1.4) > room { 2.0 } else { 1.0 };
    let words_y = under + size * (2.3 + folds * 1.9);
    let first_y = words_y + lines * size * 1.45 + size * 1.4;
    let rest_y = first_y + size * 3.6;
    let high = rest_y + rows_high(rest, size, room) + pad;
    let card = Rect::new(left, (viewport.size.1 - high) / 2.0, wide, high);
    let channel = named(&over.banner.number, &over.banner.name);
    let said = format!("{channel}. {}. {}", refusal.heading(), refusal.words());
    let node = scene.push("live/problem", card, None, boxed(theme.card, size, Some((1.0, theme.border))));
    node.access = Some(Access::new(Role::Alert, said));
    let x = card.x + pad;
    // A warning's mark, so that the page says what it is before a word is read.
    let mark = Rect::new(card.x + (card.w - side) / 2.0, card.y + pad, side, side);
    let paint = Paint::Icon { name: format!("outline:{WARNING}"), color: theme.text_secondary };
    scene.push("live/problem/mark", mark, None, paint);
    let soft = TextStyle::new(size, theme.text_secondary).centered();
    let heading = TextStyle::new(size * 1.4, theme.text).bold().centered().lines(2);
    let plain = TextStyle::new(size, theme.text).lines(7).centered();
    for (key, y, high, words, style) in [
        ("live/problem/channel", under, size * 1.4, channel.as_str(), soft),
        ("live/problem/heading", under + size * 1.6, folds * size * 1.9, refusal.heading(), heading),
        ("live/problem/words", words_y, lines * size * 1.45, refusal.words(), plain),
    ] {
        let paint = Paint::Text { text: words.to_owned(), style };
        scene.push(key, Rect::new(x, card.y + y, room, high), None, paint);
    }
    // The way on that is likeliest to help has a line of its own.
    let main = first[0].wide(size).max(size * 18.0).min(room);
    let (left, top) = (x + (room - main) / 2.0, card.y + first_y);
    let spot = Spot { left, top, room: main, order: 1, group: "live/problem/main", card: true, side: Side::Fill };
    flow(scene, theme, size, &spot, first);
    let side = if room < size * 26.0 { Side::Fill } else { Side::Middle };
    let spot = Spot { left: x, top: card.y + rest_y, room, order: 2, group: "live/problem", card: true, side };
    flow(scene, theme, size, &spot, rest);
    scene.default_focus = Some(NodeId::of(presses[0].key));
}

/// How the mini guide is laid out: on a phone each channel has two lines, and only what is on now.
struct Mini {
    rows: f32,
    pitch: f32,
    /// The heading, and the names of the columns under it.
    head: f32,
    narrow: bool,
}

/// `viewport`: the part of the window that is used.
fn mini_shape(viewport: &Viewport) -> Mini {
    let size = base(viewport);
    let narrow = viewport.size.0 - viewport.insets.left - viewport.insets.right < size * 44.0;
    // Across a room a row is 64 high on a screen 1080 high.
    let (rows, head, least, most) = match () {
        () if narrow => (4.0, 3.6, 3.6, 4.0),
        () if viewport.tv => (6.0, 5.2, 2.95, 2.95),
        () => (6.0, 5.0, 2.2, 3.0),
    };
    let pitch = ((viewport.size.1 * 0.5 - size * (head + 2.0)) / rows).clamp(size * least, size * most);
    Mini { rows, pitch, head: head * size, narrow }
}

fn mini_high(viewport: &Viewport) -> f32 {
    let shape = mini_shape(viewport);
    shape.pitch * shape.rows + shape.head + base(viewport) * 2.0
}

/// A few channels at the foot of the picture, the one that plays in their middle: what is on each now, next and later.
/// The picture and its sound go on behind it.
pub fn mini_guide(scene: &mut Scene, viewport: &Viewport, theme: &Theme, list: &Channels<'_>) {
    let size = base(viewport);
    let shape = mini_shape(&placed(viewport));
    let panel = foot(viewport, mini_high(&placed(viewport)));
    let ground = boxed(theme.card.with_opacity(0.95), size, Some((1.0, theme.border)));
    let node = scene.push("live/mini-guide/panel", panel, None, ground);
    node.access = Some(Access::new(Role::Group, "Mini guide"));
    node.action = Some(Action::App(super::SHEET));
    let inner = Rect::new(panel.x + size, panel.y + size, panel.w - size * 2.0, panel.h - size * 2.0);
    let full = press(GUIDE, "Full guide", "Open the full TV guide");
    let wide = full.wide(size);
    let group = "live/mini-guide/head";
    let spot =
        Spot { left: inner.right() - wide, top: inner.y, room: wide, order: 1, group, card: true, side: Side::Right };
    flow(scene, theme, size, &spot, &[full]);
    let style = TextStyle::new(size * 1.15, theme.text).bold();
    let at = Rect::new(inner.x, inner.y + size * 0.65, inner.w - wide - size, size * 1.5);
    say(scene, "live/mini-guide/heading", at, None, "Mini guide", style, Role::Heading);

    let area = Rect::new(inner.x, inner.y + shape.head, inner.w, inner.h - shape.head);
    // The number and the name, then what is on now, next, and later. A television's words are larger (rows of 29 and
    // heads of 25 on a screen 1080 high), and what comes later is left to the full guide.
    let tv = viewport.tv;
    let (row_text, soft_text, head_text) =
        if tv { (size * 1.2, size * 1.2, size * 1.03) } else { (size * 0.95, size * 0.9, size * 0.8) };
    let number_w = size * if tv { 4.4 } else { 3.6 };
    // So it is where four columns would cut most names short, as on a tablet held upright.
    let shares = match () {
        () if tv => [0.24, 0.44, 0.32, 0.0],
        () if area.w < size * 60.0 => [0.27, 0.4, 0.33, 0.0],
        () => [0.2, 0.36, 0.23, 0.21],
    };
    let parts = shares.map(|part: f32| part * area.w);
    let columns =
        [(0.0, parts[0]), (parts[0], parts[1]), (parts[0] + parts[1], parts[2]), (area.w - parts[3], parts[3])];
    if !shape.narrow {
        for ((x, wide), words) in columns.iter().zip(["Channel", "Now", "Next", "Later"]).filter(|(part, _)| part.1 > 0.0) {
            let style = TextStyle::new(head_text, theme.text_secondary).bold();
            let at = Rect::new(area.x + x + size * 0.8, area.y - size * 1.6, wide - size, head_text * 1.35);
            scene.push(&format!("live/mini-guide/{words}"), at, None, Paint::Text { text: words.into(), style });
        }
    }
    let pitch = shape.pitch;
    let count = list.channels.len();
    let content = (count as f32 * pitch).max(1.0);
    let here = list.channels.iter().position(|channel| channel.key == list.current);
    let start = here.map_or(0.0, |at| at as f32 * pitch - (area.h - pitch) / 2.0);
    let offset = list.scrolled.unwrap_or(start).clamp(0.0, (content - area.h).max(0.0));
    let from = (offset / pitch - AHEAD).floor().max(0.0) as usize;
    let to = (((offset + area.h) / pitch + AHEAD).ceil() as usize).min(count);
    let covers = (
        if from == 0 { 0.0 } else { (from as f32 + 2.0) * pitch },
        if to == count { f32::INFINITY } else { ((to as f32 - 2.0) * pitch - area.h).max(0.0) },
    );
    scene.scrollers.push(Scroller {
        id: NodeId::of(LIST),
        parent: None,
        viewport: area,
        axis: Axis::Vertical,
        content,
        offset,
        margin: 0.0,
        reversed: false,
        covers,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    if let Some(note) = list.note {
        let style = TextStyle::new(size, theme.text_secondary).lines(3).centered();
        let at = Rect::new(0.0, area.h / 2.0 - size * 1.5, area.w, size * 4.5);
        say(scene, "live/mini-guide/note", at, scroller, note, style, Role::Status);
    }
    for (at, channel) in list.channels.iter().enumerate().take(to).skip(from) {
        let rect = Rect::new(0.0, at as f32 * pitch, area.w, pitch - size * 0.3);
        let on = channel.key == list.current;
        let key = format!("live/mini-guide/{}", channel.key);
        let now = channel.on_at(list.at);
        let next = channel.after(list.at);
        let later = next.and_then(|next| channel.after(next.start as f64));
        let left = now.map(|now| format!("{} min left", ((now.end as f64 - list.at) / 60.0).ceil().max(0.0) as i64));
        let left = left.unwrap_or_default();
        let timed = |programme: Option<&Programme>| {
            programme.map(|one| format!("{}  {}", wall(one.start).unwrap_or_default(), one.title)).unwrap_or_default()
        };
        let playing = now.map_or("No program information", |now| now.title.as_str());
        let said = joined([named(&channel.number, &channel.name), playing.to_owned(), left.clone(), timed(next)]);
        let ground = if on { raised(theme) } else { theme.background };
        let node = scene.push(&key, rect, scroller, boxed(ground, size * 0.5, None));
        node.focus = Some(Focus { order: 10 + at as u32, group: None });
        node.action = Some(Action::Navigate(format!("native:livePlayer/{}", channel.key)));
        node.access = Some(Access::new(Role::Button, said).selected(on).at(at + 1, count));
        if on {
            // The one that plays has a bar of its colour at its head.
            let mark = Rect::new(rect.x, rect.y + rect.h * 0.18, size * 0.25, rect.h * 0.64);
            scene.push(&format!("{key}/on"), mark, scroller, boxed(theme.accent, size * 0.12, None));
        }
        let mut put = |part: &str, x: f32, y: f32, wide: f32, style: TextStyle, words: &str| {
            if !words.is_empty() {
                let at = Rect::new(rect.x + x, y, wide, style.size * 1.35);
                let paint = Paint::Text { text: words.to_owned(), style };
                scene.push(&format!("{key}/{part}"), at, scroller, paint);
            }
        };
        let soft = || TextStyle::new(soft_text, theme.text_secondary);
        let plain = || TextStyle::new(row_text, theme.text);
        let title = if now.is_some() { plain().bold() } else { soft() };
        let ends = TextStyle { align: Align::Right, ..soft() };
        let star = if channel.favourite { format!("{} ★", channel.name) } else { channel.name.clone() };
        let pad = size * 0.8;
        let left_w = about_wide(&left, soft_text) + size * 0.3;
        if shape.narrow {
            let one = rect.y + (rect.h - size * 2.7) / 2.0;
            let room = rect.w - pad * 2.0;
            put("name", pad, one, room - left_w - size * 0.5, soft(), &named(&channel.number, &star));
            put("left", pad + room - left_w, one, left_w, ends, &left);
            put("now", pad, one + size * 1.4, room, title, playing);
            continue;
        }
        let y = rect.y + (rect.h - row_text * 1.35) / 2.0;
        put("number", pad, y, number_w - size * 0.4, soft(), &channel.number);
        put("name", pad + number_w, y, columns[0].1 - pad - number_w - size * 0.4, plain(), &star);
        let (x, wide) = (columns[1].0 + pad, columns[1].1 - pad);
        put("now", x, y, wide - left_w - size * 1.4, title, playing);
        put("left", x + wide - left_w - size * 0.6, y, left_w, ends, &left);
        put("next", columns[2].0 + pad, y, columns[2].1 - size, soft(), &timed(next));
        if columns[3].1 > 0.0 {
            put("later", columns[3].0 + pad, y, columns[3].1 - size * 1.4, soft(), &timed(later));
        }
    }
    let first = here.filter(|at| (from..to).contains(at));
    let first = first.map(|at| format!("live/mini-guide/{}", list.channels[at].key));
    scene.default_focus = Some(NodeId::of(first.as_deref().unwrap_or(GUIDE)));
}

/// The list of channels with what is on each now and next: the quick list and the small guide in one.
pub struct Channels<'a> {
    pub set: &'a str,
    pub channels: &'a [&'a Channel],
    /// What was typed to find one, whether every channel can be offered when nothing here is it, and whether
    /// programmes to come can be searched.
    pub find: &'a str,
    pub every: bool,
    pub search: bool,
    pub current: &'a str,
    pub at: f64,
    pub scrolled: Option<f32>,
    /// Why there is nothing in it, or that it is on its way.
    pub note: Option<&'a str>,
}

/// How many rows past the edges are drawn, so that focus and a finger have somewhere to go before the next scene.
const AHEAD: f32 = 12.0;

/// How wide that is, in the size of its text: a television's text is larger.
fn aside_wide(viewport: &Viewport) -> f32 {
    if viewport.tv { 30.0 } else { 34.0 }
}

/// A panel at the right of the picture, as tall as what is in it: `high` is that, without its own margins.
fn aside(scene: &mut Scene, viewport: &Viewport, theme: &Theme, name: &str, high: f32) -> Rect {
    let size = watched(viewport);
    let placed = placed(viewport);
    let inset = placed.insets;
    let wide = (size * aside_wide(viewport)).min(placed.size.0 - inset.left - inset.right - size * 2.0);
    let most = placed.size.1 - inset.top - inset.bottom - size * 2.0;
    let high = (high + size * 2.0).min(most);
    // Near the thumb on a phone.
    let low = placed.size.0 < 600.0;
    let top = if low { placed.size.1 - inset.bottom - size - high } else { inset.top + size };
    let panel = Rect::new(placed.size.0 - inset.right - size - wide, top, wide, high);
    let node = scene.push("live/list", panel, None, boxed(theme.card, size, Some((1.0, theme.border))));
    node.access = Some(Access::new(Role::Group, name));
    // A press between the rows isn't a press on the picture.
    node.action = Some(Action::App(super::SHEET));
    Rect::new(panel.x + size, panel.y + size, panel.w - size * 2.0, panel.h - size * 2.0)
}

/// How far apart the rows of a list of channels are.
const PITCH: f32 = 5.6;

/// The rows themselves, only as many as are near what can be seen.
fn channel_rows(scene: &mut Scene, theme: &Theme, size: f32, area: Rect, list: &Channels<'_>, tv: bool) {
    let pitch = size * PITCH;
    let count = list.channels.len();
    let content = (count as f32 * pitch - size * 0.4).max(1.0);
    let here = list.channels.iter().position(|channel| channel.key == list.current);
    let start = here.map_or(0.0, |at| at as f32 * pitch - (area.h - pitch) / 2.0);
    let offset = list.scrolled.unwrap_or(start).clamp(0.0, (content - area.h).max(0.0));
    let from = (offset / pitch - AHEAD).floor().max(0.0) as usize;
    let to = (((offset + area.h) / pitch + AHEAD).ceil() as usize).min(count);
    let covers = (
        if from == 0 { 0.0 } else { (from as f32 + 2.0) * pitch },
        if to == count { f32::INFINITY } else { ((to as f32 - 2.0) * pitch - area.h).max(0.0) },
    );
    scene.scrollers.push(Scroller {
        id: NodeId::of(LIST),
        parent: None,
        viewport: area,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 0.5,
        reversed: false,
        covers,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    if let Some(note) = list.note {
        let style = TextStyle::new(size, theme.text_secondary).lines(4).centered();
        say(scene, "live/list/note", Rect::new(0.0, size, area.w, size * 5.6), scroller, note, style, Role::Status);
    }
    for (at, channel) in list.channels.iter().enumerate().take(to).skip(from) {
        let rect = Rect::new(0.0, at as f32 * pitch, area.w, pitch - size * 0.4);
        channel_row(scene, theme, size, (scroller, rect), list, at, channel, tv);
    }
    if let Some(at) = here.filter(|at| (from..to).contains(at)) {
        scene.default_focus = Some(NodeId::of(&row_key(&list.channels[at].key)));
    }
}

/// Draws the list down the right of the picture, only as much of it as is near what can be seen.
pub fn channels(scene: &mut Scene, viewport: &Viewport, theme: &Theme, list: &Channels<'_>) {
    let size = watched(viewport);
    let mut more = Vec::new();
    if list.every {
        more.push(press(EVERY, "Search every channel", "Search every channel"));
    }
    if list.search {
        more.push(press(PROGRAMMES, "Search programs", "Search programs to come"));
    }
    let used = placed(viewport);
    let room = used.size.0 - used.insets.left - used.insets.right - size * 4.0;
    let under = rows_high(&more, size, room.min(size * (aside_wide(viewport) - 2.0)));
    let head = size * 6.8 + if more.is_empty() { 0.0 } else { under + size * 0.6 };
    let rows = list.channels.len() as f32 * size * PITCH;
    let inner = aside(scene, viewport, theme, "Channels", head + rows.max(size * 6.0));

    let close = press(CLOSE, "Close", "Close");
    let close_w = close.wide(size);
    let group = "live/list/shut";
    let left = inner.right() - close_w;
    let spot = Spot { left, top: inner.y, room: close_w, order: 2, group, card: true, side: Side::Right };
    flow(scene, theme, size, &spot, &[close]);
    // The set's name between the two ways through the sets, in one row however narrow the panel is.
    let (step, gap) = (size * 2.8, size * 0.4);
    let free = inner.w - close_w - size - (step + gap) * 2.0;
    let set_w = (about_wide(list.set, size) + size * 2.6).max(size * 9.0).min(free);
    let steps = [
        (SET_BEFORE, "‹", "The set of channels before".to_owned(), step),
        (SET, list.set, format!("Showing {}. Choose which channels", list.set), set_w),
        (SET_AFTER, "›", "The next set of channels".to_owned(), step),
    ];
    let mut x = inner.x;
    for (key, words, spoken, wide) in steps {
        let button = Pill {
            off: false,
            key,
            words,
            spoken: &spoken,
            rect: Rect::new(x, inner.y, wide, size * 2.8),
            action: Action::App(key),
            fill: raised(theme),
            color: theme.text,
            focus: Some(Focus { order: 1, group: Some("live/list/head".into()) }),
        };
        pill(scene, size, button);
        x += wide + gap;
    }

    let field = Rect::new(inner.x, inner.y + size * 3.4, inner.w, size * 2.8);
    let node = scene.push(FIND, field, None, boxed(theme.background, size * 0.6, Some((1.0, theme.border))));
    node.focus = Some(Focus { order: 3, group: None });
    node.action = Some(Action::App(FIND));
    node.access = Some(Access::new(Role::SearchField, "Find a channel by name or number").value(list.find));
    let (words, colour) = match list.find {
        "" => ("Find by name or number", theme.text_secondary),
        words => (words, theme.text),
    };
    let inside = Rect::new(field.x + size * 0.8, field.y + size * 0.75, field.w - size * 1.6, size * 1.3);
    let paint = Paint::Text { text: words.to_owned(), style: TextStyle::new(size, colour) };
    scene.push("live/list/find/words", inside, None, paint);
    let (top, group) = (field.bottom() + size * 0.6, "live/list/more");
    let spot = Spot { left: inner.x, top, room: inner.w, order: 4, group, card: true, side: Side::Fill };
    flow(scene, theme, size, &spot, &more);
    // Where nothing is found, focus stays with the field that can change that.
    scene.default_focus = Some(NodeId::of(if list.find.is_empty() { SET } else { FIND }));
    let area = Rect::new(inner.x, inner.y + head, inner.w, inner.h - head);
    channel_rows(scene, theme, size, area, list, viewport.tv);
}

/// The channels watched lately, drawn as in the list of all of them.
pub fn recent(scene: &mut Scene, viewport: &Viewport, theme: &Theme, list: &Channels<'_>) {
    let size = watched(viewport);
    let head = size * 3.8;
    let rows = list.channels.len() as f32 * size * PITCH - size * 0.4;
    let inner = aside(scene, viewport, theme, "Recent channels", head + rows.max(size * 5.0));
    let close = press(CLOSE, "Close", "Close");
    let close_w = close.wide(size);
    let left = inner.right() - close_w;
    let group = "live/list/shut";
    let spot = Spot { left, top: inner.y, room: close_w, order: 1, group, card: true, side: Side::Right };
    flow(scene, theme, size, &spot, &[close]);
    let style = TextStyle::new(size * 1.15, theme.text).bold();
    let at = Rect::new(inner.x, inner.y + size * 0.65, inner.w - close_w - size, size * 1.5);
    say(scene, "live/recent/heading", at, None, "Recent channels", style, Role::Heading);
    let first = list.channels.first().map(|channel| row_key(&channel.key));
    scene.default_focus = Some(NodeId::of(first.as_deref().unwrap_or(CLOSE)));
    let area = Rect::new(inner.x, inner.y + head, inner.w, inner.h - head);
    channel_rows(scene, theme, size, area, list, viewport.tv);
}

pub fn row_key(key: &str) -> String {
    format!("live/channel/{key}")
}

fn channel_row(
    scene: &mut Scene,
    theme: &Theme,
    size: f32,
    (scroller, rect): (Option<usize>, Rect),
    list: &Channels<'_>,
    at: usize,
    channel: &Channel,
    tv: bool,
) {
    let on = channel.key == list.current;
    let locked = !channel.encrypted.is_empty();
    let key = row_key(&channel.key);
    let (now, next) = (channel.on_at(list.at), channel.after(list.at));
    let mut said = named(&channel.number, &channel.name);
    for (is, words) in [(channel.favourite, ", favorite"), (locked, ", encrypted")] {
        said.push_str(if is { words } else { "" });
    }
    for (word, programme) in [("now", now), ("next", next)] {
        if let Some(programme) = programme {
            said.push_str(&format!(", {word} {}", programme.title));
        }
    }
    let ground = if on { raised(theme) } else { theme.background };
    let node = scene.push(&key, rect, scroller, boxed(ground, size * 0.6, None));
    node.focus = Some(Focus { order: 10 + at as u32, group: None });
    // An encrypted one opens too: its page says why, and what to watch instead.
    node.action = Some(Action::Navigate(format!("native:livePlayer/{}", channel.key)));
    node.access = Some(Access::new(Role::Button, said).selected(on).at(at + 1, list.channels.len()));
    if on {
        let mark = Rect::new(rect.x, rect.y + rect.h * 0.18, size * 0.25, rect.h * 0.64);
        scene.push(&format!("{key}/on"), mark, scroller, boxed(theme.accent, size * 0.12, None));
    }
    let mut x = rect.x + size * 0.9;
    let picture = channel.picture();
    if let Some(url) = picture {
        let at = Rect::new(x, rect.y + (rect.h - size * 3.4) / 2.0, size * 4.8, size * 3.4);
        logo(scene, &format!("{key}/logo"), at, scroller, url);
    } else {
        let style = TextStyle::new(size * 1.2, theme.text_secondary).bold().centered();
        let paint = Paint::Text { text: channel.number.clone(), style };
        let at = Rect::new(x, rect.y + (rect.h - size * 1.6) / 2.0, size * 4.8, size * 1.6);
        scene.push(&format!("{key}/number"), at, scroller, paint);
    }
    x += size * 5.7;
    let room = rect.right() - size * 0.9 - x;
    // What is known stands in the middle of the row, whether that is two lines or three.
    let high = size * if next.is_some() { 4.5 } else { 2.9 };
    // No smaller than a television shows words at all, so that what is too long is cut at the end of its row.
    let small = size * if tv { 0.87 } else { 0.85 };
    let top = rect.y + (rect.h - high) / 2.0;
    let mut put = |part: &str, y: f32, style: TextStyle, words: String| {
        let at = Rect::new(x, top + y, room, style.size * 1.35);
        scene.push(&format!("{key}/{part}"), at, scroller, Paint::Text { text: words, style });
    };
    let soft = || TextStyle::new(small, theme.text_secondary);
    let star = if channel.favourite { " ★" } else { "" };
    let lock = if locked { " · Encrypted" } else { "" };
    // The number is already there, large, where there is no logo.
    let name = if picture.is_some() { named(&channel.number, &channel.name) } else { channel.name.clone() };
    put("name", 0.0, soft(), format!("{name}{star}{lock}"));
    match now {
        Some(now) => put("now", size * 1.25, TextStyle::new(size, theme.text).bold(), now.title.clone()),
        None => put("now", size * 1.35, soft(), "No program information".to_owned()),
    }
    if let Some(next) = next {
        put("next", size * 3.3, soft(), format!("{}  {}", wall(next.start).unwrap_or_default(), next.title));
    }
    if let Some(now) = now {
        let track = Rect::new(x, top + size * 2.8, room, 3.0);
        progress(scene, &format!("{key}/progress"), theme, track, scroller, now.part(list.at), false);
    }
}

/// More about the programme the picture is in, and what can be done about it.
pub fn about(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>) {
    let size = watched(viewport);
    let watch = over.watch;
    let (left, wide) = column(viewport, size * 46.0);
    let room = wide - size * 4.0;
    let (now, next) = (watch.programme(over.channel), watch.next(over.channel));
    let mut presses = Vec::new();
    if goes_over(over) {
        presses.push(press(OVER, "Watch from the start", "Watch this program from its start"));
    }
    if watch.when.past() || watch.behind().is_some() {
        presses.push(press(LIVE, "Back to live", "Go back to what is on now"));
    }
    if over.can_record {
        presses.push(press(RECORD, if over.recording { "● Recording" } else { "Record" }, "Record this program"));
    }
    if next.is_some() {
        let (words, spoken) = if over.reminded {
            ("Remove reminder", "Remove the reminder for what is next")
        } else {
            ("Remind me of next", "Remind me of what is next")
        };
        presses.push(press(REMIND, words, spoken));
    }
    if now.is_some_and(|now| now.item_id > 0) {
        presses.push(press(TITLE, "Open the title", "Open the title's own page"));
    }
    presses.push(press(GUIDE, "Guide", "TV guide"));
    presses[0].main = true;
    let close = press(CLOSE, "Close", "Close");
    let tuned = watch.tuned.as_ref();
    let description = now
        .map(|now| now.desc.as_str())
        .filter(|words| !words.is_empty())
        .or_else(|| tuned.map(|tuned| tuned.description.as_str()))
        .unwrap_or_default();
    let buttons = rows_high(&presses, size, room);
    let free = viewport.size.1 - viewport.insets.top - viewport.insets.bottom - size * 21.0 - buttons;
    let most = (free / (size * 1.45)).floor().max(1.0);
    let lines = (description.chars().count() as f32 * size * 0.56 / room).ceil().clamp(0.0, most);
    let security = tuned.and_then(|tuned| tuned.security.as_ref());
    let state = security.map(|state| joined([state.label.clone(), state.detail.clone()])).unwrap_or_default();
    let facts = now.map(|now| joined([times(now), now.line(), now.about()])).unwrap_or_default();
    let after = next.map(coming).unwrap_or_default();
    // What doesn't fit one line takes two.
    let folds = |words: &str, points: f32| if about_wide(words, points) > room { 2.0 } else { 1.0 };
    let kept = |words: &str| if words.is_empty() { 0.0 } else { folds(words, size * 0.95) * 1.35 + 0.35 };
    let title = now.map_or(over.heading, |now| now.title.as_str());
    let title_h = folds(title, size * 1.6) * 2.1 + 0.3;
    let said_h = if lines > 0.0 { lines * 1.45 + 0.8 } else { 0.4 };
    let sum = 3.4 + title_h + kept(&facts) + said_h + kept(&after) + kept(over.again) + kept(&state);
    let high = size * (sum + 3.4) + buttons;
    dimmed(scene, viewport, "live/about/dim");
    let card = Rect::new(left, (viewport.size.1 - high) / 2.0, wide, high);
    let node = scene.push("live/about", card, None, boxed(theme.card, size, Some((1.0, theme.border))));
    node.access = Some(Access::new(Role::Group, format!("About {title}")));
    node.action = Some(Action::App(super::SHEET));
    let x = card.x + size * 2.0;
    let mut y = card.y + size * 1.5;
    let shut = close.wide(size);
    let group = "live/about/head";
    let spot = Spot { left: x + room - shut, top: y, room: shut, order: 0, group, card: true, side: Side::Right };
    flow(scene, theme, size, &spot, &[close]);
    let beside = Rect::new(x, y + size * 0.7, room - shut - size, size * 1.4);
    let soft = || TextStyle::new(size * 0.95, theme.text_secondary).lines(2);
    let one = TextStyle::new(size * 0.95, theme.text_secondary).bold();
    say(scene, "live/about/channel", beside, None, over.heading, one, Role::Text);
    y += size * 3.4;
    let words = TextStyle::new(size, theme.text).lines(lines.max(1.0) as usize);
    let large = TextStyle::new(size * 1.6, theme.text).bold().lines(2);
    for (key, high, words, style, role) in [
        ("live/about/title", title_h, title, large, Role::Heading),
        ("live/about/facts", kept(&facts), &facts, soft(), Role::Text),
        ("live/about/words", said_h, description, words, Role::Text),
        ("live/about/next", kept(&after), &after, soft(), Role::Text),
        ("live/about/again", kept(over.again), over.again, soft(), Role::Text),
        ("live/about/state", kept(&state), &state, soft(), Role::Text),
    ] {
        say(scene, key, Rect::new(x, y, room, high * size), None, words, style, role);
        y += high * size;
    }
    let side = if room < size * 26.0 { Side::Fill } else { Side::Left };
    let spot = Spot { left: x, top: y + size * 0.4, room, order: 1, group: "live/about", card: true, side };
    flow(scene, theme, size, &spot, &presses);
    scene.default_focus = Some(NodeId::of(presses[0].key));
}

/// The channel in the corner of a page: the same card as a film's, with the channel's own buttons.
pub fn mini(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    (title, subtitle, paused): (&str, Option<&str>, bool),
    lift: f32,
) -> Vec<NodeId> {
    let (_, nodes) = video::mini(scene, viewport, theme, &super::Mini { title, subtitle, paused }, lift);
    let does = nodes.iter().copied().zip([MINI_PLAY, OPEN, STOP]).chain([(NodeId::of("mini/video"), OPEN)]);
    for (id, name) in does {
        if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == id) {
            node.action = Some(Action::App(name));
        }
    }
    nodes
}

/// What the box in the guide is doing.
pub struct Preview<'a> {
    pub rect: Rect,
    /// The part of the page it scrolls with. None: it stays where it is in the window.
    pub scroller: Option<usize>,
    pub playing: bool,
    pub muted: bool,
    /// What is said in place of the picture: that nothing is on for a moment and what comes, or why it doesn't play.
    pub words: &'a str,
    pub name: &'a str,
}

/// The highlighted channel's picture in the guide: pressing it fills the screen, and its one button is for the sound.
/// What else there is to say of it (its size, hiding it) is in the guide's menu, so that nothing stands over the guide.
pub fn preview(scene: &mut Scene, viewport: &Viewport, theme: &Theme, shown: &Preview<'_>) -> Vec<NodeId> {
    let size = (base(viewport) * 0.8).max(12.0);
    let rect = shown.rect;
    let node = scene.push("live/preview", rect, shown.scroller, boxed(black(255), size * 0.4, None));
    node.action = Some(Action::App(PREVIEW_OPEN));
    node.access = Some(Access::new(Role::Button, format!("Watch {} full screen", shown.name)));
    if shown.playing && shown.words.is_empty() {
        let node = scene.push("live/preview/video", rect, shown.scroller, Paint::Video);
        node.action = Some(Action::App(PREVIEW_OPEN));
    } else {
        let words = if shown.words.is_empty() { "Tuning…" } else { shown.words };
        let style = TextStyle::new(size, WHITE).lines(3).centered();
        // In a small box the words go under the sound button, which would cover the middle.
        let middle = (rect.y + rect.h / 2.0 - size).max(rect.y + size * 3.8);
        let inside = Rect::new(rect.x + size, middle, rect.w - size * 2.0, (rect.y + rect.h - middle).max(size * 1.5));
        say(scene, "live/preview/words", inside, shown.scroller, words, style, Role::Status);
    }
    let sound = if shown.muted { "Sound on" } else { "Sound off" };
    let presses = [press(PREVIEW_SOUND, sound, format!("Preview: {sound}"))];
    let first = scene.nodes.len();
    // A small picture, as on a phone, has a speaker in its corner: the words would cover most of it.
    if rect.w < size * 18.0 {
        let u = size * 0.9;
        let mark = if shown.muted { bar::MUTED } else { bar::SOUND };
        let spoken = format!("Preview: {sound}");
        let mut speaker = Control::chip(PREVIEW_SOUND, Some(mark), None, &spoken, u);
        speaker.order = 90_000;
        let (x, y) = (rect.x + rect.w - speaker.wide - size * 0.3, rect.y + u * 1.18 + size * 0.3);
        speaker.draw(scene, theme, u, x, y, "live/preview");
    } else {
        let spot = Spot {
            left: rect.x,
            top: rect.y + size * 0.5,
            room: (rect.w - size * 0.5).max(size * 8.0),
            order: 90_000,
            group: "live/preview",
            card: true,
            side: Side::Right,
        };
        flow(scene, theme, size, &spot, &presses);
    }
    for node in &mut scene.nodes[first..] {
        node.scroller = shown.scroller;
    }
    presses.iter().map(|press| NodeId::of(press.key)).collect()
}

/// The guide's menu on a narrow window, where the column beside the times has no room for it: at the end of the bar at
/// the top.
pub fn tools_button(scene: &mut Scene, viewport: &Viewport, theme: &Theme) -> NodeId {
    let size = (base(viewport) * 0.8).max(12.0);
    let spot = Spot {
        left: viewport.insets.left,
        top: viewport.insets.top + size * 0.6,
        room: viewport.size.0 - viewport.insets.left - viewport.insets.right - size,
        order: 0,
        group: "live/guide/tools",
        card: true,
        side: Side::Right,
    };
    flow(scene, theme, size, &spot, &[press(TOOLS, "⋯", "Guide menu")]);
    NodeId::of(TOOLS)
}

/// A programme somebody asked to be told of, over whatever is on the screen.
pub fn reminder(scene: &mut Scene, viewport: &Viewport, theme: &Theme, reminder: &Reminder, channel: &str, now: f64) {
    let size = base(viewport);
    let (left, wide) = column(viewport, size * 34.0);
    let card = Rect::new(left, viewport.insets.top + size * 2.0, wide, size * 9.6);
    let starts = reminder.start as f64 - now;
    let when = match starts {
        ..=0.0 => "It has started".to_owned(),
        ..60.0 => "It starts in a moment".to_owned(),
        _ => format!("It starts in {} min", (starts / 60.0).ceil() as i64),
    };
    let words = if channel.is_empty() { when } else { format!("{when} on {channel}") };
    let node = scene.push("live/reminder", card, None, boxed(theme.card, size, Some((2.0, theme.accent))));
    node.access = Some(Access::new(Role::Alert, format!("Reminder: {}. {words}", reminder.title)));
    node.action = Some(Action::App(super::SHEET));
    let (x, room) = (card.x + size * 1.5, card.w - size * 3.0);
    for (key, y, points, color, words) in [
        ("live/reminder/title", 1.2, 1.25, theme.text, &reminder.title),
        ("live/reminder/words", 3.2, 0.95, theme.text_secondary, &words),
    ] {
        let paint = Paint::Text { text: words.clone(), style: TextStyle::new(points * size, color).bold() };
        scene.push(key, Rect::new(x, card.y + y * size, room, points * size * 1.4), None, paint);
    }
    let presses = [
        press(REMINDER_WATCH, "Watch", format!("Watch {}", reminder.title)).main(),
        press(REMINDER_DISMISS, "Dismiss", "Dismiss the reminder"),
    ];
    let top = card.y + size * 5.6;
    let spot = Spot { left: x, top, room, order: 0, group: "live/reminder", card: true, side: Side::Left };
    flow(scene, theme, size, &spot, &presses);
}
