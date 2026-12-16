//! The app's own screens, as scenes. Server-driven pages aren't here: the server sends those.

use witty_paint::Text;
use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

pub const CONNECT: &str = "connect";
pub const PLAY_PAUSE: &str = "play-pause";
pub const REWIND: &str = "rewind";
pub const FORWARD: &str = "forward";
/// Signs in with a code, with nothing to type but the address.
pub const PAIR: &str = "pair";
pub const CANCEL: &str = "cancel";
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
    text: &'a mut Text,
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

pub fn connect(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut Text,
    fields: &[Field<'_>],
    problem: Option<&str>,
    busy: bool,
) -> Scene {
    let size = base(viewport);
    let (x, width) = column(viewport, size * 26.0);
    let mut form = Form { scene: Scene::new("Connect", viewport.size, theme), text, x, width, y: 0.0, order: 0, size };
    let height = size * (10.6 + fields.len() as f32 * 5.0);
    // High up, so an on-screen keyboard covers less of it.
    form.y = ((viewport.size.1 - height) * 0.15).max(viewport.insets.top + size);

    form.line("title", "Connect to your server", TextStyle::new(size * 1.7, theme.text).bold().lines(3), Role::Heading);
    form.y += size * 1.2;
    for field in fields {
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

    if let Some(problem) = problem {
        form.line("problem", problem, TextStyle::new(size * 0.95, theme.danger).lines(4), Role::Alert);
        form.y += size * 0.8;
    }
    let words = if busy { "Connecting…" } else { "Sign in" };
    form.button(CONNECT, words, (theme.accent, theme.on_accent), !busy);
    form.button(PAIR, "Use a code instead", (theme.card, theme.text), !busy);
    form.scene.default_focus = fields.first().map(|field| NodeId::of(field.key));
    form.scene
}

/// The code another device signs this one in with.
pub fn pair(viewport: &Viewport, theme: &Theme, text: &mut Text, code: &str) -> Scene {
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
pub fn message(viewport: &Viewport, theme: &Theme, text: &mut Text, words: &str, back: bool, retry: bool) -> Scene {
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

pub struct Playing<'a> {
    pub status: &'a str,
    pub paused: bool,
    pub position: f64,
    pub duration: Option<f64>,
    pub controls: bool,
}

pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// The controls over a playing video. The video itself is under the whole window.
pub fn player(viewport: &Viewport, theme: &Theme, playing: &Playing<'_>) -> Scene {
    let (width, height) = viewport.size;
    let size = base(viewport);
    let mut scene = Scene::new("Player", viewport.size, theme);
    scene.background = Rgba::TRANSPARENT;
    scene.push("video", Rect::new(0.0, 0.0, width, height), None, Paint::Video);

    // Covers the picture, so a tap anywhere shows or hides the controls.
    let node = scene.push("picture", Rect::new(0.0, 0.0, width, height), None, Paint::None);
    node.action = Some(Action::App("controls"));
    if !playing.controls {
        return scene;
    }

    let left = size * 2.0 + viewport.insets.left;
    let right = width - size * 2.0 - viewport.insets.right;
    let shade = Rect::new(0.0, height - size * 10.0, width, size * 10.0);
    let black = |opacity: u8| Rgba([0, 0, 0, opacity]);
    let white = Rgba([255; 4]);
    let paint = Paint::Box { fill: Fill::Vertical(black(0), black(210)), radius: 0.0, border: None };
    scene.push("shade", shade, None, paint);

    let bottom = height - size * 2.0 - viewport.insets.bottom;
    let button = Rect::new(left, bottom - size * 2.8, size * 6.0, size * 2.8);
    let play = if playing.paused { "Play" } else { "Pause" };
    let gap = size * 0.8;
    let small = Rect { w: size * 5.0, ..button };
    let back_by = Rect { x: button.right() + gap, ..small };
    let on_by = Rect { x: back_by.right() + gap, ..small };
    let top = Rect::new(left, size * 2.0 + viewport.insets.top, small.w, button.h);
    let buttons = [
        (PLAY_PAUSE, play, play, button, Action::App(PLAY_PAUSE), theme.accent, theme.on_accent),
        (REWIND, "−10 s", "Back 10 seconds", back_by, Action::App(REWIND), black(150), white),
        (FORWARD, "+10 s", "Forward 10 seconds", on_by, Action::App(FORWARD), black(150), white),
        ("player/back", "Back", "Back", top, Action::Back, black(150), white),
    ];
    for (order, (key, words, spoken, rect, action, fill, color)) in (1..).zip(buttons) {
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: None };
        let node = scene.push(key, rect, None, paint);
        // Left and right move along the row, and up goes to Back.
        let group = (action != Action::Back).then(|| "player/row".to_owned());
        node.focus = Some(Focus { order, group });
        node.action = Some(action);
        node.access = Some(Access::new(Role::Button, spoken));
        let style = TextStyle::new(size, color).bold().centered();
        let inside = Rect::new(rect.x, rect.y + size * 0.75, rect.w, size * 1.3);
        scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.into(), style });
    }
    scene.default_focus = Some(NodeId::of(PLAY_PAUSE));

    let time = match playing.duration {
        Some(duration) => format!("{} / {}", clock(playing.position), clock(duration)),
        None => clock(playing.position),
    };
    let time = if playing.status.is_empty() { time } else { format!("{time}   {}", playing.status) };
    let inside = Rect::new(left, button.y - size * 3.6, right - left, size * 1.3);
    let paint = Paint::Text { text: time.clone(), style: TextStyle::new(size, white) };
    scene.push("time", inside, None, paint).access = Some(Access::new(Role::Text, time));

    let track = Rect::new(left, button.y - size * 1.6, right - left, 6.0);
    let done = playing.duration.filter(|duration| *duration > 0.0).map_or(0.0, |all| playing.position / all);
    let line = |color| Paint::Box { fill: Fill::Solid(color), radius: 3.0, border: None };
    scene.push("track", track, None, line(white.with_opacity(0.35)));
    let done = Rect { w: track.w * done.clamp(0.0, 1.0) as f32, ..track };
    if done.w > 6.0 {
        scene.push("done", done, None, line(theme.accent));
    }
    scene
}
