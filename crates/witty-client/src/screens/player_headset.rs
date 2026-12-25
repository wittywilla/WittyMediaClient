//! The controls over what plays, in a headset, in the order every app has them: Back and the title at the top's start,
//! the timeline, and under it one row with the time at its start, the transport in the middle and Subtitles, Audio, Up
//! next and More at its end. The buttons are round and large enough for a ray at arm's length, and the timeline is thin
//! to the eye and wide to the hand. A button says its name under itself while it is pointed at
//! (`player_sheet::name_shown`).

use super::*;

/// A round button across, and the Play in the middle, in points: 65 and 77 mm on a panel a metre away.
const DISC: f32 = 44.0;
const PLAY_DISC: f32 = 52.0;
/// Between two of them: 20 mm.
const APART: f32 = 14.0;
/// The timeline: 8 mm to the eye, and 40 mm to the hand ([`seek_bar`] makes its hit area 2.4 times the size it is
/// given).
const LINE: f32 = 5.5;
const GRAB: f32 = 27.0 / 2.4;

struct Disc {
    key: &'static str,
    icon: Option<&'static str>,
    words: String,
    spoken: String,
    works: bool,
}

impl Disc {
    fn pictured(key: &'static str, icon: &'static str, spoken: &str) -> Self {
        Self { key, icon: Some(icon), words: String::new(), spoken: spoken.to_owned(), works: true }
    }
}

pub(super) fn draw(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, playing: &Playing<'_>) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let view = &playing.view;
    let left = inset.left + size * 2.0;
    let right = width - inset.right - size * 2.0;

    let shade = Rect::new(0.0, height * 0.55, width, height * 0.45);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(200)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let paint = Paint::Box { fill: Fill::Vertical(black(160), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", Rect::new(0.0, 0.0, width, inset.top + size * 6.0), None, paint);
    // Back and the title, at the top's start; the title ends where the button for the set begins.
    let beside = if playing.tv && !playing.music { size * 9.0 } else { 0.0 };
    let back_at = Rect::new(left, inset.top + size, DISC, DISC);
    let from = back_at.right() + APART;
    heading(scene, size, Rect::new(from, back_at.y, (right - from - beside).max(0.0), DISC), playing);
    if beside > 0.0 {
        cast::corner(scene, viewport, theme);
    }

    let steps = playing.steps;
    let back = Disc { words: format!("−{}", playing.back), ..Disc::pictured(REWIND, "", "") };
    let back = Disc { icon: None, spoken: format!("Back {} seconds", playing.back), ..back };
    let on = Disc {
        key: FORWARD,
        icon: None,
        words: format!("+{}", playing.forward),
        spoken: format!("Forward {} seconds", playing.forward),
        works: true,
    };
    let (mark, word) = if playing.paused { (player_bar::PLAY, "Play") } else { (player_bar::PAUSE, "Pause") };
    let mut row = Vec::new();
    if steps.is_some() {
        row.push(Disc::pictured(PREVIOUS, player_bar::PREV, "Previous"));
    }
    row.push(back);
    row.push(Disc::pictured(PLAY_PAUSE, mark, word));
    row.push(on);
    if let Some(steps) = steps {
        row.push(Disc { works: steps.next, ..Disc::pictured(NEXT, player_bar::SKIP_ON, "Next") });
    }
    let mut ends = Vec::new();
    if !playing.music {
        ends.push(Disc::pictured(playing::OPEN_SUBTITLES, player_bar::SUBS, "Subtitles"));
        if view.audio {
            ends.push(Disc::pictured(playing::OPEN_AUDIO, player_bar::AUDIO, "Audio"));
        }
    }
    if steps.is_some() && !view.no_queue {
        ends.push(Disc::pictured(UP_NEXT, player_bar::LIST, "Up next"));
    }
    let more = if playing.music { SETTINGS } else { player_sheet::OPTIONS };
    ends.push(Disc::pictured(more, player_bar::MORE, "More: speed, quality, chapters and the rest"));

    let time = match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    // Room under the row for the name of what is pointed at.
    let middle = height - inset.bottom - size * 3.0 - PLAY_DISC / 2.0;
    let across = |disc: &Disc| if disc.key == PLAY_PAUSE { PLAY_DISC } else { DISC };
    let wide = |list: &[Disc]| list.iter().map(across).sum::<f32>() + APART * list.len().saturating_sub(1) as f32;
    let (transport, pickers) = (wide(&row), wide(&ends));
    // The transport is in the middle of the panel, and moves toward the start where the end's buttons need the room.
    // The time stands beside it where there is room, else above the row.
    let ends_from = right - pickers;
    let transport_from = ((width - transport) / 2.0).min(ends_from - APART - transport).max(left);
    let time_wide = size * 0.6 * time.chars().count() as f32;
    let beside_row = left + time_wide + size <= transport_from;
    let line = middle - PLAY_DISC / 2.0 - size * if beside_row { 1.5 } else { 3.0 };
    let mut order = 1;
    disc(scene, theme, size, back_at, Disc::pictured("player/back", player_bar::BACK, "Back"), &mut order);
    for (list, start) in [(row, transport_from), (ends, ends_from)] {
        let mut x = start;
        for one in list {
            let side = across(&one);
            let rect = Rect::new(x, middle - side / 2.0, side, side);
            x += side + APART;
            disc(scene, theme, size, rect, one, &mut order);
        }
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    let top = if beside_row { middle - size * 0.65 } else { line + GRAB };
    let paint = Paint::Text { text: time.clone(), style: TextStyle::new(size, WHITE) };
    scene.push("time", Rect::new(left, top, time_wide, size * 1.3), None, paint).access =
        Some(Access::new(Role::Text, time));
    if view.no_bar {
        return;
    }
    let track = Rect::new(left, line - LINE / 2.0, right - left, LINE);
    let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.24)), radius: 3.0, border: None };
        scene.push("track", track, None, paint);
        return;
    };
    let done = (playing.position / duration).clamp(0.0, 1.0) as f32;
    let said = format!("{} of {}", clock(playing.position), clock(duration));
    let range = Range::new(0.0, duration, playing.position.clamp(0.0, duration));
    seek_bar(scene, theme, track, done, (said, range), GRAB);
}

/// One round button.
fn disc(scene: &mut Scene, theme: &Theme, size: f32, rect: Rect, disc: Disc, order: &mut u32) {
    let side = rect.w;
    let middle = rect.y + rect.h / 2.0;
    let fade = |colour: Rgba| if disc.works { colour } else { colour.with_opacity(0.45) };
    let (fill, ink) = if disc.key == PLAY_PAUSE { (theme.accent, theme.on_accent) } else { (black(153), WHITE) };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: side / 2.0, border: None };
    let node = scene.push(disc.key, rect, None, paint);
    node.focus = Some(Focus { order: *order + 3, group: Some("player/row".to_owned()) });
    *order += 1;
    node.action = disc.works.then_some(match disc.key {
        "player/back" => Action::Back,
        key => Action::App(key),
    });
    node.access = Some(Access::new(Role::Button, disc.spoken).disabled(!disc.works));
    if let Some(path) = disc.icon {
        let mark = side * 0.5;
        let at = Rect::new(rect.x + (side - mark) / 2.0, middle - mark / 2.0, mark, mark);
        let paint = Paint::Icon { name: format!("outline:{path}"), color: fade(ink) };
        scene.push(&format!("{}/icon", disc.key), at, None, paint);
    } else {
        let style = TextStyle::new(size, fade(ink)).bold().centered();
        let inside = Rect::new(rect.x, middle - size * 0.65, side, size * 1.3);
        scene.push(&format!("{}/label", disc.key), inside, None, Paint::Text { text: disc.words, style });
    }
}

/// The title and what it is from, read from the start beside Back.
fn heading(scene: &mut Scene, size: f32, area: Rect, playing: &Playing<'_>) {
    let spoken = match playing.subtitle {
        Some(subtitle) => format!("{}, {subtitle}", playing.title),
        None => playing.title.to_owned(),
    };
    let (title_h, sub_h) = (size * 1.4, size * 1.1);
    let under = if playing.subtitle.is_some() { sub_h } else { 0.0 };
    let top = area.y + (area.h - title_h - under).max(0.0) / 2.0;
    let style = TextStyle::new(size * 1.05, WHITE).bold();
    let paint = Paint::Text { text: playing.title.to_owned(), style };
    scene.push("title", Rect::new(area.x, top, area.w, title_h), None, paint).access =
        Some(Access::new(Role::Heading, spoken));
    if let Some(subtitle) = playing.subtitle {
        let style = TextStyle::new(size * 0.8, WHITE.with_opacity(0.75));
        let paint = Paint::Text { text: subtitle.to_owned(), style };
        scene.push("title/sub", Rect::new(area.x, top + title_h, area.w, sub_h), None, paint);
    }
}
