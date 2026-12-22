//! The looks a song's cover can be shown in, chosen on this device: plain, round, on a record, as a disc, or as the
//! sleeve of a record that stands half out of its right side (the left where the language reads right to left), or
//! as a cassette whose reels fill as the song goes on. A record turns by the phase it is given, so whoever gives none, or one that stays, shows a still picture.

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

/// Whether the look has a record that turns.
pub fn turns(look: ArtLook) -> bool {
    matches!(look, ArtLook::Sleeve | ArtLook::Record | ArtLook::Cassette)
}

/// Two glints across from each other on the grooves, `turn` of the way round from the top: what is seen to move.
fn glints(scene: &mut Scene, at: Rect, label: f32, turn: f32) {
    let far = (at.w + label) / 4.0;
    let dot = at.w * 0.04;
    for (key, ahead, strength) in [("hear/disc/glint", 0.0, 0.5), ("hear/disc/glint/other", 0.5, 0.25)] {
        let angle = (turn + ahead) * std::f32::consts::TAU;
        let (x, y) = (at.x + at.w / 2.0 + far * angle.sin(), at.y + at.h / 2.0 - far * angle.cos());
        let place = Rect::new(x - dot / 2.0, y - dot / 2.0, dot, dot);
        scene.push(key, place, None, circle(WHITE.with_opacity(strength), dot, false));
    }
}

/// A record filling `at`, with the cover small as its label, `label` wide, turned `turn` of the way round.
fn record(scene: &mut Scene, theme: &Theme, at: Rect, cover: Option<&str>, label: f32, turn: f32) {
    scene.push("hear/disc", at, None, circle(black(245), at.w, true));
    glints(scene, at, label, turn);
    scene.push("hear/disc/label", middle(at, label), None, picture(theme, cover, label / 2.0));
    let hole = at.w * HOLE;
    scene.push("hear/disc/hole", middle(at, hole), None, circle(black(255), hole, false));
}

/// A cassette across the middle of `art`, the cover on its label: the tape goes from the left reel to the right as
/// the song goes `through`, and the reels turn.
fn cassette(scene: &mut Scene, theme: &Theme, art: Rect, cover: Option<&str>, said: Option<Access>, turn: f32, through: f32) {
    let side = art.w.min(art.h);
    let high = side * 0.66;
    let shell = Rect::new(art.x + (art.w - side) / 2.0, art.y + (art.h - high) / 2.0, side, high);
    let body = Paint::Box { fill: Fill::Solid(black(245)), radius: side * 0.04, border: Some((1.0, WHITE.with_opacity(0.2))) };
    scene.push("hear/cover", shell, None, body).access = said;
    let label = Rect::new(shell.x + side * 0.06, shell.y + side * 0.05, side * 0.88, side * 0.3);
    scene.push("hear/tape/label", label, None, picture(theme, cover, side * CORNER));
    // What is wound on a reel covers an area, so its width grows with the root of the length.
    let (empty, full) = (side * 0.11, side * 0.26);
    let wound = |part: f32| (empty * empty + (full * full - empty * empty) * part).sqrt();
    let through = through.clamp(0.0, 1.0);
    let reels = [
        (["hear/tape/left", "hear/tape/left/hub", "hear/tape/left/tooth"], 0.3, 1.0 - through),
        (["hear/tape/right", "hear/tape/right/hub", "hear/tape/right/tooth"], 0.7, through),
    ];
    for ([tape, hub, tooth], along, part) in reels {
        let (x, y) = (shell.x + side * along, shell.y + side * 0.5);
        let around = |x: f32, y: f32, wide: f32| Rect::new(x - wide / 2.0, y - wide / 2.0, wide, wide);
        let wide = wound(part);
        scene.push(tape, around(x, y, wide), None, circle(WHITE.with_opacity(0.18), wide, true));
        let core = side * 0.09;
        scene.push(hub, around(x, y, core), None, circle(WHITE.with_opacity(0.85), core, false));
        let angle = turn * std::f32::consts::TAU;
        let (far, dot) = (core * 0.28, side * 0.025);
        let at = around(x + far * angle.sin(), y - far * angle.cos(), dot);
        scene.push(tooth, at, None, circle(black(255), dot, false));
    }
}

/// Draws the cover into `art` in the look chosen; the picture is `wide(look)` times as wide as `art`, so the one who
/// places it leaves that room. `said` is what a screen reader hears for it.
pub fn draw(
    scene: &mut Scene,
    theme: &Theme,
    art: Rect,
    cover: Option<&str>,
    said: &str,
    look: ArtLook,
    (rtl, turn, slid, through): (bool, f32, f32, f32),
) {
    let side = art.w.min(art.h);
    let said = Some(Access::new(Role::Image, said));
    match look {
        ArtLook::Sleeve => {
            // Under the sleeve, so that only its outer half shows.
            let disc = side * DISC;
            let edge = if rtl { art.x } else { art.right() };
            // All the way in it lies under the middle of the sleeve; all the way out, half of it shows.
            let middle_x = art.x + art.w / 2.0;
            let center = middle_x + (edge - middle_x) * slid.clamp(0.0, 1.0);
            let at = Rect::new(center - disc / 2.0, art.y + (art.h - disc) / 2.0, disc, disc);
            record(scene, theme, at, cover, side * LABEL, turn);
            scene.push("hear/cover", art, None, picture(theme, cover, side * CORNER)).access = said;
        }
        ArtLook::Cover => scene.push("hear/cover", art, None, picture(theme, cover, side * CORNER)).access = said,
        ArtLook::Round => scene.push("hear/cover", art, None, picture(theme, cover, side / 2.0)).access = said,
        ArtLook::Record => {
            scene.push("hear/cover", art, None, circle(black(245), side, true)).access = said;
            record(scene, theme, art, cover, side * RECORD_LABEL, turn);
        }
        ArtLook::Cassette => cassette(scene, theme, art, cover, said, turn, through),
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
