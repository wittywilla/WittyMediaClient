//! Pictures from the server, kept within a fixed amount of memory.

use std::collections::HashMap;
use std::sync::Arc;

use image::{DynamicImage, ImageReader, Limits};
use resvg::{tiny_skia, usvg};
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
/// WittyMediaServer's logo among the pictures: the badge of a server that has no picture of its own.
pub const MARK: &str = "local:logo:built-in";
const MARK_SVG: &[u8] = include_bytes!("../../../shared/brand/mark-server.svg");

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

    /// The wide pictures that are here now, for the screen saver.
    pub fn backdrops(&self) -> Vec<String> {
        let mut found: Vec<String> =
            self.known.keys().filter(|url| url.contains("backdrop") && !url.starts_with("local:") && self.pictures.contains(url)).cloned().collect();
        found.sort();
        found
    }

    /// Forgets every picture, so what the server has changed is fetched again.
    pub fn forget(&mut self) {
        // A server's kept mark is this device's own, and the list of servers shows it: it is read only once a run.
        self.known.retain(|url, _| url.starts_with(KEPT_LOGO));
        let known = &self.known;
        self.pictures.retain(|url| known.contains_key(url));
    }

    /// Lets go of one picture: a server's logo that was taken away.
    pub fn remove(&mut self, url: &str) {
        self.known.remove(url);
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

/// The largest SVG file that is drawn, in bytes.
const LARGEST_SVG: usize = 4 << 20;
/// The most pixels a side of a drawn SVG may have, whatever size it says it is.
const LARGEST_DRAWN: f32 = 4096.0;

fn is_svg(bytes: &[u8]) -> bool {
    let start = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes).trim_ascii_start();
    start.first() == Some(&b'<')
}

/// WittyMediaServer's logo, drawn.
pub fn server_mark() -> Option<Arc<Pixmap>> {
    decode_logo(MARK_SVG, 128)
}

/// Decodes a server's logo to fit a square of `side` pixels: a picture, or an SVG.
pub fn decode_logo(bytes: &[u8], side: u16) -> Option<Arc<Pixmap>> {
    if !is_svg(bytes) {
        return decode(bytes, u32::from(side), u32::from(side));
    }
    kept(draw(bytes, |width, height| f32::from(side) / width.max(height))?)
}

fn kept(drawn: tiny_skia::Pixmap) -> Option<Arc<Pixmap>> {
    let (width, height) = (drawn.width(), drawn.height());
    Pictures::from_rgba(width, height, &drawn.take_demultiplied())
}

/// Draws an SVG at the scale `fit` gives for its size. It is only shapes: nothing it names is opened, on this device
/// or anywhere else, and no fonts are read.
fn draw(bytes: &[u8], fit: impl FnOnce(f32, f32) -> f32) -> Option<tiny_skia::Pixmap> {
    if bytes.len() > LARGEST_SVG {
        log::warn!("An SVG that is too large: {} bytes", bytes.len());
        return None;
    }
    // By itself it would read any file of this device that the drawing names as a picture.
    let nothing = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let options = usvg::Options { max_depth: 64, ..usvg::Options::default() };
    let tree = usvg::Tree::from_data(bytes, &options, &nothing)
        .map_err(|error| log::warn!("An SVG that can't be read: {error}"))
        .ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = fit(width, height).min(LARGEST_DRAWN / width.max(height));
    let pixels = |length: f32| (length * scale).round().clamp(1.0, LARGEST_DRAWN) as u32;
    let mut drawn = tiny_skia::Pixmap::new(pixels(width), pixels(height))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut drawn.as_mut());
    Some(drawn)
}

/// Decodes a picture no larger than it's shown, filling `width` by `height` pixels.
pub fn decode(bytes: &[u8], width: u32, height: u32) -> Option<Arc<Pixmap>> {
    if is_svg(bytes) {
        // Drawn at the size it's shown, however small or large it says it is.
        return kept(draw(bytes, |own_width, own_height| (width as f32 / own_width).max(height as f32 / own_height))?);
    }
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    // A Fire TV stick has 420 MB for the whole app, so one picture may not take much of it while it is opened.
    if cfg!(vega) {
        limits.max_alloc = Some(128 * 1024 * 1024);
    }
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

/// The reflection of a cover: the foot of its square, upside down, fading to nothing. `width` is the cover's side in
/// pixels, and `height` how much of it is seen.
pub fn decode_reflection(bytes: &[u8], width: u32, height: u32) -> Option<Arc<Pixmap>> {
    let (width, height) = (width.min(1024), height.min(1024));
    if width == 0 || height == 0 || is_svg(bytes) {
        return None;
    }
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    if cfg!(vega) {
        limits.max_alloc = Some(128 * 1024 * 1024);
    }
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    let square = picture.resize_to_fill(width, width, image::imageops::FilterType::Triangle).flipv();
    let mut rgba = square.crop_imm(0, 0, width, height).into_rgba8();
    for (_, y, pixel) in rgba.enumerate_pixels_mut() {
        let left = 0.34 * (1.0 - y as f32 / height as f32);
        pixel.0[3] = (f32::from(pixel.0[3]) * left).round() as u8;
    }
    Pictures::from_rgba(rgba.width(), rgba.height(), &rgba)
}

/// How large a side the soft pictures behind the music player have: they are stretched over the window.
const SOFT: u32 = 256;

fn small_copy(bytes: &[u8], side: u32) -> Option<image::DynamicImage> {
    if is_svg(bytes) {
        return None;
    }
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    if cfg!(vega) {
        limits.max_alloc = Some(128 * 1024 * 1024);
    }
    reader.limits(limits);
    Some(reader.decode().ok()?.resize_to_fill(side, side, image::imageops::FilterType::Triangle))
}

/// The cover, small and soft, to stand behind everything. Its size is its own, not the window's.
pub fn decode_soft(bytes: &[u8], _width: u32, _height: u32) -> Option<Arc<Pixmap>> {
    let soft = small_copy(bytes, 48)?.blur(2.6);
    let rgba = soft.resize(SOFT, SOFT, image::imageops::FilterType::CatmullRom).blur(4.0).into_rgba8();
    Pictures::from_rgba(rgba.width(), rgba.height(), &rgba)
}

/// The cover's own colour as a light from above in the dark.
pub fn decode_glow(bytes: &[u8], _width: u32, _height: u32) -> Option<Arc<Pixmap>> {
    let one = small_copy(bytes, 16)?.into_rgb8();
    // The strong colours say more of a cover than its greys.
    let (mut sum, mut all) = ([0.0_f32; 3], 0.0_f32);
    for pixel in one.pixels() {
        let [r, g, b] = pixel.0.map(f32::from);
        let weight = 8.0 + r.max(g).max(b) - r.min(g).min(b);
        for (sum, part) in sum.iter_mut().zip([r, g, b]) {
            *sum += part * weight;
        }
        all += weight;
    }
    let colour = sum.map(|part| part / all.max(1.0));
    let side = SOFT as f32;
    let glow = image::RgbaImage::from_fn(SOFT, SOFT, |x, y| {
        let (x, y) = (x as f32 / side - 0.5, y as f32 / side - 0.25);
        let near = (1.0 - (x * x + y * y).sqrt() / 0.85).clamp(0.0, 1.0);
        let [r, g, b] = colour.map(|part| (part * near * near * 0.85 + 8.0).min(255.0) as u8);
        image::Rgba([r, g, b, 255])
    });
    Pictures::from_rgba(SOFT, SOFT, &glow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Arc<Pixmap> {
        Pictures::from_rgba(10, 10, &[255; 400]).unwrap()
    }

    #[test]
    fn the_servers_logo_is_drawn_and_stays() {
        let mut art = Artwork::default();
        art.arrived(MARK.into(), server_mark().unwrap());
        art.forget();
        art.forget_logos();
        assert!(art.pictures.contains(MARK));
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
    fn an_svg_loads_nothing_from_a_file_and_is_never_huge() {
        let other = std::env::temp_dir().join(format!("witty-svg-{}.svg", std::process::id()));
        let red = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><rect width='9' height='9' fill='red'/></svg>";
        std::fs::write(&other, red).unwrap();
        let drawing = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><image href='file://{}' width='9' height='9'/></svg>",
            other.display()
        );
        let drawn = draw(drawing.as_bytes(), |_, _| 1.0).unwrap();
        std::fs::remove_file(other).unwrap();
        assert!(drawn.data().iter().all(|byte| *byte == 0));

        let huge = b"<svg xmlns='http://www.w3.org/2000/svg' width='1000000' height='10'/>";
        let wide = decode(huge, 100, 100).unwrap();
        assert_eq!((u32::from(wide.width()), u32::from(wide.height())), (LARGEST_DRAWN as u32, 1));
        let square = decode(red.as_bytes(), 100_000, 100_000).unwrap();
        assert_eq!(u32::from(square.width()), LARGEST_DRAWN as u32);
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

    #[test]
    fn a_reflection_is_as_high_as_it_is_asked_for_and_fades_out() {
        let mut png = Vec::new();
        let white = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(40, 40, image::Rgb([255, 255, 255])));
        white.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let under = decode_reflection(&png, 100, 16).unwrap();
        assert_eq!((under.width(), under.height()), (100, 16));
        assert!(decode_reflection(b"not a picture", 100, 16).is_none());
        for soft in [decode_soft, decode_glow] {
            assert_eq!(soft(&png, 1440, 900).map(|picture| u32::from(picture.width())), Some(SOFT));
            assert!(soft(b"not a picture", 100, 16).is_none());
        }
    }
}
