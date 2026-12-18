//! The plain bars (VIS-022): where there's no GPU, or the machine is too weak for effects, the spectrum is drawn as
//! rectangles by the client's own painting. It uses the same listening as the effects do.

use witty_visualizer_core::analysis::{AudioFrame, SPECTRUM_BINS};

/// The most bars. More are narrower than a few pixels on any screen the plain path is used on.
pub const MOST_BARS: usize = 64;

/// The height of each of `count` bars, from 0 to 1, from the spectrum row of an `AudioFrame`. Each bar is the loudest
/// of its share of the 512 bins, so a thin peak isn't lost.
pub fn heights(frame: &AudioFrame, count: usize) -> Vec<f32> {
    let count = count.clamp(1, MOST_BARS);
    let row = frame.row(0);
    (0..count)
        .map(|bar| {
            let from = bar * SPECTRUM_BINS / count;
            let to = ((bar + 1) * SPECTRUM_BINS / count).max(from + 1).min(row.len());
            row[from..to].iter().copied().max().map_or(0.0, |peak| f32::from(peak) / 255.0)
        })
        .collect()
}

/// A bar's rectangle in a picture `width` by `height`: x, y, width and height, from the bottom, with a gap of a fifth
/// of the bar between bars. A bar that is silent is still a sliver, so the row reads as a row.
pub fn bar_rect(index: usize, count: usize, height_of: f32, width: f32, height: f32) -> [f32; 4] {
    let slot = width / count as f32;
    let bar = slot * 0.8;
    let tall = (height * height_of.clamp(0.0, 1.0)).max(2.0_f32.min(height));
    [index as f32 * slot + (slot - bar) / 2.0, height - tall, bar, tall]
}
