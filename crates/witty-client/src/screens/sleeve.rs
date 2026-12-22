//! The looks a song's cover can be shown in, chosen on this device: plain, round, on a record, as a disc, or as the
//! sleeve of a record that stands half out of its right side. All of them are still pictures, so reduced motion has
//! nothing to stop.

use super::*;
use crate::prefs::ArtLook;

/// The sleeve's corners, the record's size and the labels', as parts of the art's side.
const CORNER: f32 = 0.03;
const DISC: f32 = 0.96;
const LABEL: f32 = 0.34;
const RECORD_LABEL: f32 = 0.46;
const HOLE: f32 = 0.03;
const DISC_HOLE: f32 = 0.16;

/// How wide the whole picture is, in sides of the art: the record reaches half its width past the sleeve.
pub fn wide(look: ArtLook) -> f32 {
    match look {
        ArtLook::Sleeve => 1.0 + DISC / 2.0,
        _ => 1.0,
    }
}

/// A square of side `side` in the middle of `of`.
fn middle(of: Rect, side: f32) -> Rect {
    Rect::new(of.x + (of.w - side) / 2.0, of.y + (of.h - side) / 2.0, side, side)
}

/// The cover, or a plain colour where there is none.
fn picture(theme: &Theme, cover: Option<&str>, radius: f32) -> Paint {
    match cover {
        Some(url) => Paint::Image { url: url.to_owned(), fill: true, radius, placeholder: theme.card },
        None => Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, theme.border)) },
    }
}

fn circle(fill: Rgba, side: f32, edge: bool) -> Paint {
    let border = edge.then(|| (1.0, WHITE.with_opacity(0.15)));
    Paint::Box { fill: Fill::Solid(fill), radius: side / 2.0, border }
}

/// A record filling `at`, with the cover small as its label, `label` wide.
fn record(scene: &mut Scene, theme: &Theme, at: Rect, cover: Option<&str>, label: f32) {
    scene.push("hear/disc", at, None, circle(black(245), at.w, true));
    scene.push("hear/disc/label", middle(at, label), None, picture(theme, cover, label / 2.0));
    let hole = at.w * HOLE;
    scene.push("hear/disc/hole", middle(at, hole), None, circle(black(255), hole, false));
}

/// Draws the cover into `art` in the look chosen; the picture is `wide(look)` times as wide as `art`, so the one who
/// places it leaves that room. `said` is what a screen reader hears for it.
pub fn draw(scene: &mut Scene, theme: &Theme, art: Rect, cover: Option<&str>, said: &str, look: ArtLook) {
    let side = art.w.min(art.h);
    let said = Some(Access::new(Role::Image, said));
    match look {
        ArtLook::Sleeve => {
            // Under the sleeve, so that only its outer half shows.
            let disc = side * DISC;
            let at = Rect::new(art.right() - disc / 2.0, art.y + (art.h - disc) / 2.0, disc, disc);
            record(scene, theme, at, cover, side * LABEL);
            scene.push("hear/cover", art, None, picture(theme, cover, side * CORNER)).access = said;
        }
        ArtLook::Cover => scene.push("hear/cover", art, None, picture(theme, cover, side * CORNER)).access = said,
        ArtLook::Round => scene.push("hear/cover", art, None, picture(theme, cover, side / 2.0)).access = said,
        ArtLook::Record => {
            scene.push("hear/cover", art, None, circle(black(245), side, true)).access = said;
            record(scene, theme, art, cover, side * RECORD_LABEL);
        }
        ArtLook::Disc => {
            scene.push("hear/cover", art, None, picture(theme, cover, side / 2.0)).access = said;
            let ring = side * (DISC_HOLE + 0.1);
            let at = middle(art, ring);
            scene.push("hear/disc/ring", at, None, circle(WHITE.with_opacity(0.35), ring, true));
            let hole = side * DISC_HOLE;
            scene.push("hear/disc/hole", middle(art, hole), None, circle(black(255), hole, true));
        }
    }
}
