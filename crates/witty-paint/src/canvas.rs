//! The few drawing operations the painter needs, for both Vello renderers.

use std::sync::Arc;

use parley::GlyphRun;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Stroke};
use vello_cpu::peniko::{Gradient, ImageSampler};
use vello_cpu::{Glyph, Image, ImageSource, PaintType, Pixmap};

pub trait Canvas {
    fn transform(&mut self, transform: Affine);
    fn solid(&mut self, color: AlphaColor<Srgb>);
    fn gradient(&mut self, gradient: Gradient);
    /// Fills with a picture next. `false` when it can't be drawn yet.
    fn picture(&mut self, url: &str, picture: &Arc<Pixmap>, sampler: ImageSampler, place: Affine) -> bool;
    fn fill(&mut self, path: &BezPath);
    fn stroke(&mut self, path: &BezPath, stroke: Stroke);
    fn push_clip(&mut self, path: &BezPath);
    fn pop_clip(&mut self);
    fn glyphs(&mut self, run: &GlyphRun<'_, ()>, origin: (f32, f32));
}

/// The two renderers have the same methods but no trait in common.
macro_rules! canvas {
    ($name:ident, $source:expr) => {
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

            fn picture(&mut self, url: &str, picture: &Arc<Pixmap>, sampler: ImageSampler, place: Affine) -> bool {
                let source: fn(&Self, &str, &Arc<Pixmap>) -> Option<ImageSource> = $source;
                let Some(image) = source(self, url, picture) else { return false };
                self.context.set_paint_transform(place);
                self.context.set_paint(PaintType::Image(Image { image, sampler }));
                true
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

canvas!(Cpu, |_, _, picture| Some(ImageSource::Pixmap(picture.clone())));

pub struct Hybrid<'a> {
    pub context: &'a mut vello_hybrid::Scene,
    pub resources: &'a mut vello_hybrid::Resources,
    pub uploaded: &'a std::collections::HashMap<String, vello_common::paint::ImageId>,
}

canvas!(Hybrid, |this, url, _| this.uploaded.get(url).copied().map(ImageSource::opaque_id));
