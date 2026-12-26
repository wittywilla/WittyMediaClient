//! The keyboard in the room. A ray or a thumbstick presses its keys, so they are large and few: letters and numbers,
//! two pages of signs, a number pad for codes, and a row of accents for a letter that is held down.
//!
//! A strip at the top shows which field is being filled and what is in it.

use witty_paint::Text;
use witty_scene::{Access, Action, Fill, NodeId, Paint, Rect, Role, Scene, TextMeasure, TextStyle, Theme};

use crate::plate::{Button, Look, Ui, middle, outline};

/// The picture's size in points.
pub const SIZE: (f32, f32) = (1200.0, 674.0);
/// How wide it is and how far from the eyes, in metres, and so how much of the view a point of it takes.
pub const WIDTH: f32 = 0.86;
pub const AWAY: f32 = 0.95;
pub const DEGREES: f32 = WIDTH / AWAY * 57.29578 / SIZE.0;

const EDGE: f32 = 24.0;
/// 16 mm at a metre between keys, and 64 to a key.
const GAP: f32 = 22.0;
const STRIP: (f32, f32) = (24.0, 86.0);
const TOP: f32 = 132.0;
const HIGH: f32 = 86.0;
const WIDE: f32 = SIZE.0 - EDGE * 2.0;
const LETTER: f32 = 32.0;
/// The quieter words: a key's unit is smaller to the eye than a card's.
const SECONDARY: f32 = 27.0;

/// Where the letters are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Qwerty,
    Qwertz,
    Azerty,
}

impl Layout {
    pub const ALL: [Self; 3] = [Self::Qwerty, Self::Qwertz, Self::Azerty];

    /// The one people who speak this language are used to, from a tag such as `de-AT` or `fr_FR.UTF-8`.
    pub fn for_language(tag: &str) -> Self {
        let language = tag.split(['-', '_', '.']).next().unwrap_or("").to_ascii_lowercase();
        match language.as_str() {
            "fr" | "be" => Self::Azerty,
            "de" | "at" | "ch" => Self::Qwertz,
            _ => Self::Qwerty,
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::Qwerty => "QWERTY",
            Self::Qwertz => "QWERTZ",
            Self::Azerty => "AZERTY",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Qwerty => Self::Qwertz,
            Self::Qwertz => Self::Azerty,
            Self::Azerty => Self::Qwerty,
        }
    }

    fn rows(self) -> [&'static str; 3] {
        match self {
            Self::Qwerty => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            Self::Qwertz => ["qwertzuiopü", "asdfghjklöä", "yxcvbnmß"],
            Self::Azerty => ["azertyuiop", "qsdfghjklm", "wxcvbn'"],
        }
    }
}

/// What is being typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Purpose {
    #[default]
    Words,
    /// A server's or a web page's address.
    Address,
    Search,
    Password,
    /// Numbers only, such as a PIN or a pairing code.
    Code,
}

impl Purpose {
    /// What the Enter key says.
    pub const fn enter(self) -> &'static str {
        match self {
            Self::Address => "Go",
            Self::Search => "Search",
            Self::Words | Self::Password | Self::Code => "Done",
        }
    }
}

/// Whether letters come out large.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caps {
    #[default]
    Off,
    /// The next letter only.
    Once,
    /// Until it is pressed again.
    Locked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Letters,
    Signs,
    More,
}

/// What a press came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Did {
    Type(String),
    /// Takes away the last letter.
    Erase,
    Enter,
    Paste,
    Hide,
    /// Only the keyboard itself looks different.
    Look,
}

/// The row of choices of a letter that is held.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Accents {
    /// The key it came from, to stand over it.
    key: String,
    choices: Vec<char>,
}

#[derive(Clone, Debug)]
pub struct Keyboard {
    layout: Layout,
    purpose: Purpose,
    label: String,
    typed: String,
    page: Page,
    caps: Caps,
    accents: Option<Accents>,
    /// A password is shown as it is.
    revealed: bool,
}

/// The letters a held key offers.
pub fn accents(letter: char) -> &'static str {
    match letter {
        'a' => "àáâäãåæ",
        'c' => "çćč",
        'd' => "ðď",
        'e' => "èéêëēėę",
        'i' => "ìíîïī",
        'l' => "ł",
        'n' => "ñń",
        'o' => "òóôöõøœ",
        'r' => "ř",
        's' => "ßśš",
        't' => "þť",
        'u' => "ùúûüū",
        'y' => "ýÿ",
        'z' => "žźż",
        '0' => "°",
        '-' => "–—_",
        '\'' => "’‘‚",
        '"' => "”“„«»",
        '?' => "¿",
        '!' => "¡",
        _ => "",
    }
}

fn upper(letter: char) -> char {
    match letter {
        'ß' => 'ẞ',
        _ => letter.to_uppercase().next().unwrap_or(letter),
    }
}

fn press_of(item: impl Into<String>) -> Action {
    Action::command("keyboard", item)
}

fn item_of(action: &Action) -> Option<&str> {
    match action {
        Action::Command { op, item, .. } if op == "keyboard" => Some(item),
        _ => None,
    }
}

/// What a screen reader calls a sign that it may not say by itself.
fn spoken(sign: &str) -> &str {
    match sign {
        "." => "Period",
        "," => "Comma",
        ":" => "Colon",
        ";" => "Semicolon",
        "/" => "Slash",
        "\\" => "Backslash",
        "-" => "Hyphen",
        "_" => "Underscore",
        "'" => "Apostrophe",
        "\"" => "Quotation mark",
        "(" => "Left parenthesis",
        ")" => "Right parenthesis",
        other => other,
    }
}

/// A key to draw: where, what is on it, and what it does.
struct Key {
    name: String,
    rect: Rect,
    words: String,
    spoken: String,
    icon: Option<&'static str>,
    size: f32,
    look: Look,
    item: String,
}

impl Keyboard {
    /// `language` is the system's tag, which chooses the layout; `label` names the field.
    pub fn new(language: &str, purpose: Purpose, label: impl Into<String>) -> Self {
        Self {
            layout: Layout::for_language(language),
            purpose,
            label: label.into(),
            typed: String::new(),
            page: Page::Letters,
            caps: Caps::Off,
            accents: None,
            revealed: false,
        }
    }

    /// Takes up another field. The layout stays as the person has it.
    pub fn field(&mut self, purpose: Purpose, label: impl Into<String>, typed: impl Into<String>) {
        *self = Self {
            layout: self.layout,
            purpose,
            label: label.into(),
            typed: typed.into(),
            page: Page::Letters,
            caps: Caps::Off,
            accents: None,
            revealed: false,
        };
    }

    /// What the field holds now, after a paste or anything else that didn't come from these keys.
    pub fn set_typed(&mut self, typed: impl Into<String>) {
        self.typed = typed.into();
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    pub fn caps(&self) -> Caps {
        self.caps
    }

    /// The choices that are open over a held letter.
    pub fn choices(&self) -> &[char] {
        self.accents.as_ref().map_or(&[], |accents| &accents.choices)
    }

    /// A key was held down rather than pressed. `None`: it has nothing more to offer, so the press is an ordinary one.
    pub fn held(&mut self, action: &Action) -> Option<Did> {
        let shown = item_of(action)?.strip_prefix("type:")?;
        let mut letters = shown.chars();
        let (letter, None) = (letters.next()?, letters.next()) else { return None };
        let large = letter.is_uppercase();
        let low = letter.to_lowercase().next().unwrap_or(letter);
        // What has a key of its own here isn't offered again.
        let own = self.layout.rows().concat();
        let choices: Vec<char> = accents(low)
            .chars()
            .filter(|choice| !own.contains(*choice))
            .map(|choice| if large { upper(choice) } else { choice })
            .collect();
        if choices.is_empty() {
            return None;
        }
        self.accents = Some(Accents { key: shown.to_owned(), choices });
        Some(Did::Look)
    }

    pub fn press(&mut self, action: &Action) -> Option<Did> {
        let item = item_of(action)?;
        // Anything pressed closes the row of accents.
        let open = self.accents.take().is_some();
        if let Some(words) = item.strip_prefix("type:") {
            self.typed.push_str(words);
            if self.caps == Caps::Once {
                self.caps = Caps::Off;
            }
            return Some(Did::Type(words.to_owned()));
        }
        Some(match item {
            "erase" => {
                self.typed.pop();
                Did::Erase
            }
            "enter" => Did::Enter,
            "paste" => Did::Paste,
            "hide" => Did::Hide,
            // Once, then locked, then off: a second press in a row locks it.
            "shift" => {
                self.caps = match self.caps {
                    Caps::Off => Caps::Once,
                    Caps::Once => Caps::Locked,
                    Caps::Locked => Caps::Off,
                };
                Did::Look
            }
            "globe" => {
                self.layout = self.layout.next();
                Did::Look
            }
            "signs" => {
                self.page = Page::Signs;
                Did::Look
            }
            "more" => {
                self.page = Page::More;
                Did::Look
            }
            "letters" => {
                self.page = Page::Letters;
                Did::Look
            }
            "eye" => {
                self.revealed = !self.revealed;
                Did::Look
            }
            "close" if open => Did::Look,
            _ => return None,
        })
    }

    pub fn scene(&self, theme: &Theme, text: &mut Text) -> Scene {
        let mut ui = Ui::new("Keyboard", SIZE, theme);
        let live = self.accents.is_none();
        self.strip(&mut ui, text, live);
        let mut keys = if self.purpose == Purpose::Code { self.pad() } else { self.keys() };
        let mut held = None;
        for key in keys.drain(..) {
            if let Some(accents) = &self.accents
                && key.item.strip_prefix("type:") == Some(accents.key.as_str())
            {
                held = Some(key.rect);
            }
            let row = key.name.split('/').next().map(str::to_owned).unwrap_or_default();
            let button = Button {
                spoken: &key.spoken,
                icon: key.icon,
                size: key.size,
                look: key.look,
                radius: 14.0,
                live,
                ..Button::new(&key.words, press_of(key.item.as_str()))
            };
            ui.button(text, &format!("key/{}", key.name), key.rect, Some(&row), button);
        }
        if let Some(accents) = &self.accents {
            self.choices_over(&mut ui, text, accents, held.unwrap_or(Rect::new(SIZE.0 / 2.0, TOP + HIGH, 0.0, HIGH)));
        } else {
            // The thumbstick starts in the middle of the letters.
            let start = match self.purpose {
                Purpose::Code => "key/r1/1",
                _ => "key/r2/4",
            };
            ui.scene.default_focus = Some(NodeId::of(start));
        }
        ui.scene
    }

    /// The field's name and what is in it, and the keys that act on the whole of it.
    fn strip(&self, ui: &mut Ui<'_>, text: &mut Text, live: bool) {
        let theme = ui.theme;
        let (y, high) = STRIP;
        let mut right = SIZE.0 - EDGE;
        let mut tools: Vec<(&str, &str, &str, Option<&str>, f32)> = vec![
            ("hide", "Hide", "Hide keyboard", Some(outline::LOWER), 140.0),
            ("paste", "Paste", "Paste", Some("copy"), 140.0),
        ];
        if self.purpose == Purpose::Password {
            let spoken = if self.revealed { "Hide password" } else { "Show password" };
            tools.push(("eye", "", spoken, Some(outline::EYE), 86.0));
        }
        let mut drawn = Vec::new();
        for (item, words, spoken, icon, wide) in tools {
            right -= wide;
            drawn.push((item, words, spoken, icon, Rect::new(right, y, wide, high)));
            right -= GAP;
        }
        let field = Rect::new(EDGE, y, right - EDGE - GAP, high);
        ui.boxed("strip", field, theme.card.with_opacity(0.55), 14.0, Some((1.0, theme.border)));
        let quiet = TextStyle::new(SECONDARY, theme.text_secondary);
        let named = text.measure(&self.label, &quiet, 10_000.0).width.ceil().min(300.0) + 2.0;
        ui.line("strip/label", Rect::new(field.x + 20.0, y, named, high), &self.label, quiet);
        let start = field.x + 20.0 + named + 20.0;
        ui.boxed("strip/rule", Rect::new(start - 10.0, y + 14.0, 1.0, high - 28.0), theme.border, 0.0, None);
        let style = TextStyle::new(28.0, theme.text);
        let room = field.right() - start - 24.0;
        let whole = if self.purpose == Purpose::Password && !self.revealed {
            "•".repeat(self.typed.chars().count())
        } else {
            self.typed.clone()
        };
        let (shown, wide) = tail(text, &whole, &style, room);
        let place = middle(Rect::new(start, y, wide + 2.0, high), 36.4);
        let paint = Paint::Text { text: shown.clone(), style };
        let node = ui.scene.push("strip/typed", place, None, paint);
        // A password that isn't shown isn't read out either.
        let hidden = self.purpose == Purpose::Password && !self.revealed;
        let value = if hidden { format!("{} characters", self.typed.chars().count()) } else { self.typed.clone() };
        node.access = Some(Access::new(Role::TextField, self.label.clone()).value(value));
        let caret = Rect::new(start + if shown.is_empty() { 0.0 } else { wide + 3.0 }, y + 16.0, 3.0, high - 32.0);
        ui.scene.push(
            "strip/caret",
            caret,
            None,
            Paint::Box { fill: Fill::Solid(theme.accent), radius: 1.5, border: None },
        );
        for (item, words, spoken, icon, rect) in drawn {
            let button = Button { spoken, icon, live, ..Button::new(words, press_of(item)) };
            ui.button(text, &format!("tool/{item}"), rect, Some("tools"), button);
        }
    }

    /// The letters or the signs, with the rows of keys about them.
    fn keys(&self) -> Vec<Key> {
        let large = self.page == Page::Letters && self.caps != Caps::Off;
        let rows: [&str; 3] = match self.page {
            Page::Letters => self.layout.rows(),
            Page::Signs => ["@#€&_-+()", "*\"':;!?=%", ".,…~|\\"],
            Page::More => ["[]{}<>^`±", "£$¥¢§°•×÷", "«»„“”¿¡"],
        };
        // The longest row of the page sets how wide a letter is.
        let most = rows[0].chars().count().max(rows[1].chars().count()).max(10);
        let unit = (WIDE - GAP * (most - 1) as f32) / most as f32;
        let mut keys = Vec::new();
        let y = |row: usize| TOP + row as f32 * (HIGH + GAP);

        let ten = (WIDE - GAP * 9.0) / 10.0;
        for (at, digit) in "1234567890".chars().enumerate() {
            let rect = Rect::new(EDGE + at as f32 * (ten + GAP), y(0), ten, HIGH);
            keys.push(sign(format!("r0/{at}"), rect, digit));
        }
        for (row, letters) in rows.iter().take(2).enumerate() {
            let count = letters.chars().count() as f32;
            let mut x = EDGE + (WIDE - count * unit - (count - 1.0) * GAP) / 2.0;
            for (at, letter) in letters.chars().enumerate() {
                let letter = if large { upper(letter) } else { letter };
                keys.push(sign(format!("r{}/{at}", row + 1), Rect::new(x, y(row + 1), unit, HIGH), letter));
                x += unit + GAP;
            }
        }
        // The third row stands between the key at its left and the one that erases.
        let count = rows[2].chars().count() as f32;
        let side = ((WIDE - count * unit - (count + 1.0) * GAP) / 2.0).min(190.0);
        let inner = WIDE - side * 2.0 - GAP * 2.0;
        let each = ((inner - (count - 1.0) * GAP) / count).min(unit * 1.25);
        let mut x = EDGE + side + GAP + (inner - count * each - (count - 1.0) * GAP) / 2.0;
        let left = Rect::new(EDGE, y(3), side, HIGH);
        keys.push(match (self.page, self.caps) {
            (Page::Letters, Caps::Off) => tool("r3/shift", left, "shift", "Shift", outline::SHIFT, Look::Plain),
            (Page::Letters, Caps::Once) => tool("r3/shift", left, "shift", "Shift, on", outline::SHIFT_ON, Look::Main),
            (Page::Letters, Caps::Locked) => {
                tool("r3/shift", left, "shift", "Caps lock, on", outline::CAPS, Look::Main)
            }
            (Page::Signs, _) => word("r3/shift", left, "1 / 2", "More signs", "more"),
            (Page::More, _) => word("r3/shift", left, "2 / 2", "First signs", "signs"),
        });
        for (at, letter) in rows[2].chars().enumerate() {
            let letter = if large { upper(letter) } else { letter };
            keys.push(sign(format!("r3/{at}"), Rect::new(x, y(3), each, HIGH), letter));
            x += each + GAP;
        }
        let right = Rect::new(SIZE.0 - EDGE - side, y(3), side, HIGH);
        keys.push(tool("r3/erase", right, "erase", "Backspace", outline::ERASE, Look::Plain));
        self.foot(&mut keys, y(4));
        keys
    }

    /// The last row: the pages, the layout, space, what an address needs, and Enter.
    fn foot(&self, keys: &mut Vec<Key>, y: f32) {
        let address = self.purpose == Purpose::Address;
        // Each with its width; the space bar takes what is left.
        let mut before: Vec<(Key, f32)> = Vec::new();
        let none = Rect::default();
        before.push(match self.page {
            Page::Letters => (word("r4/page", none, "?123", "Numbers and signs", "signs"), 130.0),
            _ => (word("r4/page", none, "ABC", "Letters", "letters"), 130.0),
        });
        before.push((tool("r4/globe", none, "globe", "Next keyboard layout", "globe", Look::Plain), 90.0));
        let mut after: Vec<(Key, f32)> = Vec::new();
        if address {
            before.push((sign("r4/colon".into(), none, ':'), 90.0));
            before.push((sign("r4/slash".into(), none, '/'), 90.0));
            after.push((sign("r4/stop".into(), none, '.'), 90.0));
            let com = Key {
                item: "type:.com".into(),
                words: ".com".into(),
                spoken: "dot com".into(),
                ..sign("r4/com".into(), none, '.')
            };
            after.push((Key { size: 26.0, ..com }, 130.0));
        } else {
            before.push((sign("r4/comma".into(), none, ','), 90.0));
            after.push((sign("r4/stop".into(), none, '.'), 90.0));
        }
        let enter = word("r4/enter", none, self.purpose.enter(), self.purpose.enter(), "enter");
        after.push((Key { look: Look::Main, ..enter }, 180.0));
        let taken: f32 = before.iter().chain(&after).map(|(_, wide)| wide + GAP).sum();
        let space = Key {
            item: "type: ".into(),
            words: "space".into(),
            spoken: "Space".into(),
            size: SECONDARY,
            ..sign("r4/space".into(), none, ' ')
        };
        let mut x = EDGE;
        let all = before.into_iter().chain([(space, WIDE - taken)]).chain(after);
        for (key, wide) in all {
            keys.push(Key { rect: Rect::new(x, y, wide, HIGH), ..key });
            x += wide + GAP;
        }
    }

    /// The number pad.
    fn pad(&self) -> Vec<Key> {
        let (wide, side) = (170.0, 220.0);
        let high = (HIGH * 5.0 + GAP * 4.0 - GAP * 3.0) / 4.0;
        let left = (SIZE.0 - wide * 3.0 - side - GAP * 3.0) / 2.0;
        let place = |column: usize, row: usize| {
            Rect::new(left + column as f32 * (wide + GAP), TOP + row as f32 * (high + GAP), wide, high)
        };
        let mut keys = Vec::new();
        for (at, digit) in "123456789".chars().enumerate() {
            let key = sign(format!("r{}/{}", at / 3 + 1, at % 3 + 1), place(at % 3, at / 3), digit);
            keys.push(Key { size: 36.0, ..key });
        }
        let nought = Rect { w: wide * 3.0 + GAP * 2.0, ..place(0, 3) };
        keys.push(Key { size: 36.0, ..sign("r4/0".into(), nought, '0') });
        let x = left + 3.0 * (wide + GAP);
        let erase = Rect::new(x, TOP, side, high * 2.0 + GAP);
        keys.push(tool("r1/erase", erase, "erase", "Backspace", outline::ERASE, Look::Plain));
        let enter = Rect::new(x, TOP + (high + GAP) * 2.0, side, high * 2.0 + GAP);
        let key = word("r3/enter", enter, self.purpose.enter(), self.purpose.enter(), "enter");
        keys.push(Key { look: Look::Main, size: 28.0, ..key });
        keys
    }

    /// The row of accents, over the key it came from, with the rest of the keyboard dimmed behind it.
    fn choices_over(&self, ui: &mut Ui<'_>, text: &mut Text, accents: &Accents, key: Rect) {
        let theme = ui.theme;
        let behind = Rect::new(0.0, TOP - 6.0, SIZE.0, SIZE.1 - TOP + 6.0);
        let dim = theme.background.with_opacity(0.72);
        ui.boxed("accents/scrim", behind, dim, 0.0, None);
        // A press beside the row closes it.
        let node = ui.scene.push("accents/beside", behind, None, Paint::None);
        node.action = Some(press_of("close"));
        node.access = Some(Access::hidden());

        let wide = 76.0;
        let count = accents.choices.len() + 1;
        let across = count as f32 * (wide + GAP) - GAP + 24.0;
        let x = (key.x + key.w / 2.0 - across / 2.0).clamp(EDGE, SIZE.0 - EDGE - across);
        // Above the key, or below it where there is no room above.
        let above = key.y - HIGH - 36.0;
        let y = if above >= TOP - 12.0 { above } else { key.bottom() + 12.0 };
        ui.boxed("accents", Rect::new(x, y, across, HIGH + 24.0), theme.card, 22.0, Some((1.0, theme.border)));
        for (at, choice) in accents.choices.iter().enumerate() {
            let words = choice.to_string();
            let rect = Rect::new(x + 12.0 + at as f32 * (wide + GAP), y + 12.0, wide, HIGH);
            let button = Button { size: LETTER, ..Button::new(&words, press_of(format!("type:{choice}"))) };
            ui.button(text, &format!("accent/{at}"), rect, Some("accents"), button);
        }
        let rect = Rect::new(x + 12.0 + accents.choices.len() as f32 * (wide + GAP), y + 12.0, wide, HIGH);
        let button = Button { spoken: "Close", icon: Some("close"), ..Button::new("", press_of("close")) };
        ui.button(text, "accent/close", rect, Some("accents"), button);
        ui.scene.claim = Some(NodeId::of("accent/0"));
        ui.scene.default_focus = Some(NodeId::of("accent/0"));
    }
}

/// A key that types one sign.
fn sign(name: String, rect: Rect, letter: char) -> Key {
    let words = letter.to_string();
    Key {
        name,
        rect,
        spoken: spoken(&words).to_owned(),
        words,
        icon: None,
        size: LETTER,
        look: Look::Plain,
        item: format!("type:{letter}"),
    }
}

fn word(name: &str, rect: Rect, words: &str, spoken: &str, item: &str) -> Key {
    Key {
        name: name.into(),
        rect,
        words: words.into(),
        spoken: spoken.into(),
        icon: None,
        size: SECONDARY,
        look: Look::Plain,
        item: item.into(),
    }
}

fn tool(name: &str, rect: Rect, item: &str, spoken: &'static str, icon: &'static str, look: Look) -> Key {
    Key {
        name: name.into(),
        rect,
        words: String::new(),
        spoken: spoken.into(),
        icon: Some(icon),
        size: SECONDARY,
        look,
        item: item.into(),
    }
}

/// As much of the end of the words as fits, and how wide that is.
fn tail(text: &mut Text, words: &str, style: &TextStyle, room: f32) -> (String, f32) {
    let mut shown = words.to_owned();
    let mut from = words.char_indices().map(|(at, _)| at).skip(1);
    loop {
        // Spaces at the end count, so that the caret moves on.
        let wide = text.measure(&shown.replace(' ', "\u{a0}"), style, 100_000.0).width.ceil();
        if wide <= room {
            return (shown.replace(' ', "\u{a0}"), wide);
        }
        let Some(at) = from.next() else { return (String::new(), 0.0) };
        shown = format!("…{}", &words[at..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(keyboard: &mut Keyboard, item: &str) -> Option<Did> {
        keyboard.press(&press_of(item))
    }

    #[test]
    fn a_language_chooses_its_layout() {
        for (tag, layout) in [
            ("en-GB", Layout::Qwerty),
            ("de", Layout::Qwertz),
            ("de_AT.UTF-8", Layout::Qwertz),
            ("fr-FR", Layout::Azerty),
            ("", Layout::Qwerty),
        ] {
            assert_eq!(Layout::for_language(tag), layout, "{tag}");
        }
    }

    #[test]
    fn a_held_letter_offers_its_accents_in_its_own_case() {
        let mut keyboard = Keyboard::new("en", Purpose::Words, "Name");
        assert_eq!(keyboard.held(&press_of("type:e")), Some(Did::Look));
        assert!(keyboard.choices().contains(&'é'));
        assert_eq!(key(&mut keyboard, "type:é"), Some(Did::Type("é".into())));
        assert!(keyboard.choices().is_empty());
        assert_eq!(keyboard.held(&press_of("type:E")), Some(Did::Look));
        assert!(keyboard.choices().contains(&'É'));
        assert_eq!(keyboard.held(&press_of("type:q")), None);
    }

    #[test]
    fn an_accent_with_a_key_of_its_own_is_not_offered_again() {
        let mut keyboard = Keyboard::new("de", Purpose::Words, "Name");
        keyboard.held(&press_of("type:u"));
        assert!(!keyboard.choices().contains(&'ü'));
        assert!(keyboard.choices().contains(&'ú'));
    }

    #[test]
    fn shift_is_for_one_letter_and_twice_locks_it() {
        let mut keyboard = Keyboard::new("en", Purpose::Words, "Name");
        key(&mut keyboard, "shift");
        assert_eq!(keyboard.caps(), Caps::Once);
        key(&mut keyboard, "type:A");
        assert_eq!(keyboard.caps(), Caps::Off);
        key(&mut keyboard, "shift");
        key(&mut keyboard, "shift");
        key(&mut keyboard, "type:B");
        key(&mut keyboard, "type:C");
        assert_eq!(keyboard.caps(), Caps::Locked);
        key(&mut keyboard, "shift");
        assert_eq!(keyboard.caps(), Caps::Off);
        assert_eq!(keyboard.typed(), "ABC");
    }
}
