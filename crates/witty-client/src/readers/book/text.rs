//! A chapter's HTML as what a page of ours is laid out from: its words in one long text, and the blocks they stand in.
//! The server has made the HTML safe; nothing of it is run here in any case.

use std::collections::HashMap;
use std::ops::Range;

use scraper::{ElementRef, Html, Node, Selector};

use super::css::{Length, Say, Sheet, Side};

/// How a stretch of words is set.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub range: Range<usize>,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub sans: bool,
    pub underline: bool,
    pub strike: bool,
    pub scale: f32,
    pub raise: f32,
    /// Where a link goes: a path of the book with `#` and a place, or a web address.
    pub link: Option<String>,
}

/// The place of a block in a table: which row, which cell, and of how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub row: usize,
    pub at: usize,
    pub of: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Words {
        marks: Vec<Mark>,
        align: Side,
        /// 1 to 6 for a heading, 0 for the rest.
        heading: u8,
        indent: Length,
        pre: bool,
        /// What stands before a list's line.
        marker: Option<String>,
        cell: Option<Cell>,
    },
    Picture {
        src: String,
        alt: String,
        width: Option<Length>,
    },
    Rule,
}

/// A part of a chapter that stands by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub range: Range<usize>,
    pub left: Length,
    pub right: Length,
    pub above: Length,
    pub below: Length,
    /// How deep in lists and quotes it is, in the size of the letters.
    pub depth: f32,
    pub fresh_page: bool,
}

/// A chapter, ready to be laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub blocks: Vec<Block>,
    /// Where each named place is in the text.
    pub anchors: HashMap<String, usize>,
}

/// The way things are set where the reading is.
#[derive(Clone)]
struct State {
    bold: bool,
    italic: bool,
    mono: bool,
    sans: bool,
    underline: bool,
    strike: bool,
    capitals: bool,
    pre: bool,
    scale: f32,
    raise: f32,
    link: Option<String>,
    align: Side,
    indent: Length,
    heading: u8,
    depth: f32,
    left: Length,
    right: Length,
}

struct Reader<'a> {
    sheet: &'a Sheet,
    out: Words,
    marks: Vec<Mark>,
    /// Where the block being read began.
    start: usize,
    /// The last thing written is a space, or nothing is written yet, so a space more is left out.
    spaced: bool,
    marker: Option<String>,
    above: Length,
    fresh_page: bool,
    cell: Option<Cell>,
    rows: usize,
    /// The state the open block began with.
    set: Option<State>,
}

const NONE: Length = Length::Em(0.0);
/// How deep a chapter is followed.
const DEEPEST: usize = 200;

impl Words {
    pub fn read(html: &str) -> Self {
        let page = Html::parse_fragment(html);
        let mut styles = String::new();
        if let Ok(style) = Selector::parse("style") {
            for sheet in page.select(&style) {
                styles.extend(sheet.text());
            }
        }
        let sheet = Sheet::read(&styles);
        let mut reader = Reader {
            sheet: &sheet,
            out: Self::default(),
            marks: Vec::new(),
            start: 0,
            spaced: true,
            marker: None,
            above: NONE,
            fresh_page: false,
            cell: None,
            rows: 0,
            set: None,
        };
        let mut state = State {
            bold: false,
            italic: false,
            mono: false,
            sans: false,
            underline: false,
            strike: false,
            capitals: false,
            pre: false,
            scale: 1.0,
            raise: 0.0,
            link: None,
            align: Side::Start,
            indent: NONE,
            heading: 0,
            depth: 0.0,
            left: NONE,
            right: NONE,
        };
        let ground = Say { left: None, right: None, above: None, below: None, scale: None, ..sheet.ground.clone() };
        wear(&mut state, &ground);
        reader.children(page.root_element(), &state, 0);
        reader.close(NONE);
        reader.out
    }

    /// The words of a stretch, on one line.
    pub fn plain(&self, range: Range<usize>) -> String {
        let end = floor(&self.text, range.end);
        let start = floor(&self.text, range.start).min(end);
        self.text[start..end].split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Where words are, looking first for the place where they follow `prefix`. Runs of spaces count as one.
    pub fn find(&self, quote: &str, prefix: &str) -> Option<Range<usize>> {
        let all = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let (quote, prefix) = (all(quote), all(prefix));
        if quote.is_empty() {
            return None;
        }
        // The text with its spaces made one, and where each of its bytes came from.
        let mut flat = String::with_capacity(self.text.len());
        let mut from = Vec::with_capacity(self.text.len());
        let mut blank = true;
        for (at, letter) in self.text.char_indices() {
            if letter.is_whitespace() {
                if !blank {
                    flat.push(' ');
                    from.push(at);
                }
                blank = true;
                continue;
            }
            blank = false;
            for lower in letter.to_lowercase() {
                flat.push(lower);
                from.extend(std::iter::repeat_n(at, lower.len_utf8()));
            }
        }
        let start = [format!("{} {quote}", prefix.trim()), format!("{}{quote}", prefix.trim())]
            .iter()
            .find_map(|both| flat.find(both.trim_start()).map(|at| at + both.trim_start().len() - quote.len()))
            .or_else(|| flat.find(&quote))?;
        let first = *from.get(start)?;
        let last = *from.get(start + quote.len() - 1)?;
        let end = last + self.text[last..].chars().next().map_or(1, char::len_utf8);
        Some(first..end)
    }
}

/// The nearest place at or before `at` that a text can be cut.
pub fn floor(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The style of what is inside an element, with what the element says.
fn wear(state: &mut State, say: &Say) {
    macro_rules! wear {
        ($($name:ident),*) => { $( if let Some(value) = say.$name { state.$name = value; } )* };
    }
    wear!(bold, italic, mono, sans, underline, strike, capitals, pre, align, indent, raise);
    if let Some(scale) = say.scale {
        state.scale = (state.scale * scale).clamp(0.5, 3.0);
    }
}

fn plus(one: Length, more: Option<Length>) -> Length {
    match (one, more) {
        (one, None) => one,
        (Length::Em(one), Some(Length::Em(more))) => Length::Em(one + more),
        (Length::Share(one), Some(Length::Share(more))) => Length::Share(one + more),
        (_, Some(more)) => more,
    }
}

/// What an element is by its own name, before the book's styles.
fn usual(name: &str) -> Say {
    let mut say = Say::default();
    match name {
        "b" | "strong" | "th" | "dt" => say.bold = Some(true),
        "i" | "em" | "cite" | "dfn" | "var" => say.italic = Some(true),
        "u" | "ins" => say.underline = Some(true),
        "s" | "del" | "strike" => say.strike = Some(true),
        "code" | "kbd" | "samp" | "tt" => say.mono = Some(true),
        "pre" => (say.mono, say.pre) = (Some(true), Some(true)),
        "small" => say.scale = Some(0.85),
        "big" => say.scale = Some(1.2),
        "sup" => (say.scale, say.raise) = (Some(0.7), Some(0.35)),
        "sub" => (say.scale, say.raise) = (Some(0.7), Some(-0.15)),
        "center" => say.align = Some(Side::Center),
        "h1" => (say.scale, say.bold) = (Some(1.6), Some(true)),
        "h2" => (say.scale, say.bold) = (Some(1.4), Some(true)),
        "h3" => (say.scale, say.bold) = (Some(1.2), Some(true)),
        "h4" | "h5" | "h6" => say.bold = Some(true),
        "figcaption" | "caption" => (say.scale, say.align) = (Some(0.9), Some(Side::Center)),
        _ => {}
    }
    say
}

fn stands_alone(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "caption"
            | "center"
            | "dd"
            | "details"
            | "div"
            | "dl"
            | "dt"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "html"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "table"
            | "tbody"
            | "td"
            | "tfoot"
            | "th"
            | "thead"
            | "tr"
            | "ul"
    )
}

impl Reader<'_> {
    fn children(&mut self, element: ElementRef<'_>, state: &State, deep: usize) {
        if deep > DEEPEST {
            return;
        }
        for child in element.children() {
            match child.value() {
                Node::Text(text) => self.write(text, state),
                Node::Element(_) => {
                    if let Some(child) = ElementRef::wrap(child) {
                        self.element(child, state, deep + 1);
                    }
                }
                _ => {}
            }
        }
    }

    fn element(&mut self, element: ElementRef<'_>, around: &State, deep: usize) {
        let value = element.value();
        let name = value.name();
        if matches!(name, "style" | "script" | "head" | "title" | "template") {
            return;
        }
        let mut say = usual(name);
        let own = self.sheet.of(&element);
        // A book's size for a heading takes the place of ours; for the rest it is a share of what is around it.
        say.hear(&own);
        if say.hidden == Some(true) {
            return;
        }
        if stands_alone(name) {
            self.close(NONE);
        }
        for name in [value.id(), value.attr("name")].into_iter().flatten() {
            self.out.anchors.entry(name.to_owned()).or_insert(self.out.text.len());
        }
        match name {
            "br" => {
                if self.set.is_some() {
                    self.push("\n", around);
                    self.spaced = true;
                }
                return;
            }
            "hr" => {
                self.close(NONE);
                let at = self.out.text.len();
                self.block(Kind::Rule, at..at, around, NONE);
                return;
            }
            "img" | "image" => {
                let src = value.attr("src").or_else(|| value.attr("xlink:href")).or_else(|| value.attr("href"));
                if let Some(src) = src {
                    self.close(NONE);
                    let alt = value.attr("alt").unwrap_or_default().trim().to_owned();
                    let at = self.out.text.len();
                    let kind = Kind::Picture { src: src.to_owned(), alt, width: say.width };
                    self.block(kind, at..at, around, NONE);
                }
                return;
            }
            _ => {}
        }
        let mut state = around.clone();
        wear(&mut state, &say);
        if name == "a"
            && let Some(href) = value.attr("href").filter(|href| !href.trim().is_empty())
        {
            state.link = Some(href.trim().to_owned());
        }
        if !stands_alone(name) {
            return self.children(element, &state, deep);
        }

        self.above = larger(self.above, say.above.unwrap_or(NONE));
        self.fresh_page |= say.fresh_page == Some(true);
        state.left = plus(state.left, say.left);
        state.right = plus(state.right, say.right);
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                state.heading = name.as_bytes()[1] - b'0';
                state.indent = say.indent.unwrap_or(NONE);
                self.above = larger(self.above, Length::Em(1.2));
            }
            "blockquote" if own.left.is_none() => state.depth += 1.5,
            "dd" if own.left.is_none() => state.depth += 1.5,
            // The lines of a list stand in by the list, whatever the book's styles say of its bullets.
            "ul" | "ol" => (state.depth, state.left) = (state.depth + 1.6, around.left),
            _ => {}
        }
        match name {
            "ol" | "ul" => {
                let mut number: i64 = value.attr("start").and_then(|start| start.parse().ok()).unwrap_or(1);
                for child in element.children().filter_map(ElementRef::wrap) {
                    if child.value().name() == "li" {
                        if let Some(own) = child.value().attr("value").and_then(|own| own.parse().ok()) {
                            number = own;
                        }
                        self.close(NONE);
                        self.marker = Some(if name == "ol" { format!("{number}.") } else { "•".into() });
                        number += 1;
                    }
                    self.element(child, &state, deep + 1);
                }
            }
            "tr" => {
                let cells: Vec<ElementRef<'_>> = element
                    .children()
                    .filter_map(ElementRef::wrap)
                    .filter(|cell| matches!(cell.value().name(), "td" | "th"))
                    .collect();
                self.rows += 1;
                let of = cells.len();
                for (at, cell) in cells.into_iter().enumerate() {
                    // More than a page can hold side by side go under each other.
                    self.cell = (of > 1 && of <= 6).then_some(Cell { row: self.rows, at, of });
                    self.element(cell, &state, deep + 1);
                    self.close(NONE);
                }
                self.cell = None;
            }
            _ => self.children(element, &state, deep),
        }
        self.close(say.below.unwrap_or(if state.heading > 0 { Length::Em(0.6) } else { NONE }));
    }

    /// Adds words as the page reads them: runs of spaces are one, but in a `pre`.
    fn write(&mut self, text: &str, state: &State) {
        if state.pre {
            if !text.is_empty() {
                self.push(&text.replace('\t', "    "), state);
            }
            return;
        }
        let mut out = String::with_capacity(text.len());
        for letter in text.chars() {
            if letter.is_ascii_whitespace() {
                if !self.spaced {
                    out.push(' ');
                    self.spaced = true;
                }
                continue;
            }
            self.spaced = false;
            if state.capitals { out.extend(letter.to_uppercase()) } else { out.push(letter) }
        }
        if !out.is_empty() {
            self.push(&out, state);
        }
    }

    fn push(&mut self, words: &str, state: &State) {
        if self.set.is_none() {
            // A space between two blocks is nobody's.
            if words.trim().is_empty() && !state.pre {
                self.spaced = true;
                return;
            }
            self.start = self.out.text.len();
            self.set = Some(state.clone());
        }
        let start = self.out.text.len();
        self.out.text.push_str(words);
        let mark = Mark {
            range: start..self.out.text.len(),
            bold: state.bold,
            italic: state.italic,
            mono: state.mono,
            sans: state.sans,
            underline: state.underline || state.link.is_some(),
            strike: state.strike,
            scale: state.scale,
            raise: state.raise,
            link: state.link.clone(),
        };
        match self.marks.last_mut() {
            Some(last) if (Mark { range: mark.range.clone(), ..last.clone() }) == mark => {
                last.range.end = mark.range.end
            }
            _ => self.marks.push(mark),
        }
    }

    /// The block that was being read ends.
    fn close(&mut self, below: Length) {
        self.spaced = true;
        let Some(state) = self.set.take() else {
            // Nothing in it: what is under it is added to the block before.
            if let Some(last) = self.out.blocks.last_mut() {
                last.below = larger(last.below, below);
            }
            return;
        };
        let trimmed = self.out.text[self.start..].trim_end().len();
        let end = self.start + trimmed;
        let mut marks = std::mem::take(&mut self.marks);
        for mark in &mut marks {
            mark.range.end = mark.range.end.min(end);
        }
        marks.retain(|mark| mark.range.start < mark.range.end);
        let range = self.start..end;
        // Between two blocks the text has a line's end, so words of two never run into one.
        self.out.text.truncate(end);
        self.out.text.push('\n');
        if marks.is_empty() {
            return;
        }
        let kind = Kind::Words {
            marks,
            align: state.align,
            heading: state.heading,
            indent: state.indent,
            pre: state.pre,
            marker: self.marker.take(),
            cell: self.cell,
        };
        self.block(kind, range, &state, below);
    }

    fn block(&mut self, kind: Kind, range: Range<usize>, state: &State, below: Length) {
        self.out.blocks.push(Block {
            kind,
            range,
            left: state.left,
            right: state.right,
            above: std::mem::replace(&mut self.above, NONE),
            below,
            depth: state.depth,
            fresh_page: std::mem::take(&mut self.fresh_page),
        });
    }
}

/// The larger of two margins that meet.
fn larger(one: Length, other: Length) -> Length {
    match (one, other) {
        (Length::Em(one), Length::Em(other)) => Length::Em(one.max(other)),
        (Length::Share(one), Length::Share(other)) => Length::Share(one.max(other)),
        (Length::Em(0.0), other) => other,
        (one, _) => one,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chapter_is_its_words_in_blocks_with_their_places() {
        let words = Words::read(
            "<style>.c{text-align:center}</style><h2 id=top class=c>The  Lamp</h2>\n<p>It was <em>lit</em> by\n a \
             <a href='two.xhtml#x'>keeper</a>.</p><ul><li>one<li>two</ul><hr><p id=end><img src='wkres:a.png' alt=Sea></p>",
        );
        let said: Vec<&str> = words.blocks.iter().map(|block| &words.text[block.range.clone()]).collect();
        assert_eq!(said, ["The Lamp", "It was lit by a keeper.", "one", "two", "", ""]);
        let Kind::Words { heading, align, .. } = &words.blocks[0].kind else { panic!("a heading is words") };
        assert_eq!((*heading, *align), (2, Side::Center));
        let Kind::Words { marks, .. } = &words.blocks[1].kind else { panic!("a paragraph is words") };
        let link = marks.iter().find(|mark| mark.link.is_some()).unwrap();
        assert_eq!((&words.text[link.range.clone()], link.link.as_deref()), ("keeper", Some("two.xhtml#x")));
        assert!(marks.iter().any(|mark| mark.italic && &words.text[mark.range.clone()] == "lit"));
        let Kind::Words { marker, .. } = &words.blocks[2].kind else { panic!("a list is words") };
        assert_eq!(marker.as_deref(), Some("•"));
        assert_eq!(words.anchors["top"], 0);
        assert!(
            matches!(&words.blocks[5].kind, Kind::Picture { src, alt, .. } if src == "wkres:a.png" && alt == "Sea")
        );
    }

    #[test]
    fn words_are_found_where_they_follow_what_came_before() {
        let words = Words::read("<p>A lamp. Then the\n lamp was lit.</p>");
        let found = words.find("Lamp", "then the ").unwrap();
        assert_eq!(&words.text[found.clone()], "lamp");
        assert!(found.start > 10);
        assert_eq!(words.find("ship", ""), None);
    }
}
