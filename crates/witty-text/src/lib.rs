//! Shapes, measures and breaks text, with right-to-left and every script the fonts have.

use std::collections::HashMap;
use std::sync::Arc;

use parley::fontique::Blob;
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Layout, LayoutContext, LineHeight, StyleProperty,
};
use witty_scene::{Align, TextMeasure, TextSize, TextStyle};

/// The app brings its own letters, so text is the same width on every platform. The system's fonts are only for
/// scripts these don't have.
const FAMILY: &str = "Inter";
const FONTS: [&[u8]; 2] = [include_bytes!("../fonts/Inter-Regular.ttf"), include_bytes!("../fonts/Inter-Bold.ttf")];

/// Layouts kept before the oldest half goes. A busy screen has a few hundred.
const KEEP: usize = 2048;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    text: String,
    size: u32,
    line: u32,
    weight: u16,
    align: Align,
    lines: usize,
    width: u32,
}

pub struct Text {
    fonts: FontContext,
    layouts: LayoutContext<()>,
    done: HashMap<Key, (u64, Arc<Layout<()>>)>,
    uses: u64,
    /// Heavier letters, as the system's Bold Text asks.
    bolder: bool,
}

impl Default for Text {
    fn default() -> Self {
        let mut fonts = FontContext::new();
        for font in FONTS {
            fonts.collection.register_fonts(Blob::new(Arc::new(font)), None);
        }
        Self { fonts, layouts: LayoutContext::new(), done: HashMap::new(), uses: 0, bolder: false }
    }
}

/// How much heavier letters are made when the system asks for it: regular becomes semibold, and what is bold stays so.
const BOLDER: u16 = 200;
const HEAVIEST: u16 = 900;

impl Text {
    /// Makes every letter heavier, measured and drawn, or as it was. What was measured before is measured again.
    pub fn set_bolder(&mut self, bolder: bool) {
        self.bolder = bolder;
    }

    /// The weight letters are really shaped with.
    pub fn weight(&self, asked: u16) -> u16 {
        if self.bolder { asked.saturating_add(BOLDER).min(HEAVIEST) } else { asked }
    }

    /// Text broken into lines no wider than `max_width`, ending in an ellipsis when there is more than fits.
    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: f32) -> Arc<Layout<()>> {
        let key = Key {
            text: text.to_owned(),
            size: style.size.to_bits(),
            line: style.line.to_bits(),
            weight: self.weight(style.weight),
            align: style.align,
            lines: style.max_lines,
            width: max_width.to_bits(),
        };
        self.uses += 1;
        if let Some((used, layout)) = self.done.get_mut(&key) {
            *used = self.uses;
            return layout.clone();
        }
        let mut layout = self.shape(text, style, max_width);
        if layout.len() > style.max_lines {
            layout = self.shorten(text, style, max_width, &layout);
        }
        let layout = Arc::new(layout);
        if self.done.len() >= KEEP {
            let mut used: Vec<u64> = self.done.values().map(|(used, _)| *used).collect();
            used.sort_unstable();
            let oldest = used[used.len() / 2];
            self.done.retain(|_, (used, _)| *used > oldest);
        }
        self.done.insert(key, (self.uses, layout.clone()));
        layout
    }

    fn shape(&mut self, text: &str, style: &TextStyle, max_width: f32) -> Layout<()> {
        let weight = self.weight(style.weight);
        let mut builder = self.layouts.ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(FontFamily::named(FAMILY));
        builder.push_default(if style.line > 0.0 {
            LineHeight::Absolute(style.line)
        } else {
            LineHeight::FontSizeRelative(1.3)
        });
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight.into())));
        let mut layout = builder.build(text);
        // Lines are placed as they're broken, so this has to come first.
        let align = match style.align {
            Align::Start => Alignment::Start,
            Align::Center => Alignment::Center,
            Align::Left => Alignment::Left,
            Align::Right => Alignment::Right,
        };
        layout.set_alignment(align, AlignmentOptions::default());
        layout.break_all_lines(Some(max_width));
        layout
    }

    fn shorten(&mut self, text: &str, style: &TextStyle, max_width: f32, full: &Layout<()>) -> Layout<()> {
        let end = full.get(style.max_lines.saturating_sub(1)).map_or(0, |line| line.text_range().end);
        // Cuts are between characters; the longest that fits is found by halving.
        let cuts: Vec<usize> = text.char_indices().map(|(at, _)| at).take_while(|at| *at <= end).collect();
        let (mut low, mut high) = (0, cuts.len().saturating_sub(1));
        let mut best = None;
        while low <= high {
            let middle = (low + high) / 2;
            let cut = cuts.get(middle).copied().unwrap_or(0);
            let shorter = self.shape(&format!("{}…", text[..cut].trim_end()), style, max_width);
            if shorter.len() <= style.max_lines {
                best = Some(shorter);
                low = middle + 1;
            } else if middle == 0 {
                break;
            } else {
                high = middle - 1;
            }
        }
        best.unwrap_or_else(|| self.shape("…", style, max_width))
    }
}

impl TextMeasure for Text {
    fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextSize {
        let layout = self.layout(text, style, max_width);
        // Rounded up: a box a hair narrower than its text would wrap it.
        TextSize { width: layout.width().ceil(), height: layout.height().ceil(), lines: layout.len() as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_scene::Rgba;

    #[test]
    fn long_text_is_cut_to_its_lines_and_rtl_is_seen() {
        let mut text = Text::default();
        let style = TextStyle::new(16.0, Rgba([255; 4]));
        let words = "A long title that can't possibly fit on one short line";
        assert_eq!(text.layout(words, &style, 120.0).len(), 1);
        assert_eq!(text.layout(words, &style.lines(2), 120.0).len(), 2);
        assert!(text.measure(words, &style, 120.0).width <= 120.0);
        assert!(text.layout(words, &style.lines(99), 120.0).len() > 2);
        assert!(text.layout("שלום עולם", &style, 300.0).is_rtl());
        let mut first = |style| {
            let layout = text.layout("Play", &style, 300.0);
            layout.lines().next().and_then(|line| line.items().next()).map(|item| match item {
                parley::PositionedLayoutItem::GlyphRun(run) => run.offset(),
                _ => 0.0,
            })
        };
        assert_eq!(first(style), Some(0.0));
        assert!(first(style.centered()).unwrap() > 100.0);
        assert_eq!(text.measure("", &style, 100.0).width, 0.0);
    }
}
