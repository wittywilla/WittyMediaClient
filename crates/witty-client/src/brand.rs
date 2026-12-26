//! The server's name as an administrator edits it: every letter has its own colour and weight, and the name and badge
//! are saved as the server's `serverName`, `nameColouring`, `nameSpans` and `nameMark` settings.
//!
//! The rules (what a word is, how the quick colourings split a name, which marks are allowed) are the server's own, in
//! `wms-core`'s name.rs, so what is previewed here is what every app is sent. The preview is drawn by
//! `settings_screens::name_preview` the way the frame draws the server's name; a test there holds the two together.

use std::collections::BTreeSet;

use witty_client_api::types::{NameColour, NameColourKind, NameMark, NameMarkKind, NameSpan, Settings, SettingsChange};
use witty_screens::{NameColour as ScreenColour, NamePart, ServerName};

/// The longest name, in letters, and the most coloured parts it may have.
pub const MOST_LETTERS: usize = 80;
pub const MOST_PARTS: usize = 40;
/// The least ratio between a word and what it is on that people read comfortably.
pub const READABLE: f32 = 4.5;

/// The colours of the theme the name may follow, by token, and how they are told.
pub const TOKENS: [(&str, &str); 5] =
    [("accentText", "Accent text"), ("ok", "Green"), ("warn", "Amber"), ("danger", "Red"), ("fg2", "Quiet text")];

/// Pairs of colours for a gradient across a part of the name.
pub const GRADIENTS: [(&str, [&str; 2]); 4] = [
    ("Blue to green", ["#1e9be0", "#3ad29f"]),
    ("Pink to yellow", ["#ff5f6d", "#ffc371"]),
    ("Violet to blue", ["#8e54e9", "#4776e6"]),
    ("Sunset", ["#f12711", "#f5af19"]),
];

/// How few and how many colours a gradient of one's own has.
pub const LEAST_STOPS: usize = 2;
pub const MOST_STOPS: usize = 4;

/// The directions a gradient may run, in degrees: 90 is from left to right.
pub const DIRECTIONS: [(&str, i32); 4] =
    [("Left to right", 90), ("Right to left", 270), ("Down and right", 135), ("Up and right", 45)];

/// Colours that stay the same in every theme.
pub const RAINBOW: [&str; 6] = ["#ff5c6c", "#ff9f43", "#ffd84a", "#3ddc84", "#1e9be0", "#b57bff"];

/// How a letter is coloured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hue {
    /// The theme's text colour.
    Text,
    /// The theme's accent for the name.
    Accent,
    /// Another colour of the theme, by token.
    Token(String),
    /// A fixed `#rrggbb`.
    Fixed(String),
    /// Fixed colours across a part of the name, in a direction.
    Gradient { stops: Vec<String>, angle: i32 },
}

/// What one letter looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub hue: Hue,
    pub bold: bool,
}

impl Look {
    pub const PLAIN: Self = Self { hue: Hue::Text, bold: false };

    fn accent() -> Self {
        Self { hue: Hue::Accent, bold: false }
    }
}

/// How the name's colours are kept on the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    /// Every second word in the accent. A name that changes is coloured again by the server.
    Auto,
    /// All in the text colour.
    One,
    /// Chosen letter by letter.
    Hand,
}

/// What the badge beside the name holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub kind: NameMarkKind,
    /// For `Text`: one or two characters.
    pub text: String,
}

impl Default for Mark {
    fn default() -> Self {
        Self { kind: NameMarkKind::Image, text: String::new() }
    }
}

impl Mark {
    /// What the badge shows when it holds letters, as the server works it out. Empty when it holds a picture: the
    /// server's own logo, or else WittyMediaServer's. So it is for a kind a newer server says.
    pub fn shown(&self, name: &str) -> String {
        match self.kind {
            NameMarkKind::Text => self.text.trim().to_owned(),
            NameMarkKind::Initials => {
                let chars: Vec<char> = name.chars().collect();
                let out: String = words(name)
                    .iter()
                    .filter_map(|&(from, _)| chars.get(from).copied())
                    .filter(|c| c.is_alphanumeric())
                    .take(3)
                    .collect();
                let out =
                    if out.is_empty() { name.chars().find(|c| c.is_alphanumeric()).into_iter().collect() } else { out };
                out.to_uppercase()
            }
            NameMarkKind::Letter => {
                name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default()
            }
            NameMarkKind::Image | NameMarkKind::Unknown => String::new(),
        }
    }

    /// Why this badge can't be kept, if it can't.
    pub fn problem(&self) -> Option<&'static str> {
        let count = self.text.trim().chars().count();
        (self.kind == NameMarkKind::Text && !(1..=2).contains(&count))
            .then_some("Your own badge is one or two characters.")
    }
}

/// A part of the name: neighbouring letters that look the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub look: Look,
}

/// A name being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub name: String,
    /// One for each letter of the name.
    pub looks: Vec<Look>,
    pub quick: Quick,
    pub mark: Mark,
}

impl Draft {
    /// What the server has now.
    pub fn from_settings(settings: &Settings) -> Self {
        let kind = match settings.name_mark.kind {
            NameMarkKind::Unknown => NameMarkKind::Image,
            kind => kind,
        };
        let mark = Mark { kind, text: settings.name_mark.text.clone().unwrap_or_default() };
        let name = settings.server_name.clone();
        let length = name.chars().count();
        if !settings.name_spans.is_empty() {
            let mut looks = vec![Look::PLAIN; length];
            for span in &settings.name_spans {
                let look = Look { hue: hue_of(&span.color), bold: span.bold.unwrap_or(false) };
                let (from, to) = (span.from.max(0) as usize, (span.to.max(0) as usize).min(length));
                for slot in looks.iter_mut().take(to).skip(from) {
                    *slot = look.clone();
                }
            }
            return Self { name, looks, quick: Quick::Hand, mark };
        }
        match settings.name_colouring.as_str() {
            "one" => Self { quick: Quick::One, ..Self::plain(&name, mark) },
            colouring => match picked(colouring) {
                Some(ranges) => {
                    let mut draft = Self::plain(&name, mark);
                    draft.quick = Quick::Hand;
                    for (from, to) in ranges {
                        for look in draft.looks.iter_mut().take(to).skip(from) {
                            *look = Look::accent();
                        }
                    }
                    draft
                }
                // `auto`, nothing, and what a newer server says that this doesn't know.
                None => Self::automatic(&name, mark),
            },
        }
    }

    fn plain(name: &str, mark: Mark) -> Self {
        Self { name: name.to_owned(), looks: vec![Look::PLAIN; name.chars().count()], quick: Quick::One, mark }
    }

    fn automatic(name: &str, mark: Mark) -> Self {
        let mut draft = Self::plain(name, mark);
        draft.quick = Quick::Auto;
        draft.looks = auto_looks(name);
        draft
    }

    pub fn letters(&self) -> Vec<char> {
        self.name.chars().collect()
    }

    pub fn length(&self) -> usize {
        self.looks.len()
    }

    /// A new name. Letters that stay at the same places keep their looks; the quick colourings colour it again.
    pub fn rename(&mut self, name: &str) {
        let name: String = name.chars().take(MOST_LETTERS).collect();
        let count = name.chars().count();
        match self.quick {
            Quick::Auto => self.looks = auto_looks(&name),
            Quick::One => self.looks = vec![Look::PLAIN; count],
            Quick::Hand => {
                let mut looks: Vec<Look> = self.looks.iter().take(count).cloned().collect();
                looks.resize(count, Look::PLAIN);
                self.looks = looks;
            }
        }
        self.name = name;
    }

    /// Every second word in the accent, as the server does.
    pub fn set_auto(&mut self) {
        self.quick = Quick::Auto;
        self.looks = auto_looks(&self.name);
    }

    /// The whole name in the text colour.
    pub fn set_one(&mut self) {
        self.quick = Quick::One;
        self.looks = vec![Look::PLAIN; self.length()];
    }

    fn by_hand(&mut self, change: impl FnOnce(&mut Vec<Look>)) {
        self.quick = Quick::Hand;
        change(&mut self.looks);
    }

    /// Colours these letters.
    pub fn paint(&mut self, picked: &BTreeSet<usize>, hue: &Hue) {
        self.by_hand(|looks| {
            for &at in picked {
                if let Some(look) = looks.get_mut(at) {
                    look.hue = hue.clone();
                }
            }
        });
    }

    /// Makes these letters bold, or takes it away.
    pub fn embolden(&mut self, picked: &BTreeSet<usize>, bold: bool) {
        self.by_hand(|looks| {
            for &at in picked {
                if let Some(look) = looks.get_mut(at) {
                    look.bold = bold;
                }
            }
        });
    }

    /// Whether every one of these letters is bold. No letters: not.
    pub fn all_bold(&self, picked: &BTreeSet<usize>) -> bool {
        !picked.is_empty() && picked.iter().all(|&at| self.looks.get(at).is_some_and(|look| look.bold))
    }

    /// The first word, then the rest in the accent. A name of one word is coloured from its middle.
    pub fn preset_two_tone(&mut self) {
        let from = words(&self.name).get(1).map_or(self.length() / 2, |&(from, _)| from);
        self.by_hand(|looks| {
            for (at, look) in looks.iter_mut().enumerate() {
                *look = if at >= from { Look::accent() } else { Look::PLAIN };
            }
        });
    }

    pub fn preset_accent(&mut self) {
        self.by_hand(|looks| looks.iter_mut().for_each(|look| *look = Look::accent()));
    }

    /// A fixed colour for each letter in turn. A long name gets one for several, to stay inside the server's limit of
    /// parts. Spaces stay plain.
    pub fn preset_rainbow(&mut self) {
        let letters = self.letters();
        let group = self.length().div_ceil(MOST_PARTS).max(1);
        self.by_hand(|looks| {
            let mut next = 0;
            let mut at = 0;
            while at < looks.len() {
                let end = (at + group).min(looks.len());
                let look = if letters[at].is_whitespace() {
                    Look::PLAIN
                } else {
                    next += 1;
                    Look { hue: Hue::Fixed(RAINBOW[(next - 1) % RAINBOW.len()].to_owned()), bold: false }
                };
                for one in &mut looks[at..end] {
                    *one = look.clone();
                }
                at = end;
            }
        });
    }

    /// The parts of the name as they are drawn: neighbouring letters that look the same are one.
    pub fn parts(&self) -> Vec<Part> {
        let mut out: Vec<Part> = Vec::new();
        for (letter, look) in self.name.chars().zip(&self.looks) {
            match out.last_mut() {
                Some(last) if last.look == *look => last.text.push(letter),
                _ => out.push(Part { text: letter.to_string(), look: look.clone() }),
            }
        }
        out
    }

    /// The coloured runs the server is sent. Letters in the plain look are left out: the theme's text colour is what
    /// is between runs.
    pub fn spans(&self) -> Vec<NameSpan> {
        let mut out = Vec::new();
        let mut at = 0;
        for part in self.parts() {
            let to = at + part.text.chars().count();
            if part.look != Look::PLAIN {
                out.push(NameSpan {
                    from: at as i32,
                    to: to as i32,
                    color: colour_of(&part.look.hue),
                    bold: part.look.bold.then_some(true),
                });
            }
            at = to;
        }
        out
    }

    /// Whether the name has more coloured parts than the server keeps.
    pub fn too_many(&self) -> bool {
        self.quick == Quick::Hand && self.spans().len() > MOST_PARTS
    }

    /// Why this can't be kept yet.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("The server needs a name.".into());
        }
        if self.too_many() {
            return Some(format!("A name has at most {MOST_PARTS} colored parts. Give some letters the same color."));
        }
        self.mark.problem().map(str::to_owned)
    }

    /// What to send to keep it. The name and every colour go together, as a new name needs its colours chosen again.
    pub fn change(&self) -> SettingsChange {
        let (colouring, spans) = match self.quick {
            Quick::Auto => ("auto".to_owned(), Vec::new()),
            Quick::One => ("one".to_owned(), Vec::new()),
            Quick::Hand => ("auto".to_owned(), self.spans()),
        };
        SettingsChange {
            server_name: Some(self.name.trim().to_owned()),
            name_colouring: Some(colouring),
            name_spans: Some(spans),
            name_mark: Some(NameMark {
                kind: self.mark.kind,
                text: (self.mark.kind == NameMarkKind::Text).then(|| self.mark.text.trim().to_owned()),
            }),
            ..SettingsChange::default()
        }
    }

    /// The name as the frame is given it, so the preview and the frame draw the same.
    pub fn server_name(&self) -> ServerName {
        let parts = self
            .parts()
            .into_iter()
            .map(|part| NamePart {
                text: part.text,
                accent: false,
                color: Some(screen_colour(&part.look.hue)),
                bold: part.look.bold,
            })
            .collect();
        ServerName { name: self.name.clone(), parts, mark: self.mark.shown(&self.name), ..ServerName::default() }
    }

    /// The built-in themes, by name, in which some fixed colour is hard to read on the menu's background or the
    /// badge's surface.
    pub fn hard_themes(&self) -> Vec<String> {
        use witty_screens::themes;
        themes::built_in_ids()
            .filter_map(themes::built_in)
            .filter(|theme| {
                // The frame's background and surface, by the tokens the catalogue gives them.
                let surfaces: Vec<(&str, [u8; 3])> = ["bg2", "bg3"]
                    .iter()
                    .filter_map(|token| Some((*token, rgb(theme.colours.get(*token)?)?)))
                    .collect();
                !self.contrast(&surfaces).is_empty()
            })
            .map(|theme| theme.file.name.clone())
            .collect()
    }

    /// The fixed colours that are hard to read on the theme's surfaces, in words. A name can still be saved with them.
    pub fn contrast(&self, surfaces: &[(&str, [u8; 3])]) -> Vec<String> {
        let mut out = Vec::new();
        for part in self.parts() {
            let stops: Vec<&str> = match &part.look.hue {
                Hue::Fixed(hex) => vec![hex.as_str()],
                Hue::Gradient { stops, .. } => stops.iter().map(String::as_str).collect(),
                _ => continue,
            };
            if part.text.trim().is_empty() {
                continue;
            }
            for hex in stops {
                let Some(ink) = rgb(hex) else { continue };
                if let Some((place, ratio)) = surfaces
                    .iter()
                    .map(|(place, behind)| (*place, ratio(ink, *behind)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    && ratio < READABLE
                {
                    out.push(format!(
                        "{hex} on \"{}\" is {ratio:.1} to 1 against {place}. Words should be at least {READABLE:.1} to 1.",
                        part.text.trim()
                    ));
                }
            }
        }
        out.dedup();
        out
    }
}

/// One run of the name as the frame draws it: some letters in one colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    /// Red, green, blue and opacity.
    pub colour: [u8; 4],
    pub bold: bool,
}

/// The name run by run, as the frame draws it in a theme: its text colour, its accent (`brandAccent`), the theme's other
/// colours by token, fixed colours, and each letter of a gradient in its own mix of the stops (always left to right).
/// The preview draws these, so it can't differ from the frame's own name; a test holds the two together.
pub fn runs(server: &ServerName, theme: &witty_screens::scene::Theme) -> Vec<Run> {
    use witty_screens::scene::Colour;
    let text = theme.role("Frame", "name");
    let accent = theme.role("Frame", "brand");
    let own = |colour: &ScreenColour| match colour.kind.as_str() {
        "accent" => accent,
        "token" => theme.colour(&colour.token),
        "static" => Colour::parse(&colour.hex).unwrap_or(text),
        _ => text,
    };
    let mix = |a: Colour, b: Colour, share: f32| {
        let ([r, g, bl, al], [r2, g2, b2, a2]) = (a.parts(), b.parts());
        let m = |x: u8, y: u8| (f32::from(x) * share + f32::from(y) * (1.0 - share)).round() as u8;
        [m(r, r2), m(g, g2), m(bl, b2), m(al, a2)]
    };
    if server.parts.is_empty() {
        return vec![Run { text: server.name.clone(), colour: text.parts(), bold: false }];
    }
    let mut out = Vec::new();
    for part in &server.parts {
        match part.color.as_ref().filter(|colour| colour.kind == "gradient" && colour.stops.len() > 1) {
            Some(gradient) => {
                let stops: Vec<Colour> = gradient.stops.iter().filter_map(|stop| Colour::parse(stop)).collect();
                let last = (part.text.chars().count().max(2) - 1) as f32;
                for (at, letter) in part.text.chars().enumerate() {
                    let t = at as f32 / last * (stops.len().max(2) - 1) as f32;
                    let a = stops.get(t as usize).copied().unwrap_or_default();
                    let b = stops.get(t as usize + 1).or(stops.last()).copied().unwrap_or_default();
                    out.push(Run { text: letter.to_string(), colour: mix(b, a, t.fract()), bold: part.bold });
                }
            }
            None => {
                let colour = match &part.color {
                    Some(colour) => own(colour),
                    None if part.accent => accent,
                    None => text,
                };
                out.push(Run { text: part.text.clone(), colour: colour.parts(), bold: part.bold });
            }
        }
    }
    out
}

/// `#rrggbb` as its three bytes.
pub fn rgb(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?;
    (digits.len() == 6 && digits.is_ascii()).then_some(())?;
    let byte = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn luminance([r, g, b]: [u8; 3]) -> f32 {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.03928 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// How much one colour stands out from another, 1 to 21.
pub fn ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A colour written as `#rrggbb`, or nothing when it isn't one. Letters may be either case, and the `#` may be left out.
pub fn normal_hex(text: &str) -> Option<String> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    (digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| format!("#{}", digits.to_lowercase()))
}

fn hue_of(colour: &NameColour) -> Hue {
    match colour.kind {
        NameColourKind::Accent => Hue::Accent,
        NameColourKind::Token => Hue::Token(colour.token.clone().unwrap_or_default()),
        NameColourKind::Static => Hue::Fixed(colour.hex.clone().unwrap_or_default()),
        NameColourKind::Gradient => {
            Hue::Gradient { stops: colour.stops.clone().unwrap_or_default(), angle: colour.angle.unwrap_or(90) }
        }
        // `fg`, and what a newer server says that this doesn't know: the text colour.
        NameColourKind::Fg | NameColourKind::Unknown => Hue::Text,
    }
}

fn colour_of(hue: &Hue) -> NameColour {
    let mut colour = NameColour { kind: NameColourKind::Fg, token: None, hex: None, stops: None, angle: None };
    match hue {
        Hue::Text => {}
        Hue::Accent => colour.kind = NameColourKind::Accent,
        Hue::Token(token) => (colour.kind, colour.token) = (NameColourKind::Token, Some(token.clone())),
        Hue::Fixed(hex) => (colour.kind, colour.hex) = (NameColourKind::Static, Some(hex.clone())),
        Hue::Gradient { stops, angle } => {
            (colour.kind, colour.stops, colour.angle) = (NameColourKind::Gradient, Some(stops.clone()), Some(*angle));
        }
    }
    colour
}

/// A gradient's stops in the order its letters have them: turned round for one that runs to the left.
pub fn directed(mut stops: Vec<String>, angle: Option<i32>) -> Vec<String> {
    if (181..360).contains(&angle.unwrap_or(90).rem_euclid(360)) {
        stops.reverse();
    }
    stops
}

/// What the frame is given for a colour.
fn screen_colour(hue: &Hue) -> ScreenColour {
    let colour = colour_of(hue);
    ScreenColour {
        kind: colour.kind.as_str().to_owned(),
        token: colour.token.unwrap_or_default(),
        hex: colour.hex.unwrap_or_default(),
        stops: directed(colour.stops.unwrap_or_default(), colour.angle),
    }
}

fn auto_looks(name: &str) -> Vec<Look> {
    let mut looks = vec![Look::PLAIN; name.chars().count()];
    for (from, to) in words(name).into_iter().skip(1).step_by(2) {
        for look in &mut looks[from..to] {
            *look = Look::accent();
        }
    }
    looks
}

/// Reads `pick:5-10,16-22`: ranges in order, not overlapping, within the longest name.
fn picked(colouring: &str) -> Option<Vec<(usize, usize)>> {
    let body = colouring.strip_prefix("pick:")?;
    if body.is_empty() {
        return Some(Vec::new());
    }
    let mut ranges = Vec::new();
    let mut end = 0;
    for range in body.split(',') {
        let (a, b) = range.split_once('-')?;
        if a.is_empty() || b.is_empty() || a.len() > 2 || b.len() > 2 {
            return None;
        }
        let (from, to): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
        if from < end || to <= from || to > MOST_LETTERS {
            return None;
        }
        ranges.push((from, to));
        end = to;
    }
    Some(ranges)
}

/// Combining marks, which belong to the letter before them. The common blocks: the server knows every one.
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x064B..=0x065F | 0x0900..=0x0903 | 0x093A..=0x094F
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

fn is_digit(c: char) -> bool {
    c.is_numeric() && !c.is_alphabetic()
}

fn is_upper(c: char) -> bool {
    c.is_uppercase() && !c.is_lowercase()
}

/// The marks that join two words into one, where a capital after them starts the next word. Apostrophes and full stops
/// don't (O'Brien, J.R.).
fn joiner(c: char) -> bool {
    matches!(c as u32, 0x2D | 0x2010..=0x2015 | 0x2E3A | 0x2E3B | 0xFE58 | 0xFE63 | 0xFF0D) || "_/&+|·:".contains(c)
}

/// Whether a new word starts at `r[i]`, in a word that began at `start`.
fn breaks_before(r: &[char], start: usize, i: usize) -> bool {
    let c = r[i];
    // Accents written as separate marks belong to the letter before them.
    let Some(p) = (start..i).rev().find(|&j| !is_mark(r[j])) else { return false };
    if is_mark(c) {
        return false;
    }
    let prev = r[p];
    if is_upper(c) {
        if prev.is_lowercase() {
            return true;
        }
        if is_upper(prev) || is_digit(prev) {
            // The last capital of a run starts the next word when two small letters follow: TVRoom, not TVs.
            return i + 2 < r.len() && r[i + 1].is_lowercase() && r[i + 2].is_lowercase();
        }
        if joiner(prev) {
            // After a dash or the like, when a letter or digit came before it: not -Home.
            return r[start..p].iter().any(|&c| c.is_alphabetic() || is_digit(c));
        }
        return false;
    }
    is_digit(c) && prev.is_lowercase()
}

/// The words of a name, as letter offsets, the end not included: split at spaces, and inside joined words before a
/// capital after a small letter (MyHome), before the last capital of a run that starts a word (TVRoom), between small
/// letters and digits (Shows4K), and before a capital after a dash or the like (Home-Theater).
pub fn words(name: &str) -> Vec<(usize, usize)> {
    let r: Vec<char> = name.chars().collect();
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &c) in r.iter().enumerate() {
        if c.is_whitespace() {
            if let Some(from) = start.take() {
                out.push((from, i));
            }
            continue;
        }
        match start {
            None => start = Some(i),
            Some(from) if breaks_before(&r, from, i) => {
                out.push((from, i));
                start = Some(i);
            }
            Some(_) => {}
        }
    }
    if let Some(from) = start {
        out.push((from, r.len()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Draft {
        Draft::automatic(name, Mark::default())
    }

    #[test]
    fn a_name_in_the_themes_own_colours_is_hard_to_read_in_none() {
        assert!(named("Den").hard_themes().is_empty());
    }

    /// The parts of a name, with those in the accent in [brackets].
    fn bracketed(draft: &Draft) -> String {
        draft
            .parts()
            .into_iter()
            .map(|part| if part.look.hue == Hue::Accent { format!("[{}]", part.text) } else { part.text })
            .collect()
    }

    #[test]
    fn a_name_is_split_into_words_as_the_server_does() {
        // The server's own table, with made-up names.
        for (name, want) in [
            ("MyHomeTheater", "My[Home]Theater"),
            ("Kim's TV Room", "Kim's [TV] Room"),
            ("HDTV", "HDTV"),
            ("Kim", "Kim"),
            ("MyTVRoom", "My[TV]Room"),
            ("TVRoom", "TV[Room]"),
            ("Our TVs at Home", "Our [TVs] at [Home]"),
            ("Shows4K", "Shows[4K]"),
            ("4KShows", "4K[Shows]"),
            ("Home-Theater-Hub", "Home-[Theater-]Hub"),
            ("Home&Away", "Home&[Away]"),
            ("-Home", "-Home"),
            ("O'Brien Family", "O'Brien [Family]"),
            ("A B C D", "A [B] C [D]"),
            ("  Two  Spaces  ", "  Two  [Spaces]  "),
            ("Tab\tSplit", "Tab\t[Split]"),
            ("ÉcoleMaison", "École[Maison]"),
            ("ЦентрМедиа", "Центр[Медиа]"),
            ("日本の サーバー", "日本の [サーバー]"),
            ("", ""),
        ] {
            assert_eq!(bracketed(&named(name)), want, "{name:?}");
        }
    }

    #[test]
    fn a_colouring_the_server_keeps_comes_back_as_it_was() {
        let settings = |colouring: &str, spans: Vec<NameSpan>| Settings {
            page_personalisation: true,
            film_poster_note: None,
            episode_layout: witty_client_api::types::EpisodeLayout::Cards,
            server_name: "Kim's Place".into(),
            name_colouring: colouring.into(),
            name_spans: spans,
            name_mark: NameMark { kind: NameMarkKind::Initials, text: None },
            pairing_pin: true,
            adults_manage_kids: false,
            sign_in_screen: witty_client_api::types::SignInScreen::Profiles,
            profiles_away: false,
            parents_pin_set: false,
            rating_country: String::new(),
            save_metadata: false,
            save_wittyinfo: false,
            tmdb_key_set: false,
            tvdb_key_set: false,
            tvdb_pin_set: false,
            guide_key_set: false,
            no_poster: witty_client_api::types::NoPosterChoice::Frame,
            offline_cache_gb: 0,
            update_check: true,
            hw_encoders: "auto".into(),
            remote_control: true,
            remote_streaming: witty_client_api::types::RemoteStreaming::Standard,
            syncplay_create: witty_client_api::types::SyncplayCreate::Everyone,
            lyrics_online: false,
            find_credits: false,
            music_info_online: false,
            activity_viewers: witty_client_api::types::ActivityViewers::Admins,
            lan_discovery: true,
            ui_language: String::new(),
            owner_notice: String::new(),
            owner_contact: String::new(),
            values: serde_json::Map::new(),
            secrets_set: Vec::new(),
            time_zone_now: String::new(),
            time_zone_computer: String::new(),
            time_zone_restart: false,
            playback: witty_client_api::types::PlaybackSettings {
                direct_play: true,
                max_height: 0,
                max_kbps: 0,
                remote_max_height: 0,
                remote_max_kbps: 0,
                quality_mode: witty_client_api::types::QualityMode::Easy,
                quality_profile: witty_client_api::types::QualityProfile::Balanced,
                preset: witty_client_api::types::EncoderPreset::Medium,
                crf: 0,
                video_max_kbps: 0,
                audio_kbps: 0,
                video_args: String::new(),
                output_args: String::new(),
                gpu_paths_off: Vec::new(),
                low_power: false,
                max_speed_percent: 100,
                audio_language: String::new(),
                subtitle_language: String::new(),
            },
        };
        let auto = Draft::from_settings(&settings("auto", Vec::new()));
        assert_eq!((auto.quick, bracketed(&auto).as_str()), (Quick::Auto, "Kim's [Place]"));
        let one = Draft::from_settings(&settings("one", Vec::new()));
        assert_eq!((one.quick, bracketed(&one).as_str()), (Quick::One, "Kim's Place"));
        // A quick pick by ranges becomes letters to edit.
        let pick = Draft::from_settings(&settings("pick:0-3", Vec::new()));
        assert_eq!((pick.quick, bracketed(&pick).as_str()), (Quick::Hand, "[Kim]'s Place"));
        // Anything it doesn't know is the automatic colouring, as the server reads it.
        assert_eq!(Draft::from_settings(&settings("something new", Vec::new())).quick, Quick::Auto);
        let span = NameSpan {
            from: 6,
            to: 11,
            color: NameColour {
                kind: NameColourKind::Gradient,
                token: None,
                hex: None,
                stops: Some(vec!["#ff0000".into(), "#0000ff".into()]),
                angle: Some(45),
            },
            bold: Some(true),
        };
        let spanned = Draft::from_settings(&settings("auto", vec![span.clone()]));
        assert_eq!(spanned.quick, Quick::Hand);
        assert_eq!(spanned.spans(), vec![span]);
        assert_eq!(spanned.mark.shown(&spanned.name), "KP");
    }

    #[test]
    fn what_is_sent_is_the_name_its_colours_and_the_badge_together() {
        let mut draft = named("Home Cinema");
        let change = draft.change();
        assert_eq!(change.server_name.as_deref(), Some("Home Cinema"));
        assert_eq!(change.name_colouring.as_deref(), Some("auto"));
        assert_eq!(change.name_spans, Some(Vec::new()));
        // By hand, the spans are sent, and the letters between them are the theme's text colour.
        let picked: BTreeSet<usize> = (5..11).collect();
        draft.paint(&picked, &Hue::Fixed("#336699".into()));
        draft.embolden(&picked, true);
        let spans = draft.spans();
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].from, spans[0].to, spans[0].bold), (5, 11, Some(true)));
        assert_eq!(spans[0].color.kind, NameColourKind::Static);
        assert_eq!(spans[0].color.hex.as_deref(), Some("#336699"));
        assert_eq!(draft.change().name_spans.map(|spans| spans.len()), Some(1));
        draft.set_one();
        assert!(draft.spans().is_empty());
        assert_eq!(draft.change().name_colouring.as_deref(), Some("one"));
    }

    #[test]
    fn a_new_name_keeps_the_looks_of_the_letters_it_still_has() {
        let mut draft = named("Abc");
        draft.paint(&BTreeSet::from([0, 2]), &Hue::Fixed("#ff0000".into()));
        draft.rename("AbcDef");
        assert_eq!(draft.looks.len(), 6);
        assert_eq!(draft.looks[0].hue, Hue::Fixed("#ff0000".into()));
        assert_eq!(draft.looks[5], Look::PLAIN);
        draft.rename("A");
        assert_eq!(draft.looks.len(), 1);
        // The quick colourings colour a new name again.
        let mut quick = named("Alpha");
        quick.rename("Alpha Beta");
        assert_eq!(bracketed(&quick), "Alpha [Beta]");
        // And no name is longer than the server takes.
        quick.rename(&"x".repeat(200));
        assert_eq!(quick.length(), MOST_LETTERS);
    }

    #[test]
    fn a_rainbow_stays_inside_the_servers_limit_of_parts() {
        let mut long = named(&"ab ".repeat(26));
        long.preset_rainbow();
        assert!(!long.too_many(), "{} parts", long.spans().len());
        assert!(long.spans().len() <= MOST_PARTS);
        let mut hand = named("Ab Cd");
        hand.preset_rainbow();
        assert_eq!(hand.looks[2], Look::PLAIN, "a space stays plain");
        assert!(matches!(hand.looks[0].hue, Hue::Fixed(_)));
        // Forty-one separate colours are too many to keep.
        let mut many = named(&"a".repeat(MOST_LETTERS));
        for at in 0..=MOST_PARTS {
            many.paint(&BTreeSet::from([at]), &Hue::Fixed(format!("#00{:02x}00", at + 16)));
        }
        assert!(many.too_many());
        assert!(many.problem().is_some());
    }

    #[test]
    fn the_badge_holds_a_letter_initials_or_the_owners_own() {
        let mark = |kind, text: &str| Mark { kind, text: text.into() };
        assert_eq!(mark(NameMarkKind::Letter, "").shown("home cinema"), "H");
        assert_eq!(mark(NameMarkKind::Initials, "").shown("Kim's TV Room"), "KTR");
        assert_eq!(mark(NameMarkKind::Initials, "").shown("WideScreenHub"), "WSH");
        assert_eq!(mark(NameMarkKind::Text, " K ").shown("x"), "K");
        // A picture, and a kind a newer server says, have no letters: the logo is drawn.
        assert_eq!(mark(NameMarkKind::Image, "").shown("Zed"), "");
        assert_eq!(mark(NameMarkKind::Unknown, "").shown("Zed"), "");
        assert_eq!(Mark::default().kind, NameMarkKind::Image);
        assert!(mark(NameMarkKind::Text, "").problem().is_some());
        assert!(mark(NameMarkKind::Text, "abc").problem().is_some());
        assert!(mark(NameMarkKind::Text, "ab").problem().is_none());
    }

    #[test]
    fn a_fixed_colour_that_is_hard_to_read_is_said_so() {
        let mut draft = named("Dim Name");
        draft.paint(&BTreeSet::from([0, 1, 2]), &Hue::Fixed("#101418".into()));
        draft.paint(&BTreeSet::from([4, 5]), &Hue::Fixed("#ffffff".into()));
        let dark = [15, 17, 21];
        let said = draft.contrast(&[("the menu's background", dark)]);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("#101418") && said[0].contains("\"Dim\""), "{said:?}");
        assert!((ratio([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
    }

    #[test]
    fn colours_are_written_the_way_the_server_takes_them() {
        assert_eq!(normal_hex(" 3A7BD5 ").as_deref(), Some("#3a7bd5"));
        assert_eq!(normal_hex("#12345"), None);
        assert_eq!(normal_hex("#12345g"), None);
        assert_eq!(rgb("#ff8000"), Some([255, 128, 0]));
        assert_eq!(rgb("ff8000"), None);
    }

    #[test]
    fn the_frame_is_given_the_parts_it_draws() {
        let mut draft = named("Alpha Beta");
        draft
            .paint(&BTreeSet::from([0]), &Hue::Gradient { stops: vec!["#112233".into(), "#445566".into()], angle: 90 });
        let name = draft.server_name();
        assert_eq!(name.name, "Alpha Beta");
        assert_eq!(name.mark, "", "a picture: the frame puts it in");
        assert_eq!(name.parts[0].color.as_ref().map(|c| c.kind.as_str()), Some("gradient"));
        assert_eq!(name.parts[0].color.as_ref().map(|c| c.stops.len()), Some(2));
        assert_eq!(name.parts.iter().map(|part| part.text.as_str()).collect::<String>(), "Alpha Beta");
    }
}
