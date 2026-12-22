//! A PDF's pages, drawn on this device.

use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use witty_paint::{Pictures, Pixmap};

pub struct Document {
    pdf: Pdf,
    /// How large each page is at 144 dots to the inch.
    sizes: Vec<(u32, u32)>,
}

/// The largest side a page is drawn with.
const LARGEST: f32 = 6000.0;

impl Document {
    /// Reads the file. One that is locked with a password is refused: nothing here opens locks.
    pub fn open(bytes: Vec<u8>) -> Result<Self, String> {
        let pdf = Pdf::new(bytes).map_err(|error| {
            match &error {
                LoadPdfError::Decryption(_) => "This PDF is locked with a password, so it can't be read here.",
                _ => "This PDF can't be read. The file may be damaged.",
            }
            .to_owned()
        })?;
        let sizes: Vec<(u32, u32)> = pdf
            .pages()
            .iter()
            .map(|page| {
                let (width, height) = page.render_dimensions();
                ((width * 2.0).max(1.0) as u32, (height * 2.0).max(1.0) as u32)
            })
            .collect();
        if sizes.is_empty() {
            return Err("This PDF has no pages.".into());
        }
        Ok(Self { pdf, sizes })
    }

    pub fn sizes(&self) -> &[(u32, u32)] {
        &self.sizes
    }

    /// Draws a page, filling `width` by `height` pixels.
    pub fn draw(&self, page: usize, width: u32, height: u32) -> Option<Arc<Pixmap>> {
        let page = self.pdf.pages().get(page)?;
        let (wide, high) = page.render_dimensions();
        let scale = (width as f32 / wide).max(height as f32 / high).min(LARGEST / wide.max(high));
        let settings = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
        let drawn =
            render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &settings);
        let (width, height) = (u32::from(drawn.width()), u32::from(drawn.height()));
        // White is under it, so nothing of it is see-through.
        let bytes: Vec<u8> = drawn.data().iter().flat_map(|dot| [dot.r, dot.g, dot.b, dot.a]).collect();
        Pictures::from_rgba(width, height, &bytes)
    }
}
