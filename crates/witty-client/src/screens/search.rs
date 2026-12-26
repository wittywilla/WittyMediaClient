//! The search screen: the field, the keyboard for those with nothing to type on, and what was found. It is the same on
//! every system; only what there is to type with changes it. Focus moves by where things are, as the keyboard and the
//! results are grids side by side.

use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Align, Axis, Direction, EVERYTHING, Fill, Focus, Node, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller,
    TextMeasure, TextStyle, Theme, When,
};
use witty_shell::Viewport;

use super::{Chip, back_on_top, base, chip, column, numbered, numbered_by, safe};
use crate::search::{Found, Search, View, grouped};

/// The scene's name, which is what is said when it opens.
pub const TITLE: &str = "Search";
/// The field. Its action is its Return key's.
pub const FIELD: &str = "search/field";
pub const CLEAR: &str = "search/clear";
/// Puts the keyboard on the screen, where a real one was used.
pub const KEYBOARD: &str = "search/keyboard";
pub const AGAIN: &str = "search/again";
/// Starts and stops searching by voice.
pub const VOICE: &str = "search/voice";
pub const MORE: &str = "search/more";
/// Asks for a title that isn't here: the server's page of wishes.
pub const ASK: &str = "search/ask";
const WISHES: &str = "/page/wishes%2Fmine";
pub const FORGET_ALL: &str = "search/forget-all";
/// The keys, the recent searches and their Forget buttons are named by these and a number.
const KEY: &str = "search/key/";
const RECENT: &str = "search/recent/";
const FORGET: &str = "search/forget/";
/// The most recent searches the screen shows.
pub const MOST_RECENT: usize = 20;

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
/// The keys after the letters and digits, each as wide as three.
const WORDS: [(&str, Key); 3] = [("Space", Key::Type(' ')), ("Delete", Key::Delete), ("Clear", Key::Clear)];
const KEYS: usize = LETTERS.len() + WORDS.len();

/// The groups focus moves in: the top of the screen, the keyboard, and what is under or beside it.
const TOP: &str = "search/top";
const KEYPAD: &str = "search/keypad";
const RESULTS: &str = "search/results";

/// Room for any words on one line, to see how wide they are.
const ONE_LINE: f32 = 100_000.0;

/// What a key of the keyboard on the screen does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Type(char),
    Delete,
    Clear,
}

/// The key a button's name is for.
pub fn key_of(name: &str) -> Option<Key> {
    let at = numbered_by(name, KEY)?;
    let letter = LETTERS.chars().nth(at).map(Key::Type);
    letter.or_else(|| WORDS.get(at.checked_sub(LETTERS.len())?).map(|(_, key)| *key))
}

/// The recent search a button's name chooses.
pub fn recent_of(name: &str) -> Option<usize> {
    numbered_by(name, RECENT)
}

/// The recent search a button's name forgets.
pub fn forget_of(name: &str) -> Option<usize> {
    numbered_by(name, FORGET)
}

fn key_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, KEY, KEYS)
}

fn recent_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, RECENT, MOST_RECENT)
}

fn forget_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, FORGET, MOST_RECENT)
}

/// The Forget button of a recent search.
pub fn forget_id(at: usize) -> Option<NodeId> {
    forget_names().get(at).map(|name| NodeId::of(name))
}

/// The card of a title that was found.
pub fn hit_id(item: &str) -> NodeId {
    NodeId::of(&hit_key(item))
}

fn hit_key(item: &str) -> String {
    format!("search/hit/{item}")
}

/// Whether a node is one of the keys of the keyboard on the screen.
pub fn is_key(id: NodeId) -> bool {
    key_names().iter().any(|name| NodeId::of(name) == id)
}

/// What the screen shows besides the search itself.
pub struct Page<'a> {
    pub search: &'a Search,
    /// What was searched for lately, the newest first.
    pub recent: &'a [String],
    /// What went wrong with those.
    pub note: Option<&'a str>,
    /// Read from the right: everything is the other way round.
    pub rtl: bool,
    /// Whether it is listening; `None` where nothing here can.
    pub voice: Option<bool>,
    /// The server's legal notice for results.
    pub notice: Option<&'a str>,
    /// The server takes wishes from this person.
    pub wishes: bool,
}

/// Whether the server's own search page, as it sent it, offers to take a wish.
pub fn takes_wishes(page: &[u8]) -> bool {
    page.windows(WISHES.len()).any(|part| part == WISHES.as_bytes())
}

/// Draws the screen as it goes, from the top.
struct Draw<'a> {
    scene: Scene,
    theme: &'a Theme,
    text: &'a mut dyn TextMeasure,
    size: f32,
    order: u32,
    tv: bool,
}

impl Draw<'_> {
    fn focus(&mut self, group: &str) -> Focus {
        self.order += 1;
        Focus { order: self.order, group: Some(group.to_owned()) }
    }

    /// Words over as many lines as they take, and how high they are.
    fn words(
        &mut self,
        key: &str,
        at: (f32, f32, f32),
        said: &str,
        look: (TextStyle, Role),
        inside: Option<usize>,
    ) -> f32 {
        let ((x, y, width), (style, role)) = (at, look);
        let height = self.text.measure(said, &style, width).height;
        let paint = Paint::Text { text: said.to_owned(), style };
        self.scene.push(key, Rect::new(x, y, width, height), inside, paint).access = Some(Access::new(role, said));
        height
    }

    /// A heading over part of what is found.
    fn heading(&mut self, key: &str, at: (f32, f32, f32), said: &str, inside: Option<usize>) -> f32 {
        let style = TextStyle::new(self.size * 1.15, self.theme.text).bold().lines(2);
        let height = self.words(key, at, said, (style, Role::Heading), inside);
        if let Some(access) = self.scene.nodes.last_mut().and_then(|node| node.access.as_mut()) {
            access.level = 2;
        }
        height
    }

    fn button(&mut self, key: &'static str, words: (&str, &str), rect: Rect, group: &str, inside: Option<usize>) {
        let focus = self.focus(group);
        let button = Chip {
            key,
            words: words.0,
            spoken: words.1.to_owned(),
            rect,
            works: true,
            chosen: None,
            group: None,
            focus,
            scroller: inside,
            plain: (self.theme.card, self.theme.text),
        };
        chip(&mut self.scene, self.theme, self.size, button);
    }

    /// How wide a button is for its words.
    fn wide(&mut self, words: &str) -> f32 {
        let style = TextStyle::new(self.size * 0.9, self.theme.text).bold();
        self.text.measure(words, &style, ONE_LINE).width + self.size * 1.8
    }
}

pub fn scene(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, page: &Page<'_>) -> Scene {
    let mut viewport = safe(viewport);
    // It is laid out from the left, and turned round at the end.
    if page.rtl {
        std::mem::swap(&mut viewport.insets.left, &mut viewport.insets.right);
    }
    let size = base(&viewport);
    let (x, width) = column(&viewport, f32::INFINITY);
    let scene = Scene::new(TITLE, viewport.size, theme);
    let mut draw = Draw { scene, theme, text, size, order: 0, tv: viewport.tv };
    let at = (x, viewport.insets.top + size * 0.8, width);
    let top = head(&mut draw, page.search, page.voice, at, back_on_top(&viewport).then_some(page.rtl));
    let foot = viewport.size.1 - viewport.insets.bottom;
    let body = Rect::new(x, top, width, (foot - top).max(size * 6.0));
    // A television's keyboard is 560 wide and its results start 56 after it, counted on a screen 2304 wide.
    let across = viewport.tv.then(|| viewport.size.0 / 2304.0);
    let rest = if page.search.keys { keyboard(&mut draw, body, across) } else { body };
    under(&mut draw, page, rest);
    let start = if page.search.keys { key_names()[0] } else { FIELD };
    draw.scene.default_focus = Some(NodeId::of(start));
    let mut scene = draw.scene;
    if page.rtl {
        mirror(&mut scene);
    }
    scene
}

/// What the empty field says it takes.
const HINT: &str = "Titles, people and songs";

/// The way back, the title, the field and how the search stands. Says where the rest begins.
/// `arrow`: the way back is words behind an arrow, as on every page but a television's, and whether it points right.
fn head(
    draw: &mut Draw<'_>,
    search: &Search,
    voice: Option<bool>,
    (x, y, width): (f32, f32, f32),
    arrow: Option<bool>,
) -> f32 {
    let (size, gap, tall) = (draw.size, draw.size * 0.6, draw.size * 2.6);
    let back = draw.wide("Back");
    if let Some(right) = arrow {
        // The arrow starts where the field under it does on a phone.
        let rect = Rect::new((x - size * 0.7).max(0.0), y, size * 5.5, tall);
        let focus = draw.focus(TOP);
        let paint = Paint::Box { fill: Fill::Solid(Rgba::TRANSPARENT), radius: tall / 2.0, border: None };
        let node = draw.scene.push("search/back", rect, None, paint);
        node.focus = Some(focus);
        node.access = Some(Access::new(Role::Button, "Back"));
        let side = size * 1.2;
        let shape = if right { "M8.5 4L7 5.5L13.5 12L7 18.5L8.5 20l8-8z" } else { "M15.5 4L17 5.5L10.5 12L17 18.5L15.5 20l-8-8z" };
        let place = Rect::new(rect.x + size * 0.7, y + (tall - side) / 2.0, side, side);
        let paint = Paint::Icon { name: format!("outline:{shape}"), color: draw.theme.text };
        draw.scene.push("search/back/arrow", place, None, paint);
        let label = Rect::new(place.right() + size * 0.2, y + (tall - size * 1.3) / 2.0, size * 3.2, size * 1.3);
        let paint = Paint::Text { text: "Back".into(), style: TextStyle::new(size, draw.theme.text).bold() };
        draw.scene.push("search/back/label", label, None, paint);
    } else {
        draw.button("search/back", ("Back", "Back"), Rect::new(x, y, back, tall), TOP, None);
    }
    if let Some(node) = draw.scene.nodes.iter_mut().find(|node| node.id == NodeId::of("search/back")) {
        node.action = Some(Action::Back);
    }
    let style = TextStyle::new(size * 1.4, draw.theme.text).bold();
    let title = draw.text.measure(TITLE, &style, width).width.ceil() + 1.0;
    // In the middle, unless the way back is in its place.
    let middle = (x + (width - title) / 2.0).max(x + back + gap * 1.5);
    let title_at = (middle, y + (tall - size * 1.4 * 1.25) / 2.0, title);
    draw.words("search/title", title_at, TITLE, (style, Role::Heading), None);

    // The field stands under the title, in the middle, with what is pressed beside it.
    let (whole, line, high) = (width.min(size * 44.0), y + tall + gap, size * 3.25);
    let left = x + (width - whole) / 2.0;
    let mut right = left + whole;
    if !search.words().is_empty() {
        right -= draw.wide("Clear") + gap;
    }
    let offered = search.offers_keys && !search.keys;
    if offered {
        right -= draw.wide("Keyboard") + gap;
    }
    let said = voice.map(|listening| if listening { "Stop listening" } else { "Speak" });
    if let Some(words) = said {
        right -= draw.wide(words) + gap;
    }
    // Beside the field where its words still fit, under it in the middle where they would be cut.
    let style = TextStyle::new(size * 1.25, draw.theme.text);
    let hint = draw.text.measure(HINT, &style, ONE_LINE).width + size * 2.0;
    let pressed = left + whole - right;
    let below = pressed > 0.0 && right - left < hint && !draw.tv;
    let across = if below { whole } else { (right - left).max(size * 4.0) };
    field(draw, search, Rect::new(left, line, across, high));
    let mut at = if below { left + ((whole - pressed + gap) / 2.0).max(0.0) } else { right + gap };
    let (line, under) = if below {
        (line + high + gap, line + high + gap + tall + gap)
    } else {
        (line + (high - tall) / 2.0, line + high + gap)
    };
    if !search.words().is_empty() {
        let wide = draw.wide("Clear");
        draw.button(CLEAR, ("Clear", "Clear the search"), Rect::new(at, line, wide, tall), TOP, None);
        at += wide + gap;
    }
    if offered {
        let wide = draw.wide("Keyboard");
        let spoken = "Show the keyboard on the screen";
        draw.button(KEYBOARD, ("Keyboard", spoken), Rect::new(at, line, wide, tall), TOP, None);
        at += wide + gap;
    }
    if let Some(words) = said {
        let wide = draw.wide(words);
        let spoken = if voice == Some(true) { words } else { "Search by voice" };
        draw.button(VOICE, (words, spoken), Rect::new(at, line, wide, tall), TOP, None);
    }
    let mut under = under;
    let status = search.status();
    if !status.is_empty() {
        let style = TextStyle::new(size * 0.95, draw.theme.text_secondary).lines(3).centered();
        under += draw.words("search/status", (left, under, whole), &status, (style, Role::Status), None) + gap;
    }
    under
}

fn field(draw: &mut Draw<'_>, search: &Search, rect: Rect) {
    let (size, theme) = (draw.size, draw.theme);
    let focus = (!search.keys).then(|| draw.focus(TOP));
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 10.0, border: Some((1.0, theme.border)) };
    let node = draw.scene.push(FIELD, rect, None, paint);
    // With the keyboard on the screen the field only shows what its keys type. Pressing it goes back to typing in it.
    node.focus = focus;
    node.action = Some(Action::App(FIELD));
    node.access = Some(Access::new(Role::SearchField, "Search your libraries").value(search.words()));

    let large = size * 1.25;
    let inside = Rect::new(rect.x + size, rect.y + (rect.h - large * 1.3) / 2.0, rect.w - size * 2.0, large * 1.3);
    let words = search.words();
    let (shown, colour) = if words.is_empty() {
        (HINT.to_owned(), theme.text_secondary)
    } else {
        // The end is what is being typed, so the start is what goes when there is too much.
        let style = TextStyle::new(large, theme.text);
        let wide = draw.text.measure(words, &style, ONE_LINE).width;
        let mut skip = 0;
        if wide > inside.w {
            let count = words.chars().count();
            skip = (count as f32 * (1.0 - inside.w / wide)) as usize;
            let left = |skip: usize| words.chars().skip(skip).collect::<String>();
            while skip < count && draw.text.measure(&left(skip), &style, ONE_LINE).width > inside.w {
                skip += 1;
            }
        }
        (words.chars().skip(skip).collect(), theme.text)
    };
    // The words of an empty field are smaller where the window is narrow, rather than cut.
    let mut points = large;
    if words.is_empty() {
        let wide = draw.text.measure(&shown, &TextStyle::new(large, colour), ONE_LINE).width;
        if wide > inside.w {
            points = (large * inside.w / wide * 0.98).max(size * 0.85);
        }
    }
    let style = TextStyle::new(points, colour);
    let end = if words.is_empty() { 0.0 } else { draw.text.measure(&shown, &style, ONE_LINE).width.min(inside.w) };
    let line = Rect { y: rect.y + (rect.h - points * 1.3) / 2.0, h: points * 1.3, ..inside };
    draw.scene.push("search/field/words", line, None, Paint::Text { text: shown, style });
    let caret = Rect::new(inside.x + end + 1.0, inside.y, 2.0, inside.h);
    let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: 1.0, border: None };
    let node = draw.scene.push("search/field/caret", caret, None, paint);
    if !search.keys {
        node.when = When::Focused(NodeId::of(FIELD));
    }
}

/// The letters, the digits and the three long keys, beside what is found where there is room and over it where there
/// isn't. Gives back what is left.
fn keyboard(draw: &mut Draw<'_>, body: Rect, tv: Option<f32>) -> Rect {
    let (size, gap) = (draw.size, draw.size * 0.35);
    let beside = body.w >= body.h * 1.1 && body.w >= size * 30.0;
    let columns = if beside { 6 } else { 9 };
    let rows = LETTERS.len().div_ceil(columns);
    let (across, down) = (columns as f32, rows as f32 + 1.0);
    let (room_w, room_h) = if beside { (body.w * 0.36, body.h - size) } else { (body.w, body.h * 0.5) };
    let tv = tv.filter(|_| beside);
    let room_w = tv.map_or(room_w, |unit| unit * 560.0);
    let wide = (room_w - gap * (across - 1.0)) / across;
    let high = ((room_h - gap * (down - 1.0)) / down).min(size * 2.9).max(size * 1.1);
    let wide = if beside && tv.is_none() { wide.min(high * 1.2) } else { wide };
    let all = wide * across + gap * (across - 1.0);
    let ink = size.min(high * 0.6).min(wide * 0.6);

    let pad =
        draw.scene.push("search/keypad", Rect::new(body.x, body.y, all, (high + gap) * down - gap), None, Paint::None);
    pad.access = Some(Access::new(Role::Group, "Keyboard"));
    let pad = pad.id;
    let long = columns / WORDS.len();
    let letters = LETTERS.chars().enumerate().map(|(at, letter)| {
        let label = letter.to_uppercase().to_string();
        (label, at % columns, at / columns, 1)
    });
    let words = WORDS.iter().enumerate().map(|(at, (label, _))| ((*label).to_owned(), at * long, rows, long));
    for (at, (label, column, row, span)) in letters.chain(words).enumerate() {
        let key = key_names()[at];
        let x = body.x + column as f32 * (wide + gap);
        let y = body.y + row as f32 * (high + gap);
        let rect = Rect::new(x, y, wide * span as f32 + gap * (span - 1) as f32, high);
        let focus = draw.focus(KEYPAD);
        let paint = Paint::Box { fill: Fill::Solid(draw.theme.card), radius: size * 0.4, border: None };
        let node = draw.scene.push(key, rect, None, paint);
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Button, label.as_str()).inside(pad));
        let style = TextStyle::new(if span > 1 { ink * 0.9 } else { ink }, draw.theme.text).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (rect.h - ink * 1.3) / 2.0, rect.w, ink * 1.3);
        draw.scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: label, style });
    }
    if beside {
        let taken = all + tv.map_or(size * 1.5, |unit| unit * 56.0);
        Rect::new(body.x + taken, body.y, body.w - taken, body.h)
    } else {
        let taken = (high + gap) * down + size * 0.6;
        Rect::new(body.x, body.y + taken, body.w, (body.h - taken).max(size * 4.0))
    }
}

/// What is under the field: recent searches, what was found, or why nothing was.
fn under(draw: &mut Draw<'_>, page: &Page<'_>, area: Rect) {
    let at = draw.scene.scrollers.len();
    draw.scene.scrollers.push(Scroller {
        id: NodeId::of("search/list"),
        parent: None,
        viewport: area,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        // Room for the heading over the first row.
        margin: draw.size * 2.4,
        reversed: false,
        covers: EVERYTHING,
    });
    let inside = Some(at);
    let content = match page.search.view() {
        View::Start => start(draw, page, area.w, inside),
        View::Searching => 0.0,
        View::Found(found) => {
            let mut y = results(draw, found, page.search.more_problem.as_deref(), area.w, inside);
            if let Some(notice) = page.notice.filter(|_| !found.hits.is_empty()) {
                let style = TextStyle::new(draw.size * 0.75, draw.theme.text_secondary).lines(8);
                y += draw.size;
                y += draw.words("search/notice", (0.0, y, area.w), notice, (style, Role::Text), inside);
            }
            y
        }
        View::Failed(problem) => {
            let style = TextStyle::new(draw.size, draw.theme.danger).lines(6);
            let mut y = draw.words("search/problem", (0.0, 0.0, area.w), problem, (style, Role::Alert), inside);
            y += draw.size * 0.8;
            let rect = Rect::new(0.0, y, draw.wide("Try again"), draw.size * 2.6);
            draw.button(AGAIN, ("Try again", "Try again"), rect, RESULTS, inside);
            rect.bottom()
        }
    };
    let mut content = content;
    if page.wishes && matches!(page.search.view(), View::Start | View::Found(_)) {
        let words = "Not here? Ask for it";
        let wide = draw.wide(words);
        let rect = Rect::new((area.w - wide) / 2.0, content + draw.size * 0.8, wide, draw.size * 2.8);
        draw.button(ASK, (words, words), rect, RESULTS, inside);
        if let Some(node) = draw.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(ASK)) {
            node.action = Some(Action::Navigate(WISHES.to_owned()));
        }
        content = rect.bottom();
    }
    let scroller = &mut draw.scene.scrollers[at];
    scroller.content = content + draw.size;
    scroller.offset = page.search.scrolled.clamp(0.0, (scroller.content - area.h).max(0.0));
}

/// Nothing is typed: what was searched for lately, each to choose or to forget.
fn start(draw: &mut Draw<'_>, page: &Page<'_>, width: f32, inside: Option<usize>) -> f32 {
    let (size, gap, tall) = (draw.size, draw.size * 0.6, draw.size * 2.6);
    let mut y = 0.0;
    if let Some(note) = page.note {
        let style = TextStyle::new(size * 0.95, draw.theme.danger).lines(4);
        y += draw.words("search/note", (0.0, y, width), note, (style, Role::Alert), inside) + gap;
    }
    if page.recent.is_empty() {
        let style = TextStyle::new(size, draw.theme.text_secondary).lines(4).centered();
        let said = "Find anything on this server: type a title, a person or a song.";
        return y + draw.words("search/hint", (0.0, y, width), said, (style, Role::Text), inside);
    }
    // As wide as the field above them, and in the middle as it is.
    let whole = width;
    let width = width.min(size * 44.0);
    let left = (whole - width) / 2.0;
    y += draw.heading("search/recent", (left, y, width), "Recent searches", inside) + gap;
    let forget = draw.wide("Forget");
    let recent = page.recent.iter().take(MOST_RECENT);
    for (at, words) in recent.enumerate() {
        let (key, drop) = (recent_names()[at], forget_names()[at]);
        let rect = Rect::new(left, y, (width - forget - gap).max(size * 4.0), tall);
        let focus = draw.focus(RESULTS);
        let (fill, border) = (Fill::Solid(draw.theme.card), Some((1.0, draw.theme.border)));
        let node = draw.scene.push(key, rect, inside, Paint::Box { fill, radius: rect.h / 2.0, border });
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Button, format!("Search for {words}")));
        let label = Rect::new(left + size, y + size * 0.65, rect.w - size * 2.0, size * 1.3);
        let style = TextStyle::new(size, draw.theme.text);
        draw.scene.push(&format!("{key}/label"), label, inside, Paint::Text { text: words.clone(), style });
        let rect = Rect::new(rect.right() + gap, y, forget, tall);
        draw.button(drop, ("Forget", &format!("Forget {words}")), rect, RESULTS, inside);
        y += tall + gap;
    }
    let all = draw.wide("Forget all");
    let rect = Rect::new((whole - all) / 2.0, y, all, tall);
    draw.button(FORGET_ALL, ("Forget all", "Forget all recent searches"), rect, RESULTS, inside);
    rect.bottom()
}

/// The titles that were found, under their headings.
fn results(draw: &mut Draw<'_>, found: &Found, problem: Option<&str>, width: f32, inside: Option<usize>) -> f32 {
    let (size, gap) = (draw.size, draw.size * 0.8);
    // As many as fit at a size that is easy to see, three in a phone's width, and never one alone.
    let least = (size * 7.5).min(((width - gap * 2.0) / 3.0).max(size * 5.0));
    let columns = (((width + gap) / (least + gap) + 0.01) as usize).max(2);
    let card = (width - gap * (columns - 1) as f32) / columns as f32;
    let title = TextStyle::new(size * 0.85, draw.theme.text).bold();
    let line = TextStyle::new(size * 0.8, draw.theme.text_secondary);
    let (title_h, line_h) = (size * 1.2, size * 1.1);
    let mut y = 0.0;
    let groups = grouped(&found.hits);
    // When nothing has a heading of its own, "everything else" says nothing.
    let plain = matches!(groups.as_slice(), [(crate::search::Group::Else, _)]);
    for (group, hits) in groups {
        let heading = if plain { "Results" } else { group.heading() };
        if !plain {
            y += draw.heading(&format!("search/group/{heading}"), (0.0, y, width), heading, inside) + gap * 0.6;
        }
        let picture = card * group.height();
        let step = picture + size * 0.3 + title_h + line_h + gap;
        let rows = hits.len().div_ceil(columns);
        let list = Rect::new(0.0, y, width, step * rows as f32 - gap);
        let node = draw.scene.push(&format!("search/list/{heading}"), list, inside, Paint::None);
        node.access = Some(Access::new(Role::List, heading));
        let list = node.id;
        for (at, hit) in hits.iter().enumerate() {
            let left = (at % columns) as f32 * (card + gap);
            let top = y + (at / columns) as f32 * step;
            let key = hit_key(&hit.id);
            let focus = draw.focus(RESULTS);
            let rect = Rect::new(left, top, card, step - gap);
            let clear =
                Paint::Box { fill: Fill::Solid(witty_scene::Rgba::TRANSPARENT), radius: size * 0.4, border: None };
            let node = draw.scene.push(&key, rect, inside, clear);
            node.focus = Some(focus);
            node.action = Some(Action::Navigate(format!("/item/{}", hit.id)));
            let said = [hit.title.as_str(), &hit.line].into_iter().filter(|part| !part.is_empty());
            let said = said.collect::<Vec<_>>().join(", ");
            node.access = Some(Access::new(Role::ListItem, said).inside(list).at(at + 1, hits.len()));
            let frame = Rect::new(left, top, card, picture);
            sleeve(draw, &key, frame, (hit.picture.as_deref(), hit.title.as_str()), inside);
            let mut under = Rect::new(left + size * 0.2, top + picture + size * 0.3, card - size * 0.4, title_h);
            let words = Paint::Text { text: hit.title.clone(), style: title };
            draw.scene.push(&format!("{key}/title"), under, inside, words);
            under = Rect { y: under.y + title_h, h: line_h, ..under };
            draw.scene.push(&format!("{key}/line"), under, inside, Paint::Text { text: hit.line.clone(), style: line });
        }
        y += step * rows as f32 + gap * 0.6;
    }
    if let Some(problem) = problem {
        let style = TextStyle::new(size * 0.95, draw.theme.danger).lines(4);
        y += draw.words("search/more-problem", (0.0, y, width), problem, (style, Role::Alert), inside) + gap;
    }
    if found.next.is_some() {
        let rect = Rect::new(0.0, y, draw.wide("More results"), size * 2.6);
        draw.button(MORE, ("More results", "More results"), rect, RESULTS, inside);
        y = rect.bottom();
    }
    y
}

/// A title's picture, or its initial on a card where it has none (the name itself stands under the card).
fn sleeve(draw: &mut Draw<'_>, key: &str, frame: Rect, (picture, title): (Option<&str>, &str), inside: Option<usize>) {
    let radius = draw.size * 0.4;
    let Some(url) = picture else {
        let paint = Paint::Box { fill: Fill::Solid(draw.theme.card), radius, border: Some((1.0, draw.theme.border)) };
        draw.scene.push(&format!("{key}/picture"), frame, inside, paint);
        let Some(initial) = title.chars().find(|c| c.is_alphanumeric()) else { return };
        let initial: String = initial.to_uppercase().collect();
        let style = TextStyle::new(frame.w.min(frame.h) * 0.3, draw.theme.text_secondary).bold().centered();
        let height = draw.text.measure(&initial, &style, frame.w).height.min(frame.h);
        let middle = Rect::new(frame.x, frame.y + (frame.h - height) / 2.0, frame.w, height);
        draw.scene.push(&format!("{key}/name"), middle, inside, Paint::Text { text: initial, style });
        return;
    };
    let paint = Paint::Image { url: url.to_owned(), fill: true, radius, placeholder: draw.theme.card };
    draw.scene.push(&format!("{key}/picture"), frame, inside, paint);
}

/// Turns a screen round for a language that is read from the right.
pub(super) fn mirror(scene: &mut Scene) {
    let window = scene.size.0;
    let widths: Vec<f32> = scene.scrollers.iter().map(|scroller| scroller.viewport.w).collect();
    let turned = |rect: Rect, width: f32| Rect { x: width - rect.right(), ..rect };
    for scroller in &mut scene.scrollers {
        scroller.viewport = turned(scroller.viewport, scroller.parent.map_or(window, |parent| widths[parent]));
    }
    for node in &mut scene.nodes {
        node.rect = turned(node.rect, node.scroller.map_or(window, |at| widths[at]));
        if let Paint::Text { style, .. } = &mut node.paint
            && style.align == Align::Start
        {
            style.align = Align::Right;
        }
    }
}

fn group_of(node: &Node) -> &str {
    node.focus.as_ref().and_then(|focus| focus.group.as_deref()).unwrap_or_default()
}

/// How far apart two stretches are, and 0 when they share a part.
fn apart((a, a_end): (f32, f32), (b, b_end): (f32, f32)) -> f32 {
    (b - a_end).max(a - b_end).max(0.0)
}

/// Where focus goes with an arrow: to the nearest thing that way, first in the same grid, then in the one beside it.
/// Where there is nothing that way it stays. `None` for the reading order, which the scene has.
pub fn next(scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
    if matches!(direction, Direction::Next | Direction::Previous) {
        return None;
    }
    let start = scene.node(from)?;
    let (here, _) = scene.on_screen(start);
    let row = |rect: &Rect| (rect.y, rect.bottom());
    let along = |rect: &Rect| (rect.x, rect.right());
    // Rounding must not put something beside or under itself.
    let slack = 1.0;
    let ahead = |rect: &Rect| match direction {
        Direction::Up => rect.bottom() <= here.y + slack,
        Direction::Down => rect.y >= here.bottom() - slack,
        Direction::Left => rect.right() <= here.x + slack,
        _ => rect.x >= here.right() - slack,
    };
    let sideways = matches!(direction, Direction::Left | Direction::Right);
    // How far off its line something is, how far away along it, and how far their middles are apart.
    let far = |rect: &Rect| {
        let (rows, columns) = (apart(row(&here), row(rect)), apart(along(&here), along(rect)));
        let middles = |a: (f32, f32), b: (f32, f32)| ((a.0 + a.1) - (b.0 + b.1)).abs();
        if sideways {
            (rows, columns, middles(row(&here), row(rect)))
        } else {
            (columns, rows, middles(along(&here), along(rect)))
        }
    };
    let least = |a: &(f32, f32, f32), b: &(f32, f32, f32)| {
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2))
    };
    let stops = || {
        scene.nodes.iter().filter(|node| node.focus.is_some() && node.id != from).filter_map(|node| {
            let (rect, clip) = scene.on_screen(node);
            ahead(&rect).then_some((node, rect, clip))
        })
    };
    let same = stops()
        .filter(|(node, ..)| group_of(node) == group_of(start))
        .map(|(node, rect, _)| {
            let (off, away, middles) = far(&rect);
            // Up and down go a row at a time, to what is nearest in it; left and right stay in the row.
            (node.id, if sideways { (off, away, middles) } else { (away, off, middles) }, off)
        })
        .filter(|(.., off)| !sideways || *off == 0.0)
        .min_by(|(_, a, _), (_, b, _)| least(a, b));
    if let Some((id, ..)) = same {
        return Some(id);
    }
    let other = stops()
        // Only what is in sight: a grid that was scrolled goes on where it is.
        .filter(|(_, rect, clip)| !rect.intersect(clip).is_empty())
        // The top of the screen goes over everything; the keyboard and the results are over each other or beside.
        .filter(|(node, rect, _)| {
            let top = group_of(node) == TOP || group_of(start) == TOP;
            if sideways { !top } else { top || far(rect).0 == 0.0 }
        })
        .filter(|(node, ..)| group_of(node) != group_of(start))
        .map(|(node, rect, _)| {
            let (off, away, middles) = far(&rect);
            // Down from the top begins where reading does, and not under the middle of a wide field.
            let first = node.focus.as_ref().map_or(0.0, |focus| focus.order as f32);
            (node.id, (off, away, if group_of(start) == TOP { first } else { middles }))
        })
        .min_by(|(_, a), (_, b)| least(a, b));
    Some(other.map_or(from, |(id, _)| id))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::Instant;

    use witty_scene::{Insets, TextSize};
    use witty_shell::Comfort;

    use super::*;
    use crate::search::{Group, Hit};

    /// Letters that are all as wide as each other.
    struct Even;

    impl TextMeasure for Even {
        fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextSize {
            let wide = text.chars().count() as f32 * style.size * 0.55;
            let lines = (wide / max_width.max(1.0)).ceil().clamp(1.0, style.max_lines as f32);
            TextSize { width: wide.min(max_width), height: lines * style.size * 1.25, lines: lines as u32 }
        }
    }

    const PHONE: (f32, f32) = (375.0, 812.0);
    const DESKTOP: (f32, f32) = (1440.0, 900.0);
    const TV: (f32, f32) = (1920.0, 1080.0);

    fn viewport(size: (f32, f32), text_scale: f32) -> Viewport {
        let side = if size == TV { 80.0 } else { 0.0 };
        let insets = Insets { left: side, right: side / 2.0, ..Insets::default() };
        Viewport { size, scale: 1.0, insets, tv: size == TV, comfort: Comfort { text_scale, ..Comfort::USUAL } }
    }

    fn found(keys: bool) -> Search {
        let mut search = Search::new(keys);
        let now = Instant::now();
        search.set("made", now);
        let wanted = search.take_due(now).unwrap();
        let groups = [(Group::Films, 9), (Group::Videos, 2), (Group::Music, 4)];
        let hits = groups.iter().flat_map(|(group, count)| {
            (0..*count).map(move |at| Hit {
                id: format!("{group:?}-{at}"),
                title: format!("Made up {at}"),
                line: "1987".into(),
                group: *group,
                picture: (at % 2 == 0).then(|| format!("/{at}")),
            })
        });
        let hits: Vec<Hit> = hits.collect();
        search.answered(wanted.serial, false, Ok(Found { total: 40, hits, next: Some("on".into()) }));
        search
    }

    fn draw(size: (f32, f32), text_scale: f32, search: &Search, rtl: bool) -> Scene {
        let recent = ["paper boats".to_owned(), "tin moon".to_owned()];
        let page = Page { search, recent: &recent, note: None, rtl, voice: None, notice: None, wishes: true };
        scene(&viewport(size, text_scale), &Theme::default(), &mut Even, &page)
    }

    fn key(label: char) -> NodeId {
        NodeId::of(key_names()[LETTERS.find(label).unwrap()])
    }

    #[test]
    fn the_arrows_go_about_the_keyboard_as_it_is_drawn() {
        let scene = draw(TV, 1.0, &Search::new(true), false);
        assert_eq!(scene.default_focus, Some(key('a')));
        let go = |from, direction| next(&scene, from, direction).unwrap();
        assert_eq!(go(key('a'), Direction::Right), key('b'));
        assert_eq!(go(key('a'), Direction::Down), key('g'), "six to a row");
        assert_eq!(go(key('a'), Direction::Left), key('a'), "there is nothing before it");
        assert_eq!(go(key('h'), Direction::Up), key('b'));
        // The long keys are under the digits, each under two of them.
        let long = |at: usize| NodeId::of(key_names()[LETTERS.len() + at]);
        assert_eq!((go(key('4'), Direction::Down), go(key('6'), Direction::Down)), (long(0), long(1)));
        assert_eq!(go(long(0), Direction::Right), long(1));
        assert_eq!(go(long(2), Direction::Down), long(2));
        // Out of the last column to the recent searches, and back.
        let recent = go(key('f'), Direction::Right);
        assert!(recent_names().iter().any(|name| NodeId::of(name) == recent));
        assert!(is_key(go(recent, Direction::Left)));
        assert_eq!(go(key('a'), Direction::Up), NodeId::of("search/back"));
    }

    #[test]
    fn every_stop_can_be_reached_with_the_arrows_and_is_in_the_window() {
        for size in [PHONE, (812.0, 375.0), DESKTOP, TV] {
            for text_scale in [1.0, 1.5] {
                for (keys, rtl) in [(false, false), (true, false), (false, true), (true, true)] {
                    for search in [Search::new(keys), found(keys)] {
                        let mut scene = draw(size, text_scale, &search, rtl);
                        let what = format!("{size:?} at {text_scale}, keyboard {keys}, from the right {rtl}");
                        let mut seen = HashSet::new();
                        let mut todo = vec![scene.default_focus.unwrap()];
                        while let Some(from) = todo.pop() {
                            if !seen.insert(from) {
                                continue;
                            }
                            scene.reveal(from);
                            for way in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                                todo.extend(next(&scene, from, way));
                            }
                        }
                        for node in scene.nodes.iter().filter(|node| node.focus.is_some()) {
                            assert!(seen.contains(&node.id), "{what}: {:?} can't be reached", node.access);
                            assert!(node.access.as_ref().is_some_and(|access| !access.label.is_empty()), "{what}");
                            let (rect, _) = scene.on_screen(node);
                            assert!(rect.x >= 0.0 && rect.right() <= size.0 + 0.5, "{what}: {rect:?} is outside");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn from_the_right_everything_is_the_other_way_round() {
        let search = found(true);
        let (mut left, right) = (viewport(TV, 1.0), viewport(TV, 1.0));
        std::mem::swap(&mut left.insets.left, &mut left.insets.right);
        let page = |rtl| Page { search: &search, recent: &[], note: None, rtl, voice: None, notice: None, wishes: true };
        let one = scene(&left, &Theme::default(), &mut Even, &page(false));
        let other = scene(&right, &Theme::default(), &mut Even, &page(true));
        for (node, turned) in one.nodes.iter().zip(&other.nodes) {
            let (a, b) = (one.on_screen(node).0, other.on_screen(turned).0);
            assert!((TV.0 - a.right() - b.x).abs() < 0.1 && a.y == b.y, "{a:?} and {b:?}");
        }
        assert_eq!(next(&other, key('a'), Direction::Left), Some(key('b')));
        let card = next(&other, key('f'), Direction::Left).unwrap();
        assert!(!is_key(card), "the results are on the left");
    }

    #[test]
    fn the_grid_follows_the_window_and_headings_stand_over_their_titles() {
        let columns = |size: (f32, f32)| {
            let scene = draw(size, 1.0, &found(false), false);
            let first = scene.on_screen(scene.node(hit_id("Films-0")).unwrap()).0;
            let row = (0..9).map(|at| scene.on_screen(scene.node(hit_id(&format!("Films-{at}"))).unwrap()).0);
            row.filter(|rect| rect.y == first.y).count()
        };
        assert_eq!((columns(PHONE), columns(DESKTOP)), (3, 9));
        for size in [PHONE, DESKTOP, TV] {
            let scene = draw(size, 1.0, &found(false), false);
            let place = |id| scene.on_screen(scene.node(id).unwrap()).0;
            for (heading, first) in [("Movies", "Films-0"), ("Videos", "Videos-0"), ("Music", "Music-0")] {
                let (over, card) = (place(NodeId::of(&format!("search/group/{heading}"))), place(hit_id(first)));
                assert!((over.x - card.x).abs() < 0.5 && over.bottom() <= card.y, "{heading}: {over:?} {card:?}");
            }
        }
        let scene = draw(PHONE, 1.0, &found(false), false);
        let headings: Vec<&str> = scene
            .nodes
            .iter()
            .filter_map(|node| node.access.as_ref())
            .filter(|access| access.role == Role::Heading)
            .map(|access| access.label.as_str())
            .collect();
        assert_eq!(headings, ["Search", "Movies", "Videos", "Music"]);
    }

    #[test]
    fn a_keys_name_says_what_it_does() {
        assert_eq!(key_of("search/key/0"), Some(Key::Type('a')));
        assert_eq!(key_of("search/key/35"), Some(Key::Type('9')));
        assert_eq!(key_of("search/key/36"), Some(Key::Type(' ')));
        assert_eq!(key_of("search/key/38"), Some(Key::Clear));
        assert_eq!(key_of("search/key/39"), None);
        assert_eq!(key_of("search/clear"), None);
    }
}
