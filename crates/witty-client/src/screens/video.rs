//! What the video controls draw over the picture besides the buttons along the foot: the skip button and its undo, what
//! the content filters just did, the marks on the seek bar, the on-screen remote, and the small player in the corner of
//! a page. All of it is in the same style as the rest of the controls (pills over the picture), and every button of it
//! can be reached by key, remote and screen reader.

use super::*;
use crate::engine::DiscKey;

/// Skips what the title marks (an intro, the credits) while it plays.
pub const SKIP: &str = "video/skip";
/// Goes back to where the film was before it skipped.
pub const SKIP_UNDO: &str = "video/undo";
/// Keeps a film playing in the corner of the page it was opened from.
pub const MINI: &str = "video/mini";
/// Brings the on-screen remote up.
pub const REMOTE_OPEN: &str = "video/remote-open";
/// The on-screen remote's keys, named by a prefix and their place in [`REMOTE_KEYS`], and its way to put itself away.
pub const REMOTE: &str = "video/remote/";
pub const REMOTE_CLOSE: &str = "video/remote/close";

/// What the remote has, in the order it is reached: the words on the key, and what a screen reader says.
pub const REMOTE_KEYS: [(DiscKey, &str, &str); 9] = [
    (DiscKey::Up, "Up", "Disc menu: up"),
    (DiscKey::Left, "Left", "Disc menu: left"),
    (DiscKey::Ok, "OK", "Disc menu: choose"),
    (DiscKey::Right, "Right", "Disc menu: right"),
    (DiscKey::Down, "Down", "Disc menu: down"),
    (DiscKey::Menu, "Menu", "Disc menu"),
    (DiscKey::TopMenu, "Top", "Disc top menu"),
    (DiscKey::Return, "Return", "Disc menu: return"),
    (DiscKey::Angle, "Angle", "Disc: next camera angle"),
];

fn remote_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, REMOTE, REMOTE_KEYS.len())
}

/// The key of the remote a name is, if it is one.
pub fn remote_key(name: &str) -> Option<DiscKey> {
    REMOTE_KEYS.get(numbered_by(name, REMOTE)?).map(|(key, ..)| *key)
}

/// The player's buttons for the watch party's screen and the list of other devices.
pub const PARTY_OPEN: &str = "player/party";
pub const PLAY_ON: &str = "player/play-on";

/// The moment under the pointer, or under the finger that drags, on the timeline.
#[derive(Clone, Copy)]
pub struct Aim<'a> {
    /// As a part of the whole length.
    pub at: f32,
    pub chapter: Option<&'a str>,
    /// The chapter's own picture, where the server has one.
    pub picture: Option<&'a str>,
}

/// What is over the picture besides the controls.
#[derive(Default)]
pub struct View<'a> {
    /// The queue's next entry is an episode of the show that plays.
    pub next_episode: bool,
    /// The file's own data rate, when the server knows it.
    pub source_kbps: Option<u32>,
    /// The title's own sizes, as (lines, kbit/s).
    pub ladder: Vec<(u32, u32)>,
    /// The words of the skip button, while there is a stretch to skip.
    pub prompt: Option<&'a str>,
    /// What was just skipped, with the way to undo it.
    pub undo: Option<&'a str>,
    /// What the content filters just did.
    pub note: Option<&'a str>,
    /// Where each scene after the first begins, as a part of the bar.
    pub ticks: Vec<f32>,
    /// The stretches the title marks, as parts of the bar.
    pub spans: Vec<(f32, f32)>,
    /// The scene the film is in, for what a screen reader says of the seek bar.
    pub scene: Option<&'a str>,
    /// The on-screen remote is up.
    pub remote: bool,
    /// There is a remote to bring up: for a disc's menu, or for a film.
    pub can_remote: bool,
    /// Watch parties are there: how many are in the one this device sits in, or none.
    pub party: Option<usize>,
    /// What plays can go on on another device.
    pub elsewhere: bool,
    /// It stands with the controls rather than at the top.
    pub elsewhere_low: bool,
    /// The film's own remote, while it is up.
    pub pad: Option<crate::video::viewing::Pad>,
    /// It stopped by itself.
    pub stopped: Option<super::playing::Stopped<'a>>,
    /// It is over, and this is what could be next.
    pub over: Option<&'a crate::video::Over>,
    /// "Are you still watching?" is asked.
    pub asking: bool,
    /// "What did they say?" is offered.
    pub said: bool,
    /// It waits for data.
    pub waiting: Option<std::time::Duration>,
    /// The server says it is still converting what is waited for.
    pub preparing: bool,
    /// How much of it is loaded, as a part of the bar.
    pub buffered: Option<f32>,
    pub hushed: bool,
    pub full: bool,
    /// The window can have the whole screen, or give it back.
    pub can_full: bool,
    /// The device turns, the title has scenes, and the server sends it (so its quality can be asked for).
    pub turns: bool,
    /// Picture in picture can be asked for by a button.
    pub pip: bool,
    /// It can be handed to the system's player, for AirPlay.
    pub airplay: bool,
    pub scenes: bool,
    pub served: bool,
    /// The title isn't one of a queue, though something follows it.
    pub no_queue: bool,
    /// How it plays, in a word or two. `None`: not said.
    pub method: Option<&'static str>,
    /// The size asked for, in a word, and the speed.
    pub quality: &'static str,
    pub speed: f64,
    /// There are sound tracks, and subtitles, to choose from.
    pub audio: bool,
    pub subtitles: bool,
    /// How loud, from 0 to 1.
    pub volume: f32,
    /// The seek bar was turned off.
    pub no_bar: bool,
    pub aim: Option<Aim<'a>>,
    /// The language reads from right to left.
    pub rtl: bool,
}

/// The skip button, its undo, the note about what the filters did, and the remote. `controls` says whether the buttons
/// along the foot are drawn, which these keep clear of.
pub(super) fn over(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, view: &View<'_>, controls: bool) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let tall = size * 2.8;
    let right = width - inset.right - size * 2.0;

    if let Some(words) = view.note {
        let wide = (size * 28.0).min(width - inset.left - inset.right - size * 4.0);
        let rect = Rect::new((width - wide) / 2.0, inset.top + size * if viewport.tv { 4.6 } else { 6.5 }, wide, size * 2.8);
        let paint = Paint::Box { fill: Fill::Solid(black(200)), radius: size, border: Some((1.0, theme.border)) };
        scene.push("video/note", rect, None, paint).access = Some(Access::new(Role::Status, words));
        let style = TextStyle::new(size * 0.9, WHITE).centered();
        let inside = Rect::new(rect.x + size, rect.y + (rect.h - size * 1.2) / 2.0, rect.w - size * 2.0, size * 1.2);
        scene.push("video/note/words", inside, None, Paint::Text { text: words.to_owned(), style });
    }

    // Clear of the buttons along the foot when they are there.
    let floor = height - inset.bottom - match controls {
        // A television's bar is lower, and its subtitles stand between the two.
        true if viewport.tv => size * 11.0,
        true => size * 16.0,
        false => size * 5.0,
    };
    let mut y = floor - tall;
    let focus = |order: u32| Some(Focus { order, group: Some("player/prompt".into()) });
    if let Some(words) = view.prompt {
        let wide = (words.chars().count() as f32 * size * 0.62 + size * 3.0).clamp(size * 10.0, size * 24.0);
        let button = Pill {
            off: false,
            key: SKIP,
            words,
            spoken: words,
            rect: Rect::new(right - wide, y, wide, tall),
            action: Action::App(SKIP),
            fill: theme.accent,
            color: theme.on_accent,
            focus: focus(11),
        };
        pill(scene, size, button);
        // Said when it comes up, as it goes away again by itself.
        scene.push("player/prompt/said", Rect::default(), None, Paint::None).access =
            Some(Access::new(Role::Status, format!("{words} is offered")));
        if !controls {
            scene.default_focus = Some(NodeId::of(SKIP));
        }
        y -= tall + size * 0.6;
    }
    if let Some(words) = view.undo {
        let spoken = format!("{words}. Undo");
        let shown = format!("{words} · Undo");
        let wide = (shown.chars().count() as f32 * size * 0.62 + size * 3.0).clamp(size * 10.0, size * 28.0);
        let button = Pill {
            off: false,
            key: SKIP_UNDO,
            words: &shown,
            spoken: &spoken,
            rect: Rect::new(right - wide, y, wide, tall),
            action: Action::App(SKIP_UNDO),
            fill: black(170),
            color: WHITE,
            focus: focus(12),
        };
        pill(scene, size, button);
    }
    if view.remote {
        remote(scene, viewport, theme, size);
    }
}

/// A pad of the keys of a disc's menu, at the right of the picture.
fn remote(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    // Five rows of keys and the card's own margins; smaller on a window too short for them.
    let room = height - inset.top - inset.bottom - size * 7.5;
    let unit = size.min(room / 18.4);
    let key_h = unit * 2.8;
    let gap = unit * 0.6;
    let card_w = unit * 3.4 * 3.0 + gap * 2.0 + unit * 2.0;
    let card_h = (key_h + gap) * 5.0 + unit * 1.2;
    let card = Rect::new(width - inset.right - size * 2.0 - card_w, inset.top + size * 6.5, card_w, card_h);
    let paint = Paint::Box { fill: Fill::Solid(black(210)), radius: unit, border: Some((1.0, theme.border)) };
    let node = scene.push("video/remote", card, None, paint);
    node.access = Some(Access::new(Role::Group, "Disc menu remote"));
    let cell_w = unit * 3.4;
    let left = card.x + unit;
    let top = card.y + unit * 0.6;
    let at = |column: usize, row: usize| {
        Rect::new(left + column as f32 * (cell_w + gap), top + row as f32 * (key_h + gap), cell_w, key_h)
    };
    // The cross, then the menus and the angle: the order they are reached in is the order of REMOTE_KEYS.
    let places = [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (0, 3), (1, 3), (2, 3), (0, 4)];
    let names = remote_names();
    for (at_key, ((_, words, spoken), (column, row))) in REMOTE_KEYS.iter().zip(places).enumerate() {
        let main = at_key == 2;
        let button = Pill {
            off: false,
            key: names[at_key],
            words,
            spoken,
            rect: at(column, row),
            action: Action::App(names[at_key]),
            fill: if main { theme.accent } else { black(150) },
            color: if main { theme.on_accent } else { WHITE },
            focus: Some(Focus { order: 20 + at_key as u32, group: Some("player/remote".into()) }),
        };
        pill(scene, unit, button);
    }
    let close = Pill {
        off: false,
        key: REMOTE_CLOSE,
        words: "Close",
        spoken: "Put the remote away",
        rect: at(2, 4),
        action: Action::App(REMOTE_CLOSE),
        fill: black(150),
        color: WHITE,
        focus: Some(Focus { order: 30, group: Some("player/remote".into()) }),
    };
    pill(scene, unit, close);
}

/// The marks on the seek bar: a faint stretch for each part the title marks, and a tick where each scene begins.
pub(crate) fn marks(scene: &mut Scene, theme: &Theme, track: Rect, view: &View<'_>) {
    for (at, (from, to)) in view.spans.iter().enumerate() {
        let (x, w) = (track.x + track.w * from.clamp(0.0, 1.0), track.w * (to - from).clamp(0.0, 1.0));
        if w > 1.0 {
            let paint = Paint::Box { fill: Fill::Solid(theme.accent.with_opacity(0.55)), radius: 3.0, border: None };
            scene.push(&format!("mark/{at}"), Rect::new(x, track.y, w, track.h), None, paint);
        }
    }
    for (at, tick) in view.ticks.iter().enumerate() {
        let x = track.x + track.w * tick.clamp(0.0, 1.0);
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.9)), radius: 1.0, border: None };
        scene.push(&format!("tick/{at}"), Rect::new(x - 1.0, track.y - 3.0, 2.0, track.h + 6.0), None, paint);
    }
}

/// What the small player in the corner of a page says.
pub struct Mini<'a> {
    pub title: &'a str,
    /// The show and the episode, say.
    pub subtitle: Option<&'a str>,
    pub paused: bool,
}

/// The small player in the corner of a page: the picture, and Play or Pause, Open and Stop under it. Draws its card
/// `lift` above the window's edge (the frame's own bar of tabs is under it), and says where the picture goes and which
/// buttons it made, in the order they are reached.
pub fn mini(scene: &mut Scene, viewport: &Viewport, theme: &Theme, mini: &Mini<'_>, lift: f32) -> (Rect, Vec<NodeId>) {
    let size = base(viewport);
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let wide = (size * 22.0).min(width - inset.left - inset.right - size * 2.0);
    // On a phone, held either way, a large picture would cover the page it plays over: a small one, its names beside it.
    let compact = !viewport.tv && !crate::host::in_headset() && (width < size * 34.0 || height < size * 30.0);
    let tall = size * 2.6;
    let pad = size * 0.5;
    let picture_w = if compact { size * 7.0 } else { wide - pad * 2.0 };
    let picture_h = if compact { picture_w * 9.0 / 16.0 } else { wide * 9.0 / 16.0 };
    let named = size * if mini.subtitle.is_some() { 2.4 } else { 1.4 };
    let above = if compact { picture_h.max(named) + pad * 3.0 } else { picture_h + named + pad * 4.0 };
    let card_h = above + tall;
    let card =
        Rect::new(width - inset.right - size - wide, height - inset.bottom.max(lift) - card_h - size * 0.6, wide, card_h);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push("mini", card, None, paint);
    node.access = Some(Access::new(Role::Region, format!("Playing in the corner: {}", mini.title)));
    let picture = Rect::new(card.x + pad, card.y + pad, picture_w, picture_h);
    let node = scene.push("mini/video", picture, None, Paint::Video);
    node.action = Some(Action::App(BAR_OPEN));
    node.access = Some(Access::new(Role::Button, format!("{}. Open the player", mini.title)));
    let play = if mini.paused { "Play" } else { "Pause" };
    let buttons: [(&'static str, &str, &str, bool); 3] = [
        (BAR_PLAY_PAUSE, play, play, true),
        (BAR_OPEN, "Open", "Open the player", false),
        (BAR_STOP, "Stop", "Stop", false),
    ];
    let style = TextStyle::new(size * 0.95, theme.text).bold();
    let inner = wide - pad * 2.0;
    let line = if compact {
        let x = picture.right() + pad * 1.5;
        Rect::new(x, picture.y + (picture.h - named) / 2.0, card.right() - pad - x, size * 1.3)
    } else {
        Rect::new(picture.x, picture.bottom() + pad, inner, size * 1.3)
    };
    scene.push("mini/title", line, None, Paint::Text { text: mini.title.to_owned(), style });
    if let Some(subtitle) = mini.subtitle {
        let style = TextStyle::new(size * 0.8, theme.text_secondary);
        let line = Rect::new(line.x, line.y + size * 1.3, line.w, size * 1.1);
        scene.push("mini/subtitle", line, None, Paint::Text { text: subtitle.to_owned(), style });
    }
    let row = card.bottom() - pad - tall;
    let each = (inner - pad * 2.0) / 3.0;
    let mut ids = Vec::new();
    for (at, (key, words, spoken, main)) in buttons.into_iter().enumerate() {
        let (fill, color) = if main { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
        let button = Pill {
            off: false,
            key,
            words,
            spoken,
            rect: Rect::new(picture.x + at as f32 * (each + pad), row, each, tall),
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: 100_000 + at as u32, group: Some("bar".to_owned()) }),
        };
        pill(scene, size * 0.9, button);
        ids.push(NodeId::of(key));
    }
    (picture, ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport() -> Viewport {
        Viewport {
            size: (900.0, 506.0),
            scale: 1.0,
            insets: witty_scene::Insets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
            tv: false,
            comfort: witty_shell::Comfort::USUAL,
        }
    }

    fn theme() -> Theme {
        Theme::default()
    }

    #[test]
    fn every_key_of_the_remote_and_the_skip_and_undo_buttons_are_reachable_and_named() {
        let viewport = viewport();
        let mut scene = Scene::new("Player", viewport.size, &theme());
        let view = View { prompt: Some("Skip intro"), undo: Some("Skipped recap"), remote: true, ..View::default() };
        over(&mut scene, &viewport, &theme(), base(&viewport), &view, true);
        let named: Vec<String> = scene
            .nodes
            .iter()
            .filter(|node| node.focus.is_some())
            .map(|node| node.access.as_ref().map(|access| access.label.clone()).unwrap_or_default())
            .collect();
        for words in [
            "Skip intro",
            "Skipped recap. Undo",
            "Disc menu: up",
            "Disc menu: choose",
            "Disc: next camera angle",
            "Put the remote away",
        ] {
            assert!(named.iter().any(|name| name == words), "{words} in {named:?}");
        }
        assert_eq!(named.len(), 2 + REMOTE_KEYS.len() + 1);
        for node in scene.nodes.iter().filter(|node| node.focus.is_some()) {
            let (rect, _) = scene.on_screen(node);
            assert!(
                rect.x >= 0.0 && rect.right() <= viewport.size.0 && rect.y >= 0.0 && rect.bottom() <= viewport.size.1,
                "{rect:?}"
            );
            assert!(node.action.is_some());
        }
    }

    #[test]
    fn the_remote_keys_are_named_by_their_place() {
        assert_eq!(remote_key("video/remote/0"), Some(DiscKey::Up));
        assert_eq!(remote_key("video/remote/2"), Some(DiscKey::Ok));
        assert_eq!(remote_key("video/remote/9"), None);
        assert_eq!(remote_key("video/skip"), None);
    }

    #[test]
    fn marks_stand_on_the_bar_where_the_title_says() {
        let mut scene = Scene::new("Player", (900.0, 506.0), &theme());
        let view = View { ticks: vec![0.5], spans: vec![(0.1, 0.2)], ..View::default() };
        marks(&mut scene, &theme(), Rect::new(100.0, 400.0, 400.0, 6.0), &view);
        let tick = scene.node(NodeId::of("tick/0")).unwrap();
        assert!((tick.rect.x - 299.0).abs() < 0.01);
        let span = scene.node(NodeId::of("mark/0")).unwrap();
        assert!((span.rect.x - 140.0).abs() < 0.01 && (span.rect.w - 40.0).abs() < 0.01, "{:?}", span.rect);
    }

    #[test]
    fn the_small_player_has_a_picture_and_three_buttons_inside_the_window() {
        let viewport = viewport();
        let mut scene = Scene::new("Page", viewport.size, &theme());
        let (picture, ids) = mini(&mut scene, &viewport, &theme(), &Mini { title: "Made-up movie", subtitle: Some("Part 2"), paused: false }, 0.0);
        assert_eq!(ids.len(), 3);
        assert!(picture.w > 0.0 && picture.right() <= viewport.size.0 && picture.bottom() <= viewport.size.1);
        assert!(scene.nodes.iter().any(|node| node.paint == Paint::Video));
        assert!(scene.nodes.iter().any(|node| node.access.as_ref().is_some_and(|access| access.label == "Pause")));
    }
}
