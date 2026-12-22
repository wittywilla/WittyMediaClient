//! TV mode: the look of a television on a computer, for one that is connected to a TV, and what a page offers on a
//! television. A page says how much itself (`page.tv`): all of it, to be looked at only, or not at all, when a card says
//! where to go instead.

use witty_scene::Scene;
use witty_screens::{Document, Node};
use witty_shell::{App, Ask, Button, Key, NamedKey, Viewport};

use super::{Client, Screen};
use crate::prefs::Prefs;
use crate::screens::{self, Tab, television};
use crate::video::shortcuts::Command;

/// The page is shown on a television, and nothing on it can be changed.
const VIEW: &str = "view";
/// The page is not for a television.
const COMPUTER: &str = "desktopOnly";

/// Whether this system is one whose windows can be a television or not: the rest always are one, or never.
pub const CHOOSES: bool = !cfg!(any(target_os = "android", target_os = "ios", target_os = "tvos"));

/// Whether the desktop this runs in is one for a television, as Plasma Bigscreen is.
pub fn made_for_tv() -> bool {
    CHOOSES && std::env::var("PLASMA_PLATFORM").is_ok_and(|platform| platform.contains("mediacenter"))
}

/// Turns off what would change something on a page that is only shown, and says so at its top.
pub fn only_shown(document: &mut Document) {
    fn quiet(node: &mut Node) {
        if let Some(control) = node.props.get_mut("control").and_then(serde_json::Value::as_object_mut) {
            control.insert("disabled".into(), true.into());
        }
        node.children.iter_mut().for_each(quiet);
    }
    if document.page.tv != VIEW {
        return;
    }
    quiet(&mut document.root);
    let words = format!("{}: shown only", document.page.title);
    let notice = serde_json::json!({"type": "Notice", "id": "tv-shown-only",
        "props": {"tone": "info", "title": words, "text": "Change this from a computer or phone."}});
    match serde_json::from_value::<Node>(notice) {
        Ok(notice) => document.root.children.insert(0, notice),
        Err(error) => log::error!("The note for a page that is only shown: {error}"),
    }
}

impl Client {
    /// Whether this computer is used as a television now.
    pub(super) fn tv_mode(&self) -> bool {
        CHOOSES && self.prefs.tv.unwrap_or_else(made_for_tv)
    }

    /// Page Up and Page Down, which a controller's bumpers are too, go to the tab before or after this one while the
    /// menu has focus. Focus goes to that tab.
    pub(super) fn tab_key(&mut self, key: &Key, ask: &mut Ask) -> bool {
        let after = match key {
            Key::Named(NamedKey::PageUp) => false,
            Key::Named(NamedKey::PageDown) => true,
            _ => return false,
        };
        self.tv && self.in_frame && self.step_tab(after, ask)
    }

    /// Goes to the tab beside this one, if a page is on the screen. Focus stays in the menu if it was there.
    fn step_tab(&mut self, after: bool, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Page) {
            return false;
        }
        let route = self.trail.last().map(|entry| entry.route.clone());
        let beside = route.and_then(|route| self.chrome.as_ref()?.beside(&route, after));
        if let Some((tab, action)) = beside {
            let in_menu = self.in_frame;
            self.act(action, ask);
            if in_menu {
                ask.focus(tab);
            }
        }
        true
    }

    /// A button of a game controller. `false` leaves it to the window, which pages with the triggers.
    pub(super) fn button(&mut self, button: Button, ask: &mut Ask) -> bool {
        if matches!(self.screen, Screen::Player) && self.film.is_some() {
            let command = match button {
                Button::LeftBumper => Command::Back,
                Button::RightBumper => Command::Forward,
                Button::LeftTrigger => Command::PreviousScene,
                Button::RightTrigger => Command::NextScene,
                Button::Search => Command::Info,
                Button::Options | Button::Menu => {
                    self.open_sheet(Tab::Audio);
                    return true;
                }
                Button::RightStick => return true,
            };
            return self.player_command(command, ask);
        }
        match button {
            Button::LeftBumper => self.step_tab(false, ask),
            Button::RightBumper => self.step_tab(true, ask),
            Button::Search if matches!(self.screen, Screen::Page) => {
                self.go("/search");
                true
            }
            Button::Options => matches!(self.screen, Screen::Page) && self.customise(),
            _ => false,
        }
    }

    /// Back, with nowhere left to go: a computer stops being a television. `false` when it wasn't one because
    /// someone chose it, and Back leaves the app as it does anywhere else.
    pub(super) fn back_out_of_tv(&mut self, ask: &mut Ask) -> bool {
        if !self.leaves_tv() {
            return false;
        }
        self.leave_tv(ask);
        true
    }

    /// Stops being a television, and stays that way in a desktop made for one.
    pub(super) fn leave_tv(&mut self, ask: &mut Ask) {
        let tv = made_for_tv().then_some(false);
        self.keep_prefs(Prefs { tv, ..self.prefs.clone() }, ask);
        ask.announce("TV mode is off.");
        ask.refresh();
    }

    /// Whether Back would do that now.
    pub(super) fn leaves_tv(&self) -> bool {
        CHOOSES
            && self.prefs.tv == Some(true)
            && !made_for_tv()
            && matches!(self.screen, Screen::Page)
            && self.trail.len() <= 1
    }

    /// The page on top, when a television doesn't offer it: its title and route.
    pub(super) fn withheld(&self) -> Option<(&str, &str)> {
        if !self.tv || !matches!(self.screen, Screen::Page) {
            return None;
        }
        let entry = self.trail.iter().rev().find(|entry| entry.page.is_some())?;
        let page = &entry.page.as_deref()?.document().page;
        (page.tv == COMPUTER).then_some((page.title.as_str(), entry.route.as_str()))
    }

    /// Whether the page on top is one a television only shows.
    pub(super) fn shown_only(&self) -> bool {
        self.tv && self.page().is_some_and(|page| page.document().page.tv == VIEW)
    }

    /// The card that stands in for such a page.
    pub(super) fn withheld_scene(&self, viewport: &Viewport, text: &mut witty_paint::Text) -> Option<Scene> {
        let (title, route) = self.withheld()?;
        let server = self.api.as_ref()?.server().trim_end_matches('/');
        let address = format!("{server}{route}");
        let card = television::Card { title, address: &address, computer: self.tv_mode() };
        Some(screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            television::card(viewport, theme, text, &card)
        }))
    }
}
