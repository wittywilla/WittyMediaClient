//! The start page, where a server is chosen, and the sign-in step after it. Both are centred under the app's mark and
//! name. A window that is wide enough sets their two groups side by side in equal columns, and a narrow one stacks
//! them. Which it is goes by the width alone, so every platform draws the same page at the same size.

use witty_scene::{
    Access, Action, Axis, Enter, Keyboard, EVERYTHING, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextMeasure,
    TextStyle, Theme,
};
use witty_shell::Viewport;

use crate::words::said;

use super::{
    AWAY_CODE, CANCEL, CHANGE_SERVER, CONNECT, Card, Field, Form, LEGAL, MOST_SERVERS, OPEN_FILE, PAIR, Reach,
    SAVED_FIRST, Search, Servers, Tag, UNDO_REMOVE, face, field_rows, found_names, more_names, reaching,
    safe, saved_names, signing_size,
};

/// The widest a column gets alone, in sizes of text: 640 points where the text is 16.
const WIDEST: f32 = 40.0;
/// The widest each of two gets: two thirds of a window of 1440 by 900 together with what is between them. A
/// television's are wider.
const WIDEST_OF_TWO: f32 = 27.0;
const WIDEST_OF_TWO_FAR: f32 = 31.5;
/// The field a server is added by, and its button.
pub const ADD: &str = "add/field";
pub const ADD_GO: &str = "add/go";
/// What the empty field says it takes.
const TAKES: &str = "Address, code or invite link";
const DROPS: &str = "You can also drop an invitation file on the window.";
/// The narrowest a column may be for two of them to stand side by side.
const NARROWEST: f32 = 22.0;
/// The widest a paragraph is read at, in sizes of text: about 60 letters.
const READ: f32 = 26.0;

/// The play triangle of the mark, on the icons' grid of 24.
const PLAY: &str = "outline:M10.125 8.625L15.375 12L10.125 15.375z";
const CHEVRON: &str = "outline:M8.5 4L7 5.5L13.5 12L7 18.5L8.5 20l8-8z";
/// The three dots of a server's "More" button, on the icons' grid of 24.
const DOTS: &str = "outline:M3 10h4v4H3zM10 10h4v4h-4zM17 10h4v4h-4z";
/// A code to point a camera at, on the icons' grid of 24.
const QR: &str = "outline:M3 3h8v8H3zM5 5v4h4V5zM13 3h8v8h-8zM15 5v4h4V5zM3 13h8v8H3zM5 15v4h4v-4zM13 13h3v3h-3zM18 13h3v3h-3zM13 18h3v3h-3zM18 18h3v3h-3z";
/// A tick, on the icons' grid of 24.
const TICK: &str = "outline:M9 16.2L4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z";
/// What connecting away from home is, and what it promises.
const AWAY_WORDS: &str =
    "Reach your server away from home over a private, encrypted connection, with nothing to set up on your router.";
const PROMISES: [&str; 2] = ["Nothing opened on your router", "Invite only"];
/// What the code that this device shows is for.
const SHOWN_CODE: &str = "With your phone, or a server away from here.";
const INVITED_BY_FILE: &str = "Use an invitation you were sent.";
const LOOKING: &str = "Servers show up here as they answer.";
/// What to do when the system doesn't let the app look for servers.
const NOT_ALLOWED: &str = "This device doesn't let the app look for servers on your network. Open the device's Settings, find Local Network under Privacy, and turn it on for WittyMediaClient. A server can also be entered by its address.";
/// What to do when no server is found.
const TO_TRY: &str = "Check the server is on and on this Wi-Fi, or type its address.";
/// What to do about a server on the list that doesn't answer.
const IS_OFFLINE: &str = "A server that is offline: check that it is switched on, then press it to try again.";
/// What the first start says under its heading, where there is no server at all yet.
const FIRST_LEAD: &str = "Plays the movies, shows and music on your WittyMediaServer.";
const OWN_SERVER: &str = "Install it on a computer at home. It then shows up here.";
const THEIR_SERVER: &str = "Ask its owner for an invitation, address or code.";
/// The button that opens the server project's own page, and where that is.
pub const GET_SERVER: &str = "start/get-server";
pub const SERVER_PAGE: &str = "https://github.com/wittywilla/WittyMediaServer";
/// The list of keys, from the foot of the page: a field has the keyboard there, so `?` is typed into it.
pub const KEYS: &str = "start/keys";

/// Folds the legal words under these pages into one small button, and spells them out again.
pub const LEGAL_HIDE: &str = "start/legal-hide";
pub const LEGAL_SHOW: &str = "start/legal-show";

thread_local! {
    /// Whether this device was told to fold them. Pages are drawn on the thread that keeps the choice.
    static FOLDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn fold_legal(on: bool) {
    FOLDED.set(on);
}

/// Where things go across the window.
struct Across {
    /// The size of the page's text. It goes on growing with a screen that is larger than the app's sizes allow for.
    size: f32,
    /// The left edge and width of everything, from the left of what the system leaves free.
    x: f32,
    width: f32,
    /// How wide a column is, and where the second one starts. On a narrow window it starts where the first does.
    column: f32,
    second: f32,
    two: bool,
}

fn across(viewport: &Viewport) -> Across {
    let size = signing_size(viewport);
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let margin = if viewport.tv { size * 3.0 } else { size * 1.25 };
    let (avail, gutter) = (free - margin * 2.0, size * 2.0);
    let two = (avail - gutter) / 2.0 >= size * NARROWEST;
    let widest = if viewport.tv { WIDEST_OF_TWO_FAR } else { WIDEST_OF_TWO };
    let column = if two { (size * widest).min((avail - gutter) / 2.0) } else { (size * WIDEST).min(avail) };
    let width = if two { column * 2.0 + gutter } else { column };
    let x = (free - width) / 2.0;
    Across { size, x, width, column, second: if two { x + column + gutter } else { x }, two }
}

/// The accent for words: taken some of the way to the text's colour, so that it reads on the page in a dark theme and
/// in a light one.
fn accent_text(theme: &Theme) -> Rgba {
    let (Rgba(accent), Rgba(text)) = (theme.accent, theme.text);
    Rgba(std::array::from_fn(|at| ((u16::from(accent[at]) * 2 + u16::from(text[at])) / 3) as u8))
}

/// The picture that stands before a way in.
fn way_icon(key: &str) -> String {
    use crate::settings_icons::named;
    match key {
        reaching::ENTER_CODE => named("Keyboard"),
        reaching::SCAN => QR.into(),
        reaching::PASTE => named("Link"),
        AWAY_CODE => named("Tv"),
        PAIR => named("Key"),
        reaching::FORGOTTEN => named("Help"),
        _ => named("File"),
    }
}

/// What a page is drawn with.
struct Page<'a> {
    theme: &'a Theme,
    size: f32,
    /// Seen from across a room.
    far: bool,
    order: u32,
    scroller: Option<usize>,
    /// How large the button of what else can be done with a server is.
    dots: f32,
}

/// What a button is for, which says how strongly it is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Main,
    Other,
    /// Words alone, for what is beside the point of the page.
    Quiet,
}

/// A button: its name, its words, and a line under them that says what it does.
/// Words under the usual size, `usual` of it: in a headset never under 1.2 degrees, which is nine tenths of it.
fn small_print(size: f32, usual: f32) -> f32 {
    size * if crate::host::in_headset() { usual.max(0.9) } else { usual }
}

struct Press<'a> {
    key: &'static str,
    title: &'a str,
    note: Option<&'a str>,
    kind: Kind,
    works: bool,
}

impl<'a> Press<'a> {
    fn new(key: &'static str, title: &'a str, note: Option<&'a str>) -> Self {
        Self { key, title: said(title), note: note.map(said), kind: Kind::Other, works: true }
    }
}

impl Page<'_> {
    fn focus(&mut self) -> Option<Focus> {
        self.order += 1;
        Some(Focus { order: self.order, group: None })
    }

    fn title_style(&self, colour: Rgba) -> TextStyle {
        TextStyle::new(self.size * 0.95, colour).bold().centered().lines(2)
    }

    fn note_style(&self, colour: Rgba) -> TextStyle {
        TextStyle::new(small_print(self.size, 0.8), colour).centered().lines(3)
    }

    /// How tall the words of a button are in that much room.
    fn words_height(&self, text: &mut dyn TextMeasure, press: &Press<'_>, width: f32) -> (f32, f32) {
        let room = width - self.size * 1.2;
        let title = text.measure(press.title, &self.title_style(self.theme.text), room).height;
        let note = press.note.map_or(0.0, |note| text.measure(note, &self.note_style(self.theme.text), room).height);
        (title, note)
    }

    fn button(&mut self, scene: &mut Scene, text: &mut dyn TextMeasure, press: &Press<'_>, rect: Rect) {
        let theme = self.theme;
        let (fill, ink, under, border) = match press.kind {
            Kind::Main => (theme.accent, theme.on_accent, theme.on_accent, None),
            Kind::Other => (theme.card, theme.text, theme.text_secondary, Some((1.0, theme.border))),
            // The list's order is something to do here, so it says so; the links under the page stay out of the way.
            Kind::Quiet if press.key == SAVED_FIRST => (Rgba([0; 4]), accent_text(theme), theme.text_secondary, None),
            Kind::Quiet => (Rgba([0; 4]), theme.text_secondary, theme.text_secondary, None),
        };
        let radius = theme.button_radius(rect.h.min(self.size * 2.8), self.far);
        let paint = Paint::Box { fill: Fill::Solid(fill), radius, border };
        let focus = self.focus();
        let node = scene.push(press.key, rect, self.scroller, paint);
        node.focus = focus;
        node.action = press.works.then_some(Action::App(press.key));
        let access = Access::new(Role::Button, press.title);
        node.access = Some(match press.note {
            Some(note) => access.value(note.to_owned()),
            None => access,
        });
        let (title, note) = self.words_height(text, press, rect.w);
        let (x, room) = (rect.x + self.size * 0.6, rect.w - self.size * 1.2);
        let y = rect.y + (rect.h - title - note) / 2.0;
        let paint = Paint::Text { text: press.title.into(), style: self.title_style(ink) };
        scene.push(&format!("{}/label", press.key), Rect::new(x, y, room, title), self.scroller, paint);
        if let Some(words) = press.note {
            let paint = Paint::Text { text: words.into(), style: self.note_style(under) };
            scene.push(&format!("{}/note", press.key), Rect::new(x, y + title, room, note), self.scroller, paint);
        }
    }

    /// Ways in as the rows of one card: a picture, what it is with a line about it under, and where it goes. One card
    /// of rows is quieter than a wall of buttons, so the servers stay the first thing seen. The away-from-home card is
    /// edged in the accent. Returns where the card ends.
    fn stack(
        &mut self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        (list, away): (&[Press<'_>], bool),
        (x, mut y, width): (f32, f32, f32),
    ) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let (inset, icon) = (size * 0.3, size * 1.25);
        // From the card's edge to the words, and from the words to its other edge.
        let (before, after) = (size * 3.1, size * 2.0);
        let room = width - before - after;
        let title_style = |ink| TextStyle::new(size * 0.95, ink).bold().lines(2);
        let note_style = |ink| TextStyle::new(size * 0.8, ink).lines(3);
        let heights: Vec<(f32, f32, f32)> = list
            .iter()
            .map(|press| {
                let title = text.measure(press.title, &title_style(theme.text), room).height;
                let note = press.note.map_or(0.0, |note| text.measure(note, &note_style(theme.text), room).height);
                (title, note, (title + note + size * 0.8).max(size * 2.9))
            })
            .collect();
        let card = Rect::new(x, y, width, heights.iter().map(|(.., tall)| tall).sum::<f32>() + inset * 2.0);
        let edge = if away {
            let Rgba([r, g, b, _]) = theme.accent;
            Rgba([r, g, b, 120])
        } else {
            theme.border
        };
        let radius = size * 0.8;
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, edge)) };
        scene.push(&format!("ways/{}", list.first().map_or("", |press| press.key)), card, self.scroller, paint);
        y += inset;
        for (number, (press, (title, note, tall))) in list.iter().zip(heights).enumerate() {
            let main = press.kind == Kind::Main;
            let (fill, ink, under) = if main {
                (theme.accent, theme.on_accent, theme.on_accent)
            } else {
                (Rgba([0; 4]), theme.text, theme.text_secondary)
            };
            if number > 0 && !main && list[number - 1].kind != Kind::Main {
                let line = Rect::new(x + before, y, width - before - size * 0.8, 1.0);
                let paint = Paint::Box { fill: Fill::Solid(theme.border), radius: 0.0, border: None };
                scene.push(&format!("{}/line", press.key), line, self.scroller, paint);
            }
            let rect = Rect::new(x + inset, y, width - inset * 2.0, tall);
            let paint = Paint::Box { fill: Fill::Solid(fill), radius: radius - inset, border: None };
            let focus = self.focus();
            let node = scene.push(press.key, rect, self.scroller, paint);
            node.focus = focus;
            node.action = press.works.then_some(Action::App(press.key));
            let access = Access::new(Role::Button, press.title);
            node.access = Some(match press.note {
                Some(note) => access.value(note.to_owned()),
                None => access,
            });
            let place = Rect::new(x + (before - icon) / 2.0 + inset, y + (tall - icon) / 2.0, icon, icon);
            let colour = if main { theme.on_accent } else { accent_text(theme) };
            let paint = Paint::Icon { name: way_icon(press.key).into(), color: colour };
            scene.push(&format!("{}/icon", press.key), place, self.scroller, paint);
            let top = y + (tall - title - note) / 2.0;
            let paint = Paint::Text { text: press.title.into(), style: title_style(ink) };
            scene.push(&format!("{}/label", press.key), Rect::new(x + before, top, room, title), self.scroller, paint);
            if let Some(words) = press.note {
                let paint = Paint::Text { text: words.into(), style: note_style(under) };
                let place = Rect::new(x + before, top + title, room, note);
                scene.push(&format!("{}/note", press.key), place, self.scroller, paint);
            }
            let arrow = size * 0.8;
            let place = Rect::new(x + width - arrow - size * 0.8, y + (tall - arrow) / 2.0, arrow, arrow);
            let paint = Paint::Icon { name: CHEVRON.into(), color: under };
            scene.push(&format!("{}/chevron", press.key), place, self.scroller, paint);
            y += tall;
        }
        y + inset
    }

    /// A small picture of the connection away from home: this device, a line that says it is encrypted, the server.
    /// Where that doesn't fit on one line it stands one under the other. Returns where it ends.
    fn diagram(&mut self, scene: &mut Scene, text: &mut dyn TextMeasure, (x, y, width): (f32, f32, f32)) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let style = |ink| TextStyle::new(small_print(size, 0.8), ink).bold().lines(1);
        let words = [("This device", theme.text), ("Encrypted", accent_text(theme)), ("Your server", theme.text)];
        let wide: Vec<f32> = words.iter().map(|(word, ink)| text.measure(word, &style(*ink), 10_000.0).width).collect();
        let (gap, least, pad) = (size * 0.5, size * 1.5, size * 0.6);
        let tall = size * 1.7;
        let taken = wide.iter().sum::<f32>() + pad * 2.0 + gap * 4.0;
        let across = taken + least * 2.0 <= width;
        let dash = (width - taken) / 2.0;
        let mut at = (x, y);
        for (number, ((word, ink), wide)) in words.into_iter().zip(wide).enumerate() {
            let pill = number == 1;
            let outer = if pill { wide + pad * 2.0 } else { wide };
            let left = if across { at.0 } else { x + (width - outer) / 2.0 };
            if pill {
                let Rgba([r, g, b, _]) = theme.accent;
                let paint = Paint::Box { fill: Fill::Solid(Rgba([r, g, b, 40])), radius: tall / 2.0, border: None };
                scene.push("away/pill", Rect::new(left, at.1, outer, tall), self.scroller, paint);
            }
            let inside = Rect::new(left + if pill { pad } else { 0.0 }, at.1 + (tall - size * 1.1) / 2.0, wide + 1.0, size * 1.1);
            let paint = Paint::Text { text: word.into(), style: style(ink) };
            scene.push(&format!("away/word/{number}"), inside, self.scroller, paint);
            if !across {
                at.1 += tall;
                continue;
            }
            at.0 += outer + gap;
            if number < 2 {
                // Short strokes with room between them.
                let (stroke, mut from) = (size * 0.3, 0.0);
                let mut count = 0;
                while from + stroke <= dash {
                    let line = Rect::new(at.0 + from, at.1 + tall / 2.0, stroke, 1.5);
                    let paint = Paint::Box { fill: Fill::Solid(theme.text_secondary), radius: 0.0, border: None };
                    scene.push(&format!("away/dash/{number}/{count}"), line, self.scroller, paint);
                    from += stroke * 1.8;
                    count += 1;
                }
                at.0 += dash + gap;
            }
        }
        let end = if across { y + tall } else { at.1 };
        let spoken = "This device connects to your server over an encrypted connection.";
        scene.push("away/diagram", Rect::new(x, y, width, end - y), self.scroller, Paint::None).access =
            Some(Access::new(Role::Text, spoken));
        end + size * 0.6
    }

    /// What the connection away from home promises, each with a tick, side by side where they fit.
    fn promises(&mut self, scene: &mut Scene, text: &mut dyn TextMeasure, (x, y, width): (f32, f32, f32)) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let style = TextStyle::new(small_print(size, 0.8), theme.text).lines(2);
        let (icon, gap) = (size * 0.9, size * 0.35);
        let room = width - icon - gap;
        let sizes = PROMISES.map(|words| {
            let wide = text.measure(words, &style, 10_000.0).width.min(room);
            (wide, text.measure(words, &style, wide + 1.0).height)
        });
        let between = size * 1.2;
        let both: f32 = sizes.iter().map(|(wide, _)| icon + gap + wide).sum::<f32>() + between;
        let across = both <= width;
        let mut at = (if across { x + (width - both) / 2.0 } else { x }, y);
        let mut end = y;
        for (number, (words, (wide, high))) in PROMISES.into_iter().zip(sizes).enumerate() {
            let left = if across { at.0 } else { x + (width - icon - gap - wide) / 2.0 };
            let paint = Paint::Icon { name: TICK.into(), color: accent_text(theme) };
            let place = Rect::new(left, at.1 + (high - icon) / 2.0, icon, icon);
            scene.push(&format!("away/tick/{number}"), place, self.scroller, paint);
            let place = Rect::new(left + icon + gap, at.1, wide + 1.0, high);
            let paint = Paint::Text { text: words.into(), style: style.clone() };
            scene.push(&format!("away/promise/{number}"), place, self.scroller, paint).access =
                Some(Access::new(Role::Text, words));
            end = end.max(at.1 + high);
            if across {
                at.0 += icon + gap + wide + between;
            } else {
                at.1 += high + gap;
            }
        }
        end
    }

    /// Short buttons two to a row, each half as wide, where their words fit so; one that is alone on the last row, or
    /// too long for half, has the whole width. Returns where they end.
    fn pairs(
        &mut self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        list: &[Press<'_>],
        (x, mut y, width): (f32, f32, f32),
    ) -> f32 {
        let (gap, tall) = (self.size * 0.5, self.size * 2.75);
        let half = (width - gap) / 2.0;
        let style = self.title_style(self.theme.text);
        let fits: Vec<bool> = list
            .iter()
            .map(|press| text.measure(press.title, &style, 10_000.0).width <= half - self.size * 1.2)
            .collect();
        let mut at = 0;
        while at < list.len() {
            if fits[at] && fits.get(at + 1) == Some(&true) {
                self.button(scene, text, &list[at], Rect::new(x, y, half, tall));
                self.button(scene, text, &list[at + 1], Rect::new(x + half + gap, y, half, tall));
                at += 2;
            } else {
                self.button(scene, text, &list[at], Rect::new(x, y, width, tall));
                at += 1;
            }
            y += tall + gap;
        }
        y
    }

    /// Some words in the middle of a column. Returns where they end.
    fn words(
        &self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        (key, words, role): (&str, &str, Role),
        style: TextStyle,
        (x, y, width): (f32, f32, f32),
    ) -> f32 {
        let height = text.measure(words, &style, width).height;
        let paint = Paint::Text { text: words.into(), style };
        scene.push(key, Rect::new(x, y, width, height), self.scroller, paint).access = Some(Access::new(role, words));
        y + height
    }

    /// The heading of a column, with a rule to either side of it where there is room.
    fn section(&self, scene: &mut Scene, text: &mut dyn TextMeasure, words: &str, (x, y, width): (f32, f32, f32)) -> f32 {
        let words = said(words);
        let (theme, size) = (self.theme, self.size);
        let style = TextStyle::new(size * 0.9, theme.text_secondary).bold().centered().lines(2);
        let wide = text.measure(words, &style, 10_000.0).width;
        let end = self.words(scene, text, (&format!("heading/{words}"), words, Role::Heading), style, (x, y, width));
        let rule = (width - wide) / 2.0 - size * 0.9;
        if rule > size * 1.5 {
            for (side, left) in [("left", x), ("right", x + width - rule)] {
                let place = Rect::new(left, y + (end - y) / 2.0, rule, 1.0);
                let paint = Paint::Box { fill: Fill::Solid(theme.border), radius: 0.0, border: None };
                scene.push(&format!("heading/{words}/{side}"), place, self.scroller, paint);
            }
        }
        end + size * 0.6
    }

    /// A line of help, or of what is going on, in a column.
    fn note(&self, scene: &mut Scene, text: &mut dyn TextMeasure, words: &str, role: Role, at: (f32, f32, f32)) -> f32 {
        let style = TextStyle::new(small_print(self.size, 0.875), self.theme.text_secondary).centered().lines(8);
        let key = format!("note/{words}");
        self.words(scene, text, (&key, said(words), role), style, at) + self.size * 0.5
    }

    /// The app's mark and then its name, with "Media" in the accent, in the middle. Returns where they end.
    fn lockup(&self, scene: &mut Scene, text: &mut dyn TextMeasure, (x, y, width): (f32, f32, f32)) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let words = [("Witty", theme.text), ("Media", accent_text(theme)), ("Client", theme.text)];
        let full = TextStyle::new(size * 1.3, theme.text).bold();
        let name: f32 = words.iter().map(|(word, _)| text.measure(word, &full, 10_000.0).width).sum();
        // With very large text on a narrow screen the whole lockup is drawn smaller, to stay on it.
        let size = size * (width / (name + size * 2.625)).min(1.0);
        let side = size * 2.0;
        let style = |ink| TextStyle::new(size * 1.3, ink).bold();
        let wide: Vec<f32> = words.iter().map(|(word, ink)| text.measure(word, &style(*ink), 10_000.0).width).collect();
        let gap = size * 0.625;
        let left = x + (width - side - gap - wide.iter().sum::<f32>()) / 2.0;
        // The mark is drawn on a grid of 64: a rounded tile, a ring, and the triangle that says play.
        let unit = side / 64.0;
        let tile = Paint::Box { fill: Fill::Solid(theme.card), radius: unit * 14.0, border: Some((1.0, theme.border)) };
        scene.push("lockup/tile", Rect::new(left, y, side, side), self.scroller, tile);
        let ring = Rect::new(left + unit * 9.5, y + unit * 9.5, unit * 45.0, unit * 45.0);
        let paint = Paint::Box {
            fill: Fill::Solid(Rgba([0; 4])),
            radius: ring.w / 2.0,
            border: Some((unit * 5.0, theme.accent)),
        };
        scene.push("lockup/ring", ring, self.scroller, paint);
        let paint = Paint::Icon { name: PLAY.into(), color: theme.accent };
        scene.push("lockup/play", Rect::new(left, y, side, side), self.scroller, paint);
        let mut at = left + side + gap;
        for (number, ((word, ink), wide)) in words.into_iter().zip(&wide).enumerate() {
            let rect = Rect::new(at, y + (side - size * 1.65) / 2.0, wide + 2.0, size * 1.65);
            let paint = Paint::Text { text: word.into(), style: style(ink) };
            scene.push(&format!("lockup/word/{number}"), rect, self.scroller, paint);
            at += wide;
        }
        let name = Rect::new(left, y, at - left, side);
        scene.push("lockup", name, self.scroller, Paint::None).access =
            Some(Access::new(Role::Text, "WittyMediaClient"));
        y + side + size * 0.75
    }

    /// The server's mark over its name, in the middle, with the fingerprint to compare under them.
    fn server(
        &self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        at: face::At<'_>,
        (x, y, width): (f32, f32, f32),
    ) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let side = size * 2.8;
        at.face.badge(scene, theme, "server/mark", Rect::new(x + (width - side) / 2.0, y, side, side), None);
        let line = Rect::new(x, y + side + size * 0.25, width, size * 1.6);
        scene.push("server", line, None, Paint::None).access = Some(Access::new(Role::Text, &*at.face.name));
        at.face.draw_name(scene, text, "server/name", line, None, (size * 1.2, theme.text, true));
        let mut y = line.bottom();
        if let Some(print) = at.fingerprint {
            let words = format!("Fingerprint {print}");
            let style = TextStyle::new(small_print(size, 0.8), theme.text_secondary).centered();
            y = self.words(scene, text, ("server/print", &words, Role::Text), style, (x, y, width));
        }
        if at.reach != Reach::Unknown {
            let place = Rect::new(x, y, width, size * 1.15);
            reaching::reach_mark(scene, text, theme, "server/reach", place, None, size, at.reach, true);
            y = place.bottom();
        }
        y + size * 0.75
    }

    /// The page's heading, and a line under it.
    fn heading(
        &self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        (title, lead): (&str, &str),
        (x, y, width): (f32, f32, f32),
    ) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let (title, lead) = (said(title), said(lead));
        let style = TextStyle::new(size * 1.6, theme.text).bold().centered().lines(3);
        let y = self.words(scene, text, ("title", title, Role::Heading), style, (x, y, width)) + size * 0.25;
        let style = TextStyle::new(size, theme.text_secondary).centered().lines(10);
        self.words(scene, text, ("intro", lead, Role::Text), style, (x, y, width)) + size
    }

    /// What is under both columns: the logs, the credits, and whose a server is.
    fn foot(
        &mut self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        logs: bool,
        (x, mut y, width): (f32, f32, f32),
    ) -> f32 {
        let size = self.size;
        let mut list = Vec::new();
        if logs && !crate::host::in_headset() {
            list.push(Press { kind: Kind::Quiet, ..Press::new(reaching::LOGS, "Open logs folder", None) });
        }
        // A television's first screen has a small way to what the app is made of, and no small print under it.
        let words = if self.far { "About" } else { "Open-source credits" };
        let credits = Press::new(crate::credits_screens::OPEN, words, None);
        list.push(Press { kind: Kind::Quiet, ..credits });
        if crate::keys_page::offered() && !crate::host::in_headset() {
            list.push(Press { kind: Kind::Quiet, ..Press::new(KEYS, "Keyboard shortcuts", None) });
        }
        let narrow = width.min(size * 32.0);
        y = self.pairs(scene, text, &list, (x + (width - narrow) / 2.0, y, narrow));
        if self.far {
            return y;
        }
        let short = width.min(size * 12.0);
        let under = x + (width - short) / 2.0;
        if FOLDED.get() {
            let show = Press { kind: Kind::Quiet, ..Press::new(LEGAL_SHOW, "Legal notice", None) };
            return self.pairs(scene, text, &[show], (under, y, short));
        }
        let style = TextStyle::new(small_print(size, 0.875), self.theme.text_secondary).centered().lines(8);
        // A paragraph's width, in a headset too: a line across the whole panel is more than a head should turn for.
        let wide = width.min(size * READ);
        let y = self.words(scene, text, ("legal", LEGAL, Role::Text), style, (x + (width - wide) / 2.0, y, wide));
        let hide = Press { kind: Kind::Quiet, ..Press::new(LEGAL_HIDE, "Hide", None) };
        self.pairs(scene, text, &[hide], (under, y + size * 0.5, short))
    }
}

/// What is said under a server's name: where it is, who is signed in to it, and when it was last used. How it is
/// connected has its own mark under this.
fn state_line(card: &Card, mut fits: impl FnMut(&str) -> bool) -> String {
    let told = match card.line.strip_prefix("Reached ") {
        Some(when) => format!("Last used {when}"),
        None => card.line.strip_prefix("Found on your network · ").unwrap_or(&card.line).to_owned(),
    };
    let who = card.who.as_deref().unwrap_or("");
    // Where and who on one line, when on the next.
    let joined = |words: [&str; 2]| words.into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" · ");
    let mut first = joined([card.address.as_str(), who]);
    if !fits(&first) {
        first =
            [card.address.as_str(), who].into_iter().filter(|words| !words.is_empty()).collect::<Vec<_>>().join("\n");
    }
    let lines = [first, told];
    lines.into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// One server: its mark, its name with what is to be known of it beside, and a line of where it is, who is signed in
/// and when it was last used. One used before has a button for what else can be done with it. Returns where the row
/// ends.
fn server_row(
    page: &mut Page<'_>,
    scene: &mut Scene,
    text: &mut dyn TextMeasure,
    (key, card): (&'static str, &Card),
    more: Option<&'static str>,
    (x, y, width): (f32, f32, f32),
) -> f32 {
    let (theme, size, scroller) = (page.theme, page.size, page.scroller);
    let gap = size * 0.4;
    let beside = width >= size * 28.0;
    // One button at the row's end has what else can be done with it.
    let more_w = page.dots;
    // What has focus on a television grows, and its ring stands further out: neither lies over the button beside it.
    let apart = if page.far { size } else { gap };
    let card_w = width - if more.is_some() { more_w + apart } else { 0.0 };
    let side = size * if beside { 2.4 } else { 2.0 };
    let mark_x = x + size * 0.6;
    let at = mark_x + side + size * 0.7;
    let arrow = size * 0.9;
    let ring = size * 1.2;
    let end = x + card_w - size * 0.5 - arrow - gap;
    let room = end - at - if card.asked.is_some() { ring + gap } else { 0.0 };

    let name_style = TextStyle::new(size, theme.text).bold();
    let tag_style = |ink| TextStyle::new(small_print(size, 0.7), ink).bold().centered();
    let tags: Vec<(Tag, f32)> = card
        .tags
        .iter()
        .map(|tag| (*tag, text.measure(tag.words(), &tag_style(theme.text), 10_000.0).width + size))
        .collect();
    let tags_w: f32 = tags.iter().map(|(_, wide)| wide + gap).sum();
    let name_w = text.measure(&card.face.name, &name_style, 10_000.0).width + size * 0.3;
    // The pills follow the name where there is room, and have a row of their own where there isn't.
    let after_name = name_w + tags_w <= room;
    let small = TextStyle::new(small_print(size, 0.8), theme.text_secondary);
    let line_words = state_line(card, |words| text.measure(words, &small, 10_000.0).width <= room);
    let line_style = TextStyle::new(small_print(size, 0.8), theme.text_secondary).lines(4);
    let line_h = text.measure(&line_words, &line_style, room).height;
    // Across a room the small lines are as large as the others, and take as much room.
    let lined = |part: f32| size * if page.far { part.max(1.25) } else { part };
    let pill_h = size * if page.far { 1.4 } else { 1.15 };
    let own_h = if card.own.is_some() { lined(1.1) } else { 0.0 };
    let tags_h = if after_name || tags.is_empty() { 0.0 } else { pill_h + size * 0.35 };
    let mark_h = if card.reach == Reach::Unknown { 0.0 } else { lined(1.15) };
    let body = size * 1.35 + own_h + line_h + mark_h + tags_h;
    let high = (body + size).max(size * 3.6).max(if more.is_some() { more_w } else { 0.0 });

    let rect = Rect::new(x, y, card_w, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border: Some((1.0, theme.border)) };
    let focus = page.focus();
    let node = scene.push(key, rect, scroller, paint);
    node.focus = focus;
    node.action = Some(Action::App(key));
    let mut spoken = card.face.name.clone();
    if let Some(own) = &card.own {
        spoken.push_str(", ");
        spoken.push_str(&own.name);
    }
    let state = card.reach.words().unwrap_or("");
    let tagged = card.tags.iter().map(|tag| tag.words());
    for words in
        [line_words.replace('\n', ", ").as_str(), state].into_iter().filter(|words| !words.is_empty()).chain(tagged)
    {
        spoken.push_str(", ");
        spoken.push_str(words);
    }
    node.access = Some(Access::new(Role::Button, spoken));

    let mark = Rect::new(mark_x, y + (high - side) / 2.0, side, side);
    card.face.badge(scene, theme, &format!("{key}/mark"), mark, scroller);
    let top = y + (high - body) / 2.0;
    let name = Rect::new(at, top, if after_name { name_w.min(room) } else { room }, size * 1.35);
    card.face.draw_name(scene, text, &format!("{key}/name"), name, scroller, (size, theme.text, false));
    let mut under = name.bottom();
    if let Some(own) = &card.own {
        let place = Rect::new(at, under, room, size);
        let look = (size * 0.75, theme.text_secondary, false);
        own.draw_name(scene, text, &format!("{key}/own"), place, scroller, look);
        under += own_h;
    }
    let line = Rect::new(at, under, room, line_h);
    scene.push(&format!("{key}/line"), line, scroller, Paint::Text { text: line_words, style: line_style });
    let place = Rect::new(at, under + line_h, room, mark_h);
    reaching::reach_mark(scene, text, theme, &format!("{key}/reach"), place, scroller, size, card.reach, false);
    let (mut tag_x, tag_y) =
        if after_name { (at + name_w + gap, top + (size * 1.35 - pill_h) / 2.0) } else { (at, under + line_h + mark_h + size * 0.25) };
    for (number, (tag, wide)) in tags.into_iter().enumerate() {
        let (fill, ink) = match tag {
            Tag::InUse | Tag::LastUsed => (theme.accent, theme.on_accent),
            Tag::Stale => (theme.border, theme.danger),
        };
        // In a narrow card the first one starts under the mark instead.
        if number == 0 && !after_name && tag_x + wide > end + 1.0 {
            tag_x = x + size * 0.6;
        }
        if tag_x + wide > end + 1.0 {
            break;
        }
        let pill = Rect::new(tag_x, tag_y, wide, pill_h);
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: pill.h / 2.0, border: None };
        scene.push(&format!("{key}/tag/{number}"), pill, scroller, paint);
        let inside = Rect::new(pill.x, pill.y + (pill.h - size * 0.95) / 2.0, pill.w, size * 0.95);
        let paint = Paint::Text { text: tag.words().to_owned(), style: tag_style(ink) };
        scene.push(&format!("{key}/tag/{number}/words"), inside, scroller, paint);
        tag_x += wide + gap;
    }
    let chevron = Rect::new(x + card_w - size * 0.5 - arrow, y + (high - arrow) / 2.0, arrow, arrow);
    let paint = Paint::Icon { name: CHEVRON.into(), color: theme.text_secondary };
    scene.push(&format!("{key}/chevron"), chevron, scroller, paint);
    if let Some(lit) = card.asked {
        let place = Rect::new(end - ring, y + (high - ring) / 2.0, ring, ring);
        reaching::ring(scene, &format!("{key}/ring"), place, scroller, theme.text, lit);
    }

    if let Some(key) = more {
        let place = Rect::new(rect.right() + apart, y + (high - more_w) / 2.0, more_w, more_w);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border: Some((1.0, theme.border)) };
        let focus = page.focus();
        let node = scene.push(key, place, scroller, paint);
        node.focus = focus;
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Button, format!("More for {}", card.face.name)));
        let icon = more_w * 0.5;
        let inside = Rect::new(place.x + (more_w - icon) / 2.0, place.y + (more_w - icon) / 2.0, icon, icon);
        let paint = Paint::Icon { name: DOTS.into(), color: theme.text };
        scene.push(&format!("{key}/icon"), inside, scroller, paint);
    }
    let mut y = rect.bottom() + gap;
    if let Some(words) = &card.help {
        y = page.note(scene, text, words, Role::Text, (x, y, width));
    }
    y
}

/// Those used before, under their heading, with what can be done to the list.
fn used_before(
    page: &mut Page<'_>,
    scene: &mut Scene,
    text: &mut dyn TextMeasure,
    list: &Servers<'_>,
    (x, mut y, width): (f32, f32, f32),
) -> f32 {
    if list.saved.is_empty() {
        return y;
    }
    y = page.section(scene, text, "Used before", (x, y, width));
    if list.saved.iter().any(|card| card.reach == Reach::Offline && card.help.is_none()) {
        y = page.note(scene, text, IS_OFFLINE, Role::Text, (x, y, width));
    }
    // The one signed in to comes first, and the others stay newest first. Each keeps its own place's key.
    let mut listed: Vec<(usize, &Card)> = list.saved.iter().enumerate().take(MOST_SERVERS).collect();
    listed.sort_by_key(|(_, card)| !card.tags.contains(&Tag::InUse));
    for (at, card) in listed {
        y = server_row(page, scene, text, (saved_names()[at], card), Some(more_names()[at]), (x, y, width));
    }
    let first = if list.saved_first { "Show those on your network first" } else { "Show those used before first" };
    let first = Press { kind: Kind::Quiet, ..Press::new(SAVED_FIRST, first, None) };
    page.pairs(scene, text, &[first], (x, y, width)) + page.size * 0.75
}

/// Those found on the network, or how looking for them goes and what to do.
fn found_here(
    page: &mut Page<'_>,
    scene: &mut Scene,
    text: &mut dyn TextMeasure,
    list: &Servers<'_>,
    (x, mut y, width): (f32, f32, f32),
) -> f32 {
    y = page.section(scene, text, "Found on your network", (x, y, width));
    if !list.found.is_empty() {
        for (at, card) in list.found.iter().enumerate().take(MOST_SERVERS) {
            y = server_row(page, scene, text, (found_names()[at], card), None, (x, y, width));
        }
        return y + page.size * 0.75;
    }
    let none = if list.saved.is_empty() { "No servers found" } else { "No other servers found" };
    let notes: &[(&str, Role)] = match list.search {
        Search::Looking => &[("Looking for servers…", Role::Status), (LOOKING, Role::Text)],
        Search::Denied => &[(NOT_ALLOWED, Role::Status)],
        Search::Looked => &[(none, Role::Status), (TO_TRY, Role::Text)],
    };
    // In a card as wide as a server's, so that the two columns start and end alike.
    let (pad, radius) = (page.size * 0.9, page.size * 0.8);
    let top = y;
    y += pad;
    for &(words, role) in notes {
        y = page.note(scene, text, words, role, (x + pad, y, width - pad * 2.0));
    }
    y += pad - page.size * 0.5;
    let paint = Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius, border: Some((1.0, page.theme.border)) };
    scene.push("found/card", Rect::new(x, top, width, y - top), page.scroller, paint);
    y + page.size * 0.75
}

impl Page<'_> {
    /// For someone who has no server: the two ways to have one, each in a card, side by side where there is room.
    /// A television and a headset open no web page well, so they are told its address alone. Returns where they end.
    fn newcomer(
        &mut self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        (two, tv): (bool, bool),
        (x, y, width): (f32, f32, f32),
    ) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let (gap, pad) = (size * if two { 2.0 } else { 0.75 }, size);
        let wide = if two { (width - gap) / 2.0 } else { width };
        let title = TextStyle::new(size, theme.text).bold().centered().lines(2);
        let body = TextStyle::new(small_print(size, 0.875), theme.text_secondary).centered().lines(12);
        let shown = SERVER_PAGE.trim_start_matches("https://");
        let link = TextStyle::new(small_print(size, 0.75), accent_text(theme)).centered().lines(2);
        let button = !tv && !crate::host::in_headset();
        let parts = [("own", "No server yet?", OWN_SERVER), ("theirs", "Someone else has one?", THEIR_SERVER)];
        // Side by side they are as tall as the taller one.
        let room = wide - pad * 2.0;
        let heights = parts.map(|(part, name, words)| {
            let mut tall = text.measure(name, &title, room).height + size * 0.25 + text.measure(words, &body, room).height;
            if part == "own" {
                tall += if button { size * 3.0 } else { size * 0.25 };
                tall += text.measure(shown, &link, room).height + size * 0.25;
            }
            tall + pad * 1.5
        });
        let tallest = heights[0].max(heights[1]);
        let mut at = (x, y);
        for ((part, name, words), own) in parts.into_iter().zip(heights) {
            let high = if two { tallest } else { own };
            let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
            scene.push(&format!("new/{part}"), Rect::new(at.0, at.1, wide, high), self.scroller, paint);
            let inside = at.0 + pad;
            // Both start at the top, so that their names are level.
            let mut down = at.1 + pad * 0.75;
            down = self.words(scene, text, (&format!("new/{part}/name"), name, Role::Heading), title.clone(), (inside, down, room));
            let place = (inside, down + size * 0.25, room);
            down = self.words(scene, text, (&format!("new/{part}/words"), words, Role::Text), body.clone(), place);
            if part == "own" {
                if button {
                    let narrow = room.min(size * 17.0);
                    // The server's name is one long word: where it doesn't fit the button, the button says less.
                    let whole = text.measure("Get WittyMediaServer", &self.title_style(theme.text), 10_000.0).width;
                    let label = if whole > narrow - size * 1.2 { "Get the server" } else { "Get WittyMediaServer" };
                    let press = Press { kind: Kind::Main, ..Press::new(GET_SERVER, label, None) };
                    let place = Rect::new(inside + (room - narrow) / 2.0, down + size * 0.5, narrow, size * 2.5);
                    self.button(scene, text, &press, place);
                    down += size * 3.0;
                } else {
                    down += size * 0.25;
                }
                self.words(scene, text, ("new/own/link", shown, Role::Text), link.clone(), (inside, down + size * 0.25, room));
            }
            if two {
                at.0 += wide + gap;
            } else {
                at.1 += high + gap;
            }
        }
        if two { y + tallest } else { at.1 - gap }
    }

    /// The one field a server is added by, with what it was recognised as under it and the other two things to do with
    /// a new server beside it: on one line where the window is wide, and stacked where it isn't. A television has its
    /// code first. Returns where it all ends.
    fn add(
        &mut self,
        scene: &mut Scene,
        text: &mut dyn TextMeasure,
        (typed, tv, two, nothing, finger): (&str, bool, bool, bool, bool),
        (x, y, width): (f32, f32, f32),
    ) -> f32 {
        let (theme, size) = (self.theme, self.size);
        let (gap, tall) = (size * 0.5, size * 2.75);
        let y = self.section(scene, text, "Add a server", (x, y, width));
        let read = crate::recognise::recognise(typed);
        let works = read.as_ref().is_some_and(crate::recognise::Recognised::acts);
        // Filled once something is typed: it is then what to press next.
        let typing = !typed.trim().is_empty();
        let go = Press { kind: if typing { Kind::Main } else { Kind::Other }, works, ..Press::new(ADD_GO, "Connect", None) };
        let mut before = Vec::new();
        let mut after = Vec::new();
        if tv {
            let kind = if nothing && !typing { Kind::Main } else { Kind::Other };
            before.push(Press { kind, ..Press::new(AWAY_CODE, "Show a code", None) });
        } else {
            if crate::connect::camera::worth_offering(tv) {
                after.push(Press::new(reaching::SCAN, "Scan a QR code", None));
            }
            if crate::picker::FILES {
                after.push(Press::new(OPEN_FILE, "Open a file", None));
            }
        }
        let style = self.title_style(theme.text);
        let mut wide = |press: &Press<'_>| text.measure(press.title, &style, 10_000.0).width + size * 2.0;
        let go_w = wide(&go);
        let before_w: Vec<f32> = before.iter().map(&mut wide).collect();
        let after_w: Vec<f32> = after.iter().map(&mut wide).collect();
        let taken: f32 = before_w.iter().chain(&after_w).map(|wide| wide + gap).sum::<f32>() + go_w + gap;
        let in_line = two && width - taken >= size * 16.0;
        let bottom;
        if in_line {
            let mut at = x;
            for (press, wide) in before.iter().zip(&before_w) {
                self.button(scene, text, press, Rect::new(at, y, *wide, tall));
                at += wide + gap;
            }
            let field = width - taken;
            self.field(scene, typed, Rect::new(at, y, field, tall));
            at += field + gap;
            self.button(scene, text, &go, Rect::new(at, y, go_w, tall));
            at += go_w + gap;
            for (press, wide) in after.iter().zip(&after_w) {
                self.button(scene, text, press, Rect::new(at, y, *wide, tall));
                at += wide + gap;
            }
            bottom = y + tall + gap;
        } else {
            let mut at = y;
            for press in &before {
                self.button(scene, text, press, Rect::new(x, at, width, tall));
                at += tall + gap;
            }
            self.field(scene, typed, Rect::new(x, at, width - go_w - gap, tall));
            self.button(scene, text, &go, Rect::new(x + width - go_w, at, go_w, tall));
            at += tall + gap;
            bottom = self.pairs(scene, text, &after, (x, at, width));
        }
        let (words, ink) = match &read {
            Some(read) => (read.words(), if works { accent_text(theme) } else { theme.danger }),
            None if !typed.trim().is_empty() => ("Not recognized yet.".to_owned(), theme.text_secondary),
            // A phone, tablet or headset takes no file dropped on it, and a finger can't drag one there.
            None if crate::picker::FILES && !tv && !finger && !crate::host::in_headset() && !cfg!(any(target_os = "android", target_os = "ios", target_os = "visionos")) => {
                (DROPS.to_owned(), theme.text_secondary)
            }
            None => return bottom + size * 0.5,
        };
        let style = TextStyle::new(size * 0.85, ink).centered().lines(3);
        self.words(scene, text, ("add/read", &words, Role::Status), style, (x, bottom, width)) + size * 0.75
    }

    fn field(&mut self, scene: &mut Scene, typed: &str, rect: Rect) {
        let (theme, size) = (self.theme, self.size);
        let radius = theme.button_radius(rect.h, self.far);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, theme.text_secondary)) };
        let focus = self.focus();
        let node = scene.push(ADD, rect, self.scroller, paint);
        node.focus = focus;
        node.action = Some(Action::App(ADD));
        let access = Access::new(Role::TextField, TAKES).value(typed.to_owned());
        node.access = Some(access.typing(Keyboard::Url, Enter::default()));
        let (words, ink) = if typed.is_empty() { (TAKES, theme.text_secondary) } else { (typed, theme.text) };
        let inside = Rect::new(rect.x + size * 0.8, rect.y + (rect.h - size * 1.3) / 2.0, rect.w - size * 1.6, size * 1.3);
        // On a narrow phone the words for the empty field are set a little smaller rather than cut.
        let small = if typed.is_empty() && inside.w < size * 13.5 { size * 0.82 } else { size };
        let style = TextStyle::new(small, ink).lines(1);
        scene.push("add/typed", inside, self.scroller, Paint::Text { text: words.to_owned(), style });
    }
}

/// The start page: the one field a server is added by, and under it the servers used before, those found on the network
/// and the other ways to one, in two columns where there is room. All of it scrolls, so a long list never pushes
/// anything off the screen, and a short page stands in the middle.
pub fn servers(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, list: &Servers<'_>) -> Scene {
    // Not every television says how much of its edges it may cut off.
    let viewport = &safe(viewport);
    let at = across(viewport);
    let size = at.size;
    let mut scene = Scene::new("Servers", viewport.size, theme);
    reaching::glow(&mut scene, theme);
    let insets = viewport.insets;
    // A television's list is as tall as its screen: the way back stands on the first line of the page and scrolls with it.
    let top = insets.top + if list.back && !viewport.tv { size * 4.25 } else { 0.0 };
    let room = if list.undo.is_some() { size * 4.2 } else { 0.0 };
    let area = Rect::new(
        insets.left,
        top,
        viewport.size.0 - insets.left - insets.right,
        (viewport.size.1 - insets.bottom - top - room).max(size * 8.0),
    );
    let scroller = Some(scene.scrollers.len());
    let dots = if viewport.tv { 64.0 * viewport.size.1 / 1296.0 } else { 48.0 };
    let mut page = Page { theme, size, far: viewport.tv, order: 0, scroller, dots };
    let first_node = scene.nodes.len();
    // What scrolls is placed from the corner of the room the system leaves free, which the list starts at.
    let (left_edge, second) = (at.x, at.second);

    let y = page.lockup(&mut scene, text, (left_edge, 0.0, at.width));
    let nothing = list.saved.is_empty() && list.found.is_empty();
    let words = if nothing {
        ("Welcome", FIRST_LEAD)
    } else {
        ("Find your server", "Pick your WittyMediaServer, or add one.")
    };
    let mut y = page.heading(&mut scene, text, words, (left_edge, y, at.width));
    // With no server used before and none found, how to have one comes before how to add it.
    if nothing {
        y = page.newcomer(&mut scene, text, (at.two, viewport.tv), (left_edge, y, at.width)) + size;
    }
    let asked = (list.typed, viewport.tv, at.two, nothing, list.finger);
    let y = page.add(&mut scene, text, asked, (left_edge, y, at.width)) + size * 0.5;

    // With no server used before, those found start the first column rather than leave it bare.
    // With neither, looking takes the first column and the other ways the second.
    let found_first = !list.saved_first || list.saved.is_empty();
    let first = if found_first { found_here } else { used_before };
    let then = if found_first { used_before } else { found_here };
    let left_node = scene.nodes.len();
    let left = first(&mut page, &mut scene, text, list, (left_edge, y, at.column));
    let mut right = if at.two { y } else { left };
    let right_node = scene.nodes.len();
    // With no server found there is nothing to press in that group, so the other ways come first in the second column,
    // where the arrows from a server reach them.
    let ways_first = at.two && !found_first && list.found.is_empty() && !list.saved.is_empty();
    if !ways_first {
        right = then(&mut page, &mut scene, text, list, (second, right, at.column));
    }

    let mut ways = vec![Press::new(reaching::ENTER_CODE, "Enter a code", Some("Type a signed-in device's code."))];
    if !viewport.tv && witty_shell::system::can_copy() {
        ways.push(Press::new(reaching::PASTE, "Paste a link", Some("Use a link or code you copied.")));
    }
    if !viewport.tv {
        ways.push(Press::new(AWAY_CODE, "Show a code", Some(SHOWN_CODE)));
    } else if crate::connect::camera::worth_offering(true) {
        ways.push(Press::new(reaching::SCAN, "Scan a QR code", Some("Point the camera at a device's code.")));
    }
    right = page.section(&mut scene, text, "Connect away from home", (second, right, at.column));
    // The ways come first, level with the first server, so that the arrows reach across from it.
    right = page.stack(&mut scene, text, (&ways, true), (second, right, at.column)) + size * 0.5;
    right = page.note(&mut scene, text, AWAY_WORDS, Role::Text, (second, right, at.column));
    let (mark, before) = (scene.nodes.len(), right);
    right = page.diagram(&mut scene, text, (second, right, at.column));
    right = page.promises(&mut scene, text, (second, right, at.column)) + size * 0.75;
    // A remote scrolls only to what it can press, and nothing under this picture can be: on a television where it
    // doesn't fit, it is left out rather than cut off. The words above say the same.
    if viewport.tv && right + viewport.size.1 * 0.1 > area.h {
        scene.nodes.truncate(mark);
        right = before;
    }
    if ways_first {
        right = then(&mut page, &mut scene, text, list, (second, right, at.column));
    }

    // With no server to list, the shorter column stands against the middle of the other.
    if nothing && at.two && left < right {
        let down = (right - left) / 2.0;
        for node in &mut scene.nodes[left_node..right_node] {
            node.rect.y += down;
        }
    }

    let end = page.foot(&mut scene, text, false, (left_edge, left.max(right), at.width));

    // A television may cut off its edges.
    let least = if viewport.tv { viewport.size.1 * 0.05 } else { size * 0.75 };
    let above = ((area.h - end) / 2.0).max(least);
    for node in &mut scene.nodes[first_node..] {
        node.rect.y += above;
    }
    let content = end + above + size * 0.75;
    let most = (content - area.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("servers/list"),
        parent: None,
        viewport: area,
        axis: Axis::Vertical,
        content,
        offset: list.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let chosen =
        list.chosen.filter(|at| *at < list.saved.len().min(MOST_SERVERS)).map(|at| NodeId::of(saved_names()[at]));
    // A server on the list comes first. With none, a television starts on its code, and anything else in the field.
    let server = if found_first && !list.found.is_empty() { Some(found_names()[0]) } else { None }
        .or_else(|| (!list.saved.is_empty()).then(|| saved_names()[0]))
        .or_else(|| (!list.found.is_empty()).then(|| found_names()[0]));
    let empty = if viewport.tv { AWAY_CODE } else { ADD };
    scene.default_focus = chosen.or_else(|| Some(NodeId::of(server.unwrap_or(empty))));

    if let Some(words) = list.undo {
        let width = at.column;
        let x = insets.left + at.x + (at.width - width) / 2.0;
        let bar = Rect::new(x, viewport.size.1 - insets.bottom - size * 4.0, width, size * 3.4);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
        scene.push("undo/bar", bar, None, paint).access = Some(Access::new(Role::Status, words));
        let label = Rect::new(bar.x + size, bar.y + (bar.h - size * 1.3) / 2.0, bar.w - size * 8.0, size * 1.3);
        let style = TextStyle::new(size, theme.text);
        scene.push("undo/words", label, None, Paint::Text { text: words.to_owned(), style });
        let button = Rect::new(bar.right() - size * 7.0, bar.y + size * 0.4, size * 6.4, bar.h - size * 0.8);
        let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: button.h / 2.0, border: None };
        let node = scene.push(UNDO_REMOVE, button, None, paint);
        node.focus = Some(Focus { order: 10_000, group: None });
        node.action = Some(Action::App(UNDO_REMOVE));
        node.access = Some(Access::new(Role::Button, "Undo"));
        let inside = Rect::new(button.x, button.y + (button.h - size * 1.3) / 2.0, button.w, size * 1.3);
        let style = TextStyle::new(size, theme.on_accent).bold().centered();
        scene.push("undo/label", inside, None, Paint::Text { text: "Undo".into(), style });
    }
    // Drawn last, so that focus doesn't start on it.
    if list.back {
        let first = scene.nodes.len();
        back(&mut scene, viewport, theme, size, CANCEL, true);
        if viewport.tv {
            for node in &mut scene.nodes[first..] {
                node.rect.y += above - safe(viewport).insets.top;
                node.scroller = scroller;
            }
        }
    }
    scene
}

/// The sign-in step: the address, the name and the password, and beside or under them the other ways to sign in.
pub fn sign_in(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    fields: &[Field<'_>],
    problem: Option<&str>,
    busy: bool,
    server: Option<face::At<'_>>,
    logs: bool,
) -> Scene {
    let viewport = &safe(viewport);
    // In a headset typing is the slowest way in, so signing in with a phone comes first there, and nothing asks for a
    // link to be pasted. Its panel is wide and low: the two ways stand beside each other, so that the password and the
    // button under it are seen without scrolling.
    let headset = crate::host::in_headset();
    let mut at = across(viewport);
    let size = at.size;
    if headset && !at.two {
        let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
        let gutter = size * 1.5;
        let column = (size * WIDEST_OF_TWO).min((free - size * 2.5 - gutter) / 2.0);
        let width = column * 2.0 + gutter;
        let x = (free - width) / 2.0;
        at = Across { size, x, width, column, second: x + column + gutter, two: true };
    }
    let insets = viewport.insets;
    let mut scene = Scene::new("Connect", viewport.size, theme);
    reaching::glow(&mut scene, theme);
    let mut page = Page { theme, size, far: viewport.tv, order: 0, scroller: None, dots: 0.0 };
    let first_node = scene.nodes.len();
    let x = insets.left + at.x;
    let second = insets.left + at.second;

    let y = match server {
        Some(server) => page.server(&mut scene, text, server, (x, 0.0, at.width)),
        None => page.lockup(&mut scene, text, (x, 0.0, at.width)),
    };
    let paste = "Type its address, or paste an invite link.";
    let paste = if witty_shell::system::can_copy() && !headset && !viewport.tv { paste } else { "Type its address." };
    let y = page.heading(&mut scene, text, ("Connect to your server", paste), (x, y, at.width));
    let title = if headset { "Sign in with your phone" } else { "Use a code instead" };
    let code = (PAIR, title, "Approve it on a signed-in device.", !busy);
    let others = [
        (reaching::ENTER_CODE, "Enter a code", "Type a signed-in device's code.", !busy),
        (reaching::SCAN, "Scan a QR code", "Point the camera at a device's code.", !busy),
        (AWAY_CODE, "Show a code", SHOWN_CODE, !busy),
        (OPEN_FILE, "Open a file", INVITED_BY_FILE, !busy),
        (reaching::FORGOTTEN, "Forgotten password?", "What to do if it is lost.", true),
    ];
    let ways = std::iter::once(code)
        .chain(others)
        .filter(|(key, ..)| *key != reaching::SCAN || crate::connect::camera::worth_offering(viewport.tv))
        .filter(|(key, ..)| *key != OPEN_FILE || (crate::picker::FILES && !viewport.tv))
        .map(|(key, title, note, works)| Press { works, ..Press::new(key, title, Some(note)) })
        .collect::<Vec<_>>();
    // The form is on the left, or on the right in a headset, where the code comes first.
    let (form_x, ways_x) = if headset { (second, x) } else { (x, second) };
    let mut beside = y;
    if headset {
        let top = page.section(&mut scene, text, "Without typing", (ways_x, y, at.column));
        beside = page.stack(&mut scene, text, (&ways, false), (ways_x, top, at.column)) + size * 0.75;
    }

    let left = page.section(&mut scene, text, "With a name and password", (form_x, y, at.column));
    let corner = theme.button_radius(size * 2.8, viewport.tv);
    let mut form = Form { scene, text, x: form_x, width: at.column, y: left, order: page.order, size, corner };
    field_rows(&mut form, theme, fields);
    if let Some(problem) = problem {
        let style = TextStyle::new(size * 0.95, theme.danger).centered().lines(4);
        form.line("problem", problem, style, Role::Alert);
        form.y += size * 0.8;
    }
    let words = if busy { "Connecting…" } else { "Sign in" };
    form.button(CONNECT, words, (theme.accent, theme.on_accent), !busy);
    let Form { mut scene, text, y: left, order, .. } = form;
    page.order = order;
    let hint = "Or leave both empty to pick a profile, if the server lists them.";
    let left = page.note(&mut scene, text, hint, Role::Text, (form_x, left - size * 0.3, at.column)) + size * 0.75;

    let mut right = beside;
    if !headset {
        let top = if at.two { y } else { left };
        let top = page.section(&mut scene, text, "Other ways to sign in", (ways_x, top, at.column));
        right = page.stack(&mut scene, text, (&ways, false), (ways_x, top, at.column)) + size * 0.75;
    }
    let end = page.foot(&mut scene, text, logs, (x, left.max(right), at.width));

    // In the middle of what is under the way back, or from there down when it is taller: then it all scrolls.
    let top = insets.top + size * 4.25;
    let above = top + ((viewport.size.1 - insets.bottom - top - end - size * 2.0) / 2.0).max(0.0);
    for node in &mut scene.nodes[first_node..] {
        node.rect.y += above;
    }
    // Back to the start page, where servers are found and chosen.
    back(&mut scene, viewport, theme, size, CHANGE_SERVER, !busy);
    // A television and a headset have no way to type that isn't slow, so they start on the code.
    let typed = fields.first().map(|field| field.key);
    scene.default_focus = if (viewport.tv || headset) && !busy { Some(PAIR) } else { typed }.map(NodeId::of);
    scene
}

/// The way back, at the top left of the window.
pub(crate) fn back(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, key: &'static str, works: bool) {
    // A television may cut off its edges.
    let (insets, off) = (safe(viewport).insets, if viewport.tv { 0.0 } else { size * 0.75 });
    let rect = Rect::new(insets.left + off, insets.top + off, size * 5.5, size * 2.75);
    let paint = Paint::Box { fill: Fill::Solid(Rgba([0; 4])), radius: rect.h / 2.0, border: None };
    let node = scene.push(key, rect, None, paint);
    node.focus = Some(Focus { order: 0, group: None });
    node.action = works.then_some(Action::App(key));
    node.access = Some(Access::new(Role::Button, said("Back")));
    let side = size * 1.2;
    // The chevron of the server rows, turned round.
    let arrow = Rect::new(rect.x + size * 0.7, rect.y + (rect.h - side) / 2.0, side, side);
    let paint = Paint::Icon { name: "outline:M15.5 4L17 5.5L10.5 12L17 18.5L15.5 20l-8-8z".into(), color: theme.text };
    scene.push(&format!("{key}/arrow"), arrow, None, paint);
    let inside = Rect::new(arrow.right() + size * 0.2, rect.y + (rect.h - size * 1.3) / 2.0, size * 3.2, size * 1.3);
    let style = TextStyle::new(size, theme.text).bold();
    scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: said("Back").into(), style });
}

#[cfg(test)]
mod tests {
    use witty_scene::{Direction, TextSize, step};

    use super::*;

    struct Even;

    impl TextMeasure for Even {
        fn measure(&mut self, text: &str, style: &TextStyle, width: f32) -> TextSize {
            let all = text.chars().count() as f32 * style.size * 0.5;
            let lines = (all / width).ceil().max(1.0);
            TextSize { width: all.min(width), height: lines * style.size * 1.25, lines: lines as _ }
        }
    }

    #[test]
    fn a_televisions_margin_is_left_once_on_each_side() {
        let list = Servers {
            saved: &[],
            found: &[],
            saved_first: true,
            scrolled: None,
            undo: None,
            search: Search::Looked,
            chosen: None,
            back: false,
            typed: "",
            finger: false,
        };
        let mut insets = witty_scene::Insets::default();
        (insets.left, insets.right) = (115.0, 115.0);
        let viewport = Viewport { size: (2304.0, 1296.0), scale: 1.0, insets, tv: true, comfort: Default::default() };
        let scene = servers(&viewport, &Theme::default(), &mut Even, &list);
        let inside = 2304.0 - 230.0;
        let scrolled: Vec<_> = scene.nodes.iter().filter(|node| node.scroller.is_some()).collect();
        let left = scrolled.iter().map(|node| node.rect.x).fold(f32::MAX, f32::min);
        let right = scrolled.iter().map(|node| node.rect.right()).fold(0.0, f32::max);
        assert!((left - (inside - right)).abs() < 2.0, "{left} and {right} of {inside}");
    }

    #[test]
    fn folded_legal_words_are_a_button_that_spells_them_out() {
        let list = Servers {
            saved: &[],
            found: &[],
            saved_first: true,
            scrolled: None,
            undo: None,
            search: Search::Looked,
            chosen: None,
            back: false,
            typed: "",
            finger: false,
        };
        let viewport = Viewport {
            size: (1440.0, 900.0),
            scale: 1.0,
            insets: Default::default(),
            tv: false,
            comfort: Default::default(),
        };
        let drawn = |folded| {
            fold_legal(folded);
            let scene = servers(&viewport, &Theme::default(), &mut Even, &list);
            fold_legal(false);
            [LEGAL_HIDE, LEGAL_SHOW, "legal"].map(|key| scene.node(NodeId::of(key)).is_some())
        };
        assert_eq!(drawn(false), [true, false, true]);
        assert_eq!(drawn(true), [false, true, false]);
    }

    #[test]
    fn the_arrows_go_across_between_the_columns_and_back() {
        let names = witty_screens::scene::Theme::default();
        let card = Card {
            face: face::Face::new("Den".into(), None, None, &names),
            own: None,
            help: None,
            address: "media.example".into(),
            who: None,
            line: String::new(),
            tags: Vec::new(),
            asked: None,
            reach: Reach::Unknown,
        };
        let saved = [card];
        let list = Servers {
            saved: &saved,
            found: &[],
            saved_first: true,
            scrolled: None,
            undo: None,
            search: Search::Looked,
            chosen: None,
            back: false,
            typed: "",
            finger: false,
        };
        let viewport = Viewport {
            size: (1440.0, 900.0),
            scale: 1.0,
            insets: Default::default(),
            tv: false,
            comfort: Default::default(),
        };
        let scene = servers(&viewport, &Theme::default(), &mut Even, &list);
        let at = |id| scene.node(id).expect("a node").rect;
        let card = NodeId::of(saved_names()[0]);
        let address = NodeId::of(reaching::ENTER_CODE);
        // Right goes by the card's own button to the other column, and Left comes back to this one.
        let mut here = card;
        for _ in 0..4 {
            if at(here).x >= at(address).x {
                break;
            }
            here = step(&scene, Some(here), Direction::Right).expect("somewhere to the right");
        }
        assert!(at(here).x >= at(address).x, "the other column is reached from a server");
        let back = step(&scene, Some(address), Direction::Left).expect("somewhere to the left");
        assert!(at(back).right() <= at(address).x, "and left of it again from there");
        // Up and Down stay in the column they are in.
        let under = step(&scene, Some(address), Direction::Down).expect("the next way");
        assert_eq!(at(under).x, at(address).x);
        assert_eq!(step(&scene, Some(under), Direction::Up), Some(address));
    }
}
