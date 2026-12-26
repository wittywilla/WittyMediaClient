//! The full player for what is only heard: the cover, the moving picture or the visualizer behind, the words that follow
//! the song, the buttons, and one panel at a time for everything there is to choose.

use std::cell::RefCell;

use witty_visualizer::core::look::Frame;

use super::*;
use crate::music::karaoke::MONO;
use crate::music::lyrics::Lyrics;
use crate::prefs::ArtLook;
use crate::screens::sleeve;
use crate::queue::Steps;
use crate::visualizer::Show;

pub const SCENE: &str = "Listening";
/// Back to the page, with the sound going on in the bar.
pub const COLLAPSE: &str = "hear/collapse";
pub const FULL: &str = "hear/full";
pub const FACE_ART: &str = "hear/face/art";
pub const FACE_LYRICS: &str = "hear/face/lyrics";
pub const FACE_KARAOKE: &str = "hear/face/karaoke";
pub const LIKE: &str = "hear/like";
pub const QUEUE: &str = "hear/queue";
pub const SLEEP: &str = "hear/sleep";
pub const SPEED: &str = "hear/speed";
pub const SOUND: &str = "hear/sound";
pub const BACKDROP: &str = "hear/backdrop";
pub const CHAPTERS: &str = "hear/chapters";
pub const CHAPTER_BACK: &str = "hear/chapter/back";
pub const CHAPTER_ON: &str = "hear/chapter/on";
pub const MORE: &str = "hear/more";
pub const MIX: &str = "hear/mix";
pub const SING: &str = "hear/sing";
/// Karaoke goes to the line before the one that is sung, or to the next.
pub const LINE_BACK: &str = "hear/line/back";
pub const LINE_ON: &str = "hear/line/on";
/// The booklet, notes and scans there are to read beside the song.
pub const EXTRAS: &str = "hear/extras";
/// The whole text to read, instead of following the song.
pub const READ: &str = "hear/read";
/// Brings back the controls that karaoke put away.
pub const WAKE: &str = "hear/wake";
/// What a cover's reflection is asked for by, before the cover's own address.
pub const MIRROR: &str = "mirror:";
/// How high the reflection is, and how far under the cover, in parts of the cover's side.
pub(crate) const REFLECTION: f32 = 0.16;
const REFLECTION_GAP: f32 = 0.02;
/// Puts the panel away, or goes back to the one it was opened from.
pub const PANEL_CLOSE: &str = "hear/panel/close";
const PANEL: &str = "hear/panel";
/// A line of the words, and a line of the panel with what moves it down and up, by a prefix and its place.
const WORDS: &str = "hear/words/";
const DO: &str = "hear/do/";
const LESS: &str = "hear/less/";
const PLUS: &str = "hear/plus/";
const DROP: &str = "hear/drop/";
/// The most lines of a panel, and of a song.
pub const MOST: usize = 1000;

fn names(prefix: &'static str, table: &'static OnceLock<Vec<&'static str>>, at: usize) -> &'static str {
    numbered(table, prefix, MOST)[at.min(MOST - 1)]
}

fn word_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    names(WORDS, &NAMES, at)
}

pub fn do_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    names(DO, &NAMES, at)
}

fn less_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    names(LESS, &NAMES, at)
}

fn plus_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    names(PLUS, &NAMES, at)
}

fn drop_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    names(DROP, &NAMES, at)
}

/// What a numbered name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// A line of the words.
    Words(usize),
    /// A line of the panel, and its buttons.
    Line(usize),
    Less(usize),
    Plus(usize),
    Drop(usize),
}

pub fn pressed(name: &str) -> Option<Pressed> {
    let kinds: [(&str, fn(usize) -> Pressed); 5] = [
        (WORDS, Pressed::Words),
        (DO, Pressed::Line),
        (LESS, Pressed::Less),
        (PLUS, Pressed::Plus),
        (DROP, Pressed::Drop),
    ];
    kinds.into_iter().find_map(|(prefix, kind)| numbered_by(name, prefix).map(kind))
}

/// What stands behind it all.
pub enum Behind {
    Cover,
    Video,
    View(String),
    /// The app's own visualiser, as shapes over the whole window.
    Shapes(Vec<(Rect, Paint)>),
}

/// What is in the middle.
pub enum Middle<'a> {
    Cover,
    /// Why there are no words, or that they are on their way.
    Note(&'a str),
    Words(Following<'a>),
}

/// Words that follow the song.
pub struct Following<'a> {
    pub lyrics: &'a Lyrics,
    /// The time in the lyrics, in milliseconds.
    pub ms: f64,
    /// Large, with each word lit as it is sung.
    pub karaoke: bool,
    /// Where someone scrolled to. `None` follows the song.
    pub scrolled: Option<f32>,
    /// Timed words are read as a whole text, without following the song.
    pub read: bool,
}

/// One of the buttons under the others.
pub struct Chip {
    pub name: &'static str,
    pub words: String,
    /// What a screen reader says, when that is more.
    pub spoken: Option<String>,
    /// Something that is on.
    pub on: Option<bool>,
    /// How many there are behind it, in a small round mark on its corner.
    pub count: Option<usize>,
}

/// How a line of a panel looks and what it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Heading,
    Words,
    /// A picture, by its address, which is the label.
    Picture,
    /// Goes on to another panel, or does something.
    Button,
    Switch(bool),
    Choice(bool),
    /// A choice that can't be taken now: greyed, its reason as the detail, and still reached by arrows.
    Off,
    /// Moved down and up: where it is, from 0 to 1.
    Level(f32),
    Field,
    /// An entry of a list that can be moved and taken out: whether it is the one that plays, and which ways it goes.
    Entry { now: bool, up: bool, down: bool },
}

pub struct Item {
    pub label: String,
    pub detail: Option<String>,
    pub kind: Kind,
}

impl Item {
    pub fn new(kind: Kind, label: impl Into<String>) -> Self {
        Self { label: label.into(), detail: None, kind }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

pub struct Panel<'a> {
    pub title: &'a str,
    /// Its button leads back to another panel instead of putting it away.
    pub inner: bool,
    pub items: &'a [Item],
    pub scrolled: Option<f32>,
    /// The line that has the focus when it opens.
    pub first: Option<usize>,
}

pub struct Listening<'a> {
    pub title: &'a str,
    pub line: Option<&'a str>,
    pub cover: Option<&'a str>,
    /// The look this device shows the cover in.
    pub art: ArtLook,
    /// The language reads right to left: the record comes out on the other side.
    pub rtl: bool,
    /// How far round a record is, from 0 to 1.
    pub turn: f32,
    /// Whether the window fills the screen; none where there is no button for it, as on a television or a phone.
    pub full: Option<bool>,
    /// How far the record has come out of its sleeve, from 0 to 1.
    pub out: f32,
    pub behind: Behind,
    pub middle: Middle<'a>,
    pub loading: bool,
    pub paused: bool,
    pub position: f64,
    pub duration: Option<f64>,
    /// Where each chapter after the first begins, as a part of the bar.
    pub ticks: &'a [f32],
    pub chapter: Option<&'a str>,
    /// A book or a podcast: seconds back and on have buttons.
    pub spoken: bool,
    pub shuffle: Option<bool>,
    pub repeat: Option<&'static str>,
    pub steps: Option<Steps>,
    pub chips: &'a [Chip],
    pub note: Option<&'a str>,
    pub panel: Option<Panel<'a>>,
    /// Karaoke with its controls put away: only the words, and a press anywhere brings the rest back.
    pub bare: bool,
}

/// The visualizer behind it all, whose controls are drawn over the player.
pub struct Visual<'a> {
    pub show: &'a mut Show,
    /// How far its open sheet is scrolled.
    pub scrolled: f32,
}

fn blend(from: Rgba, to: Rgba, part: f32) -> Rgba {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * part.clamp(0.0, 1.0)).round() as u8;
    let (Rgba(a), Rgba(b)) = (from, to);
    Rgba([mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2]), mix(a[3], b[3])])
}

/// The shapes of the buttons, as filled outlines on a grid of 24.
pub(super) const PLAY_SHAPE: &str = "M7 4l13 8l-13 8z";
pub(super) const PAUSE_SHAPE: &str = "M6 4h4v16H6zM14 4h4v16h-4z";
const PREVIOUS_SHAPE: &str = "M5 5h3v14H5zM20 5v14L9 12z";
const NEXT_SHAPE: &str = "M16 5h3v14h-3zM4 5l11 7L4 19z";
const SHUFFLE_SHAPE: &str = "M3 6h4l8 10h2v-3l5 4l-5 4v-3h-3L6 8H3zM3 16h3l2.5-3l1.5 2l-3 3H3zM12.5 9L15 6h2V3l5 4l-5 4V8h-1l-2 3z";
const REPEAT_SHAPE: &str = "M6 6h11V3l5 4l-5 4V8H8v4H6zM18 18H7v3l-5-4l5-4v3h9v-4h2z";
const REPEAT_ONE_SHAPE: &str = "M6 6h11V3l5 4l-5 4V8H8v4H6zM18 18H7v3l-5-4l5-4v3h9v-4h2zM11 9.5h2.5v5H12V11h-1z";
const QUEUE_SHAPE: &str = "M3 5h14v2H3zM3 10h14v2H3zM3 15h9v2H3zM15 14l7 4l-7 4z";
const READ_SHAPE: &str = "M3 5h18v2H3zM3 9h18v2H3zM3 13h18v2H3zM3 17h12v2H3z";
const BOOK_SHAPE: &str = "M3 5h7l2 2l2-2h7v14h-7l-2 2l-2-2H3zM5 7v10h6V8.5L9.5 7zM13 8.5V17h6V7h-4.5z";
const LYRICS_SHAPE: &str = "M3 5h10v2H3zM3 10h10v2H3zM3 15h8v2H3zM17 5h5v3h-3v9a3 3 0 1 1-2-2.8z";
const VOLUME_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 8.5l1.4-1.4a7 7 0 0 1 0 9.8L15 15.5a5 5 0 0 0 0-7z";
const QUIETER_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 11h7v2h-7z";
const LOUDER_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 11h2.5V8.5h2V11H22v2h-2.5v2.5h-2V13H15z";
const OPEN_SHAPE: &str = "M12 7l8 8l-2 2l-6-6l-6 6l-2-2z";
const MUTE_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 9.4L16.4 8l2.6 2.6L21.6 8L23 9.4L20.4 12l2.6 2.6l-1.4 1.4l-2.6-2.6l-2.6 2.6l-1.4-1.4l2.6-2.6z";
const HEART_SHAPE: &str = "M12 21l-8-8a5 5 0 0 1 8-7a5 5 0 0 1 8 7z";
const AGAIN_SHAPE: &str = "M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z";
const COVER_SHAPE: &str = "M3 3h18v18H3zM5 5v14h14V5zM6 17l4-5l3 3l2-2l3 4z";
const MIC_SHAPE: &str = "M9 3h6v10H9zM5 10h2a5 5 0 0 0 10 0h2a7 7 0 0 1-6 7v4h-2v-4a7 7 0 0 1-6-7z";
const SING_SHAPE: &str = "M4 4h9v8H4zM2 21a6 6 0 0 1 12 0zM16 8l1.4-1.4a7 7 0 0 1 0 9.8L16 15a5 5 0 0 0 0-7z";
const MIX_SHAPE: &str =
    "M5 3h2v10h2v3H7v5H5v-5H3v-3h2zM11 3h2v3h2v3h-2v12h-2V9H9V6h2zM17 3h2v12h2v3h-2v3h-2v-3h-2v-3h2z";
const CHAPTERS_SHAPE: &str = "M3 5h3v3H3zM8 5h13v3H8zM3 11h3v3H3zM8 11h13v3H8zM3 17h3v3H3zM8 17h13v3H8z";
const MOON_SHAPE: &str = "M12 3a9 9 0 1 0 9 9a7 7 0 0 1-9-9z";
const GAUGE_SHAPE: &str =
    "M12 5a10 10 0 0 1 10 10v3h-3v-3a7 7 0 0 0-14 0v3H2v-3A10 10 0 0 1 12 5zM11 16l5-7l-2 8a2 2 0 0 1-3-1z";
const BACKDROP_SHAPE: &str = "M12 3l10 6l-10 6L2 9zM4 13l8 5l8-5l2 1.5l-10 6.5l-10-6.5z";
pub(super) const MORE_SHAPE: &str = "M3 10h4v4H3zM10 10h4v4h-4zM17 10h4v4h-4z";
pub(super) const FULL_SHAPE: &str = "M4 4h6v2H6v4H4zM14 4h6v6h-2V6h-4zM4 14h2v4h4v2H4zM18 14h2v6h-6v-2h4z";
pub(super) const WINDOW_SHAPE: &str = "M8 4h2v6H4V8h4zM14 4h2v4h4v2h-6zM4 14h6v6H8v-4H4zM14 14h6v2h-4v4h-2z";
const STOP_SHAPE: &str = "M6 6h12v12H6z";
const COLLAPSE_SHAPE: &str = "M12 17l-8-8l2-2l6 6l6-6l2 2z";
/// An arrow most of the way round, open at the top: anticlockwise for back, clockwise for on.
pub(super) const BACK_SHAPE: &str = "M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z";
pub(super) const ON_SHAPE: &str = "M12 5V1l5 5l-5 5V7a6 6 0 1 0 6 6h2a8 8 0 1 1-8-8z";

/// A round button with a shape in it. The words it is given are what a screen reader says.
pub(super) fn round(scene: &mut Scene, button: Pill<'_>, shape: &str) {
    let Pill { off, key, spoken, rect, action, fill, color, focus, .. } = button;
    let (fill, color) = if off { (fill.with_opacity(0.45), color.with_opacity(0.45)) } else { (fill, color) };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: None };
    let node = scene.push(key, rect, None, paint);
    node.focus = focus;
    node.action = (!off).then_some(action);
    node.access = Some(Access::new(Role::Button, spoken).disabled(off));
    let side = rect.h * 0.5;
    let inside = Rect::new(rect.x + (rect.w - side) / 2.0, rect.y + (rect.h - side) / 2.0, side, side);
    scene.push(&format!("{key}/icon"), inside, None, Paint::Icon { name: format!("outline:{shape}"), color });
}

/// The bar over the foot of a page for what plays here: the cover and the names, moving it in the middle, the rest at
/// the right, and how far it is along its top. A narrow window has the buttons in a row of their own.
pub(super) fn bar(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    bar: &Bar<'_>,
    (paused, steps): (bool, Option<Steps>),
    lift: f32,
) -> Vec<NodeId> {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let high = size * 8.2;
    // A television's 5% is all the margin there is.
    let (inset, edge) = if viewport.tv { (super::safe(viewport).insets, 0.0) } else { (inset, size) };
    let rect = Rect::new(
        inset.left + edge,
        height - inset.bottom.max(lift) - high - size * 0.6,
        width - inset.left - inset.right - edge * 2.0,
        high,
    );
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let drawn_from = scene.nodes.len();
    scene.push("bar", rect, None, paint).access = Some(Access::new(Role::Region, "Now playing"));
    if let Some(done) = bar.done {
        let track = Rect::new(rect.x + size, rect.y, (rect.w - size * 2.0).max(0.0), 3.0);
        let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 1.5, border: None };
        scene.push("bar/track", track, None, line(theme.border)).access = Some(
            Access::new(Role::Progress, "Position").range(Range {
                now: f64::from(done),
                min: 0.0,
                max: 1.0,
                step: None,
            }),
        );
        let played = Rect { w: track.w * done.clamp(0.0, 1.0), ..track };
        if played.w > 1.0 {
            scene.push("bar/done", played, None, line(theme.accent));
        }
        // A press along the line goes there.
        let part = track.w / SEEK_PARTS as f32;
        for (at, name) in seek_names().iter().enumerate() {
            let hit = Rect::new(track.x + part * at as f32, track.y - size * 0.5, part, size * 1.3);
            let node = scene.push(name, hit, None, Paint::None);
            node.action = Some(Action::App(name));
            node.access = Some(Access::hidden());
        }
    }

    let one_row = rect.w > size * 38.0;
    let pad = size * 0.8;
    let (tall, big, gap) = (size * 2.6, size * 3.2, size * 0.4);
    let mut right: Vec<(&'static str, &str, &str)> = vec![
        (BAR_OPEN, OPEN_SHAPE, "Back to the player"),
        (BAR_COLLAPSE, COLLAPSE_SHAPE, "Collapse the player"),
        (BAR_STOP, STOP_SHAPE, "Stop"),
    ];
    // A television's loudness is on its own remote.
    if bar.volume && one_row && !viewport.tv {
        right.push((BAR_QUIETER, QUIETER_SHAPE, "Volume down"));
        right.push((BAR_LOUDER, LOUDER_SHAPE, "Volume up"));
    }
    let extras = bar.extras.as_ref().filter(|_| rect.w > size * 62.0);
    if let Some(extras) = extras {
        let more = [
            (BAR_LIKE, HEART_SHAPE, if extras.liked == Some(true) { "Remove from liked songs" } else { "Add to liked songs" }),
            (BAR_QUEUE, QUEUE_SHAPE, "Queue"),
            (BAR_MORE, MORE_SHAPE, "More"),
        ];
        right.splice(0..0, more.into_iter().skip(usize::from(extras.liked.is_none())));
    }
    let right_w = right.len() as f32 * (tall + gap) - gap;
    let right_x = rect.right() - pad - right_w;
    let moving_w = if steps.is_some() { tall * 2.0 + big + gap * 2.0 } else { big };
    let moving_w = moving_w + if extras.is_some() { (tall + gap) * 2.0 } else { 0.0 };
    let middle = rect.x + (rect.w - moving_w) / 2.0;
    let moving_x = middle.min(right_x - moving_w - gap).max(rect.x + pad);
    // The middle of the row the buttons stand in.
    let level = if one_row { rect.y + rect.h / 2.0 } else { rect.bottom() - pad - big / 2.0 };

    let side = if one_row { size * 5.0 } else { size * 3.2 };
    let picture = Rect::new(rect.x + pad, if one_row { level - side / 2.0 } else { rect.y + pad }, side, side);
    let paint = match bar.picture {
        Some(url) => {
            Paint::Image { url: url.to_owned(), fill: true, radius: size * 0.5, placeholder: theme.border }
        }
        None => Paint::Box { fill: Fill::Solid(theme.border), radius: size * 0.5, border: None },
    };
    scene.push("bar/picture", picture, None, paint);
    let text_x = picture.right() + pad;
    let text_end = if one_row { moving_x - pad } else { rect.right() - pad };
    let text_w = (text_end - text_x).max(0.0);
    let y = picture.y + (side - size * 2.7) / 2.0;
    let spoken = match bar.subtitle {
        Some(subtitle) => format!("{}, {subtitle}", bar.title),
        None => bar.title.to_owned(),
    };
    let align = |style: TextStyle| if bar.rtl { TextStyle { align: Align::Right, ..style } } else { style };
    let style = align(TextStyle::new(size, theme.text).bold());
    let title = Paint::Text { text: bar.title.to_owned(), style };
    scene.push("bar/title", Rect::new(text_x, y, text_w, size * 1.4), None, title).access =
        Some(Access::new(Role::Text, spoken));
    if let Some(subtitle) = bar.subtitle {
        let style = align(TextStyle::new(size * 0.85, theme.text_secondary));
        let sub = Paint::Text { text: subtitle.to_owned(), style };
        scene.push("bar/sub", Rect::new(text_x, y + size * 1.5, text_w, size * 1.2), None, sub);
    }

    if let Some(extras) = extras {
        let style = align(TextStyle::new(size * 0.8, theme.text_secondary));
        let at = Rect::new(text_x, y + size * 2.8, text_w, size * 1.1);
        scene.push("bar/time", at, None, Paint::Text { text: extras.time.clone(), style });
    }

    let liked = extras.is_some_and(|extras| extras.liked == Some(true));
    let mut ids = Vec::new();
    let mut put = |scene: &mut Scene, key: &'static str, shape: &str, spoken: &str, x: f32, main: bool, off: bool| {
        let high = if main { big } else { tall };
        let on = main
            || (key == BAR_LIKE && liked)
            || extras.is_some_and(|extras| {
                (key == BAR_SHUFFLE && extras.shuffle) || (key == BAR_REPEAT && extras.repeat != "off")
            });
        let (fill, color) = if on { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
        let button = Pill {
            off,
            key,
            words: "",
            spoken,
            rect: Rect::new(x, level - high / 2.0, high, high),
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: 100_000 + ids.len() as u32, group: Some("bar".to_owned()) }),
        };
        round(scene, button, shape);
        ids.push(NodeId::of(key));
    };
    let moving_from = scene.nodes.len();
    let mut x = moving_x;
    if let Some(extras) = extras {
        let spoken = if extras.shuffle { "Shuffle is on" } else { "Shuffle is off" };
        put(scene, BAR_SHUFFLE, SHUFFLE_SHAPE, spoken, x, false, false);
        x += tall + gap;
    }
    if steps.is_some() {
        put(scene, BAR_PREVIOUS, PREVIOUS_SHAPE, "Previous", x, false, false);
        x += tall + gap;
    }
    let (shape, play) = if paused { (PLAY_SHAPE, "Play") } else { (PAUSE_SHAPE, "Pause") };
    put(scene, BAR_PLAY_PAUSE, shape, play, x, true, false);
    x += big + gap;
    if let Some(steps) = steps {
        put(scene, BAR_NEXT, NEXT_SHAPE, "Next", x, false, !steps.next);
        x += tall + gap;
    }
    if let Some(extras) = extras {
        let (shape, spoken) = match extras.repeat {
            "all" => (REPEAT_SHAPE, "Repeat: all"),
            "one" => (REPEAT_ONE_SHAPE, "Repeat: this song"),
            _ => (REPEAT_SHAPE, "Repeat: off"),
        };
        put(scene, BAR_REPEAT, shape, spoken, x, false, false);
    }
    let moving_to = scene.nodes.len();
    for (at, (key, shape, spoken)) in right.into_iter().enumerate() {
        put(scene, key, shape, spoken, right_x + at as f32 * (tall + gap), false, false);
    }
    if bar.rtl {
        // Every part goes to the other side; previous, play and next keep their own order, as they do everywhere.
        let across = |x: f32, wide: f32| rect.x + rect.right() - x - wide;
        let moved = across(moving_x, moving_w) - moving_x;
        for (at, node) in scene.nodes.iter_mut().enumerate().skip(drawn_from) {
            let to = &mut node.rect;
            to.x = if (moving_from..moving_to).contains(&at) { to.x + moved } else { across(to.x, to.w) };
        }
    }
    ids
}

/// The bar folded to a round button in the corner: the cover, which opens it again, with a ring for how far it is, and
/// Play or Pause beside it.
pub(super) fn folded(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    bar: &Bar<'_>,
    paused: bool,
    lift: f32,
) -> Vec<NodeId> {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let (cover, play, pad, gap) = (size * 3.2, size * 2.8, size * 0.6, size * 0.5);
    let (wide, high) = (pad * 2.0 + cover + gap + play, cover + pad * 2.0);
    let x = if bar.rtl { inset.left + size } else { width - inset.right - size - wide };
    let rect = Rect::new(x, height - inset.bottom.max(lift) - high - size * 0.6, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: high / 2.0, border: Some((1.0, theme.border)) };
    scene.push("bar", rect, None, paint).access = Some(Access::new(Role::Region, "Now playing"));
    let picture = Rect::new(rect.x + pad, rect.y + pad, cover, cover);
    let focus = |order: u32| Some(Focus { order, group: Some("bar".to_owned()) });
    let under = Paint::Box { fill: Fill::Solid(theme.border), radius: cover / 2.0, border: None };
    let node = scene.push(BAR_EXPAND, picture, None, under);
    node.focus = focus(100_000);
    node.action = Some(Action::App(BAR_EXPAND));
    node.access = Some(Access::new(Role::Button, format!("Show the player: {}", bar.title)));
    if let Some(url) = bar.picture {
        let paint = Paint::Image { url: url.to_owned(), fill: true, radius: cover / 2.0, placeholder: theme.border };
        scene.push("bar/picture", picture, None, paint);
    }
    if let Some(done) = bar.done.filter(|done| *done > 0.0) {
        let around = Rect::new(picture.x - 3.0, picture.y - 3.0, cover + 6.0, cover + 6.0);
        let paint = Paint::Shape {
            path: ring(around.w / 2.0, done),
            fill: Fill::Solid(Rgba::TRANSPARENT),
            line: Some((2.5, theme.accent)),
        };
        scene.push("bar/ring", around, None, paint).access =
            Some(Access::new(Role::Progress, "Position").range(Range {
                now: f64::from(done),
                min: 0.0,
                max: 1.0,
                step: None,
            }));
    }
    let (shape, words) = if paused { (PLAY_SHAPE, "Play") } else { (PAUSE_SHAPE, "Pause") };
    let button = Pill {
        off: false,
        key: BAR_PLAY_PAUSE,
        words: "",
        spoken: words,
        rect: Rect::new(picture.right() + gap, rect.y + (high - play) / 2.0, play, play),
        action: Action::App(BAR_PLAY_PAUSE),
        fill: theme.accent,
        color: theme.on_accent,
        focus: focus(100_001),
    };
    round(scene, button, shape);
    vec![NodeId::of(BAR_EXPAND), NodeId::of(BAR_PLAY_PAUSE)]
}

/// The path of a ring from the top, clockwise, as far round as `done` of the way, in a square twice `half` across.
fn ring(half: f32, done: f32) -> String {
    const STEPS: f32 = 90.0;
    let steps = (done.clamp(0.0, 1.0) * STEPS).ceil().max(1.0) as usize;
    let radius = half - 1.25;
    let point = |at: usize| {
        let turn = (at as f32 / STEPS).min(done) * std::f32::consts::TAU;
        format!("{:.2} {:.2}", half + radius * turn.sin(), half - radius * turn.cos())
    };
    let mut path = format!("M{}", point(0));
    for at in 1..=steps {
        path.push('L');
        path.push_str(&point(at));
    }
    path
}

/// A button that jumps: the arrow round, with the seconds small inside it.
pub(super) fn jump(scene: &mut Scene, button: Pill<'_>, shape: &str, seconds: &str) {
    let Pill { off, key, rect, color, .. } = button;
    let color = if off { color.with_opacity(0.45) } else { color };
    round(scene, button, "");
    scene.nodes.pop();
    let side = rect.h * 0.66;
    let inside = Rect::new(rect.x + (rect.w - side) / 2.0, rect.y + (rect.h - side) / 2.0, side, side);
    scene.push(&format!("{key}/icon"), inside, None, Paint::Icon { name: format!("outline:{shape}"), color });
    // The middle of the arrow's circle is a little under the middle of its square.
    let small = side * 0.27;
    let at = Rect::new(inside.x, inside.y + side * 13.0 / 24.0 - small * 0.65, side, small * 1.3);
    let style = TextStyle::new(small, color).bold().centered();
    scene.push(&format!("{key}/seconds"), at, None, Paint::Text { text: seconds.to_owned(), style });
}

fn words_wide(words: &str) -> f32 {
    words.chars().count() as f32 * 0.6 + 2.0
}

pub fn scene(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    now: &Listening<'_>,
    visual: Option<Visual<'_>>,
) -> Scene {
    let (width, height) = viewport.size;
    let size = base(viewport);
    let mut scene = Scene::new(SCENE, viewport.size, theme);
    let everything = Rect::new(0.0, 0.0, width, height);
    match (&now.behind, now.cover) {
        (Behind::Video, _) => {
            scene.background = Rgba::TRANSPARENT;
            scene.push("video", everything, None, Paint::Video);
        }
        (Behind::View(slot), _) => {
            let ground = Paint::Box { fill: Fill::Solid(black(255)), radius: 0.0, border: None };
            scene.push("ground", everything, None, ground);
            scene.push("visualizer", everything, None, Paint::View { slot: slot.clone() });
        }
        (Behind::Shapes(shapes), _) => {
            let ground = Paint::Box { fill: Fill::Solid(black(255)), radius: 0.0, border: None };
            scene.push("ground", everything, None, ground);
            for (at, (rect, paint)) in shapes.iter().enumerate() {
                scene.push(&format!("spectrum/{at}"), *rect, None, paint.clone());
            }
        }
        (Behind::Cover, Some(url)) => {
            let paint = Paint::Image { url: url.to_owned(), fill: true, radius: 0.0, placeholder: theme.background };
            scene.push("behind", everything, None, paint);
        }
        (Behind::Cover, None) => {}
    }
    // Dark enough over any picture for the words to be read.
    let dark = match (&now.behind, &now.middle) {
        (Behind::Cover, _) => 205,
        (_, Middle::Cover) => 70,
        _ => 150,
    };
    let shade = Paint::Box { fill: Fill::Solid(black(dark)), radius: 0.0, border: None };
    scene.push("shade", everything, None, shade);

    let inset = viewport.insets;
    // A television cuts off the edge of its picture: nothing to press stands there.
    let safe = super::safe(viewport).insets;
    let free = if viewport.tv {
        Rect::new(safe.left, safe.top, width - safe.left - safe.right, height - safe.top - safe.bottom)
    } else {
        let side = size * 1.2;
        Rect::new(
            inset.left + side,
            inset.top + size,
            width - inset.left - inset.right - side * 2.0,
            height - inset.top - inset.bottom - size * 2.0,
        )
    };
    // A phone on its side has no height for the art or the words over the controls: they stand beside each other.
    let low = !viewport.tv && !now.bare && visual.is_none() && free.h < size * 28.0 && free.w >= size * 36.0;
    let low = low && matches!(now.behind, Behind::Cover | Behind::Video);
    let (under, art) = (free.y + size * 3.4, free.w * 0.4);
    let aside = art + size * 1.5;
    let place = match low {
        true => Rect::new(if now.rtl { free.x } else { free.x + aside }, free.y, free.w - aside, free.h),
        false => free,
    };
    let (foot, room) = if now.bare {
        (free.bottom(), free)
    } else {
        top(&mut scene, theme, size, free, now);
        let foot = controls(&mut scene, theme, text, size, viewport.tv, place, now);
        let room = match low {
            true => Rect::new(if now.rtl { free.right() - art } else { free.x }, under, art, free.bottom() - under),
            false => Rect::new(free.x, under, free.w, (foot - size - under).max(0.0)),
        };
        (foot, room)
    };
    match &now.middle {
        Middle::Cover => {
            cover(&mut scene, theme, size, room, now, !viewport.comfort.reduce_transparency);
            if !viewport.comfort.reduce_transparency {
                shade_art(&mut scene, size, now.art);
            }
        }
        Middle::Note(words) => {
            let style = TextStyle::new(size * 1.1, WHITE).centered().lines(4);
            let rect = Rect::new(room.x, room.y + room.h * 0.35, room.w, size * 6.0);
            scene.push("hear/none", rect, None, Paint::Text { text: (*words).to_owned(), style }).access =
                Some(Access::new(Role::Status, *words));
        }
        Middle::Words(following) if following.karaoke && following.lyrics.synced => {
            karaoke(&mut scene, theme, text, size, room, following);
        }
        Middle::Words(following) => lyrics(&mut scene, text, size, room, following),
    }
    if let Some(note) = now.note.filter(|_| !now.bare) {
        let rect = Rect::new(place.x, foot - size * 2.2, place.w, size * 2.0);
        let style = TextStyle::new(size * 0.9, WHITE).centered().lines(2);
        scene.push("hear/note", rect, None, Paint::Text { text: note.to_owned(), style }).access =
            Some(Access::new(if note == MONO { Role::Text } else { Role::Status }, note));
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));
    if now.bare {
        let node = scene.push(WAKE, everything, None, Paint::None);
        node.action = Some(Action::App(WAKE));
        node.focus = Some(Focus { order: 0, group: None });
        node.access = Some(Access::new(Role::Button, "Show the controls"));
        scene.default_focus = Some(NodeId::of(WAKE));
    }
    if let Some(Visual { show, scrolled }) = visual {
        // The controls stand between the buttons at the top and the title; a card or a sheet may have it all.
        let foot = if now.note.is_some() { foot - size * 2.2 } else { foot };
        let insets = if show.modal() {
            [inset.top, inset.right, inset.bottom, inset.left]
        } else {
            [room.y, inset.right, (height - foot).max(0.0), inset.left]
        };
        let frame = Frame { width, height, unit: size, insets, rtl: false };
        let words = RefCell::new(&mut *text);
        let view = show.lay(frame, &|words_of, points, bold| {
            let style = TextStyle::new(points, WHITE);
            let style = if bold { style.bold() } else { style };
            words.borrow_mut().measure(&words_of.text(), &style, f32::MAX).width
        });
        crate::screens::visualizer::draw(&mut scene, theme, text, view, size, scrolled);
    }
    if let Some(shown) = &now.panel {
        panel(&mut scene, viewport, theme, if viewport.tv { size * 1.17 } else { size }, shown);
    }
    scene
}

/// The buttons that stand in the top row beside closing, in this order: volume, like, queue and the rest.
const TOP: [&str; 5] = [crate::screens::HUSH, LIKE, QUEUE, FULL, MORE];

fn top(scene: &mut Scene, theme: &Theme, size: f32, free: Rect, now: &Listening<'_>) {
    // Never under what a finger needs.
    let tall = (size * 2.6).max(44.0);
    let group = || Some("hear/top".to_owned());
    let buttons = [(COLLAPSE, COLLAPSE_SHAPE, "Close the full player"), (BAR_STOP, STOP_SHAPE, "Stop playing and close")];
    for (at, (key, shape, spoken)) in (0..).zip(buttons) {
        let x = if at == 0 { free.x } else { free.right() - tall };
        let button = Pill {
            off: false,
            key,
            words: "",
            spoken,
            rect: Rect::new(x, free.y, tall, tall),
            action: Action::App(key),
            fill: black(150),
            color: WHITE,
            // The one that stops stands last in the row, after those between.
            focus: Some(Focus { order: 1 + at * 8, group: group() }),
        };
        round(scene, button, shape);
    }
    // Before the button that stops, from it outwards.
    let mut x = free.right() - tall;
    let mut right = 1.0;
    for (at, name) in (0..).zip(TOP.into_iter().rev()) {
        if name == FULL {
            let Some(full) = now.full else { continue };
            x -= tall + size * 0.4;
            right += 1.0;
            let (shape, spoken) =
                if full { (WINDOW_SHAPE, "Leave the full screen") } else { (FULL_SHAPE, "Full screen") };
            let button = Pill {
                off: false,
                key: FULL,
                words: "",
                spoken,
                rect: Rect::new(x, free.y, tall, tall),
                action: Action::App(FULL),
                fill: black(150),
                color: WHITE,
                focus: Some(Focus { order: 8 - at, group: group() }),
            };
            round(scene, button, shape);
            continue;
        }
        let Some((chip, shape)) = now.chips.iter().find(|chip| chip.name == name).zip(chip_shape(name)) else {
            continue;
        };
        x -= tall + size * 0.4;
        right += 1.0;
        let on = chip.on == Some(true);
        let button = Pill {
            off: false,
            key: chip.name,
            words: "",
            spoken: chip.spoken.as_deref().unwrap_or(&chip.words),
            rect: Rect::new(x, free.y, tall, tall),
            action: Action::App(chip.name),
            fill: if on { theme.accent } else { black(150) },
            color: if on { theme.on_accent } else { WHITE },
            focus: Some(Focus { order: 8 - at, group: group() }),
        };
        round(scene, button, shape);
        if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of(chip.name)) {
            node.access = node.access.take().map(|access| access.selected(on));
        }
    }
    let words = if now.loading { "Loading…" } else { now.chapter.unwrap_or("Now playing") };
    let style = TextStyle::new(size * 0.9, theme.text_secondary.with_opacity(1.0)).centered();
    let style = TextStyle { color: WHITE.with_opacity(0.85), ..style };
    // Between the two ends; a narrow window has no room for it, and a screen reader still hears it.
    let aside = right * (tall + size * 0.4);
    // Cut to a few letters it says nothing, as in a headset, whose words are large for its panel.
    let between = free.w - aside * 2.0;
    let wide = if between < size * 6.0 { 0.0 } else { between };
    let rect = Rect::new(free.x + aside, free.y + size * 0.7, wide, size * 1.3);
    scene.push("hear/heading", rect, None, Paint::Text { text: words.to_owned(), style }).access =
        Some(Access::new(Role::Status, words));
}

const NOTE: &str = "outline:M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z";

fn cover(scene: &mut Scene, theme: &Theme, size: f32, room: Rect, now: &Listening<'_>, finer: bool) {
    // Over something that moves the cover is small, so that it can be seen.
    let most = match now.behind {
        Behind::Cover => size * 30.0,
        _ => size * 9.0,
    };
    let wide = sleeve::wide(now.art);
    // Only a square cover that stands by itself has a floor to be seen in.
    let square = matches!(now.art, ArtLook::Cover | ArtLook::Sleeve);
    let reflected = now.cover.filter(|_| finer && square && matches!(now.behind, Behind::Cover));
    let high = if reflected.is_some() { 1.0 + REFLECTION_GAP + REFLECTION } else { 1.0 };
    let side = (room.w / wide).min(room.h / high).min(most);
    if side < size * 4.0 {
        return;
    }
    let y = match now.behind {
        Behind::Cover => room.y + (room.h - side * high) / 2.0,
        // The visualizer's bar stands at the foot of the room.
        Behind::View(_) | Behind::Shapes(_) => room.y,
        Behind::Video => room.bottom() - side,
    };
    // Whatever stands out of the sleeve is centred with it.
    let x = match now.behind {
        Behind::Cover => room.x + (room.w - side * wide) / 2.0 + if now.rtl { side * (wide - 1.0) } else { 0.0 },
        _ if now.rtl => room.right() - side,
        _ => room.x,
    };
    let rect = Rect::new(x, y, side, side);
    let said = format!("Cover of {}", now.title);
    let through = now.duration.filter(|all| *all > 0.0).map_or(0.0, |all| (now.position / all) as f32);
    sleeve::draw(scene, theme, rect, now.cover, &said, now.art, (now.rtl, now.turn, now.out, through, now.paused));
    // With no art a plain square says nothing: a note stands on it.
    if now.cover.is_none() && matches!(now.art, ArtLook::Cover | ArtLook::Sleeve | ArtLook::Round) {
        let note = side * 0.36;
        let at = Rect::new(rect.x + (side - note) / 2.0, rect.y + (side - note) / 2.0, note, note);
        let paint = Paint::Icon { name: NOTE.into(), color: theme.text_secondary };
        scene.push("hear/cover/note", at, None, paint);
    }
    if let Some(url) = reflected {
        let under = Rect::new(rect.x, rect.bottom() + side * REFLECTION_GAP, side, side * REFLECTION);
        let url = format!("{MIRROR}{url}");
        let paint = Paint::Image { url, fill: true, radius: side * 0.03, placeholder: Rgba::TRANSPARENT };
        scene.push("hear/reflection", under, None, paint);
    }
}

/// A soft shadow under the large art, and under the record where it stands out of its sleeve.
fn shade_art(scene: &mut Scene, size: f32, look: ArtLook) {
    let shadow = witty_scene::Shadow { down: size * 0.6, blur: size * 1.8, alpha: 0.45 };
    let record = (look == ArtLook::Sleeve).then(|| NodeId::of("hear/disc"));
    for node in &mut scene.nodes {
        if node.id == NodeId::of("hear/cover") || Some(node.id) == record {
            node.look.shadow = Some(shadow);
        }
    }
}

/// The count on the top corner of a button. The button's own spoken words say it too.
fn badge(scene: &mut Scene, theme: &Theme, size: f32, key: &str, over: Rect, count: usize) {
    let text = if count > 99 { "99+".to_owned() } else { count.to_string() };
    let high = size * 1.25;
    let wide = high.max(text.len() as f32 * size * 0.55 + size * 0.5);
    let rect = Rect::new(over.right() - wide * 0.75, over.y - high * 0.25, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: high / 2.0, border: None };
    scene.push(&format!("{key}/count"), rect, None, paint);
    let style = TextStyle::new(size * 0.75, theme.on_accent).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (high - size * 0.95) / 2.0, wide, size * 0.95);
    scene.push(&format!("{key}/count/words"), inside, None, Paint::Text { text, style });
}

/// A button with its picture and then its words.
fn pictured(scene: &mut Scene, size: f32, button: Pill<'_>, shape: &str, words: &str) {
    let (key, rect, color) = (button.key, button.rect, button.color);
    round(scene, button, shape);
    let side = rect.h * 0.5;
    if let Some(icon) = scene.nodes.last_mut() {
        icon.rect.x = rect.x + rect.h * 0.25;
    }
    let x = rect.x + rect.h * 0.25 + side + size * 0.5;
    let inside = Rect::new(x, rect.y + (rect.h - size * 1.3) / 2.0, (rect.right() - x).max(0.0), size * 1.3);
    let style = TextStyle::new(size, color).bold();
    scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.to_owned(), style });
}

/// The picture of each button that isn't one of the transport's.
fn chip_shape(name: &str) -> Option<&'static str> {
    match name {
        LIKE => Some(HEART_SHAPE),
        MORE => Some(MORE_SHAPE),
        QUEUE => Some(QUEUE_SHAPE),
        FACE_LYRICS => Some(LYRICS_SHAPE),
        READ => Some(READ_SHAPE),
        EXTRAS => Some(BOOK_SHAPE),
        LINE_BACK => Some(PREVIOUS_SHAPE),
        LINE_ON => Some(NEXT_SHAPE),
        SOUND => Some(VOLUME_SHAPE),
        crate::screens::HUSH => Some(MUTE_SHAPE),
        crate::screens::TRY_AGAIN => Some(AGAIN_SHAPE),
        FACE_ART => Some(COVER_SHAPE),
        FACE_KARAOKE => Some(MIC_SHAPE),
        SING => Some(SING_SHAPE),
        MIX => Some(MIX_SHAPE),
        CHAPTER_BACK => Some(PREVIOUS_SHAPE),
        CHAPTER_ON => Some(NEXT_SHAPE),
        CHAPTERS => Some(CHAPTERS_SHAPE),
        SLEEP => Some(MOON_SHAPE),
        SPEED => Some(GAUGE_SHAPE),
        BACKDROP => Some(BACKDROP_SHAPE),
        _ => None,
    }
}

/// The title, the bar and the buttons, along the foot. Says where they begin.
fn controls(
    scene: &mut Scene,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    size: f32,
    tv: bool,
    free: Rect,
    now: &Listening<'_>,
) -> f32 {
    let gap = size * 0.5;
    let widest = free.w.min(size * 60.0);
    let left = free.x + (free.w - widest) / 2.0;

    // The buttons that open things, in as many rows as they take, from the foot up.
    let small = size * 0.9;
    let style = TextStyle::new(small, WHITE).bold();
    // Each has its picture; its words stand beside it where the window is wide.
    // Across a room nothing to press is under 66 points high.
    let (square, between, worded) = (if tv { 66.0 } else { 48.0 }, 8.0, free.w >= 840.0);
    let chips: Vec<(usize, f32)> = now
        .chips
        .iter()
        .enumerate()
        .filter(|(_, chip)| !TOP.contains(&chip.name))
        .map(|(at, chip)| {
            let wide = if worded {
                (text.measure(&chip.words, &style, widest).width + square + small).min(widest)
            } else {
                square
            };
            (at, wide)
        })
        .collect();
    let packed = |limit: f32| {
        let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
        let mut used = 0.0;
        for &(at, wide) in &chips {
            if used > 0.0 && used + wide > limit {
                rows.push(Vec::new());
                used = 0.0;
            }
            used += wide + between;
            if let Some(row) = rows.last_mut() {
                row.push((at, wide));
            }
        }
        rows
    };
    // As few rows as fit, and about as many in each: never one button by itself under a full row.
    let fewest = packed(widest).len();
    let mut limit = chips.iter().map(|(_, wide)| wide + between).sum::<f32>() / fewest as f32;
    while limit < widest && packed(limit).len() > fewest {
        limit += 8.0;
    }
    let rows = packed(limit.min(widest));
    let mut y = free.bottom() - rows.len() as f32 * (square + between) + between;
    let chips_top = y;
    for (line, row) in rows.iter().enumerate() {
        let all: f32 = row.iter().map(|(_, wide)| wide + between).sum::<f32>() - between;
        let mut x = left + (widest - all) / 2.0;
        for (at, wide) in row {
            let chip = &now.chips[*at];
            let on = chip.on == Some(true);
            let button = Pill {
                off: false,
                key: chip.name,
                words: "",
                spoken: chip.spoken.as_deref().unwrap_or(&chip.words),
                rect: Rect::new(x, y, *wide, square),
                action: Action::App(chip.name),
                fill: if on { theme.accent } else { black(150) },
                color: if on { theme.on_accent } else { WHITE },
                focus: Some(Focus { order: 40 + *at as u32, group: Some(format!("hear/chips/{line}")) }),
            };
            let shape = chip_shape(chip.name).unwrap_or(MORE_SHAPE);
            if worded {
                pictured(scene, small, button, shape, &chip.words);
            } else {
                round(scene, button, shape);
            }
            if let Some(access) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of(chip.name)) {
                access.access = access.access.take().map(|access| access.selected(on));
            }
            if let Some(count) = chip.count.filter(|count| *count > 0) {
                badge(scene, theme, size, chip.name, Rect::new(x, y, *wide, square), count);
            }
            x += wide + between;
        }
        y += square + between;
    }

    // The buttons that move it: a shape, or an arrow with the seconds that it jumps.
    let mut buttons: Vec<(&'static str, Result<&str, (&str, &str)>, &str, bool, bool)> = Vec::new();
    let play = if now.paused { (PLAY_SHAPE, "Play") } else { (PAUSE_SHAPE, "Pause") };
    if let Some(on) = now.shuffle.filter(|_| !now.spoken) {
        let spoken = if on { "Shuffle is on" } else { "Shuffle is off" };
        buttons.push((SHUFFLE, Ok(SHUFFLE_SHAPE), spoken, on, false));
    }
    if let Some(steps) = now.steps {
        buttons.push((PREVIOUS, Ok(PREVIOUS_SHAPE), "Previous", false, false));
        if now.spoken {
            buttons.push((REWIND, Err((BACK_SHAPE, "15")), "Back 15 seconds", false, false));
        }
        buttons.push((PLAY_PAUSE, Ok(play.0), play.1, true, false));
        if now.spoken {
            buttons.push((FORWARD, Err((ON_SHAPE, "30")), "Forward 30 seconds", false, false));
        }
        buttons.push((NEXT, Ok(NEXT_SHAPE), "Next", false, !steps.next));
    } else {
        let (back, on) = if now.spoken { ("15", "Back 15 seconds") } else { ("10", "Back") };
        buttons.push((REWIND, Err((BACK_SHAPE, back)), on, false, false));
        buttons.push((PLAY_PAUSE, Ok(play.0), play.1, true, false));
        let on = if now.spoken { "Forward 30 seconds" } else { "Forward" };
        buttons.push((FORWARD, Err((ON_SHAPE, "30")), on, false, false));
    }
    if let Some(repeat) = now.repeat.filter(|_| !now.spoken) {
        let (shape, spoken) = match repeat {
            "all" => (REPEAT_SHAPE, "Repeat: all"),
            "one" => (REPEAT_ONE_SHAPE, "Repeat: this song"),
            _ => (REPEAT_SHAPE, "Repeat: off"),
        };
        buttons.push((REPEAT, Ok(shape), spoken, repeat != "off", false));
    }
    // Round, the one that plays the largest, and all of them smaller where the window is narrow.
    let many = buttons.len() as f32;
    let unit = size.min(widest / ((many - 1.0) * 3.2 + 4.4 + (many - 1.0) * 0.6));
    let (small_one, big, apart) = (unit * 3.2, unit * 4.4, unit * 0.6);
    let row = chips_top - gap * 1.6 - big;
    let mut x = left + (widest - (many - 1.0) * (small_one + apart) - big) / 2.0;
    for (at, (key, shown, spoken, on, off)) in buttons.into_iter().enumerate() {
        let wide = if key == PLAY_PAUSE { big } else { small_one };
        let button = Pill {
            off,
            key,
            words: "",
            spoken,
            rect: Rect::new(x, row + (big - wide) / 2.0, wide, wide),
            action: Action::App(key),
            fill: if on { theme.accent } else { black(150) },
            color: if on { theme.on_accent } else { WHITE },
            focus: Some(Focus { order: 20 + at as u32, group: Some("hear/buttons".into()) }),
        };
        match shown {
            Ok(shape) => round(scene, button, shape),
            Err((shape, seconds)) => jump(scene, button, shape, seconds),
        }
        x += wide + apart;
    }

    // The bar, with how far it is and how long it all is.
    let longest = clock(now.duration.unwrap_or(now.position).max(now.position));
    let times = text.measure(&longest, &TextStyle::new(size * 0.85, WHITE), widest).width + size * 1.4;
    let bar_y = row - size * 1.7;
    let track = Rect::new(left + times, bar_y, (widest - times * 2.0).max(size), 4.0);
    let all = now.duration.filter(|all| *all > 0.0);
    let done = all.map_or(0.0, |all| (now.position / all).clamp(0.0, 1.0) as f32);
    let said = match all {
        Some(all) => format!("{} of {}", crate::music::spoken(now.position), crate::music::spoken(all)),
        None => crate::music::spoken(now.position),
    };
    let range = Range { now: now.position, min: 0.0, max: all.unwrap_or(now.position.max(1.0)), step: None };
    seek_bar(scene, theme, track, done, (said, range), size);
    for (at, tick) in now.ticks.iter().enumerate() {
        let x = track.x + track.w * tick.clamp(0.0, 1.0);
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.9)), radius: 1.0, border: None };
        scene.push(&format!("hear/tick/{at}"), Rect::new(x - 1.0, track.y - 3.0, 2.0, track.h + 6.0), None, paint);
    }
    let style = TextStyle::new(size * 0.85, WHITE);
    let line = |x: f32| Rect::new(x, bar_y - size * 0.45, times - size * 0.8, size * 1.2);
    scene.push("hear/at", line(left), None, Paint::Text { text: clock(now.position), style });
    if let Some(all) = all {
        let style = TextStyle { align: Align::Right, ..style };
        let paint = Paint::Text { text: clock(all), style };
        scene.push("hear/all", line(left + widest - times + size * 0.8), None, paint);
    }

    let mut y = bar_y - size * 1.4;
    if let Some(words) = now.line.filter(|words| !words.is_empty()) {
        y -= size * 1.4;
        let style = TextStyle::new(size, WHITE.with_opacity(0.85)).centered();
        scene.push("hear/line", Rect::new(left, y, widest, size * 1.4), None, Paint::Text {
            text: words.to_owned(),
            style,
        }).access = Some(Access::new(Role::Text, words));
    }
    y -= size * 2.0;
    let style = TextStyle::new(size * 1.4, WHITE).bold().centered();
    let node =
        scene.push("hear/title", Rect::new(left, y, widest, size * 1.9), None, Paint::Text {
            text: now.title.to_owned(),
            style,
        });
    let mut access = Access::new(Role::Heading, now.title);
    access.level = 1;
    node.access = Some(access);
    y
}

fn list(scene: &mut Scene, name: &str, viewport: Rect, content: f32, offset: f32, margin: f32) -> usize {
    scene.scrollers.push(Scroller {
        id: NodeId::of(name),
        parent: None,
        viewport,
        axis: Axis::Vertical,
        content,
        offset: offset.clamp(0.0, (content - viewport.h).max(0.0)),
        margin,
        reversed: false,
        covers: EVERYTHING,
    });
    scene.scrollers.len() - 1
}

/// The whole text, with the line that is sung now in the middle.
fn lyrics(scene: &mut Scene, text: &mut dyn TextMeasure, size: f32, room: Rect, following: &Following<'_>) {
    let lyrics = following.lyrics;
    let wide = room.w.min(size * 44.0);
    let room = Rect::new(room.x + (room.w - wide) / 2.0, room.y, wide, room.h);
    let own: Vec<&str> = if lyrics.lines.is_empty() {
        lyrics.plain.lines().collect()
    } else {
        lyrics.lines.iter().map(|line| line.text.as_str()).collect()
    };
    let follows = lyrics.synced && !following.read;
    let now = if follows { lyrics.line(following.ms) } else { None };
    let points = if follows { size * 1.5 } else { size * 1.15 };
    let gap = size * if follows { 0.9 } else { 0.35 };
    let mut y = gap;
    let mut places = Vec::with_capacity(own.len());
    for line in own.iter().take(MOST) {
        let style = TextStyle::new(points, WHITE).bold().lines(6);
        let high = if line.trim().is_empty() { points } else { text.measure(line, &style, wide).height.max(points) };
        places.push((y, high));
        y += high + gap;
    }
    let follow = now.and_then(|at| places.get(at)).map_or(0.0, |(top, high)| top + high / 2.0 - room.h / 2.0);
    let offset = following.scrolled.unwrap_or(follow);
    let scroller = list(scene, "hear/lyrics", room, y, offset, size * 3.0);
    for (at, (line, (top, high))) in own.iter().zip(&places).enumerate() {
        let sung = now == Some(at);
        let color = if sung || !follows { WHITE } else { WHITE.with_opacity(0.55) };
        let style = TextStyle::new(points, color).lines(6);
        let style = if follows { style.bold() } else { style };
        let shown = if line.trim().is_empty() && follows { "♪" } else { line };
        let rect = Rect::new(0.0, *top, wide, *high);
        let node = scene.push(word_name(at), rect, Some(scroller), Paint::Text { text: shown.to_owned(), style });
        if follows {
            node.focus = Some(Focus { order: 100 + at as u32, group: None });
            node.action = Some(Action::App(word_name(at)));
            node.access = Some(Access::new(Role::Button, shown).selected(sung));
        } else if !line.trim().is_empty() {
            // Reached by a remote's arrows too, which is how a long text is scrolled there.
            node.focus = following.read.then(|| Focus { order: 100 + at as u32, group: None });
            node.access = Some(Access::new(Role::Text, *line));
        }
    }
}

/// The line that is sung now, large, with each word lit as it comes, and the two after it.
fn karaoke(scene: &mut Scene, theme: &Theme, text: &mut dyn TextMeasure, size: f32, room: Rect, now: &Following<'_>) {
    let lyrics = now.lyrics;
    let at = lyrics.line(now.ms);
    let points = (room.w / 18.0).clamp(size * 1.5, size * 3.0).min(room.h / 7.0);
    let style = TextStyle::new(points, WHITE).bold();
    let line_h = points * 1.35;
    let mut y = room.y + room.h * 0.22;
    if let Some(count) = lyrics.count_in(now.ms) {
        let style = TextStyle::new(points * 1.2, theme.accent).bold().centered();
        let rect = Rect::new(room.x, room.y, room.w, points * 1.7);
        scene.push("hear/count", rect, None, Paint::Text { text: count.to_string(), style }).access =
            Some(Access::new(Role::Timer, count.to_string()));
    }
    if let Some(at) = at {
        let words = lyrics.words(at);
        // Rows of words, each in the middle.
        let mut rows: Vec<(f32, Vec<(usize, f32)>)> = vec![(0.0, Vec::new())];
        let space = points * 0.28;
        for (place, word) in words.iter().enumerate() {
            let wide = text.measure(word.text.trim(), &style, room.w).width + 1.0;
            if rows.last().is_some_and(|(used, row)| !row.is_empty() && used + space + wide > room.w) {
                rows.push((0.0, Vec::new()));
            }
            if let Some((used, row)) = rows.last_mut() {
                *used += wide + if row.is_empty() { 0.0 } else { space };
                row.push((place, wide));
            }
        }
        for (used, row) in rows {
            let mut x = room.x + (room.w - used) / 2.0;
            for (place, wide) in row {
                let color = blend(WHITE, theme.accent, words[place].fill(now.ms));
                let style = TextStyle { color, ..style };
                let paint = Paint::Text { text: words[place].text.trim().to_owned(), style };
                scene.push(&format!("hear/sung/{place}"), Rect::new(x, y, wide, line_h), None, paint);
                x += wide + space;
            }
            y += line_h;
        }
        if let Some(line) = lyrics.lines.get(at) {
            let all = Rect::new(room.x, room.y + room.h * 0.22, room.w, line_h);
            scene.push("hear/sung", all, None, Paint::None).access = Some(Access::new(Role::Text, line.text.as_str()));
        }
    }
    y += points * 0.5;
    let first = at.map_or(0, |at| at + 1);
    for (place, line) in lyrics.lines.iter().enumerate().skip(first).take(2) {
        if y + line_h * 0.8 > room.bottom() {
            break;
        }
        let style = TextStyle::new(points * 0.75, WHITE.with_opacity(0.6)).bold().centered().lines(2);
        let high = text.measure(&line.text, &style, room.w).height.max(points * 0.9);
        let rect = Rect::new(room.x, y, room.w, high);
        scene.push(&format!("hear/then/{place}"), rect, None, Paint::Text { text: line.text.clone(), style });
        y += high + points * 0.35;
    }
}

/// Down the right on a wide window, and over the whole of a narrow one.
fn panel(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, panel: &Panel<'_>) {
    let (width, height) = viewport.size;
    let inset = super::safe(viewport).insets;
    // What is under it can't be reached while it is open.
    for node in &mut scene.nodes {
        (node.focus, node.action) = (None, None);
    }
    let dim = Paint::Box { fill: Fill::Solid(black(130)), radius: 0.0, border: None };
    let node = scene.push("hear/outside", Rect::new(0.0, 0.0, width, height), None, dim);
    node.action = Some(Action::App(PANEL_CLOSE));
    node.access = Some(Access::new(Role::Button, "Close"));
    let wide = (size * 28.0).min(width - inset.left - inset.right - size);
    let (tall, gap) = (size * 2.5, size * 0.4);
    let area_w = wide - size * 2.0;
    let heights: Vec<f32> = panel
        .items
        .iter()
        .take(MOST)
        .map(|item| match item.kind {
            Kind::Heading => size * 2.2,
            // As many lines as it would take, by the width of an ordinary letter.
            Kind::Words => {
                let letters = (area_w / (size * 0.9 * 0.5)).max(1.0);
                let lines: f32 =
                    item.label.lines().map(|line| (line.chars().count() as f32 / letters).ceil().max(1.0)).sum();
                size * (lines * 1.3 + 0.5)
            }
            Kind::Picture => area_w.min(size * 16.0),
            Kind::Level(_) => size * 4.4,
            Kind::Field => size * 4.0,
            Kind::Entry { .. } => size * 5.6,
            _ if item.detail.as_ref().is_some_and(|detail| detail.chars().count() > 16) => size * 3.8,
            _ => size * 2.7,
        })
        .collect();
    let content: f32 = heights.iter().map(|high| high + gap).sum();
    // As tall as what is in it, and no taller than the window.
    let high = (content + tall + size * 2.3).min(height - inset.top - inset.bottom - size);
    let card = Rect::new(width - inset.right - size * 0.5 - wide, inset.top + size * 0.5, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push(PANEL, card, None, paint);
    // Pressing the card itself does nothing, so that only what is outside it closes it.
    node.action = Some(Action::App(SHEET));
    node.access = Some(Access::new(Role::Group, panel.title));
    let inner = Rect::new(card.x + size, card.y + size * 0.8, card.w - size * 2.0, card.h - size * 1.6);
    let words = if panel.inner { "Back" } else { "Close" };
    let close = words_wide(words) * size;
    let style = TextStyle::new(size * 1.25, theme.text).bold();
    let heading = Rect::new(inner.x, inner.y + (tall - size * 1.7) / 2.0, inner.w - close - size, size * 1.7);
    let node = scene.push("hear/panel/title", heading, None, Paint::Text { text: panel.title.to_owned(), style });
    let mut access = Access::new(Role::Heading, panel.title);
    access.level = 2;
    node.access = Some(access);
    let button = Pill {
        off: false,
        key: PANEL_CLOSE,
        words,
        spoken: words,
        rect: Rect::new(inner.right() - close, inner.y, close, tall),
        action: Action::App(PANEL_CLOSE),
        fill: theme.background,
        color: theme.text,
        focus: Some(Focus { order: 1000, group: Some("hear/panel/top".into()) }),
    };
    pill(scene, size, button);

    let area = Rect::new(inner.x, inner.y + tall + size * 0.7, inner.w, inner.h - tall - size * 0.7);
    let mut top = 0.0;
    let tops: Vec<f32> = heights
        .iter()
        .map(|high| {
            let at = top;
            top += high + gap;
            at
        })
        .collect();
    let pressed = |item: &&Item| !matches!(item.kind, Kind::Heading | Kind::Words | Kind::Picture);
    // A place past the end is no place: the list can be shorter than the one it was counted in.
    let chosen = panel.first.filter(|at| *at < panel.items.len()).or_else(|| {
        panel.items.iter().position(|item| matches!(item.kind, Kind::Choice(true) | Kind::Entry { now: true, .. }))
    });
    let start = chosen.or_else(|| panel.items.iter().position(|item| pressed(&item)));
    let offset =
        panel.scrolled.unwrap_or_else(|| chosen.and_then(|at| tops.get(at)).map_or(0.0, |top| top - area.h / 3.0));
    // The panel's list comes first, so that where it is scrolled to is found again.
    let scroller = Some(list(scene, "hear/panel/list", area, content, offset, size));
    for (at, ((item, top), high)) in panel.items.iter().zip(&tops).zip(&heights).enumerate() {
        let rect = Rect::new(0.0, *top, area.w, *high);
        line(scene, theme, size, rect, scroller, at, item);
    }
    let first = start.map(|at| match panel.items[at].kind {
        Kind::Level(_) => less_name(at),
        _ => do_name(at),
    });
    scene.default_focus = Some(NodeId::of(first.unwrap_or(PANEL_CLOSE)));
}

fn line(scene: &mut Scene, theme: &Theme, size: f32, rect: Rect, scroller: Option<usize>, at: usize, item: &Item) {
    let name = do_name(at);
    let order = 1010 + at as u32 * 5;
    let words = |scene: &mut Scene, part: &str, rect: Rect, text: &str, style: TextStyle| {
        scene.push(&format!("{name}/{part}"), rect, scroller, Paint::Text { text: text.to_owned(), style });
    };
    let small = |scene: &mut Scene, key: &'static str, shown: &str, spoken: String, rect: Rect, off: bool, place: u32| {
        let color = if off { theme.text.with_opacity(0.4) } else { theme.text };
        let paint =
            Paint::Box { fill: Fill::Solid(theme.background), radius: rect.h / 2.0, border: Some((1.0, theme.border)) };
        let node = scene.push(key, rect, scroller, paint);
        node.focus = Some(Focus { order: order + place, group: Some(name.to_owned()) });
        node.action = (!off).then_some(Action::App(key));
        node.access = Some(Access::new(Role::Button, spoken).disabled(off));
        let style = TextStyle::new(size, color).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.3) / 2.0, rect.w, size * 1.3);
        scene.push(&format!("{key}/words"), inside, scroller, Paint::Text { text: shown.to_owned(), style });
    };
    match item.kind {
        Kind::Heading => {
            let style = TextStyle::new(size, theme.text_secondary).bold();
            let inside = Rect::new(0.0, rect.y + size * 0.6, rect.w, size * 1.4);
            words(scene, "words", inside, &item.label, style);
            let mut access = Access::new(Role::Heading, item.label.as_str());
            access.level = 3;
            scene.push(name, rect, scroller, Paint::None).access = Some(access);
        }
        Kind::Picture => {
            let side = rect.h.min(rect.w);
            let at = Rect::new(rect.x + (rect.w - side) / 2.0, rect.y, side, side);
            let paint =
                Paint::Image { url: item.label.clone(), fill: true, radius: size * 0.6, placeholder: theme.card };
            scene.push(name, at, scroller, paint).access = Some(Access::new(Role::Image, "The artist"));
        }
        Kind::Words => {
            let style = TextStyle::new(size * 0.9, theme.text_secondary).lines(200);
            words(scene, "words", Rect::new(0.0, rect.y + size * 0.2, rect.w, rect.h), &item.label, style);
            scene.push(name, rect, scroller, Paint::None).access = Some(Access::new(Role::Text, item.label.as_str()));
        }
        Kind::Field => {
            let label = Rect::new(0.0, rect.y, rect.w, size * 1.2);
            words(scene, "label", label, &item.label, TextStyle::new(size * 0.85, theme.text_secondary));
            let shown = item.detail.clone().unwrap_or_default();
            let field = Typed {
                key: name,
                label: &item.label,
                shown: &shown,
                spoken: shown.clone(),
                rect: Rect::new(0.0, rect.y + size * 1.3, rect.w, size * 2.6),
                focus: Focus { order, group: None },
                scroller,
            };
            typed(scene, theme, size, field);
        }
        Kind::Level(part) => {
            let value = item.detail.clone().unwrap_or_default();
            words(scene, "words", Rect::new(0.0, rect.y, rect.w * 0.6, size * 1.4), &item.label, TextStyle::new(
                size, theme.text,
            ));
            let style = TextStyle { align: Align::Right, ..TextStyle::new(size * 0.9, theme.text_secondary) };
            words(scene, "value", Rect::new(rect.w * 0.6, rect.y, rect.w * 0.4, size * 1.3), &value, style);
            let button = size * 2.6;
            let y = rect.y + size * 1.6;
            let track = Rect::new(button + size, y + button / 2.0 - 3.0, rect.w - (button + size) * 2.0, 6.0);
            let bar = |color| Paint::Box { fill: Fill::Solid(color), radius: 3.0, border: None };
            let node = scene.push(name, track, scroller, bar(theme.border));
            node.access = Some(
                Access::new(Role::Progress, item.label.as_str())
                    .value(value.clone())
                    .range(Range { now: f64::from(part), min: 0.0, max: 1.0, step: None }),
            );
            let done = Rect { w: track.w * part.clamp(0.0, 1.0), ..track };
            if done.w > 1.0 {
                scene.push(&format!("{name}/done"), done, scroller, bar(theme.accent));
            }
            let less = Rect::new(0.0, y, button, button);
            let plus = Rect::new(rect.w - button, y, button, button);
            small(scene, less_name(at), "−", format!("{} down, now {value}", item.label), less, part <= 0.0, 0);
            small(scene, plus_name(at), "+", format!("{} up, now {value}", item.label), plus, part >= 1.0, 1);
        }
        Kind::Entry { now, up, down } => {
            let card = Rect { h: size * 2.8, ..rect };
            let (fill, color) = if now { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
            let node = scene.push(name, card, scroller, paint);
            node.focus = Some(Focus { order, group: None });
            node.action = Some(Action::App(name));
            let line = match &item.detail {
                Some(detail) => format!("{}, {detail}", item.label),
                None => item.label.clone(),
            };
            node.access = Some(Access::new(Role::Button, line.as_str()).selected(now));
            let inside = Rect::new(size * 0.8, card.y + size * 0.75, card.w - size * 1.6, size * 1.3);
            words(scene, "words", inside, &line, TextStyle::new(size, color).bold());
            let (y, wide, high) = (card.bottom() + size * 0.25, rect.w / 3.0, size * 2.2);
            let place = |at: f32| Rect::new(wide * at + size * 0.1, y, wide - size * 0.2, high);
            small(scene, less_name(at), "Up", format!("Move {} up", item.label), place(0.0), !up, 1);
            small(scene, plus_name(at), "Down", format!("Move {} down", item.label), place(1.0), !down, 2);
            small(scene, drop_name(at), "Remove", format!("Remove {}", item.label), place(2.0), false, 3);
        }
        Kind::Button | Kind::Switch(_) | Kind::Choice(_) | Kind::Off => {
            let on = matches!(item.kind, Kind::Switch(true) | Kind::Choice(true));
            let filled = item.kind == Kind::Choice(true);
            let (fill, color) = if filled { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
            let color = if item.kind == Kind::Off { theme.text_secondary } else { color };
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
            let node = scene.push(name, rect, scroller, paint);
            node.focus = Some(Focus { order, group: None });
            node.action = Some(Action::App(name));
            let mut access = match item.kind {
                Kind::Switch(_) => Access::new(Role::Switch, item.label.as_str()).checked(on),
                Kind::Choice(_) => Access::new(Role::Radio, item.label.as_str()).checked(on),
                Kind::Off => Access::new(Role::Radio, item.label.as_str()).checked(false).disabled(true),
                _ => Access::new(Role::Button, item.label.as_str()),
            };
            if let Some(detail) = &item.detail {
                access = access.value(detail.as_str());
            }
            node.access = Some(access);
            let second = rect.h > size * 3.0;
            let value = match item.kind {
                Kind::Switch(on) => Some(if on { "On" } else { "Off" }.to_owned()),
                _ => item.detail.clone().filter(|_| !second),
            };
            let detail_w = value.as_ref().map_or(0.0, |value| (words_wide(value) * size).min(rect.w * 0.5));
            let y = if second { rect.y + size * 0.6 } else { rect.y + (rect.h - size * 1.3) / 2.0 };
            let label = Rect::new(size * 0.8, y, rect.w - size * 1.6 - detail_w, size * 1.4);
            words(scene, "words", label, &item.label, TextStyle::new(size, color));
            if let Some(value) = value {
                let style = TextStyle { align: Align::Right, ..TextStyle::new(size * 0.9, color) };
                let place = Rect::new(rect.w - size * 0.8 - detail_w, y, detail_w, size * 1.3);
                words(scene, "value", place, &value, style);
            }
            if let (true, Some(detail)) = (second, &item.detail) {
                let place = Rect::new(size * 0.8, y + size * 1.5, rect.w - size * 1.6, size * 1.2);
                words(scene, "detail", place, detail, TextStyle::new(size * 0.8, color.with_opacity(0.8)));
            }
        }
    }
}
