//! The video player's controls on a wide window, the same layout as the web's: a top line with the title, the timeline
//! over the full width, and under it one row in three parts (time and sound; the transport; the pickers).

use std::borrow::Cow;

use super::safe as screens_safe;
use super::*;

/// Outlines on a 24 by 24 grid.
pub(super) const BACK: &str = "M20 11H7.8l5.6-5.6L12 4l-8 8 8 8 1.4-1.4L7.8 13H20z";
const BACK_RTL: &str = "M4 11h12.2l-5.6-5.6L12 4l8 8-8 8-1.4-1.4 5.6-5.6H4z";
pub(super) const PLAY: &str = "M8 5v14l11-7z";
pub(super) const PAUSE: &str = "M6 5h4v14H6zM14 5h4v14h-4z";
pub(super) const PREV: &str = "M6 6h2v12H6zM9.5 12l8.5 6V6z";
pub(super) const SKIP_ON: &str = "M16 6h2v12h-2zM6 18l8.5-6L6 6z";
pub(super) const SOUND: &str = "M3 9v6h4l5 5V4L7 9zM16.5 12a4.5 4.5 0 0 0-2.5-4v8a4.5 4.5 0 0 0 2.5-4z";
pub(super) const MUTED: &str = "M3 9v6h4l5 5V4L7 9zM15 9.4L16.4 8l2.1 2.1L20.6 8 22 9.4 19.9 11.5 22 13.6 20.6 15l-2.1-2.1L16.4 15 15 13.6l2.1-2.1z";
pub(super) const AUDIO: &str = "M11 4h2v16h-2zM7 8h2v8H7zM15 8h2v8h-2zM3 10.5h2v3H3zM19 10.5h2v3h-2z";
pub(super) const SUBS: &str = "M3 5h18v14H3zM5 7v10h14V7zM7 13h6v2H7zM15 13h2v2h-2z";
const CHAPTERS: &str = "M4 5h3v3H4zM9 5h11v3H9zM4 10.5h3v3H4zM9 10.5h11v3H9zM4 16h3v3H4zM9 16h11v3H9z";
const REMOTE_ICON: &str = "M8 2h8v20H8zM10 4v16h4V4zM11 6h2v2h-2zM11 10h2v2h-2z";
pub(super) const MORE: &str = "M4 10h4v4H4zM10 10h4v4h-4zM16 10h4v4h-4z";
pub(super) const FULL_ICON: &str = "M4 4h6v2H6v4H4zM14 4h6v6h-2V6h-4zM4 14h2v4h4v2H4zM18 14h2v6h-6v-2h4z";
pub(super) const WINDOW_ICON: &str = "M8 4h2v6H4V8h4zM14 4h2v4h4v2h-6zM4 14h6v6H8v-4H4zM14 14h6v2h-4v4h-2z";
const PARTY_ICON: &str = "M5 6h6v6H5zM13 6h6v6h-6zM3 14h10v4H3zM15 14h6v4h-6z";
const DEVICES: &str = "M2 5h14v2H4v8h8v2H2zM15 9h7v11h-7zM17 11v7h3v-7z";
pub(super) const MINI_ICON: &str = "M3 5h18v14H3zM5 7v10h14V7zM12 12h6v4h-6z";
pub(super) const LIST: &str = "M4 6h12v2H4zM4 11h12v2H4zM4 16h8v2H4zM16 14v7l5-3.5z";

/// Words somebody said.
const SPEECH: &str = "M3 4h18v13H10l-5 4v-4H3zM5 6v9h2v2l2.4-2H19V6zM8 9.5h2v2H8zM11 9.5h2v2h-2zM14 9.5h2v2h-2z";

const NEXT_EPISODE: &str = "player/next-episode";

/// The unit (the web's rem) this layout takes, where it fits: phones and small windows have their own.
fn unit(viewport: &Viewport, size: f32) -> Option<f32> {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let unit = size.min(free / 53.5);
    (unit >= size * 0.75 && viewport.size.1 >= 460.0).then_some(unit)
}

pub(super) fn fits(viewport: &Viewport) -> bool {
    unit(viewport, base(viewport)).is_some()
}

/// One control: an icon, words, or both.
pub(super) struct Control<'a> {
    pub(super) key: &'static str,
    pub(super) icon: Option<&'static str>,
    pub(super) words: Option<String>,
    pub(super) spoken: Cow<'a, str>,
    pub(super) wide: f32,
    pub(super) order: u32,
    pub(super) off: bool,
    /// Filled with the accent: what is on, and the round Play.
    pub(super) on: bool,
    /// A chip has a box; an icon alone has none.
    pub(super) boxed: bool,
}

impl<'a> Control<'a> {
    pub(super) fn chip(key: &'static str, icon: Option<&'static str>, words: Option<&str>, spoken: &'a str, u: f32) -> Self {
        let letters = words.map_or(0.0, |words| words.chars().count() as f32 * u * 0.54);
        let pictured = if icon.is_some() { u * 1.125 } else { 0.0 };
        let between = if icon.is_some() && words.is_some() { u * 0.25 } else { 0.0 };
        let least = if words.is_some() && icon.is_none() { u * 3.0 } else { u * 2.35 };
        let wide = (letters + pictured + between + u * 1.1).max(least);
        let words = words.map(str::to_owned);
        let spoken = spoken.into();
        Self { key, icon, words, spoken, wide, order: 0, off: false, on: false, boxed: true }
    }

    pub(super) fn icon(key: &'static str, icon: &'static str, spoken: &'a str, u: f32) -> Self {
        let wide = u * 2.5;
        let spoken = spoken.into();
        Self { key, icon: Some(icon), words: None, spoken, wide, order: 0, off: false, on: false, boxed: false }
    }

    pub(super) fn draw(self, scene: &mut Scene, theme: &Theme, u: f32, x: f32, middle: f32, group: &str) {
        let round = self.on && !self.boxed;
        let tall = if round { u * 3.0 } else if self.boxed { u * 2.35 } else { u * 2.5 };
        let rect = Rect::new(x, middle - tall / 2.0, self.wide, tall);
        let fade = |colour: Rgba| if self.off { colour.with_opacity(0.5) } else { colour };
        let (fill, color) = if self.on { (theme.accent, theme.on_accent) } else { (black(133), WHITE) };
        let paint = if self.boxed || self.on {
            let radius = if round { tall / 2.0 } else { u * 0.5 };
            let border = (!self.on).then_some((1.0, WHITE.with_opacity(0.24)));
            Paint::Box { fill: Fill::Solid(fade(fill)), radius, border }
        } else {
            Paint::None
        };
        let node = scene.push(self.key, rect, None, paint);
        node.focus = Some(Focus { order: self.order, group: Some(group.to_owned()) });
        node.action = (!self.off).then_some(Action::App(self.key));
        node.access = Some(Access::new(Role::Button, self.spoken).disabled(self.off));
        let side = u * if round { 1.75 } else if self.boxed { 1.125 } else { 1.375 };
        let style = TextStyle::new(u * 0.875, fade(color)).bold().centered();
        let line = u * 0.875 * 1.3;
        let mut inside = Rect::new(rect.x, middle - line / 2.0, rect.w, line);
        if let Some(path) = self.icon {
            let spare = if self.words.is_some() { u * 0.55 } else { (rect.w - side) / 2.0 };
            let at = Rect::new(rect.x + spare, middle - side / 2.0, side, side);
            let paint = Paint::Icon { name: format!("outline:{path}"), color: fade(color) };
            scene.push(&format!("{}/icon", self.key), at, None, paint);
            inside = Rect::new(at.right() + u * 0.25, inside.y, (rect.right() - at.right() - u * 0.55).max(0.0), line);
        }
        if let Some(words) = self.words {
            scene.push(&format!("{}/label", self.key), inside, None, Paint::Text { text: words, style });
        }
    }
}

pub(super) fn row_width(row: &[Control<'_>], gap: f32) -> f32 {
    row.iter().map(|control| control.wide).sum::<f32>() + gap * row.len().saturating_sub(1) as f32
}

/// The pickers at the far end of the row.
fn ends(playing: &Playing<'_>, u: f32, room: f32) -> Vec<Control<'static>> {
    // Words beside the icons only where the bar is very wide, and only where the transport still stands in the middle.
    let most = room / 2.0 - u * 8.5;
    if room >= u * 85.0 {
        let worded = pickers(playing, u, true);
        if row_width(&worded, u * 0.25) <= most {
            return worded;
        }
    }
    pickers(playing, u, false)
}

fn pickers(playing: &Playing<'_>, u: f32, worded: bool) -> Vec<Control<'static>> {
    let view = &playing.view;
    let steps = playing.steps;
    let film = !playing.music;
    let said = |words: &'static str| worded.then_some(words);
    let mut ends = Vec::new();
    if steps.is_some() && !view.no_queue {
        ends.push(Control::chip(UP_NEXT, Some(LIST), said("Up next"), "Up next", u));
    }
    if film && view.audio {
        ends.push(Control::chip(playing::OPEN_AUDIO, Some(AUDIO), said("Audio"), "Choose the sound track", u));
    }
    if film && view.subtitles {
        ends.push(Control::chip(playing::OPEN_SUBTITLES, Some(SUBS), said("Subtitles"), "Choose subtitles", u));
    }
    if view.said {
        ends.push(Control::chip(playing::SAID, Some(SPEECH), said("What did they say?"), "What did they say?", u));
    }
    if film && view.served {
        let size = if view.quality.is_empty() { "Auto" } else { view.quality };
        let mut quality = Control::chip(playing::OPEN_QUALITY, None, Some(size), "Choose the quality", u);
        quality.spoken = format!("Quality: {size}").into();
        ends.push(quality);
    }
    // Nothing said is the normal speed.
    let pace = format!("{}×", if view.speed > 0.0 { view.speed } else { 1.0 });
    let mut speed = Control::chip(playing::OPEN_SPEED, None, Some(&pace), "Choose the speed", u);
    speed.spoken = format!("Speed: {pace}").into();
    ends.push(speed);
    if film && view.scenes {
        ends.push(Control::chip(playing::OPEN_SCENES, Some(CHAPTERS), said("Chapters"), "Choose a scene", u));
    }
    // A picture at a time, while it stands still.
    if film && playing.paused {
        ends.push(Control::chip(playing::FRAME_BACK, None, Some("‹ Frame"), "Back one frame", u));
        ends.push(Control::chip(playing::FRAME_ON, None, Some("Frame ›"), "On one frame", u));
    }
    if view.can_remote {
        let mut remote =
            Control::chip(REMOTE_OPEN, Some(REMOTE_ICON), said("WittyRemote"), "Remote on the screen", u);
        remote.on = view.remote || view.pad.is_some();
        ends.push(remote);
    }
    ends.push(Control::chip(SETTINGS, Some(MORE), None, "Settings: audio, subtitles and speed", u));
    if view.can_full {
        let (mark, spoken) =
            if view.full { (WINDOW_ICON, "Leave the full screen") } else { (FULL_ICON, "Full screen") };
        ends.push(Control::icon(playing::FULL, mark, spoken, u));
    }
    ends
}

/// The keys in the middle of the row.
fn transport(playing: &Playing<'_>, u: f32) -> Vec<Control<'static>> {
    let steps = playing.steps;
    let (back_words, back_spoken) = (format!("−{}", playing.back), format!("Back {} seconds", playing.back));
    let (on_words, on_spoken) = (format!("+{}", playing.forward), format!("Forward {} seconds", playing.forward));
    let mut part = Vec::new();
    if steps.is_some() {
        part.push(Control::chip(PREVIOUS, Some(PREV), None, "Previous", u));
    }
    let mut back = Control::chip(REWIND, None, Some(&back_words), "", u);
    back.spoken = back_spoken.into();
    part.push(back);
    let (mark, word) = if playing.paused { (PLAY, "Play") } else { (PAUSE, "Pause") };
    let mut play = Control::icon(PLAY_PAUSE, mark, word, u);
    (play.wide, play.on) = (u * 3.0, true);
    part.push(play);
    let mut on = Control::chip(FORWARD, None, Some(&on_words), "", u);
    on.spoken = on_spoken.into();
    part.push(on);
    if let Some(steps) = steps {
        let mut next = Control::chip(NEXT, Some(SKIP_ON), None, "Next", u);
        next.off = !steps.next;
        part.push(next);
    }
    part
}

/// The time gone and the whole length.
fn elapsed(playing: &Playing<'_>) -> String {
    match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position.min(duration)), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    }
}

/// Whether the bar has a loudness of its own: a television's is the set's own, and a phone's is the system's.
fn slides(viewport: &Viewport) -> bool {
    !viewport.tv && viewport.size.0.min(viewport.size.1) >= 600.0
}

/// What goes first when the row is too narrow, on a tablet held upright or a small window. All of it is under "…" too.
const SPARED: [&str; 8] = [
    playing::FRAME_ON,
    playing::FRAME_BACK,
    playing::SAID,
    playing::OPEN_SCENES,
    REMOTE_OPEN,
    UP_NEXT,
    playing::OPEN_QUALITY,
    playing::OPEN_SPEED,
];

/// The pickers there is room for beside the time, the mute and the transport.
fn fitted(viewport: &Viewport, playing: &Playing<'_>, u: f32, left: f32, right: f32) -> Vec<Control<'static>> {
    let gap = u * 0.25;
    let time = elapsed(playing).chars().count() as f32 * u * 0.5;
    let slider = if slides(viewport) { u * 6.9 } else { 0.0 };
    let before = time + u * 3.0 + slider + u * 0.75;
    let room = right - left - before - row_width(&transport(playing, u), gap) - u * 0.5;
    let mut ends = ends(playing, u, right - left);
    for spared in SPARED {
        if row_width(&ends, gap) <= room {
            break;
        }
        ends.retain(|control| control.key != spared);
    }
    ends
}

/// Where the unit and the two ends of the row are.
fn across(viewport: &Viewport, u: f32) -> (f32, f32) {
    let edge = if viewport.tv { u * 2.0 } else { u };
    let viewport = &stage(viewport);
    (viewport.insets.left + edge, viewport.size.0 - viewport.insets.right - edge)
}

/// The middle of the row under the timeline.
fn row_middle(viewport: &Viewport, u: f32) -> f32 {
    viewport.size.1 - viewport.insets.bottom - u * 0.75 - u * 1.5
}

/// Where the Quality chip stands, for what opens over it.
pub(super) fn quality_chip(viewport: &Viewport, playing: &Playing<'_>) -> Option<Rect> {
    // A television's bar has none: its sizes are a page of the settings.
    if viewport.tv {
        return None;
    }
    let u = unit(viewport, base(viewport))?;
    let (left, right) = across(viewport, u);
    let gap = u * 0.25;
    let ends = fitted(viewport, playing, u, left, right);
    let mut x = right - row_width(&ends, gap);
    for control in ends {
        if control.key == playing::OPEN_QUALITY {
            let tall = u * 2.35;
            return Some(Rect::new(x, row_middle(viewport, u) - tall / 2.0, control.wide, tall));
        }
        x += control.wide + gap;
    }
    None
}

pub(super) fn draw(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, playing: &Playing<'_>) {
    let Some(u) = unit(viewport, size) else { return };
    if viewport.tv {
        return across_the_room(scene, viewport, theme, u, playing);
    }
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let view = &playing.view;
    let (left, right) = across(viewport, u);
    let gap = u * 0.25;
    let first = scene.nodes.len();

    let shade = Rect::new(0.0, height - inset.bottom - u * 11.0, width, inset.bottom + u * 11.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(210)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let top_shade = Rect::new(0.0, 0.0, width, inset.top + u * 7.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(180), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", top_shade, None, paint);

    // The top line: back, the title, and what takes the picture somewhere else.
    let middle = inset.top + u * 0.75 + u * 1.25;
    let mut back = Control::icon("player/back", BACK, "Back", u);
    back.order = 1;
    let back_end = left + back.wide;
    let mut top = Vec::new();
    if let Some(members) = view.party {
        let words = if members == 0 { "Party".to_owned() } else { format!("Party · {members}") };
        let spoken = match members {
            0 => "Watch party",
            _ => "Watch party, with people in it",
        };
        let mut party = Control::chip(video::PARTY_OPEN, Some(PARTY_ICON), Some(&words), spoken, u);
        party.on = members > 0;
        top.push(party);
    }
    if view.elsewhere {
        top.push(Control::chip(video::PLAY_ON, Some(DEVICES), Some("Play on…"), "Play on another device", u));
    }
    top.push(Control::chip(MINI, Some(MINI_ICON), Some("Mini"), "Mini: keep playing in the corner", u));
    // The queue has one after this: the last on the top line, and a key of its own beside the transport's Next.
    if !playing.music && playing.steps.is_some_and(|steps| steps.next) {
        let words = if view.next_episode { "Next episode" } else { "Next" };
        top.push(Control::chip(NEXT_EPISODE, Some(SKIP_ON), Some(words), words, u));
    }
    let top_start = right - row_width(&top, u * 0.5);
    back.draw(scene, theme, u, left, middle, "player/top");
    // Back returns through the frame, not through a key of the app's.
    if let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of("player/back")) {
        node.action = Some(Action::Back);
    }
    let mut x = top_start;
    for (at, mut control) in top.into_iter().enumerate() {
        control.order = 2 + at as u32;
        let wide = control.wide;
        let key = control.key;
        control.draw(scene, theme, u, x, middle, "player/top");
        if key == NEXT_EPISODE
            && let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of(NEXT_EPISODE))
        {
            node.action = Some(Action::App(NEXT));
        }
        x += wide + u * 0.5;
    }
    let area = Rect::new(back_end + u * 0.5, middle - u * 1.3, (top_start - back_end - u).max(0.0), u * 2.6);
    title(scene, u, area, playing);

    // The row: the time and mute, the transport in the middle, the pickers at the far end.
    let row = row_middle(viewport, u);

    let middle_part = transport(playing, u);
    let ends = fitted(viewport, playing, u, left, right);

    // The time gone and the whole length, then mute.
    let elapsed = elapsed(playing);
    let time_w = elapsed.chars().count() as f32 * u * 0.5;
    let paint = Paint::Text { text: elapsed.clone(), style: TextStyle::new(u * 0.875, WHITE) };
    scene.push("time", Rect::new(left, row - u * 0.57, time_w, u * 1.15), None, paint).access =
        Some(Access::new(Role::Text, elapsed));
    let (mark, spoken) =
        if view.hushed { (MUTED, "Turn the sound on") } else { (SOUND, "Turn the sound off") };
    let mut hush = Control::icon(playing::HUSH, mark, spoken, u);
    hush.order = 4;
    let hush_x = left + time_w + u * 0.5;
    let mut left_end = hush_x + hush.wide;
    hush.draw(scene, theme, u, hush_x, row, "player/row");
    if slides(viewport) {
        let track = Rect::new(left_end + u * 0.5, row - u * 0.1, u * 6.0, u * 0.2);
        volume(scene, theme, u, track, view);
        left_end = track.right() + u * 0.4;
    }

    let middle_w = row_width(&middle_part, gap);
    let ends_start = right - row_width(&ends, gap);
    // In the middle of the window, unless one side needs the room.
    let start = ((width - middle_w) / 2.0).min(ends_start - u * 0.75 - middle_w).max(left_end + u * 0.75);
    let mut order = 5;
    let mut x = start;
    for mut control in middle_part {
        control.order = order;
        order += 1;
        let wide = control.wide;
        control.draw(scene, theme, u, x, row, "player/row");
        x += wide + gap;
    }
    let mut x = ends_start.max(x + u * 0.5);
    for mut control in ends {
        control.order = order;
        order += 1;
        let wide = control.wide;
        let key = control.key;
        control.draw(scene, theme, u, x, row, "player/row");
        // The sound's page is a picker without tabs, so "…" opens the sheet on a tab that has them.
        if key == SETTINGS
            && let Some(node) = scene.nodes.iter_mut().find(|node| node.id == NodeId::of(SETTINGS))
        {
            node.action = Some(Action::App(playing::OPEN_SPEED));
        }
        x += wide + gap;
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    if !view.no_bar {
        timeline(scene, theme, u, Rect::new(left, row - u * 2.5, right - left, u * 0.25), playing);
    }
    // As the web does: the whole bar, its timeline too, runs the other way.
    if view.rtl {
        let back = NodeId::of("player/back/icon");
        for node in &mut scene.nodes[first..] {
            if node.id == back
                && let Paint::Icon { name, .. } = &mut node.paint
            {
                *name = format!("outline:{BACK_RTL}");
            }
            node.rect.x = width - node.rect.x - node.rect.w;
            if let Paint::Text { style, .. } = &mut node.paint
                && style.align != Align::Center
            {
                style.align = Align::Right;
            }
        }
    }
}

/// The most controls in a television's row.
const TV_MOST: usize = 9;

/// A television's bar: the title, the timeline, and one row of large targets with words. The rest is behind "…", and
/// the remote has its own way back.
fn across_the_room(scene: &mut Scene, viewport: &Viewport, theme: &Theme, u: f32, playing: &Playing<'_>) {
    let (width, height) = viewport.size;
    let view = &playing.view;
    let inset = screens_safe(viewport).insets;
    let (left, right) = (inset.left, width - inset.right);
    let film = !playing.music;
    // At least 64 of a screen 1080 high, and words of 24.
    let tall = (u * 2.6).max(64.0 * height / 1296.0);
    let letters = u.max(24.0 * height / 1296.0);
    let gap = letters * 0.6;
    let row = height - inset.bottom - tall / 2.0;

    let shade = Rect::new(0.0, height * 0.6, width, height * 0.4);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(225)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let paint = Paint::Box { fill: Fill::Vertical(black(180), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", Rect::new(0.0, 0.0, width, inset.top + tall * 2.0), None, paint);
    title(scene, letters * 1.3, Rect::new(left, inset.top, right - left, letters * 3.4), playing);

    let steps = playing.steps;
    let (back, on) = (format!("−{}", playing.back), format!("+{}", playing.forward));
    let (back_spoken, on_spoken) = (format!("Back {} seconds", playing.back), format!("Forward {} seconds", playing.forward));
    let (play, play_spoken) = if playing.paused { ("Play", "Play") } else { ("Pause", "Pause") };
    let mut keys: Vec<(&'static str, String, String, bool)> = Vec::new();
    let mut key = |key, words: &str, spoken: &str, works| keys.push((key, words.to_owned(), spoken.to_owned(), works));
    if steps.is_some() {
        key(PREVIOUS, "Previous", "Previous", true);
    }
    key(REWIND, &back, &back_spoken, true);
    key(PLAY_PAUSE, play, play_spoken, true);
    key(FORWARD, &on, &on_spoken, true);
    if let Some(steps) = steps {
        key(NEXT, "Next", "Next", steps.next);
    }
    if film && view.audio {
        key(playing::OPEN_AUDIO, "Audio", "Choose the sound track", true);
    }
    if film && view.subtitles {
        key(playing::OPEN_SUBTITLES, "Subtitles", "Choose subtitles", true);
    }
    if steps.is_some() && !view.no_queue {
        key(UP_NEXT, "Up next", "Up next", true);
    }
    // Music has its settings; a film its Options, which lead to them.
    key(if film { player_sheet::OPTIONS } else { SETTINGS }, "…", "More: speed, quality, chapters and more", true);
    keys.truncate(TV_MOST);

    // Previous, play and next are drawn, as on the web; play is a circle a little larger than the rest.
    let round = tall * 1.2;
    let picture = |key: &str| match key {
        PREVIOUS => Some(PREV),
        NEXT => Some(SKIP_ON),
        PLAY_PAUSE => Some(if playing.paused { PLAY } else { PAUSE }),
        _ => None,
    };
    let wide_of = |key: &str, words: &str| match key {
        PLAY_PAUSE => round,
        PREVIOUS | NEXT => tall * 1.2,
        _ => (words.chars().count() as f32 * letters * 0.6 + letters * 1.6).max(tall * 1.5),
    };
    let all: f32 = keys.iter().map(|one| wide_of(one.0, &one.1)).sum::<f32>() + gap * keys.len().saturating_sub(1) as f32;
    let mut x = (width - all) / 2.0;
    for (order, (key, words, spoken, works)) in keys.into_iter().enumerate() {
        let wide = wide_of(key, &words);
        let high = if key == PLAY_PAUSE { round } else { tall };
        let rect = Rect::new(x, row - high / 2.0, wide, high);
        x += wide + gap;
        let main = key == PLAY_PAUSE;
        let fade = |colour: Rgba| if works { colour } else { colour.with_opacity(0.5) };
        let fill = if main { theme.accent } else { black(150) };
        let ink = fade(if main { theme.on_accent } else { WHITE });
        let border = (!main).then_some((1.0, WHITE.with_opacity(0.24)));
        let radius = if main { high / 2.0 } else { letters * 0.5 };
        let node = scene.push(key, rect, None, Paint::Box { fill: Fill::Solid(fill), radius, border });
        node.focus = Some(Focus { order: order as u32 + 1, group: Some("player/row".to_owned()) });
        node.action = works.then_some(Action::App(key));
        node.access = Some(Access::new(Role::Button, spoken).disabled(!works));
        if let Some(path) = picture(key) {
            let side = letters * if main { 1.9 } else { 1.4 };
            let at = Rect::new(rect.x + (wide - side) / 2.0, row - side / 2.0, side, side);
            scene.push(&format!("{key}/icon"), at, None, Paint::Icon { name: format!("outline:{path}"), color: ink });
        } else {
            let inside = Rect::new(rect.x, row - letters * 0.65, wide, letters * 1.3);
            let style = TextStyle::new(letters, ink).bold().centered();
            scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words, style });
        }
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    let time = match playing.duration {
        Some(duration) if duration > 0.0 => format!("{} / {}", clock(playing.position.min(duration)), clock(duration)),
        _ => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let track_y = row - tall / 2.0 - letters * 1.4;
    let paint = Paint::Text { text: time.clone(), style: TextStyle::new(letters, WHITE) };
    scene.push("time", Rect::new(left, track_y - letters * 2.0, right - left, letters * 1.3), None, paint).access =
        Some(Access::new(Role::Text, time));
    if !view.no_bar {
        timeline(scene, theme, letters, Rect::new(left, track_y, right - left, letters * 0.35), playing);
    }
}

/// A thin track with a round knob. It is one stop, which left and right step.
fn volume(scene: &mut Scene, theme: &Theme, u: f32, track: Rect, view: &View<'_>) {
    let level = if view.hushed { 0.0 } else { view.volume.clamp(0.0, 1.0) };
    let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 2.0, border: None };
    scene.push("volume/track", track, None, line(WHITE.with_opacity(0.35)));
    if level > 0.0 {
        scene.push("volume/done", Rect { w: track.w * level, ..track }, None, line(theme.accent));
    }
    let knob = u * 0.75;
    let at = Rect::new(track.x + track.w * level - knob / 2.0, track.y + (track.h - knob) / 2.0, knob, knob);
    scene.push("volume/knob", at, None, Paint::Box { fill: Fill::Solid(WHITE), radius: knob / 2.0, border: None });
    let tall = u * 2.35;
    let hit = Rect::new(track.x - knob / 2.0, track.y + (track.h - tall) / 2.0, track.w + knob, tall);
    let percent = (level * 100.0).round();
    let node = scene.push(playing::VOLUME, hit, None, Paint::None);
    node.focus = Some(Focus { order: 4, group: None });
    node.action = Some(Action::App(playing::VOLUME));
    let range = Range::new(0.0, 100.0, f64::from(percent));
    node.access = Some(Access::new(Role::Slider, "Volume").value(format!("{percent}%")).range(range));
    // Each place takes the half step on both sides of its level.
    let part = track.w / 10.0;
    for (step, name) in playing::VOLUME_STEPS.iter().enumerate() {
        let x = track.x + part * (step as f32 - 0.5);
        let node = scene.push(name, Rect::new(x, hit.y, part, hit.h), None, Paint::None);
        node.action = Some(Action::App(name));
        node.access = Some(Access::hidden());
    }
}

/// The timeline over the full width: loaded, played, the marked stretches, and a small gap where each chapter starts.
fn timeline(scene: &mut Scene, theme: &Theme, u: f32, track: Rect, playing: &Playing<'_>) {
    let view = &playing.view;
    let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.24)), radius: 3.0, border: None };
        scene.push("track", track, None, paint);
        return;
    };
    let done = (playing.position / duration).clamp(0.0, 1.0) as f32;
    let mut said = format!("{} of {}", clock(playing.position), clock(duration));
    if let Some(name) = view.scene {
        said = format!("{said}, {name}");
    }
    if let Some(to) = view.buffered {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.45)), radius: 3.0, border: None };
        scene.push("loaded", Rect { w: track.w * to.clamp(0.0, 1.0), ..track }, None, paint);
    }
    let range = Range::new(0.0, duration, playing.position.clamp(0.0, duration));
    seek_bar(scene, theme, track, done, (said, range), u * 0.8);
    for (at, (from, to)) in view.spans.iter().enumerate() {
        let (x, w) = (track.x + track.w * from.clamp(0.0, 1.0), track.w * (to - from).clamp(0.0, 1.0));
        if w > 1.0 {
            let paint = Paint::Box { fill: Fill::Solid(theme.accent.with_opacity(0.55)), radius: 3.0, border: None };
            scene.push(&format!("mark/{at}"), Rect::new(x, track.y, w, track.h), None, paint);
        }
    }
    for (at, tick) in view.ticks.iter().enumerate() {
        let tick = tick.clamp(0.0, 1.0);
        // The knob stands over a gap, not under it.
        if (tick - done).abs() * track.w > u * 0.45 {
            let x = track.x + track.w * tick;
            let paint = Paint::Box { fill: Fill::Solid(black(255)), radius: 0.0, border: None };
            scene.push(&format!("tick/{at}"), Rect::new(x - 1.5, track.y - 1.0, 3.0, track.h + 2.0), None, paint);
        }
    }
    if let Some(aim) = view.aim {
        card(scene, u, track, aim, duration);
    }
}

/// Over the pointer: the chapter's picture, the time there, and the chapter's name.
fn card(scene: &mut Scene, u: f32, track: Rect, aim: Aim<'_>, duration: f64) {
    let at = aim.at.clamp(0.0, 1.0);
    let pad = u * 0.4;
    let wide = if aim.picture.is_some() || aim.chapter.is_some() { u * 11.0 } else { u * 5.5 };
    let pictured = if aim.picture.is_some() { (wide - pad * 2.0) * 9.0 / 16.0 } else { 0.0 };
    let (time_h, name_h) = (u * 1.15, if aim.chapter.is_some() { u * 1.05 } else { 0.0 });
    let tall = pictured + time_h + name_h + pad * 2.0;
    let x = (track.x + track.w * at - wide / 2.0).min(track.right() - wide).max(track.x);
    let rect = Rect::new(x, track.y - u * 0.9 - tall, wide, tall);
    let border = Some((1.0, WHITE.with_opacity(0.24)));
    let paint = Paint::Box { fill: Fill::Solid(black(220)), radius: u * 0.5, border };
    scene.push("aim", rect, None, paint).access = Some(Access::hidden());
    let inner = wide - pad * 2.0;
    if let Some(url) = aim.picture {
        let paint =
            Paint::Image { url: url.to_owned(), fill: true, radius: u * 0.25, placeholder: WHITE.with_opacity(0.12) };
        scene.push("aim/picture", Rect::new(rect.x + pad, rect.y + pad, inner, pictured), None, paint);
    }
    let mut y = rect.y + pad + pictured;
    let style = TextStyle::new(u * 0.875, WHITE).bold().centered();
    let paint = Paint::Text { text: clock(duration * f64::from(at)), style };
    scene.push("aim/time", Rect::new(rect.x + pad, y, inner, time_h), None, paint);
    y += time_h;
    if let Some(name) = aim.chapter {
        let style = TextStyle::new(u * 0.75, WHITE.with_opacity(0.78)).centered();
        let paint = Paint::Text { text: name.to_owned(), style };
        scene.push("aim/chapter", Rect::new(rect.x + pad, y, inner, name_h), None, paint);
    }
}

/// The title and what it is from, at the left beside Back.
fn title(scene: &mut Scene, u: f32, area: Rect, playing: &Playing<'_>) {
    // The year (or what else it is from) and how it plays, in one line.
    let method = playing.view.method.filter(|_| !playing.music);
    let under: Vec<&str> = playing.subtitle.into_iter().chain(method).collect();
    let spoken = [&[playing.title], under.as_slice()].concat().join(", ");
    let (title_h, sub_h) = (u * 1.4, u * 1.05);
    let top = area.y + (area.h - title_h - if under.is_empty() { 0.0 } else { sub_h }).max(0.0) / 2.0;
    let style = TextStyle::new(u, WHITE).bold();
    let paint = Paint::Text { text: playing.title.to_owned(), style };
    scene.push("title", Rect::new(area.x, top, area.w, title_h), None, paint).access =
        Some(Access::new(Role::Heading, spoken));
    if !under.is_empty() {
        let style = TextStyle::new(u * 0.75, WHITE.with_opacity(0.78));
        let rect = Rect::new(area.x, top + title_h, area.w, sub_h);
        scene.push("title/sub", rect, None, Paint::Text { text: under.join(" · "), style });
    }
}
