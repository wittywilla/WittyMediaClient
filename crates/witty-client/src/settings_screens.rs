//! The settings pages, drawn: a title, what the page holds, in a list that scrolls, and a button to go back.
//! What a page holds is `settings::Item`; this only lays it out. Every button and line is named by [`ACT`] and its place
//! in the page, so the app maps a press to what [`crate::settings::acts_of`] says is there.

use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Range, Rect, Rgba, Role, Scene, Scroller,
    TextMeasure, TextStyle, Theme,
};
use witty_screens::ServerName;
use witty_shell::Viewport;

use crate::brand;
use crate::screens::{Chip as Button, Typed, base, chip, choices, column, numbered, sample, typed};
use crate::settings::{Card, Chip, Field, Item, Letter, Note, Tone};

/// What a button or line is named, with its place among the page's.
pub const ACT: &str = "pref/";
/// The most buttons and lines one page has: a name has eighty letters, and the colours and the badge add about a
/// hundred more.
pub const MOST_ACTS: usize = 320;
/// Goes back, or ends settings from the first page.
pub const BACK: &str = "pref/back";

pub fn act_name(at: usize) -> Option<&'static str> {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, ACT, MOST_ACTS).get(at).copied()
}

/// What a place along a page's bars is named, with its number: a hundred to each bar, in the order the page has them.
const SLIDE: &str = "pref/slide/";
const PLACES: usize = 100;
const MOST_BARS: usize = 4;

fn slide_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, SLIDE, PLACES * MOST_BARS)
}

/// Which bar of the page was pressed, and how far along it: 0 at its start and 1 at its end.
pub fn slid(name: &str) -> Option<(usize, f64)> {
    let at = crate::screens::numbered_by(name, SLIDE)?;
    Some((at / PLACES, (at % PLACES) as f64 / (PLACES - 1) as f64))
}

/// The surface of a remote to move a finger over.
pub const PAD: &str = "pref/pad";

/// The bar of the page that a node is of, by its number, and where it is in the window.
pub fn bar_of(scene: &Scene, id: NodeId) -> Option<(usize, Rect)> {
    let at = slide_names().iter().position(|name| NodeId::of(name) == id)?;
    let bar = at / PLACES;
    let place = |at: usize| Some(scene.on_screen(scene.node(NodeId::of(slide_names()[at]))?).0);
    let (first, last) = (place(bar * PLACES)?, place(bar * PLACES + PLACES - 1)?);
    Some((bar, Rect::new(first.x, first.y, last.right() - first.x, first.h)))
}

/// What a page is drawn from.
pub struct Show<'a> {
    pub title: &'a str,
    pub items: &'a [Item],
    pub note: Option<&'a Note>,
    pub busy: bool,
    pub scrolled: Option<f32>,
    pub fresh: bool,
    /// What the frame draws the server's name with.
    pub names: &'a witty_screens::scene::Theme,
    /// What the button at the foot says.
    pub leaving: &'static str,
}

fn rgba(colour: witty_screens::scene::Colour) -> Rgba {
    Rgba(colour.parts())
}

/// How wide some words are, with the room a space takes when they begin or end with one.
fn wide(text: &mut dyn TextMeasure, words: &str, style: &TextStyle) -> f32 {
    let measure = |text: &mut dyn TextMeasure, words: &str| text.measure(words, style, 10_000.0).width;
    if words.trim() == words {
        return measure(text, words);
    }
    measure(text, &format!("|{words}|")) - measure(text, "||")
}

pub fn page(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, show: &Show<'_>) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new(show.title, viewport.size, theme);
    let chip_h = size * 2.6;
    let mut y = viewport.insets.top + size;

    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(show.title, &style, width).height;
    let paint = Paint::Text { text: show.title.into(), style };
    let node = scene.push("pref/title", Rect::new(x, y, width, height), None, paint);
    let mut access = Access::new(Role::Heading, show.title);
    access.level = 1;
    node.access = Some(access);
    y += height + size * 0.8;

    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let mut foot = bar_y;
    let said = match (show.note, show.busy) {
        (Some(note), _) => Some((note.words.as_str(), if note.bad { theme.danger } else { theme.text }, note.bad)),
        (None, true) => Some(("Working…", theme.text_secondary, false)),
        (None, false) => None,
    };
    if let Some((words, ink, alert)) = said {
        let style = TextStyle::new(size * 0.95, ink).lines(4);
        let height = text.measure(words, &style, width).height;
        foot -= height + size * 0.6;
        let paint = Paint::Text { text: words.to_owned(), style };
        let node = scene.push("pref/note", Rect::new(x, foot, width, height), None, paint);
        node.access = Some(Access::new(if alert { Role::Alert } else { Role::Status }, words));
    }
    let back = show.leaving;
    let focus = Focus { order: 1_000_000, group: Some("pref/bar".into()) };
    let button = Button {
        key: BACK,
        words: back,
        spoken: back.into(),
        rect: Rect::new(x, bar_y, width, chip_h),
        works: true,
        chosen: None,
        group: None,
        focus,
        scroller: None,
        plain: (theme.card, theme.text),
    };
    chip(&mut scene, theme, size, button);

    let list = Rect::new(x, y, width, (foot - size * 0.6 - y).max(chip_h));
    scene.scrollers.push(Scroller {
        id: NodeId::of(&format!("pref/list/{}", show.title)),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut laid = Laying {
        scene: &mut scene,
        theme,
        text,
        size,
        width: list.w,
        scroller,
        top: 0.0,
        act: 0,
        bars: 0,
        order: 0,
        first: None,
        heading: String::new(),
        names: show.names,
        groups: 0,
        shape: viewport.size.1 / viewport.size.0.max(1.0),
    };
    for (at, item) in show.items.iter().enumerate() {
        laid.item(at, item);
    }
    let (content, first) = (laid.top + size, laid.first);
    let most = (content - list.h).max(0.0);
    scene.scrollers[0].content = content;
    scene.scrollers[0].offset = show.scrolled.filter(|_| !show.fresh).unwrap_or(0.0).clamp(0.0, most);
    scene.default_focus = Some(NodeId::of(first.unwrap_or(BACK)));
    scene
}

struct Laying<'a> {
    scene: &'a mut Scene,
    theme: &'a Theme,
    text: &'a mut dyn TextMeasure,
    size: f32,
    width: f32,
    scroller: Option<usize>,
    top: f32,
    /// How many buttons and lines the items had so far.
    act: usize,
    /// How many bars they had.
    bars: usize,
    order: u32,
    first: Option<&'static str>,
    /// The words of the last heading, which name the choices under it.
    heading: String,
    names: &'a witty_screens::scene::Theme,
    groups: usize,
    /// How tall the window is for its width.
    shape: f32,
}

impl Laying<'_> {
    fn focus(&mut self, group: Option<String>) -> Focus {
        self.order += 1;
        Focus { order: 1_000 + self.order, group }
    }

    /// The next button or line's name.
    fn take(&mut self) -> Option<&'static str> {
        let name = act_name(self.act);
        self.act += 1;
        if self.first.is_none() {
            self.first = name;
        }
        name
    }

    fn words(&mut self, key: &str, words: &str, style: TextStyle, role: Role, level: u8) -> f32 {
        let height = self.text.measure(words, &style, self.width).height;
        let rect = Rect::new(0.0, self.top, self.width, height);
        let node = self.scene.push(key, rect, self.scroller, Paint::Text { text: words.to_owned(), style });
        let mut access = Access::new(role, words);
        access.level = level;
        node.access = Some(access);
        height
    }

    fn item(&mut self, at: usize, item: &Item) {
        let size = self.size;
        match item {
            Item::Heading(words) => {
                self.heading.clone_from(words);
                if at > 0 {
                    self.top += size * 0.9;
                }
                let style = TextStyle::new(size * 0.9, self.theme.text_secondary).bold().lines(2);
                self.top += self.words(&format!("pref/item/{at}"), words, style, Role::Heading, 2) + size * 0.4;
            }
            Item::Text(words, tone) => {
                let ink = match tone {
                    Tone::Plain => self.theme.text,
                    Tone::Quiet => self.theme.text_secondary,
                    Tone::Bad => self.theme.danger,
                    Tone::Good => self.theme.accent,
                };
                let style = TextStyle::new(size * 0.95, ink).lines(60);
                let role = Role::Text;
                self.top += self.words(&format!("pref/item/{at}"), words, style, role, 0) + size * 0.5;
            }
            Item::Row { label, value, press: _ } => self.row(at, label, value, None),
            Item::Person { avatar, label, value, press: _ } => {
                let (top, key) = (self.top, act_name(self.act));
                self.row(at, label, value, None);
                if let Some(key) = key {
                    let side = size * 2.0;
                    let rect = Rect::new(size * 0.6, top + size * 0.5, side, side);
                    avatar.draw(self.scene, &format!("{key}/avatar"), rect, self.scroller, None);
                    // The words make room for the picture.
                    let label = NodeId::of(&format!("pref/item/{at}/label"));
                    if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == label) {
                        node.rect.x = size * 3.2;
                    }
                }
            }
            Item::Avatar(avatar, whose) => {
                let side = size * 6.0;
                let rect = Rect::new((self.width - side) / 2.0, self.top, side, side);
                let key = format!("pref/item/{at}");
                avatar.draw(self.scene, &key, rect, self.scroller, None);
                if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(&key)) {
                    node.access = Some(Access::new(Role::Image, whose.clone()));
                }
                self.top += side + size * 0.8;
            }
            Item::Switch { label, on, works, .. } => self.switch(at, label, *on, *works),
            Item::Chips(chips) => self.chips(at, chips),
            Item::Picture(url) => {
                let side = size * 9.0;
                let rect = Rect::new(0.0, self.top, side, side);
                let paint = Paint::Image {
                    url: url.clone(),
                    fill: false,
                    radius: size * 0.4,
                    placeholder: self.theme.background,
                };
                self.scene.push(&format!("pref/item/{at}"), rect, self.scroller, paint);
                self.top += side + size * 0.6;
            }
            Item::Pad => {
                let rect = Rect::new(0.0, self.top, self.width, size * 12.0);
                let paint = Paint::Box {
                    fill: Fill::Solid(self.theme.card),
                    radius: size,
                    border: Some((1.0, self.theme.border)),
                };
                // No stop for the keys, and nothing for a screen reader: the buttons under it say what they are.
                self.scene.push(PAD, rect, self.scroller, paint).action = Some(Action::App(PAD));
                let style = TextStyle { align: witty_scene::Align::Center, ..TextStyle::new(size * 0.9, self.theme.text_secondary) };
                let words = Paint::Text { text: "Swipe to move, tap for OK".into(), style };
                let middle = Rect::new(0.0, self.top + size * 5.3, self.width, size * 1.4);
                self.scene.push("pref/pad/words", middle, self.scroller, words);
                self.top += size * 12.8;
            }
            Item::Slider { label, value, range, .. } => self.slider(at, label, value, *range),
            Item::Letters(letters) => self.letters(at, letters),
            Item::Field { field, label, value } => self.field(at, *field, label, value),
            Item::Code(words) => {
                let side = self.width.min(size * 15.0);
                let rect = Rect::new((self.width - side) / 2.0, self.top, side, side);
                let node = self.scene.push(
                    &format!("pref/item/{at}"),
                    rect,
                    self.scroller,
                    Paint::Code { text: words.clone() },
                );
                node.access = Some(Access::new(Role::Image, "A QR code for your authenticator app"));
                self.top += side + size * 0.6;
            }
            Item::Mono(lines) => {
                for (number, line) in lines.iter().enumerate() {
                    let style = TextStyle::new(size * 1.15, self.theme.text).bold().lines(3);
                    self.top +=
                        self.words(&format!("pref/item/{at}/{number}"), line, style, Role::Text, 0) + size * 0.3;
                }
                self.top += size * 0.3;
            }
            Item::Name(server) => self.name(at, server),
            Item::Cards(cards) => self.cards(at, cards),
            Item::Sample(small, label) => {
                // As wide as the page, unless that makes it taller than what can be seen at once.
                let tall = small.size.1 / small.size.0.max(1.0);
                let width = self.width.min(self.size * 22.0 / tall.max(0.01));
                let at_ = Rect::new((self.width - width) / 2.0, self.top, width, width * tall);
                self.scene.embed(&format!("pref/item/{at}"), small, at_, self.scroller, label);
                self.top += at_.h + self.size * 0.8;
            }
        }
    }

    fn switch(&mut self, at: usize, label: &str, on: bool, works: bool) {
        let _ = works;
        self.row(at, label, if on { "On" } else { "Off" }, Some(on));
    }

    fn row(&mut self, at: usize, label: &str, value: &str, state: Option<bool>) {
        let size = self.size;
        let Some(key) = self.take() else { return };
        let height = size * 3.0;
        let rect = Rect::new(0.0, self.top, self.width, height);
        let focus = self.focus(None);
        let paint = Paint::Box {
            fill: Fill::Solid(self.theme.card),
            radius: size * 0.8,
            border: Some((1.0, self.theme.border)),
        };
        let node = self.scene.push(key, rect, self.scroller, paint);
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(match state {
            Some(on) => Access::new(Role::Switch, label).checked(on),
            None => {
                Access::new(Role::Button, if value.is_empty() { label.to_owned() } else { format!("{label}, {value}") })
            }
        });
        let pad = size * 0.9;
        let style = TextStyle::new(size, self.theme.text).bold();
        let mid = (height - size * 1.3) / 2.0;
        let label_w = self.text.measure(label, &style, self.width).width.min(self.width - pad * 2.0);
        let inner = Rect::new(pad, self.top + mid, label_w + 4.0, size * 1.3);
        self.scene.push(
            &format!("pref/item/{at}/label"),
            inner,
            self.scroller,
            Paint::Text { text: label.into(), style },
        );
        let more = if value.is_empty() { "›".to_owned() } else { format!("{value}  ›") };
        let quiet = TextStyle::new(size * 0.9, self.theme.text_secondary).lines(1);
        let room = (self.width - pad * 3.0 - label_w).max(size * 4.0);
        let right = Rect::new(self.width - pad - room, self.top + mid, room, size * 1.3);
        let quiet = TextStyle { align: witty_scene::Align::Right, ..quiet };
        self.scene.push(
            &format!("pref/item/{at}/value"),
            right,
            self.scroller,
            Paint::Text { text: more, style: quiet },
        );
        self.top += height + size * 0.5;
    }

    /// A bar with what it says above it, a knob, and a hundred places to press.
    fn slider(&mut self, at: usize, label: &str, value: &str, range: Range) {
        let size = self.size;
        let style = TextStyle::new(size * 0.95, self.theme.text).bold().lines(1);
        let rect = Rect::new(0.0, self.top, self.width, size * 1.3);
        let words = Paint::Text { text: format!("{label} · {value}"), style };
        self.scene.push(&format!("pref/item/{at}"), rect, self.scroller, words);
        self.top += size * 1.5;
        let Some(key) = self.take() else { return };
        let (tall, knob, thick) = (size * 2.4, size * 1.1, size * 0.35);
        let along = ((range.now - range.min) / (range.max - range.min).max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
        let track = Rect::new(knob / 2.0, self.top + (tall - thick) / 2.0, self.width - knob, thick);
        let line = |color| Paint::Box { fill: Fill::Solid(color), radius: thick / 2.0, border: None };
        self.scene.push(&format!("{key}/track"), track, self.scroller, line(self.theme.border));
        let done = Rect { w: track.w * along, ..track };
        self.scene.push(&format!("{key}/done"), done, self.scroller, line(self.theme.accent));
        let there = Rect::new(track.x + track.w * along - knob / 2.0, self.top + (tall - knob) / 2.0, knob, knob);
        let round = Paint::Box { fill: Fill::Solid(self.theme.text), radius: knob / 2.0, border: None };
        self.scene.push(&format!("{key}/knob"), there, self.scroller, round);
        // A stop of its own, so that left and right move it and not the highlight.
        let focus = self.focus(None);
        let hit = Rect::new(0.0, self.top, self.width, tall);
        let node = self.scene.push(key, hit, self.scroller, Paint::None);
        node.focus = Some(focus);
        node.action = Some(Action::App(key));
        node.access = Some(Access::new(Role::Slider, label).value(value).range(range));
        let part = track.w / PLACES as f32;
        for (place, name) in slide_names().iter().skip(self.bars * PLACES).take(PLACES).enumerate() {
            let rect = Rect::new(track.x + part * place as f32, self.top, part, tall);
            self.scene.push(name, rect, self.scroller, Paint::None).action = Some(Action::App(name));
        }
        self.bars += 1;
        self.top += tall + size * 0.4;
    }

    fn chips(&mut self, at: usize, chips: &[Chip]) {
        let size = self.size;
        let (height, gap) = (size * 2.6, size * 0.5);
        let style = TextStyle::new(size * 0.9, self.theme.text).bold();
        let mut left = 0.0;
        let mut line = 0;
        self.groups += 1;
        let mut group = format!("pref/chips/{}/{line}", self.groups);
        // Choices of which one is chosen are told as a group, named by the heading above them.
        let choosing = !chips.is_empty() && chips.iter().all(|chip| chip.radio);
        let choices_of = choosing.then(|| {
            let rect = Rect::new(0.0, self.top, self.width, height);
            choices(self.scene, &format!("pref/choices/{at}"), rect, self.scroller, self.heading.clone())
        });
        for chip_of in chips {
            let swatch = if !chip_of.swatches.is_empty() || chip_of.shape.is_some() {
                size * (1.76 + 0.7 * chip_of.swatches.len().saturating_sub(1) as f32)
            } else {
                0.0
            };
            let wanted =
                (wide(self.text, &chip_of.words, &style) + size * 1.6 + swatch).max(size * 3.0).min(self.width);
            if left > 0.0 && left + wanted > self.width {
                left = 0.0;
                line += 1;
                self.top += height + gap;
                self.groups += 1;
                group = format!("pref/chips/{}/{line}", self.groups);
            }
            let Some(key) = self.take() else { return };
            let focus = self.focus(Some(group.clone()));
            let rect = Rect::new(left, self.top, wanted, height);
            let plain = match (chip_of.main, chip_of.danger) {
                (true, _) => (self.theme.accent, self.theme.on_accent),
                (false, true) => (self.theme.card, self.theme.danger),
                (false, false) => (self.theme.card, self.theme.text),
            };
            let button = Button {
                key,
                words: &chip_of.words,
                spoken: chip_of.spoken.clone(),
                rect,
                works: chip_of.works,
                chosen: chip_of.radio.then_some(chip_of.chosen),
                group: choices_of,
                focus,
                scroller: self.scroller,
                plain,
            };
            chip(self.scene, self.theme, size, button);
            for (nth, hex) in chip_of.swatches.iter().enumerate() {
                let left = rect.x + size * (0.5 + 0.7 * nth as f32);
                let square = Rect::new(left, rect.y + (height - size * 1.1) / 2.0, size * 1.1, size * 1.1);
                sample(self.scene, &format!("{key}/swatch{nth}"), square, hex, self.theme, self.scroller);
            }
            if let Some(outline) = chip_of.shape {
                let square =
                    Rect::new(rect.x + size * 0.5, rect.y + (height - size * 1.1) / 2.0, size * 1.1, size * 1.1);
                let color = if chip_of.chosen { self.theme.on_accent } else { self.theme.text };
                let paint = Paint::Icon { name: format!("outline:{outline}"), color };
                self.scene.push(&format!("{key}/shape"), square, self.scroller, paint);
            }
            left += wanted + gap;
        }
        self.top += height + size * 0.6;
    }

    /// Choices with a picture each, two beside each other, or more where the window is taller than it is wide.
    fn cards(&mut self, at: usize, cards: &[Card]) {
        let size = self.size;
        let (gap, pad) = (size * 0.8, size * 0.6);
        let per = if self.shape > 1.0 && self.width > size * 30.0 { 3 } else { 2 };
        let width = (self.width - gap * (per - 1) as f32) / per as f32;
        let picture = (width - pad * 2.0, (width - pad * 2.0) * self.shape);
        let bold = TextStyle::new(size, self.theme.text).bold();
        let quiet = TextStyle::new(size * 0.85, self.theme.text_secondary).lines(3);
        let rows = cards.len().div_ceil(per);
        let whole = Rect::new(0.0, self.top, self.width, 0.0);
        let group = choices(self.scene, &format!("pref/choices/{at}"), whole, self.scroller, self.heading.clone());
        for (row, line) in cards.chunks(per).enumerate() {
            let tall = |text: &mut dyn TextMeasure, words: &str, style: &TextStyle| {
                if words.is_empty() { 0.0 } else { text.measure(words, style, picture.0).height }
            };
            let words_h = line.iter().map(|card| tall(self.text, &card.words, &bold)).fold(0.0, f32::max);
            let detail_h = line.iter().map(|card| tall(self.text, &card.detail, &quiet)).fold(0.0, f32::max);
            let height = pad * 3.0 + picture.1 + words_h + detail_h;
            for (number, card) in line.iter().enumerate() {
                let Some(key) = self.take() else { return };
                if card.chosen {
                    self.first = Some(key);
                }
                let rect = Rect::new(number as f32 * (width + gap), self.top, width, height);
                let focus = self.focus(Some(format!("pref/cards/{at}/{row}")));
                let border = if card.chosen { (size * 0.18, self.theme.accent) } else { (1.0, self.theme.border) };
                let fill = Fill::Solid(self.theme.card);
                let paint = Paint::Box { fill, radius: size * 0.8, border: Some(border) };
                let node = self.scene.push(key, rect, self.scroller, paint);
                node.focus = Some(focus);
                node.action = Some(Action::App(key));
                let spoken = [card.words.as_str(), card.detail.as_str()];
                let spoken: Vec<&str> = spoken.into_iter().filter(|words| !words.is_empty()).collect();
                node.access = Some(Access::new(Role::Radio, spoken.join(". ")).checked(card.chosen).inside(group));
                let (x, y) = (rect.x + pad, rect.y + pad);
                let there = Rect::new(x, y, picture.0, picture.1);
                let name = format!("{key}/picture");
                match &card.scene {
                    Some(small) => {
                        self.scene.embed(&name, small, there, self.scroller, "");
                        // The card says what it is a picture of.
                        if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(&name)) {
                            node.access = None;
                        }
                    }
                    None => {
                        let paint =
                            Paint::Box { fill: Fill::Solid(self.theme.border), radius: size * 0.4, border: None };
                        self.scene.push(&name, there, self.scroller, paint);
                    }
                }
                let under = y + picture.1 + pad;
                let words = Paint::Text { text: card.words.clone(), style: bold };
                self.scene.push(&format!("{key}/label"), Rect::new(x, under, picture.0, words_h), self.scroller, words);
                if !card.detail.is_empty() {
                    let words = Paint::Text { text: card.detail.clone(), style: quiet };
                    let rect = Rect::new(x, under + words_h, picture.0, detail_h);
                    self.scene.push(&format!("{key}/detail"), rect, self.scroller, words);
                }
            }
            self.top += height + if row + 1 < rows { gap } else { size * 0.8 };
        }
    }

    fn letters(&mut self, at: usize, letters: &[Letter]) {
        let size = self.size;
        let (side, gap) = (size * 2.4, size * 0.35);
        let per = (((self.width + gap) / (side + gap)).floor() as usize).max(1);
        for (line, row) in letters.chunks(per).enumerate() {
            self.groups += 1;
            let group = format!("pref/letters/{at}/{line}");
            for (number, letter) in row.iter().enumerate() {
                let Some(key) = self.take() else { return };
                let focus = self.focus(Some(group.clone()));
                let rect = Rect::new(number as f32 * (side + gap), self.top, side, side);
                let shown = if letter.letter.is_whitespace() { "␣".to_owned() } else { letter.letter.to_string() };
                let spoken = if letter.letter.is_whitespace() { "space".to_owned() } else { letter.letter.to_string() };
                let spoken = format!("{spoken}, letter {}", letter.at + 1);
                let button = Button {
                    key,
                    words: &shown,
                    spoken: spoken.clone(),
                    rect,
                    works: true,
                    chosen: Some(letter.chosen),
                    group: None,
                    focus,
                    scroller: self.scroller,
                    plain: (self.theme.card, self.theme.text),
                };
                chip(self.scene, self.theme, size, button);
                // A letter is picked or not, which is a tick box and not one of several choices.
                if let Some(node) = self.scene.nodes.iter_mut().find(|node| node.id == NodeId::of(key)) {
                    node.access = Some(Access::new(Role::Checkbox, spoken).checked(letter.chosen));
                }
            }
            self.top += side + gap;
        }
        self.top += size * 0.4;
    }

    fn field(&mut self, at: usize, field: Field, label: &str, value: &str) {
        let size = self.size;
        let Some(key) = self.take() else { return };
        let style = TextStyle::new(size * 0.85, self.theme.text_secondary).lines(2);
        let label_h = self.text.measure(label, &style, self.width).height;
        let rect = Rect::new(0.0, self.top, self.width, label_h);
        self.scene.push(
            &format!("pref/item/{at}/label"),
            rect,
            self.scroller,
            Paint::Text { text: label.into(), style },
        );
        self.top += label_h + size * 0.25;
        let focus = self.focus(None);
        let rect = Rect::new(0.0, self.top, self.width, size * 2.6);
        let count = value.chars().count();
        // A secret never says what it holds, only how much.
        let (shown, spoken) = if field.secret() {
            ("•".repeat(count), format!("{count} characters"))
        } else {
            (value.to_owned(), value.to_owned())
        };
        let line = Typed { key, label, shown: &shown, spoken, rect, focus, scroller: self.scroller };
        typed(self.scene, self.theme, size, line);
        self.top += rect.h + size * 0.7;
    }

    /// The server's name as the frame draws it: its badge, then the name run by run.
    fn name(&mut self, at: usize, server: &ServerName) {
        let size = self.size;
        let names = self.names;
        let pad = size * 0.8;
        let badge = size * 3.0;
        let height = badge + pad * 2.0;
        let card = Rect::new(0.0, self.top, self.width, height);
        let fill = rgba(names.role("Frame", "background"));
        let border = rgba(names.role("Frame", "border"));
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.8, border: Some((1.0, border)) };
        let key = format!("pref/item/{at}");
        let node = self.scene.push(&key, card, self.scroller, paint);
        node.access = Some(Access::new(Role::Text, format!("Preview of the name: {}", server.name)));
        let badge_rect = Rect::new(pad, self.top + pad, badge, badge);
        let surface = rgba(names.role("Frame", "surface"));
        let paint = Paint::Box { fill: Fill::Solid(surface), radius: badge / 4.0, border: Some((1.0, border)) };
        self.scene.push(&format!("{key}/badge"), badge_rect, self.scroller, paint);
        let mark = server.mark.clone();
        let mark = if mark.is_empty() {
            server.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
        } else {
            mark
        };
        let mark_style = TextStyle::new((badge * 0.5).round(), rgba(names.role("Frame", "brand"))).bold().centered();
        let inside = Rect::new(badge_rect.x, badge_rect.y + (badge - badge * 0.62) / 2.0, badge, badge * 0.62);
        self.scene.push(&format!("{key}/mark"), inside, self.scroller, Paint::Text { text: mark, style: mark_style });
        let mut left = pad + badge + pad;
        for (number, run) in brand::runs(server, names).into_iter().enumerate() {
            let mut style = TextStyle::new(size * 1.35, Rgba(run.colour));
            style.weight = if run.bold { 800 } else { 600 };
            let w = wide(self.text, &run.text, &style);
            let room = (self.width - left - pad).max(0.0);
            if room <= 0.0 {
                break;
            }
            let rect = Rect::new(left, self.top + (height - size * 1.7) / 2.0, w.min(room) + 2.0, size * 1.7);
            self.scene.push(&format!("{key}/run/{number}"), rect, self.scroller, Paint::Text { text: run.text, style });
            left += w;
        }
        self.top += height + size * 0.5;
    }
}

/// The name of the button or line at a place among the page's, or none if there are too many.
pub fn which(name: &str) -> Option<usize> {
    crate::screens::numbered_by(name, ACT)
}
