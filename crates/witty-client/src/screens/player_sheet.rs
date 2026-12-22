//! The video player on a phone or a small tablet: the simple bar (large -10, play and +30 over the picture, time and
//! timeline, Options and Full screen), the Options sheet from the bottom edge, and what a tap on the picture does.
//!
//! The hooks, for `player()` and the app:
//! - Which bar: `if player_sheet::simple(viewport) { … return scene; }` after `video::over(…)` and the pad.
//! - Zones: `player_sheet::tap_zones(&mut scene, viewport);` right after the "picture" node, when [`simple`].
//! - Bar: `player_sheet::simple_bar(&mut scene, viewport, theme, size, playing);` when `playing.controls`.
//! - Sheet: `player_sheet::options_sheet(&mut scene, viewport, theme, size, &player_sheet::rows(playing, &values), scrolled);`
//!   instead of the bar while the app's `options` flag is set (`scrolled` is the "options/list" scroller's offset).
//! - App: `OPTIONS` sets the flag; `OPTIONS_CLOSE`, Back, and any row's action clear it; `OPTIONS_CARD` does nothing.
//! - App: on a name that [`side_of`] knows, `(self.taps, did) = player_sheet::tap(self.taps, now_ms, side, shown,
//!   paused)`, then do what `did` says. Those presses are no longer the "controls" action.

use super::*;

/// Opens the Options sheet.
pub const OPTIONS: &str = "video/options";
pub const OPTIONS_CLOSE: &str = "video/options/close";
/// The sheet itself: pressing it does nothing, so that only what's outside it closes it.
pub const OPTIONS_CARD: &str = "video/options/card";
/// The thirds of the picture, for a finger.
pub const TAP_LEFT: &str = "video/tap/left";
pub const TAP_MIDDLE: &str = "video/tap/middle";
pub const TAP_RIGHT: &str = "video/tap/right";

/// The least a finger can be asked to hit, in points.
const TOUCH: f32 = 48.0;

/// Two taps this close together on one side are a double tap.
pub const DOUBLE_TAP_MS: u64 = 300;
/// What each tap of a double tap's run skips, in seconds.
pub const TAP_SKIP: u32 = 10;

/// Whether the window is narrow, short or upright enough for the simple bar.
#[allow(dead_code)]
pub fn simple(viewport: &Viewport) -> bool {
    let (width, height) = viewport.size;
    !viewport.tv && (width < 704.0 || height < 500.0 || width < height)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// What is remembered between taps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TapRun {
    at: u64,
    side: Side,
    count: u32,
    /// The controls showed before the run's first tap.
    shown_before: bool,
}

/// What a tap on the picture does. A tap never pauses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tapped {
    Show,
    Hide,
    Nothing,
    /// Skip `by` seconds; the run has skipped `total` so far, for the mark over the picture. On a run's second tap
    /// `controls` is how the controls stood before the first, to put them back.
    Skip { by: i32, total: u32, controls: Option<bool> },
}

/// A finger's tap: a single one shows or hides the controls at once (they stay while paused), and a double tap on the
/// left or right third skips back or on, each more tap again. The middle has no double tap.
#[allow(dead_code)]
pub fn tap(previous: Option<TapRun>, at: u64, side: Side, shown: bool, paused: bool) -> (TapRun, Tapped) {
    let goes_on = previous.filter(|run| {
        side != Side::Middle && run.side == side && at >= run.at && at - run.at <= DOUBLE_TAP_MS
    });
    if let Some(run) = goes_on {
        let count = run.count.saturating_add(1);
        let by = if side == Side::Left { -(TAP_SKIP as i32) } else { TAP_SKIP as i32 };
        let controls = (count == 2).then_some(run.shown_before);
        let did = Tapped::Skip { by, total: (count - 1).saturating_mul(TAP_SKIP), controls };
        return (TapRun { at, count, ..run }, did);
    }
    let did = match (shown, paused) {
        (false, _) => Tapped::Show,
        (true, false) => Tapped::Hide,
        (true, true) => Tapped::Nothing,
    };
    (TapRun { at, side, count: 1, shown_before: shown }, did)
}

/// The third of the picture a name stands for.
#[allow(dead_code)]
pub fn side_of(name: &str) -> Option<Side> {
    match name {
        TAP_LEFT => Some(Side::Left),
        TAP_MIDDLE => Some(Side::Middle),
        TAP_RIGHT => Some(Side::Right),
        _ => None,
    }
}

/// The picture in thirds, for a finger only: a screen reader and the keys have the buttons, and "picture" under these.
#[allow(dead_code)]
pub fn tap_zones(scene: &mut Scene, viewport: &Viewport) {
    let (width, height) = viewport.size;
    let third = width / 3.0;
    for (at, name) in [TAP_LEFT, TAP_MIDDLE, TAP_RIGHT].into_iter().enumerate() {
        let node = scene.push(name, Rect::new(third * at as f32, 0.0, third, height), None, Paint::None);
        node.action = Some(Action::App(name));
        node.access = Some(Access::hidden());
    }
}

/// The simple bar over the picture.
#[allow(dead_code)]
pub fn simple_bar(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, playing: &Playing<'_>) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let left = inset.left + size;
    let right = width - inset.right - size;
    let tall = (size * 2.8).max(TOUCH);
    let gap = size * 0.8;
    let glass = black(150);
    let focus = |order: u32, group: &str| Some(Focus { order, group: Some(group.to_owned()) });

    let shade = Rect::new(0.0, height - size * 12.0, width, size * 12.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(210)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let paint = Paint::Box { fill: Fill::Vertical(black(170), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", Rect::new(0.0, 0.0, width, size * 7.0), None, paint);

    // Back, and the title between it and as much room on the other side.
    let top = inset.top + size;
    let back_w = (size * 4.5).max(TOUCH);
    let back = Pill {
        off: false,
        key: "player/back",
        words: "Back",
        spoken: "Back",
        rect: Rect::new(left, top, back_w, tall),
        action: Action::Back,
        fill: glass,
        color: WHITE,
        focus: focus(1, "player/top"),
    };
    pill(scene, size, back);
    let title_x = left + back_w + gap;
    top_title(scene, size, Rect::new(title_x, top, (right - back_w - gap - title_x).max(0.0), tall), playing);

    // -10, play and +30, large and round in the middle.
    let big = (size * 5.5).max(88.0);
    let step = (size * 4.4).max(68.0);
    let apart = ((right - left - big - step * 2.0) / 2.0).clamp(gap, size * 3.0);
    let middle = height / 2.0;
    let play_x = (width - big) / 2.0;
    let play = if playing.paused { "Play" } else { "Pause" };
    let (back_words, back_spoken) = (format!("−{}", playing.back), format!("Back {} seconds", playing.back));
    let (on_words, on_spoken) = (format!("+{}", playing.forward), format!("Forward {} seconds", playing.forward));
    let buttons = [
        (REWIND, back_words.as_str(), back_spoken.as_str(), play_x - apart - step, step, 4),
        (PLAY_PAUSE, play, play, play_x, big, 5),
        (FORWARD, on_words.as_str(), on_spoken.as_str(), play_x + big + apart, step, 6),
    ];
    for (key, words, spoken, x, across, order) in buttons {
        let main = key == PLAY_PAUSE;
        let button = Pill {
            off: false,
            key,
            words,
            spoken,
            rect: Rect::new(x, middle - across / 2.0, across, across),
            action: Action::App(key),
            fill: if main { theme.accent } else { glass },
            color: if main { theme.on_accent } else { WHITE },
            focus: focus(order, "player/row"),
        };
        pill(scene, size, button);
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    // At the foot: Options and Full screen, the timeline over them, and the times over that.
    let foot = height - inset.bottom - size * 0.6 - tall;
    let mut edge = right;
    let full = if playing.view.full { ("Window", "Leave the full screen") } else { ("Full screen", "Full screen") };
    let ends = [
        (playing::FULL, full, 7.5, 9, playing.view.can_full),
        (OPTIONS, ("Options", "Options: audio, subtitles, quality and more"), 6.0, 8, true),
    ];
    for (key, (words, spoken), wide, order, there) in ends {
        if !there {
            continue;
        }
        let wide = (size * wide).max(TOUCH);
        edge -= wide;
        let button = Pill {
            off: false,
            key,
            words,
            spoken,
            rect: Rect::new(edge, foot, wide, tall),
            action: Action::App(key),
            fill: glass,
            color: WHITE,
            focus: focus(order, "player/foot"),
        };
        pill(scene, size, button);
        edge -= gap;
    }

    let line = foot - TOUCH - size * 1.3;
    let half = (right - left) / 2.0;
    let elapsed = match playing.duration {
        Some(_) => clock(playing.position),
        None => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let paint = Paint::Text { text: elapsed.clone(), style: TextStyle::new(size, WHITE) };
    scene.push("time", Rect::new(left, line, half, size * 1.3), None, paint).access =
        Some(Access::new(Role::Text, elapsed));
    if playing.view.no_bar {
        return;
    }
    // Thin to see; the part a finger hits is as tall as `TOUCH`.
    let track = Rect::new(left + size * 0.6, foot - TOUCH / 2.0 - 2.0, right - left - size * 1.2, 4.0);
    let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.35)), radius: 2.0, border: None };
        scene.push("track", track, None, paint);
        return;
    };
    let left_over = format!("−{}", clock(duration - playing.position));
    let mut style = TextStyle::new(size, WHITE);
    style.align = Align::Right;
    let paint = Paint::Text { text: left_over.clone(), style };
    scene.push("remaining", Rect::new(left + half, line, half, size * 1.3), None, paint).access =
        Some(Access::new(Role::Text, format!("{left_over} left")));
    let mut said = format!("{} of {}", clock(playing.position), clock(duration));
    if let Some(name) = playing.view.scene {
        said = format!("{said}, {name}");
    }
    let range = Range::new(0.0, duration, playing.position.clamp(0.0, duration));
    if let Some(to) = playing.view.buffered {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.35)), radius: 2.0, border: None };
        scene.push("loaded", Rect { w: track.w * to.clamp(0.0, 1.0), ..track }, None, paint);
    }
    let done = (playing.position / duration).clamp(0.0, 1.0) as f32;
    // The seek bar's touch height is 2.4 times the size it is given.
    seek_bar(scene, theme, track, done, (said, range), size.max(TOUCH / 2.4));
    video::marks(scene, theme, track, &playing.view);
}

/// One line of the Options sheet: what pressing it does, its words, and what it is set to now.
pub struct OptionRow {
    pub key: &'static str,
    pub label: String,
    pub value: Option<String>,
}

/// What is chosen now, for the right end of the lines. The app fills in what it knows.
#[derive(Default)]
pub struct Values {
    pub audio: Option<String>,
    pub subtitles: Option<String>,
    pub quality: Option<String>,
    pub speed: Option<String>,
}

/// The lines of the sheet: what the bar of a wide window has as buttons of their own.
#[allow(dead_code)]
pub fn rows(playing: &Playing<'_>, values: &Values) -> Vec<OptionRow> {
    let view = &playing.view;
    let film = !playing.music;
    let queued = playing.steps.is_some();
    let steps = playing.steps.unwrap_or_default();
    let party = view.party.filter(|members| *members > 0).map(|members| members.to_string());
    let sound = if view.hushed { "Sound on" } else { "Mute" };
    let chapter = view.scene.map(str::to_owned);
    let all = [
        (playing::OPEN_AUDIO, "Audio & language", values.audio.clone(), film),
        (playing::OPEN_SUBTITLES, "Subtitles", values.subtitles.clone(), film),
        (playing::OPEN_QUALITY, "Quality", values.quality.clone(), film && view.served),
        (playing::OPEN_SPEED, "Speed", values.speed.clone(), film),
        (playing::OPEN_SCENES, "Chapters", chapter, film && view.scenes),
        (PREVIOUS, "Previous", None, queued),
        (NEXT, "Next", None, queued && steps.next),
        (UP_NEXT, "Up next", None, queued && !view.no_queue),
        (playing::HUSH, sound, None, true),
        (playing::ROTATE, "Rotate the picture", None, film && view.turns),
        (MINI, "Mini player", None, film),
        (REMOTE_OPEN, "Remote", None, view.can_remote),
        (PARTY_OPEN, "Watch party", party, view.party.is_some()),
        (PLAY_ON, "Play on another device", None, view.elsewhere),
        (playing::OPEN_INFO, "How this is playing", None, film),
        (SETTINGS, "All playback settings", None, true),
    ];
    all.into_iter()
        .filter(|(.., there)| *there)
        .map(|(key, label, value, _)| OptionRow { key, label: label.to_owned(), value })
        .collect()
}

/// The Options sheet, up from the bottom edge and never taller than 70% of the window. A longer list scrolls.
#[allow(dead_code)]
pub fn options_sheet(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    size: f32,
    rows: &[OptionRow],
    scrolled: Option<f32>,
) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let dim = Paint::Box { fill: Fill::Solid(black(150)), radius: 0.0, border: None };
    let node = scene.push("picture", Rect::new(0.0, 0.0, width, height), None, dim);
    node.action = Some(Action::App(OPTIONS_CLOSE));
    node.access = Some(Access::new(Role::Button, "Close options"));

    let wide = (width - inset.left - inset.right).min(640.0);
    let x = inset.left + (width - inset.left - inset.right - wide) / 2.0;
    let row_h = (size * 3.0).max(TOUCH);
    let grab = size * 1.2;
    let head = (size * 2.8).max(TOUCH);
    let pad = size;
    let content = row_h * rows.len() as f32;
    let high = (grab + head + content + pad + inset.bottom).min(height * 0.7);
    let card = Rect::new(x, height - high, wide, high);
    // Drawn on past the bottom edge, so that only the top is rounded.
    let radius = size * 1.2;
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, theme.border)) };
    let node = scene.push(OPTIONS_CARD, Rect { h: card.h + radius, ..card }, None, paint);
    node.action = Some(Action::App(OPTIONS_CARD));
    node.access = Some(Access::new(Role::Group, "Options"));

    let bar = Rect::new(card.x + (card.w - 40.0) / 2.0, card.y + (grab - 4.0) / 2.0, 40.0, 4.0);
    let paint = Paint::Box { fill: Fill::Solid(theme.text_secondary.with_opacity(0.6)), radius: 2.0, border: None };
    scene.push("options/grabber", bar, None, paint);

    let inner_x = card.x + pad;
    let inner_w = card.w - pad * 2.0;
    let close_w = (size * 5.0).max(TOUCH);
    let style = TextStyle::new(size * 1.15, theme.text).bold();
    let rect = Rect::new(inner_x, card.y + grab + (head - size * 1.5) / 2.0, inner_w - close_w - size, size * 1.5);
    scene.push("options/heading", rect, None, Paint::Text { text: "Options".into(), style }).access =
        Some(Access::new(Role::Heading, "Options"));
    let close = Pill {
        off: false,
        key: OPTIONS_CLOSE,
        words: "Close",
        spoken: "Close options",
        rect: Rect::new(inner_x + inner_w - close_w, card.y + grab, close_w, head),
        action: Action::App(OPTIONS_CLOSE),
        fill: theme.background,
        color: theme.text,
        focus: Some(Focus { order: 1, group: None }),
    };
    pill(scene, size, close);

    let list_y = card.y + grab + head;
    let list = Rect::new(inner_x, list_y, inner_w, (height - inset.bottom - list_y).max(0.0));
    let offset = scrolled.unwrap_or(0.0).clamp(0.0, (content - list.h).max(0.0));
    scene.scrollers.push(Scroller {
        id: NodeId::of("options/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content: content.max(list.h),
        offset,
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    for (at, row) in rows.iter().enumerate() {
        let rect = Rect::new(0.0, row_h * at as f32, list.w, row_h);
        let node = scene.push(row.key, rect, scroller, Paint::None);
        node.focus = Some(Focus { order: 2 + at as u32, group: None });
        node.action = Some(Action::App(row.key));
        let access = Access::new(Role::Button, row.label.as_str());
        let access = match &row.value {
            Some(value) => access.value(value.as_str()),
            None => access,
        };
        node.access = Some(access.at(at + 1, rows.len()));
        let text_y = rect.y + (row_h - size * 1.3) / 2.0;
        let label_w = if row.value.is_some() { rect.w * 0.55 } else { rect.w };
        let paint = Paint::Text { text: row.label.clone(), style: TextStyle::new(size, theme.text) };
        scene.push(&format!("{}/label", row.key), Rect::new(0.0, text_y, label_w, size * 1.3), scroller, paint);
        if let Some(value) = &row.value {
            let mut style = TextStyle::new(size * 0.9, theme.text_secondary);
            style.align = Align::Right;
            let paint = Paint::Text { text: value.clone(), style };
            let inside = Rect::new(rect.w * 0.55, text_y, rect.w * 0.45, size * 1.3);
            scene.push(&format!("{}/value", row.key), inside, scroller, paint);
        }
    }
    scene.default_focus = Some(NodeId::of(rows.first().map_or(OPTIONS_CLOSE, |row| row.key)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_tap_shows_or_hides_and_stays_while_paused() {
        assert_eq!(tap(None, 0, Side::Middle, false, false).1, Tapped::Show);
        assert_eq!(tap(None, 0, Side::Left, true, false).1, Tapped::Hide);
        assert_eq!(tap(None, 0, Side::Right, true, true).1, Tapped::Nothing);
    }

    #[test]
    fn a_double_tap_at_a_side_skips_and_counts_up() {
        let (run, _) = tap(None, 1000, Side::Left, false, false);
        let (run, did) = tap(Some(run), 1200, Side::Left, true, false);
        assert_eq!(did, Tapped::Skip { by: -10, total: 10, controls: Some(false) });
        let (_, did) = tap(Some(run), 1400, Side::Left, false, false);
        assert_eq!(did, Tapped::Skip { by: -10, total: 20, controls: None });
    }

    #[test]
    fn the_middle_a_late_tap_and_a_change_of_side_do_not_skip() {
        let (run, _) = tap(None, 0, Side::Middle, false, false);
        assert_eq!(tap(Some(run), 100, Side::Middle, true, false).1, Tapped::Hide);
        let (run, _) = tap(None, 0, Side::Right, false, false);
        assert_eq!(tap(Some(run), DOUBLE_TAP_MS + 1, Side::Right, true, false).1, Tapped::Hide);
        assert_eq!(tap(Some(run), 100, Side::Left, true, false).1, Tapped::Hide);
    }
}
