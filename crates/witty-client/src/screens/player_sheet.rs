//! The video player on a phone or a small tablet: the simple bar (large -10, play and +30 over the picture, time and
//! timeline, Options and Full screen) and the Options sheet from the bottom edge. What a tap on the picture does is
//! `skip_mark::TapRun`'s, as for every size.

use super::music::{
    BACK_SHAPE as TURN_BACK_SHAPE, FULL_SHAPE, MORE_SHAPE, ON_SHAPE as TURN_ON_SHAPE, PAUSE_SHAPE, PLAY_SHAPE,
    WINDOW_SHAPE, jump, round,
};
use super::player_bar::REMOTE as REMOTE_SHAPE;
use super::*;

/// The arrow of the way back.
const BACK_SHAPE: &str = "M20 11H7.8l5.6-5.6L12 4l-8 8 8 8 1.4-1.4L7.8 13H20z";

/// Opens the Options sheet.
pub const OPTIONS: &str = "video/options";
pub const OPTIONS_CLOSE: &str = "video/options/close";
/// The sheet itself: pressing it does nothing, so that only what's outside it closes it.
pub const OPTIONS_CARD: &str = "video/options/card";
/// The least a finger can be asked to hit, in points.
const TOUCH: f32 = 48.0;

/// The simple bar over the picture.
pub fn simple_bar(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, playing: &Playing<'_>) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let left = inset.left + size;
    let right = width - inset.right - size;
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
    let square = |key: &'static str, spoken: &'static str, x: f32, y: f32, order: u32, group: &str| Pill {
        off: false,
        key,
        words: "",
        spoken,
        rect: Rect::new(x, y, TOUCH, TOUCH),
        action: if key == "player/back" { Action::Back } else { Action::App(key) },
        fill: glass,
        color: WHITE,
        focus: focus(order, group),
    };
    round(scene, square("player/back", "Back", left, top, 1, "player/top"), BACK_SHAPE);
    // At the far side what the web has there: What did they say?, other devices and the corner.
    let view = &playing.view;
    let mut start = right;
    let far = [
        (MINI, player_bar::MINI_ICON, "Mini: keep playing in the corner", 5, true),
        (PLAY_ON, player_bar::DEVICES, "Play on another device", 4, view.elsewhere),
        (playing::SAID, player_bar::RETURN, "What did they say?", 3, view.said),
    ];
    for (key, shape, spoken, order, there) in far {
        if there {
            start -= TOUCH;
            round(scene, square(key, spoken, start, top, order, "player/top"), shape);
            start -= gap * 0.6;
        }
    }
    let title_x = left + TOUCH + gap;
    player_bar::title(scene, size, Rect::new(title_x, top, (start - title_x).max(0.0), TOUCH), playing);

    // -10, play and +30, round, in the middle: the sides are for the double tap.
    let (step, big, apart) = (48.0, 72.0, 32.0);
    let middle = height / 2.0;
    let play_x = (width - big) / 2.0;
    let (play_shape, play) = if playing.paused { (PLAY_SHAPE, "Play") } else { (PAUSE_SHAPE, "Pause") };
    let (back, on) = (playing.back.to_string(), playing.forward.to_string());
    let (back_spoken, on_spoken) = (format!("Back {back} seconds"), format!("Forward {on} seconds"));
    let buttons = [
        (REWIND, TURN_BACK_SHAPE, Some(back.as_str()), back_spoken.as_str(), play_x - apart - step, step, 6),
        (PLAY_PAUSE, play_shape, None, play, play_x, big, 7),
        (FORWARD, TURN_ON_SHAPE, Some(on.as_str()), on_spoken.as_str(), play_x + big + apart, step, 8),
    ];
    for (key, shape, seconds, spoken, x, across, order) in buttons {
        let main = key == PLAY_PAUSE;
        let button = Pill {
            off: false,
            key,
            words: "",
            spoken,
            rect: Rect::new(x, middle - across / 2.0, across, across),
            action: Action::App(key),
            fill: if main { theme.accent } else { glass },
            color: if main { theme.on_accent } else { WHITE },
            focus: focus(order, "player/row"),
        };
        match seconds {
            Some(seconds) => jump(scene, button, shape, seconds),
            None => round(scene, button, shape),
        }
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    // At the foot: the timeline, and under it the time at the start with the remote, Options and Full screen at the end.
    let foot = height - inset.bottom - size * 0.6 - TOUCH;
    let mut edge = right;
    let full = if playing.view.full { (WINDOW_SHAPE, "Leave the full screen") } else { (FULL_SHAPE, "Full screen") };
    let ends = [
        (playing::FULL, full, 11, playing.view.can_full),
        (OPTIONS, (MORE_SHAPE, "Options: audio, subtitles, quality and more"), 10, true),
        (REMOTE_OPEN, (REMOTE_SHAPE, "Remote on the screen"), 9, playing.view.can_remote),
    ];
    for (key, (shape, spoken), order, there) in ends {
        if !there {
            continue;
        }
        edge -= TOUCH;
        round(scene, square(key, spoken, edge, foot, order, "player/foot"), shape);
        edge -= gap;
    }
    let time = match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position.min(duration)), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let paint = Paint::Text { text: time.clone(), style: TextStyle::new(size * 0.9, WHITE) };
    let place = Rect::new(left, foot + (TOUCH - size * 1.2) / 2.0, (edge - left).max(0.0), size * 1.2);
    scene.push("time", place, None, paint).access = Some(Access::new(Role::Text, time));
    if playing.view.no_bar {
        return;
    }
    // Thin to see; the part a finger hits is as tall as `TOUCH`.
    let track = Rect::new(left, foot - TOUCH / 2.0 - 2.0, right - left, 4.0);
    let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.35)), radius: 2.0, border: None };
        scene.push("track", track, None, paint);
        return;
    };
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

/// The lines of the sheet: what the bar of a wide window has as buttons of their own.
pub fn rows(playing: &Playing<'_>, frames: bool) -> Vec<OptionRow> {
    let view = &playing.view;
    let film = !playing.music;
    let queued = playing.steps.is_some();
    let steps = playing.steps.unwrap_or_default();
    let party = view.party.filter(|members| *members > 0).map(|members| members.to_string());
    // The same words as the wide bar's buttons.
    let quality = if view.quality.is_empty() { "Auto" } else { view.quality };
    let speed = format!("{}×", if view.speed > 0.0 { view.speed } else { 1.0 });
    let sound = if view.hushed { "Sound on" } else { "Mute" };
    let chapter = view.scene.map(str::to_owned);
    let all = [
        (playing::SAID, "What did they say?", None, view.said),
        (playing::OPEN_AUDIO, "Audio & language", playing.heard.clone(), film),
        (playing::OPEN_SUBTITLES, "Subtitles", playing.read.clone(), film),
        (playing::OPEN_QUALITY, "Quality", Some(quality.to_owned()), film && view.served),
        (playing::OPEN_SPEED, "Speed", Some(speed), film),
        (playing::OPEN_SCENES, "Chapters", chapter, film && view.scenes),
        // On a phone these are under More, in all the playback settings.
        (playing::FRAME_BACK, "Previous frame", None, frames && film && playing.paused),
        (playing::FRAME_ON, "Next frame", None, frames && film && playing.paused),
        (PREVIOUS, "Previous", None, queued),
        (NEXT, "Next", None, queued && steps.next),
        (UP_NEXT, "Up next", None, queued && !view.no_queue),
        (playing::HUSH, sound, None, true),
        (playing::ROTATE, "Rotate the picture", None, film && view.turns),
        (playing::SMALL, "Picture in picture", None, film && view.pip),
        (playing::AIRPLAY, "AirPlay", None, film && view.airplay),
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

/// The Options sheet, up from the bottom edge and never taller than 70% of the window. A longer list scrolls. On a
/// television it is a panel at the right, where every other list of the player is.
pub fn options_sheet(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    size: f32,
    rows: &[OptionRow],
    scrolled: Option<f32>,
) {
    let (width, height) = viewport.size;
    let inset = safe(viewport).insets;
    let tv = viewport.tv;
    let dim = Paint::Box { fill: Fill::Solid(black(150)), radius: 0.0, border: None };
    let node = scene.push("picture", Rect::new(0.0, 0.0, width, height), None, dim);
    node.action = Some(Action::App(OPTIONS_CLOSE));
    node.access = Some(Access::new(Role::Button, "Close options"));

    let free = width - inset.left - inset.right;
    let wide = if tv { size * 27.0 } else { free.min(640.0_f32.max(size * 30.0)) };
    let x = if tv { width - inset.right - size - wide } else { inset.left + (free - wide) / 2.0 };
    let row_h = (size * 3.0).max(TOUCH);
    let grab = if tv { size } else { size * 1.2 };
    let head = (size * 2.8).max(TOUCH);
    let pad = size;
    let content = row_h * rows.len() as f32;
    // Under the way out there is room for the ring round the first line.
    let under = size * 0.75;
    let all = grab + head + under + content + pad;
    let card = if tv {
        let top = inset.top + size;
        let most = height - inset.bottom - size - top;
        // The last line of a longer list is cut in its middle, which says that there is more.
        let lines = (most - grab - head - under - pad) / row_h;
        let cut = most - (lines - ((lines - 0.6).floor() + 0.6)) * row_h;
        Rect::new(x, top, wide, if all <= most { all } else { cut })
    } else {
        let high = (all + inset.bottom).min(height * 0.7);
        Rect::new(x, height - high, wide, high)
    };
    // Drawn on past the bottom edge, so that only the top is rounded.
    let radius = size * 1.2;
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius, border: Some((1.0, theme.border)) };
    let node = scene.push(OPTIONS_CARD, Rect { h: card.h + if tv { 0.0 } else { radius }, ..card }, None, paint);
    node.action = Some(Action::App(OPTIONS_CARD));
    node.access = Some(Access::new(Role::Group, "Options"));

    if !tv {
        let bar = Rect::new(card.x + (card.w - 40.0) / 2.0, card.y + (grab - 4.0) / 2.0, 40.0, 4.0);
        let paint = Paint::Box { fill: Fill::Solid(theme.text_secondary.with_opacity(0.6)), radius: 2.0, border: None };
        scene.push("options/grabber", bar, None, paint);
    }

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
        fill: raised(theme),
        color: theme.text,
        focus: Some(Focus { order: 1, group: None }),
    };
    pill(scene, size, close);

    let list_y = card.y + grab + head + under;
    let end = if tv { card.bottom() - pad } else { height - inset.bottom };
    let list = Rect::new(inner_x - size * 0.5, list_y, inner_w + size, (end - list_y).max(0.0));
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
        let (from, room) = (size * 0.5, rect.w - size);
        // Nothing to see until it has focus, whose ring takes its corners from this.
        let ground = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.6, border: None };
        let node = scene.push(row.key, rect, scroller, ground);
        node.focus = Some(Focus { order: 2 + at as u32, group: None });
        node.action = Some(Action::App(row.key));
        let access = Access::new(Role::Button, row.label.as_str());
        let access = match &row.value {
            Some(value) => access.value(value.as_str()),
            None => access,
        };
        node.access = Some(access.at(at + 1, rows.len()));
        let text_y = rect.y + (row_h - size * 1.3) / 2.0;
        // What it is set to takes what it needs, and the words the rest.
        let value_w = row.value.as_deref().map_or(0.0, |value| {
            let spare = room - about_wide(&row.label, size) - size;
            (about_wide(value, size * 0.9) + size * 0.4).min(spare.max(room * 0.45))
        });
        let label_w = room - value_w - if value_w > 0.0 { size * 0.6 } else { 0.0 };
        let paint = Paint::Text { text: row.label.clone(), style: TextStyle::new(size, theme.text) };
        scene.push(&format!("{}/label", row.key), Rect::new(from, text_y, label_w, size * 1.3), scroller, paint);
        if let Some(value) = &row.value {
            let mut style = TextStyle::new(size * 0.9, theme.text_secondary);
            style.align = Align::Right;
            let paint = Paint::Text { text: value.clone(), style };
            let inside = Rect::new(from + room - value_w, text_y, value_w, size * 1.3);
            scene.push(&format!("{}/value", row.key), inside, scroller, paint);
        }
    }
    scene.default_focus = Some(NodeId::of(rows.first().map_or(OPTIONS_CLOSE, |row| row.key)));
}

/// The name of the button that is pointed at, beside it: for a headset, whose ray is the one way to ask what a
/// picture does before pressing it.
pub fn name_shown(scene: &mut Scene, viewport: &Viewport, theme: &Theme, over: Option<NodeId>) {
    let Some((rect, label)) = over.and_then(|id| scene.node(id)).and_then(|node| {
        let access = node.access.as_ref().filter(|access| access.role == Role::Button)?;
        node.action.as_ref()?;
        // Not the picture, and not a row that says its own words.
        let small = node.scroller.is_none() && node.rect.w <= 120.0 && node.rect.h <= 120.0;
        small.then(|| (node.rect, access.label.split(':').next().unwrap_or_default().to_owned()))
    }) else {
        return;
    };
    let size = base(viewport);
    let wide = (label.chars().count() as f32 * size * 0.6 + size * 1.6).min(viewport.size.0);
    let high = size * 2.0;
    let x = (rect.x + (rect.w - wide) / 2.0).clamp(0.0, viewport.size.0 - wide);
    // Under the button, where the hand that points at it doesn't cover it; over it where the panel ends first.
    let below = rect.bottom() + size * 0.4;
    let y = if below + high > viewport.size.1 { rect.y - high - size * 0.4 } else { below };
    let plate = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.5, border: Some((1.0, theme.border)) };
    scene.push("player/name", Rect::new(x, y, wide, high), None, plate);
    let inside = Rect::new(x, y + (high - size * 1.3) / 2.0, wide, size * 1.3);
    let style = TextStyle::new(size, theme.text).centered().lines(1);
    scene.push("player/name/words", inside, None, Paint::Text { text: label, style });
}
