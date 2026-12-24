//! Pictures from the server, kept within a fixed amount of memory.

use std::collections::HashMap;
use std::sync::Arc;

use image::{DynamicImage, ImageReader, Limits};
use witty_paint::{Pictures, Pixmap};

/// Decoded pictures kept, in bytes. The design's budget: half on phones and TV boxes.
const KEEP: usize = if cfg!(any(target_os = "android", any(target_os = "ios", target_os = "visionos"), target_os = "tvos", vega)) { 32 } else { 64 } << 20;
/// The largest side a picture from the server may have.
const LARGEST: u32 = 8192;

struct Entry {
    bytes: usize,
    last: u64,
}

/// What the kept marks of servers begin with among the pictures: a few small ones, which stay.
const KEPT_LOGO: &str = "local:logo:";

pub struct Artwork {
    pub pictures: Pictures,
    known: HashMap<String, Entry>,
    clock: u64,
    keep: usize,
}

impl Default for Artwork {
    fn default() -> Self {
        Self { pictures: Pictures::default(), known: HashMap::new(), clock: 0, keep: KEEP }
    }
}

impl Artwork {
    /// Notes that a picture is on the screen. Returns whether it has to be fetched: it's new, or the GPU lost it.
    pub fn showing(&mut self, url: &str) -> bool {
        self.clock += 1;
        if let Some(entry) = self.known.get_mut(url) {
            entry.last = self.clock;
            let lost = entry.bytes > 0 && !self.pictures.contains(url);
            if lost {
                entry.bytes = 0;
            }
            return lost;
        }
        self.known.insert(url.to_owned(), Entry { bytes: 0, last: self.clock });
        true
    }

    /// Forgets every picture, so what the server has changed is fetched again.
    pub fn forget(&mut self) {
        // A server's kept mark is this device's own, and the list of servers shows it: it is read only once a run.
        self.known.retain(|url, _| url.starts_with(KEPT_LOGO));
        let known = &self.known;
        self.pictures.retain(|url| known.contains_key(url));
    }

    /// Lets go of the logos, so that they are asked for again: the page turned light or dark.
    pub fn forget_logos(&mut self) {
        self.known.retain(|url, _| !url.contains("/logos/"));
        let known = &self.known;
        self.pictures.retain(|url| known.contains_key(url));
    }

    /// Keeps a picture, and lets go of those seen longest ago if there are too many. One that couldn't be had never
    /// arrives and stays known, so it isn't asked for again on every frame.
    pub fn arrived(&mut self, url: String, picture: Arc<Pixmap>) {
        self.clock += 1;
        let bytes = usize::from(picture.width()) * usize::from(picture.height()) * 4;
        self.known.insert(url.clone(), Entry { bytes, last: self.clock });
        self.pictures.insert(url, picture);

        let mut total: usize = self.known.values().map(|entry| entry.bytes).sum();
        while total > self.keep {
            let oldest = self.known.iter().filter(|(url, entry)| entry.bytes > 0 && !url.starts_with(KEPT_LOGO)).min_by_key(|(_, entry)| entry.last);
            let Some((url, bytes)) = oldest.map(|(url, entry)| (url.clone(), entry.bytes)) else { break };
            self.known.remove(&url);
            total -= bytes;
        }
        let known = &self.known;
        self.pictures.retain(|url| known.contains_key(url));
    }
}

/// The largest side an SVG may say it has, in its own units.
const LARGEST_DRAWING: f32 = 16_384.0;

/// Decodes a server's logo to fit a square of `side` pixels: a picture, or an SVG.
pub fn decode_logo(bytes: &[u8], side: u16) -> Option<Arc<Pixmap>> {
    let start = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes).trim_ascii_start();
    if start.first() == Some(&b'<') { draw(bytes, side) } else { decode(bytes, u32::from(side), u32::from(side)) }
}

/// Draws an SVG. It is only shapes: nothing it names is opened, on this device or anywhere else.
fn draw(bytes: &[u8], side: u16) -> Option<Arc<Pixmap>> {
    use resvg::{tiny_skia, usvg};
    // By itself it would read any file of this device that the drawing names as a picture.
    let nothing = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let options = usvg::Options { max_depth: 64, ..usvg::Options::default() };
    let tree = usvg::Tree::from_data(bytes, &options, &nothing)
        .map_err(|error| log::warn!("An SVG logo that can't be read: {error}"))
        .ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    if width.max(height) > LARGEST_DRAWING {
        log::warn!("An SVG logo that is too large: {width} by {height}");
        return None;
    }
    let scale = f32::from(side) / width.max(height);
    let pixels = |length: f32| (length * scale).round().clamp(1.0, f32::from(side));
    let mut drawn = tiny_skia::Pixmap::new(pixels(width) as u32, pixels(height) as u32)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut drawn.as_mut());
    let (width, height) = (drawn.width(), drawn.height());
    Pictures::from_rgba(width, height, &drawn.take_demultiplied())
}

/// Decodes a picture no larger than it's shown, filling `width` by `height` pixels.
pub fn decode(bytes: &[u8], width: u32, height: u32) -> Option<Arc<Pixmap>> {
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    reader.limits(limits);
    let picture = reader.decode().map_err(|error| log::warn!("A picture that can't be read: {error}")).ok()?;
    let fill = (width as f32 / picture.width() as f32).max(height as f32 / picture.height() as f32);
    let picture: DynamicImage = if fill < 1.0 {
        let side = |side: u32| (side as f32 * fill).ceil().max(1.0) as u32;
        picture.resize_exact(side(picture.width()), side(picture.height()), image::imageops::FilterType::Triangle)
    } else {
        picture
    };
    let rgba = picture.into_rgba8();
    Pictures::from_rgba(rgba.width(), rgba.height(), &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Arc<Pixmap> {
        Pictures::from_rgba(10, 10, &[255; 400]).unwrap()
    }

    #[test]
    fn the_longest_unseen_goes_first_and_memory_stays_within_its_limit() {
        let mut art = Artwork { keep: 1000, ..Artwork::default() };
        for url in ["a", "b"] {
            assert!(art.showing(url));
            art.arrived(url.into(), picture());
        }
        assert!(!art.showing("a"), "it's here, so it needn't be fetched");
        art.arrived("c".into(), picture());
        let here = |art: &Artwork| ["a", "b", "c"].map(|url| art.pictures.contains(url));
        assert_eq!(here(&art), [true, false, true]);
        assert!(art.showing("b"), "it was let go, so it has to be fetched again");
    }

    #[test]
    fn a_logo_can_be_a_drawing_and_what_it_names_is_not_opened() {
        let drawing = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
            <rect width="200" height="100" fill="#f00"/><image href="/etc/hosts" width="9" height="9"/></svg>"##;
        let logo = decode_logo(drawing, 128).unwrap();
        assert_eq!((logo.width(), logo.height()), (128, 64), "whole, in the shape it was drawn in");
        assert!(decode_logo(b"<svg", 128).is_none());
        assert!(decode_logo(b"<html><body>Not a logo</body></html>", 128).is_none());
        let deep = format!("<svg xmlns='http://www.w3.org/2000/svg'>{}", "<g>".repeat(50_000));
        assert!(decode_logo(deep.as_bytes(), 128).is_none());
    }

    #[test]
    fn pictures_shrink_to_what_is_shown() {
        let mut png = Vec::new();
        let big = DynamicImage::new_rgb8(400, 200);
        big.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let small = decode(&png, 50, 50).unwrap();
        assert_eq!((small.width(), small.height()), (100, 50));
        assert!(decode(b"not a picture", 50, 50).is_none());
    }
}
