//! Asking the server what it is doing, the button that counts it at the corner of a page, and the line at the foot of
//! every page: which server and app this is, how far along they are, and the legal words.

use std::sync::Arc;

use witty_scene::{Access, Action, Fill, Focus, Paint, Rect, Role, TextMeasure, TextStyle};

use super::*;
use crate::built::stage;
use crate::activity::{self, Do, Kept, Task};
use crate::features::Features;
use crate::settings::Page as Place;

const BUSY: Duration = Duration::from_secs(3);
const IDLE: Duration = Duration::from_secs(20);
const OPEN: &str = "native:activity";
const LEGAL: &str = "/legal";
const CREDITS: &str = "native:credits";

pub enum Arrived {
    Tasks(Result<Vec<Task>, i32>),
    Told(Result<(), String>),
    /// The server's version.
    Server(Option<String>, Features),
}

#[derive(Default)]
pub struct Doing {
    kept: Kept,
    /// The sign-in all of this is about.
    whose: Option<(String, Option<String>)>,
    server: Option<String>,
    features: Features,
    asking: bool,
    /// The server doesn't tell this account.
    closed: bool,
    due: Option<Instant>,
}

impl Client {
    /// Asks again when it is time to: every few seconds while the server works, and seldom while it doesn't.
    pub(super) fn doing_wake(&mut self) {
        let whose = self.api.as_ref().map(|api| (api.server().to_owned(), api.account().map(str::to_owned)));
        if whose != self.doing.whose {
            self.doing = Doing { whose, ..Doing::default() };
            if let Some(api) = self.api.clone() {
                self.doing.kept.admin = api.admin();
                self.doing.due = Some(Instant::now());
                self.work.start(move || {
                    let (version, features) = api.told().unwrap_or_default();
                    Done::Tasks(Arrived::Server(version, features))
                });
            }
        }
        // Nobody sees it over a film, and a server that is away is asked by what waits for it.
        let seen = matches!(self.screen, Screen::Page | Screen::Preferences(_)) && self.offline.is_none();
        let due = self.doing.due.is_some_and(|due| due <= Instant::now());
        if !seen || !due || self.doing.asking || self.doing.closed {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.doing.asking = true;
        self.work.start(move || Done::Tasks(Arrived::Tasks(api.tasks().map_err(|failed| failed.status))));
    }

    pub(super) fn doing_alarm(&self) -> Option<Instant> {
        let doing = &self.doing;
        let seen = matches!(self.screen, Screen::Page | Screen::Preferences(_)) && self.offline.is_none();
        doing.due.filter(|_| seen && !doing.asking && !doing.closed)
    }

    pub(super) fn doing_arrived(&mut self, arrived: Arrived, ask: &mut Ask) {
        match arrived {
            Arrived::Server(version, features) => {
                (self.doing.server, self.doing.features) = (version, features);
                let features = self.doing.features.clone();
                if let Screen::Preferences(view) = &mut self.screen {
                    view.features = features;
                }
                return ask.refresh();
            }
            Arrived::Told(result) => {
                if let Err(problem) = result {
                    ask.announce(problem.clone());
                    if let Screen::Preferences(view) = &mut self.screen {
                        view.note = Some(crate::settings::Note { words: problem, bad: true });
                    }
                }
                self.doing.due = Some(Instant::now());
                return ask.refresh();
            }
            Arrived::Tasks(result) => {
                let before = self.doing.kept.clone();
                self.doing.asking = false;
                match result {
                    Ok(tasks) => (self.doing.kept.tasks, self.doing.kept.lost) = (Some(tasks), false),
                    Err(401 | 403 | 404) => (self.doing.closed, self.doing.kept.tasks) = (true, Some(Vec::new())),
                    Err(_) => self.doing.kept.lost = true,
                }
                let wait = if self.doing.kept.busy() { BUSY } else { IDLE };
                self.doing.due = Some(Instant::now() + wait);
                if self.doing.kept != before {
                    self.show_doing(ask);
                }
            }
        }
    }

    pub(super) fn what_it_does(&self) -> (Arc<Kept>, Features) {
        (Arc::new(self.doing.kept.clone()), self.doing.features.clone())
    }

    /// Hands what is known to the page about it, when that is open.
    fn show_doing(&mut self, ask: &mut Ask) {
        let (kept, _) = self.what_it_does();
        if let Screen::Preferences(view) = &mut self.screen {
            view.doing = kept;
        }
        ask.refresh();
    }

    pub(super) fn doing_do(&mut self, what: Do, ask: &mut Ask) {
        match what {
            Do::History(on) => self.doing.kept.history = on,
            Do::Failed(on) => self.doing.kept.failed = on,
            Do::Tell(id, what) => {
                // The buttons aren't there for anybody else. The server has the last word.
                let Some(api) = self.api.clone().filter(Api::admin) else { return };
                self.work.start(move || {
                    Done::Tasks(Arrived::Told(api.tell_task(&id, what).map_err(|failed| failed.words)))
                });
            }
        }
        self.show_doing(ask);
    }

    /// `native:activity`, and the menu's entries for the diagnostics. `false` when it is another place.
    pub(super) fn doing_route(&mut self, to: &str) -> bool {
        let said = match to {
            OPEN => {
                if !matches!(self.screen, Screen::Preferences(_)) {
                    self.open_preferences();
                }
                if let Screen::Preferences(view) = &mut self.screen {
                    view.show(Place::Activity);
                }
                self.doing.due = Some(Instant::now());
                return true;
            }
            "native:copy-diagnostics" => self.diag_copy(&crate::diagnostics::What::Info),
            "native:open-logs" => self.diag_open_folder(),
            _ => return false,
        };
        self.toast = Some((said.0, said.1, Instant::now() + TOAST));
        true
    }

    /// The button that counts what the server is doing. It is there only while there is something to count.
    pub(super) fn doing_button(&self, scene: &mut Scene, viewport: &Viewport, foot: f32) {
        let Some((count, percent)) = self.doing.kept.button() else { return };
        let size = screens::base(viewport);
        let theme = &self.theme;
        let side = size * 2.8;
        // The page's own button for arranging it is on the right.
        let rect = Rect::new(viewport.insets.left + size, viewport.size.1 - foot - size - side, side, side);
        let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: side / 2.0, border: Some((1.0, theme.border)) };
        let mut words = if count == 1 { "Activity: 1 task".to_owned() } else { format!("Activity: {count} tasks") };
        if let Some(percent) = percent {
            words = format!("{words}, {percent}%");
        }
        if self.doing.kept.lost {
            words = format!("{words}. Reconnecting");
        }
        let node = scene.push("doing/open", rect, None, paint);
        node.focus = Some(Focus { order: u32::MAX - 1, group: None });
        node.action = Some(Action::Navigate(OPEN.into()));
        node.access = Some(Access::new(Role::Button, words));
        let inner = Rect::new(rect.x + side * 0.08, rect.y + side * 0.08, side * 0.84, side * 0.84);
        let whole = Paint::Icon { name: activity::ring(100), color: theme.border };
        scene.push("doing/ring", inner, None, whole);
        let ink = if self.doing.kept.lost { theme.text_secondary } else { theme.accent };
        // One that doesn't say how far it is has a short piece, so it doesn't look finished or not begun.
        let part = Paint::Icon { name: activity::ring(percent.unwrap_or(15)), color: ink };
        scene.push("doing/part", inner, None, part);
        let style = TextStyle::new(size * 0.95, theme.text).bold().lines(1).centered();
        let at = Rect::new(rect.x, rect.y + (side - size * 1.25) / 2.0, side, size * 1.3);
        scene.push("doing/count", at, None, Paint::Text { text: count.to_string(), style });
    }

    /// The line under a page: the server's version and the app's, how far along they are, and the legal words. It
    /// scrolls with the page, which it makes longer.
    pub(super) fn page_foot(
        &self,
        scene: &mut Scene,
        viewport: &Viewport,
        before: Option<&Scene>,
        (bottom, dock): (f32, f32),
        text: &mut dyn TextMeasure,
    ) {
        // A guide fills its window: every row is a channel's. Elsewhere says the same things.
        if self.page().and_then(witty_page::Page::grid).is_some() {
            return;
        }
        let Some(list) = scene.scrollers.first() else { return };
        // Under whatever of the frame and its bar is drawn over the page.
        let under = scene.nodes.iter().rposition(|node| node.scroller == Some(0)).map_or(0, |at| at + 1);
        let from = scene.nodes.len();
        let size = screens::base(viewport);
        let theme = &self.theme;
        // On a television its words are as large as they are drawn there, and start where the page's do.
        let least = screens::least_letters(viewport);
        let sides = screens::page_insets(viewport);
        let (left, width) = if viewport.tv {
            (sides.left, list.viewport.w - sides.left - sides.right)
        } else {
            (viewport.insets.left + size, list.viewport.w - size * 2.0)
        };
        let end = list.content.max(list.viewport.h) - bottom;
        let small = TextStyle::new((size * 0.8).max(least), theme.text_secondary);
        let mut words = match &self.doing.server {
            Some(version) => format!("{} · Server {version}", self.server.name),
            None => self.server.name.clone(),
        };
        words = format!("{words} · App {}", crate::built::VERSION);
        let style = small.lines(3);
        let mut x = left;
        let mut y = end + size;
        let version = self.doing.server.as_deref().and_then(stage).or_else(|| stage(crate::built::VERSION));
        if let Some(word) = version {
            let bold = TextStyle::new((size * 0.7).max(least), theme.on_accent).bold().lines(1).centered();
            let wide = text.measure(word, &bold, 1_000.0).width + size;
            let tag = Rect::new(x, y - size * 0.1, wide, (size * 1.3).max(least * 1.4));
            let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: size * 0.3, border: None };
            scene.push("foot/stage", tag, Some(0), paint).access = Some(Access::new(Role::Text, word));
            let line = bold.size * 1.21;
            let at = Rect { y: tag.y + (tag.h - line) / 2.0, h: line, ..tag };
            scene.push("foot/stage/words", at, Some(0), Paint::Text { text: word.into(), style: bold });
            x += wide + size * 0.6;
        }
        let room = (width - (x - left)).max(size * 6.0);
        let height = text.measure(&words, &style, room).height;
        // A name its owner coloured is drawn in those colours here too, and the rest of the line follows it.
        let styled = self.server.parts.iter().any(|part| part.accent || part.bold || part.color.is_some());
        let (mut rest, mut at) = (words.clone(), Rect::new(x, y, room, height));
        if styled && let Some(after) = words.strip_prefix(self.server.name.as_str()) {
            let line = text.measure(&self.server.name, &small, 1_000.0).height;
            let dot = text.measure(".", &small, 1_000.0).width;
            let mut left = x;
            for (number, run) in crate::brand::runs(&self.server, &self.page_theme).into_iter().enumerate() {
                let mut style = small.lines(1);
                style.color = witty_scene::Rgba(run.colour);
                if run.bold {
                    style.weight = 800;
                }
                // Measured with a dot after it, so that a space at its end counts.
                let wide = text.measure(&format!("{}.", run.text), &style, 10_000.0).width - dot;
                let place = Rect::new(left, y, wide + 2.0, line);
                scene.push(&format!("foot/name/{number}"), place, Some(0), Paint::Text { text: run.text, style });
                left += wide;
            }
            rest = after.to_owned();
            let used = left - x;
            if used + text.measure(&rest, &small, 10_000.0).width <= room {
                at = Rect::new(left, y, room - used, line);
            } else {
                let tall = text.measure(&rest, &style, room).height;
                at = Rect::new(x, y + line, room, tall);
                y += line;
            }
        }
        let height = at.h;
        let node = scene.push("foot/version", at, Some(0), Paint::Text { text: rest, style });
        node.access = Some(Access::new(Role::Text, words));
        y += height.max(size * 1.3) + size * 0.5;
        x = left;
        let tall = size * 2.4;
        for (nth, (key, label, to)) in
            [("foot/legal", "Legal notice", LEGAL), ("foot/credits", "Open-source credits", CREDITS)].into_iter().enumerate()
        {
            let label = crate::words::tr(label);
            let style = TextStyle::new((size * 0.85).max(least), theme.text_secondary).lines(1).centered();
            let wide = text.measure(&label, &style, 1_000.0).width + size * 1.6;
            let rect = Rect::new(x, y, wide, tall);
            let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: tall / 2.0, border: Some((1.0, theme.border)) };
            let node = scene.push(key, rect, Some(0), paint);
            node.focus = Some(Focus { order: u32::MAX - 10 + nth as u32, group: Some("foot".into()) });
            node.action = Some(Action::Navigate(to.into()));
            node.access = Some(Access::new(Role::Button, label.clone()));
            let line = (size * 1.2).max(least * 1.21);
            let at = Rect::new(x, y + (tall - line) / 2.0, wide, line);
            scene.push(&format!("{key}/words"), at, Some(0), Paint::Text { text: label, style });
            x += wide + size * if viewport.tv { 1.0 } else { 0.6 };
        }
        let made = scene.nodes.len() - from;
        scene.nodes[under..].rotate_right(made);
        let list = &mut scene.scrollers[0];
        list.content = y + tall + size + bottom + dock;
        // The page put its own end where it was without this line.
        let most = (list.content - list.viewport.h).max(0.0);
        let was = before.filter(|before| before.id == scene.id).and_then(|before| before.scrollers.first());
        if let Some(was) = was.filter(|was| was.id == list.id && was.offset > list.offset) {
            list.offset = was.offset.min(most);
        }
    }
}
