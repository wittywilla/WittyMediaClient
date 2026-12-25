//! The app's own readers: books laid out with the app's letters (`book`), comics and PDF pages as pictures (`comic`).
//! Both have one screen, one menu and one way of being used on every device: with no menu open the arrows turn pages and
//! OK opens the menu, in which the arrows go from button to button; Back closes what is open, and then the book.
//!
//! This holds the state and draws the scenes. What is asked of the server, and the keys, are `app/readers.rs`.

pub mod book;
pub mod comic;
pub mod pdf;
pub mod sheet;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value};
use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, TextStyle, Theme};
use witty_shell::Viewport;

use book::Book;
use comic::Comic;

/// The node name of everything a reader does itself: its part says what.
pub const NODE: &str = "reader";
/// The page: where focus is while no menu is open.
pub const PAGE: &str = "reader/page";
/// What a picture's address starts with when a reader brings it, and not the server's picture route.
pub const LOCAL: &str = "reader:";
/// How long a place waits to be kept, so that turning pages quickly keeps only the last.
pub const SETTLE: Duration = Duration::from_secs(2);

/// What a book is made of, as the module that reads it says.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Reading {
    pub format: String,
    pub title: String,
    pub module: String,
    pub pages: Option<usize>,
    pub spine: Vec<String>,
    pub toc: Vec<Entry>,
    pub words: Vec<u64>,
    pub author: Option<String>,
    pub language: Option<String>,
    pub direction: Option<String>,
}

/// A line of the table of contents.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub title: String,
    pub href: String,
}

/// A place where words that were looked for are.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hit {
    pub chapter: usize,
    pub snippet: String,
    pub quote: String,
    pub prefix: String,
}

/// A bookmark, or marked words with or without a note.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Note {
    pub id: i64,
    pub kind: String,
    pub chapter: usize,
    pub pos: f64,
    pub quote: String,
    pub prefix: String,
    pub suffix: String,
    pub color: String,
    pub note: String,
}

/// A word as the dictionary has it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Senses {
    pub word: String,
    pub phonetic: String,
    pub meanings: Vec<Meaning>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Meaning {
    pub part_of_speech: String,
    pub definitions: Vec<Sense>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Sense {
    pub definition: String,
    pub example: String,
}

/// Everything a book opens with.
pub struct Opening {
    pub reading: Reading,
    /// Where the person stopped.
    pub place: f64,
    pub notes: Vec<Note>,
    pub values: Map<String, Value>,
    /// The reader has a dictionary.
    pub define: bool,
    /// How the person likes comics, when it is one.
    pub usual: Map<String, Value>,
    /// The file itself, when its pages are drawn here.
    pub pdf: Option<Arc<pdf::Document>>,
}

/// What a job for a reader brought.
pub enum Arrived {
    /// It is a book that is listened to: the player's.
    Listen,
    Opened(Result<Box<Opening>, crate::api::Closed>),
    Chapter(usize, Result<Arc<book::Chapter>, String>),
    /// A page's own size in pixels.
    Page(usize, Result<(u32, u32), String>),
    Found(String, Result<Vec<Hit>, String>),
    Noted(Result<Note, String>),
    /// Something was kept, or why it wasn't.
    Kept(Result<(), String>),
    Defined(String, Result<Vec<Senses>, String>),
}

/// What is open over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Contents,
    Search,
    Notes,
    Look,
    /// What can be done with the words that are chosen.
    Chosen,
    /// What the dictionary says of them.
    Meaning,
    /// A mark's colour and words.
    Note,
    /// Asks before a note is removed.
    Remove,
}

pub enum Body {
    Opening,
    Closed(String),
    Book(Box<Book>),
    Comic(Box<Comic>),
}

pub struct Reader {
    pub item: String,
    pub reading: Reading,
    pub body: Body,
    pub menu: bool,
    pub panel: Option<Panel>,
    pub notes: Vec<Note>,
    pub values: Map<String, Value>,
    pub define: bool,
    /// What is typed in the search, what was looked for last, and what it found.
    pub query: String,
    pub asked: Option<String>,
    pub found: Option<Result<Vec<Hit>, String>>,
    /// The mark that is open, with its words as they are typed.
    pub note: Option<Note>,
    pub meaning: Option<Result<Vec<Senses>, String>>,
    /// When the place is to be kept, once it has changed.
    pub keep_at: Option<Instant>,
    /// When the settings are to be kept.
    pub settings_at: Option<Instant>,
    /// The last place that was kept.
    pub kept: f64,
    pub finished: bool,
    /// When the wheel last turned a page.
    pub wheel: Option<Instant>,
    /// The pages that came lately, as files.
    pub shelf: Arc<Shelf>,
    /// The file itself, when its pages are drawn here.
    pub pdf: Option<Arc<pdf::Document>>,
}

/// The files of the pages looked at lately, so that turning back, zooming and long pages ask the server once.
#[derive(Default)]
pub struct Shelf {
    files: Mutex<Vec<(usize, Arc<Vec<u8>>)>>,
    /// The last page that was read out of its file whole: a long one is drawn in pieces.
    whole: Mutex<Option<(usize, Arc<image::DynamicImage>)>>,
}

/// How much the shelf holds, in bytes.
const SHELF: usize = 48 << 20;

fn hold<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// A page's file, from the shelf or from the server.
    pub fn file(&self, api: &crate::api::Api, item: &str, page: usize, keep: bool) -> Result<Arc<Vec<u8>>, String> {
        if let Some((_, file)) = hold(&self.files).iter().find(|(at, _)| *at == page) {
            return Ok(Arc::clone(file));
        }
        let file = Arc::new(api.book_page(item, page)?);
        if keep {
            let mut files = hold(&self.files);
            files.push((page, Arc::clone(&file)));
            while files.len() > 1 && files.iter().map(|(_, file)| file.len()).sum::<usize>() > SHELF {
                files.remove(0);
            }
        }
        Ok(file)
    }

    /// A page, read out of its file.
    pub fn picture(&self, page: usize, file: &[u8]) -> Option<Arc<image::DynamicImage>> {
        // Held while it is read, so that the pieces of one page wait for one reading.
        let mut whole = hold(&self.whole);
        if let Some((_, picture)) = whole.as_ref().filter(|(at, _)| *at == page) {
            return Some(Arc::clone(picture));
        }
        let picture = Arc::new(image::load_from_memory(file).ok()?);
        *whole = Some((page, Arc::clone(&picture)));
        Some(picture)
    }
}

impl Reader {
    pub fn open(item: &str) -> Self {
        Self {
            item: item.to_owned(),
            reading: Reading::default(),
            body: Body::Opening,
            menu: false,
            panel: None,
            notes: Vec::new(),
            values: Map::new(),
            define: false,
            query: String::new(),
            asked: None,
            found: None,
            note: None,
            meaning: None,
            keep_at: None,
            settings_at: None,
            kept: -1.0,
            finished: false,
            wheel: None,
            shelf: Arc::default(),
            pdf: None,
        }
    }

    pub fn opened(&mut self, opening: Opening) {
        let Opening { reading, place, notes, values, define, usual, pdf } = opening;
        self.kept = place;
        (self.notes, self.values, self.define) = (notes, values, define);
        self.body = if let Some(pdf) = pdf {
            let sizes = pdf.sizes().to_vec();
            self.pdf = Some(pdf);
            Body::Comic(Box::new(Comic::open(&self.item, &reading, sizes, place, &self.values, &usual)))
        } else if let Some(pages) = reading.pages.filter(|pages| *pages > 0) {
            let sizes = vec![(0, 0); pages];
            Body::Comic(Box::new(Comic::open(&self.item, &reading, sizes, place, &self.values, &usual)))
        } else if !reading.spine.is_empty() {
            Body::Book(Box::new(Book::open(&self.item, reading.spine.len(), place)))
        } else {
            Body::Closed("There is nothing to read in this file.".into())
        };
        self.reading = reading;
    }

    /// Where the person is, as the server keeps it.
    pub fn place(&self) -> Option<f64> {
        match &self.body {
            Body::Book(book) => book.locator(),
            Body::Comic(comic) => Some(comic.page as f64),
            _ => None,
        }
    }

    /// The end is on the screen.
    pub fn at_end(&self) -> bool {
        match &self.body {
            Body::Book(book) => book.at_end(),
            Body::Comic(comic) => comic.at_end(),
            _ => false,
        }
    }

    /// The place may have changed: it is kept in a while.
    pub fn moved(&mut self, now: Instant) {
        if self.place().is_some_and(|place| (place - self.kept).abs() > 0.00001) || self.at_end() && !self.finished {
            self.keep_at.get_or_insert(now + SETTLE);
        }
    }

    /// The place to keep now, once.
    pub fn take_place(&mut self) -> Option<(f64, bool)> {
        self.keep_at.take()?;
        let place = self.place()?;
        let end = self.at_end() && !self.finished;
        self.finished |= end;
        self.kept = place;
        Some((place, end))
    }

    /// Closes what is open over the page, the last opened first. `false` when nothing was.
    pub fn close_one(&mut self) -> bool {
        match self.panel.take() {
            Some(Panel::Remove) => self.panel = Some(Panel::Notes),
            Some(Panel::Meaning) => self.panel = Some(Panel::Chosen),
            Some(Panel::Chosen | Panel::Note) => {
                if let Body::Book(book) = &mut self.body {
                    book.pick = None;
                }
            }
            Some(_) => {}
            None => {
                if let Body::Book(book) = &mut self.body
                    && book.pick.take().is_some()
                {
                    return true;
                }
                if let Body::Comic(comic) = &mut self.body
                    && !self.menu
                    && comic.zoom > 1.0
                {
                    comic.fit_again();
                    return true;
                }
                return std::mem::take(&mut self.menu);
            }
        }
        true
    }

    /// The bookmark of the place on the screen, if it has one.
    pub fn bookmark(&self) -> Option<&Note> {
        self.notes.iter().filter(|note| note.kind == "bookmark").find(|note| match &self.body {
            Body::Book(book) => book.shows(note.chapter, note.pos),
            Body::Comic(comic) => comic.showing().contains(&note.chapter),
            _ => false,
        })
    }

    /// Only the page takes keys: nothing is open over it.
    pub fn bare(&self) -> bool {
        !self.menu && self.panel.is_none()
    }

    /// Where a note is, in words.
    pub fn where_of(&self, note: &Note) -> String {
        match &self.body {
            Body::Comic(_) => format!("Page {}", note.chapter + 1),
            _ => self.chapter_name(note.chapter).unwrap_or_else(|| format!("Part {}", note.chapter + 1)),
        }
    }

    /// The name of the last entry of the contents at or before a chapter.
    pub fn chapter_name(&self, chapter: usize) -> Option<String> {
        let mut best: Option<(usize, &Entry)> = None;
        for entry in &self.reading.toc {
            let Some((at, _)) = self.goes_to(&entry.href) else { continue };
            if at <= chapter && best.is_none_or(|(before, _)| at > before) {
                best = Some((at, entry));
            }
        }
        best.map(|(_, entry)| crate::api::level(entry).1.to_owned())
    }

    /// The chapter an address of the book is in, and the place in it that it names.
    pub fn goes_to(&self, href: &str) -> Option<(usize, Option<String>)> {
        let (path, anchor) = href.split_once('#').map_or((href, None), |(path, anchor)| (path, Some(anchor)));
        let anchor = anchor.filter(|anchor| !anchor.is_empty()).map(str::to_owned);
        if path.is_empty() {
            let Body::Book(book) = &self.body else { return None };
            return Some((book.chapter, anchor));
        }
        let spine = &self.reading.spine;
        let chapter = spine.iter().position(|part| part == path).or_else(|| path.parse().ok());
        chapter.map(|chapter| (chapter, anchor))
    }
}

/// The colours of the paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub ground: Rgba,
    pub ink: Rgba,
    pub faint: Rgba,
    pub link: Rgba,
    pub dark: bool,
}

impl Paper {
    pub fn of(name: &str) -> Self {
        let paper = |ground, ink, faint, link, dark| Self {
            ground: Rgba(ground),
            ink: Rgba(ink),
            faint: Rgba(faint),
            link: Rgba(link),
            dark,
        };
        match name {
            "light" => paper([252, 251, 248, 255], [28, 27, 26, 255], [110, 106, 100, 255], [27, 84, 160, 255], false),
            "sepia" => paper([244, 236, 216, 255], [66, 49, 33, 255], [122, 101, 76, 255], [132, 63, 18, 255], false),
            "black" => paper([0, 0, 0, 255], [196, 194, 190, 255], [140, 138, 134, 255], [138, 180, 236, 255], true),
            _ => paper([30, 31, 34, 255], [218, 215, 208, 255], [152, 149, 143, 255], [138, 180, 236, 255], true),
        }
    }

    /// What marks words in one of the colours a mark can have.
    pub fn mark(&self, color: &str) -> Rgba {
        let Rgba([r, g, b, _]) = match color {
            "green" => Rgba([92, 184, 110, 255]),
            "blue" => Rgba([84, 156, 232, 255]),
            "pink" => Rgba([232, 104, 160, 255]),
            other => Rgba::parse(other).unwrap_or(Rgba([246, 206, 64, 255])),
        };
        Rgba([r, g, b, if self.dark { 96 } else { 130 }])
    }
}

/// One of a reader's own actions.
pub fn does(part: impl Into<String>) -> Action {
    Action::Control { node: NODE.into(), part: part.into() }
}

/// The size of a menu's letters.
pub fn letters(viewport: &Viewport) -> f32 {
    if viewport.tv { 26.0 } else { 17.0 }
}

/// What the menu shows besides its buttons.
pub struct Foot {
    /// Where the person is, in words.
    pub words: String,
    /// How far, from 0 to 1.
    pub far: f64,
    pub steps: [(&'static str, &'static str); 2],
}

/// The menu: the bar over the page with what can be done, and the line under it that says how far this is.
pub fn menu(scene: &mut Scene, viewport: &Viewport, theme: &Theme, reader: &Reader, foot: &Foot) {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let size = letters(viewport);
    let high = size * 2.5;
    let pad = size * 0.8;
    let is_book = matches!(reader.body, Body::Book(_));

    let mut buttons: Vec<(&str, &str, bool)> = vec![("back", "Back", false)];
    if !reader.reading.toc.is_empty() || !is_book {
        buttons.push(("contents", if is_book { "Contents" } else { "Pages" }, reader.panel == Some(Panel::Contents)));
    }
    if is_book {
        buttons.push(("search", "Search", reader.panel == Some(Panel::Search)));
    }
    buttons.push(("notes", if is_book { "Notes" } else { "Bookmarks" }, reader.panel == Some(Panel::Notes)));
    buttons.push(("bookmark", if reader.bookmark().is_some() { "Bookmarked" } else { "Bookmark" }, false));
    if is_book {
        buttons.push(("choose", "Mark words", false));
    } else {
        buttons.push(("zoom-in", "Zoom in", false));
        buttons.push(("zoom-out", "Zoom out", false));
    }
    buttons.push(("look", "Look", reader.panel == Some(Panel::Look)));

    // As many to a line as fit; the rest go under them.
    let mut places = Vec::new();
    let (mut x, mut y) = (insets.left + pad, insets.top + pad * 0.7);
    for (part, words, on) in buttons {
        let wide = words.chars().count() as f32 * size * 0.56 + size * 1.6;
        if x + wide > width - insets.right - pad && x > insets.left + pad {
            (x, y) = (insets.left + pad, y + high + pad * 0.5);
        }
        places.push((part, words, on, Rect::new(x, y, wide, high)));
        x += wide + pad * 0.5;
    }
    let title_top = y + high + pad * 0.4;
    let bar = Rect::new(0.0, 0.0, width, title_top + size * 1.9);
    scene
        .push(
            "reader/bar",
            bar,
            None,
            Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: Some((1.0, theme.border)) },
        )
        .access = Some(Access::new(Role::Toolbar, "Reader"));
    // What is pressed on the bar itself doesn't go through to the page.
    if let Some(bar) = scene.nodes.last_mut() {
        bar.action = Some(does("nothing"));
    }
    for (order, (part, words, on, rect)) in places.into_iter().enumerate() {
        sheet::button(scene, theme, size, &format!("reader/{part}"), words, rect, part, on, (order as u32 + 1, "bar"));
    }
    let title = Rect::new(insets.left + pad, title_top, width - insets.left - insets.right - pad * 2.0, size * 1.4);
    let words = reader.reading.title.clone();
    scene
        .push("reader/title", title, None, Paint::Text { text: words, style: TextStyle::new(size, theme.text).bold() })
        .access = Some(Access::new(Role::Heading, words.clone()));

    // How far.
    let foot_high = size * 5.2 + insets.bottom;
    let top = height - foot_high;
    let ground = Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: Some((1.0, theme.border)) };
    let foot_node = scene.push("reader/foot", Rect::new(0.0, top, width, foot_high), None, ground);
    foot_node.action = Some(does("nothing"));
    foot_node.access = Some(Access::new(Role::Group, "Reading controls"));
    let line =
        Rect::new(insets.left + pad, top + size * 0.5, width - insets.left - insets.right - pad * 2.0, size * 1.4);
    let style = TextStyle::new(size * 0.9, theme.text_secondary).centered();
    scene.push("reader/where", line, None, Paint::Text { text: foot.words.clone(), style });
    let track = Rect::new(line.x, line.bottom() + size * 0.3, line.w, size * 1.2);
    let rail = Rect::new(track.x, track.y + track.h / 2.0 - 2.0, track.w, 4.0);
    let far = foot.far.clamp(0.0, 1.0);
    let solid = |color, radius| Paint::Box { fill: Fill::Solid(color), radius, border: None };
    scene.push("reader/rail", rail, None, solid(theme.border, 2.0));
    scene.push("reader/done", Rect::new(rail.x, rail.y, rail.w * far as f32, 4.0), None, solid(theme.accent, 2.0));
    let knob = size * 0.8;
    let at = Rect::new(rail.x + rail.w * far as f32 - knob / 2.0, track.y + (track.h - knob) / 2.0, knob, knob);
    scene.push("reader/knob", at, None, solid(theme.accent, knob / 2.0));
    let node = scene.push(SLIDER, track, None, Paint::None);
    node.action = Some(does("slider"));
    node.access = Some(
        Access::new(Role::Slider, "Place in the book")
            .value(foot.words.clone())
            .range(Range::percent((far * 100.0).round())),
    );
    let each = ((line.w - pad) / 2.0).min(size * 16.0);
    let y = track.bottom() + size * 0.2;
    for (at, (part, words)) in foot.steps.into_iter().enumerate() {
        let x = if at == 0 { line.x } else { line.right() - each };
        let rect = Rect::new(x, y, each, size * 1.8);
        sheet::button(
            scene,
            theme,
            size * 0.9,
            &format!("reader/{part}"),
            words,
            rect,
            part,
            false,
            (50 + at as u32, "foot"),
        );
    }
}

pub const SLIDER: &str = "reader/slider";

/// What makes the page darker and warmer than the screen does.
pub fn dim(scene: &mut Scene, viewport: &Viewport, values: &Map<String, Value>) {
    let whole = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    let number = |name: &str, usual: f64| values.get(name).and_then(Value::as_f64).unwrap_or(usual);
    let warm = number("warmth", 0.0).clamp(0.0, 100.0);
    if warm > 0.0 {
        let fill = Fill::Solid(Rgba([255, 140, 20, (warm * 0.9) as u8]));
        scene.push("reader/warm", whole, None, Paint::Box { fill, radius: 0.0, border: None });
    }
    let bright = number("brightness", 100.0).clamp(35.0, 100.0);
    if bright < 100.0 {
        let fill = Fill::Solid(Rgba([0, 0, 0, ((100.0 - bright) * 2.55) as u8]));
        scene.push("reader/dim", whole, None, Paint::Box { fill, radius: 0.0, border: None });
    }
}

/// The page itself, as what focus is on while no menu is open.
pub fn page_node(scene: &mut Scene, viewport: &Viewport, words: &str, bare: bool) {
    let node = scene.push(PAGE, Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1), None, Paint::None);
    node.action = Some(does("menu"));
    node.access = Some(Access::new(Role::Main, words));
    if bare {
        node.focus = Some(Focus { order: 0, group: None });
        scene.default_focus = Some(NodeId::of(PAGE));
    }
    // A ring around the whole screen says nothing.
    if bare {
        scene.ring = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening(spine: usize) -> Opening {
        Opening {
            reading: Reading {
                title: "A made-up book".into(),
                spine: (0..spine).map(|at| format!("c{at}.xhtml")).collect(),
                toc: vec![
                    Entry { title: "One".into(), href: "c0.xhtml".into() },
                    Entry { title: "  Two".into(), href: "c2.xhtml#x".into() },
                ],
                ..Reading::default()
            },
            place: 1.5,
            notes: Vec::new(),
            values: Map::new(),
            define: true,
            usual: Map::new(),
            pdf: None,
        }
    }

    #[test]
    fn a_book_opens_where_it_was_left_and_knows_its_chapters() {
        let mut reader = Reader::open("7");
        reader.opened(opening(4));
        assert!(matches!(&reader.body, Body::Book(book) if book.chapter == 1));
        assert_eq!(reader.goes_to("c2.xhtml#x"), Some((2, Some("x".into()))));
        assert_eq!(reader.goes_to("#y"), Some((1, Some("y".into()))));
        assert_eq!(reader.goes_to("nowhere.xhtml"), None);
        assert_eq!(reader.chapter_name(1).as_deref(), Some("One"));
        assert_eq!(reader.chapter_name(3).as_deref(), Some("Two"));
    }

    #[test]
    fn back_closes_one_thing_at_a_time() {
        let mut reader = Reader::open("7");
        reader.opened(opening(4));
        reader.menu = true;
        reader.panel = Some(Panel::Remove);
        assert!(reader.close_one());
        assert_eq!(reader.panel, Some(Panel::Notes));
        assert!(reader.close_one() && reader.panel.is_none() && reader.menu);
        assert!(reader.close_one() && reader.bare());
        assert!(!reader.close_one());
    }
}
