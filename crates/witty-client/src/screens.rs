//! The app's own screens, as scenes. Server-driven pages aren't here: the server sends those.

use std::sync::OnceLock;

use witty_client_api::types::PersonalFor;
use witty_scene::{
    Access, Action, Align, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller,
    TextMeasure, TextSize, TextStyle, Theme,
};
use witty_shell::{Comfort, Viewport};

use crate::customise::{Customise, Density, Line, Size};

pub const CONNECT: &str = "connect";
pub const PLAY_PAUSE: &str = "play-pause";
pub const REWIND: &str = "rewind";
pub const FORWARD: &str = "forward";
/// Opens the sheet of audio, subtitles and speed, and closes it.
pub const SETTINGS: &str = "settings";
/// The first-time note that the visualizer may flash: show it, or not now.
pub const VISUALIZER_ACCEPT: &str = "visualizer/accept";
pub const VISUALIZER_DECLINE: &str = "visualizer/decline";
pub const CLOSE: &str = "settings/close";
/// The sheet itself: pressing it does nothing, so that only what's outside it closes it.
pub const SHEET: &str = "settings/sheet";
/// The seek bar's parts, and the sheet's rows, are named by a prefix and a number.
pub const SEEK: &str = "seek/";
pub const CHOOSE: &str = "choose/";
/// Where on the bar a press lands, as a count of hundredths.
pub const SEEK_PARTS: usize = 100;
/// The most rows a sheet's list has.
pub const MOST_ROWS: usize = 64;
/// Signs in with a code, with nothing to type but the address.
pub const PAIR: &str = "pair";
pub const CANCEL: &str = "cancel";
/// Signs in with the code that was typed.
pub const VERIFY: &str = "verify";
pub const CODE: &str = "code";
/// Asks for a page again.
pub const RETRY: &str = "retry";
const FIELDS: &str = "connect-fields";

/// One line of the sign-in form.
pub struct Field<'a> {
    pub key: &'static str,
    pub label: &'static str,
    pub value: &'a str,
    pub secret: bool,
}

struct Form<'a> {
    scene: Scene,
    text: &'a mut dyn TextMeasure,
    x: f32,
    width: f32,
    y: f32,
    order: u32,
    size: f32,
}

impl Form<'_> {
    fn line(&mut self, key: &str, words: &str, style: TextStyle, role: Role) {
        let height = self.text.measure(words, &style, self.width).height;
        let rect = Rect::new(self.x, self.y, self.width, height);
        let paint = Paint::Text { text: words.to_owned(), style };
        self.scene.push(key, rect, None, paint).access = Some(Access::new(role, words));
        self.y += height;
    }

    fn button(&mut self, key: &'static str, words: &str, (fill, ink): (Rgba, Rgba), works: bool) {
        let size = self.size;
        let rect = Rect::new(self.x, self.y, self.width, size * 2.8);
        let focus = self.focus();
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: None };
        let node = self.scene.push(key, rect, None, paint);
        node.focus = focus;
        node.action = works.then_some(Action::App(key));
        node.access = Some(Access::new(Role::Button, words));
        let style = TextStyle::new(size, ink).bold().centered();
        let inside = Rect::new(self.x, rect.y + size * 0.75, self.width, size * 1.3);
        self.scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.into(), style });
        self.y += rect.h + size * 0.8;
    }

    fn focus(&mut self) -> Option<Focus> {
        self.order += 1;
        Some(Focus { order: self.order, group: None })
    }
}

/// Sizes grow with the window, so a TV across the room is as easy to read as a phone in the hand.
fn base(viewport: &Viewport) -> f32 {
    (viewport.size.1 / 45.0).clamp(16.0, 30.0) * viewport.comfort.text_scale
}

/// Left edge and width of a column in the middle of what the system leaves free.
fn column(viewport: &Viewport, widest: f32) -> (f32, f32) {
    let free = viewport.size.0 - viewport.insets.left - viewport.insets.right;
    let width = (free - 48.0).min(widest);
    (viewport.insets.left + (free - width) / 2.0, width)
}

/// A column of labelled fields, a problem if there is one, and buttons under them. Each button is its name, its words,
/// whether it is the main one, and whether pressing it does anything.
struct Entry<'a> {
    scene: &'static str,
    title: &'a str,
    intro: Option<&'a str>,
    fields: &'a [Field<'a>],
    problem: Option<&'a str>,
    buttons: &'a [(&'static str, &'a str, bool, bool)],
}

fn entry(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, page: &Entry<'_>) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 26.0);
    let mut form = Form { scene: Scene::new(page.scene, viewport.size, theme), text, x, width, y: 0.0, order: 0, size };
    let height = size * (10.6 + page.fields.len() as f32 * 5.0 + if page.intro.is_some() { 4.0 } else { 0.0 });
    // High up, so an on-screen keyboard covers less of it.
    form.y = ((viewport.size.1 - height) * 0.15).max(viewport.insets.top + size);

    form.line("title", page.title, TextStyle::new(size * 1.7, theme.text).bold().lines(3), Role::Heading);
    form.y += size * 1.2;
    if let Some(intro) = page.intro {
        form.line("intro", intro, TextStyle::new(size, theme.text_secondary).lines(4), Role::Text);
        form.y += size * 1.2;
    }
    for field in page.fields {
        let label = TextStyle::new(size * 0.85, theme.text_secondary);
        let label_height = size * 1.2;
        let rect = Rect::new(x, form.y, width, label_height);
        form.scene.push(
            &format!("{}/label", field.key),
            rect,
            None,
            Paint::Text { text: field.label.into(), style: label },
        );
        form.y += label_height + 4.0;

        let shown = if field.secret { "•".repeat(field.value.chars().count()) } else { field.value.to_owned() };
        let rect = Rect::new(x, form.y, width, size * 2.6);
        let focus = form.focus();
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 10.0, border: Some((1.0, theme.border)) };
        let node = form.scene.push(field.key, rect, None, paint);
        node.focus = focus;
        node.action = Some(Action::App(field.key));
        // A secret field never says what it holds, only how much.
        let spoken = if field.secret { format!("{} characters", shown.chars().count()) } else { shown.clone() };
        node.access = Some(Access::new(Role::TextField, field.label).value(spoken));
        let inside = Rect::new(x + size * 0.8, form.y + size * 0.65, width - size * 1.6, size * 1.3);
        let paint = Paint::Text { text: shown, style: TextStyle::new(size, theme.text) };
        form.scene.push(&format!("{}/{FIELDS}", field.key), inside, None, paint);
        form.y += rect.h + size;
    }

    if let Some(problem) = page.problem {
        form.line("problem", problem, TextStyle::new(size * 0.95, theme.danger).lines(4), Role::Alert);
        form.y += size * 0.8;
    }
    for &(key, words, main, works) in page.buttons {
        let colours = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        form.button(key, words, colours, works);
    }
    form.scene.default_focus = page.fields.first().map(|field| NodeId::of(field.key));
    form.scene
}

pub fn connect(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    fields: &[Field<'_>],
    problem: Option<&str>,
    busy: bool,
) -> Scene {
    let words = if busy { "Connecting…" } else { "Sign in" };
    let buttons = [(CONNECT, words, true, !busy), (PAIR, "Use a code instead", false, !busy)];
    let page =
        Entry { scene: "Connect", title: "Connect to your server", intro: None, fields, problem, buttons: &buttons };
    entry(viewport, theme, text, &page)
}

/// The second step for an account that signs in with a code from an authenticator app.
pub fn code(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    value: &str,
    problem: Option<&str>,
    busy: bool,
) -> Scene {
    let fields = [Field { key: CODE, label: "Code", value, secret: false }];
    let words = if busy { "Checking…" } else { "Sign in" };
    let buttons = [(VERIFY, words, true, !busy), (CANCEL, "Cancel", false, !busy)];
    let page = Entry {
        scene: "Code",
        title: "Two-factor sign-in",
        intro: Some("Enter the six digits from your authenticator app, or a recovery code"),
        fields: &fields,
        problem,
        buttons: &buttons,
    };
    entry(viewport, theme, text, &page)
}

/// The code another device signs this one in with.
pub fn pair(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, code: &str) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 30.0);
    let mut form = Form { scene: Scene::new("Pair", viewport.size, theme), text, x, width, y: 0.0, order: 0, size };
    form.y = (viewport.size.1 * 0.2).max(viewport.insets.top + size);
    form.line("title", "Sign in with a code", TextStyle::new(size * 1.7, theme.text).bold().lines(3), Role::Heading);
    form.y += size;
    let words = "On a phone or computer that's signed in, choose to add a device and type this code:";
    form.line("how", words, TextStyle::new(size, theme.text_secondary).lines(5), Role::Text);
    form.y += size * 1.5;
    form.line("code", code, TextStyle::new(size * 3.2, theme.text).bold(), Role::Text);
    // One letter at a time, or a screen reader tries to say it as a word.
    let spoken = code.chars().map(String::from).collect::<Vec<_>>().join(" ");
    if let Some(node) = form.scene.nodes.last_mut() {
        node.access = Some(Access::new(Role::Text, spoken));
    }
    form.y += size * 1.5;
    form.line(
        "wait",
        "This screen goes on by itself.",
        TextStyle::new(size * 0.9, theme.text_secondary).lines(2),
        Role::Text,
    );
    form.y += size * 1.5;
    form.button(CANCEL, "Cancel", (theme.card, theme.text), true);
    form.scene.default_focus = Some(NodeId::of(CANCEL));
    form.scene
}

/// A few words in the middle of the screen, with a way back when there's somewhere to go, and a way to try again.
pub fn message(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    words: &str,
    back: bool,
    retry: bool,
) -> Scene {
    let size = base(viewport);
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    let (x, width) = column(viewport, size * 32.0);
    let style = TextStyle::new(size, theme.text).lines(6).centered();
    let height = text.measure(words, &style, width).height;
    let y = viewport.size.1 / 2.0 - height;
    let paint = Paint::Text { text: words.into(), style };
    scene.push("message", Rect::new(x, y, width, height), None, paint).access = Some(Access::new(Role::Alert, words));
    let buttons: Vec<(&str, &str, Action)> =
        [(retry, RETRY, "Retry", Action::App(RETRY)), (back, "back", "Back", Action::Back)]
            .into_iter()
            .filter_map(|(there, key, label, action)| there.then_some((key, label, action)))
            .collect();
    let (button, gap) = (size * 8.0, size);
    let all = buttons.len() as f32 * button + buttons.len().saturating_sub(1) as f32 * gap;
    for (at, (key, label, action)) in buttons.into_iter().enumerate() {
        let rect =
            Rect::new(x + width / 2.0 - all / 2.0 + at as f32 * (button + gap), y + height + size, button, size * 2.6);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: rect.h / 2.0, border: None };
        let node = scene.push(key, rect, None, paint);
        node.focus = Some(Focus { order: at as u32 + 1, group: None });
        node.action = Some(action);
        node.access = Some(Access::new(Role::Button, label));
        let style = TextStyle::new(size, theme.text).bold().centered();
        let inside = Rect::new(rect.x, rect.y + size * 0.65, rect.w, size * 1.3);
        scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: label.into(), style });
        if at == 0 {
            scene.default_focus = Some(NodeId::of(key));
        }
    }
    scene
}

/// Names for actions that come in numbers. An action's name has to live for as long as the program does, so each is
/// made once.
fn numbered(table: &'static OnceLock<Vec<&'static str>>, prefix: &str, count: usize) -> &'static [&'static str] {
    table.get_or_init(|| (0..count).map(|at| &*Box::leak(format!("{prefix}{at}").into_boxed_str())).collect())
}

fn seek_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, SEEK, SEEK_PARTS)
}

fn choose_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, CHOOSE, MOST_ROWS)
}

/// The number in an action's name, when it starts with the prefix.
pub fn numbered_by(name: &str, prefix: &str) -> Option<usize> {
    name.strip_prefix(prefix)?.parse().ok()
}

/// The three pages of the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Audio,
    Subtitles,
    Speed,
}

impl Tab {
    pub const ALL: [Self; 3] = [Self::Audio, Self::Subtitles, Self::Speed];

    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Subtitles => "Subtitles",
            Self::Speed => "Speed",
        }
    }

    /// What pressing its tab does.
    pub fn key(self) -> &'static str {
        match self {
            Self::Audio => "tab/audio",
            Self::Subtitles => "tab/subtitles",
            Self::Speed => "tab/speed",
        }
    }
}

/// One line of a list in the sheet.
pub struct Row {
    pub label: String,
    pub chosen: bool,
    /// Whether choosing it does anything.
    pub works: bool,
}

pub struct Sheet<'a> {
    pub tab: Tab,
    pub rows: &'a [Row],
    /// How far the list is scrolled. `None` for the first time, which shows what's chosen.
    pub scrolled: Option<f32>,
}

pub struct Playing<'a> {
    pub status: &'a str,
    pub paused: bool,
    pub position: f64,
    pub duration: Option<f64>,
    pub controls: bool,
    /// How far the buttons go, in seconds.
    pub back: f64,
    pub forward: f64,
    pub sheet: Option<Sheet<'a>>,
    /// The slot of the visualizer behind the controls, for music.
    pub visualizer: Option<&'a str>,
    /// The note about flashing is waiting to be read: the visualizer doesn't draw until it is.
    pub notice: bool,
}

pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// A speed in words: normal, or its number.
pub fn speed_words(speed: f64) -> String {
    if (speed - 1.0).abs() < 0.01 { "Normal".into() } else { format!("{speed}×") }
}

fn black(opacity: u8) -> Rgba {
    Rgba([0, 0, 0, opacity])
}

const WHITE: Rgba = Rgba([255; 4]);

/// The first time: the visualizer's effects are limited so they can't flash fast, but someone who is sensitive to
/// flashing should be asked before anything moves.
fn flash_notice(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32) {
    let (width, height) = viewport.size;
    let card_w = (size * 28.0).min(width - size * 2.0);
    let card_h = size * 12.0;
    let card = Rect::new((width - card_w) / 2.0, (height - card_h) / 2.0, card_w, card_h);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push("notice", card, None, paint);
    node.access = Some(Access::new(Role::Group, "A note about flashing"));
    let words = "The visualizer moves with the music, and some of its effects change brightness. They are held back so \
        they can't flash fast, but if flashing or fast movement bothers you, choose Not now.";
    let style = TextStyle::new(size * 0.95, theme.text);
    scene.push(
        "notice/words",
        Rect::new(card.x + size, card.y + size, card.w - size * 2.0, size * 6.0),
        None,
        Paint::Text { text: words.into(), style },
    );
    let each = (card.w - size * 3.0) / 2.0;
    let y = card.bottom() - size * 3.8;
    let focus = |order: u32| Some(Focus { order, group: Some("notice".into()) });
    pill(
        scene,
        size,
        Pill {
            key: VISUALIZER_ACCEPT,
            words: "Show it",
            spoken: "Show the visualizer",
            rect: Rect::new(card.x + size, y, each, size * 2.8),
            action: Action::App(VISUALIZER_ACCEPT),
            fill: theme.accent,
            color: theme.on_accent,
            focus: focus(1),
        },
    );
    pill(
        scene,
        size,
        Pill {
            key: VISUALIZER_DECLINE,
            words: "Not now",
            spoken: "Don't show the visualizer",
            rect: Rect::new(card.x + size * 2.0 + each, y, each, size * 2.8),
            action: Action::App(VISUALIZER_DECLINE),
            fill: theme.background,
            color: theme.text,
            focus: focus(2),
        },
    );
}

/// A pill with words in it, which is how every button over the picture looks.
struct Pill<'a> {
    key: &'a str,
    words: &'a str,
    spoken: &'a str,
    rect: Rect,
    action: Action,
    fill: Rgba,
    color: Rgba,
    focus: Option<Focus>,
}

fn pill(scene: &mut Scene, size: f32, pill: Pill<'_>) {
    let Pill { key, words, spoken, rect, action, fill, color, focus } = pill;
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: None };
    let node = scene.push(key, rect, None, paint);
    node.focus = focus;
    node.action = Some(action);
    node.access = Some(Access::new(Role::Button, spoken));
    let style = TextStyle::new(size, color).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.3) / 2.0, rect.w, size * 1.3);
    scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.into(), style });
}

/// The controls over a playing video. The video itself is under the whole window.
pub fn player(viewport: &Viewport, theme: &Theme, playing: &Playing<'_>) -> Scene {
    let (width, height) = viewport.size;
    let size = base(viewport);
    let mut scene = Scene::new("Player", viewport.size, theme);
    scene.background = Rgba::TRANSPARENT;
    scene.push("video", Rect::new(0.0, 0.0, width, height), None, Paint::Video);
    if let Some(slot) = playing.visualizer {
        scene.push("visualizer", Rect::new(0.0, 0.0, width, height), None, Paint::View { slot: slot.to_owned() });
    }

    if playing.notice {
        flash_notice(&mut scene, viewport, theme, size);
        return scene;
    }

    // Covers the picture, so a tap anywhere shows or hides the controls, or puts the sheet away.
    let everything = Rect::new(0.0, 0.0, width, height);
    if let Some(sheet) = &playing.sheet {
        let dim = Paint::Box { fill: Fill::Solid(black(150)), radius: 0.0, border: None };
        let node = scene.push("picture", everything, None, dim);
        node.action = Some(Action::App(CLOSE));
        node.access = Some(Access::new(Role::Button, "Close settings"));
        settings(&mut scene, viewport, theme, size, sheet);
        return scene;
    }
    let node = scene.push("picture", everything, None, Paint::None);
    node.action = Some(Action::App("controls"));
    if !playing.controls {
        return scene;
    }

    let left = size * 2.0 + viewport.insets.left;
    let right = width - size * 2.0 - viewport.insets.right;
    let shade = Rect::new(0.0, height - size * 12.0, width, size * 12.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(210)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);
    let top_shade = Rect::new(0.0, 0.0, width, size * 7.0);
    let paint = Paint::Box { fill: Fill::Vertical(black(170), black(0)), radius: 0.0, border: None };
    scene.push("shade/top", top_shade, None, paint);

    let focus = |order: u32, group: Option<&str>| Some(Focus { order, group: group.map(str::to_owned) });
    let glass = black(150);

    // Back to the page on the left, and the sheet on the right.
    let top = size * 2.0 + viewport.insets.top;
    let wide = size * 7.0;
    let back = Pill {
        key: "player/back",
        words: "Back",
        spoken: "Back",
        rect: Rect::new(left, top, size * 5.0, size * 2.8),
        action: Action::Back,
        fill: glass,
        color: WHITE,
        focus: focus(1, Some("player/top")),
    };
    pill(&mut scene, size, back);
    let settings = Pill {
        key: SETTINGS,
        words: "Settings",
        spoken: "Audio, subtitles and speed",
        rect: Rect::new(right - wide, top, wide, size * 2.8),
        action: Action::App(SETTINGS),
        fill: glass,
        color: WHITE,
        focus: focus(2, Some("player/top")),
    };
    pill(&mut scene, size, settings);

    // The row of buttons shrinks to fit a narrow window, and doesn't outgrow it.
    let gap = size * 0.8;
    let unit = size.min(((right - left) - gap * 2.0) / 16.0);
    let (play_w, step_w) = (unit * 6.0, unit * 5.0);
    let bottom = height - size * 2.0 - viewport.insets.bottom;
    let row = Rect::new(left, bottom - size * 2.8, play_w, size * 2.8);
    let back_by = Rect { x: row.right() + gap, w: step_w, ..row };
    let on_by = Rect { x: back_by.right() + gap, w: step_w, ..row };
    let play = if playing.paused { "Play" } else { "Pause" };
    let (back_words, back_spoken) = (format!("−{} s", playing.back), format!("Back {} seconds", playing.back));
    let (on_words, on_spoken) = (format!("+{} s", playing.forward), format!("Forward {} seconds", playing.forward));
    let buttons = [
        Pill {
            key: PLAY_PAUSE,
            words: play,
            spoken: play,
            rect: row,
            action: Action::App(PLAY_PAUSE),
            fill: theme.accent,
            color: theme.on_accent,
            focus: focus(4, Some("player/row")),
        },
        Pill {
            key: REWIND,
            words: &back_words,
            spoken: &back_spoken,
            rect: back_by,
            action: Action::App(REWIND),
            fill: glass,
            color: WHITE,
            focus: focus(5, Some("player/row")),
        },
        Pill {
            key: FORWARD,
            words: &on_words,
            spoken: &on_spoken,
            rect: on_by,
            action: Action::App(FORWARD),
            fill: glass,
            color: WHITE,
            focus: focus(6, Some("player/row")),
        },
    ];
    for button in buttons {
        pill(&mut scene, unit.min(size), button);
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    // The seek bar, with the time gone on its left and what's left on its right.
    let line = row.y - size * 3.6;
    let half = (right - left) / 2.0;
    let elapsed = match playing.duration {
        Some(_) => clock(playing.position),
        None => format!("{}   {}", clock(playing.position), playing.status).trim_end().to_owned(),
    };
    let paint = Paint::Text { text: elapsed.clone(), style: TextStyle::new(size, WHITE) };
    scene.push("time", Rect::new(left, line, half, size * 1.3), None, paint).access =
        Some(Access::new(Role::Text, elapsed));
    let track = Rect::new(left, row.y - size * 1.6, right - left, 6.0);
    if let Some(duration) = playing.duration.filter(|duration| *duration > 0.0) {
        let left_over = format!("−{}", clock(duration - playing.position));
        let mut style = TextStyle::new(size, WHITE);
        style.align = Align::Right;
        let paint = Paint::Text { text: left_over.clone(), style };
        scene.push("remaining", Rect::new(left + half, line, half, size * 1.3), None, paint).access =
            Some(Access::new(Role::Text, format!("{left_over} left")));
        let said = format!("{} of {}", clock(playing.position), clock(duration));
        seek_bar(&mut scene, theme, track, (playing.position / duration).clamp(0.0, 1.0) as f32, said, size);
    } else {
        let paint = Paint::Box { fill: Fill::Solid(WHITE.with_opacity(0.35)), radius: 3.0, border: None };
        scene.push("track", track, None, paint);
    }
    scene
}

/// The bar, a knob on it, and a hundred parts to press, because a press says only what it hit.
fn seek_bar(scene: &mut Scene, theme: &Theme, track: Rect, done: f32, said: String, size: f32) {
    let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 3.0, border: None };
    scene.push("track", track, None, line(WHITE.with_opacity(0.35)));
    let played = Rect { w: track.w * done, ..track };
    if played.w > 6.0 {
        scene.push("done", played, None, line(theme.accent));
    }
    let knob = size * 1.1;
    let at = Rect::new(track.x + track.w * done - knob / 2.0, track.y + track.h / 2.0 - knob / 2.0, knob, knob);
    scene.push("knob", at, None, Paint::Box { fill: Fill::Solid(WHITE), radius: knob / 2.0, border: None });

    // Tall enough to hit with a finger, and the one thing here that left and right step along, so that it's a stop of
    // its own and not part of a row.
    let hit = Rect::new(track.x - knob / 2.0, track.y + track.h / 2.0 - size * 1.2, track.w + knob, size * 2.4);
    let node = scene.push("seek", hit, None, Paint::None);
    node.focus = Some(Focus { order: 3, group: None });
    node.action = Some(Action::App("controls"));
    node.access = Some(Access::new(Role::Slider, "Seek").value(said));
    let part = track.w / SEEK_PARTS as f32;
    for (at, name) in seek_names().iter().enumerate() {
        let rect = Rect::new(track.x + part * at as f32, hit.y, part, hit.h);
        scene.push(name, rect, None, Paint::None).action = Some(Action::App(name));
    }
}

/// Audio, subtitles and speed, in a panel down the right, with the film still going behind it.
fn settings(scene: &mut Scene, viewport: &Viewport, theme: &Theme, size: f32, sheet: &Sheet<'_>) {
    let (width, height) = viewport.size;
    let inset = viewport.insets;
    let margin = size;
    let panel_w = (size * 24.0).min(width - inset.left - inset.right - margin * 2.0);
    let panel = Rect::new(
        width - inset.right - margin - panel_w,
        inset.top + margin,
        panel_w,
        height - inset.top - inset.bottom - margin * 2.0,
    );
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    let node = scene.push("sheet", panel, None, paint);
    node.action = Some(Action::App(SHEET));
    node.access = Some(Access::new(Role::Group, "Playback settings"));

    let pad = size;
    let inner = Rect::new(panel.x + pad, panel.y + pad, panel.w - pad * 2.0, panel.h - pad * 2.0);
    // Tabs share the width, in a row that left and right move along.
    let tab_h = size * 2.8;
    let each = (inner.w - size * 0.5 * 2.0) / 3.0;
    for (at, tab) in Tab::ALL.into_iter().enumerate() {
        let rect = Rect::new(inner.x + at as f32 * (each + size * 0.5), inner.y, each, tab_h);
        let on = tab == sheet.tab;
        let (fill, color) = if on { (theme.accent, theme.on_accent) } else { (theme.background, theme.text) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: tab_h / 2.0, border: Some((1.0, theme.border)) };
        let node = scene.push(tab.key(), rect, None, paint);
        node.focus = Some(Focus { order: at as u32 + 1, group: Some("sheet/tabs".into()) });
        node.action = Some(Action::App(tab.key()));
        let access = Access::new(Role::Tab, tab.label());
        node.access = Some(if on { access.value("selected") } else { access });
        let style = TextStyle::new(size * 0.95, color).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (tab_h - size * 1.3) / 2.0, rect.w, size * 1.3);
        scene.push(&format!("{}/label", tab.key()), inside, None, Paint::Text { text: tab.label().into(), style });
    }

    // The list scrolls when it's longer than the panel.
    let list = Rect::new(inner.x, inner.y + tab_h + size, inner.w, inner.bottom() - inner.y - tab_h - size);
    let rows = &sheet.rows[..sheet.rows.len().min(MOST_ROWS)];
    let (row_h, between) = (size * 2.8, size * 0.4);
    let pitch = row_h + between;
    let content = (rows.len() as f32 * pitch).max(list.h.min(pitch));
    let most = (content - list.h).max(0.0);
    let chosen = rows.iter().position(|row| row.chosen).unwrap_or(0);
    let offset = sheet.scrolled.unwrap_or((chosen as f32 * pitch - pitch).max(0.0)).clamp(0.0, most);
    scene.scrollers.push(Scroller {
        id: NodeId::of("sheet/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset,
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    if rows.is_empty() {
        let words = "Nothing here to choose from.";
        let style = TextStyle::new(size, theme.text_secondary).lines(2);
        let rect = Rect::new(0.0, 0.0, list.w, size * 3.0);
        scene.push("sheet/none", rect, scroller, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(Role::Text, words));
    }
    let names = choose_names();
    for (at, row) in rows.iter().enumerate() {
        let rect = Rect::new(0.0, at as f32 * pitch, list.w, row_h);
        let (fill, color) = match (row.chosen, row.works) {
            (true, _) => (theme.accent, theme.on_accent),
            (false, true) => (theme.background, theme.text),
            (false, false) => (theme.background, theme.text_secondary),
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.6, border: Some((1.0, theme.border)) };
        let node = scene.push(names[at], rect, scroller, paint);
        node.focus = Some(Focus { order: 10 + at as u32, group: None });
        node.action = row.works.then_some(Action::App(names[at]));
        let access = Access::new(Role::Button, row.label.as_str());
        node.access = Some(if row.chosen { access.value("selected") } else { access });
        let style = TextStyle::new(size, color).bold();
        let inside = Rect::new(rect.x + size, rect.y + (row_h - size * 1.3) / 2.0, rect.w - size * 2.0, size * 1.3);
        scene.push(&format!("{}/label", names[at]), inside, scroller, Paint::Text { text: row.label.clone(), style });
    }
    scene.default_focus = Some(NodeId::of(rows.get(chosen).map_or(Tab::Audio.key(), |_| names[chosen])));
}

/// Opens the arranging of a page.
pub const CUSTOMISE: &str = "customise";
pub const UNDO: &str = "customise/undo";
pub const RESET: &str = "customise/reset";
pub const DONE: &str = "customise/done";
pub const FOR_ME: &str = "customise/me";
pub const FOR_EVERYONE: &str = "customise/everyone";
/// The buttons of a section's lines are named by what they do and the section's place in the list.
pub const ROW_KINDS: [&str; 7] =
    ["row/up/", "row/down/", "row/hide/", "row/pin/", "row/small/", "row/medium/", "row/large/"];
pub const UP: usize = 0;
pub const DOWN: usize = 1;
pub const HIDE: usize = 2;
pub const PIN: usize = 3;
/// The three card sizes follow, in the order of [`Size::ALL`].
pub const SIZES: usize = 4;

fn row_names(kind: usize) -> &'static [&'static str] {
    static NAMES: [OnceLock<Vec<&'static str>>; 7] = [const { OnceLock::new() }; 7];
    numbered(&NAMES[kind], ROW_KINDS[kind], MOST_ROWS)
}

/// The name of the button of one kind on the section in this place.
pub fn row_name(kind: usize, at: usize) -> Option<&'static str> {
    row_names(kind).get(at).copied()
}

/// What a button of a section's line is, and which section: `None` for any other name.
pub fn row_button(name: &str) -> Option<(usize, usize)> {
    ROW_KINDS.iter().enumerate().find_map(|(kind, prefix)| Some((kind, numbered_by(name, prefix)?)))
}

pub fn density_key(density: Density) -> &'static str {
    match density {
        Density::Compact => "density/compact",
        Density::Comfortable => "density/comfortable",
        Density::Spacious => "density/spacious",
    }
}

/// A rounded button with words in it, in the style of the screens of the app.
struct Chip<'a> {
    key: &'static str,
    words: &'a str,
    spoken: String,
    rect: Rect,
    works: bool,
    chosen: bool,
    focus: Focus,
    scroller: Option<usize>,
    /// The colours when it's neither chosen nor the main one.
    plain: (Rgba, Rgba),
}

fn chip(scene: &mut Scene, theme: &Theme, size: f32, chip: Chip<'_>) {
    let Chip { key, words, spoken, rect, works, chosen, focus, scroller, plain } = chip;
    let (fill, ink) = match (chosen, works) {
        (true, _) => (theme.accent, theme.on_accent),
        (false, true) => plain,
        (false, false) => (plain.0, theme.text_secondary),
    };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: Some((1.0, theme.border)) };
    let node = scene.push(key, rect, scroller, paint);
    node.focus = Some(focus);
    node.action = works.then_some(Action::App(key));
    let access = Access::new(Role::Button, spoken);
    node.access = Some(if chosen { access.value("selected") } else { access });
    let style = TextStyle::new(size * 0.9, ink).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (rect.h - size * 1.2) / 2.0, rect.w, size * 1.2);
    scene.push(&format!("{key}/label"), inside, scroller, Paint::Text { text: words.into(), style });
}

/// Buttons side by side across a width, all as wide as each other.
fn across(x: f32, y: f32, width: f32, height: f32, gap: f32, count: usize) -> impl Iterator<Item = Rect> {
    let each = (width - gap * count.saturating_sub(1) as f32) / count.max(1) as f32;
    (0..count).map(move |at| Rect::new(x + at as f32 * (each + gap), y, each, height))
}

/// Arranging a page: each section with what can be done to it, the page's density, and Undo, Reset and Done.
pub fn customise(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, view: &Customise) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 34.0);
    let mut scene = Scene::new("Customise", viewport.size, theme);
    let (chip_h, gap) = (size * 2.6, size * 0.5);
    let plain = (theme.card, theme.text);
    let mut y = viewport.insets.top + size;

    let words = format!("Customise {}", view.title);
    let style = TextStyle::new(size * 1.4, theme.text).bold().lines(2);
    let height = text.measure(&words, &style, width).height;
    let paint = Paint::Text { text: words.clone(), style };
    scene.push("customise/title", Rect::new(x, y, width, height), None, paint).access =
        Some(Access::new(Role::Heading, words));
    y += height + size * 0.8;

    let working = !view.busy && !view.loading;
    let mut order = 0;
    let mut next_focus = |group: &str| {
        order += 1;
        Focus { order, group: Some(group.to_owned()) }
    };
    if view.admin {
        let scopes = [(FOR_ME, "For me", PersonalFor::Me), (FOR_EVERYONE, "For everyone", PersonalFor::Everyone)];
        for (rect, (key, words, scope)) in across(x, y, width, chip_h, gap, scopes.len()).zip(scopes) {
            let focus = next_focus("customise/scope");
            let chosen = view.scope == scope;
            chip(
                &mut scene,
                theme,
                size,
                Chip { key, words, spoken: words.into(), rect, works: working, chosen, focus, scroller: None, plain },
            );
        }
        y += chip_h + size * 0.8;
    }
    if view.allow.density {
        let style = TextStyle::new(size * 0.85, theme.text_secondary);
        scene.push(
            "customise/density",
            Rect::new(x, y, width, size * 1.2),
            None,
            Paint::Text { text: "Density".into(), style },
        );
        y += size * 1.4;
        for (rect, density) in across(x, y, width, chip_h, gap, Density::ALL.len()).zip(Density::ALL) {
            let focus = next_focus("customise/density");
            let spoken = format!("Density {}", density.label());
            let chosen = view.now.density == density;
            let (key, words) = (density_key(density), density.label());
            chip(
                &mut scene,
                theme,
                size,
                Chip { key, words, spoken, rect, works: working, chosen, focus, scroller: None, plain },
            );
        }
        y += chip_h + size * 0.8;
    }

    // What there is to say, and the buttons that end it, at the foot.
    let bar_y = viewport.size.1 - viewport.insets.bottom - size - chip_h;
    let mut foot = bar_y;
    if let Some(note) = &view.note {
        let style = TextStyle::new(size * 0.95, theme.danger).lines(3);
        let height = text.measure(note, &style, width).height;
        foot -= height + size * 0.6;
        let paint = Paint::Text { text: note.clone(), style };
        scene.push("customise/note", Rect::new(x, foot, width, height), None, paint).access =
            Some(Access::new(Role::Alert, note.as_str()));
    }
    let scope_words = if view.scope == PersonalFor::Everyone { "for everyone" } else { "for me" };
    let bar = [
        (UNDO, "Undo", "Undo the last change".to_owned(), view.can_undo() && working, false),
        (RESET, "Reset", format!("Reset this page {scope_words} to how it was"), working, false),
        (DONE, "Done", "Done".to_owned(), working, true),
    ];
    for (rect, (key, words, spoken, works, main)) in across(x, bar_y, width, chip_h, gap, bar.len()).zip(bar) {
        let focus = Focus { order: 100_000 + rect.x as u32, group: Some("customise/bar".into()) };
        let colours = if main { (theme.accent, theme.on_accent) } else { plain };
        chip(
            &mut scene,
            theme,
            size,
            Chip { key, words, spoken, rect, works, chosen: false, focus, scroller: None, plain: colours },
        );
    }

    // The sections, in a list that scrolls when it's longer than the room.
    let list = Rect::new(x, y, width, (foot - size * 0.6 - y).max(chip_h));
    let (pad, between) = (size * 0.7, size * 0.6);
    let rows = &view.now.rows[..view.now.rows.len().min(MOST_ROWS)];
    let title_h = size * 1.4;
    let height_of = |row: &Line| {
        let lines = usize::from(!row.locked && (view.allow.reorder || view.allow.hide || view.allow.pin))
            + usize::from(!row.locked && row.size.is_some());
        pad * 2.0 + title_h + lines as f32 * (chip_h + gap)
    };
    let content: f32 = rows.iter().map(|row| height_of(row) + between).sum::<f32>().max(list.h.min(chip_h));
    let most = (content - list.h).max(0.0);
    scene.scrollers.push(Scroller {
        id: NodeId::of("customise/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset: view.scrolled.unwrap_or(0.0).clamp(0.0, most),
        margin: size * 0.5,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    let mut top = 0.0;
    let mut first = None;
    for (at, row) in rows.iter().enumerate() {
        let card = Rect::new(0.0, top, list.w, height_of(row));
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
        scene.push(&format!("customise/row/{at}"), card, scroller, paint);

        let mut notes = Vec::new();
        for (on, word) in [
            (row.locked, "fixed in place"),
            (row.hidden, "hidden"),
            (row.pinned, "pinned"),
            (row.empty, "nothing in it now"),
        ] {
            if on {
                notes.push(word);
            }
        }
        let spoken = if notes.is_empty() { row.title.clone() } else { format!("{}, {}", row.title, notes.join(", ")) };
        let ink = if row.hidden { theme.text_secondary } else { theme.text };
        let inner = Rect::new(pad, top + pad, list.w - pad * 2.0, title_h);
        let paint = Paint::Text { text: row.title.clone(), style: TextStyle::new(size, ink).bold() };
        scene.push(&format!("customise/row/{at}/title"), inner, scroller, paint).access =
            Some(Access::new(Role::Text, spoken));
        if !notes.is_empty() {
            let mut style = TextStyle::new(size * 0.8, theme.text_secondary);
            style.align = Align::Right;
            let words = notes.join(" · ");
            let side = Rect::new(inner.x + inner.w * 0.5, inner.y + size * 0.15, inner.w * 0.5, size);
            scene.push(&format!("customise/row/{at}/notes"), side, scroller, Paint::Text { text: words, style });
        }
        let mut line = top + pad + title_h + gap;
        let mut stops = 0;
        if !row.locked && (view.allow.reorder || view.allow.hide || view.allow.pin) {
            let mut buttons: Vec<(usize, &str, String, bool, bool)> = Vec::new();
            let title = &row.title;
            if view.allow.reorder {
                buttons.push((UP, "Up", format!("Move {title} up"), view.can_step(at, true), false));
                buttons.push((DOWN, "Down", format!("Move {title} down"), view.can_step(at, false), false));
            }
            if view.allow.hide {
                let (words, spoken) =
                    if row.hidden { ("Show", format!("Show {title}")) } else { ("Hide", format!("Hide {title}")) };
                buttons.push((HIDE, words, spoken, true, false));
            }
            if view.allow.pin {
                let (words, spoken) = if row.pinned {
                    ("Unpin", format!("Unpin {title}"))
                } else {
                    ("Pin", format!("Pin {title} to top"))
                };
                buttons.push((PIN, words, spoken, true, false));
            }
            for (rect, (kind, words, spoken, works, chosen)) in
                across(pad, line, list.w - pad * 2.0, chip_h, gap, buttons.len()).zip(buttons)
            {
                let Some(key) = row_name(kind, at) else { continue };
                stops += 1;
                let focus =
                    Focus { order: 1_000 + at as u32 * 10 + stops, group: Some(format!("customise/row/{at}/a")) };
                first = first.or(works.then_some(key));
                let works = works && working;
                let paint = Chip {
                    key,
                    words,
                    spoken,
                    rect,
                    works,
                    chosen,
                    focus,
                    scroller,
                    plain: (theme.background, theme.text),
                };
                chip(&mut scene, theme, size, paint);
            }
            line += chip_h + gap;
        }
        if let (false, Some(now)) = (row.locked, row.size.filter(|_| view.allow.card_size)) {
            let rects = across(pad, line, list.w - pad * 2.0, chip_h, gap, Size::ALL.len());
            for (rect, (place, size_of)) in rects.zip(Size::ALL.into_iter().enumerate()) {
                let Some(key) = row_name(SIZES + place, at) else { continue };
                stops += 1;
                let focus =
                    Focus { order: 1_000 + at as u32 * 10 + stops, group: Some(format!("customise/row/{at}/b")) };
                let spoken = format!("Card size {} for {}", size_of.label(), row.title);
                let paint = Chip {
                    key,
                    words: size_of.label(),
                    spoken,
                    rect,
                    works: working,
                    chosen: now == size_of,
                    focus,
                    scroller,
                    plain: (theme.background, theme.text),
                };
                chip(&mut scene, theme, size, paint);
                first = first.or(Some(key));
            }
        }
        top += card.h + between;
    }
    scene.default_focus = Some(NodeId::of(first.unwrap_or(DONE)));
    scene
}

/// The page's overflow on a phone: the one thing in it is arranging the page.
pub fn overflow(scene: &mut Scene, viewport: &Viewport, theme: &Theme) {
    let size = base(viewport);
    let (width, height) = (size * 8.0, size * 2.6);
    let rect = Rect::new(
        viewport.size.0 - viewport.insets.right - size - width,
        viewport.size.1 - viewport.insets.bottom - size - height,
        width,
        height,
    );
    let focus = Focus { order: u32::MAX, group: None };
    let plain = (theme.card, theme.text);
    let button = Chip {
        key: CUSTOMISE,
        words: "Customise",
        spoken: "Customise this page".into(),
        rect,
        works: true,
        chosen: false,
        focus,
        scroller: None,
        plain,
    };
    chip(scene, theme, size, button);
}

/// Draws one of the app's own screens the way the system asks, with the same rules `witty-screens` uses for the
/// server's pages: under high contrast the softer ink is the full one and edges are the text's colour, and bold text
/// is 200 heavier. The text is measured as heavy as it is drawn, so nothing is cut.
pub fn own(
    comfort: &Comfort,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    draw: impl FnOnce(&Theme, &mut dyn TextMeasure) -> Scene,
) -> Scene {
    let theme = comfortable(comfort, theme);
    let mut heavier = Heavier { text, bold: comfort.bold_text };
    let mut scene = draw(&theme, &mut heavier);
    heavy(comfort, &mut scene);
    scene
}

/// The theme the system's settings ask for.
pub fn comfortable(comfort: &Comfort, theme: &Theme) -> Theme {
    let mut theme = theme.clone();
    if comfort.high_contrast {
        theme.text_secondary = theme.text;
        theme.border = theme.text;
    }
    theme
}

/// Makes a drawn screen's words as heavy as bold text asks.
pub fn heavy(comfort: &Comfort, scene: &mut Scene) {
    if !comfort.bold_text {
        return;
    }
    for node in &mut scene.nodes {
        if let Paint::Text { style, .. } = &mut node.paint {
            *style = heavier(*style);
        }
    }
}

const fn heavier(mut style: TextStyle) -> TextStyle {
    style.weight = if style.weight + 200 > 900 { 900 } else { style.weight + 200 };
    style
}

struct Heavier<'a> {
    text: &'a mut dyn TextMeasure,
    bold: bool,
}

impl TextMeasure for Heavier<'_> {
    fn measure(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextSize {
        let style = if self.bold { heavier(*style) } else { *style };
        self.text.measure(text, &style, max_width)
    }
}
