//! The comic reader, which also shows a PDF: page pictures one at a time, two beside each other as in the hand, or as
//! one long strip; read from the left or from the right; fitted to the height or the width; zoomed and panned.

use std::collections::HashSet;
use std::ops::Range;

use serde_json::{Map, Value, json};
use witty_scene::{Access, Axis, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextStyle, Theme};
use witty_shell::Viewport;

use super::book::word;
use super::sheet::Line;
use super::{LOCAL, Paper, Reading, does};

/// The most a page is magnified.
pub const MOST_ZOOM: f32 = 8.0;
/// What one press of zoom does, as a multiple.
pub const ZOOM_STEP: f32 = 1.4;
/// Past this zoom a page is drawn from a sharper picture.
const SHARP_FROM: f32 = 1.4;
/// A page wider than this many times its height is two pages in one, and stands alone.
const WIDE: f32 = 1.15;
/// The shape of a page that hasn't come yet: width by height.
const USUAL: (u32, u32) = (1000, 1450);
/// The highest piece of a long page that is one picture, as a multiple of its width.
const TILE: f32 = 2.0;
/// How many comics' own ways are kept.
const KEPT: usize = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Single,
    Double,
    Strip,
}

pub struct Comic {
    pub item: String,
    /// Each page's own size; 0 by 0 until it is known.
    pub sizes: Vec<(u32, u32)>,
    pub failed: HashSet<usize>,
    pub asked: HashSet<usize>,
    pub page: usize,
    pub mode: Mode,
    pub right_to_left: bool,
    pub fit_width: bool,
    pub zoom: f32,
    pan: (f32, f32),
    /// The pan is to start where reading does: the top, at the side the page is read from.
    fresh: bool,
    /// How far into the page the top of the screen is, in a strip.
    into: f32,
    /// The size of the screen the pages are on.
    view: (f32, f32),
}

impl Comic {
    pub fn open(
        item: &str,
        reading: &Reading,
        sizes: Vec<(u32, u32)>,
        place: f64,
        values: &Map<String, Value>,
        usual: &Map<String, Value>,
    ) -> Self {
        // The person's own choice for this comic, then how it says it is read, then how they like comics.
        let own = values.get("books").and_then(|books| books.get(item)).and_then(Value::as_object);
        let own = |name: &str| own.and_then(|own| own.get(name)).and_then(Value::as_str);
        let said = reading.direction.as_deref();
        let mode = own("mode").or((said == Some("webtoon")).then_some("strip")).unwrap_or(word(usual, "layout", "single"));
        let dir = own("dir").or(said.filter(|said| *said != "webtoon")).unwrap_or(word(usual, "direction", "ltr"));
        let fit = own("fit").unwrap_or(word(usual, "fit", "height"));
        let last = sizes.len().saturating_sub(1);
        Self {
            item: item.to_owned(),
            sizes,
            failed: HashSet::new(),
            asked: HashSet::new(),
            page: (place.max(0.0) as usize).min(last),
            mode: match mode {
                "double" => Mode::Double,
                "strip" | "scroll" | "webtoon" => Mode::Strip,
                _ => Mode::Single,
            },
            right_to_left: dir == "rtl",
            fit_width: fit == "width",
            zoom: 1.0,
            pan: (0.0, 0.0),
            fresh: true,
            into: 0.0,
            view: (1.0, 1.0),
        }
    }

    pub fn count(&self) -> usize {
        self.sizes.len()
    }

    fn size(&self, page: usize) -> (f32, f32) {
        let (w, h) = self.sizes.get(page).copied().filter(|size| size.0 > 0 && size.1 > 0).unwrap_or(USUAL);
        (w as f32, h as f32)
    }

    fn alone(&self, page: usize) -> bool {
        let (w, h) = self.size(page);
        page == 0 || w / h > WIDE
    }

    /// The pages that are on the screen together with one: the cover and a wide page alone, the others by twos.
    pub fn spread(&self, page: usize) -> Range<usize> {
        let count = self.count();
        if self.mode != Mode::Double || self.alone(page) {
            return page..(page + 1).min(count);
        }
        // Twos are counted from the last page before this one that stands alone.
        let from = (0..page).rev().find(|before| self.alone(*before)).map_or(0, |alone| alone + 1);
        let first = page - (page - from) % 2;
        if first + 1 < count && !self.alone(first + 1) { first..first + 2 } else { first..first + 1 }
    }

    pub fn showing(&self) -> Range<usize> {
        self.spread(self.page)
    }

    /// The pages to have ready: those on the screen and the ones that come next.
    pub fn wanted(&mut self) -> Vec<usize> {
        let showing = self.showing();
        let ahead = if self.mode == Mode::Strip { 4 } else { 3 };
        let near = showing.start.saturating_sub(1)..(showing.end + ahead).min(self.count());
        let new: Vec<usize> = near.filter(|page| self.sizes[*page].0 == 0 && !self.asked.contains(page)).collect();
        self.asked.extend(&new);
        new
    }

    pub fn arrived(&mut self, page: usize, size: Option<(u32, u32)>) {
        match (size, self.sizes.get_mut(page)) {
            (Some(size), Some(place)) => *place = size,
            _ => _ = self.failed.insert(page),
        }
    }

    pub fn at_end(&self) -> bool {
        match self.mode {
            Mode::Strip => {
                let end = self.top(self.count());
                self.count() > 0 && self.offset() + self.view.1 >= end - 2.0
            }
            _ => self.showing().end >= self.count(),
        }
    }

    pub fn go(&mut self, page: usize) {
        self.page = page.min(self.count().saturating_sub(1));
        self.into = 0.0;
        self.fit_again();
        // One that didn't come is asked for again.
        for page in self.showing() {
            if self.failed.remove(&page) {
                self.asked.remove(&page);
            }
        }
    }

    pub fn fit_again(&mut self) {
        self.zoom = 1.0;
        self.fresh = true;
    }

    /// Turns to the next pages, or those before. `false` when there are none.
    pub fn turn(&mut self, on: bool) -> bool {
        if self.mode == Mode::Strip {
            return self.scroll_by(if on { 0.85 } else { -0.85 } * self.view.1);
        }
        let showing = self.showing();
        if on {
            if showing.end >= self.count() {
                return false;
            }
            self.go(showing.end);
        } else {
            let Some(before) = showing.start.checked_sub(1) else { return false };
            self.go(self.spread(before).start);
        }
        true
    }

    /// The width of a strip's pages, and how high one is there.
    fn strip(&self) -> f32 {
        let wide = if self.fit_width { self.view.0 } else { self.view.0.min(self.view.1 * 0.9) };
        wide * self.zoom
    }

    fn high(&self, page: usize) -> f32 {
        let (w, h) = self.size(page);
        self.strip() * h / w
    }

    /// Where a page starts in the strip.
    fn top(&self, page: usize) -> f32 {
        (0..page).map(|page| self.high(page)).sum()
    }

    pub fn offset(&self) -> f32 {
        let most = (self.top(self.count()) - self.view.1).max(0.0);
        (self.top(self.page) + self.into * self.high(self.page)).clamp(0.0, most)
    }

    /// The strip scrolled to a height.
    pub fn scrolled(&mut self, to: f32) {
        let mut top = 0.0;
        for page in 0..self.count() {
            let high = self.high(page);
            if to < top + high || page + 1 == self.count() {
                (self.page, self.into) = (page, ((to - top) / high.max(1.0)).clamp(0.0, 1.0));
                return;
            }
            top += high;
        }
    }

    pub fn scroll_by(&mut self, by: f32) -> bool {
        let before = self.offset();
        let most = (self.top(self.count()) - self.view.1).max(0.0);
        let to = (before + by).clamp(0.0, most);
        if (to - before).abs() < 1.0 {
            return false;
        }
        self.scrolled(to);
        true
    }

    /// How large the pages on the screen are, together, as they are fitted and zoomed.
    fn content(&self) -> (f32, f32) {
        let (mut wide, high) = (0.0, 1000.0);
        for page in self.showing() {
            let (w, h) = self.size(page);
            wide += w / h * high;
        }
        let across = self.view.0 / wide;
        let scale = if self.fit_width { across } else { across.min(self.view.1 / high) };
        (wide * scale * self.zoom, high * scale * self.zoom)
    }

    /// How far the middle of the pages can be from the middle of the screen.
    fn reach(&self) -> (f32, f32) {
        let (w, h) = self.content();
        (((w - self.view.0) / 2.0).max(0.0), ((h - self.view.1) / 2.0).max(0.0))
    }

    /// Moves the pages by points. `false` when their edge was there already.
    pub fn pan_by(&mut self, dx: f32, dy: f32) -> bool {
        if self.mode == Mode::Strip {
            let most = ((self.strip() - self.view.0) / 2.0).max(0.0);
            let to = (self.pan.0 + dx).clamp(-most, most);
            let along = (to - self.pan.0).abs() > 0.5;
            self.pan.0 = to;
            return dy != 0.0 && self.scroll_by(-dy) || along;
        }
        self.settle();
        let (x, y) = self.reach();
        let to = ((self.pan.0 + dx).clamp(-x, x), (self.pan.1 + dy).clamp(-y, y));
        let moved = (to.0 - self.pan.0).abs() > 0.5 || (to.1 - self.pan.1).abs() > 0.5;
        self.pan = to;
        moved
    }

    /// Zooms by a multiple, and keeps what is at a place of the screen there.
    pub fn zoom_by(&mut self, by: f32, at: Option<(f32, f32)>) {
        self.settle();
        let before = self.zoom;
        self.zoom = (self.zoom * by).clamp(1.0, MOST_ZOOM);
        let by = self.zoom / before;
        let middle = (self.view.0 / 2.0, self.view.1 / 2.0);
        let (x, y) = at.unwrap_or(middle);
        let (x, y) = (x - middle.0, y - middle.1);
        self.pan = (x - (x - self.pan.0) * by, y - (y - self.pan.1) * by);
        if self.mode == Mode::Strip {
            self.pan.1 = 0.0;
        }
        self.pan_by(0.0, 0.0);
    }

    fn settle(&mut self) {
        if std::mem::take(&mut self.fresh) {
            let (x, y) = self.reach();
            self.pan = (if self.right_to_left { -x } else { x }, y);
        }
    }

    /// An arrow: pans what is larger than the screen, and turns the page at its edge. `None` when there is no more.
    pub fn arrow(&mut self, dx: i32, dy: i32) -> Option<()> {
        if self.mode == Mode::Strip {
            let by = self.view.1 * 0.3;
            let moved = if dx != 0 && self.zoom > 1.0 {
                self.pan_by(-dx as f32 * self.view.0 * 0.25, 0.0)
            } else {
                self.scroll_by((dx + dy) as f32 * if dx != 0 { self.view.1 * 0.85 } else { by })
            };
            return moved.then_some(());
        }
        let step = (self.view.0 * 0.3, self.view.1 * 0.3);
        if self.pan_by(-dx as f32 * step.0, -dy as f32 * step.1) {
            return Some(());
        }
        let on = if dx != 0 { (dx > 0) != self.right_to_left } else { dy > 0 };
        self.turn(on).then_some(())
    }

    /// Where the person is, in words.
    pub fn words(&self) -> String {
        let showing = self.showing();
        match self.mode == Mode::Double && showing.len() == 2 {
            true => format!("Pages {} and {} of {}", showing.start + 1, showing.end, self.count()),
            false => format!("Page {} of {}", self.page + 1, self.count()),
        }
    }

    pub fn far(&self) -> f64 {
        if self.at_end() { 1.0 } else { self.page as f64 / self.count().max(2).saturating_sub(1) as f64 }
    }

    /// Keeps how this comic is read among the person's settings, with the ones read last.
    pub fn keep(&self, values: &mut Map<String, Value>, now: u64) {
        let books = values.entry("books").or_insert_with(|| json!({}));
        if !books.is_object() {
            *books = json!({});
        }
        let Some(books) = books.as_object_mut() else { return };
        let mode = match self.mode {
            Mode::Single => "single",
            Mode::Double => "double",
            Mode::Strip => "strip",
        };
        let dir = if self.right_to_left { "rtl" } else { "ltr" };
        let fit = if self.fit_width { "width" } else { "height" };
        books.insert(self.item.clone(), json!({"mode": mode, "dir": dir, "fit": fit, "at": now}));
        while books.len() > KEPT {
            let at = |book: &Value| book.get("at").and_then(Value::as_u64).unwrap_or(0);
            let Some(oldest) = books.iter().min_by_key(|(_, book)| at(book)).map(|(key, _)| key.clone()) else { break };
            books.remove(&oldest);
        }
    }
}

/// The address of a page's picture: which page, which piece of how many, and how sharp.
fn address(item: &str, page: usize, piece: usize, of: usize, sharp: bool) -> String {
    format!("{LOCAL}{item}/page/{page}/{piece}/{of}/{}", u8::from(sharp))
}

/// What an address asks for: the page, and the piece of how many. A small picture is the whole page.
pub fn asked(url: &str) -> Option<(usize, usize, usize)> {
    let (_, rest) = url.strip_prefix(LOCAL)?.split_once('/')?;
    if let Some(page) = rest.strip_prefix("thumb/") {
        return Some((page.parse().ok()?, 0, 1));
    }
    let mut parts = rest.strip_prefix("page/")?.split('/').map(str::parse::<usize>);
    let (page, piece, of) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    (piece < of).then_some((page, piece, of))
}

const BLACK: Rgba = Rgba([0, 0, 0, 255]);

/// Draws the pages.
pub fn scene(comic: &mut Comic, viewport: &Viewport, theme: &Theme, title: &str, bare: bool) -> Scene {
    let mut scene = Scene::new("Comic", viewport.size, theme);
    scene.background = BLACK;
    let paper = Paper::of("black");
    if comic.view != viewport.size {
        comic.view = viewport.size;
        comic.fresh = true;
    }
    comic.settle();
    comic.pan_by(0.0, 0.0);
    let (width, height) = viewport.size;
    let sharp = comic.zoom > SHARP_FROM;
    let place = |scene: &mut Scene, page: usize, rect: Rect, scroller: Option<usize>| {
        let known = comic.sizes[page].0 > 0;
        if !known {
            let words = if comic.failed.contains(&page) { "This page can't be shown." } else { "Loading…" };
            let style = TextStyle::new(super::letters(viewport), paper.faint).centered();
            let at = Rect::new(rect.x, rect.y + rect.h * 0.45, rect.w, style.size * 1.4);
            scene.push(&format!("reader/page{page}/words"), at, scroller, Paint::Text { text: words.into(), style });
            return;
        }
        let pieces = ((rect.h / rect.w.max(1.0) / TILE).ceil() as usize).max(1);
        let high = rect.h / pieces as f32;
        for piece in 0..pieces {
            let at = Rect::new(rect.x, rect.y + piece as f32 * high, rect.w, high);
            // The sharper picture lies over the first one, which shows until it comes.
            for level in 0..=usize::from(sharp) {
                let url = address(&comic.item, page, piece, pieces, level > 0);
                let placeholder = if level > 0 { Rgba::TRANSPARENT } else { Rgba([24, 24, 24, 255]) };
                let paint = Paint::Image { url, fill: true, radius: 0.0, placeholder };
                scene.push(&format!("reader/page{page}/{piece}/{level}"), at, scroller, paint);
            }
        }
        if let Some(node) = scene.nodes.last_mut() {
            node.access = Some(Access::new(Role::Image, format!("Page {}", page + 1)));
        }
    };
    if comic.mode == Mode::Strip {
        let offset = comic.offset();
        let (from, to) = (offset - height, offset + height * 2.0);
        let all = comic.top(comic.count());
        scene.scrollers.push(Scroller {
            id: NodeId::of("reader/strip"),
            parent: None,
            viewport: Rect::new(0.0, 0.0, width, height),
            axis: Axis::Vertical,
            content: all,
            offset,
            margin: 0.0,
            reversed: false,
            covers: ((offset - height * 0.7).max(0.0), offset + height * 0.7),
        });
        let wide = comic.strip();
        let mut top = 0.0;
        for page in 0..comic.count() {
            let high = comic.high(page);
            if top + high >= from && top <= to {
                place(&mut scene, page, Rect::new((width - wide) / 2.0 + comic.pan.0, top, wide, high), Some(0));
            }
            top += high;
        }
    } else {
        let (w, h) = comic.content();
        let (mut x, y) = ((width - w) / 2.0 + comic.pan.0, (height - h) / 2.0 + comic.pan.1);
        let mut pages: Vec<usize> = comic.showing().collect();
        if comic.right_to_left {
            pages.reverse();
        }
        for page in pages {
            let (page_w, page_h) = comic.size(page);
            let wide = page_w / page_h * h;
            place(&mut scene, page, Rect::new(x, y, wide, h), None);
            x += wide;
        }
    }
    let words = format!("{} of {title}. Arrows turn pages, and OK opens the menu.", comic.words());
    super::page_node(&mut scene, viewport, &words, bare);
    scene
}

/// The small pictures of the pages, in a grid: which page to go to.
pub fn pages(scene: &mut Scene, comic: &Comic, viewport: &Viewport, before: Option<&Scene>, theme: &Theme) {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let size = super::letters(viewport);
    let whole = Rect::new(0.0, 0.0, width, height);
    let ground = Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: None };
    let node = scene.push("reader/pages", whole, None, ground);
    node.action = Some(does("nothing"));
    node.access = Some(Access::new(Role::Region, "Pages"));
    let left = insets.left + size;
    let room = width - insets.left - insets.right - size * 2.0;
    let title = Rect::new(left, insets.top + size, room - size * 6.0, size * 1.8);
    let style = TextStyle::new(size * 1.3, theme.text).bold();
    scene.push("reader/pages/title", title, None, Paint::Text { text: "Pages".into(), style }).access =
        Some(Access::new(Role::Heading, "Pages"));
    let close = Rect::new(left + room - size * 5.0, insets.top + size * 0.7, size * 5.0, size * 2.3);
    super::sheet::button(scene, theme, size, "reader/panel/close", "Close", close, "close", false, (1, "panel-head"));

    let across = ((room / (size * 9.0)) as usize).max(2);
    let gap = size * 0.7;
    let wide = (room - gap * (across - 1) as f32) / across as f32;
    let high = wide * 1.45;
    let each = high + size * 1.8 + gap;
    let top = title.bottom() + size * 0.7;
    let view = Rect::new(0.0, top, width, (height - top).max(1.0));
    let content = comic.count().div_ceil(across) as f32 * each + insets.bottom + size;
    let id = NodeId::of("reader/pages/list");
    let offset = before.and_then(|before| before.scrollers.iter().find(|scroller| scroller.id == id));
    let here = (comic.page / across) as f32 * each - view.h * 0.3;
    let offset = offset.map_or(here, |list| list.offset).clamp(0.0, (content - view.h).max(0.0));
    // Only the rows near the screen are drawn, and their pictures asked for.
    let covers = ((offset - view.h * 0.6).max(0.0), offset + view.h * 0.6);
    scene.scrollers.push(Scroller {
        id,
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 2.0,
        reversed: false,
        covers,
    });
    let list = Some(scene.scrollers.len() - 1);
    let first = ((covers.0 / each) as usize).saturating_sub(2) * across;
    let last = (((covers.1 + view.h) / each) as usize + 2) * across;
    let showing = comic.showing();
    for page in first..last.min(comic.count()) {
        let (row, column) = (page / across, page % across);
        let rect = Rect::new(left + column as f32 * (wide + gap), row as f32 * each, wide, high);
        let key = format!("reader/thumb/{page}");
        let url = format!("{LOCAL}{}/thumb/{page}", comic.item);
        let paint = Paint::Image { url, fill: false, radius: size * 0.3, placeholder: theme.background };
        let on = showing.contains(&page);
        let node = scene.push(&key, rect, list, paint);
        node.focus = Some(Focus { order: page as u32 + 10, group: Some("reader/thumbs".into()) });
        node.action = Some(does(format!("page/{page}")));
        node.access = Some(Access::new(Role::Button, format!("Page {}", page + 1)).selected(on).at(page + 1, comic.count()));
        let style = TextStyle::new(size * 0.85, if on { theme.accent } else { theme.text_secondary }).centered();
        let at = Rect::new(rect.x, rect.bottom() + size * 0.2, wide, size * 1.2);
        scene.push(&format!("{key}/number"), at, list, Paint::Text { text: (page + 1).to_string(), style });
        if on {
            scene.default_focus = Some(NodeId::of(&key));
        }
    }
}

/// How the comic is shown, for the panel of its looks.
pub fn looks(comic: &Comic, values: &Map<String, Value>) -> Vec<Line> {
    let chips = |label: &str, options: Vec<(&str, &str, bool)>| Line::Chips {
        label: label.into(),
        options: options.into_iter().map(|(words, part, on)| (words.to_owned(), part.to_owned(), on)).collect(),
    };
    let number = |name: &str, usual: f64| values.get(name).and_then(Value::as_f64).unwrap_or(usual);
    let step = |label: &str, name: &str, now: f64, low: f64, by: f64| Line::Step {
        label: label.into(),
        value: format!("{now:.0}%"),
        less: format!("number/{name}/{:.0}", (now - by).max(low)),
        more: format!("number/{name}/{:.0}", (now + by).min(100.0)),
    };
    vec![
        chips(
            "Pages",
            vec![
                ("One", "mode/single", comic.mode == Mode::Single),
                ("Two", "mode/double", comic.mode == Mode::Double),
                ("Scroll", "mode/strip", comic.mode == Mode::Strip),
            ],
        ),
        chips(
            "Read from",
            vec![
                ("Left to right", "dir/ltr", !comic.right_to_left),
                ("Right to left", "dir/rtl", comic.right_to_left),
            ],
        ),
        chips(
            "Fit",
            vec![("Whole page", "fit/height", !comic.fit_width), ("Width", "fit/width", comic.fit_width)],
        ),
        step("Brightness", "brightness", number("brightness", 100.0).clamp(35.0, 100.0), 35.0, 5.0),
        step("Warmth", "warmth", number("warmth", 0.0).clamp(0.0, 100.0), 0.0, 10.0),
    ]
}

/// What the menu's buttons at the ends of a comic do.
pub const STEPS: [(&str, &str); 2] = [("first", "First page"), ("last", "Last page")];

#[cfg(test)]
mod tests {
    use super::*;

    fn comic(sizes: &[(u32, u32)], values: Value) -> Comic {
        let values = values.as_object().cloned().unwrap();
        let mut comic = Comic::open("9", &Reading::default(), sizes.to_vec(), 0.0, &values, &Map::new());
        comic.view = (1000.0, 500.0);
        comic
    }

    #[test]
    fn the_cover_and_wide_pages_stand_alone_and_the_rest_by_twos() {
        let (page, wide) = ((100, 150), (300, 150));
        let mut comic =
            comic(&[page, page, page, wide, page, page, page], json!({"books": {"9": {"mode": "double"}}}));
        let spreads: Vec<Range<usize>> = (0..7).map(|page| comic.spread(page)).collect();
        assert_eq!(spreads, [0..1, 1..3, 1..3, 3..4, 4..6, 4..6, 6..7]);
        assert!(comic.turn(true) && comic.turn(true));
        assert_eq!(comic.page, 3);
        assert!(comic.turn(false));
        assert_eq!(comic.page, 1);
    }

    #[test]
    fn a_comic_read_from_the_right_goes_on_with_the_left_arrow() {
        let mut comic = comic(&[(100, 150); 3], json!({"books": {"9": {"dir": "rtl"}}}));
        assert_eq!(comic.arrow(-1, 0), Some(()));
        assert_eq!(comic.page, 1);
        assert_eq!(comic.arrow(1, 0), Some(()));
        assert_eq!(comic.arrow(1, 0), None);
    }

    #[test]
    fn a_page_wider_than_the_screen_is_read_to_its_foot_before_it_turns() {
        let mut comic = comic(&[(100, 150); 2], json!({"books": {"9": {"fit": "width"}}}));
        let mut presses = 0;
        while comic.page == 0 {
            assert_eq!(comic.arrow(0, 1), Some(()));
            presses += 1;
        }
        assert!(presses > 3);
    }

    #[test]
    fn a_strip_stays_on_its_page_when_the_ones_before_it_come() {
        let mut comic = comic(&[(0, 0); 4], json!({"books": {"9": {"mode": "strip"}}}));
        comic.go(2);
        let before = comic.offset();
        comic.arrived(0, Some((100, 900)));
        assert!(comic.offset() > before && comic.page == 2);
    }

    #[test]
    fn the_way_a_comic_is_read_is_kept_with_only_so_many() {
        let comic = comic(&[(1, 1)], json!({}));
        let mut values = Map::new();
        for at in 0..KEPT + 5 {
            let books = values.entry("books").or_insert_with(|| json!({}));
            books[format!("b{at}")] = json!({"at": at});
        }
        comic.keep(&mut values, 10_000);
        let books = values["books"].as_object().unwrap();
        assert!(books.len() == KEPT && books.contains_key("9") && !books.contains_key("b0"));
    }

    #[test]
    fn an_address_says_which_piece_of_which_page() {
        assert_eq!(asked(&address("9", 3, 1, 4, true)), Some((3, 1, 4)));
        assert_eq!(asked("reader:9/page/3/4/4/0"), None);
        assert_eq!(asked("/api/v2/pictures/1"), None);
    }
}
