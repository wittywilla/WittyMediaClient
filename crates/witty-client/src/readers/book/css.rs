//! The little of a book's styles that a page of ours follows: how words lean and weigh, where lines start, what stands
//! in from the edge. Colours, floats and fonts are the reader's own business.

use scraper::{ElementRef, Selector};

/// A length as a book gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// In the size of the letters.
    Em(f32),
    /// In the width of the page, as a share.
    Share(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Start,
    Left,
    Right,
    Center,
    Justify,
}

/// What a rule or a `style` attribute says. What it doesn't say is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Say {
    pub hidden: Option<bool>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub mono: Option<bool>,
    pub sans: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub capitals: Option<bool>,
    pub pre: Option<bool>,
    /// A multiple of the letters around it.
    pub scale: Option<f32>,
    /// Up from the line, as a share of the size.
    pub raise: Option<f32>,
    pub align: Option<Side>,
    pub indent: Option<Length>,
    pub left: Option<Length>,
    pub right: Option<Length>,
    pub above: Option<Length>,
    pub below: Option<Length>,
    pub width: Option<Length>,
    pub fresh_page: Option<bool>,
}

impl Say {
    /// Takes over what another says.
    pub fn hear(&mut self, other: &Self) {
        macro_rules! take {
            ($($name:ident),*) => { $( if other.$name.is_some() { self.$name = other.$name; } )* };
        }
        take!(
            hidden, bold, italic, mono, sans, underline, strike, capitals, pre, scale, raise, align, indent, left, right,
            above, below, width, fresh_page
        );
    }

    /// Reads declarations: `text-align: center; margin: 1em 0`.
    pub fn read(text: &str) -> Self {
        let mut say = Self::default();
        for declaration in text.split(';') {
            let Some((name, value)) = declaration.split_once(':') else { continue };
            let value = value.trim().trim_end_matches("!important").trim().to_ascii_lowercase();
            say.one(name.trim().to_ascii_lowercase().as_str(), &value);
        }
        say
    }

    fn one(&mut self, name: &str, value: &str) {
        match name {
            "display" => self.hidden = Some(value == "none"),
            "visibility" if value == "hidden" => self.hidden = Some(true),
            "font-weight" => {
                self.bold = match value {
                    "bold" | "bolder" => Some(true),
                    "normal" | "lighter" => Some(false),
                    number => number.parse::<f32>().ok().map(|weight| weight >= 600.0),
                }
            }
            "font-style" => self.italic = Some(matches!(value, "italic" | "oblique")),
            "font-family" => {
                self.mono = Some(value.contains("mono") || value.contains("courier"));
                self.sans = Some(value.contains("sans"));
            }
            "font-size" => self.scale = scale(value),
            "text-decoration" | "text-decoration-line" => {
                self.underline = Some(value.contains("underline"));
                self.strike = Some(value.contains("line-through"));
            }
            "text-transform" => self.capitals = Some(value == "uppercase"),
            "white-space" => self.pre = Some(value.starts_with("pre")),
            "vertical-align" => {
                self.raise = match value {
                    "super" | "text-top" => Some(0.35),
                    "sub" => Some(-0.15),
                    "baseline" => Some(0.0),
                    _ => None,
                }
            }
            "text-align" => {
                self.align = match value {
                    "left" => Some(Side::Left),
                    "right" | "end" => Some(Side::Right),
                    "center" => Some(Side::Center),
                    "justify" => Some(Side::Justify),
                    "start" => Some(Side::Start),
                    _ => None,
                }
            }
            "text-indent" => self.indent = length(value),
            "margin-left" | "padding-left" | "margin-inline-start" => add(&mut self.left, length(value)),
            "margin-right" | "padding-right" | "margin-inline-end" => add(&mut self.right, length(value)),
            "margin-top" | "padding-top" => add(&mut self.above, length(value)),
            "margin-bottom" | "padding-bottom" => add(&mut self.below, length(value)),
            "margin" | "padding" => {
                let sides: Vec<Option<Length>> = value.split_whitespace().map(length).collect();
                let at = |index: usize| sides.get(index).copied().flatten();
                let (top, right, bottom, left) = match sides.len() {
                    1 => (at(0), at(0), at(0), at(0)),
                    2 => (at(0), at(1), at(0), at(1)),
                    3 => (at(0), at(1), at(2), at(1)),
                    4 => (at(0), at(1), at(2), at(3)),
                    _ => return,
                };
                add(&mut self.above, top);
                add(&mut self.right, right);
                add(&mut self.below, bottom);
                add(&mut self.left, left);
            }
            "width" => self.width = length(value),
            "page-break-before" | "break-before" => {
                self.fresh_page = Some(matches!(value, "always" | "page" | "left" | "right" | "recto" | "verso"));
            }
            _ => {}
        }
    }
}

/// A margin and a padding stand in together.
fn add(to: &mut Option<Length>, more: Option<Length>) {
    *to = match (*to, more) {
        (Some(Length::Em(one)), Some(Length::Em(other))) => Some(Length::Em(one + other)),
        (Some(Length::Share(one)), Some(Length::Share(other))) => Some(Length::Share(one + other)),
        (kept, None) => kept,
        (_, more) => more,
    };
}

/// A length, with 16 pixels and 12 points for the size of the letters.
fn length(value: &str) -> Option<Length> {
    let split = value.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(value.len());
    let (number, unit) = value.split_at(split);
    let number: f32 = number.parse().ok()?;
    Some(match unit {
        "" if number == 0.0 => Length::Em(0.0),
        "em" | "rem" => Length::Em(number),
        "px" => Length::Em(number / 16.0),
        "pt" => Length::Em(number / 12.0),
        "ex" | "ch" => Length::Em(number / 2.0),
        "%" | "vw" => Length::Share(number / 100.0),
        _ => return None,
    })
}

fn scale(value: &str) -> Option<f32> {
    let named = match value {
        "xx-small" => 0.6,
        "x-small" => 0.75,
        "small" => 0.89,
        "medium" => 1.0,
        "large" => 1.2,
        "x-large" => 1.5,
        "xx-large" => 2.0,
        "smaller" => 0.85,
        "larger" => 1.2,
        _ => match length(value)? {
            Length::Em(em) => em,
            Length::Share(share) => share,
        },
    };
    (named > 0.0).then_some(named.clamp(0.5, 3.0))
}

/// The rules of a chapter's style sheets, the weakest first.
#[derive(Default)]
pub struct Sheet {
    /// What holds for the whole chapter.
    pub ground: Say,
    rules: Vec<(Selector, Say)>,
}

/// More rules than any sane book has aren't looked at: every one is tried on every element.
const MOST_RULES: usize = 1500;

impl Sheet {
    pub fn read(text: &str) -> Self {
        let mut rules: Vec<(usize, Selector, Say)> = Vec::new();
        let mut ground = Say::default();
        let bare = without_comments(text);
        let mut rest = bare.as_str();
        while let Some((head, after)) = rest.split_once('{') {
            let head = head.rsplit([';', '}']).next().unwrap_or(head).trim();
            // What is in an at-rule (a screen's size, a typeface) is left out whole.
            if head.starts_with('@') {
                rest = past_block(after);
                continue;
            }
            let Some((body, next)) = after.split_once('}') else { break };
            rest = next;
            let say = Say::read(body);
            if say == Say::default() {
                continue;
            }
            for one in head.split(',').map(str::trim).filter(|one| !one.is_empty()) {
                // The server names the chapter's own ground `:host`: what it says holds for everything in it.
                if one == ":host" {
                    ground.hear(&say);
                    continue;
                }
                let one = one.trim_start_matches(":host").trim();
                if rules.len() < MOST_RULES
                    && let Ok(selector) = Selector::parse(one)
                {
                    rules.push((strength(one), selector, say.clone()));
                }
            }
        }
        rules.sort_by_key(|(strength, ..)| *strength);
        Self { ground, rules: rules.into_iter().map(|(_, selector, say)| (selector, say)).collect() }
    }

    /// What the rules and its own attribute say of an element.
    pub fn of(&self, element: &ElementRef<'_>) -> Say {
        let mut say = Say::default();
        for (selector, rule) in &self.rules {
            if selector.matches(element) {
                say.hear(rule);
            }
        }
        if let Some(own) = element.value().attr("style") {
            say.hear(&Say::read(own));
        }
        say
    }
}

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("/*") {
        out.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, rest)| rest);
    }
    out.push_str(rest);
    out
}

/// What follows a block whose opening brace was just read, with the blocks inside it.
fn past_block(text: &str) -> &str {
    let mut depth = 1;
    for (at, letter) in text.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return &text[at + 1..];
        }
    }
    ""
}

/// IDs before classes before tags.
fn strength(selector: &str) -> usize {
    let count = |signs: &[char]| selector.chars().filter(|letter| signs.contains(letter)).count();
    let tags = selector
        .split([' ', '>', '+', '~'])
        .filter(|part| part.starts_with(|first: char| first.is_ascii_alphabetic()))
        .count();
    count(&['#']) * 10_000 + count(&['.', '[', ':']) * 100 + tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stronger_rule_wins_and_an_at_rule_is_left_out() {
        let sheet = Sheet::read(
            "/* no */ @media print { p { display: none } } p.note { text-align: right } p { text-align: center; \
             text-indent: 24px } @font-face { font-family: x }",
        );
        let page = scraper::Html::parse_fragment("<p class=note style='font-style:italic'>x</p>");
        let selector = Selector::parse("p").unwrap();
        let say = sheet.of(&page.select(&selector).next().unwrap());
        assert_eq!((say.align, say.italic, say.hidden), (Some(Side::Right), Some(true), None));
        assert_eq!(say.indent, Some(Length::Em(1.5)));
    }

    #[test]
    fn margins_are_read_side_by_side() {
        let say = Say::read("margin: 1em 5% 2em; padding-top: 1em");
        assert_eq!((say.above, say.below), (Some(Length::Em(2.0)), Some(Length::Em(2.0))));
        assert_eq!((say.left, say.right), (Some(Length::Share(0.05)), Some(Length::Share(0.05))));
    }
}
