//! The book reader: a chapter at a time, on pages (one or two beside each other) or as one long page that scrolls.

pub mod css;
pub mod lay;
pub mod text;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use serde_json::{Map, Value};
use witty_paint::Text;
use witty_scene::{Access, Axis, Family, Fill, NodeId, Paint, Rect, Role, Scene, Scroller, TextStyle, Theme};
use witty_shell::Viewport;

use super::{LOCAL, Note, Paper};
use lay::{Drawn, Laid, Look, Row, lay};
use text::Words;

/// A chapter as it came, with the pictures it shows.
pub struct Chapter {
    pub words: Words,
    /// Each picture's own size, by the address the chapter gives it.
    pub sizes: HashMap<String, (u32, u32)>,
    pub pictures: HashMap<String, Arc<Vec<u8>>>,
}

/// A place that is known only once its chapter is laid out.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Offset(usize),
    /// A share of the chapter's text.
    Share(f64),
    End,
    Anchor(String),
    Quote { quote: String, prefix: String },
}

/// Words that are being chosen: from one word to another, whichever comes first.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub from: Range<usize>,
    pub to: Range<usize>,
    /// The first word is chosen, and the arrows move the other end.
    pub fixed: bool,
}

impl Pick {
    pub fn range(&self) -> Range<usize> {
        self.from.start.min(self.to.start)..self.from.end.max(self.to.end)
    }
}

/// How the pages stand, by the person's choice and the screen's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pages {
    One,
    Two,
    Scroll,
}

/// Where the rows on the screen are: a page's origin, and the rows.
#[derive(Clone, Debug, PartialEq)]
struct Sheet {
    x: f32,
    y: f32,
    rows: Range<usize>,
}

pub struct Book {
    pub item: String,
    /// How many chapters it has.
    pub count: usize,
    pub chapter: usize,
    pub target: Option<Target>,
    /// Where the page on the screen starts, in the chapter's text.
    pub offset: usize,
    pub page: usize,
    pub pages: Pages,
    pub scroll: f32,
    pub pick: Option<Pick>,
    pub chapters: HashMap<usize, Result<Arc<Chapter>, String>>,
    pub asked: HashSet<usize>,
    laid: Option<(usize, Look, Arc<Laid>)>,
    /// The part of the screen words are on, when they scroll.
    view: Rect,
    sheets: Vec<Sheet>,
    /// The marks of the chapter that is laid out: where, of which note.
    marks: Vec<(Range<usize>, i64)>,
    marked: Option<(usize, Vec<Note>)>,
}

impl Book {
    pub fn open(item: &str, count: usize, place: f64) -> Self {
        let chapter = (place.max(0.0) as usize).min(count - 1);
        Self {
            item: item.to_owned(),
            count,
            chapter,
            target: Some(Target::Share(place.max(0.0).fract())),
            offset: 0,
            page: 0,
            pages: Pages::One,
            scroll: 0.0,
            pick: None,
            chapters: HashMap::new(),
            asked: HashSet::new(),
            laid: None,
            view: Rect::default(),
            sheets: Vec::new(),
            marks: Vec::new(),
            marked: None,
        }
    }

    pub fn words(&self) -> Option<&Arc<Chapter>> {
        self.chapters.get(&self.chapter)?.as_ref().ok()
    }

    fn laid(&self) -> Option<&Arc<Laid>> {
        self.laid.as_ref().filter(|(chapter, ..)| *chapter == self.chapter).map(|(.., laid)| laid)
    }

    /// The chapters to have: this one, the next and the one before. The rest are let go.
    pub fn wanted(&mut self) -> Vec<usize> {
        let near = [Some(self.chapter), self.chapter.checked_add(1), self.chapter.checked_sub(1)];
        let near: Vec<usize> = near.into_iter().flatten().filter(|chapter| *chapter < self.count).collect();
        self.chapters.retain(|chapter, _| near.contains(chapter));
        let new: Vec<usize> = near
            .into_iter()
            .filter(|chapter| !self.chapters.contains_key(chapter) && !self.asked.contains(chapter))
            .collect();
        self.asked.extend(&new);
        new
    }

    /// The chapter and how far into its text the page is.
    pub fn locator(&self) -> Option<f64> {
        if self.target.is_some() {
            return None;
        }
        let length = self.words()?.words.text.len().max(1);
        Some(self.chapter as f64 + (self.offset as f64 / length as f64).min(0.9999))
    }

    /// How far into the whole book it is, by how long the chapters are.
    pub fn far(&self, words: &[u64]) -> f64 {
        let place = self.locator().unwrap_or(self.chapter as f64);
        if self.at_end() {
            return 1.0;
        }
        let all: u64 = words.iter().sum();
        if words.len() != self.count || all == 0 {
            return place / self.count as f64;
        }
        let before: u64 = words[..self.chapter].iter().sum();
        (before as f64 + words[self.chapter] as f64 * place.fract()) / all as f64
    }

    /// Goes to a share of the whole book.
    pub fn go_far(&mut self, share: f64, words: &[u64]) {
        let all: u64 = words.iter().sum();
        let share = share.clamp(0.0, 1.0);
        if words.len() != self.count || all == 0 {
            let place = share * self.count as f64;
            let chapter = (place as usize).min(self.count - 1);
            return self.go(chapter, Target::Share((place - chapter as f64).min(0.9999)));
        }
        let mut left = share * all as f64;
        for (chapter, &long) in words.iter().enumerate() {
            if left < long as f64 || chapter + 1 == self.count {
                return self.go(chapter, Target::Share((left / (long as f64).max(1.0)).min(0.9999)));
            }
            left -= long as f64;
        }
    }

    pub fn go(&mut self, chapter: usize, target: Target) {
        self.chapter = chapter.min(self.count - 1);
        self.target = Some(target);
        self.pick = None;
        // One that didn't come is asked for again.
        if self.chapters.get(&self.chapter).is_some_and(Result::is_err) {
            self.chapters.remove(&self.chapter);
        }
    }

    /// The pages on the screen, of how many, once they are known.
    pub fn numbers(&self) -> Option<(usize, usize)> {
        let laid = self.laid()?;
        (self.pages != Pages::Scroll).then(|| (self.page + 1, laid.pages.len()))
    }

    pub fn at_end(&self) -> bool {
        let Some(laid) = self.laid().filter(|_| self.target.is_none() && self.chapter + 1 == self.count) else {
            return false;
        };
        match self.pages {
            Pages::Scroll => self.scroll + self.view.h >= self.long(laid) - 2.0,
            Pages::One => self.page + 1 >= laid.pages.len(),
            Pages::Two => self.page + 2 >= laid.pages.len(),
        }
    }

    pub fn at_start(&self) -> bool {
        self.chapter == 0 && self.target.is_none() && self.page == 0 && self.scroll <= 0.0
    }

    /// How long the page that scrolls is, with the room above and below the words.
    fn long(&self, laid: &Laid) -> f32 {
        laid.height + self.view.h * 0.3
    }

    /// Turns to the next page, or the one before. `false` when there is none.
    pub fn turn(&mut self, on: bool) -> bool {
        self.pick = None;
        if self.pages == Pages::Scroll {
            return self.scroll_by(if on { 0.88 } else { -0.88 } * self.view.h);
        }
        let Some(laid) = self.laid().cloned().filter(|_| self.target.is_none()) else {
            return self.turn_chapter(on);
        };
        let step = if self.pages == Pages::Two { 2 } else { 1 };
        let next = if on { Some(self.page + step) } else { self.page.checked_sub(step) };
        match next.filter(|page| *page < laid.pages.len()) {
            Some(page) => {
                (self.page, self.offset) = (page, laid.pages[page].start);
                true
            }
            None => self.turn_chapter(on),
        }
    }

    pub fn scroll_by(&mut self, by: f32) -> bool {
        let Some(laid) = self.laid().cloned().filter(|_| self.target.is_none()) else { return self.turn_chapter(by > 0.0) };
        let most = (self.long(&laid) - self.view.h).max(0.0);
        let to = (self.scroll + by).clamp(0.0, most);
        if (to - self.scroll).abs() < 1.0 {
            return self.turn_chapter(by > 0.0);
        }
        self.scrolled(to);
        true
    }

    /// The page scrolled to a height.
    pub fn scrolled(&mut self, to: f32) {
        self.scroll = to;
        if let Some(laid) = self.laid().filter(|_| self.target.is_none()) {
            self.offset = laid.at_y(to);
        }
    }

    pub fn turn_chapter(&mut self, on: bool) -> bool {
        let next = if on { Some(self.chapter + 1) } else { self.chapter.checked_sub(1) };
        let Some(next) = next.filter(|next| *next < self.count) else { return false };
        self.go(next, if on { Target::Offset(0) } else { Target::End });
        true
    }

    /// Whether a place is on the screen.
    pub fn shows(&self, chapter: usize, place: f64) -> bool {
        let (Some(words), true) = (self.words(), chapter == self.chapter && self.target.is_none()) else { return false };
        let at = (place.fract() * words.words.text.len() as f64).round() as usize;
        self.seen().is_some_and(|seen| seen.contains(&at) || seen.start == at)
    }

    /// The part of the chapter's text that is on the screen.
    fn seen(&self) -> Option<Range<usize>> {
        let laid = self.laid()?;
        let first = laid.rows.get(self.sheets.first()?.rows.start)?;
        let last = laid.rows.get(self.sheets.last()?.rows.end.checked_sub(1)?)?;
        Some(first.range.start..last.range.end)
    }

    /// The first words on the screen, for a bookmark's name.
    pub fn first_words(&self) -> String {
        let (Some(chapter), Some(seen)) = (self.words(), self.seen()) else { return String::new() };
        chapter.words.plain(seen).chars().take(120).collect()
    }

    /// What was chosen as a mark, with the words around it to find it again by.
    pub fn chosen(&self) -> Option<Note> {
        let range = self.pick.as_ref()?.range();
        let words = &self.words()?.words;
        let before = text::floor(&words.text, range.start.saturating_sub(40));
        let after = text::floor(&words.text, range.end + 40);
        let length = words.text.len().max(1) as f64;
        Some(Note {
            kind: "highlight".into(),
            chapter: self.chapter,
            pos: self.chapter as f64 + (range.start as f64 / length).min(0.9999),
            quote: words.plain(range.clone()),
            prefix: words.plain(before..range.start),
            suffix: words.plain(range.end..after),
            color: "yellow".into(),
            ..Note::default()
        })
    }

    fn rows_seen<'a>(&'a self, laid: &'a Laid) -> impl Iterator<Item = (usize, &'a Row, f32, f32)> {
        self.sheets.iter().flat_map(move |sheet| {
            let rows = sheet.rows.clone();
            rows.filter_map(move |at| laid.rows.get(at).map(|row| (at, row, sheet.x, sheet.y + row.y)))
        })
    }

    /// The word at a place of the screen.
    pub fn word_at(&self, x: f32, y: f32) -> Option<Range<usize>> {
        let laid = self.laid()?;
        for (_, row, left, top) in self.rows_seen(laid) {
            let Drawn::Words { words, .. } = &row.drawn else { continue };
            if y < top || y >= top + row.height {
                continue;
            }
            let reach = |word: &&witty_paint::flow::Word| {
                x >= left + word.x - 3.0 && x <= left + word.x + word.width + 3.0
            };
            if let Some(word) = words.iter().find(reach) {
                return Some(word.range.clone());
            }
        }
        None
    }

    /// The link at a place of the screen.
    pub fn link_at(&self, x: f32, y: f32) -> Option<String> {
        let laid = self.laid()?;
        for (_, row, left, top) in self.rows_seen(laid) {
            let Drawn::Words { bits, .. } = &row.drawn else { continue };
            // A note's number is small: a little beside it counts.
            if y < top - 4.0 || y >= top + row.height + 4.0 {
                continue;
            }
            let reach = |bit: &&lay::Bit| {
                bit.link.is_some() && x >= left + bit.x - 8.0 && x <= left + bit.x + bit.width + 8.0
            };
            if let Some(link) = bits.iter().find(reach).and_then(|bit| laid.links.get(bit.link?)) {
                return Some(link.clone());
            }
        }
        None
    }

    /// The button at the foot of a chapter that scrolls is at a height of the screen.
    pub fn onward_at(&self, y: f32) -> bool {
        let Some(laid) = self.laid().filter(|_| self.pages == Pages::Scroll && self.chapter + 1 < self.count) else {
            return false;
        };
        let size = self.laid.as_ref().map_or(16.0, |(_, look, _)| look.size);
        let top = self.view.y - self.scroll + laid.height + size * 2.5;
        (top..top + size * 2.6).contains(&y)
    }

    /// The note of the mark at a word.
    pub fn mark_at(&self, word: &Range<usize>) -> Option<i64> {
        self.marks.iter().find(|(range, _)| range.start < word.end && word.start < range.end).map(|(_, id)| *id)
    }

    /// Starts choosing words, at the first one on the screen.
    pub fn start_pick(&mut self) -> bool {
        let first = self.laid().and_then(|laid| {
            self.rows_seen(laid).find_map(|(_, row, ..)| match &row.drawn {
                Drawn::Words { words, .. } => words.first().map(|word| word.range.clone()),
                _ => None,
            })
        });
        self.pick = first.map(|word| Pick { from: word.clone(), to: word, fixed: false });
        self.pick.is_some()
    }

    /// Moves the end that is being chosen by a word along the line, or by a line.
    pub fn move_pick(&mut self, words_on: i32, lines_on: i32) {
        let (Some(laid), Some(pick)) = (self.laid(), &self.pick) else { return };
        let lines: Vec<(f32, Vec<(f32, Range<usize>)>)> = self
            .rows_seen(laid)
            .filter_map(|(_, row, x, _)| match &row.drawn {
                Drawn::Words { words, .. } if !words.is_empty() => {
                    Some((x, words.iter().map(|word| (x + word.x + word.width / 2.0, word.range.clone())).collect()))
                }
                _ => None,
            })
            .collect();
        let here = lines.iter().enumerate().find_map(|(line, (_, words))| {
            words.iter().position(|(_, word)| *word == pick.to).map(|word| (line, word))
        });
        let Some((line, word)) = here else { return };
        let to = if lines_on == 0 {
            let all: Vec<&Range<usize>> = lines.iter().flat_map(|(_, words)| words).map(|(_, word)| word).collect();
            let at = all.iter().position(|word| **word == pick.to).unwrap_or(0) as i32 + words_on;
            all.get(at.clamp(0, all.len() as i32 - 1) as usize).map(|word| (*word).clone())
        } else {
            let along = lines[line].1[word].0;
            let next = (line as i32 + lines_on).clamp(0, lines.len() as i32 - 1) as usize;
            let near = lines[next].1.iter().min_by(|a, b| (a.0 - along).abs().total_cmp(&(b.0 - along).abs()));
            near.map(|(_, word)| word.clone())
        };
        if let (Some(to), Some(pick)) = (to, &mut self.pick) {
            pick.to = to.clone();
            if !pick.fixed {
                pick.from = to;
            }
        }
    }

    /// Lays out what is to be shown, if it isn't yet, and finds the place that was asked for.
    fn settle(&mut self, look: &Look, notes: &[Note], text: &mut Text) -> Option<Arc<Laid>> {
        let chapter = Arc::clone(self.words()?);
        let same = self.laid.as_ref().is_some_and(|(at, before, _)| *at == self.chapter && before == look);
        if !same {
            let laid = Arc::new(lay(&chapter.words, &chapter.sizes, look, text));
            self.laid = Some((self.chapter, look.clone(), laid));
            // The same words stay on the screen when the letters change.
            self.target.get_or_insert(Target::Offset(self.offset));
        }
        let laid = Arc::clone(self.laid()?);
        if let Some(target) = self.target.take() {
            let words = &chapter.words;
            let at = match target {
                Target::Offset(at) => at,
                Target::Share(share) => text::floor(&words.text, (share * words.text.len() as f64).round() as usize),
                Target::End => usize::MAX,
                Target::Anchor(name) => words.anchors.get(&name).copied().unwrap_or(0),
                Target::Quote { quote, prefix } => words.find(&quote, &prefix).map_or(0, |range| range.start),
            };
            if self.pages == Pages::Scroll {
                let most = (self.long(&laid) - self.view.h).max(0.0);
                self.scroll = if at == usize::MAX { most } else { laid.y_of(at).min(most) };
                if at == 0 {
                    self.scroll = 0.0;
                }
                self.offset = if at == usize::MAX { laid.at_y(self.scroll) } else { at };
                self.page = 0;
            } else {
                self.page = if at == usize::MAX { laid.pages.len() - 1 } else { laid.page_of(at) };
                self.scroll = 0.0;
                if self.pages == Pages::Two {
                    self.page &= !1;
                }
                self.offset = laid.pages[self.page].start;
            }
        }
        // Where the marks are is looked for once for a chapter and its notes.
        let same = self.marked.as_ref().is_some_and(|(at, before)| *at == self.chapter && before == notes);
        if !same {
            self.marks = notes
                .iter()
                .filter(|note| note.kind == "highlight" && note.chapter == self.chapter)
                .filter_map(|note| Some((chapter.words.find(&note.quote, &note.prefix)?, note.id)))
                .collect();
            self.marked = Some((self.chapter, notes.to_vec()));
        }
        Some(laid)
    }
}

fn number(values: &Map<String, Value>, name: &str, usual: f64, low: f64, high: f64) -> f32 {
    values.get(name).and_then(Value::as_f64).unwrap_or(usual).clamp(low, high) as f32
}

pub fn word<'a>(values: &'a Map<String, Value>, name: &str, usual: &'a str) -> &'a str {
    values.get(name).and_then(Value::as_str).unwrap_or(usual)
}

/// The picture an address asks for: which chapter's, by what the chapter calls it.
pub fn asked(url: &str) -> Option<(usize, &str)> {
    let (_, rest) = url.strip_prefix(LOCAL)?.split_once('/')?;
    let (chapter, src) = rest.strip_prefix("part/")?.split_once('/')?;
    Some((chapter.parse().ok()?, src))
}

/// Draws the book.
#[expect(clippy::too_many_arguments, reason = "what a page is drawn from")]
pub fn scene(
    book: &mut Book,
    viewport: &Viewport,
    theme: &Theme,
    title: &str,
    values: &Map<String, Value>,
    notes: &[Note],
    bare: bool,
    text: &mut Text,
) -> Scene {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let paper = Paper::of(word(values, "pageColour", "dark"));
    let mut scene = Scene::new("Book", viewport.size, theme);
    scene.background = paper.ground;

    // How it is set.
    let size = if viewport.tv { 30.0 } else { 18.0 } * number(values, "textSize", 100.0, 60.0, 250.0) / 100.0;
    let margin = (width * (0.02 + 0.018 * number(values, "margins", 2.0, 0.0, 6.0))).max(16.0);
    let room = width - insets.left - insets.right - margin * 2.0;
    book.pages = match word(values, "layout", "auto") {
        "scroll" => Pages::Scroll,
        "single" => Pages::One,
        "book" if room > size * 24.0 => Pages::Two,
        "auto" if width > height && room > size * 56.0 => Pages::Two,
        _ => Pages::One,
    };
    let gap = size * 3.0;
    let column = match book.pages {
        Pages::Two => ((room - gap) / 2.0).min(size * 40.0),
        _ => room.min(size * 40.0),
    };
    let top = insets.top + size * 1.4;
    let foot = insets.bottom + 34.0;
    let font = word(values, "font", "publisher");
    let look = Look {
        page: (column.max(60.0).round(), (height - top - foot).max(size * 3.0).round()),
        size,
        line: number(values, "lineSpacing", 155.0, 110.0, 220.0) / 100.0,
        family: match font {
            "sans" | "readable" => Family::Body,
            "mono" => Family::Mono,
            _ => Family::Serif,
        },
        weight: if font == "readable" { 500 } else { 400 },
        publisher: font == "publisher",
        justify: values.get("justify").and_then(Value::as_bool).unwrap_or(true),
    };
    let scrolls = book.pages == Pages::Scroll;
    let left = match book.pages {
        Pages::Two => insets.left + margin + (room - column * 2.0 - gap) / 2.0,
        _ => insets.left + margin + (room - column) / 2.0,
    };
    book.view = if scrolls {
        Rect::new(0.0, insets.top, width, height - insets.top - insets.bottom)
    } else {
        Rect::new(left, top, look.page.0, look.page.1)
    };

    let Some(laid) = book.settle(&look, notes, text) else {
        let (words, role) = match book.chapters.get(&book.chapter) {
            Some(Err(words)) => (words.clone(), Role::Alert),
            _ => ("Opening…".to_owned(), Role::Status),
        };
        super::page_node(&mut scene, viewport, "Page", bare);
        let style = TextStyle::new(super::letters(viewport), paper.faint).centered().lines(5);
        let at = Rect::new(left, height * 0.42, look.page.0, size * 6.0);
        scene.push("reader/words", at, None, Paint::Text { text: words.clone(), style }).access =
            Some(Access::new(role, words));
        return scene;
    };
    let chapter = Arc::clone(book.words().expect("a chapter that is laid out is here"));

    let mut scroller = None;
    book.sheets.clear();
    if scrolls {
        // The rows a screen above and two below are drawn: past them the scene is asked for again.
        let (from, to) = (book.scroll - book.view.h, book.scroll + book.view.h * 2.0);
        let first = laid.rows.partition_point(|row| row.y + row.height + size < from);
        let last = laid.rows.partition_point(|row| row.y + size < to);
        scene.scrollers.push(Scroller {
            id: NodeId::of("reader/scroll"),
            parent: None,
            viewport: book.view,
            axis: Axis::Vertical,
            content: book.long(&laid),
            offset: book.scroll,
            margin: 0.0,
            reversed: false,
            covers: ((book.scroll - book.view.h * 0.8).max(0.0), book.scroll + book.view.h * 0.8),
        });
        scroller = Some(0);
        draw(&mut scene, book, &chapter, &laid, first..last.max(first), (left, size), scroller, &paper, notes);
        let sheet = Sheet { x: left, y: book.view.y + size - book.scroll, rows: first..last.max(first) };
        book.sheets.push(sheet);
        if book.chapter + 1 < book.count {
            let rect = Rect::new(left, laid.height + size * 2.5, look.page.0, size * 2.6);
            let node = scene.push(
                "reader/onward",
                rect,
                scroller,
                Paint::Box { fill: Fill::Solid(paper.faint.with_opacity(0.2)), radius: size * 0.5, border: None },
            );
            node.access = Some(Access::new(Role::Button, "Next chapter"));
            let words = Rect::new(rect.x, rect.y + size * 0.6, rect.w, size * 1.4);
            let style = TextStyle::new(size * 0.9, paper.ink).centered();
            scene.push("reader/onward/words", words, scroller, Paint::Text { text: "Next chapter".into(), style });
        }
    } else {
        let columns = if book.pages == Pages::Two { 2 } else { 1 };
        for column in 0..columns {
            let Some(page) = laid.pages.get(book.page + column) else { break };
            let x = left + column as f32 * (look.page.0 + gap);
            draw(&mut scene, book, &chapter, &laid, page.rows.clone(), (x, top - page.top), None, &paper, notes);
            book.sheets.push(Sheet { x, y: top - page.top, rows: page.rows.clone() });
        }
        if columns == 2 {
            let line = Rect::new(width / 2.0, top, 1.0, look.page.1);
            let fill = Fill::Solid(paper.faint.with_opacity(0.25));
            scene.push("reader/fold", line, None, Paint::Box { fill, radius: 0.0, border: None });
        }
        let style = TextStyle::new(if viewport.tv { 20.0 } else { 12.0 }, paper.faint).centered();
        let at = Rect::new(left, height - foot + 8.0, width - left * 2.0, style.size * 1.4);
        let words = match laid.pages.len() - (book.page + 1).min(laid.pages.len()) {
            0 => title.to_owned(),
            1 => format!("{title} · 1 page left"),
            more => format!("{title} · {more} pages left"),
        };
        scene.push("reader/number", at, None, Paint::Text { text: words, style });
    }
    // Over the words, so that a press anywhere is the page's.
    let words = match book.numbers() {
        Some((page, of)) => format!("Page {page} of {of} in {title}. Arrows turn pages, and OK opens the menu."),
        None => format!("{title}. Arrows scroll, and OK opens the menu."),
    };
    super::page_node(&mut scene, viewport, &words, bare);
    scene
}

/// Draws rows from a page's origin.
#[expect(clippy::too_many_arguments, reason = "what a page is drawn from")]
fn draw(
    scene: &mut Scene,
    book: &Book,
    chapter: &Chapter,
    laid: &Laid,
    rows: Range<usize>,
    (x, y): (f32, f32),
    scroller: Option<usize>,
    paper: &Paper,
    notes: &[Note],
) {
    let solid = |color, radius| Paint::Box { fill: Fill::Solid(color), radius, border: None };
    let picked = book.pick.as_ref().map(Pick::range);
    let mut said: Option<usize> = None;
    for at in rows.clone() {
        let Some(row) = laid.rows.get(at) else { break };
        let top = y + row.y;
        match &row.drawn {
            Drawn::Rule { x: left, width } => {
                let rect = Rect::new(x + left, top + row.height / 2.0, *width, 1.0);
                scene.push(&format!("reader/{at}"), rect, scroller, solid(paper.faint, 0.0));
            }
            Drawn::Picture { x: left, width, height, src, alt } => {
                let rect = Rect::new(x + left, top, *width, *height);
                let key = format!("reader/{at}");
                if chapter.sizes.contains_key(src) {
                    let url = format!("{LOCAL}{}/part/{}/{src}", book.item, book.chapter);
                    let placeholder = paper.faint.with_opacity(0.15);
                    let paint = Paint::Image { url, fill: false, radius: 0.0, placeholder };
                    scene.push(&key, rect, scroller, paint);
                } else {
                    let words = if alt.is_empty() { "A picture that can't be shown here" } else { alt.as_str() };
                    let style = TextStyle { italic: true, ..TextStyle::new(16.0, paper.faint) }.centered().lines(3);
                    scene.push(&key, rect, scroller, Paint::Text { text: words.into(), style });
                }
                if let Some(node) = scene.nodes.last_mut() {
                    node.access = Some(Access::new(Role::Image, if alt.is_empty() { "Picture" } else { alt.as_str() }));
                }
            }
            Drawn::Words { bits, words } => {
                let mut shade = |range: &Range<usize>, color, name: &str| {
                    let inside = words.iter().filter(|word| word.range.start < range.end && range.start < word.range.end);
                    let (mut from, mut to) = (f32::MAX, f32::MIN);
                    for word in inside {
                        (from, to) = (from.min(word.x), to.max(word.x + word.width));
                    }
                    if to > from {
                        let rect = Rect::new(x + from - 1.0, top + 1.0, to - from + 2.0, row.height - 2.0);
                        scene.push(&format!("reader/{at}/{name}"), rect, scroller, solid(color, 3.0));
                    }
                };
                for (number, (range, id)) in book.marks.iter().enumerate() {
                    let color = notes.iter().find(|note| note.id == *id).map_or("", |note| note.color.as_str());
                    shade(range, paper.mark(color), &format!("mark{number}"));
                }
                if let Some(picked) = &picked {
                    shade(picked, paper.link.with_opacity(0.4), "pick");
                }
                for (number, bit) in bits.iter().enumerate() {
                    let color = if bit.link.is_some() { paper.link } else { paper.ink };
                    let style = TextStyle { color, ..bit.style };
                    let words = bit.own.as_deref().unwrap_or_else(|| &chapter.words.text[bit.range.clone()]);
                    // A little wider than the letters, so that rounding never cuts the last one.
                    let rect = Rect::new(x + bit.x, top + bit.y, bit.width + style.size, style.line);
                    let key = format!("reader/{at}/{number}");
                    scene.push(&key, rect, scroller, Paint::Text { text: words.into(), style });
                    let line = |down: f32| Rect::new(x + bit.x, top + bit.y + down, bit.width, (style.size / 16.0).max(1.0));
                    if bit.underline {
                        let rect = line(style.line * 0.5 + style.size * 0.44);
                        scene.push(&format!("{key}/under"), rect, scroller, solid(color, 0.0));
                    }
                    if bit.strike {
                        let rect = line(style.line * 0.5 + style.size * 0.06);
                        scene.push(&format!("{key}/strike"), rect, scroller, solid(color, 0.0));
                    }
                }
                // A paragraph is read as one, however many lines it has here.
                if said != Some(row.block) {
                    said = Some(row.block);
                    let last = (at..rows.end)
                        .take_while(|next| laid.rows.get(*next).is_some_and(|next| next.block == row.block))
                        .last()
                        .unwrap_or(at);
                    let bottom = y + laid.rows[last].y + laid.rows[last].height;
                    let words = chapter.words.plain(row.range.start..laid.rows[last].range.end);
                    if !words.is_empty() {
                        let rect = Rect::new(x, top, laid_width(laid, at), bottom - top);
                        let node = scene.push(&format!("reader/{at}/said"), rect, scroller, Paint::None);
                        let heading = matches!(&chapter.words.blocks[row.block].kind, text::Kind::Words { heading, .. } if *heading > 0);
                        node.access = Some(Access::new(if heading { Role::Heading } else { Role::Text }, words));
                    }
                }
            }
        }
    }
}

/// How far to the right a row's words go.
fn laid_width(laid: &Laid, at: usize) -> f32 {
    match &laid.rows[at].drawn {
        Drawn::Words { words, .. } => words.iter().map(|word| word.x + word.width).fold(1.0, f32::max),
        _ => 1.0,
    }
}

/// The page's own actions in the panel for its looks.
pub fn looks(values: &Map<String, Value>) -> Vec<super::sheet::Line> {
    use super::sheet::Line;
    let chips = |label: &str, name: &str, usual: &str, options: &[(&str, &str)]| Line::Chips {
        label: label.into(),
        options: options
            .iter()
            .map(|(value, words)| {
                ((*words).to_owned(), format!("set/{name}/{value}"), word(values, name, usual) == *value)
            })
            .collect(),
    };
    let step = |label: &str, name: &str, usual: f64, low: f64, high: f64, by: f64, unit: &str| {
        let now = f64::from(number(values, name, usual, low, high));
        Line::Step {
            label: label.into(),
            value: format!("{now:.0}{unit}"),
            less: format!("number/{name}/{:.0}", (now - by).max(low)),
            more: format!("number/{name}/{:.0}", (now + by).min(high)),
        }
    };
    let justify = values.get("justify").and_then(Value::as_bool).unwrap_or(true);
    vec![
        chips("Paper", "pageColour", "dark", &[("light", "Light"), ("sepia", "Sepia"), ("dark", "Dark"), ("black", "Black")]),
        chips(
            "Pages",
            "layout",
            "auto",
            &[("auto", "Automatic"), ("single", "One"), ("book", "Two"), ("scroll", "Scroll")],
        ),
        chips(
            "Typeface",
            "font",
            "publisher",
            &[
                ("publisher", "The book's"),
                ("serif", "Serif"),
                ("sans", "Sans"),
                ("readable", "Easy to read"),
                ("mono", "Typewriter"),
            ],
        ),
        step("Text size", "textSize", 100.0, 60.0, 250.0, 10.0, "%"),
        step("Line spacing", "lineSpacing", 155.0, 110.0, 220.0, 10.0, "%"),
        step("Margins", "margins", 2.0, 0.0, 6.0, 1.0, ""),
        Line::Chips {
            label: "Line ends".into(),
            options: vec![
                ("Straight".into(), "switch/justify/on".into(), justify),
                ("Ragged".into(), "switch/justify/off".into(), !justify),
            ],
        },
        step("Brightness", "brightness", 100.0, 35.0, 100.0, 5.0, "%"),
        step("Warmth", "warmth", 0.0, 0.0, 100.0, 10.0, "%"),
    ]
}

/// What the menu's buttons for the chapters do.
pub const STEPS: [(&str, &str); 2] = [("chapter-back", "Previous chapter"), ("chapter-on", "Next chapter")];

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        let mut book = Book::open("7", 2, 0.0);
        for chapter in 0..2 {
            let html = "<p>The lamp was lit and the sea was quiet that night by the made-up shore.</p>".repeat(60);
            let words = Words::read(&html);
            let chapter_here = Chapter { words, sizes: HashMap::new(), pictures: HashMap::new() };
            book.chapters.insert(chapter, Ok(Arc::new(chapter_here)));
        }
        book
    }

    fn drawn(book: &mut Book, values: &Map<String, Value>) -> Scene {
        let viewport = Viewport {
            size: (400.0, 700.0),
            scale: 1.0,
            insets: Default::default(),
            tv: false,
            comfort: Default::default(),
        };
        scene(book, &viewport, &Theme::default(), "One", values, &[], true, &mut Text::default())
    }

    #[test]
    fn pages_turn_through_a_chapter_and_into_the_next_and_back() {
        let mut book = book();
        drawn(&mut book, &Map::new());
        let (page, of) = book.numbers().unwrap();
        assert!(page == 1 && of > 2 && book.at_start());
        assert!(!book.turn(false), "there is nothing before the first page");
        for _ in 0..of {
            assert!(book.turn(true));
        }
        assert_eq!(book.chapter, 1);
        drawn(&mut book, &Map::new());
        assert!(book.turn(false));
        drawn(&mut book, &Map::new());
        assert_eq!((book.chapter, book.page), (0, of - 1));
    }

    #[test]
    fn the_same_words_stay_when_the_letters_grow() {
        let mut book = book();
        drawn(&mut book, &Map::new());
        book.turn(true);
        book.turn(true);
        let place = book.offset;
        let bigger = serde_json::json!({"textSize": 160}).as_object().cloned().unwrap();
        drawn(&mut book, &bigger);
        let laid = book.laid().unwrap();
        let next = laid.pages.get(book.page + 1).map_or(usize::MAX, |page| page.start);
        assert!((book.offset..next).contains(&place));
    }

    #[test]
    fn chosen_words_make_a_mark_that_is_found_again() {
        let mut book = book();
        drawn(&mut book, &Map::new());
        assert!(book.start_pick());
        book.move_pick(1, 0);
        book.pick.as_mut().unwrap().fixed = true;
        book.move_pick(2, 0);
        let note = book.chosen().unwrap();
        assert_eq!(note.quote, "lamp was lit");
        let words = &book.words().unwrap().words;
        assert_eq!(words.find(&note.quote, &note.prefix), Some(book.pick.as_ref().unwrap().range()));
    }
}
