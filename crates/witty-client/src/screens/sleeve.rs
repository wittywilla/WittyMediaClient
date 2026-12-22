//! The album art look "record half out of its sleeve": the cover is the sleeve, and a dark disc with a small label
//! stands half out of its right side.

use super::*;

/// The sleeve's corners, the record's size and the label's, as parts of the art's side.
const CORNER: f32 = 0.03;
const DISC: f32 = 0.96;
const LABEL: f32 = 0.34;

/// Draws the art into `art`. With `on`, the record is drawn too and reaches half its width past the right of `art`,
/// so the one who places it leaves that room; off, it is the cover alone. `label` is the colour of the cover's centre,
/// and `said` is what a screen reader hears for the picture.
pub fn draw(scene: &mut Scene, theme: &Theme, art: Rect, cover: Option<&str>, label: Rgba, said: &str, on: bool) {
    let side = art.w.min(art.h);
    let round = |fill, wide: f32, border| Paint::Box { fill: Fill::Solid(fill), radius: wide / 2.0, border };
    if on {
        // Under the sleeve, so that only its outer half shows.
        let disc = side * DISC;
        let (x, y) = (art.right() - disc / 2.0, art.y + (art.h - disc) / 2.0);
        let edge = Some((1.0, WHITE.with_opacity(0.15)));
        scene.push("hear/disc", Rect::new(x, y, disc, disc), None, round(black(245), disc, edge));
        let inner = side * LABEL;
        let at = Rect::new(x + (disc - inner) / 2.0, y + (disc - inner) / 2.0, inner, inner);
        scene.push("hear/disc/label", at, None, round(label, inner, None));
        let hole = side * 0.03;
        let at = Rect::new(x + (disc - hole) / 2.0, y + (disc - hole) / 2.0, hole, hole);
        scene.push("hear/disc/hole", at, None, round(black(255), hole, None));
    }
    let radius = side * CORNER;
    let paint = match cover {
        Some(url) => Paint::Image { url: url.to_owned(), fill: true, radius, placeholder: theme.card },
        None => Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, theme.border)) },
    };
    scene.push("hear/cover", art, None, paint).access = Some(Access::new(Role::Image, said));
}
