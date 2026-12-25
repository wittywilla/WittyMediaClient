//! The controls over what plays, in a headset: one row of round buttons, each large enough for a ray at arm's length, and
//! a timeline that is thin to the eye and wide to the hand. Everything else is behind "…". A button says its name under
//! itself while it is pointed at (`player_sheet::name_shown`).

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
    // The title ends where the button for the set begins.
    let beside = if playing.tv && !playing.music { size * 9.0 } else { 0.0 };
    top_title(scene, size, Rect::new(left, inset.top + size, right - left - beside, size * 2.8), playing);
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
    let mut row = vec![Disc::pictured("player/back", player_bar::BACK, "Back")];
    if steps.is_some() {
        row.push(Disc::pictured(PREVIOUS, player_bar::PREV, "Previous"));
    }
    row.push(back);
    row.push(Disc::pictured(PLAY_PAUSE, mark, word));
    row.push(on);
    if let Some(steps) = steps {
        row.push(Disc { works: steps.next, ..Disc::pictured(NEXT, player_bar::SKIP_ON, "Next") });
    }
    if !playing.music {
        row.push(Disc::pictured(playing::OPEN_SUBTITLES, player_bar::SUBS, "Subtitles"));
    }
    let more = if playing.music { SETTINGS } else { player_sheet::OPTIONS };
    row.push(Disc::pictured(more, player_bar::MORE, "More: sound, subtitles, quality and the rest"));

    let across = |disc: &Disc| if disc.key == PLAY_PAUSE { PLAY_DISC } else { DISC };
    let wide = row.iter().map(across).sum::<f32>() + APART * (row.len() - 1) as f32;
    // Room under the row for the name of what is pointed at.
    let middle = height - inset.bottom - size * 3.0 - PLAY_DISC / 2.0;
    let mut x = (width - wide) / 2.0;
    for (order, disc) in row.into_iter().enumerate() {
        let side = across(&disc);
        let main = disc.key == PLAY_PAUSE;
        let rect = Rect::new(x, middle - side / 2.0, side, side);
        x += side + APART;
        let fade = |colour: Rgba| if disc.works { colour } else { colour.with_opacity(0.45) };
        let (fill, ink) = if main { (theme.accent, theme.on_accent) } else { (black(153), WHITE) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: side / 2.0, border: None };
        let node = scene.push(disc.key, rect, None, paint);
        node.focus = Some(Focus { order: order as u32 + 4, group: Some("player/row".to_owned()) });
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
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    let line = middle - PLAY_DISC / 2.0 - size * 1.5;
    let time = match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let paint = Paint::Text { text: time.clone(), style: TextStyle::new(size, WHITE) };
    scene.push("time", Rect::new(left, line - GRAB - size * 1.5, right - left, size * 1.3), None, paint).access =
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
