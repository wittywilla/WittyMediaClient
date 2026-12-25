//! A module's world: its way back to the server, its pages' keys and its look for the module's views.

use std::time::{Duration, Instant};

use witty_page::{Page, app_theme};
use witty_scene::{Action, NodeId};
use witty_shell::Ask;

use super::{Client, Screen};
use crate::modview;

/// How long nothing scrolls before what did is taken to have been let go of.
pub(super) const SETTLE: Duration = Duration::from_millis(250);

/// Whether a page is a world's first.
pub(super) fn at_home(page: &Page) -> bool {
    let shell = page.document().layout.as_ref().and_then(|layout| layout.shell.as_ref());
    shell.and_then(|shell| shell.world.as_ref()).is_some_and(|world| world.at_home)
}

/// Whether a page is in the games world, whose top row says how full a handheld is beside the time.
pub(super) fn games_world(page: &Page) -> bool {
    let shell = page.document().layout.as_ref().and_then(|layout| layout.shell.as_ref());
    shell.and_then(|shell| shell.world.as_ref()).is_some_and(|world| world.id == "games")
}

impl Client {
    /// To where the person came into the world from, or to Home when there is no such place.
    pub(super) fn leave_world(&mut self) {
        match witty_screens::way_back(&self.trail, |entry| entry.world).map(|(back, _)| back) {
            Some(back) => {
                for _ in 0..back {
                    self.leave_top();
                }
                self.settle();
            }
            None => {
                self.trail.clear();
                self.opening = None;
                self.go("/");
            }
        }
    }

    /// What the page on screen says a key does where the highlight is.
    pub(super) fn page_says(&self, key: &str) -> Option<Action> {
        let page = self.page().filter(|page| !page.is_asking())?;
        let node = self.remote.focus.and_then(|id| page.node_at(id)).map_or("", |node| node.id.as_str());
        let action = page.document().key_action(node, key)?;
        witty_page::action(&action, &page.section_of(node))
    }

    /// Does what the page says a key does. `false` when it says nothing of it.
    pub(super) fn page_key(&mut self, key: &str, ask: &mut Ask) -> bool {
        let Some(action) = self.page_says(key) else { return false };
        self.acted(action, ask);
        true
    }

    pub(super) fn letter_key(&mut self, letter: char, ask: &mut Ask) -> bool {
        let mut name = [0; 4];
        witty_screens::letter_key(letter.encode_utf8(&mut name)).is_some_and(|key| self.page_key(key, ask))
    }

    /// The highlight came to a node: what the row it left takes back, and what this one shows. `true` when there is
    /// something to do, which [`Client::world_wake`] does.
    pub(super) fn highlighting(&mut self, id: NodeId) -> bool {
        let before = self.highlight.replace(id);
        if before == Some(id) {
            return false;
        }
        let Some(page) = self.page() else { return false };
        let left = before.and_then(|before| page.on_highlight(before, true));
        let came = page.on_highlight(id, false);
        self.highlighted.extend(left.into_iter().chain(came));
        !self.highlighted.is_empty()
    }

    pub(super) fn world_alarm(&self) -> Option<Instant> {
        self.settle_due.into_iter().chain((!self.highlighted.is_empty()).then(Instant::now)).min()
    }

    pub(super) fn world_wake(&mut self, ask: &mut Ask) {
        for action in std::mem::take(&mut self.highlighted) {
            self.acted(action, ask);
        }
        if self.settle_due.is_some_and(|due| due <= Instant::now()) {
            self.settle_due = None;
            self.settling = matches!(self.screen, Screen::Page);
            ask.refresh();
        }
    }

    /// The look a module's view gets: that of the world of the page it is on, or the app's.
    pub(super) fn view_theme(&self) -> witty_webview::Theme {
        let page = self.trail.iter().rev().find_map(|entry| entry.page.as_deref());
        let scope = page.and_then(|page| page.document().theme.as_ref());
        let Some((scope, world)) = scope.and_then(|scope| Some((scope, scope.world.as_ref()?))) else {
            return modview::look(&self.theme);
        };
        let mut look = modview::look(&app_theme(&self.page_theme.scoped(scope)));
        let font = |name: &str| {
            let found = witty_screens::WORLD_FONTS.into_iter().find(|(own, _)| *own == name);
            format!("'{}', sans-serif", found.map_or(witty_screens::WORLD_FONTS[0].1, |(_, font)| font))
        };
        look.tokens.font = font(&world.body);
        look.heading_font = (world.heading != world.body).then(|| font(&world.heading));
        look.values = world.values.clone().into_iter().collect();
        look
    }
}
