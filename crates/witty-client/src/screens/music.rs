//! The full player for what is only heard: the cover, the moving picture or the visualizer behind, the words that follow
//! the song, the buttons, and one panel at a time for everything there is to choose.

use std::cell::RefCell;

use witty_visualizer::core::look::Frame;

use super::*;
use crate::music::karaoke::MONO;
use crate::music::looks::{Backing, Layout};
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
pub const CHAPTERS: &str = "hear/chapters";
pub const CHAPTER_BACK: &str = "hear/chapter/back";
pub const CHAPTER_ON: &str = "hear/chapter/on";
pub const MORE: &str = "hear/more";
pub const MIX: &str = "hear/mix";
/// Karaoke goes to the line before the one that is sung, or to the next.
pub const LINE_BACK: &str = "hear/line/back";
pub const LINE_ON: &str = "hear/line/on";
/// The booklet, notes and scans there are to read beside the song.
pub const EXTRAS: &str = "hear/extras";
/// How the player looks: the cover, where things stand and what is behind them.
pub const LOOK: &str = "hear/look";
/// The visualizer behind it all, on or off.
pub const VISUAL: &str = "hear/visual";
/// The words come sooner, on time or later.
pub const SOONER: &str = "hear/words-sooner";
pub const ON_TIME: &str = "hear/words-on-time";
pub const LATER: &str = "hear/words-later";
/// What karaoke does with the singer.
pub const SINGER_OFF: &str = "hear/singer/off";
pub const SINGER_GUIDE: &str = "hear/singer/guide";
pub const SINGER_ON: &str = "hear/singer/on";
/// The whole text to read, instead of following the song.
pub const READ: &str = "hear/read";
/// Brings back the controls that karaoke put away.
pub const WAKE: &str = "hear/wake";
/// What a cover's reflection is asked for by, before the cover's own address.
pub const MIRROR: &str = "mirror:";
/// The same for a small soft copy of it, and for its colour alone.
pub const SOFT: &str = "soft:";
pub const GLOW: &str = "glow:";
/// How high the reflection is, and how far under the cover, in parts of the cover's side.
pub(crate) const REFLECTION: f32 = 0.16;
const REFLECTION_GAP: f32 = 0.02;
/// Puts the panel away, or goes back to the one it was opened from.
pub const PANEL_CLOSE: &str = "hear/panel/close";
/// What the button in the panel's head does, where it has one.
pub const PANEL_ACT: &str = "hear/panel/act";
const PANEL: &str = "hear/panel";
/// A line of the words, and a line of the panel with what moves it down and up, by a prefix and its place.
const WORDS: &str = "hear/words/";
const DO: &str = "hear/do/";
const LESS: &str = "hear/less/";
const PLUS: &str = "hear/plus/";
const REST: &str = "hear/rest/";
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

fn rest_name(at: usize) -> &'static str {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    names(REST, &NAMES, at)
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
    /// What else can be done with a line.
    Rest(usize),
}

pub fn pressed(name: &str) -> Option<Pressed> {
    let kinds: [(&str, fn(usize) -> Pressed); 5] = [
        (WORDS, Pressed::Words),
        (DO, Pressed::Line),
        (LESS, Pressed::Less),
        (PLUS, Pressed::Plus),
        (REST, Pressed::Rest),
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
    /// An entry of the queue, with its cover, its length and a button for the rest: whether it is the one that plays.
    Entry { now: bool },
    /// A small picture of a look to choose; as many stand beside each other as fit.
    Tile(bool),
    /// One of a few short choices or things to do, side by side. `None`: it does something.
    Part(Option<bool>),
}

/// What a tile is a picture of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tile {
    Art(ArtLook),
    Layout(Layout),
    Backing(Backing),
    /// Something that moves with the music.
    Moving,
}

pub struct Item {
    pub label: String,
    pub detail: Option<String>,
    pub kind: Kind,
    /// The address of its picture, how long it is, and what a tile shows.
    pub picture: Option<String>,
    pub long: Option<String>,
    pub tile: Option<Tile>,
}

impl Item {
    pub fn new(kind: Kind, label: impl Into<String>) -> Self {
        Self { label: label.into(), detail: None, kind, picture: None, long: None, tile: None }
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
    /// The words of a button in its head, and what a screen reader says of it.
    pub act: Option<(&'a str, &'a str)>,
    pub items: &'a [Item],
    pub scrolled: Option<f32>,
    /// The line that has the focus when it opens.
    pub first: Option<usize>,
}

/// What karaoke does with the singer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Singer {
    Off,
    Guide,
    On,
}

pub struct Listening<'a> {
    pub title: &'a str,
    pub line: Option<&'a str>,
    pub cover: Option<&'a str>,
    /// The look this device shows the cover in.
    pub art: ArtLook,
    pub layout: Layout,
    pub backing: Backing,
    /// The cover stands over its own reflection.
    pub reflection: bool,
    /// How loud, from 0 to 1, where that is the app's to say.
    pub volume: Option<f32>,
    /// Karaoke is up, which has buttons of its own, and what it does with the singer.
    pub singer: Option<Singer>,
    /// How much sooner or later timed words come, in words.
    pub offset: Option<String>,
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
const PREVIOUS_SHAPE: &str = "M6 6h2v12H6zM9.5 12l8.5 6V6z";
const NEXT_SHAPE: &str = "M6 18l8.5-6L6 6zM16 6v12h2V6z";
const SHUFFLE_SHAPE: &str = "M3 6h4l8 10h2v-3l5 4l-5 4v-3h-3L6 8H3zM3 16h3l2.5-3l1.5 2l-3 3H3zM12.5 9L15 6h2V3l5 4l-5 4V8h-1l-2 3z";
const REPEAT_SHAPE: &str = "M6 6h11V3l5 4l-5 4V8H8v4H6zM18 18H7v3l-5-4l5-4v3h9v-4h2z";
const REPEAT_ONE_SHAPE: &str = "M6 6h11V3l5 4l-5 4V8H8v4H6zM18 18H7v3l-5-4l5-4v3h9v-4h2zM11 9.5h2.5v5H12V11h-1z";
const QUEUE_SHAPE: &str = "M3 5h14v2H3zM3 10h14v2H3zM3 15h9v2H3zM15 14l7 4l-7 4z";
const BOOK_SHAPE: &str = "M3 5h7l2 2l2-2h7v14h-7l-2 2l-2-2H3zM5 7v10h6V8.5L9.5 7zM13 8.5V17h6V7h-4.5z";
const LYRICS_SHAPE: &str = "M3 5h10v2H3zM3 10h10v2H3zM3 15h8v2H3zM17 5h5v3h-3v9a3 3 0 1 1-2-2.8z";
const VOLUME_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 8.5l1.4-1.4a7 7 0 0 1 0 9.8L15 15.5a5 5 0 0 0 0-7z";
const QUIETER_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 11h7v2h-7z";
const LOUDER_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 11h2.5V8.5h2V11H22v2h-2.5v2.5h-2V13H15z";
const MUTE_SHAPE: &str = "M3 9h4l5-5v16l-5-5H3zM15 9.4L16.4 8l2.6 2.6L21.6 8L23 9.4L20.4 12l2.6 2.6l-1.4 1.4l-2.6-2.6l-2.6 2.6l-1.4-1.4l2.6-2.6z";
const LIKE_SHAPE: &str = "M12.1 18.55l-.1.1-.11-.1C7.14 14.24 4 11.39 4 8.5 4 6.5 5.5 5 7.5 5c1.54 0 3.04.99 3.57 2.36h1.87C13.46 5.99 14.96 5 16.5 5c2 0 3.5 1.5 3.5 3.5 0 2.89-3.14 5.74-7.9 10.05zM16.5 3c-1.74 0-3.41.81-4.5 2.09C10.91 3.81 9.24 3 7.5 3 4.42 3 2 5.42 2 8.5c0 3.78 3.4 6.86 8.55 11.54L12 21.35l1.45-1.32C18.6 15.36 22 12.28 22 8.5 22 5.42 19.58 3 16.5 3z";
const PALETTE_SHAPE: &str = "M12 3a9 9 0 0 0 0 18c.8 0 1.5-.7 1.5-1.5 0-.4-.2-.7-.4-1-.2-.3-.4-.6-.4-1 0-.8.7-1.5 1.5-1.5H16a5 5 0 0 0 5-5c0-4.4-4-8-9-8zM6.5 12a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zM9.5 8a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zM14.5 8a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zM17.5 12a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3z";
const BARS_SHAPE: &str = "M4 13h2.5v7H4zM8.5 9H11v11H8.5zM13 4h2.5v16H13zM17.5 11H20v9h-2.5z";
const CLOSE_SHAPE: &str = "M19 6.4L17.6 5 12 10.6 6.4 5 5 6.4l5.6 5.6L5 17.6 6.4 19l5.6-5.6 5.6 5.6 1.4-1.4-5.6-5.6z";
const NOTE_SHAPE: &str = "M12 3v10.6A4 4 0 1 0 14 17V7h4V3z";
const HEART_SHAPE: &str = "M12 21l-8-8a5 5 0 0 1 8-7a5 5 0 0 1 8 7z";
const AGAIN_SHAPE: &str = "M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z";
const MIC_SHAPE: &str = "M9 3h6v10H9zM5 10h2a5 5 0 0 0 10 0h2a7 7 0 0 1-6 7v4h-2v-4a7 7 0 0 1-6-7z";
const CHAPTERS_SHAPE: &str = "M3 5h3v3H3zM8 5h13v3H8zM3 11h3v3H3zM8 11h13v3H8zM3 17h3v3H3zM8 17h13v3H8z";
const MOON_SHAPE: &str = "M12 3a9 9 0 1 0 9 9a7 7 0 0 1-9-9z";
const GAUGE_SHAPE: &str =
    "M12 5a10 10 0 0 1 10 10v3h-3v-3a7 7 0 0 0-14 0v3H2v-3A10 10 0 0 1 12 5zM11 16l5-7l-2 8a2 2 0 0 1-3-1z";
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
    // A television's 5% is all the margin there is.
    let (inset, edge) = if viewport.tv { (super::safe(viewport).insets, 0.0) } else { (inset, size) };
    let across = width - inset.left - inset.right - edge * 2.0;
    let one_row = across > size * 38.0;
    // Music on a narrow window: the cover, the names, Play, Next and the rest, in one row.
    let short = !one_row && bar.extras.is_some();
    let high = size * if short { 5.2 } else { 8.2 };
    let rect = Rect::new(
        inset.left + edge,
        height - inset.bottom.max(lift) - high - size * 0.6,
        across,
        high,
    );
    let extras = bar.extras.as_ref().filter(|_| rect.w > size * 62.0);
    let pad = size * 0.8;
    let (tall, big, gap) = (size * 2.6, size * 3.2, size * 0.4);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let drawn_from = scene.nodes.len();
    scene.push("bar", rect, None, paint).access = Some(Access::new(Role::Region, "Now playing"));
    if let Some(done) = bar.done {
        // Under the buttons where there is room, else along the top.
        let track = match extras {
            Some(_) => {
                let wide = (rect.w * 0.36).min(size * 40.0);
                Rect::new(rect.x + (rect.w - wide) / 2.0, rect.bottom() - size * 1.6, wide, 4.0)
            }
            None => Rect::new(rect.x + size, rect.y, (rect.w - size * 2.0).max(0.0), 3.0),
        };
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

    let mut right: Vec<(&'static str, &str, &str)> = Vec::new();
    if let Some(extras) = extras {
        if extras.lyrics {
            right.push((BAR_LYRICS, LYRICS_SHAPE, "Lyrics"));
        }
        right.push((BAR_QUEUE, QUEUE_SHAPE, "Queue"));
    }
    // A television's loudness is on its own remote.
    if bar.volume && one_row && !viewport.tv {
        right.push((BAR_QUIETER, QUIETER_SHAPE, "Volume down"));
        right.push((BAR_LOUDER, LOUDER_SHAPE, "Volume up"));
    }
    if bar.extras.is_some() {
        right.push((BAR_MORE, MORE_SHAPE, "More"));
    }
    if !short {
        right.push((BAR_COLLAPSE, COLLAPSE_SHAPE, "Collapse the player"));
        right.push((BAR_STOP, STOP_SHAPE, "Stop"));
    }
    let right_w = right.len() as f32 * (tall + gap) - gap;
    let right_x = rect.right() - pad - right_w;
    let song = extras.is_some_and(|extras| extras.song);
    let around = match steps {
        Some(_) if short => 1.0,
        Some(_) => 2.0,
        None => 0.0,
    } + if song { 2.0 } else { 0.0 };
    let moving_w = big + (tall + gap) * around;
    let middle = if short { f32::MAX } else { rect.x + (rect.w - moving_w) / 2.0 };
    let moving_x = middle.min(right_x - moving_w - gap).max(rect.x + pad);
    // The middle of the row the buttons stand in.
    let centre = rect.y + rect.h / 2.0;
    let level = if one_row || short { centre } else { rect.bottom() - pad - big / 2.0 };

    let side = if one_row { size * 5.4 } else if short { size * 3.8 } else { size * 3.2 };
    let picture = Rect::new(rect.x + pad, if one_row || short { centre - side / 2.0 } else { rect.y + pad }, side, side);
    let text_x = picture.right() + pad;
    let like = extras.is_some_and(|extras| extras.song && extras.liked.is_some());
    let text_end = if one_row || short { moving_x - pad } else { rect.right() - pad };
    let text_end = text_end - if like { tall + gap } else { 0.0 };
    let text_w = (text_end - text_x).max(0.0);
    // The cover and the names open the player.
    let what = Rect::new(rect.x + pad * 0.5, picture.y - pad * 0.25, text_end - rect.x - pad * 0.5, side + pad * 0.5);
    let ground = Paint::Box { fill: Fill::Solid(black(0)), radius: size * 0.6, border: None };
    let node = scene.push(BAR_OPEN, what, None, ground);
    node.focus = Some(Focus { order: 100_000, group: Some("bar".to_owned()) });
    node.action = Some(Action::App(BAR_OPEN));
    node.access = Some(Access::new(Role::Button, format!("Open Now playing: {}", bar.title)));
    let paint = match bar.picture {
        Some(url) => {
            Paint::Image { url: url.to_owned(), fill: true, radius: size * 0.5, placeholder: theme.border }
        }
        None => Paint::Box { fill: Fill::Solid(theme.border), radius: size * 0.5, border: None },
    };
    scene.push("bar/picture", picture, None, paint);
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
        // How far it is and how long it all is, at the ends of the line.
        let (now, all) = extras.time.split_once(" / ").unwrap_or((&extras.time, ""));
        let wide = (rect.w * 0.36).min(size * 40.0);
        let x = rect.x + (rect.w - wide) / 2.0;
        let y = rect.bottom() - size * 2.05;
        let end = size * 4.0;
        for (key, words, x, align) in [
            ("bar/time", now, x - end - gap, Align::Right),
            ("bar/length", all, x + wide + gap, Align::Left),
        ] {
            let style = TextStyle { align, ..TextStyle::new(size * 0.8, theme.text_secondary) };
            scene.push(key, Rect::new(x, y, end, size * 1.1), None, Paint::Text { text: words.to_owned(), style });
        }
    }

    let liked = extras.is_some_and(|extras| extras.liked == Some(true));
    let mut ids = vec![NodeId::of(BAR_OPEN)];
    // Over the line, where it is under the buttons.
    let beside = level;
    let level = if extras.is_some() { rect.y + size * 0.9 + big / 2.0 } else { level };
    let mut put = |scene: &mut Scene, key: &'static str, shape: &str, spoken: &str, x: f32, main: bool, off: bool| {
        let high = if main { big } else { tall };
        let moves = main || [BAR_SHUFFLE, BAR_PREVIOUS, BAR_NEXT, BAR_REPEAT].contains(&key);
        let on = main
            || (key == BAR_LIKE && liked)
            || extras.is_some_and(|extras| {
                (key == BAR_SHUFFLE && extras.shuffle) || (key == BAR_REPEAT && extras.repeat != "off")
            });
        let (fill, color) = match (main, on) {
            (true, _) => (theme.accent, theme.on_accent),
            (_, true) => (theme.card, blend(theme.accent, theme.text, 0.3)),
            _ => (theme.card, theme.text),
        };
        let button = Pill {
            off,
            key,
            words: "",
            spoken,
            rect: Rect::new(x, if moves { level } else { beside } - high / 2.0, high, high),
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: 100_000 + ids.len() as u32, group: Some("bar".to_owned()) }),
        };
        round(scene, button, shape);
        ids.push(NodeId::of(key));
    };
    if like {
        let (shape, spoken) =
            if liked { (HEART_SHAPE, "Remove from liked songs") } else { (LIKE_SHAPE, "Add to liked songs") };
        // Right after the names, however long they are.
        let names = about_wide(bar.title, size * 1.08).max(about_wide(bar.subtitle.unwrap_or_default(), size * 0.9));
        put(scene, BAR_LIKE, shape, spoken, text_x + names.min(text_w) + gap, false, false);
    }
    let moving_from = scene.nodes.len();
    let mut x = moving_x;
    if let Some(extras) = extras.filter(|_| song) {
        let spoken = if extras.shuffle { "Shuffle is on" } else { "Shuffle is off" };
        put(scene, BAR_SHUFFLE, SHUFFLE_SHAPE, spoken, x, false, false);
        x += tall + gap;
    }
    if steps.is_some() && !short {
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
    if let Some(extras) = extras.filter(|_| song) {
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
        (Behind::Cover, cover) => {
            // Dark in every theme: the words over it are white.
            let ground = Rgba([12, 13, 18, 255]);
            let paint = Paint::Box { fill: Fill::Solid(ground), radius: 0.0, border: None };
            scene.push("ground", everything, None, paint);
            let url = match now.backing {
                _ if big_cover(now) => cover.map(str::to_owned),
                Backing::Glow => cover.map(|url| format!("{GLOW}{url}")),
                Backing::Blur => cover.map(|url| format!("{SOFT}{url}")),
                Backing::Cover => cover.map(str::to_owned),
                Backing::Plain => None,
            };
            if let Some(url) = url {
                let paint = Paint::Image { url, fill: true, radius: 0.0, placeholder: ground };
                scene.push("behind", everything, None, paint);
            }
        }
    }
    // Dark enough over any picture for the words to be read.
    let fill = match (&now.behind, &now.middle) {
        (Behind::Cover, _) if big_cover(now) => Fill::Vertical(black(70), black(225)),
        (Behind::Cover, _) => match now.backing {
            Backing::Blur => Fill::Vertical(black(150), black(185)),
            Backing::Cover => Fill::Solid(black(205)),
            Backing::Glow => Fill::Solid(black(110)),
            Backing::Plain => Fill::Solid(black(0)),
        },
        (_, Middle::Cover) => Fill::Vertical(black(70), black(190)),
        _ => Fill::Solid(black(150)),
    };
    scene.push("shade", everything, None, Paint::Box { fill, radius: 0.0, border: None });

    let inset = viewport.insets;
    // A television cuts off the edge of its picture: nothing to press stands there.
    let safe = super::safe(viewport).insets;
    let free = if viewport.tv {
        Rect::new(safe.left, safe.top, width - safe.left - safe.right, height - safe.top - safe.bottom)
    } else {
        let side = size * 1.2;
        Rect::new(
            inset.left + side,
            inset.top + size * 0.6,
            width - inset.left - inset.right - side * 2.0,
            height - inset.top - inset.bottom - size * 1.6,
        )
    };
    let beside = beside(viewport, size, now);
    let tap = tap(viewport.tv, size);
    let stand = Stand { size, tv: viewport.tv, finer: !viewport.comfort.reduce_transparency };
    // Where the title begins at the foot, and the room over it.
    let (foot, room) = if now.bare {
        words_in(&mut scene, theme, text, size, free, now);
        (free.bottom(), free)
    } else if let Some(singer) = now.singer {
        singing(&mut scene, theme, text, size, tap, free, now, singer)
    } else {
        top(&mut scene, theme, size, tap, free, now);
        let over = tap + size * 0.4;
        let taken = if beside { panel_wide(viewport, size) + size } else { 0.0 };
        let body = Rect::new(free.x, free.y + over, free.w - taken, (free.h - over).max(0.0));
        // A phone on its side has no height for the words over the controls: they stand beside each other.
        let low = low(body, size);
        match &now.middle {
            Middle::Cover => stand.by_layout(&mut scene, theme, text, body, now),
            _ if low || (body.w >= size * 50.0 && body.h >= size * 26.0) => {
                let half = body.w * 0.48;
                let left = Rect { w: half - size, ..body };
                let right = Rect::new(body.x + half + size * 2.0, body.y, body.w - half - size * 2.0, body.h);
                let placed = if low {
                    let y = controls(&mut scene, theme, text, &stand, left, now, Some(1.5));
                    (y, Rect { h: (y - left.y).max(0.0), ..left })
                } else {
                    stand.column(&mut scene, theme, text, left, now, 2.4)
                };
                reading(&mut scene, theme, text, size, tap, right, now, false);
                placed
            }
            _ => {
                let foot = controls(&mut scene, theme, text, &stand, body, now, None);
                let room = Rect { h: (foot - size * 0.4 - body.y).max(0.0), ..body };
                reading(&mut scene, theme, text, size, tap, room, now, true);
                (foot, room)
            }
        }
    };
    if let Some(note) = now.note.filter(|_| !now.bare) {
        let rect = Rect::new(room.x, foot - size * 2.2, room.w, size * 2.0);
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
        let under = if beside { free.y + tap + size * 0.4 } else { 0.0 };
        panel(&mut scene, viewport, theme, if viewport.tv { size * 1.17 } else { size }, shown, beside.then_some(under));
    }
    scene
}

/// Wide and without height, as a phone on its side is.
fn low(body: Rect, size: f32) -> bool {
    body.h < size * 26.0 && body.w >= size * 36.0
}

/// Whether the cover fills everything behind the player.
fn big_cover(now: &Listening<'_>) -> bool {
    now.layout == Layout::Big && matches!((&now.behind, &now.middle), (Behind::Cover, Middle::Cover))
}

/// What a finger needs, or a remote across a room.
fn tap(tv: bool, size: f32) -> f32 {
    if tv { (size * 2.6).max(66.0) } else { (size * 2.6).max(48.0) }
}

fn panel_wide(viewport: &Viewport, size: f32) -> f32 {
    (size * 28.0).min(viewport.size.0 - viewport.insets.left - viewport.insets.right - size)
}

/// Whether the panel stands beside the player, which goes on being used, instead of over it.
fn beside(viewport: &Viewport, size: f32, now: &Listening<'_>) -> bool {
    now.panel.is_some() && now.singer.is_none() && !now.bare && !viewport.tv && viewport.size.0 >= size * 62.0
}

/// The accent, light enough to be read on the dark behind the player.
fn lit(theme: &Theme) -> Rgba {
    blend(theme.accent, WHITE, 0.45)
}

/// A drawn button without a ground. What is on has the accent and a dot under it.
struct Bare<'a> {
    key: &'static str,
    shape: &'a str,
    spoken: &'a str,
    /// `None`: not a thing that is on or off.
    on: Option<bool>,
    off: bool,
    focus: Focus,
}

fn bare(scene: &mut Scene, theme: &Theme, rect: Rect, button: Bare<'_>) {
    let Bare { key, shape, spoken, on, off, focus } = button;
    let lit = if on == Some(true) { lit(theme) } else { WHITE };
    let color = if off { lit.with_opacity(0.45) } else { lit };
    let pill = Pill { off, key, words: "", spoken, rect, action: Action::App(key), fill: black(0), color, focus: Some(focus) };
    round(scene, pill, shape);
    let side = rect.h * 0.42;
    if let Some(icon) = scene.nodes.last_mut() {
        let middle = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        icon.rect = Rect::new(middle.0 - side / 2.0, middle.1 - side / 2.0, side, side);
    }
    let Some(on) = on else { return };
    if on {
        let dot = rect.h * 0.1;
        let at = Rect::new(rect.x + (rect.w - dot) / 2.0, rect.bottom() - dot * 1.6, dot, dot);
        let paint = Paint::Box { fill: Fill::Solid(color), radius: dot / 2.0, border: None };
        scene.push(&format!("{key}/on"), at, None, paint);
    }
    if let Some(node) = scene.nodes.iter_mut().rev().find(|node| node.id == NodeId::of(key)) {
        node.access = node.access.take().map(|access| access.selected(on));
    }
}

/// The buttons that stand in the top row beside closing, in this order: volume, queue, like, full screen and the rest.
const TOP: [&str; 5] = [crate::screens::HUSH, QUEUE, LIKE, FULL, MORE];

fn top(scene: &mut Scene, theme: &Theme, size: f32, tap: f32, free: Rect, now: &Listening<'_>) {
    let focus = |order| Focus { order, group: Some("hear/top".to_owned()) };
    let spoken = "Close the full player";
    let close = Bare { key: COLLAPSE, shape: COLLAPSE_SHAPE, spoken, on: None, off: false, focus: focus(1) };
    bare(scene, theme, Rect::new(free.x, free.y, tap, tap), close);
    let mut x = free.right();
    for (at, name) in (0..).zip(TOP.into_iter().rev()) {
        let chip = now.chips.iter().find(|chip| chip.name == name);
        let button = if name == FULL {
            let Some(full) = now.full else { continue };
            let (shape, spoken) =
                if full { (WINDOW_SHAPE, "Leave the full screen") } else { (FULL_SHAPE, "Full screen") };
            Bare { key: FULL, shape, spoken, on: None, off: false, focus: focus(9 - at) }
        } else {
            let Some(chip) = chip else { continue };
            let on = chip.on == Some(true);
            let shape = match name {
                LIKE if on => HEART_SHAPE,
                LIKE => LIKE_SHAPE,
                crate::screens::HUSH if !on => VOLUME_SHAPE,
                _ => chip_shape(name).unwrap_or(MORE_SHAPE),
            };
            let spoken = chip.spoken.as_deref().unwrap_or(&chip.words);
            Bare { key: chip.name, shape, spoken, on: chip.on, off: false, focus: focus(9 - at) }
        };
        if name == crate::screens::HUSH
            && let Some(level) = now.volume
        {
            let long = size * 6.0;
            let track = Rect::new(x - long - size * 0.6, free.y + tap / 2.0 - 2.0, long, 4.0);
            let shown = if chip.is_some_and(|chip| chip.on == Some(true)) { 0.0 } else { level };
            player_bar::volume(scene, &pale(theme), size, track, shown, 5);
            x = track.x - size * 0.4;
        }
        x -= tap;
        bare(scene, theme, Rect::new(x, free.y, tap, tap), button);
    }
    let words = if now.loading { "Loading…" } else { now.chapter.unwrap_or("Now playing") };
    let style = TextStyle::new(size * 0.9, WHITE.with_opacity(0.85)).centered();
    // Between the two ends, where it says something that nothing else does; a screen reader hears it always.
    let middle = free.x + free.w / 2.0;
    let half = (x - size - middle).min(size * 16.0);
    let shown = (now.loading || now.spoken) && half >= size * 4.0;
    let half = if shown { half } else { 0.0 };
    let rect = Rect::new(middle - half, free.y + (tap - size * 1.3) / 2.0, half * 2.0, size * 1.3);
    scene.push("hear/heading", rect, None, Paint::Text { text: words.to_owned(), style }).access =
        Some(Access::new(Role::Status, words));
}

/// The theme with white for its accent, as the player's lines are.
fn pale(theme: &Theme) -> Theme {
    Theme { accent: WHITE, ..theme.clone() }
}

/// How large things are, for the parts of the player.
struct Stand {
    size: f32,
    tv: bool,
    /// Shadows and reflections are drawn.
    finer: bool,
}

impl Stand {
    /// The cover over the title and the buttons, where the layout that was chosen has them. Says where the title begins,
    /// and the room over it.
    fn by_layout(
        &self,
        scene: &mut Scene,
        theme: &Theme,
        text: &mut dyn TextMeasure,
        body: Rect,
        now: &Listening<'_>,
    ) -> (f32, Rect) {
        let size = self.size;
        let layout = if matches!(now.behind, Behind::Cover) { now.layout } else { Layout::Classic };
        match layout {
            _ if low(body, size) => self.side(scene, theme, text, body, now),
            Layout::Side if body.w >= size * 50.0 => self.side(scene, theme, text, body, now),
            Layout::Big => {
                let y = controls(scene, theme, text, self, body, now, Some(3.0));
                let room = Rect { h: (y - size - body.y).max(0.0), ..body };
                // The cover itself is behind everything.
                scene.push("hear/cover", room, None, Paint::None).access =
                    Some(Access::new(Role::Image, format!("Cover of {}", now.title)));
                (y, room)
            }
            Layout::Minimal => {
                let from = scene.nodes.len();
                let y = controls(scene, theme, text, self, body, now, Some(4.4));
                let side = (size * 12.0).min(y - size * 1.5 - body.y).max(0.0);
                let up = ((y - body.y - side - size * 1.5) / 2.0).max(0.0);
                raise(scene, from, up);
                let y = y - up;
                let room = Rect::new(body.x, y - size * 1.5 - side, body.w, side);
                self.art(scene, theme, room, now, side);
                (y, room)
            }
            _ => self.column(scene, theme, text, body, now, 2.4),
        }
    }

    /// The cover at the left, the title and the buttons at the right.
    fn side(
        &self,
        scene: &mut Scene,
        theme: &Theme,
        text: &mut dyn TextMeasure,
        body: Rect,
        now: &Listening<'_>,
    ) -> (f32, Rect) {
        let size = self.size;
        let half = body.w * if low(body, size) { 0.42 } else { 0.5 };
        let left = Rect { w: half - size, ..body };
        self.art(scene, theme, left, now, size * 44.0);
        let right = Rect::new(body.x + half + size, body.y, body.w - half - size, body.h);
        let from = scene.nodes.len();
        let y = controls(scene, theme, text, self, right, now, Some(3.0));
        let up = ((y - right.y) / 2.0).max(0.0);
        raise(scene, from, up);
        (y - up, Rect { h: (y - up - right.y).max(0.0), ..right })
    }

    /// The cover with the title and the buttons under it.
    fn column(
        &self,
        scene: &mut Scene,
        theme: &Theme,
        text: &mut dyn TextMeasure,
        area: Rect,
        now: &Listening<'_>,
        title: f32,
    ) -> (f32, Rect) {
        let size = self.size;
        let y = controls(scene, theme, text, self, area, now, Some(title));
        let room = Rect { h: (y - size * 0.8 - area.y).max(0.0), ..area };
        self.art(scene, theme, room, now, size * 44.0);
        (y, room)
    }

    fn art(&self, scene: &mut Scene, theme: &Theme, room: Rect, now: &Listening<'_>, most: f32) {
        cover(scene, theme, self.size, room, now, self.finer, most);
        if self.finer {
            shade_art(scene, self.size, now.art);
        }
    }
}

/// Moves what was drawn since `from` up.
fn raise(scene: &mut Scene, from: usize, up: f32) {
    for node in &mut scene.nodes[from..] {
        node.rect.y -= up;
    }
}

/// Karaoke's screen: whose song it is at the top, the words, and at the foot the singer, the lines and the rest.
#[expect(clippy::too_many_arguments, reason = "one screen's measures")]
fn singing(
    scene: &mut Scene,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    size: f32,
    tap: f32,
    free: Rect,
    now: &Listening<'_>,
    singer: Singer,
) -> (f32, Rect) {
    let top = |order| Focus { order, group: Some("hear/top".to_owned()) };
    let close = Bare { key: FACE_ART, shape: CLOSE_SHAPE, spoken: "Close karaoke", on: None, off: false, focus: top(3) };
    let mut x = free.right() - tap;
    bare(scene, theme, Rect::new(x, free.y, tap, tap), close);
    if let Some(full) = now.full {
        let (shape, spoken) = if full { (WINDOW_SHAPE, "Leave the full screen") } else { (FULL_SHAPE, "Full screen") };
        x -= tap;
        let button = Bare { key: FULL, shape, spoken, on: None, off: false, focus: top(2) };
        bare(scene, theme, Rect::new(x, free.y, tap, tap), button);
    }
    who(scene, size, Rect::new(free.x, free.y, (x - size - free.x).max(0.0), tap), now);

    // The foot: in one row where there is room, else the lines over the singer and the rest.
    let big = size * 4.6;
    let one = free.w >= size * 44.0;
    let under = free.bottom() - tap;
    let middle = if one { free.bottom() - big / 2.0 } else { under - size * 0.6 - big / 2.0 };
    let low = if one { middle - tap / 2.0 } else { under };
    let foot = |order| Focus { order, group: Some("hear/buttons".to_owned()) };
    let (play, word) = if now.paused { (PLAY_SHAPE, "Play") } else { (PAUSE_SHAPE, "Pause") };
    let centre = free.x + free.w / 2.0;
    let timed = matches!(&now.middle, Middle::Words(following) if following.lyrics.synced);
    let sides = if timed {
        [(LINE_BACK, "Previous line", false), (LINE_ON, "Next line", false)]
    } else {
        let steps = now.steps.unwrap_or_default();
        [(PREVIOUS, "Previous", now.steps.is_none()), (NEXT, "Next", !steps.next)]
    };
    let far = big / 2.0 + size * 0.8;
    let places = [centre - far - tap, centre + far];
    for (at, ((key, spoken, off), shape)) in sides.into_iter().zip([PREVIOUS_SHAPE, NEXT_SHAPE]).enumerate() {
        let button = Bare { key, shape, spoken, on: None, off, focus: foot(21 + 2 * at as u32) };
        bare(scene, theme, Rect::new(places[at], middle - tap / 2.0, tap, tap), button);
    }
    round(scene, main_button(Rect::new(centre - big / 2.0, middle - big / 2.0, big, big), word, foot(22)), play);

    let row = |order| Focus { order, group: Some(if one { "hear/buttons" } else { "hear/singer" }.to_owned()) };
    let style = TextStyle::new(size * 0.95, WHITE).bold();
    let label = text.measure("Voice", &style, free.w).width + size * 0.8;
    let line = Rect::new(free.x, low + (tap - size * 1.3) / 2.0, label, size * 1.3);
    scene.push("hear/singer", line, None, Paint::Text { text: "Voice".to_owned(), style }).access =
        Some(Access::new(Role::Text, "Voice"));
    let parts = [
        (SINGER_OFF, "Off", "Voice off: you sing", Singer::Off),
        (SINGER_GUIDE, "Guide", "Voice quiet, as a guide", Singer::Guide),
        (SINGER_ON, "On", "Voice on", Singer::On),
    ];
    let wide = size * 4.2;
    let track = Rect::new(free.x + label, low, wide * 3.0, tap);
    let ground = Paint::Box { fill: Fill::Solid(black(150)), radius: size * 0.7, border: Some((1.0, WHITE.with_opacity(0.2))) };
    scene.push("hear/singer/ground", track, None, ground);
    for (at, (key, words, spoken, which)) in parts.into_iter().enumerate() {
        let on = which == singer;
        let rect = Rect::new(track.x + wide * at as f32, low, wide, tap);
        let paint = Paint::Box { fill: Fill::Solid(if on { WHITE } else { black(0) }), radius: size * 0.7, border: None };
        let node = scene.push(key, rect, None, paint);
        node.focus = Some(row(24 + at as u32));
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Radio, spoken).checked(on));
        let style = TextStyle::new(size * 0.95, if on { black(255) } else { WHITE }).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (tap - size * 1.3) / 2.0, wide, size * 1.3);
        scene.push(&format!("{key}/words"), inside, None, Paint::Text { text: words.to_owned(), style });
    }
    let more = size * 5.0;
    pill(scene, size * 0.95, Pill {
        off: false,
        key: MIX,
        words: "More",
        spoken: "More: the levels, the key and the words",
        rect: Rect::new(free.right() - more, low, more, tap),
        action: Action::App(MIX),
        fill: black(150),
        color: WHITE,
        focus: Some(row(28)),
    });
    let y = middle - big / 2.0 - size * 0.6;
    let note = if now.note.is_some() { size * 2.2 } else { 0.0 };
    let from = free.y + tap + size;
    let room = Rect::new(free.x, from, free.w, (y - note - from).max(0.0));
    words_in(scene, theme, text, size, room, now);
    (y, room)
}

/// The title and whose it is, small and from the left.
fn who(scene: &mut Scene, size: f32, area: Rect, now: &Listening<'_>) {
    let line = now.line.filter(|words| !words.is_empty());
    let high = size * if line.is_some() { 3.1 } else { 1.8 };
    let y = area.y + (area.h - high) / 2.0;
    let style = TextStyle::new(size * 1.25, WHITE).bold();
    let paint = Paint::Text { text: now.title.to_owned(), style };
    let mut access = Access::new(Role::Heading, now.title);
    access.level = 1;
    scene.push("hear/title", Rect::new(area.x, y, area.w, size * 1.7), None, paint).access = Some(access);
    if let Some(words) = line {
        let style = TextStyle::new(size * 0.95, WHITE.with_opacity(0.85));
        let paint = Paint::Text { text: words.to_owned(), style };
        scene.push("hear/line", Rect::new(area.x, y + size * 1.8, area.w, size * 1.3), None, paint).access =
            Some(Access::new(Role::Text, words));
    }
}

/// The words, or why there are none.
fn words_in(scene: &mut Scene, theme: &Theme, text: &mut dyn TextMeasure, size: f32, room: Rect, now: &Listening<'_>) {
    match &now.middle {
        Middle::Cover => {}
        Middle::Note(words) => {
            let style = TextStyle::new(size * 1.1, WHITE).centered().lines(4);
            let rect = Rect::new(room.x, room.y + room.h * 0.35, room.w, size * 6.0);
            scene.push("hear/none", rect, None, Paint::Text { text: (*words).to_owned(), style }).access =
                Some(Access::new(Role::Status, *words));
        }
        Middle::Words(following) if following.karaoke && following.lyrics.synced => {
            karaoke(scene, theme, text, size, room, following);
        }
        Middle::Words(following) => lyrics(scene, text, size, room, following),
    }
}

/// The words to read along, with the button that puts them away and those that move them in time. A narrow window has
/// the cover small beside the title over them.
#[expect(clippy::too_many_arguments, reason = "one part's measures")]
fn reading(
    scene: &mut Scene,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    size: f32,
    tap: f32,
    area: Rect,
    now: &Listening<'_>,
    narrow: bool,
) {
    let group = || Some("hear/reading".to_owned());
    let focus = Focus { order: 12, group: group() };
    let close = Bare { key: FACE_ART, shape: CLOSE_SHAPE, spoken: "Hide the lyrics", on: None, off: false, focus };
    let head = tap.max(size * 3.6);
    bare(scene, theme, Rect::new(area.right() - tap, area.y + (head - tap) / 2.0, tap, tap), close);
    if narrow {
        let picture = Rect::new(area.x, area.y, head, head);
        let paint = match now.cover {
            Some(url) => Paint::Image { url: url.to_owned(), fill: true, radius: size * 0.4, placeholder: theme.card },
            None => Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.4, border: None },
        };
        scene.push("hear/cover", picture, None, paint).access =
            Some(Access::new(Role::Image, format!("Cover of {}", now.title)));
        let x = picture.right() + size * 0.8;
        who(scene, size, Rect::new(x, area.y, (area.right() - tap - size * 0.4 - x).max(0.0), head), now);
    }
    // Under the words: sooner, how they stand, later; and following or reading them all.
    let mut buttons: Vec<(&'static str, &str, &str, Option<bool>)> = Vec::new();
    if let Some(offset) = &now.offset {
        buttons.push((SOONER, "Sooner", "The words come sooner", None));
        let shown = if offset == "Words on time" { "On time" } else { offset.trim_start_matches("Words ") };
        buttons.push((ON_TIME, shown, "The words come on time", None));
        buttons.push((LATER, "Later", "The words come later", None));
    }
    if let Some(chip) = now.chips.iter().find(|chip| chip.name == READ) {
        buttons.push((READ, "Whole text", "Read the whole text, without following the song", chip.on));
    }
    let foot = if buttons.is_empty() { 0.0 } else { tap };
    let style = TextStyle::new(size * 0.9, WHITE).bold().centered();
    let wides: Vec<f32> =
        buttons.iter().map(|(_, words, ..)| text.measure(words, &style, area.w).width + size * 1.6).collect();
    let all: f32 = wides.iter().sum();
    let mut x = if narrow { area.x + ((area.w - all) / 2.0).max(0.0) } else { area.x };
    for (at, ((key, words, spoken, on), wide)) in buttons.into_iter().zip(wides).enumerate() {
        let rect = Rect::new(x, area.bottom() - tap, wide, tap);
        let ground = Paint::Box { fill: Fill::Solid(black(0)), radius: tap / 2.0, border: None };
        let node = scene.push(key, rect, None, ground);
        node.focus = Some(Focus { order: 1200 + at as u32, group: Some("hear/reading/foot".to_owned()) });
        node.action = Some(Action::App(key));
        let access = Access::new(Role::Button, spoken);
        node.access = Some(if key == ON_TIME { access.value(words) } else { access.selected(on == Some(true)) });
        let color = if on == Some(true) { lit(theme) } else { WHITE.with_opacity(if key == ON_TIME { 0.85 } else { 1.0 }) };
        let inside = Rect::new(x, rect.y + (tap - size * 1.25) / 2.0, wide, size * 1.25);
        let style = TextStyle { color, ..style };
        scene.push(&format!("{key}/words"), inside, None, Paint::Text { text: words.to_owned(), style });
        x += wide;
    }
    let from = area.y + head + size * 0.4;
    let room = Rect::new(area.x, from, area.w, (area.bottom() - foot - size * 0.4 - from).max(0.0));
    words_in(scene, theme, text, size, room, now);
}

/// Play or Pause, white and the largest.
fn main_button(rect: Rect, spoken: &'static str, focus: Focus) -> Pill<'static> {
    Pill {
        off: false,
        key: PLAY_PAUSE,
        words: "",
        spoken,
        rect,
        action: Action::App(PLAY_PAUSE),
        fill: WHITE,
        color: black(255),
        focus: Some(focus),
    }
}

fn cover(scene: &mut Scene, theme: &Theme, size: f32, room: Rect, now: &Listening<'_>, finer: bool, most: f32) {
    // Over something that moves the cover is small, so that it can be seen.
    let most = match now.behind {
        Behind::Cover => most,
        _ => size * 9.0,
    };
    let wide = sleeve::wide(now.art);
    // Only a square cover that stands by itself has a floor to be seen in.
    let square = matches!(now.art, ArtLook::Cover | ArtLook::Sleeve);
    let reflected = now.cover.filter(|_| now.reflection && now.layout != Layout::Minimal && finer && square && matches!(now.behind, Behind::Cover));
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
        let paint = Paint::Icon { name: format!("outline:{NOTE_SHAPE}"), color: theme.text_secondary };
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

/// The picture of each button that isn't one of the transport's.
fn chip_shape(name: &str) -> Option<&'static str> {
    match name {
        MORE => Some(MORE_SHAPE),
        QUEUE => Some(QUEUE_SHAPE),
        FACE_LYRICS => Some(LYRICS_SHAPE),
        FACE_KARAOKE => Some(MIC_SHAPE),
        LOOK => Some(PALETTE_SHAPE),
        VISUAL => Some(BARS_SHAPE),
        EXTRAS => Some(BOOK_SHAPE),
        crate::screens::HUSH => Some(MUTE_SHAPE),
        crate::screens::TRY_AGAIN => Some(AGAIN_SHAPE),
        CHAPTER_BACK => Some(PREVIOUS_SHAPE),
        CHAPTER_ON => Some(NEXT_SHAPE),
        CHAPTERS => Some(CHAPTERS_SHAPE),
        SLEEP => Some(MOON_SHAPE),
        SPEED => Some(GAUGE_SHAPE),
        _ => None,
    }
}

/// The title, the timeline and the buttons, at the foot of `area`; `title` is how large the title is, and without it
/// there is none. Says where they begin.
fn controls(
    scene: &mut Scene,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    stand: &Stand,
    area: Rect,
    now: &Listening<'_>,
    title: Option<f32>,
) -> f32 {
    let size = stand.size;
    let tap = tap(stand.tv, size);
    // The line is caught a little past its ends, and none of that lies in the edge a television cuts off.
    let widest = (area.w - if stand.tv { size * 1.4 } else { 0.0 }).min(size * 36.0);
    let left = area.x + (area.w - widest) / 2.0;

    // The buttons that open things: beside those that move it, or in a row of their own under them.
    let again = TextStyle::new(size, black(255)).bold().centered();
    let icons: Vec<(&Chip, f32)> = now
        .chips
        .iter()
        .filter(|chip| !TOP.contains(&chip.name) && chip.name != READ)
        .map(|chip| {
            // What has to be done now has its words.
            let worded = chip.name == crate::screens::TRY_AGAIN;
            (chip, if worded { text.measure(&chip.words, &again, widest).width + size * 2.4 } else { tap })
        })
        .collect();
    let icons_w: f32 = icons.iter().map(|(_, wide)| wide).sum();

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
    let many = buttons.len() as f32;
    let big = size * 4.6;
    let side = tap.min((area.w - big - size) / (many - 1.0));
    let near = size * 0.5;
    let moving = (many - 1.0) * side + big + near * 2.0;
    let apart = size * 1.4;
    let one_row = moving + apart + icons_w <= area.w;
    let row = if one_row { area.bottom() - big } else { area.bottom() - tap - size * 0.3 - big };
    let middle = row + big / 2.0;
    let whole = if one_row && icons_w > 0.0 { moving + apart + icons_w } else { moving };
    let mut x = area.x + (area.w - whole) / 2.0;
    for (at, (key, shown, spoken, on, off)) in buttons.into_iter().enumerate() {
        let focus = Focus { order: 20 + at as u32, group: Some("hear/buttons".into()) };
        if key == PLAY_PAUSE {
            x += near;
            let shape = shown.unwrap_or(PLAY_SHAPE);
            round(scene, main_button(Rect::new(x, row, big, big), play.1, focus), shape);
            x += big + near;
            continue;
        }
        let rect = Rect::new(x, middle - tap / 2.0, side, tap);
        match shown {
            Ok(shape) => {
                let on = matches!(key, SHUFFLE | REPEAT).then_some(on);
                bare(scene, theme, rect, Bare { key, shape, spoken, on, off, focus });
            }
            Err((shape, seconds)) => {
                let action = Action::App(key);
                let button =
                    Pill { off, key, words: "", spoken, rect, action, fill: black(0), color: WHITE, focus: Some(focus) };
                jump(scene, button, shape, seconds);
            }
        }
        x += side;
    }
    let y = if one_row { middle - tap / 2.0 } else { area.bottom() - tap };
    let mut x = if one_row { x + apart } else { area.x + (area.w - icons_w) / 2.0 };
    for (at, (chip, wide)) in icons.into_iter().enumerate() {
        let group = if one_row { "hear/buttons" } else { "hear/chips" };
        let focus = Focus { order: 40 + at as u32, group: Some(group.to_owned()) };
        let spoken = chip.spoken.as_deref().unwrap_or(&chip.words);
        let rect = Rect::new(x, y, wide, tap);
        x += wide;
        if chip.name == crate::screens::TRY_AGAIN {
            pill(scene, size, Pill {
                off: false,
                key: chip.name,
                words: &chip.words,
                spoken,
                rect,
                action: Action::App(chip.name),
                fill: WHITE,
                color: black(255),
                focus: Some(focus),
            });
            continue;
        }
        let shape = chip_shape(chip.name).unwrap_or(MORE_SHAPE);
        bare(scene, theme, rect, Bare { key: chip.name, shape, spoken, on: chip.on, off: false, focus });
    }

    // The timeline, with how far it is and how long it all is under its ends.
    let times = row - size * 1.7;
    let bar_y = times - size * 0.9;
    let track = Rect::new(left, bar_y, widest, 4.0);
    let all = now.duration.filter(|all| *all > 0.0);
    let done = all.map_or(0.0, |all| (now.position / all).clamp(0.0, 1.0) as f32);
    let said = match all {
        Some(all) => format!("{} of {}", crate::music::spoken(now.position), crate::music::spoken(all)),
        None => crate::music::spoken(now.position),
    };
    let range = Range { now: now.position, min: 0.0, max: all.unwrap_or(now.position.max(1.0)), step: None };
    seek_bar(scene, &pale(theme), track, done, (said, range), size);
    for (at, tick) in now.ticks.iter().enumerate() {
        let x = track.x + track.w * tick.clamp(0.0, 1.0);
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.9)), radius: 1.0, border: None };
        scene.push(&format!("hear/tick/{at}"), Rect::new(x - 1.0, track.y - 3.0, 2.0, track.h + 6.0), None, paint);
    }
    let style = TextStyle::new(size * 0.85, WHITE.with_opacity(0.9));
    let at = Rect::new(left, times, widest / 2.0, size * 1.2);
    scene.push("hear/at", at, None, Paint::Text { text: clock(now.position), style });
    if let Some(all) = all {
        let style = TextStyle { align: Align::Right, ..style };
        let at = Rect { x: left + widest / 2.0, ..at };
        scene.push("hear/all", at, None, Paint::Text { text: clock(all), style });
    }
    let Some(title) = title else { return bar_y - size };

    let mut y = bar_y - size * 1.1;
    if let Some(words) = now.line.filter(|words| !words.is_empty()) {
        y -= size * 1.6;
        let style = TextStyle::new(size * 1.1, WHITE.with_opacity(0.85)).centered();
        scene.push("hear/line", Rect::new(area.x, y, area.w, size * 1.5), None, Paint::Text {
            text: words.to_owned(),
            style,
        }).access = Some(Access::new(Role::Text, words));
    }
    // A long title is written smaller before it is cut.
    let mut points = size * title;
    let mut style = TextStyle::new(points, WHITE).bold().centered();
    while points > size * 1.4 && text.measure(now.title, &style, f32::MAX).width > area.w {
        points = (points * 0.92).max(size * 1.4);
        style = TextStyle::new(points, WHITE).bold().centered();
    }
    y -= points * 1.4;
    let node =
        scene.push("hear/title", Rect::new(area.x, y, area.w, points * 1.35), None, Paint::Text {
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
    let points = if follows { size * 1.7 } else { size * 1.15 };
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
        // Fainter with every line away from the one that is sung.
        let away = now.map_or(1, |now| now.abs_diff(at));
        let color = if sung || !follows { WHITE } else { WHITE.with_opacity((0.78 - 0.05 * away as f32).max(0.55)) };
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

/// One word of the line that is sung, white as far as it has been sung. Letters that join or stand on each other are
/// never drawn apart: such a word is lit as a whole.
fn sung(scene: &mut Scene, text: &mut dyn TextMeasure, style: &TextStyle, word: &str, at: usize, done: f32, place: Rect) {
    let dim = WHITE.with_opacity(0.5);
    let whole = done <= 0.0 || done >= 1.0 || !word.is_ascii();
    if whole {
        let style = TextStyle { color: blend(dim, WHITE, done), ..*style };
        scene.push(&format!("hear/sung/{at}"), place, None, Paint::Text { text: word.to_owned(), style });
        return;
    }
    let letters = word.len() as f32;
    let mut x = 0.0;
    for (step, letter) in word.char_indices() {
        let end = text.measure(&word[..=step], style, f32::MAX).width;
        let style = TextStyle { color: blend(dim, WHITE, done * letters - step as f32), ..*style };
        let rect = Rect::new(place.x + x, place.y, end - x + 2.0, place.h);
        scene.push(&format!("hear/sung/{at}/{step}"), rect, None, Paint::Text { text: letter.to_string(), style });
        x = end;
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
    if at.is_none() && lyrics.count_in(now.ms).is_none() {
        // Music without words.
        let side = points * 1.6;
        let place = Rect::new(room.x + (room.w - side) / 2.0, y - points * 0.4, side, side);
        scene.push("hear/music", place, None, Paint::Icon { name: format!("outline:{NOTE_SHAPE}"), color: WHITE });
        y += points * 1.4;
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
                sung(scene, text, &style, words[place].text.trim(), place, words[place].fill(now.ms), Rect::new(x, y, wide, line_h));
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

/// Down the right: beside the player under `beside` on a wide window, over it on a television and over the whole of a narrow one.
fn panel(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, panel: &Panel<'_>, beside: Option<f32>) {
    let (width, height) = viewport.size;
    // A television cuts off the edge of its picture.
    let inset = super::safe(viewport).insets;
    if beside.is_none() {
        // What is under it can't be reached while it is open.
        for node in &mut scene.nodes {
            (node.focus, node.action) = (None, None);
        }
        let dim = Paint::Box { fill: Fill::Solid(black(130)), radius: 0.0, border: None };
        let node = scene.push("hear/outside", Rect::new(0.0, 0.0, width, height), None, dim);
        node.action = Some(Action::App(PANEL_CLOSE));
        node.access = Some(Access::new(Role::Button, "Close"));
    }
    let wide = panel_wide(viewport, size);
    let tall = size * 2.5;
    let area_w = wide - size * 2.0;
    let gap = size * 0.4;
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
            Kind::Entry { .. } => (size * 3.5).max(52.0),
            Kind::Tile(_) => size * 7.4,
            _ if item.detail.as_ref().is_some_and(|detail| detail.chars().count() > 16) => size * 3.8,
            _ => size * 2.7,
        })
        .collect();
    let (places, content) = places(panel.items, &heights, area_w, size, gap);
    let from = beside.unwrap_or(inset.top + size * 0.5);
    let bottom = height - inset.bottom - size * 0.5;
    // As tall as what is in it, and no taller than the window.
    let high = (content + tall + size * 2.3).min(bottom - from);
    let card = Rect::new(width - inset.right - size * 0.5 - wide, from, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push(PANEL, card, None, paint);
    // Pressing the card itself does nothing, so that only what is outside it closes it.
    node.action = Some(Action::App(SHEET));
    node.access = Some(Access::new(Role::Group, panel.title));
    let inner = Rect::new(card.x + size, card.y + size * 0.8, card.w - size * 2.0, card.h - size * 1.6);
    let words = if panel.inner { "Back" } else { "Close" };
    let close = if panel.inner { words_wide(words) * size } else { tall };
    let act = panel.act.map_or(0.0, |(words, _)| words_wide(words) * size + size * 0.5);
    let style = TextStyle::new(size * 1.25, theme.text).bold();
    let heading = Rect::new(inner.x, inner.y + (tall - size * 1.7) / 2.0, inner.w - close - act - size, size * 1.7);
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
    if panel.inner {
        pill(scene, size, button);
    } else {
        round(scene, button, CLOSE_SHAPE);
    }
    if let Some((words, spoken)) = panel.act {
        let wide = act - size * 0.5;
        pill(scene, size, Pill {
            off: false,
            key: PANEL_ACT,
            words,
            spoken,
            rect: Rect::new(inner.right() - close - act, inner.y, wide, tall),
            action: Action::App(PANEL_ACT),
            fill: theme.background,
            color: theme.text,
            focus: Some(Focus { order: 999, group: Some("hear/panel/top".into()) }),
        });
    }

    let area = Rect::new(inner.x, inner.y + tall + size * 0.7, inner.w, inner.h - tall - size * 0.7);
    let pressed = |item: &&Item| !matches!(item.kind, Kind::Heading | Kind::Words | Kind::Picture);
    // A place past the end is no place: the list can be shorter than the one it was counted in.
    let chosen = panel.first.filter(|at| *at < panel.items.len()).or_else(|| {
        panel.items.iter().position(|item| matches!(item.kind, Kind::Choice(true) | Kind::Entry { now: true }))
    });
    let start = chosen.or_else(|| panel.items.iter().position(|item| pressed(&item)));
    let offset =
        panel.scrolled.unwrap_or_else(|| chosen.and_then(|at| places.get(at)).map_or(0.0, |place| place.y - area.h / 3.0));
    // The panel's list comes first, so that where it is scrolled to is found again.
    let scroller = Some(list(scene, "hear/panel/list", area, content, offset, size));
    for (at, (item, place)) in panel.items.iter().zip(&places).enumerate() {
        line(scene, theme, size, *place, scroller, at, item);
    }
    let first = start.map(|at| match panel.items[at].kind {
        Kind::Level(_) => less_name(at),
        _ => do_name(at),
    });
    scene.default_focus = Some(NodeId::of(first.unwrap_or(PANEL_CLOSE)));
}

/// Where each line of a panel stands, and how high they all are: each in a row of its own, but for tiles, of which as
/// many as fit stand in one, and short parts, which share theirs.
fn places(items: &[Item], heights: &[f32], wide: f32, size: f32, gap: f32) -> (Vec<Rect>, f32) {
    let shares = |kind: Kind| match kind {
        Kind::Tile(_) => 1,
        Kind::Part(Some(_)) => 2,
        Kind::Part(None) => 3,
        _ => 0,
    };
    let mut out: Vec<Rect> = Vec::with_capacity(heights.len());
    let mut top = 0.0;
    while let (Some(item), Some(high)) = (items.get(out.len()), heights.get(out.len())) {
        let from = out.len();
        let of = shares(item.kind);
        if of == 0 {
            out.push(Rect::new(0.0, top, wide, *high));
            top += high + gap;
            continue;
        }
        let run = items[from..heights.len()].iter().take_while(|item| shares(item.kind) == of).count();
        let across = if of == 1 { ((wide + gap) / (size * 6.6 + gap)).floor().max(2.0) as usize } else { run };
        let one = (wide - gap * (across - 1) as f32) / across as f32;
        for at in 0..run {
            let y = top + (at / across) as f32 * (high + gap);
            out.push(Rect::new((at % across) as f32 * (one + gap), y, one, *high));
        }
        top += run.div_ceil(across) as f32 * (high + gap);
    }
    (out, top)
}

/// The small picture on a tile, in `at`.
fn preview(scene: &mut Scene, theme: &Theme, name: &str, scroller: Option<usize>, at: Rect, tile: Tile, cover: Option<&str>) {
    let from = scene.nodes.len();
    let radius = at.h * 0.08;
    let ground = Paint::Box { fill: Fill::Solid(Rgba([20, 22, 30, 255])), radius, border: None };
    scene.push("", at, None, ground);
    let whole = |url: String| Paint::Image { url, fill: true, radius, placeholder: theme.card };
    let small = |wide: f32, high: f32, x: f32, y: f32| {
        Rect::new(at.x + at.w * x - wide / 2.0, at.y + at.h * y - high / 2.0, wide, high)
    };
    let art = |scene: &mut Scene, place: Rect| {
        let paint = match cover {
            Some(url) => Paint::Image { url: url.to_owned(), fill: true, radius: radius * 0.6, placeholder: theme.card },
            None => Paint::Box { fill: Fill::Solid(theme.accent), radius: radius * 0.6, border: None },
        };
        scene.push("", place, None, paint);
    };
    let bar = |scene: &mut Scene, place: Rect, opacity: f32| {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(opacity)), radius: place.h / 2.0, border: None };
        scene.push("", place, None, paint);
    };
    let h = at.h;
    match tile {
        Tile::Art(look) => {
            let side = (h * 0.82).min(at.w * 0.9 / sleeve::wide(look));
            let x = at.x + (at.w - side * sleeve::wide(look)) / 2.0;
            let place = Rect::new(x, at.y + (h - side) / 2.0, side, side);
            sleeve::draw(scene, theme, place, cover, "", look, (false, 0.1, 1.0, 0.35, false));
        }
        Tile::Layout(Layout::Classic) => {
            art(scene, small(h * 0.5, h * 0.5, 0.5, 0.36));
            bar(scene, small(at.w * 0.4, h * 0.06, 0.5, 0.74), 0.95);
            bar(scene, small(at.w * 0.6, h * 0.03, 0.5, 0.86), 0.5);
        }
        Tile::Layout(Layout::Side) => {
            art(scene, small(h * 0.52, h * 0.52, 0.3, 0.5));
            bar(scene, small(at.w * 0.3, h * 0.08, 0.74, 0.42), 0.95);
            bar(scene, small(at.w * 0.34, h * 0.03, 0.74, 0.58), 0.5);
        }
        Tile::Layout(Layout::Big) => {
            if let Some(url) = cover {
                scene.push("", at, None, whole(url.to_owned()));
            }
            let dark = Paint::Box { fill: Fill::Vertical(black(40), black(220)), radius, border: None };
            scene.push("", at, None, dark);
            bar(scene, small(at.w * 0.5, h * 0.09, 0.5, 0.74), 0.95);
            bar(scene, small(at.w * 0.7, h * 0.03, 0.5, 0.88), 0.6);
        }
        Tile::Layout(Layout::Minimal) => {
            art(scene, small(h * 0.2, h * 0.2, 0.5, 0.25));
            bar(scene, small(at.w * 0.66, h * 0.14, 0.5, 0.54), 0.95);
            bar(scene, small(at.w * 0.5, h * 0.03, 0.5, 0.76), 0.5);
        }
        Tile::Backing(backing) => {
            let url = match backing {
                Backing::Glow => cover.map(|url| format!("{GLOW}{url}")),
                Backing::Blur => cover.map(|url| format!("{SOFT}{url}")),
                Backing::Cover => cover.map(str::to_owned),
                Backing::Plain => None,
            };
            if let Some(url) = url {
                scene.push("", at, None, whole(url));
                let dark = Paint::Box { fill: Fill::Solid(black(70)), radius, border: None };
                scene.push("", at, None, dark);
            }
            art(scene, small(h * 0.36, h * 0.36, 0.5, 0.5));
        }
        Tile::Moving => {
            for (step, high) in [0.3, 0.55, 0.8, 0.5, 0.65, 0.35].into_iter().enumerate() {
                let wide = at.w * 0.07;
                let x = at.x + at.w * (0.21 + 0.1 * step as f32);
                let place = Rect::new(x, at.y + h * (0.92 - high * 0.85), wide, h * high * 0.85);
                let paint = Paint::Box { fill: Fill::Solid(lit(theme)), radius: wide * 0.3, border: None };
                scene.push("", place, None, paint);
            }
        }
    }
    // Drawn as the large one is, but none of it is the player's: each piece has a name of its own, in the panel's list.
    for (step, node) in scene.nodes[from..].iter_mut().enumerate() {
        node.id = NodeId::of(&format!("{name}/picture/{step}"));
        node.scroller = scroller;
        node.access = None;
    }
    let turns: Vec<usize> = scene.nodes[from..].iter().filter_map(|node| node.look.turn).collect();
    for turn in turns {
        scene.turns[turn].scroller = scroller;
    }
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
            if let Some(detail) = &item.detail {
                let x = about_wide(&item.label, size) + size * 0.8;
                let style = TextStyle::new(size * 0.85, theme.text_secondary);
                words(scene, "detail", Rect::new(x, inside.y + size * 0.1, (rect.w - x).max(0.0), size * 1.2), detail, style);
            }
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
        Kind::Entry { now } => {
            let fill = if now { blend(theme.card, theme.accent, 0.22) } else { theme.card };
            let node = scene.push(name, rect, scroller, Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: None });
            node.focus = Some(Focus { order, group: Some(name.to_owned()) });
            node.action = Some(Action::App(name));
            let line = match &item.detail {
                Some(detail) => format!("{}, {detail}", item.label),
                None => item.label.clone(),
            };
            let access = Access::new(Role::Button, line).selected(now);
            node.access = Some(match &item.long {
                Some(long) => access.value(long.as_str()),
                None => access,
            });
            let pad = size * 0.35;
            let side = rect.h - pad * 2.0;
            let picture = Rect::new(pad, rect.y + pad, side, side);
            let paint = match &item.picture {
                Some(url) => Paint::Image { url: url.clone(), fill: true, radius: size * 0.3, placeholder: theme.border },
                None => Paint::Box { fill: Fill::Solid(theme.border), radius: size * 0.3, border: None },
            };
            scene.push(&format!("{name}/picture"), picture, scroller, paint);
            let button = (size * 2.6).max(44.0);
            let rest = Rect::new(rect.w - button - pad, rect.y + (rect.h - button) / 2.0, button, button);
            let long = item.long.as_ref().map_or(0.0, |long| about_wide(long, size * 0.85) + size * 0.4);
            let x = picture.right() + size * 0.7;
            let wide = (rest.x - long - size * 0.4 - x).max(0.0);
            let two = item.detail.is_some();
            let y = rect.y + (rect.h - size * if two { 2.6 } else { 1.35 }) / 2.0;
            words(scene, "words", Rect::new(x, y, wide, size * 1.35), &item.label, TextStyle::new(size, theme.text).bold());
            if let Some(detail) = &item.detail {
                let style = TextStyle::new(size * 0.85, theme.text_secondary);
                words(scene, "detail", Rect::new(x, y + size * 1.4, wide, size * 1.2), detail, style);
            }
            if let Some(shown) = &item.long {
                let style = TextStyle { align: Align::Right, ..TextStyle::new(size * 0.85, theme.text_secondary) };
                let at = Rect::new(rest.x - long - size * 0.2, rect.y + (rect.h - size * 1.2) / 2.0, long, size * 1.2);
                words(scene, "long", at, shown, style);
            }
            let key = rest_name(at);
            let ground = Paint::Box { fill: Fill::Solid(fill), radius: button / 2.0, border: None };
            let node = scene.push(key, rest, scroller, ground);
            node.focus = Some(Focus { order: order + 1, group: Some(name.to_owned()) });
            node.action = Some(Action::App(key));
            node.access = Some(Access::new(Role::Button, format!("More for {}", item.label)));
            let glyph = size * 1.2;
            let at = Rect::new(rest.x + (button - glyph) / 2.0, rest.y + (button - glyph) / 2.0, glyph, glyph);
            let paint = Paint::Icon { name: format!("outline:{MORE_SHAPE}"), color: theme.text };
            scene.push(&format!("{key}/icon"), at, scroller, paint);
        }
        Kind::Tile(on) => {
            let border = if on { (3.0, theme.accent) } else { (1.0, theme.border) };
            let paint = Paint::Box { fill: Fill::Solid(theme.background), radius: size * 0.6, border: Some(border) };
            let node = scene.push(name, rect, scroller, paint);
            node.focus = Some(Focus { order, group: None });
            node.action = Some(Action::App(name));
            node.access = Some(Access::new(Role::Radio, item.label.as_str()).checked(on));
            let pad = size * 0.4;
            let foot = size * 1.6;
            let picture = Rect::new(rect.x + pad, rect.y + pad, rect.w - pad * 2.0, rect.h - pad - foot);
            if let Some(tile) = item.tile {
                preview(scene, theme, name, scroller, picture, tile, item.picture.as_deref());
            }
            let style = TextStyle::new(size * 0.8, theme.text).centered();
            let style = if on { style.bold() } else { style };
            let place = Rect::new(rect.x + pad * 0.5, rect.bottom() - foot + size * 0.2, rect.w - pad, size * 1.15);
            words(scene, "words", place, &item.label, style);
        }
        Kind::Part(on) => {
            let (fill, color) =
                if on == Some(true) { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: Some((1.0, theme.border)) };
            let node = scene.push(name, rect, scroller, paint);
            node.focus = Some(Focus { order, group: None });
            node.action = Some(Action::App(name));
            node.access = Some(match on {
                Some(on) => Access::new(Role::Radio, item.label.as_str()).checked(on),
                None => Access::new(Role::Button, item.label.as_str()),
            });
            let style = TextStyle::new(size * 0.9, color).bold().centered();
            let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.2) / 2.0, rect.w, size * 1.2);
            words(scene, "words", inside, &item.label, style);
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
