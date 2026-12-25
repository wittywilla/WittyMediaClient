//! Lays a chapter out: its blocks as rows of words and pictures under each other, and the rows on pages.

use std::collections::HashMap;
use std::ops::Range;

use witty_paint::Text;
use witty_paint::flow::{Setting, Span, Word};
use witty_scene::{Align, Family, Rgba, TextMeasure, TextStyle};

use super::css::{Length, Side};
use super::text::{Block, Cell, Kind, Mark, Words};

/// How a chapter is to look. Two that are the same give the same pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The width and height of a page's words.
    pub page: (f32, f32),
    pub size: f32,
    /// From one line to the next, as a multiple of the size.
    pub line: f32,
    pub family: Family,
    pub weight: u16,
    /// The book says what is plain and what is a typewriter's.
    pub publisher: bool,
    pub justify: bool,
}

/// Words that are drawn at one go.
#[derive(Clone, Debug, PartialEq)]
pub struct Bit {
    pub x: f32,
    /// Down from the top of its row.
    pub y: f32,
    pub width: f32,
    pub range: Range<usize>,
    /// Its own words, when they aren't the chapter's: a list's number.
    pub own: Option<String>,
    pub style: TextStyle,
    pub underline: bool,
    pub strike: bool,
    /// Which of the chapter's links it is a part of.
    pub link: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    Words { bits: Vec<Bit>, words: Vec<Word> },
    Picture { x: f32, width: f32, height: f32, src: String, alt: String },
    Rule { x: f32, width: f32 },
}

/// A line of words, or something as high as itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub y: f32,
    pub height: f32,
    pub range: Range<usize>,
    pub drawn: Drawn,
    /// The block it is of.
    pub block: usize,
    /// It may not be the last of a page: a heading.
    stays: bool,
    /// The first line, or the last, of several.
    first: bool,
    last: bool,
    fresh_page: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub rows: Range<usize>,
    pub top: f32,
    /// Where it starts in the chapter's text.
    pub start: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub rows: Vec<Row>,
    pub pages: Vec<Page>,
    pub links: Vec<String>,
    pub height: f32,
}

impl Laid {
    /// The page a place of the text is on.
    pub fn page_of(&self, at: usize) -> usize {
        self.pages.partition_point(|page| page.start <= at).saturating_sub(1)
    }

    /// How far down a place of the text is.
    pub fn y_of(&self, at: usize) -> f32 {
        let row = self.rows.partition_point(|row| row.range.start <= at).saturating_sub(1);
        self.rows.get(row).map_or(0.0, |row| row.y)
    }

    /// The place of the text at a height.
    pub fn at_y(&self, y: f32) -> usize {
        let row = self.rows.partition_point(|row| row.y + row.height <= y + 0.5);
        self.rows.get(row).or(self.rows.last()).map_or(0, |row| row.range.start)
    }
}

/// No picture is higher than this share of a page, so its words fit under it.
const PICTURE_MOST: f32 = 0.98;

fn points(length: Length, size: f32, width: f32) -> f32 {
    match length {
        Length::Em(em) => em * size,
        Length::Share(share) => share * width,
    }
}

struct Layer<'a> {
    words: &'a Words,
    look: &'a Look,
    text: &'a mut Text,
    out: Laid,
    y: f32,
}

/// Lays a chapter out. `sizes` are the pictures' own, in pixels, for those that came.
pub fn lay(words: &Words, sizes: &HashMap<String, (u32, u32)>, look: &Look, text: &mut Text) -> Laid {
    let mut layer = Layer { words, look, text, out: Laid::default(), y: 0.0 };
    let mut below = 0.0_f32;
    let mut at = 0;
    while at < words.blocks.len() {
        let block = &words.blocks[at];
        let space = layer.space_above(block, at, below);
        layer.y += space;
        // The cells of a row of a table stand side by side.
        let row = |block: &Block| match &block.kind {
            Kind::Words { cell: Some(Cell { row, .. }), .. } => Some(*row),
            _ => None,
        };
        let mut end = at + 1;
        if let Some(number) = row(block) {
            while words.blocks.get(end).is_some_and(|next| row(next) == Some(number)) {
                end += 1;
            }
            layer.cells(at..end);
        } else {
            layer.block(at, sizes);
        }
        let last = &words.blocks[end - 1];
        below = points(last.below, look.size, look.page.0).clamp(0.0, look.size * 3.0);
        at = end;
    }
    layer.out.height = layer.y;
    layer.pages();
    layer.out
}

impl Layer<'_> {
    fn space_above(&self, block: &Block, at: usize, below: f32) -> f32 {
        if at == 0 {
            return 0.0;
        }
        let asked = points(block.above, self.look.size, self.look.page.0).clamp(0.0, self.look.size * 6.0);
        let usual = match &block.kind {
            // Paragraphs that start in need no space between them.
            Kind::Words { heading: 0, indent, pre: false, cell: None, .. }
                if points(*indent, self.look.size, self.look.page.0) > 0.0 =>
            {
                0.0
            }
            Kind::Words { marker: Some(_), .. } => self.look.size * 0.2,
            Kind::Words { cell: Some(_), .. } => self.look.size * 0.4,
            _ => self.look.size * 0.6,
        };
        asked.max(below).max(usual)
    }

    /// The left edge and the width a block has.
    fn sides(&self, block: &Block) -> (f32, f32) {
        let width = self.look.page.0;
        let left = points(block.left, self.look.size, width).max(0.0) + block.depth * self.look.size;
        let right = points(block.right, self.look.size, width).max(0.0);
        // However far in a book puts something, its words keep more than half of the page.
        let left = left.min(width * 0.3);
        (left, (width - left - right).max(width * 0.55).min(width - left))
    }

    fn style(&self, mark: &Mark, heading: u8) -> TextStyle {
        let look = self.look;
        let family = if mark.mono {
            Family::Mono
        } else if look.publisher && mark.sans {
            Family::Body
        } else {
            look.family
        };
        let weight = match (mark.bold, heading) {
            (true, _) => 700,
            _ => look.weight,
        };
        TextStyle {
            weight,
            italic: mark.italic,
            family,
            max_lines: 1,
            ..Text::plain(look.size * mark.scale, Rgba::TRANSPARENT)
        }
    }

    /// A paragraph as lines, from the left edge `x`, the first at 0.
    fn paragraph(&mut self, block: &Block, x: f32, width: f32) -> Vec<(f32, Range<usize>, Vec<Bit>, Vec<Word>)> {
        let Kind::Words { marks, align, heading, indent, pre, marker, .. } = &block.kind else { return Vec::new() };
        let base = block.range.start;
        let words = &self.words.text[block.range.clone()];
        let biggest = marks.iter().map(|mark| mark.scale).fold(0.5, f32::max);
        let line = self.look.size * biggest * if *heading > 0 { 1.25 } else { self.look.line };
        let styles: Vec<TextStyle> =
            marks.iter().map(|mark| TextStyle { line, ..self.style(mark, *heading) }).collect();
        let spans: Vec<Span> = marks
            .iter()
            .zip(&styles)
            .map(|(mark, style)| Span { range: mark.range.start - base..mark.range.end - base, style: *style })
            .collect();
        let side = match align {
            Side::Center => Align::Center,
            Side::Right => Align::Right,
            Side::Left => Align::Left,
            Side::Start | Side::Justify => Align::Start,
        };
        let plain = matches!(align, Side::Start | Side::Justify) && *heading == 0 && !pre;
        let set = Setting {
            width,
            line,
            indent: points(*indent, self.look.size, width).clamp(-width * 0.2, width * 0.3),
            align: side,
            justify: self.look.justify && plain && width > self.look.size * 14.0,
        };
        let lines = self.text.flow(words, &spans, &set);
        let mut links: Vec<Option<usize>> = Vec::with_capacity(marks.len());
        for mark in marks {
            links.push(mark.link.as_ref().map(|link| {
                // A link that is set two ways is one link.
                if self.out.links.last() != Some(link) {
                    self.out.links.push(link.clone());
                }
                self.out.links.len() - 1
            }));
        }
        let mut out: Vec<_> = lines
            .into_iter()
            .map(|line| {
                let bits = line.pieces.into_iter().map(|piece| {
                    let mark = &marks[piece.span];
                    Bit {
                        x: x + piece.x,
                        y: piece.y - line.top - mark.raise * self.look.size,
                        width: piece.width,
                        range: base + piece.range.start..base + piece.range.end,
                        own: None,
                        style: styles[piece.span],
                        underline: mark.underline,
                        strike: mark.strike,
                        link: links[piece.span],
                    }
                });
                let words = line.words.into_iter().map(|word| Word {
                    x: x + word.x,
                    width: word.width,
                    range: base + word.range.start..base + word.range.end,
                });
                let range = base + line.range.start..base + line.range.end;
                (line.height, range, bits.collect(), words.collect::<Vec<_>>())
            })
            .collect::<Vec<(f32, Range<usize>, Vec<Bit>, Vec<Word>)>>();
        if let (Some(marker), Some(first)) = (marker, out.first_mut()) {
            let style = TextStyle { line, ..Text::plain(self.look.size, Rgba::TRANSPARENT) };
            let style = TextStyle { family: self.look.family, ..style };
            let width = self.text.measure(marker, &style, 1000.0).width;
            first.2.insert(
                0,
                Bit {
                    x: (x - width - self.look.size * 0.5).max(0.0),
                    y: 0.0,
                    width,
                    range: base..base,
                    own: Some(marker.clone()),
                    style,
                    underline: false,
                    strike: false,
                    link: None,
                },
            );
        }
        out
    }

    fn block(&mut self, at: usize, sizes: &HashMap<String, (u32, u32)>) {
        let words = self.words;
        let block = &words.blocks[at];
        let (x, width) = self.sides(block);
        match &block.kind {
            Kind::Words { heading, .. } => {
                let lines = self.paragraph(block, x, width);
                let many = lines.len();
                for (number, (height, range, bits, words)) in lines.into_iter().enumerate() {
                    self.row(at, height, range, Drawn::Words { bits, words }, *heading > 0);
                    if let Some(row) = self.out.rows.last_mut() {
                        row.first = many > 1 && number == 0;
                        row.last = many > 1 && number + 1 == many;
                        row.fresh_page = number == 0 && block.fresh_page;
                    }
                }
            }
            Kind::Picture { src, alt, width: asked } => {
                let most = (self.look.page.0, self.look.page.1 * PICTURE_MOST);
                let (width, height) = match sizes.get(src) {
                    Some(&(w, h)) if w > 0 && h > 0 => {
                        let (w, h) = (w as f32, h as f32);
                        let wide = asked.map_or(w, |asked| points(asked, self.look.size, most.0));
                        let wide = wide.clamp(self.look.size.min(most.0), most.0);
                        let shrink = (most.1 / (wide * h / w)).min(1.0);
                        (wide * shrink, wide * shrink * h / w)
                    }
                    // Room for its words, when it couldn't be had.
                    _ => (most.0, self.look.size * 4.0),
                };
                let x = (most.0 - width) / 2.0;
                let drawn = Drawn::Picture { x, width, height, src: src.clone(), alt: alt.clone() };
                self.row(at, height, block.range.clone(), drawn, false);
                if let Some(row) = self.out.rows.last_mut() {
                    row.fresh_page = block.fresh_page;
                }
            }
            Kind::Rule => {
                let width = self.look.page.0 * 0.3;
                let drawn = Drawn::Rule { x: (self.look.page.0 - width) / 2.0, width };
                self.row(at, self.look.size, block.range.clone(), drawn, false);
            }
        }
    }

    /// The cells of one row of a table, side by side, with the lines at the same height as one row.
    fn cells(&mut self, blocks: Range<usize>) {
        let words = self.words;
        let gap = self.look.size;
        let mut columns: HashMap<usize, Vec<(f32, Range<usize>, Vec<Bit>, Vec<Word>)>> = HashMap::new();
        for at in blocks.clone() {
            let block = &words.blocks[at];
            let Kind::Words { cell: Some(cell), .. } = &block.kind else { continue };
            let each = (self.look.page.0 - gap * (cell.of - 1) as f32) / cell.of as f32;
            let lines = self.paragraph(block, cell.at as f32 * (each + gap), each);
            columns.entry(cell.at).or_default().extend(lines);
        }
        let deepest = columns.values().map(Vec::len).max().unwrap_or(0);
        let whole = words.blocks[blocks.start].range.start..words.blocks[blocks.end - 1].range.end;
        for number in 0..deepest {
            let (mut high, mut bits, mut found) = (0.0_f32, Vec::new(), Vec::new());
            let mut keys: Vec<usize> = columns.keys().copied().collect();
            keys.sort_unstable();
            for key in keys {
                if let Some((height, _, more, more_words)) =
                    columns.get_mut(&key).and_then(|lines| lines.get_mut(number))
                {
                    high = high.max(*height);
                    bits.append(more);
                    found.append(more_words);
                }
            }
            // Every line but the first is of the same place, as far as turning to a place goes.
            let range = if number == 0 { whole.clone() } else { whole.end..whole.end };
            self.row(blocks.start, high, range, Drawn::Words { bits, words: found }, false);
        }
    }

    fn row(&mut self, block: usize, height: f32, range: Range<usize>, drawn: Drawn, stays: bool) {
        self.out.rows.push(Row {
            y: self.y,
            height,
            range,
            drawn,
            block,
            stays,
            first: false,
            last: false,
            fresh_page: false,
        });
        self.y += height;
    }

    /// Puts the rows on pages. A heading goes over to the next page with what it is above, and no page starts or ends with
    /// one line of a longer paragraph when that can be helped.
    fn pages(&mut self) {
        let rows = &self.out.rows;
        let mut pages = Vec::new();
        let mut from = 0;
        while from < rows.len() {
            let top = rows[from].y;
            let mut end = from + 1;
            while end < rows.len()
                && !rows[end].fresh_page
                && rows[end].y + rows[end].height - top <= self.look.page.1 + 0.5
            {
                end += 1;
            }
            if end < rows.len() && !rows[end].fresh_page {
                for _ in 0..4 {
                    let alone = rows[end].last && !rows[end - 1].first;
                    let moves = rows[end - 1].stays || rows[end - 1].first || alone;
                    if !moves || end <= from + 2 {
                        break;
                    }
                    end -= 1;
                }
            }
            pages.push(Page { rows: from..end, top, start: rows[from].range.start });
            from = end;
        }
        if pages.is_empty() {
            pages.push(Page { rows: 0..0, top: 0.0, start: 0 });
        }
        // Whatever stands before the first words is on the first page.
        pages[0].start = 0;
        self.out.pages = pages;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            page: (300.0, 200.0),
            size: 16.0,
            line: 1.5,
            family: Family::Serif,
            weight: 400,
            publisher: true,
            justify: true,
        }
    }

    #[test]
    fn a_chapter_fills_pages_and_every_row_is_on_one_of_them() {
        let html = format!("<h1>One</h1>{}", "<p>The lamp was lit and the sea was quiet that night.</p>".repeat(30));
        let words = Words::read(&html);
        let laid = lay(&words, &HashMap::new(), &look(), &mut Text::default());
        assert!(laid.pages.len() > 5);
        let mut next = 0;
        for page in &laid.pages {
            assert_eq!(page.rows.start, next);
            next = page.rows.end;
            let last = &laid.rows[page.rows.end - 1];
            assert!(last.y + last.height - page.top <= 201.0);
        }
        assert_eq!(next, laid.rows.len());
        let place = laid.pages[3].start;
        assert_eq!(laid.page_of(place), 3);
        assert_eq!(laid.page_of(place + 3), 3);
    }

    #[test]
    fn a_picture_fits_the_page_and_keeps_its_shape() {
        let words = Words::read("<p><img src=a></p>");
        let sizes = HashMap::from([("a".to_owned(), (1000, 2000))]);
        let laid = lay(&words, &sizes, &look(), &mut Text::default());
        let Drawn::Picture { width, height, .. } = laid.rows[0].drawn else { panic!("a picture") };
        assert!(height <= 200.0 && (height / width - 2.0).abs() < 0.01);
    }
}
