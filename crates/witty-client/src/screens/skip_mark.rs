//! A double tap at the left or right third of the picture skips back or on: the rule ([`TapRun`]) and the mark it
//! leaves over the picture ([`draw`]). The same as the web's player, on every platform.
//!
//! The hooks, for whoever wires it (app.rs, the film's player):
//! - State: `taps: TapRun` beside the film.
//! - Where a tap arrives: `Action::App("controls")` (the "picture" node). Only a finger's or a pen's tap comes here
//!   (a mouse keeps what it does now), with the point in the window; not while a sheet or a disc's menu is up.
//!   `let at = (x / width, y / height); let rtl = space(viewport, 0).right_to_left;`
//!   `match film.taps.tap(Instant::now(), at, rtl, paused, film.controls_until.is_none())`
//!     - `Step::ToggleControls`: what the "controls" arm does now.
//!     - `Step::Skip { seconds, hide_controls, .. }` (the seek; `step` brings the controls up, so put them back):
//!       `let was = film.controls_until; self.step(f64::from(seconds));`
//!       `film.controls_until = if hide_controls { None } else { was };`
//!     - `Step::Nothing`: nothing.
//! - Drawing, at the end of building the player's scene:
//!   `if let Some(mark) = film.taps.mark(Instant::now()) { skip_mark::draw(&mut scene, viewport, theme, size, &mark) }`
//! - Redraw: every frame while `film.taps.mark(Instant::now()).is_some()`.
//! - While `film.taps.lets_through(Instant::now())`, a tap on one of the controls' buttons is handled as a tap on
//!   "picture" (their actions are not carried out).

#![allow(dead_code)]

use std::f32::consts::TAU;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use witty_scene::{Access, Paint, Rect, Rgba, Role, Scene, TextStyle, Theme};
use witty_shell::Viewport;

use super::WHITE;

/// How soon the second tap has to come.
const DOUBLE_TAP_MS: u64 = 300;
/// How soon each more tap has to come while it skips, and how long the mark stays after the last.
const MORE_TAPS_MS: u64 = 650;
/// What one tap skips.
const SKIP_SECONDS: u32 = 10;
/// How long the buttons a tap brought up let the finger through.
const GUARD_MS: u64 = DOUBLE_TAP_MS + 50;
const FADE_IN_MS: f32 = 120.0;
const FADE_OUT_MS: u64 = 200;
/// How wide the mark is, as a part of the picture.
const WIDE: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Back,
    Middle,
    Forward,
}

/// Which third of the picture, in the order of the film.
fn side_of(part: f32) -> Side {
    if part < 1.0 / 3.0 {
        Side::Back
    } else if part > 2.0 / 3.0 {
        Side::Forward
    } else {
        Side::Middle
    }
}

/// What a tap is to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    ToggleControls,
    Skip {
        /// Ten on, or ten back (negative).
        seconds: i32,
        /// What the run has skipped so far.
        total: i32,
        /// The skip begins: the controls the first tap may have brought go.
        hide_controls: bool,
    },
}

/// The mark as it is at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub forward: bool,
    pub total: u32,
    /// Where the finger was, as parts of the picture's width (from its left edge) and height.
    pub at: (f32, f32),
    /// Since the last tap.
    pub age_ms: u32,
    /// Since the mark came up on this side.
    pub shown_ms: u32,
    /// How much of it is seen, 0 to 1.
    pub fade: f32,
    /// Read from the right: Back is on the right.
    pub rtl: bool,
}

#[derive(Clone, Copy, Debug)]
struct Shown {
    forward: bool,
    total: u32,
    at: (f32, f32),
    last: Instant,
    since: Instant,
    rtl: bool,
}

/// What is remembered between taps.
#[derive(Clone, Copy, Debug, Default)]
pub struct TapRun {
    /// When and where the last tap was, and how many the run has had.
    last: Option<(Instant, Side, u32)>,
    shown: Option<Shown>,
    guard_until: Option<Instant>,
}

impl TapRun {
    /// A finger's tap on the picture. `at` is in parts of the picture from its left top corner; `hidden` says the
    /// controls had gone when the press began.
    pub fn tap(&mut self, now: Instant, at: (f32, f32), rtl: bool, paused: bool, hidden: bool) -> Step {
        let side = side_of(if rtl { 1.0 - at.0 } else { at.0 });
        let prev = self.last;
        let skipping = prev.is_some_and(|(.., count)| count > 1);
        let limit = Duration::from_millis(if skipping { MORE_TAPS_MS } else { DOUBLE_TAP_MS });
        let runs_on = prev.filter(|&(then, before, _)| {
            now.checked_duration_since(then).is_some_and(|gap| gap <= limit)
                && side != Side::Middle
                && (side == before || skipping)
        });
        let Some((_, before, count)) = runs_on else {
            self.last = Some((now, side, 1));
            if hidden {
                self.guard_until = Some(now + Duration::from_millis(GUARD_MS));
                return Step::ToggleControls;
            }
            // The controls stay while the picture is paused.
            return if paused { Step::Nothing } else { Step::ToggleControls };
        };
        let count = if side == before { count.saturating_add(1) } else { 2 };
        self.last = Some((now, side, count));
        self.guard_until = None;
        let forward = side == Side::Forward;
        let total = (count - 1).saturating_mul(SKIP_SECONDS);
        let since = self
            .shown
            .filter(|shown| shown.forward == forward && up(shown.last, now))
            .map_or(now, |shown| shown.since);
        self.shown = Some(Shown { forward, total, at, last: now, since, rtl });
        let ten = SKIP_SECONDS as i32;
        Step::Skip {
            seconds: if forward { ten } else { -ten },
            total: i32::try_from(total).unwrap_or(i32::MAX),
            hide_controls: !skipping && !paused,
        }
    }

    /// The mark, while it is up.
    pub fn mark(&self, now: Instant) -> Option<Mark> {
        let shown = self.shown.filter(|shown| up(shown.last, now))?;
        let age_ms = now.saturating_duration_since(shown.last).as_millis() as u32;
        let shown_ms = now.saturating_duration_since(shown.since).as_millis() as u32;
        let coming = (shown_ms as f32 / FADE_IN_MS).min(1.0);
        let going = 1.0 - (age_ms.saturating_sub(MORE_TAPS_MS as u32) as f32 / FADE_OUT_MS as f32).min(1.0);
        Some(Mark {
            forward: shown.forward,
            total: shown.total,
            at: shown.at,
            age_ms,
            shown_ms,
            fade: coming * going,
            rtl: shown.rtl,
        })
    }

    /// The controls a tap has just brought up take no presses yet: the second tap of a double tap is the picture's.
    pub fn lets_through(&self, now: Instant) -> bool {
        self.guard_until.is_some_and(|until| now < until)
    }
}

fn up(last: Instant, now: Instant) -> bool {
    now.saturating_duration_since(last) < Duration::from_millis(MORE_TAPS_MS + FADE_OUT_MS)
}

/// A filled shape of any outline, in points from `origin`. An icon's grid is 24 across, so a box of 24 points makes
/// one unit of the outline one point.
fn shape(scene: &mut Scene, key: &str, origin: (f32, f32), outline: &str, color: Rgba) {
    let rect = Rect::new(origin.0, origin.1, 24.0, 24.0);
    scene.push(key, rect, None, Paint::Icon { name: format!("outline:{outline}"), color });
}

/// The side of the picture, `w` by `h`, with its inner edge curved: an ellipse of 100% by 85% about the middle of the
/// outer edge.
fn side_outline(w: f32, h: f32, left: bool) -> String {
    // Where the curve meets the top and the bottom.
    let end = w * (1.0 - (0.5f32 / 0.85).powi(2)).sqrt();
    let ry = h * 0.85;
    if left {
        format!("M0 0L{end:.2} 0A{w:.2} {ry:.2} 0 0 1 {end:.2} {h:.2}L0 {h:.2}z")
    } else {
        let end = w - end;
        format!("M{w:.2} 0L{end:.2} 0A{w:.2} {ry:.2} 0 0 0 {end:.2} {h:.2}L{w:.2} {h:.2}z")
    }
}

/// The part of the ring (a circle about `c`) that lies on the side, in the side's own points.
fn ring_outline(w: f32, h: f32, left: bool, c: (f32, f32), r: f32) -> Option<String> {
    const STEPS: u32 = 64;
    let top = (c.1 - r).max(0.0);
    let bottom = (c.1 + r).min(h);
    if r <= 0.0 || bottom <= top {
        return None;
    }
    let (mut down, mut back) = (Vec::new(), Vec::new());
    for step in 0..=STEPS {
        // Closer together towards the ends, where a circle turns fastest.
        let part = (1.0 - (TAU / 2.0 * step as f32 / STEPS as f32).cos()) / 2.0;
        let y = top + (bottom - top) * part;
        let half = (r * r - (y - c.1).powi(2)).max(0.0).sqrt();
        let curve = w * (1.0 - ((y - h / 2.0) / (h * 0.85)).powi(2)).max(0.0).sqrt();
        let (from, to) = if left { (0.0, curve) } else { (w - curve, w) };
        let (from, to) = ((c.0 - half).max(from), (c.0 + half).min(to));
        if from <= to {
            down.push((to, y));
            back.push((from, y));
        }
    }
    let mut points = down.into_iter().chain(back.into_iter().rev());
    let first = points.next()?;
    let mut outline = format!("M{:.2} {:.2}", first.0, first.1);
    for (x, y) in points {
        let _ = write!(outline, "L{x:.2} {y:.2}");
    }
    outline.push('z');
    Some(outline)
}

/// How bright an arrow is, this far into the run: 0.3, up to 1 a quarter of the way round, down again by 0.6.
fn arrow_light(shown_ms: u32, place: u32) -> f32 {
    let Some(at) = shown_ms.checked_sub(place * 150) else { return 0.3 };
    let part = (at % 750) as f32 / 750.0;
    if part < 0.25 {
        0.3 + 0.7 * part / 0.25
    } else if part < 0.6 {
        1.0 - 0.7 * (part - 0.25) / 0.35
    } else {
        0.3
    }
}

/// The mark over the picture. Nothing of it takes a press or the focus.
pub fn draw(scene: &mut Scene, viewport: &Viewport, _theme: &Theme, size: f32, mark: &Mark) {
    let still = viewport.comfort.reduce_motion;
    // Without motion there is no fade: it goes at once.
    if still && u64::from(mark.age_ms) >= MORE_TAPS_MS {
        return;
    }
    let fade = if still { 1.0 } else { mark.fade };
    let (width, height) = viewport.size;
    let wide = width * WIDE;
    let left = mark.forward == mark.rtl;
    let x = if left { 0.0 } else { width - wide };

    let side = side_outline(wide, height, left);
    shape(scene, "skip/shade", (x, 0.0), &side, Rgba([0, 0, 0, 97]).with_opacity(fade));
    shape(scene, "skip/light", (x, 0.0), &side, WHITE.with_opacity(0.14 * fade));

    // The ring: it grows from the finger, and goes once it is nearly full.
    let ring = mark.age_ms as f32 / 600.0;
    if !still && ring < 1.0 {
        let grown = 1.0 - (1.0 - ring) * (1.0 - ring);
        let seen = if ring < 0.6 { 1.0 } else { (1.0 - ring) / 0.4 };
        let centre = (mark.at.0 * width - x, mark.at.1 * height);
        if let Some(outline) = ring_outline(wide, height, left, centre, wide * 1.1 * grown) {
            shape(scene, "skip/ring", (x, 0.0), &outline, WHITE.with_opacity(0.18 * seen * fade));
        }
    }

    // Three arrows in the direction of the skip, and under them how far the run has gone.
    let text = size * 0.875;
    let (arrow_w, arrow_h) = (size * 1.05, size * 1.25);
    let (between, gap, line) = (2.0, size * 0.5, text * 1.35);
    let unit = (arrow_w / 12.0).min(arrow_h / 14.0);
    let top = (height - arrow_h - gap - line) / 2.0;
    let start = x + (wide - arrow_w * 3.0 - between * 2.0) / 2.0;
    for place in 0..3u32 {
        // Counted from the tail: on the left side that is the arrow furthest right.
        let column = if left { 2 - place } else { place };
        let cell = start + column as f32 * (arrow_w + between);
        let (tall, long) = (12.0 * unit, 10.0 * unit);
        let inset = (arrow_w - long) / 2.0;
        let (tail, tip) = if left { (inset + long, inset) } else { (inset, inset + long) };
        let down = (arrow_h - tall) / 2.0;
        let outline = format!(
            "M{tail:.2} {down:.2}L{tip:.2} {:.2}L{tail:.2} {:.2}z",
            down + tall / 2.0,
            down + tall
        );
        let light = if still { 1.0 } else { arrow_light(mark.shown_ms, place) };
        shape(scene, &format!("skip/arrow{place}"), (cell, top), &outline, WHITE.with_opacity(light * fade));
    }
    let words = format!("{} seconds", mark.total);
    let rect = Rect::new(x, top + arrow_h + gap, wide, line);
    let style = TextStyle::new(text, WHITE.with_opacity(fade)).bold().centered();
    let dark = TextStyle { color: Rgba([0, 0, 0, 204]).with_opacity(fade), ..style };
    let under = Rect::new(rect.x, rect.y + 1.0, rect.w, rect.h);
    scene.push("skip/shadow", under, None, Paint::Text { text: words.clone(), style: dark });
    scene.push("skip/words", rect, None, Paint::Text { text: words, style });

    let way = if mark.forward { "Forward" } else { "Back" };
    scene.push("skip/said", Rect::default(), None, Paint::None).access =
        Some(Access::new(Role::Status, format!("{way} {} seconds", mark.total)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: f32 = 0.1;
    const MIDDLE: f32 = 0.5;
    const RIGHT: f32 = 0.9;

    fn skip(seconds: i32, total: i32, hide_controls: bool) -> Step {
        Step::Skip { seconds, total, hide_controls }
    }

    /// What the last of these taps does, each at its millisecond and its place across the picture.
    fn taps(all: &[(u64, f32)]) -> (TapRun, Step) {
        let start = Instant::now();
        let mut run = TapRun::default();
        let mut step = Step::Nothing;
        for &(at, x) in all {
            step = run.tap(start + Duration::from_millis(at), (x, 0.5), false, false, false);
        }
        (run, step)
    }

    #[test]
    fn a_finger_shows_the_controls_or_hides_them() {
        for hidden in [true, false] {
            let step = TapRun::default().tap(Instant::now(), (MIDDLE, 0.5), false, false, hidden);
            assert_eq!(step, Step::ToggleControls);
        }
    }

    #[test]
    fn the_controls_stay_while_the_picture_is_paused() {
        let now = Instant::now();
        assert_eq!(TapRun::default().tap(now, (MIDDLE, 0.5), false, true, false), Step::Nothing);
        assert_eq!(TapRun::default().tap(now, (MIDDLE, 0.5), false, true, true), Step::ToggleControls);
    }

    #[test]
    fn the_picture_is_three_thirds() {
        assert_eq!(side_of(LEFT), Side::Back);
        assert_eq!(side_of(MIDDLE), Side::Middle);
        assert_eq!(side_of(RIGHT), Side::Forward);
    }

    #[test]
    fn a_single_tap_is_a_single_tap_and_so_is_one_that_comes_too_late() {
        assert_eq!(taps(&[(1000, LEFT)]).1, Step::ToggleControls);
        assert_eq!(taps(&[(1000, LEFT), (1000 + DOUBLE_TAP_MS + 1, LEFT)]).1, Step::ToggleControls);
    }

    #[test]
    fn a_double_tap_on_a_side_skips_and_the_controls_go() {
        assert_eq!(taps(&[(0, LEFT), (200, LEFT)]).1, skip(-10, 10, true));
        assert_eq!(taps(&[(0, RIGHT), (200, RIGHT)]).1, skip(10, 10, true));
    }

    #[test]
    fn while_it_skips_each_more_tap_adds_ten_with_a_little_longer_to_make_it() {
        assert_eq!(taps(&[(0, RIGHT), (200, RIGHT), (200 + MORE_TAPS_MS, RIGHT)]).1, skip(10, 20, false));
        assert_eq!(taps(&[(0, RIGHT), (200, RIGHT), (400, RIGHT), (600, RIGHT)]).1, skip(10, 30, false));
        assert_eq!(taps(&[(0, RIGHT), (200, RIGHT), (201 + MORE_TAPS_MS, RIGHT)]).1, Step::ToggleControls);
    }

    #[test]
    fn while_it_skips_one_tap_on_the_other_side_turns_round_and_counts_anew() {
        assert_eq!(taps(&[(0, RIGHT), (200, RIGHT), (400, RIGHT), (800, LEFT)]).1, skip(-10, 10, false));
    }

    #[test]
    fn the_middle_has_no_double_tap_and_neither_have_two_different_sides() {
        assert_eq!(taps(&[(0, MIDDLE), (100, MIDDLE)]).1, Step::ToggleControls);
        assert_eq!(taps(&[(0, LEFT), (100, RIGHT)]).1, Step::ToggleControls);
        assert_eq!(taps(&[(0, RIGHT), (100, RIGHT), (200, MIDDLE)]).1, Step::ToggleControls);
    }

    #[test]
    fn read_from_the_right_the_sides_swap() {
        let now = Instant::now();
        let mut run = TapRun::default();
        run.tap(now, (LEFT, 0.5), true, false, false);
        assert_eq!(run.tap(now, (LEFT, 0.5), true, false, false), skip(10, 10, true));
    }

    #[test]
    fn a_paused_picture_keeps_its_controls_through_a_skip() {
        let now = Instant::now();
        let mut run = TapRun::default();
        run.tap(now, (RIGHT, 0.5), false, true, true);
        assert_eq!(run.tap(now, (RIGHT, 0.5), false, true, false), skip(10, 10, false));
    }

    #[test]
    fn controls_just_brought_up_let_the_finger_through() {
        let now = Instant::now();
        let mut run = TapRun::default();
        run.tap(now, (MIDDLE, 0.5), false, false, true);
        assert!(run.lets_through(now + Duration::from_millis(GUARD_MS - 1)));
        assert!(!run.lets_through(now + Duration::from_millis(GUARD_MS)));
    }

    #[test]
    fn the_mark_stays_a_moment_and_fades() {
        let start = Instant::now();
        let mut run = TapRun::default();
        run.tap(start, (RIGHT, 0.5), false, false, false);
        run.tap(start, (RIGHT, 0.5), false, false, false);
        let at = |ms| run.mark(start + Duration::from_millis(ms));
        assert_eq!(at(MORE_TAPS_MS).map(|mark| mark.fade), Some(1.0));
        assert_eq!(at(MORE_TAPS_MS + FADE_OUT_MS / 2).map(|mark| mark.fade), Some(0.5));
        assert!(at(MORE_TAPS_MS + FADE_OUT_MS).is_none());
    }
}
