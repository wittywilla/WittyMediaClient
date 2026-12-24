//! A channel being watched: the picture under the whole window, the words about the channel, the controls, the panels
//! over them, and the pages that say why a channel can't be watched. The same on every device: what differs is the size
//! of the window, and that a remote moves between the buttons where a finger presses them.

use witty_scene::{
    Access, Action, Align, Axis, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, Scroller, TextStyle, Theme,
};
use witty_shell::Viewport;

use super::video::{self, View, marks};
use super::{Captions, Pill, WHITE, base, black, column, pill, seek_bar, toast};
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

/// The scene of a channel, by which the app knows its own last one.
pub const SCENE: &str = "Live TV";
/// The scroller of the list of channels.
pub const LIST: &str = "live/list/rows";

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

    fn works(mut self, works: bool) -> Self {
        self.works = works;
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
    /// The rows end at the right.
    right: bool,
}

/// Draws buttons in rows from a top down.
fn flow(scene: &mut Scene, theme: &Theme, size: f32, spot: &Spot<'_>, presses: &[Press]) {
    let (tall, gap) = (size * 2.8, size * 0.6);
    let mut order = spot.order;
    for (line, row) in rows(presses, size, spot.room).iter().enumerate() {
        let across = row.iter().map(|(_, wide)| wide + gap).sum::<f32>() - gap;
        let mut x = spot.left + if spot.right { spot.room - across } else { 0.0 };
        for (at, wide) in row {
            let press = &presses[*at];
            let (fill, color) = match (press.main, spot.card) {
                (true, _) => (theme.accent, theme.on_accent),
                (false, true) => (theme.background, theme.text),
                (false, false) => (black(160), WHITE),
            };
            let button = Pill {
                off: !press.works,
                key: press.key,
                words: &press.words,
                spoken: &press.spoken,
                rect: Rect::new(x, spot.top + line as f32 * (tall + gap), *wide, tall),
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
            toast(&mut scene, viewport, theme, words, bad);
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
    // Subtitles move up above whatever is at the foot.
    let mut under = *viewport;
    if watch.panel == Some(Panel::Mini) {
        under.insets.bottom += mini_high(viewport);
    }
    let raised = watch.controls() || (!panel && (watch.banner_until.is_some() || watch.up_next()));
    super::captions(&mut scene, &under, size, &over.captions, raised);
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
            let spot = Spot {
                left: width - viewport.insets.right - size * 2.0 - wide,
                top: height - viewport.insets.bottom - size * 17.0,
                room: wide,
                order: 5,
                group: "live/skip",
                card: false,
                right: true,
            };
            flow(&mut scene, theme, size, &spot, &presses);
            scene.default_focus = Some(NodeId::of(SKIP));
        }
    }
    number(&mut scene, viewport, over);
    if let Some((words, bad)) = over.toast {
        toast(&mut scene, viewport, theme, words, bad);
    }
    scene
}

/// The number being typed, and the channels it may mean.
fn number(scene: &mut Scene, viewport: &Viewport, over: &Over<'_>) {
    if over.typed.is_empty() {
        return;
    }
    let size = base(viewport);
    let words = format!("{}   {}", over.typed, over.typed_name);
    let words = words.trim_end();
    let wide = (words.chars().count() as f32 * size * 1.1 + size * 3.0).min(viewport.size.0 - size * 4.0);
    let x = viewport.size.0 - viewport.insets.right - size * 2.0 - wide;
    let rect = Rect::new(x, viewport.insets.top + size * 5.5, wide, size * 4.0);
    chip(scene, "live/number", rect, size * 1.7, words);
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
    let size = base(viewport);
    let (left, wide) = column(viewport, size * 30.0);
    let middle = viewport.size.1 / 2.0;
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
    let ground = if dark { WHITE.with_opacity(0.3) } else { theme.border };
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
    let inset = viewport.insets;
    let room = viewport.size.0 - inset.left - inset.right - size * 3.0;
    let wide = room.min(1280.0);
    let x = inset.left + size * 1.5 + (room - wide) / 2.0;
    Rect::new(x, viewport.size.1 - inset.bottom - size * 2.0 - high, wide, high)
}

/// The channel and what is on it, on a card at the foot of the picture. `next`: it is about what comes after.
fn banner(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>, next: bool) {
    let size = base(viewport);
    let watch = over.watch;
    let shown = over.banner;
    let card = foot(viewport, size * 11.0);
    let channel = named(&shown.number, &shown.name);
    let title = if shown.title.is_empty() { "No programme information" } else { &shown.title };
    let said = joined([channel.clone(), title.to_owned(), shown.times.clone(), shown.next.clone()]);
    let ground = boxed(theme.card.with_opacity(0.92), size, Some((1.0, theme.border)));
    let node = scene.push("live/banner", card, None, ground);
    node.access = Some(Access::new(Role::Status, said));
    node.action = Some(Action::App(super::SHEET));
    let mut x = card.x + size * 1.2;
    if let Some(url) = shown.logo.as_deref().filter(|_| card.w > size * 26.0) {
        logo(scene, "live/banner/logo", Rect::new(x, card.y + size * 1.2, size * 7.0, size * 5.0), None, url);
        x += size * 8.4;
    }
    let right = card.right() - size * 1.2;
    let button = press(INFO, "More info", "About this programme");
    let button_wide = if over.pointer && !next { button.wide(size) } else { 0.0 };
    let room = right - x;
    let mut put = |key: &str, y: f32, wide: f32, points: f32, bold: bool, align: Align, words: &str| {
        let style = TextStyle::new(points, if bold { theme.text } else { theme.text_secondary });
        let mut style = if bold { style.bold() } else { style };
        style.align = align;
        let paint = Paint::Text { text: words.to_owned(), style };
        let left = if align == Align::Right { right - wide } else { x };
        scene.push(key, Rect::new(left, card.y + y, wide, points * 1.4), None, paint);
    };
    let small = size * 0.95;
    if next {
        let Some(after) = watch.next(over.channel) else { return };
        put("live/banner/channel", size, room, small, false, Align::Start, "Up next");
        put("live/banner/title", size * 2.6, room, size * 1.5, true, Align::Start, &after.title);
        put("live/banner/line", size * 5.0, room, small, false, Align::Start, &after.line());
        put("live/banner/times", size * 6.6, room, small, false, Align::Start, &times(after));
        return;
    }
    put("live/banner/channel", size, room - size * 5.0, small, false, Align::Start, &channel);
    put("live/banner/clock", size, size * 4.5, small, false, Align::Right, &shown.clock);
    let name = joined([title.to_owned(), shown.rating.clone()]);
    put("live/banner/title", size * 2.6, room - button_wide - size, size * 1.5, true, Align::Start, &name);
    put("live/banner/line", size * 4.9, room - button_wide - size, small, false, Align::Start, &shown.line);
    put("live/banner/times", size * 6.6, size * 8.0, small, false, Align::Start, &shown.times);
    let badges = shown.badges.join("  ·  ");
    let badge_wide = if badges.is_empty() { 0.0 } else { (room * 0.34).min(size * 20.0) };
    put("live/banner/next", size * 8.4, room - badge_wide - size, small, false, Align::Start, &shown.next);
    if !badges.is_empty() {
        put("live/banner/badges", size * 8.4, badge_wide, small, true, Align::Right, &badges);
    }
    if let Some(part) = shown.part {
        let track = Rect::new(x + size * 8.6, card.y + size * 7.1, (room - size * 8.6).max(size), 4.0);
        progress(scene, "live/banner/progress", theme, track, None, part, false);
        let done = f64::from(part.clamp(0.0, 1.0)) * 100.0;
        if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of("live/banner/progress")) {
            node.access =
                Some(Access::new(Role::Progress, "How far the programme is").range(Range::percent(done.round())));
        }
    }
    if button_wide > 0.0 {
        let spot = Spot {
            left: right - button_wide,
            top: card.y + size * 3.1,
            room: button_wide,
            order: 2,
            group: "live/banner/more",
            card: true,
            right: true,
        };
        flow(scene, theme, size, &spot, &[button]);
    }
}

/// The controls: the channel along the top, and what can be done along the foot, under the line of time.
fn controls(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>) {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let watch = over.watch;
    let (left, right) = (inset.left + size * 2.0, width - inset.right - size * 2.0);
    let room = right - left;
    let late = watch.behind();
    let ready = watch.started;

    let mut top = vec![
        press(CHANNELS, "Channels", "Channels, and what is on them"),
        press(INFO, "Info", "About this programme"),
        press(SETTINGS, "Settings", "Sound, subtitles and quality"),
    ];
    // With no pointer there's nothing to reach a corner or a window with.
    if !viewport.tv {
        top.push(press(CORNER, "Small", "Play in the corner of the page"));
        let full = if over.fullscreen { ("Window", "Leave full screen") } else { ("Full screen", "Full screen") };
        top.push(press(FULLSCREEN, full.0, full.1));
    }
    let play = if watch.status.state == State::Paused { "Play" } else { "Pause" };
    let mut foot = vec![
        press(PLAY, play, play).main().works(ready),
        press(REWIND, "−10 s", "Back 10 seconds").works(ready),
        press(FORWARD, "+10 s", "On 10 seconds").works(ready && late.is_some()),
    ];
    if goes_over(over) {
        foot.push(press(OVER, "Start over", "Watch this programme from its start"));
    }
    if late.is_some() || watch.when.past() {
        foot.push(press(LIVE, "Back to live", "Go back to what is on now"));
    }
    if watch.break_now().is_some() {
        foot.push(press(SKIP, "Skip break", "Skip this break"));
    }
    if over.can_record {
        let record = if over.recording { ("● Recording", "Recording. Change it") } else { ("Record", "Record this") };
        foot.push(press(RECORD, record.0, record.1));
    }
    foot.push(press(DOWN, "Channel −", "Channel down"));
    foot.push(press(UP, "Channel +", "Channel up"));
    if over.last {
        foot.push(press(LAST, "Last channel", "The channel watched before this one"));
    }
    foot.push(press(MINI, "Mini guide", "Mini guide"));
    foot.push(press(RECENT, "Recent", "Channels watched lately"));
    if let Some(channel) = over.channel {
        let star = if channel.favourite {
            ("★ Favourite", "Remove from favourites")
        } else {
            ("☆ Favourite", "Add to favourites")
        };
        foot.push(press(FAVOURITE, star.0, star.1));
    }
    let sound = if over.muted { "Sound on" } else { "Mute" };
    foot.push(press(MUTE, sound, sound));
    foot.push(press(GUIDE, "Guide", "TV guide"));

    let shade = |from, to| Paint::Box { fill: Fill::Vertical(from, to), radius: 0.0, border: None };
    let foot_y = height - inset.bottom - size * 1.6 - rows_high(&foot, size, room);
    let track = Rect::new(left, foot_y - size * 1.7, room, 6.0);
    let head_y = track.y - size * 7.0;
    let from = head_y - size * 3.0;
    scene.push("shade", Rect::new(0.0, from, width, height - from), None, shade(black(0), black(225)));
    scene.push("shade/top", Rect::new(0.0, 0.0, width, size * 10.0), None, shade(black(180), black(0)));

    // The way back on the left, and what opens something else on the right.
    let back = [press(BACK, "Back", "Back")];
    let back_w = back[0].wide(size);
    let y = inset.top + size * 1.4;
    let spot = |left, room, order, right| Spot { left, top: y, room, order, group: "live/top", card: false, right };
    flow(scene, theme, size, &spot(left, back_w, 1000, false), &back);
    let rest = left + back_w + size;
    flow(scene, theme, size, &spot(rest, right - rest, 1001, true), &top);

    // What is on, above the line of time.
    let now = watch.programme(over.channel);
    let style = TextStyle::new(size, WHITE.with_opacity(0.85)).bold();
    say(scene, "live/heading", Rect::new(left, head_y, room, size * 1.4), None, over.heading, style, Role::Heading);
    let title = now.map_or("No programme information", |now| now.title.as_str());
    let style = TextStyle::new(size * 1.45, WHITE).bold();
    say(scene, "live/title", Rect::new(left, head_y + size * 1.5, room, size * 2.0), None, title, style, Role::Text);
    let security = watch.tuned.as_ref().and_then(|tuned| tuned.security.as_ref());
    let words = joined([
        now.map(Programme::line).unwrap_or_default(),
        really(watch).unwrap_or_default(),
        watch.next(over.channel).map(coming).unwrap_or_default(),
        security.map(|security| security.label.clone()).unwrap_or_default(),
        over.banner.badges.join("  ·  "),
    ]);
    let style = TextStyle::new(size * 0.9, WHITE.with_opacity(0.85));
    say(scene, "live/line", Rect::new(left, head_y + size * 3.5, room, size * 1.3), None, &words, style, Role::Text);

    timeline(scene, theme, size, track, over, late.as_deref());
    let spot = Spot { left, top: foot_y, room, order: 1300, group: "live/foot", card: false, right: false };
    flow(scene, theme, size, &spot, &foot);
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
fn timeline(scene: &mut Scene, theme: &Theme, size: f32, track: Rect, over: &Over<'_>, late: Option<&str>) {
    let watch = over.watch;
    let Some((start, end)) = span(watch, over.channel) else { return };
    let whole = (end - start).max(1.0);
    let part = |at: f64| ((at - start) / whole).clamp(0.0, 1.0) as f32;
    let third = track.w / 3.0;
    let state = match (late, watch.when) {
        (Some(late), _) => late.to_owned(),
        (None, When::Now) => "● Live".to_owned(),
        (None, When::Past { .. }) => String::new(),
    };
    let words = [
        ("live/begins", wall(start as i64).unwrap_or_default(), Align::Start, Role::Text),
        ("live/state", state, Align::Center, Role::Status),
        ("live/ends", wall(end as i64).unwrap_or_default(), Align::Right, Role::Text),
    ];
    for (at, (key, words, align, role)) in words.into_iter().enumerate() {
        let mut style = TextStyle::new(size * 0.9, WHITE);
        style.align = align;
        let rect = Rect::new(track.x + third * at as f32, track.y - size * 1.7, third, size * 1.2);
        say(scene, key, rect, None, &words, style, role);
    }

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
    let size = base(viewport);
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
    let mut card = foot(viewport, size);
    let room = card.w - size * 4.0;
    let lines = (refusal.words().chars().count() as f32 * size * 0.56 / room).ceil().clamp(1.0, 7.0);
    let high = size * 7.6 + lines * size * 1.45 + rows_high(&presses, size, room);
    card = foot(viewport, high);
    let channel = named(&over.banner.number, &over.banner.name);
    let said = format!("{channel}. {}. {}", refusal.heading(), refusal.words());
    let node = scene.push("live/problem", card, None, boxed(theme.card, size, Some((1.0, theme.border))));
    node.access = Some(Access::new(Role::Alert, said));
    let x = card.x + size * 2.0;
    let soft = TextStyle::new(size, theme.text_secondary).bold();
    let heading = TextStyle::new(size * 1.3, theme.text).bold();
    let plain = TextStyle::new(size, theme.text).lines(7);
    for (key, y, high, words, style) in [
        ("live/problem/channel", 1.0, 1.4, channel.as_str(), soft),
        ("live/problem/heading", 2.6, 1.8, refusal.heading(), heading),
        ("live/problem/words", 4.8, lines * 1.45, refusal.words(), plain),
    ] {
        let paint = Paint::Text { text: words.to_owned(), style };
        scene.push(key, Rect::new(x, card.y + y * size, room, high * size), None, paint);
    }
    let top = card.y + size * 5.8 + lines * size * 1.45;
    let spot = Spot { left: x, top, room, order: 1, group: "live/problem", card: true, right: false };
    flow(scene, theme, size, &spot, &presses);
    scene.default_focus = Some(NodeId::of(presses[0].key));
}

/// How many channels the mini guide shows.
fn mini_rows(viewport: &Viewport) -> f32 {
    if viewport.size.0 < 600.0 { 5.0 } else { 7.0 }
}

fn mini_pitch(viewport: &Viewport) -> f32 {
    let size = base(viewport);
    ((viewport.size.1 * 0.45 - size * 4.6) / mini_rows(viewport)).clamp(size * 2.0, size * 3.2)
}

fn mini_high(viewport: &Viewport) -> f32 {
    mini_pitch(viewport) * mini_rows(viewport) + base(viewport) * 4.6
}

/// A few channels at the foot of the picture, the one that plays in their middle: what is on each now, next and later.
/// The picture and its sound go on behind it.
pub fn mini_guide(scene: &mut Scene, viewport: &Viewport, theme: &Theme, list: &Channels<'_>) {
    let size = base(viewport);
    let panel = foot(viewport, mini_high(viewport));
    let ground = boxed(theme.card.with_opacity(0.94), size, Some((1.0, theme.border)));
    let node = scene.push("live/mini-guide/panel", panel, None, ground);
    node.access = Some(Access::new(Role::Group, "Mini guide"));
    node.action = Some(Action::App(super::SHEET));
    let inner = Rect::new(panel.x + size, panel.y + size * 0.6, panel.w - size * 2.0, panel.h - size * 1.2);
    let full = press(GUIDE, "Full guide", "Open the full TV guide");
    let wide = full.wide(size);
    let spot = Spot {
        left: inner.right() - wide,
        top: inner.y,
        room: wide,
        order: 1,
        group: "live/mini-guide/head",
        card: true,
        right: true,
    };
    flow(scene, theme, size, &spot, &[full]);
    let area = Rect::new(inner.x, inner.y + size * 3.2, inner.w, inner.h - size * 3.2);
    let pitch = mini_pitch(viewport);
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
        let style = TextStyle::new(size, theme.text_secondary).lines(3);
        say(scene, "live/mini-guide/note", Rect::new(0.0, size, area.w, size * 4.5), scroller, note, style, Role::Status);
    }
    // The channel, what is on now, next, and later where there is room for it.
    let parts: &[f32] = if area.w < 600.0 { &[0.3, 0.45, 0.25] } else { &[0.22, 0.34, 0.24, 0.2] };
    for (at, channel) in list.channels.iter().enumerate().take(to).skip(from) {
        let rect = Rect::new(0.0, at as f32 * pitch, area.w, pitch - size * 0.25);
        let on = channel.key == list.current;
        let key = format!("live/mini-guide/{}", channel.key);
        let now = channel.on_at(list.at);
        let next = channel.after(list.at);
        let later = next.and_then(|next| channel.after(next.start as f64));
        let left = now.map(|now| format!("{} min left", ((now.end as f64 - list.at) / 60.0).ceil().max(0.0) as i64));
        let timed = |programme: Option<&Programme>| {
            programme.map(|one| format!("{} {}", wall(one.start).unwrap_or_default(), one.title)).unwrap_or_default()
        };
        let name = named(&channel.number, &channel.name);
        let playing = now.map_or_else(|| "No programme information".to_owned(), |now| now.title.clone());
        let words = [
            if channel.favourite { format!("{name} ★") } else { name.clone() },
            joined([playing, left.unwrap_or_default()]),
            timed(next),
            timed(later),
        ];
        let said = joined([name, words[1].clone(), words[2].clone()]);
        let border = if on { (2.0, theme.accent) } else { (1.0, theme.border) };
        let node = scene.push(&key, rect, scroller, boxed(theme.background, size * 0.5, Some(border)));
        node.focus = Some(Focus { order: 10 + at as u32, group: None });
        node.action = Some(Action::Navigate(format!("native:livePlayer/{}", channel.key)));
        node.access = Some(Access::new(Role::Button, said).selected(on).at(at + 1, count));
        let mut x = rect.x;
        for (column, share) in parts.iter().enumerate() {
            let wide = rect.w * share;
            let color = if column < 2 { theme.text } else { theme.text_secondary };
            let style = TextStyle::new(size * 0.9, color).bold();
            let inside = Rect::new(x + size * 0.6, rect.y + (rect.h - size * 1.2) / 2.0, wide - size, size * 1.2);
            let paint = Paint::Text { text: words[column].clone(), style };
            scene.push(&format!("{key}/{column}"), inside, scroller, paint);
            x += wide;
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

/// Draws the list down the right of the picture, only as much of it as is near what can be seen.
pub fn channels(scene: &mut Scene, viewport: &Viewport, theme: &Theme, list: &Channels<'_>) {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let wide = (size * 34.0).min(width - inset.left - inset.right - size * 2.0);
    let high = height - inset.top - inset.bottom - size * 2.0;
    let panel = Rect::new(width - inset.right - size - wide, inset.top + size, wide, high);
    let node = scene.push("live/list", panel, None, boxed(theme.card, size, Some((1.0, theme.border))));
    node.access = Some(Access::new(Role::Group, "Channels"));
    // A press between the rows isn't a press on the picture.
    node.action = Some(Action::App(super::SHEET));
    let inner = Rect::new(panel.x + size, panel.y + size, panel.w - size * 2.0, panel.h - size * 2.0);
    let set = press(SET, format!("{} ▾", list.set), format!("Showing {}. Choose which channels", list.set));
    let close = press(CLOSE, "Close", "Close");
    let close_w = close.wide(size);
    let group = "live/list/head";
    let spot = |left, room, order| Spot { left, top: inner.y, room, order, group, card: true, right: false };
    let before = press(SET_BEFORE, "‹", "The set of channels before");
    let after = press(SET_AFTER, "›", "The next set of channels");
    flow(scene, theme, size, &spot(inner.x, inner.w - close_w - size, 1), &[before, set, after]);
    flow(scene, theme, size, &spot(inner.right() - close_w, close_w, 2), &[close]);

    let field = Rect::new(inner.x, inner.y + size * 3.6, inner.w, size * 2.8);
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
    let mut more = Vec::new();
    if list.every {
        more.push(press(EVERY, "Search every channel", "Search every channel"));
    }
    if list.search {
        more.push(press(PROGRAMMES, "Search programmes", "Search programmes to come"));
    }
    let under = rows_high(&more, size, inner.w);
    let top = field.bottom() + size * 0.6;
    let spot = Spot { left: inner.x, top, room: inner.w, order: 4, group: "live/list/more", card: true, right: false };
    flow(scene, theme, size, &spot, &more);
    let over = if more.is_empty() { size * 0.4 } else { under + size * 1.2 };
    let start_y = field.bottom() + over;
    let area = Rect::new(inner.x, start_y, inner.w, inner.bottom() - start_y);
    let pitch = size * 5.4;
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
        margin: size * 0.5,
        reversed: false,
        covers,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    if let Some(note) = list.note {
        let style = TextStyle::new(size, theme.text_secondary).lines(4);
        say(scene, "live/list/note", Rect::new(0.0, size, area.w, size * 6.0), scroller, note, style, Role::Status);
    }
    for (at, channel) in list.channels.iter().enumerate().take(to).skip(from) {
        let rect = Rect::new(0.0, at as f32 * pitch, area.w, pitch - size * 0.4);
        channel_row(scene, theme, size, (scroller, rect), list, at, channel);
    }
    let first = here.filter(|at| (from..to).contains(at)).map(|at| row_key(&list.channels[at].key));
    scene.default_focus = Some(NodeId::of(first.as_deref().unwrap_or(SET)));
}

fn row_key(key: &str) -> String {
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
) {
    let on = channel.key == list.current;
    let locked = !channel.encrypted.is_empty();
    let border = if on { (2.0, theme.accent) } else { (1.0, theme.border) };
    let key = row_key(&channel.key);
    let (now, next) = (channel.on_at(list.at), channel.after(list.at));
    let name = named(&channel.number, &channel.name);
    let mut said = name.clone();
    for (is, words) in [(channel.favourite, ", favourite"), (locked, ", encrypted")] {
        said.push_str(if is { words } else { "" });
    }
    for (word, programme) in [("now", now), ("next", next)] {
        if let Some(programme) = programme {
            said.push_str(&format!(", {word} {}", programme.title));
        }
    }
    let node = scene.push(&key, rect, scroller, boxed(theme.background, size * 0.6, Some(border)));
    node.focus = Some(Focus { order: 10 + at as u32, group: None });
    // An encrypted one opens too: its page says why, and what to watch instead.
    node.action = Some(Action::Navigate(format!("native:livePlayer/{}", channel.key)));
    node.access = Some(Access::new(Role::Button, said).selected(on).at(at + 1, list.channels.len()));
    let mut x = rect.x + size * 0.8;
    if let Some(url) = channel.picture() {
        logo(scene, &format!("{key}/logo"), Rect::new(x, rect.y + size * 0.7, size * 4.8, size * 3.4), scroller, url);
    } else {
        let style = TextStyle::new(size * 1.1, theme.text_secondary).bold().centered();
        let paint = Paint::Text { text: channel.number.clone(), style };
        scene.push(&format!("{key}/number"), Rect::new(x, rect.y + size * 1.6, size * 4.8, size * 1.5), scroller, paint);
    }
    x += size * 5.6;
    let room = rect.right() - size * 0.8 - x;
    let mut put = |part: &str, y: f32, points: f32, color, words: String| {
        let style = TextStyle::new(points, color).bold();
        let at = Rect::new(x, rect.y + y, room, points * 1.35);
        scene.push(&format!("{key}/{part}"), at, scroller, Paint::Text { text: words, style });
    };
    let star = if channel.favourite { " ★" } else { "" };
    let lock = if locked { " · Encrypted" } else { "" };
    put("name", size * 0.35, size * 0.8, theme.text_secondary, format!("{name}{star}{lock}"));
    let title = now.map_or_else(|| "No programme information".to_owned(), |now| now.title.clone());
    put("now", size * 1.45, size, theme.text, title);
    if let Some(next) = next {
        let words = format!("{}  {}", wall(next.start).unwrap_or_default(), next.title);
        put("next", size * 3.35, size * 0.8, theme.text_secondary, words);
    }
    if let Some(now) = now {
        let track = Rect::new(x, rect.y + size * 2.95, room, 3.0);
        progress(scene, &format!("{key}/progress"), theme, track, scroller, now.part(list.at), false);
    }
}

/// More about the programme the picture is in, and what can be done about it.
pub fn about(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: &Over<'_>) {
    let size = base(viewport);
    let watch = over.watch;
    let (left, wide) = column(viewport, size * 46.0);
    let room = wide - size * 4.0;
    let (now, next) = (watch.programme(over.channel), watch.next(over.channel));
    let mut presses = vec![press(CLOSE, "Close", "Close").main()];
    if goes_over(over) {
        presses.push(press(OVER, "Watch from the start", "Watch this programme from its start"));
    }
    if watch.when.past() || watch.behind().is_some() {
        presses.push(press(LIVE, "Back to live", "Go back to what is on now"));
    }
    if over.can_record {
        presses.push(press(RECORD, if over.recording { "● Recording" } else { "Record" }, "Record this programme"));
    }
    if next.is_some() {
        let words = if over.reminded { "Remove the reminder for what is next" } else { "Remind me of what is next" };
        presses.push(press(REMIND, words, words));
    }
    if now.is_some_and(|now| now.item_id > 0) {
        presses.push(press(TITLE, "Open the title", "Open the title's own page"));
    }
    presses.push(press(GUIDE, "Guide", "TV guide"));
    let tuned = watch.tuned.as_ref();
    let description = now
        .map(|now| now.desc.as_str())
        .filter(|words| !words.is_empty())
        .or_else(|| tuned.map(|tuned| tuned.description.as_str()))
        .unwrap_or_default();
    let buttons = rows_high(&presses, size, room);
    let free = viewport.size.1 - viewport.insets.top - viewport.insets.bottom - size * 14.5 - buttons;
    let most = (free / (size * 1.45)).floor().max(1.0);
    let lines = (description.chars().count() as f32 * size * 0.56 / room).ceil().clamp(0.0, most);
    let security = tuned.and_then(|tuned| tuned.security.as_ref());
    let state = security.map(|state| joined([state.label.clone(), state.detail.clone()])).unwrap_or_default();
    let high = size * 13.0 + lines * size * 1.45 + buttons;
    let card = Rect::new(left, (viewport.size.1 - high) / 2.0, wide, high);
    let title = now.map_or(over.heading, |now| now.title.as_str());
    let node = scene.push("live/about", card, None, boxed(theme.card, size, Some((1.0, theme.border))));
    node.access = Some(Access::new(Role::Group, format!("About {title}")));
    node.action = Some(Action::App(super::SHEET));
    let x = card.x + size * 2.0;
    let mut y = card.y + size * 1.4;
    let facts = now.map(|now| joined([times(now), now.line(), now.about()])).unwrap_or_default();
    let after = next.map(coming).unwrap_or_default();
    let soft = TextStyle::new(size * 0.95, theme.text_secondary);
    let words = TextStyle::new(size, theme.text).lines(lines.max(1.0) as usize);
    for (key, high, words, style, role) in [
        ("live/about/channel", 1.4, over.heading, soft.bold(), Role::Text),
        ("live/about/title", 2.2, title, TextStyle::new(size * 1.55, theme.text).bold(), Role::Heading),
        ("live/about/facts", 1.8, &facts, soft, Role::Text),
        ("live/about/words", lines * 1.45 + 0.4, description, words, Role::Text),
        ("live/about/next", 1.5, &after, soft, Role::Text),
        ("live/about/again", 1.5, over.again, soft, Role::Text),
        ("live/about/state", 1.5, &state, soft, Role::Text),
    ] {
        say(scene, key, Rect::new(x, y, room, high * size), None, words, style, role);
        y += high * size;
    }
    let spot = Spot { left: x, top: y + size * 0.3, room, order: 1, group: "live/about", card: true, right: false };
    flow(scene, theme, size, &spot, &presses);
    scene.default_focus = Some(NodeId::of(CLOSE));
}

/// A line of the channels watched lately, with what is on each now.
pub fn recent_row(channel: &Channel, at: f64) -> super::Row {
    super::Row {
        label: named(&channel.number, &channel.name),
        works: true,
        look: super::Look::Link,
        detail: channel.on_at(at).map(|now| now.title.clone()),
        ..super::Row::default()
    }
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
    /// Where its buttons go. Empty: under the picture's own foot.
    pub controls: Rect,
    /// The part of the page it scrolls with. None: it stays where it is in the window.
    pub scroller: Option<usize>,
    pub playing: bool,
    pub muted: bool,
    pub off: bool,
    /// What is said in place of the picture: that nothing is on for a moment and what comes, or why it doesn't play.
    pub words: &'a str,
    pub name: &'a str,
}

/// The highlighted channel's box in the guide, with its buttons, in the order they are reached.
pub fn preview(scene: &mut Scene, viewport: &Viewport, theme: &Theme, shown: &Preview<'_>) -> Vec<NodeId> {
    let size = (base(viewport) * 0.8).max(12.0);
    let rect = shown.rect;
    let mut presses = Vec::new();
    if shown.off {
        presses.push(press(PREVIEW_SHOW, "Show preview", "Show the highlighted channel here"));
    } else {
        let node = scene.push("live/preview", rect, shown.scroller, boxed(black(255), size * 0.4, None));
        node.action = Some(Action::App(PREVIEW_OPEN));
        node.access = Some(Access::new(Role::Button, format!("Watch {} full screen", shown.name)));
        if shown.playing && shown.words.is_empty() {
            let node = scene.push("live/preview/video", rect, shown.scroller, Paint::Video);
            node.action = Some(Action::App(PREVIEW_OPEN));
        } else {
            let words = if shown.words.is_empty() { "Tuning…" } else { shown.words };
            let style = TextStyle::new(size, WHITE).lines(3).centered();
            let middle = rect.y + rect.h / 2.0 - size * 2.0;
            let inside = Rect::new(rect.x + size, middle, rect.w - size * 2.0, size * 4.0);
            say(scene, "live/preview/words", inside, shown.scroller, words, style, Role::Status);
        }
        presses.push(press(PREVIEW_OPEN, "Full screen", "Watch full screen"));
        let sound = if shown.muted { "Sound on" } else { "Sound off" };
        presses.push(press(PREVIEW_SOUND, sound, format!("Preview: {sound}")));
        presses.push(press(PREVIEW_SMALLER, "−", "Smaller preview"));
        presses.push(press(PREVIEW_LARGER, "+", "Larger preview"));
        presses.push(press(PREVIEW_HIDE, "Hide", "Hide the preview"));
    }
    let place = if shown.controls.w > 0.0 {
        shown.controls
    } else {
        Rect::new(rect.x, rect.bottom() + size * 0.4, rect.w, size * 2.8)
    };
    let first = scene.nodes.len();
    let spot = Spot {
        left: place.x,
        top: place.y,
        room: place.w.max(size * 12.0),
        order: 90_000,
        group: "live/preview",
        card: true,
        right: false,
    };
    flow(scene, theme, size, &spot, &presses);
    for node in &mut scene.nodes[first..] {
        node.scroller = shown.scroller;
    }
    presses.iter().map(|press| NodeId::of(press.key)).collect()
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
    let spot = Spot { left: x, top, room, order: 0, group: "live/reminder", card: true, right: false };
    flow(scene, theme, size, &spot, &presses);
}
