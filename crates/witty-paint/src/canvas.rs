//! The few drawing operations the painter needs, for both Vello renderers.

use std::collections::HashMap;

use parley::GlyphRun;
use vello_common::geometry::RectU16;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Stroke};
use vello_cpu::peniko::{Gradient, ImageQuality, ImageSampler};
use vello_cpu::{Glyph, Image, ImageSource, PaintType};
use vello_hybrid::SampleRect;

use crate::Pictures;
use crate::gpu::Uploaded;

/// Puts a picture of a width and height, in its own pixels, on the screen's points.
pub type Place<'a> = &'a dyn Fn(f32, f32) -> Affine;

pub trait Canvas {
    fn transform(&mut self, transform: Affine);
    fn solid(&mut self, color: AlphaColor<Srgb>);
    fn gradient(&mut self, gradient: Gradient);
    /// Fills a path with a picture, if it's there.
    fn picture(&mut self, url: &str, pictures: &Pictures, path: &BezPath, place: Place);
    fn fill(&mut self, path: &BezPath);
    fn stroke(&mut self, path: &BezPath, stroke: Stroke);
    fn push_clip(&mut self, path: &BezPath);
    fn pop_clip(&mut self);
    fn glyphs(&mut self, run: &GlyphRun<'_, ()>, origin: (f32, f32));
}

/// The two renderers have the same methods but no trait in common.
macro_rules! canvas {
    ($name:ident, $picture:expr) => {
        impl Canvas for $name<'_> {
            fn transform(&mut self, transform: Affine) {
                self.context.set_transform(transform);
            }

            fn solid(&mut self, color: AlphaColor<Srgb>) {
                self.context.reset_paint_transform();
                self.context.set_paint(color);
            }

            fn gradient(&mut self, gradient: Gradient) {
                self.context.reset_paint_transform();
                self.context.set_paint(gradient);
            }

            fn picture(&mut self, url: &str, pictures: &Pictures, path: &BezPath, place: Place) {
                let draw: fn(&mut Self, &str, &Pictures, &BezPath, Place) = $picture;
                draw(self, url, pictures, path, place);
            }

            fn fill(&mut self, path: &BezPath) {
                self.context.fill_path(path);
            }

            fn stroke(&mut self, path: &BezPath, stroke: Stroke) {
                self.context.set_stroke(stroke);
                self.context.stroke_path(path);
            }

            fn push_clip(&mut self, path: &BezPath) {
                self.context.push_clip_path(path);
            }

            fn pop_clip(&mut self) {
                self.context.pop_clip_path();
            }

            fn glyphs(&mut self, run: &GlyphRun<'_, ()>, (x, y): (f32, f32)) {
                let font = run.run();
                let glyphs =
                    run.positioned_glyphs().map(|glyph| Glyph { id: glyph.id, x: x + glyph.x, y: y + glyph.y });
                let coords: Vec<i16> = font.normalized_coords().iter().map(|coord| coord.to_bits()).collect();
                self.context
                    .glyph_run(self.resources, font.font())
                    .font_size(font.font_size())
                    .normalized_coords(&coords)
                    .hint(false)
                    .fill_glyphs(glyphs);
            }
        }
    };
}

pub struct Cpu<'a> {
    pub context: &'a mut vello_cpu::RenderContext,
    pub resources: &'a mut vello_cpu::Resources,
}

canvas!(Cpu, |this, url, pictures, path, place| {
    let Some(picture) = pictures.pixels(url) else { return };
    this.context.set_paint_transform(place(picture.width().into(), picture.height().into()));
    let sampler = ImageSampler::new().with_quality(ImageQuality::Medium);
    this.context.set_paint(PaintType::Image(Image { image: ImageSource::Pixmap(picture.clone()), sampler }));
    this.context.fill_path(path);
});

pub struct Hybrid<'a> {
    pub context: &'a mut vello_hybrid::Scene,
    pub resources: &'a mut vello_hybrid::Resources,
    pub uploaded: &'a HashMap<String, Uploaded>,
}

canvas!(Hybrid, |this, url, _, path, place| {
    let Some(picture) = this.uploaded.get(url) else { return };
    let whole = SampleRect {
        source_region: RectU16::new(0, 0, picture.width, picture.height),
        transform: place(picture.width.into(), picture.height.into()),
    };
    this.context.push_clip_path(path);
    this.context.draw_texture_rects(picture.id, ImageQuality::Medium, [whole]);
    this.context.pop_clip_path();
});
