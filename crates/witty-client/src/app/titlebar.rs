//! The app's own title bar, on Windows, macOS and Linux alike: its name, Change server and Help, and the window's
//! buttons (a Mac keeps the system's three, on the left). The shell takes the system's bar away and leaves room for
//! this one; see `witty_shell::Options::own_frame`.

use std::time::{Duration, Instant};

use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Rect, Role, Scene, TextStyle, Theme};
use witty_shell::FrameDo;

use super::*;

/// How tall the bar is, in points.
const TALL: f32 = 34.0;
/// Room a Mac's three buttons take at the left.
const TRAFFIC: f32 = if cfg!(target_os = "macos") { 78.0 } else { 10.0 };

const DRAG: &str = "titlebar/drag";
const SERVER: &str = "titlebar/server";
const HELP: &str = "titlebar/help";
const SHADE: &str = "titlebar/shade";
const MINIMIZE: &str = "titlebar/minimize";
const MAXIMIZE: &str = "titlebar/maximize";
const CLOSE: &str = "titlebar/close";
const MANAGE: &str = "titlebar/help/servers";
const AWAY: &str = "titlebar/help/away";
const LOGS: &str = "titlebar/help/logs";
const COPY: &str = "titlebar/help/copy";
const ABOUT: &str = "titlebar/help/page";
const KEYS: &str = "titlebar/keys";

/// Where the focus order of the bar starts: after everything of the screen's.
const ORDER: u32 = 1_000_000;

#[derive(Default)]
pub(super) struct Bar {
    /// The window has no frame of the system's.
    pub framed: bool,
    /// The Help menu is down.
    menu: bool,
    /// When the bar was last pressed, to hear a double click.
    pressed: Option<Instant>,
}

impl Client {
    /// Says that the window was opened without the system's title bar, so the app draws one.
    #[doc(hidden)]
    pub fn set_framed(&mut self, framed: bool) {
        self.frame_bar.framed = framed;
    }

    /// Says that the window opened filling the screen, so that F11 takes it out again.
    #[doc(hidden)]
    pub fn opened_full(&mut self, full: bool) {
        self.fullscreen = full;
    }

    /// How tall the bar is now: nothing where a film fills the window, on a screen that is a television, or when the
    /// window is the small one.
    pub(super) fn frame_height(&self) -> f32 {
        let away = self.tv || self.fullscreen || self.own.floating || self.only_picture();
        if self.frame_bar.framed && !away { TALL } else { 0.0 }
    }

    /// Puts the bar, and the menu that is down, over the screen.
    pub(super) fn draw_frame(&mut self, scene: &mut Scene, viewport: &Viewport) {
        let tall = self.frame_height();
        if tall <= 0.0 {
            self.frame_bar.menu = false;
            return;
        }
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        let width = viewport.size.0;
        let ground = Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: None };
        scene.push(DRAG, Rect::new(0.0, 0.0, width, tall), None, ground);
        let mac = cfg!(target_os = "macos");
        let mut right = width;
        if !mac {
            for (key, sign, label) in
                [(CLOSE, "×", "Close"), (MAXIMIZE, "▢", "Maximize or restore"), (MINIMIZE, "—", "Minimize")]
            {
                right -= 46.0;
                button(scene, &theme, key, Rect::new(right, 0.0, 46.0, tall), sign, label, 0);
            }
        }
        right -= 8.0;
        right -= 56.0;
        button(scene, &theme, HELP, Rect::new(right, 0.0, 56.0, tall), "Help", "Help menu", 1);
        if self.api.is_some() {
            right -= 120.0;
            button(scene, &theme, SERVER, Rect::new(right, 0.0, 120.0, tall), "Change server", "Change server", 2);
        }
        let through = self.api.as_ref().and_then(|api| self.away_words(api.server()));
        let name = match through {
            Some(path) => format!("WittyMediaClient · {path}"),
            None => "WittyMediaClient".to_owned(),
        };
        let style = TextStyle::new(13.0, theme.text_secondary).lines(1);
        let room = (right - TRAFFIC - 8.0).max(0.0);
        scene.push("titlebar/name", Rect::new(TRAFFIC, 8.0, room, 18.0), None, Paint::Text { text: name, style });
        if self.frame_bar.menu {
            self.draw_help(scene, &theme, width, tall);
        }
    }

    fn draw_help(&self, scene: &mut Scene, theme: &Theme, width: f32, top: f32) {
        let mut lines = vec![(MANAGE, "Manage servers…")];
        if self.api.is_some() {
            lines.push((AWAY, "Away from home…"));
        }
        if crate::keys_page::offered() {
            lines.push((KEYS, "Keyboard shortcuts"));
        }
        lines.extend([(LOGS, "Open logs folder"), (COPY, "Copy diagnostic info"), (ABOUT, "Help and diagnostics")]);
        let clear = Paint::Box { fill: Fill::Solid(witty_scene::Rgba([0, 0, 0, 0])), radius: 0.0, border: None };
        let under = Rect::new(0.0, top, width, (scene.size.1 - top).max(0.0));
        scene.push(SHADE, under, None, clear).action = Some(Action::App(SHADE));
        let (wide, each) = (240.0, 36.0);
        let card = Rect::new((width - wide - 8.0).max(0.0), top + 2.0, wide, each * lines.len() as f32 + 8.0);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: 10.0, border: Some((1.0, theme.border)) };
        scene.push("titlebar/menu", card, None, paint);
        for (at, (key, words)) in lines.into_iter().enumerate() {
            let line = Rect::new(card.x + 4.0, card.y + 4.0 + each * at as f32, wide - 8.0, each);
            button(scene, theme, key, line, words, words, 10 + at as u32);
        }
        scene.claim = Some(NodeId::of(MANAGE));
    }

    pub(super) fn frame_grabs(&self, id: NodeId) -> bool {
        self.frame_height() > 0.0 && (id == NodeId::of(DRAG) || id == NodeId::of("titlebar/name"))
    }

    /// The bar was pressed where it has no button: the window moves with the pointer, or fills the screen and back at a
    /// second press.
    pub(super) fn frame_held(&mut self, id: NodeId, done: bool, ask: &mut Ask) -> bool {
        if !self.frame_grabs(id) {
            return false;
        }
        if !done {
            let now = Instant::now();
            let twice = self.frame_bar.pressed.take().is_some_and(|then| now - then < Duration::from_millis(400));
            if twice {
                ask.frame(FrameDo::ToggleMaximize);
            } else {
                self.frame_bar.pressed = Some(now);
                ask.frame(FrameDo::Drag);
            }
        }
        true
    }

    /// A button of the bar or a line of its menu was pressed.
    pub(super) fn frame_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if !name.starts_with("titlebar/") {
            return false;
        }
        let menu = std::mem::take(&mut self.frame_bar.menu);
        ask.refresh();
        // A line that leads somewhere puts the list of keys away.
        if !matches!(name, HELP | MINIMIZE | MAXIMIZE) {
            self.keys_sheet = false;
        }
        match name {
            KEYS => self.keys_sheet = true,
            MINIMIZE => ask.frame(FrameDo::Minimize),
            MAXIMIZE => ask.frame(FrameDo::ToggleMaximize),
            CLOSE => ask.frame(FrameDo::Close),
            HELP => self.frame_bar.menu = !menu,
            SERVER | MANAGE => self.effect(crate::settings::Effect::ChooseServer, ask),
            AWAY => self.go("/away"),
            LOGS => self.go("native:open-logs"),
            COPY => self.go("native:copy-diagnostics"),
            ABOUT => self.go("native:help"),
            _ => {}
        }
        true
    }

    /// Back closes the menu before it does anything else.
    pub(super) fn frame_back(&mut self, ask: &mut Ask) -> bool {
        let was = std::mem::take(&mut self.frame_bar.menu);
        if was {
            ask.refresh();
        }
        was
    }

}

/// Down at the foot of a screen stays there. Reading order would go on to the bar's buttons, which come after everything,
/// and the first of them closes the window.
pub(super) fn stays_above(scene: &Scene, from: NodeId, direction: witty_scene::Direction) -> Option<NodeId> {
    let bar = |id: NodeId| [CLOSE, MAXIMIZE, MINIMIZE, HELP, SERVER].iter().any(|key| id == NodeId::of(key));
    let down = direction == witty_scene::Direction::Down && !bar(from);
    (down && witty_scene::step(scene, Some(from), direction).is_some_and(bar)).then_some(from)
}

/// A button of the bar: flat, with its words in the middle.
fn button(scene: &mut Scene, theme: &Theme, key: &'static str, at: Rect, words: &str, label: &str, order: u32) {
    let flat = Paint::Box { fill: Fill::Solid(theme.card), radius: 4.0, border: None };
    let node = scene.push(key, at, None, flat);
    node.focus = Some(Focus { order: ORDER + order, group: Some("frame".into()) });
    node.action = Some(Action::App(key));
    node.access = Some(Access::new(Role::Button, label));
    let style = TextStyle::new(13.0, theme.text).lines(1).centered();
    let inside = Rect::new(at.x, at.y + (at.h - 18.0) / 2.0, at.w, 18.0);
    scene.push(&format!("{key}/words"), inside, None, Paint::Text { text: words.into(), style });
}
