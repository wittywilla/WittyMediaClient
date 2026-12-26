//! The video player's controls on a wide window, the same layout as the web's: Back and the title at the top, the
//! timeline over the full width, and under it one row (time and sound; the transport; the pickers with their words, More
//! and Full screen). A television has the same with round, drawn buttons. Everything else is under More.

use std::borrow::Cow;

use super::safe as screens_safe;
use super::*;

/// Outlines on a 24 by 24 grid.
pub(super) const BACK: &str = "M20 11H7.8l5.6-5.6L12 4l-8 8 8 8 1.4-1.4L7.8 13H20z";
const BACK_RTL: &str = "M4 11h12.2l-5.6-5.6L12 4l8 8-8 8-1.4-1.4 5.6-5.6H4z";
pub(super) const PLAY: &str = "M8 5v14l11-7z";
pub(super) const PAUSE: &str = "M6 5h4v14H6zM14 5h4v14h-4z";
pub(super) const PREV: &str = "M6 6h2v12H6zM9.5 12l8.5 6V6z";
pub(super) const SKIP_ON: &str = "M16 6h2v12h-2zM6 18l8.5-6L6 6z";
pub(super) const SOUND: &str = "M3 9v6h4l5 5V4L7 9zM16.5 12a4.5 4.5 0 0 0-2.5-4v8a4.5 4.5 0 0 0 2.5-4z";
pub(super) const MUTED: &str = "M3 9v6h4l5 5V4L7 9zM15 9.4L16.4 8l2.1 2.1L20.6 8 22 9.4 19.9 11.5 22 13.6 20.6 15l-2.1-2.1L16.4 15 15 13.6l2.1-2.1z";
pub(super) const AUDIO: &str = "M11 4h2v16h-2zM7 8h2v8H7zM15 8h2v8h-2zM3 10.5h2v3H3zM19 10.5h2v3h-2z";
pub(super) const SUBS: &str = "M3 5h18v14H3zM5 7v10h14V7zM7 13h6v2H7zM15 13h2v2h-2z";
pub(super) const MORE: &str = "M4 10h4v4H4zM10 10h4v4h-4zM16 10h4v4h-4z";
pub(super) const FULL_ICON: &str = "M4 4h6v2H6v4H4zM14 4h6v6h-2V6h-4zM4 14h2v4h4v2H4zM18 14h2v6h-6v-2h4z";
pub(super) const WINDOW_ICON: &str = "M8 4h2v6H4V8h4zM14 4h2v4h4v2h-6zM4 14h6v6H8v-4H4zM14 14h6v2h-4v4h-2z";
pub(super) const MINI_ICON: &str = "M3 5h18v14H3zM5 7v10h14V7zM12 12h6v4h-6z";
pub(super) const SCENES: &str = "M3 5h2v14H3zM7 5h2v14H7zM11 5h10v14H11z";
pub(super) const REMOTE: &str = "M15 2H9a3 3 0 0 0-3 3v14a3 3 0 0 0 3 3h6a3 3 0 0 0 3-3V5a3 3 0 0 0-3-3zM12 5a2.5 2.5 0 1 1 0 5a2.5 2.5 0 0 1 0-5zM9.5 13h1.5v1.5H9.5zM13 13h1.5v1.5H13zM9.5 16h1.5v1.5H9.5zM13 16h1.5v1.5H13z";
pub(super) const DEVICES: &str = "M4 6h18V4H4a2 2 0 0 0-2 2v11H0v3h14v-3H4zM23 8h-6a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1V9a1 1 0 0 0-1-1zM22 17h-4v-7h4z";
pub(super) const RETURN: &str = "M12.5 8A9.6 9.6 0 0 0 6 10.6L2 7v9h9l-3.6-3.6a7.5 7.5 0 0 1 12.2 3.6l2.4-0.8A10 10 0 0 0 12.5 8z";
const PEOPLE: &str = "M16 11a3 3 0 1 0 0-6a3 3 0 0 0 0 6zM8 11a3 3 0 1 0 0-6a3 3 0 0 0 0 6zM8 13c-2.3 0-7 1.2-7 3.5V19h14v-2.5C15 14.2 10.3 13 8 13zM16 13l-0.9 0.1A4.4 4.4 0 0 1 17 16.5V19h6v-2.5c0-2.3-4.7-3.5-7-3.5z";
pub(super) const LIST: &str = "M4 6h12v2H4zM4 11h12v2H4zM4 16h8v2H4zM16 14v7l5-3.5z";

/// The unit (the web's rem) this layout takes, where it fits: phones and small windows have their own.
fn unit(viewport: &Viewport, size: f32) -> Option<f32> {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let unit = size.min(free / 53.5);
    (unit >= size * 0.75 && viewport.size.1 >= 460.0).then_some(unit)
}

pub(super) fn fits(viewport: &Viewport) -> bool {
    unit(viewport, base(viewport)).is_some()
}

/// One control: an icon, words, or both.
pub(super) struct Control<'a> {
    pub(super) key: &'static str,
    pub(super) icon: Option<&'static str>,
    pub(super) words: Option<String>,
    pub(super) spoken: Cow<'a, str>,
    pub(super) wide: f32,
    pub(super) order: u32,
    pub(super) off: bool,
    /// Filled with the accent: what is on, and the round Play.
    pub(super) on: bool,
    /// A chip has a box; an icon alone has none.
    pub(super) boxed: bool,
}

impl<'a> Control<'a> {
    pub(super) fn chip(key: &'static str, icon: Option<&'static str>, words: Option<&str>, spoken: &'a str, u: f32) -> Self {
        let letters = words.map_or(0.0, |words| set_wide(words, u * 0.875) * 1.12);
        let pictured = if icon.is_some() { u * 1.125 } else { 0.0 };
        let between = if icon.is_some() && words.is_some() { u * 0.25 } else { 0.0 };
        let least = if words.is_some() && icon.is_none() { u * 3.0 } else { u * 2.35 };
        let wide = (letters + pictured + between + u * 1.1).max(least);
        let words = words.map(str::to_owned);
        let spoken = spoken.into();
        Self { key, icon, words, spoken, wide, order: 0, off: false, on: false, boxed: true }
    }

    pub(super) fn icon(key: &'static str, icon: &'static str, spoken: &'a str, u: f32) -> Self {
        let wide = u * 2.5;
        let spoken = spoken.into();
        Self { key, icon: Some(icon), words: None, spoken, wide, order: 0, off: false, on: false, boxed: false }
    }

    pub(super) fn draw(self, scene: &mut Scene, theme: &Theme, u: f32, x: f32, middle: f32, group: &str) {
        let round = self.on && !self.boxed;
        let tall = if round { u * 3.0 } else if self.boxed { u * 2.35 } else { u * 2.5 };
        let rect = Rect::new(x, middle - tall / 2.0, self.wide, tall);
        let fade = |colour: Rgba| if self.off { colour.with_opacity(0.5) } else { colour };
        let (fill, color) = if self.on { (theme.accent, theme.on_accent) } else { (black(133), WHITE) };
        let paint = if self.boxed || self.on {
            let radius = if round { tall / 2.0 } else { u * 0.5 };
            let border = (!self.on).then_some((1.0, WHITE.with_opacity(0.24)));
            Paint::Box { fill: Fill::Solid(fade(fill)), radius, border }
        } else {
            Paint::None
        };
        let node = scene.push(self.key, rect, None, paint);
        node.focus = Some(Focus { order: self.order, group: Some(group.to_owned()) });
        node.action = (!self.off).then_some(Action::App(self.key));
        node.access = Some(Access::new(Role::Button, self.spoken).disabled(self.off));
        let side = u * if round { 1.75 } else if self.boxed { 1.125 } else { 1.375 };
        let style = TextStyle::new(u * 0.875, fade(color)).bold().centered();
        let line = u * 0.875 * 1.3;
        let mut inside = Rect::new(rect.x, middle - line / 2.0, rect.w, line);
        if let Some(path) = self.icon {
            let spare = if self.words.is_some() { u * 0.55 } else { (rect.w - side) / 2.0 };
            let at = Rect::new(rect.x + spare, middle - side / 2.0, side, side);
            let paint = Paint::Icon { name: format!("outline:{path}"), color: fade(color) };
            scene.push(&format!("{}/icon", self.key), at, None, paint);
            inside = Rect::new(at.right() + u * 0.25, inside.y, (rect.right() - at.right() - u * 0.55).max(0.0), line);
        }
        if let Some(words) = self.words {
            scene.push(&format!("{}/label", self.key), inside, None, Paint::Text { text: words, style });
        }
    }
}

/// How wide words are in the app's letters, where nothing is there to measure them: closer than by their number alone.
fn set_wide(words: &str, points: f32) -> f32 {
    let one = |letter: char| match letter {
        'i' | 'j' | 'l' | 'I' | '.' | ',' | '\'' | '·' | ':' | ' ' => 0.29,
        'f' | 't' | 'r' | '(' | ')' | '-' | '/' => 0.39,
        'm' | 'w' | 'M' | 'W' | '…' | '×' => 0.88,
        'A'..='Z' => 0.7,
        letter if letter > '\u{2e80}' => 1.0,
        _ => 0.61,
    };
    words.chars().map(one).sum::<f32>() * points
}

pub(super) fn row_width(row: &[Control<'_>], gap: f32) -> f32 {
    row.iter().map(|control| control.wide).sum::<f32>() + gap * row.len().saturating_sub(1) as f32
}

/// One round button of the row: a picture or, for the two steps, its number of seconds.
struct Key {
    key: &'static str,
    picture: Option<&'static str>,
    words: String,
    spoken: String,
    works: bool,
}

impl Key {
    fn icon(key: &'static str, picture: &'static str, spoken: &str) -> Self {
        Self { key, picture: Some(picture), words: String::new(), spoken: spoken.to_owned(), works: true }
    }

    /// Play is filled with the accent; the others are dark glass.
    fn draw(self, scene: &mut Scene, theme: &Theme, rect: Rect, letters: f32, order: u32, group: &str) {
        let Key { key, picture, words, spoken, works } = self;
        let main = key == PLAY_PAUSE;
        let fade = |colour: Rgba| if works { colour } else { colour.with_opacity(0.5) };
        let fill = if main { theme.accent } else { black(150) };
        let ink = fade(if main { theme.on_accent } else { WHITE });
        let border = (!main).then_some((1.0, WHITE.with_opacity(0.24)));
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.w / 2.0, border };
        let node = scene.push(key, rect, None, paint);
        node.focus = Some(Focus { order, group: Some(group.to_owned()) });
        node.action = works.then_some(Action::App(key));
        node.access = Some(Access::new(Role::Button, spoken).disabled(!works));
        let middle = rect.y + rect.h / 2.0;
        if let Some(path) = picture {
            let mark = rect.w * 0.45;
            let at = Rect::new(rect.x + (rect.w - mark) / 2.0, middle - mark / 2.0, mark, mark);
            scene.push(&format!("{key}/icon"), at, None, Paint::Icon { name: format!("outline:{path}"), color: ink });
        } else {
            let inside = Rect::new(rect.x, middle - letters * 0.65, rect.w, letters * 1.3);
            let style = TextStyle::new(letters, ink).bold().centered();
            scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words, style });
        }
    }
}

/// The keys in the middle of the row.
fn transport(playing: &Playing<'_>) -> Vec<Key> {
    let steps = playing.steps;
    let step = |key, words, spoken| Key { key, picture: None, words, spoken, works: true };
    let mut part = Vec::new();
    if steps.is_some() {
        part.push(Key::icon(PREVIOUS, PREV, "Previous"));
    }
    part.push(step(REWIND, format!("−{}", playing.back), format!("Back {} seconds", playing.back)));
    let (mark, word) = if playing.paused { (PLAY, "Play") } else { (PAUSE, "Pause") };
    part.push(Key::icon(PLAY_PAUSE, mark, word));
    part.push(step(FORWARD, format!("+{}", playing.forward), format!("Forward {} seconds", playing.forward)));
    if let Some(steps) = steps {
        part.push(Key { works: steps.next, ..Key::icon(NEXT, SKIP_ON, "Next") });
    }
    part
}

/// The keys at the end of the row. Music has its settings under More; a film its Options, which lead to them.
fn ends(playing: &Playing<'_>) -> Vec<Key> {
    let view = &playing.view;
    let film = !playing.music;
    let mut end = Vec::new();
    if film && view.subtitles {
        end.push(Key::icon(playing::OPEN_SUBTITLES, SUBS, "Choose subtitles"));
    }
    if film && view.audio {
        end.push(Key::icon(playing::OPEN_AUDIO, AUDIO, "Choose the sound track"));
    }
    if film && view.scenes {
        end.push(Key::icon(playing::OPEN_SCENES, SCENES, "Chapters"));
    }
    if playing.steps.is_some() && !view.no_queue {
        end.push(Key::icon(UP_NEXT, LIST, "Up next"));
    }
    let more = if film { player_sheet::OPTIONS } else { SETTINGS };
    end.push(Key::icon(more, MORE, "More: speed, quality, chapters and more"));
    end
}

/// The time gone and the whole length.
fn elapsed(playing: &Playing<'_>) -> String {
    match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position.min(duration)), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    }
}

/// Whether the bar has a loudness of its own: a television's is the set's own, and a phone's is the system's.
fn slides(viewport: &Viewport) -> bool {
    !viewport.tv && viewport.size.0.min(viewport.size.1) >= 600.0
}

/// What the row gives up, one step after the other, when it has no room. What leaves it is under More too.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Spared {
    Nothing,
    RemoteWord,
    Slider,
    Words,
    Total,
    Remote,
    Chapters,
    Speed,
    Quality,
    Subtitles,
    Audio,
    Jumps,
    Time,
}

const SPARED: [Spared; 13] = [
    Spared::Nothing,
    Spared::RemoteWord,
    Spared::Slider,
    Spared::Words,
    Spared::Total,
    Spared::Remote,
    Spared::Chapters,
    Spared::Speed,
    Spared::Quality,
    Spared::Subtitles,
    Spared::Audio,
    Spared::Jumps,
    Spared::Time,
];

/// The row under the timeline, in the room there is.
struct Row {
    time: String,
    slider: bool,
    middle: Vec<Control<'static>>,
    ends: Vec<Control<'static>>,
}

const GAP: f32 = 0.5;
const NEXT_EPISODE: &str = "player/next-episode";

impl Row {
    fn new(viewport: &Viewport, playing: &Playing<'_>, u: f32, gone: Spared) -> Self {
        let view = &playing.view;
        let left = |step| gone < step;
        let time = match (left(Spared::Time), left(Spared::Total)) {
            (true, true) => elapsed(playing),
            (true, false) => clock(playing.position),
            _ => String::new(),
        };
        let steps = playing.steps.filter(|_| left(Spared::Jumps));
        let step = |key, words: String, spoken: String| Control {
            spoken: spoken.into(),
            ..Control::chip(key, None, Some(&words), "", u)
        };
        let mut middle = Vec::new();
        if steps.is_some() {
            middle.push(Control::chip(PREVIOUS, Some(PREV), None, "Previous", u));
        }
        middle.push(step(REWIND, format!("−{}", playing.back), format!("Back {} seconds", playing.back)));
        let (mark, word) = if playing.paused { (PLAY, "Play") } else { (PAUSE, "Pause") };
        middle.push(Control { on: true, wide: u * 3.0, ..Control::icon(PLAY_PAUSE, mark, word, u) });
        middle.push(step(FORWARD, format!("+{}", playing.forward), format!("Forward {} seconds", playing.forward)));
        if let Some(steps) = steps {
            middle.push(Control { off: !steps.next, ..Control::chip(NEXT, Some(SKIP_ON), None, "Next", u) });
        }
        let named = |words| left(Spared::Words).then_some(words);
        let mut ends = Vec::new();
        if view.audio && left(Spared::Audio) {
            ends.push(Control::chip(playing::OPEN_AUDIO, Some(AUDIO), named("Audio"), "Choose the sound track", u));
        }
        if view.subtitles && left(Spared::Subtitles) {
            ends.push(Control::chip(playing::OPEN_SUBTITLES, Some(SUBS), named("Subtitles"), "Choose subtitles", u));
        }
        if view.served && left(Spared::Quality) {
            let words = if view.quality.is_empty() { "Auto" } else { view.quality };
            let spoken = format!("Quality: {words}");
            ends.push(step(playing::OPEN_QUALITY, words.to_owned(), spoken));
        }
        if left(Spared::Speed) {
            let words = format!("{}×", if view.speed > 0.0 { view.speed } else { 1.0 });
            let spoken = format!("Speed: {words}");
            ends.push(step(playing::OPEN_SPEED, words, spoken));
        }
        if view.scenes && left(Spared::Chapters) {
            ends.push(Control::chip(playing::OPEN_SCENES, Some(SCENES), named("Chapters"), "Chapters", u));
        }
        if view.can_remote && left(Spared::Remote) {
            let words = Some("WittyRemote").filter(|_| left(Spared::RemoteWord));
            let on = view.pad.is_some() || view.remote;
            ends.push(Control { on, ..Control::chip(REMOTE_OPEN, Some(REMOTE), words, "Remote on the screen", u) });
        }
        ends.push(Control::chip(player_sheet::OPTIONS, Some(MORE), None, "More: speed, quality, chapters and more", u));
        if view.can_full {
            let (mark, spoken) =
                if view.full { (WINDOW_ICON, "Leave the full screen") } else { (FULL_ICON, "Full screen") };
            ends.push(Control::icon(playing::FULL, mark, spoken, u));
        }
        Self { time, slider: slides(viewport) && left(Spared::Slider), middle, ends }
    }

    fn time_wide(&self, u: f32) -> f32 {
        self.time.chars().count() as f32 * u * 0.5
    }

    /// The time, mute and the slider.
    fn start_wide(&self, u: f32) -> f32 {
        let time = if self.time.is_empty() { 0.0 } else { self.time_wide(u) + u * GAP };
        time + u * 2.5 + if self.slider { u * 7.5 } else { 0.0 }
    }

    /// The first in which everything has its place, with the transport in the middle while nothing has been given up.
    fn fitted(viewport: &Viewport, playing: &Playing<'_>, u: f32, room: f32) -> Self {
        let mut row = Self::new(viewport, playing, u, Spared::Nothing);
        for gone in SPARED {
            row = Self::new(viewport, playing, u, gone);
            let (start, end) = (row.start_wide(u), row_width(&row.ends, u * GAP));
            let sides = if gone == Spared::Nothing { start.max(end) * 2.0 } else { start + end };
            if sides + row_width(&row.middle, u * GAP) + u * 2.0 <= room {
                break;
            }
        }
        row
    }
}

/// Where the unit and the two ends of the row are.
fn across(viewport: &Viewport, u: f32) -> (f32, f32) {
    let edge = if viewport.tv { u * 2.0 } else { u };
    let viewport = &stage(viewport);
    (viewport.insets.left + edge, viewport.size.0 - viewport.insets.right - edge)
}

/// The middle of the row under the timeline.
fn row_middle(viewport: &Viewport, u: f32) -> f32 {
    viewport.size.1 - viewport.insets.bottom - u * 0.75 - u * 1.5
}

/// Where the size chip stands, over which its menu opens; where it had no room, More.
pub(super) fn quality_chip(viewport: &Viewport, playing: &Playing<'_>) -> Option<Rect> {
    // A television's bar has none: its sizes are a page of the settings.
    if viewport.tv {
        return None;
    }
    let u = unit(viewport, base(viewport))?;
    let (left, right) = across(viewport, u);
    let row = Row::fitted(viewport, playing, u, right - left);
    let named = |key| row.ends.iter().position(|control| control.key == key);
    let at = named(playing::OPEN_QUALITY).or_else(|| named(player_sheet::OPTIONS))?;
    let x = right - row_width(&row.ends[at..], u * GAP);
    let tall = u * 2.35;
    Some(Rect::new(x, row_middle(viewport, u) - tall / 2.0, row.ends[at].wide, tall))
}

pub(super) fn draw(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, playing: &Playing<'_>) {
    let Some(u) = unit(viewport, size) else { return };
    if viewport.tv {
        return across_the_room(scene, viewport, theme, u, playing);
    }
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let view = &playing.view;
    let (left, right) = across(viewport, u);
    let first = scene.nodes.len();

    let shade = Rect::new(0.0, height - inset.bottom - u * 12.0, width, inset.bottom + u * 12.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(210)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let top_shade = Rect::new(0.0, 0.0, width, inset.top + u * 7.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(180), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", top_shade, None, paint);

    top_line(scene, theme, u, Rect::new(left, inset.top + u * 0.75, right - left, u * 3.0), playing);

    // The row: the time and the sound, the transport in the middle, the pickers at the far end.
    let row = row_middle(viewport, u);
    let fit = Row::fitted(viewport, playing, u, right - left);
    let gap = u * GAP;
    let mut left_end = left;
    if !fit.time.is_empty() {
        let time_w = fit.time_wide(u);
        let paint = Paint::Text { text: fit.time.clone(), style: TextStyle::new(u * 0.875, WHITE) };
        scene.push("time", Rect::new(left, row - u * 0.57, time_w, u * 1.15), None, paint).access =
            Some(Access::new(Role::Text, elapsed(playing)));
        left_end += time_w + gap;
    }
    let (mark, spoken) =
        if view.hushed { (MUTED, "Turn the sound on") } else { (SOUND, "Turn the sound off") };
    let hush = Control { order: 20, ..Control::icon(playing::HUSH, mark, spoken, u) };
    let hush_w = hush.wide;
    hush.draw(scene, theme, u, left_end, row, "player/row");
    left_end += hush_w;
    if fit.slider {
        let track = Rect::new(left_end + u * 0.75, row - u * 0.1, u * 6.0, u * 0.2);
        volume(scene, theme, u, track, if view.hushed { 0.0 } else { view.volume }, 21);
        left_end = track.right() + u * 0.4;
    }
    let ends_start = right - row_width(&fit.ends, gap);
    let middle_w = row_width(&fit.middle, gap);
    // In the middle of the window, unless one side needs the room.
    let start = ((width - middle_w) / 2.0).min(ends_start - gap - middle_w).max(left_end + gap);
    let mut order = 22;
    for (mut x, controls) in [(start, fit.middle), (ends_start, fit.ends)] {
        for control in controls {
            let wide = control.wide;
            Control { order, ..control }.draw(scene, theme, u, x, row, "player/row");
            x += wide + gap;
            order += 1;
        }
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    if !view.no_bar {
        let track = Rect::new(left, row - u * 2.6, right - left, u * 0.25);
        timeline(scene, theme, u, track, playing);
    }
    // As the web does: the whole bar, its timeline too, runs the other way.
    if view.rtl {
        let back = NodeId::of("player/back/icon");
        for node in &mut scene.nodes[first..] {
            if node.id == back
                && let Paint::Icon { name, .. } = &mut node.paint
            {
                *name = format!("outline:{BACK_RTL}");
            }
            node.rect.x = width - node.rect.x - node.rect.w;
            if let Paint::Text { style, .. } = &mut node.paint
                && style.align != Align::Center
            {
                style.align = Align::Right;
            }
        }
    }
}

/// The top line: Back and the title, and at the far side what the web has there. Where the title would have too little
/// room the buttons go without their words, and then the least needed of them go: More has them all.
fn top_line(scene: &mut Scene, theme: &Theme, u: f32, line: Rect, playing: &Playing<'_>) {
    let view = &playing.view;
    let gap = u * GAP;
    let middle = line.y + line.h / 2.0;
    let back = Control { order: 1, ..Control::icon("player/back", BACK, "Back", u) };
    let from = line.x + back.wide + gap;
    back.draw(scene, theme, u, line.x, middle, "player/top");
    // Back returns through the frame, not through a key of the app's.
    if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of("player/back")) {
        node.action = Some(Action::Back);
    }
    let party = match view.party {
        Some(members) if members > 0 => format!("Party · {members}"),
        _ => "Party".to_owned(),
    };
    let buttons = |worded: bool| {
        let named = |words| worded.then_some(words);
        let mut out = Vec::new();
        if view.said {
            out.push(Control::chip(playing::SAID, Some(RETURN), named("What did they say?"), "What did they say?", u));
        }
        if let Some(members) = view.party {
            let spoken = match members {
                0 => "Watch party".to_owned(),
                1 => "Watch party, 1 person is in it".to_owned(),
                _ => format!("Watch party, {members} people are in it"),
            };
            let chip = Control::chip(video::PARTY_OPEN, Some(PEOPLE), named(party.as_str()), "", u);
            out.push(Control { spoken: spoken.into(), on: members > 0, ..chip });
        }
        if view.elsewhere {
            out.push(Control::chip(video::PLAY_ON, Some(DEVICES), named("Play on…"), "Play on another device", u));
        }
        if view.next_episode && playing.steps.is_some_and(|steps| steps.next) {
            out.push(Control::chip(NEXT_EPISODE, Some(SKIP_ON), named("Next episode"), "Next episode", u));
        }
        out.push(Control::chip(MINI, Some(MINI_ICON), named("Mini"), "Mini: keep playing in the corner", u));
        out
    };
    let least = u * 14.0;
    let room = line.right() - from - gap;
    let mut far = buttons(true);
    if room - row_width(&far, gap) < least {
        far = buttons(false);
    }
    while far.len() > 1 && room - row_width(&far, gap) < least {
        far.remove(0);
    }
    let start = line.right() - row_width(&far, gap);
    title(scene, u, Rect::new(from, line.y, (start - gap - from).max(0.0), line.h), playing);
    let mut x = start;
    for (at, control) in far.into_iter().enumerate() {
        let (key, wide) = (control.key, control.wide);
        Control { order: 3 + at as u32, ..control }.draw(scene, theme, u, x, middle, "player/top");
        // The transport has a Next of its own, so this one has another name and does the same.
        if key == NEXT_EPISODE
            && let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of(NEXT_EPISODE))
        {
            node.action = Some(Action::App(NEXT));
        }
        x += wide + gap;
    }
}

/// A television's bar, in the web's shape: the timeline, and under it the time at the start, the transport in the middle
/// and the tracks, what is up next and everything else at the end. All are round, drawn, and named for a screen reader.
/// The remote has its own way back.
fn across_the_room(scene: &mut Scene, viewport: &Viewport, theme: &Theme, u: f32, playing: &Playing<'_>) {
    let (width, height) = viewport.size;
    let view = &playing.view;
    let inset = screens_safe(viewport).insets;
    let (left, right) = (inset.left, width - inset.right);
    // Measured on a screen 1080 high: play 88, the others 64, 16 apart, words of 28, and of 24 in the buttons.
    let px = height / 1080.0;
    let (main_side, side, gap) = (88.0 * px, 64.0 * px, 16.0 * px);
    let letters = u.max(24.0 * height / 1296.0);
    let read = letters * 1.16;
    let row = height - inset.bottom - main_side / 2.0;

    let shade = Rect::new(0.0, height * 0.6, width, height * 0.4);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(225)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    // Behind the title, dark enough to read it over a white picture, and only then fading.
    let held = height * 170.0 / 1080.0;
    // As dark as the fade under it starts once `television::at_a_distance` has made that deeper: no line between them.
    let paint = Paint::Box { fill: Fill::Solid(black(206)), radius: 0.0, border: None };
    scene.push("shade/top", Rect::new(0.0, 0.0, width, held), None, paint);
    let paint = Paint::Box { fill: Fill::Vertical(black(165), black(0)), radius: 0.0, border: None };
    scene.push("shade/under-title", Rect::new(0.0, held, width, side * 1.5), None, paint);
    title(scene, read * 1.3, Rect::new(left, inset.top, right - left, read * 3.4), playing);

    let sized = |key: &str| if key == PLAY_PAUSE { main_side } else { side };
    let wide = |row: &[Key]| {
        row.iter().map(|one| sized(one.key)).sum::<f32>() + gap * row.len().saturating_sub(1) as f32
    };
    let (middle, end) = (transport(playing), ends(playing));
    let mut order = 0;
    let groups = [((width - wide(&middle)) / 2.0, middle), (right - wide(&end), end)];
    for (mut x, keys) in groups {
        for key in keys {
            let across = sized(key.key);
            let rect = Rect::new(x, row - across / 2.0, across, across);
            x += across + gap;
            order += 1;
            key.draw(scene, theme, rect, letters, order, "player/row");
        }
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    let time = match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position.min(duration)), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let paint = Paint::Text { text: time.clone(), style: TextStyle::new(read, WHITE) };
    let place = Rect::new(left, row - read * 0.65, width * 0.25, read * 1.3);
    scene.push("time", place, None, paint).access = Some(Access::new(Role::Text, time));
    if !view.no_bar {
        let track = Rect::new(left, row - main_side / 2.0 - letters * 1.2, right - left, letters * 0.35);
        timeline(scene, theme, letters, track, playing);
    }
}

/// A thin track with a round knob. It is one stop, which left and right step.
pub(super) fn volume(scene: &mut Scene, theme: &Theme, u: f32, track: Rect, level: f32, order: u32) {
    let level = level.clamp(0.0, 1.0);
    let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 2.0, border: None };
    scene.push("volume/track", track, None, line(WHITE.with_opacity(0.35)));
    if level > 0.0 {
        scene.push("volume/done", Rect { w: track.w * level, ..track }, None, line(theme.accent));
    }
    let knob = u * 0.75;
    let at = Rect::new(track.x + track.w * level - knob / 2.0, track.y + (track.h - knob) / 2.0, knob, knob);
    scene.push("volume/knob", at, None, Paint::Box { fill: Fill::Solid(WHITE), radius: knob / 2.0, border: None });
    let tall = u * 2.35;
    let hit = Rect::new(track.x - knob / 2.0, track.y + (track.h - tall) / 2.0, track.w + knob, tall);
    let percent = (level * 100.0).round();
    let node = scene.push(playing::VOLUME, hit, None, Paint::None);
    node.focus = Some(Focus { order, group: None });
    node.action = Some(Action::App(playing::VOLUME));
    let range = Range::new(0.0, 100.0, f64::from(percent));
    node.access = Some(Access::new(Role::Slider, "Volume").value(format!("{percent}%")).range(range));
    // Each place takes the half step on both sides of its level.
    let part = track.w / 10.0;
    for (step, name) in playing::VOLUME_STEPS.iter().enumerate() {
        let x = track.x + part * (step as f32 - 0.5);
        let node = scene.push(name, Rect::new(x, hit.y, part, hit.h), None, Paint::None);
        node.action = Some(Action::App(name));
        node.access = Some(Access::hidden());
    }
}

/// The timeline over the full width: loaded, played, the marked stretches, and a small gap where each chapter starts.
fn timeline(scene: &mut Scene, theme: &Theme, u: f32, track: Rect, playing: &Playing<'_>) {
    let view = &playing.view;
    let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.24)), radius: 3.0, border: None };
        scene.push("track", track, None, paint);
        return;
    };
    let done = (playing.position / duration).clamp(0.0, 1.0) as f32;
    let mut said = format!("{} of {}", clock(playing.position), clock(duration));
    if let Some(name) = view.scene {
        said = format!("{said}, {name}");
    }
    if let Some(to) = view.buffered {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.45)), radius: 3.0, border: None };
        scene.push("loaded", Rect { w: track.w * to.clamp(0.0, 1.0), ..track }, None, paint);
    }
    let range = Range::new(0.0, duration, playing.position.clamp(0.0, duration));
    seek_bar(scene, theme, track, done, (said, range), u * 0.8);
    for (at, (from, to)) in view.spans.iter().enumerate() {
        let (x, w) = (track.x + track.w * from.clamp(0.0, 1.0), track.w * (to - from).clamp(0.0, 1.0));
        if w > 1.0 {
            let paint = Paint::Box { fill: Fill::Solid(theme.accent.with_opacity(0.55)), radius: 3.0, border: None };
            scene.push(&format!("mark/{at}"), Rect::new(x, track.y, w, track.h), None, paint);
        }
    }
    for (at, tick) in view.ticks.iter().enumerate() {
        let tick = tick.clamp(0.0, 1.0);
        // The knob stands over a gap, not under it.
        if (tick - done).abs() * track.w > u * 0.45 {
            let x = track.x + track.w * tick;
            let paint = Paint::Box { fill: Fill::Solid(black(255)), radius: 0.0, border: None };
            scene.push(&format!("tick/{at}"), Rect::new(x - 1.5, track.y - 1.0, 3.0, track.h + 2.0), None, paint);
        }
    }
    if let Some(aim) = view.aim {
        card(scene, u, track, aim, duration);
    }
}

/// Over the pointer: the chapter's picture, the time there, and the chapter's name.
fn card(scene: &mut Scene, u: f32, track: Rect, aim: Aim<'_>, duration: f64) {
    let at = aim.at.clamp(0.0, 1.0);
    let pad = u * 0.4;
    let wide = if aim.picture.is_some() || aim.chapter.is_some() { u * 11.0 } else { u * 5.5 };
    let pictured = if aim.picture.is_some() { (wide - pad * 2.0) * 9.0 / 16.0 } else { 0.0 };
    let (time_h, name_h) = (u * 1.15, if aim.chapter.is_some() { u * 1.05 } else { 0.0 });
    let tall = pictured + time_h + name_h + pad * 2.0;
    let x = (track.x + track.w * at - wide / 2.0).min(track.right() - wide).max(track.x);
    let rect = Rect::new(x, track.y - u * 0.9 - tall, wide, tall);
    let border = Some((1.0, WHITE.with_opacity(0.24)));
    let paint = Paint::Box { fill: Fill::Solid(black(220)), radius: u * 0.5, border };
    scene.push("aim", rect, None, paint).access = Some(Access::hidden());
    let inner = wide - pad * 2.0;
    if let Some(url) = aim.picture {
        let paint =
            Paint::Image { url: url.to_owned(), fill: true, radius: u * 0.25, placeholder: WHITE.with_opacity(0.12) };
        scene.push("aim/picture", Rect::new(rect.x + pad, rect.y + pad, inner, pictured), None, paint);
    }
    let mut y = rect.y + pad + pictured;
    let style = TextStyle::new(u * 0.875, WHITE).bold().centered();
    let paint = Paint::Text { text: clock(duration * f64::from(at)), style };
    scene.push("aim/time", Rect::new(rect.x + pad, y, inner, time_h), None, paint);
    y += time_h;
    if let Some(name) = aim.chapter {
        let style = TextStyle::new(u * 0.75, WHITE.with_opacity(0.78)).centered();
        let paint = Paint::Text { text: name.to_owned(), style };
        scene.push("aim/chapter", Rect::new(rect.x + pad, y, inner, name_h), None, paint);
    }
}

/// The title at the left beside Back, and under it the year and how it plays, which opens How this is playing.
pub(super) fn title(scene: &mut Scene, u: f32, area: Rect, playing: &Playing<'_>) {
    let method = playing.view.method.filter(|_| !playing.music);
    let spoken: Vec<&str> = [playing.title].into_iter().chain(playing.subtitle).chain(method).collect();
    let under = playing.subtitle.is_some() || method.is_some();
    let (title_h, sub_h) = (u * 1.4, u * 1.05);
    let top = area.y + (area.h - title_h - if under { sub_h } else { 0.0 }).max(0.0) / 2.0;
    let style = TextStyle::new(u, WHITE).bold();
    let paint = Paint::Text { text: playing.title.to_owned(), style };
    scene.push("title", Rect::new(area.x, top, area.w, title_h), None, paint).access =
        Some(Access::new(Role::Heading, spoken.join(", ")));
    let points = u * 0.75;
    let style = TextStyle::new(points, WHITE.with_opacity(0.78));
    let mut line = Rect::new(area.x, top + title_h, area.w, sub_h);
    if let Some(subtitle) = playing.subtitle {
        let text = if method.is_some() { format!("{subtitle} · ") } else { subtitle.to_owned() };
        // How it plays keeps its place behind a long name.
        let kept = method.map_or(0.0, |method| set_wide(method, points) * 1.05);
        let wide = if method.is_some() { (set_wide(&text, points) * 1.05).min(line.w - kept) } else { line.w };
        scene.push("title/sub", Rect { w: wide.max(0.0), ..line }, None, Paint::Text { text, style });
        line = Rect::new(line.x + wide, line.y, (line.w - wide).max(0.0), line.h);
    }
    let Some(method) = method else { return };
    let wide = (set_wide(method, points) * 1.05).min(line.w);
    let tall = u * 1.75;
    let hit = Rect::new(line.x, line.y + (line.h - tall) / 2.0, wide, tall);
    let node = scene.push(playing::OPEN_INFO, hit, None, Paint::None);
    node.focus = Some(Focus { order: 2, group: Some("player/top".to_owned()) });
    node.action = Some(Action::App(playing::OPEN_INFO));
    node.access = Some(Access::new(Role::Button, format!("How this is playing: {method}")));
    scene.push("title/how", Rect { w: wide, ..line }, None, Paint::Text { text: method.to_owned(), style });
    let rule = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.45)), radius: 0.0, border: None };
    scene.push("title/how/rule", Rect::new(line.x, line.bottom() - 1.0, wide, 1.0), None, rule);
}
