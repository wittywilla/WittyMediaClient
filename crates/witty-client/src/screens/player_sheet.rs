//! The video player on a phone or a small tablet: the simple bar (large -10, play and +30 over the picture, time and
//! timeline, Options and Full screen) and the Options sheet from the bottom edge. What a tap on the picture does is
//! `skip_mark::TapRun`'s, as for every size.

use super::*;

/// Opens the Options sheet.
pub const OPTIONS: &str = "video/options";
pub const OPTIONS_CLOSE: &str = "video/options/close";
/// The sheet itself: pressing it does nothing, so that only what's outside it closes it.
pub const OPTIONS_CARD: &str = "video/options/card";
/// The least a finger can be asked to hit, in points.
const TOUCH: f32 = 48.0;
/// The smallest the buttons over the picture are drawn.
const SMALLEST: f32 = 44.0;

/// The simple bar over the picture.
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

    // -10, play and +30, large and round, inside the middle third: the sides are for the double tap. Where three
    // fingers' worth don't fit there, play stays alone and the other two go to the bottom row.
    let third = width / 3.0;
    let fits = third >= SMALLEST * 3.0;
    let (step, big, apart) = ((size * 4.4).max(68.0), (size * 5.5).max(88.0), size * 1.5);
    let scale = (third / (big + step * 2.0 + apart * 2.0)).min(1.0);
    let step = (step * scale).max(SMALLEST);
    let room = if fits { third - step * 2.0 } else { third };
    let big = (big * scale).min(room).max(SMALLEST);
    let apart = (apart * scale).min((third - big - step * 2.0) / 2.0).max(0.0);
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
        if !main && !fits {
            continue;
        }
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
        pill(scene, size.min(across * 0.26), button);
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
    if !fits {
        let wide = ((edge - left - gap) / 2.0).clamp(SMALLEST, TOUCH);
        let ends = [(REWIND, &back_words, &back_spoken, 4), (FORWARD, &on_words, &on_spoken, 6)];
        for (at, (key, words, spoken, order)) in ends.into_iter().enumerate() {
            let button = Pill {
                off: false,
                key,
                words,
                spoken,
                rect: Rect::new(left + (wide + gap) * at as f32, foot, wide, tall),
                action: Action::App(key),
                fill: glass,
                color: WHITE,
                focus: focus(order, "player/foot"),
            };
            pill(scene, size.min(wide * 0.3), button);
        }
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

/// The lines of the sheet: what the bar of a wide window has as buttons of their own.
pub fn rows(playing: &Playing<'_>) -> Vec<OptionRow> {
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
        (playing::OPEN_AUDIO, "Audio & language", playing.heard.clone(), film),
        (playing::OPEN_SUBTITLES, "Subtitles", playing.read.clone(), film),
        (playing::OPEN_QUALITY, "Quality", Some(quality.to_owned()), film && view.served),
        (playing::OPEN_SPEED, "Speed", Some(speed), film),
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
