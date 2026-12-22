//! TV mode: the look of a television on a computer, for one that is connected to a TV, and what a page offers on a
//! television. A page says how much itself (`page.tv`): all of it, to be looked at only, or not at all, when a card says
//! where to go instead.

use witty_scene::Scene;
use witty_screens::catalogue::catalogue;
use witty_screens::{Document, Node, TvLevel, tv_level_of, tv_part_level, tv_screen_for};
use witty_shell::{App, Ask, Button, Key, NamedKey, Viewport};

use super::{Client, Screen};
use crate::prefs::Prefs;
use crate::screens::{self, Tab, television};
use crate::video::shortcuts::Command;

/// How much of a page a television offers: what the page says of itself, else what the table says of its address.
fn level(document: &Document, route: &str) -> TvLevel {
    match document.page.tv.as_str() {
        "full" => TvLevel::Full,
        "view" => TvLevel::View,
        "desktopOnly" => TvLevel::DesktopOnly,
        _ => tv_level_of(route),
    }
}

/// What says where to change something instead, on a television or on a computer that is used as one.
fn note(computer: bool) -> &'static str {
    let table = &catalogue().tv_levels;
    if computer { &table.note_desktop } else { &table.note }
}

/// Whether this system is one whose windows can be a television or not: the rest always are one, or never.
pub const CHOOSES: bool = !cfg!(any(target_os = "android", target_os = "ios", target_os = "tvos"));

/// Whether the desktop this runs in is one for a television, as Plasma Bigscreen is.
pub fn made_for_tv() -> bool {
    CHOOSES && std::env::var("PLASMA_PLATFORM").is_ok_and(|platform| platform.contains("mediacenter"))
}

/// Turns off what would change something on a page that is only shown, and says so at its top.
pub fn only_shown(document: &mut Document, route: &str, computer: bool) {
    fn quiet(node: &mut Node) {
        if let Some(control) = node.props.get_mut("control").and_then(serde_json::Value::as_object_mut) {
            control.insert("disabled".into(), true.into());
        }
        node.children.iter_mut().for_each(quiet);
    }
    if level(document, route) != TvLevel::View {
        return;
    }
    quiet(&mut document.root);
    let words = format!("{}: shown only", document.page.title);
    let notice = serde_json::json!({"type": "Notice", "id": "tv-shown-only",
        "props": {"tone": "info", "title": words, "text": note(computer)}});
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
                self.search_by_buttons();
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

    /// What a television doesn't offer of what is on top, the page or a part of it: its title and address.
    pub(super) fn withheld(&self) -> Option<(&str, &str)> {
        if !self.tv || !matches!(self.screen, Screen::Page) {
            return None;
        }
        if let Some((title, route)) = &self.tv_part {
            return Some((title, route));
        }
        let entry = self.trail.iter().rev().find(|entry| entry.page.is_some())?;
        let document = entry.page.as_deref()?.document();
        (level(document, &entry.route) == TvLevel::DesktopOnly).then(|| {
            let named = tv_screen_for(&entry.route).map(|screen| screen.title.as_str());
            (named.unwrap_or(&document.page.title), entry.route.as_str())
        })
    }

    /// Whether the page on top is one a television only shows.
    pub(super) fn shown_only(&self) -> bool {
        let top = || self.trail.iter().rev().find(|entry| entry.page.is_some());
        self.tv
            && self.page().is_some_and(|page| top().is_some_and(|e| level(page.document(), &e.route) == TvLevel::View))
    }

    /// What says where to change what a television only shows.
    pub(super) fn tv_note(&self) -> &'static str {
        note(self.tv_mode())
    }

    /// A row of the settings menu that names an app's own screen, where this app has none: the server's page for it, or
    /// the card where a television doesn't offer that part.
    pub(super) fn menu_route(&mut self, to: &str) -> bool {
        let Some(name) = to.strip_prefix("native:") else { return false };
        let Some(row) = catalogue().settings_menu.rows().find(|row| row.native == name) else { return false };
        if row.path.is_empty() {
            return false;
        }
        if self.tv && !row.part.is_empty() && tv_part_level(&row.part) == TvLevel::DesktopOnly {
            let title = catalogue().tv_levels.part(&row.part).map_or(&row.title, |part| &part.title);
            self.tv_part = Some((title.clone(), row.path.clone()));
        } else {
            self.go(&row.path);
        }
        true
    }

    /// A page of the settings menu this app has no screen of its own for: the server's web page for it, in the app, or
    /// the card where a television doesn't offer it.
    pub(super) fn server_route(&mut self, to: &str) -> bool {
        let path = |address: &str| address.split(['?', '#']).next().unwrap_or_default().to_owned();
        let asked = path(to);
        let in_menu = || catalogue().settings_menu.rows().any(|row| path(&row.path) == asked);
        if !asked.starts_with("/settings/") && !in_menu() {
            return false;
        }
        match tv_screen_for(to) {
            Some(screen) if self.tv && screen.level == TvLevel::DesktopOnly => {
                self.tv_part = Some((screen.title.clone(), to.to_owned()));
            }
            _ => self.open_web(to),
        }
        true
    }

    /// The card that stands in for such a page.
    pub(super) fn withheld_scene(&self, viewport: &Viewport, text: &mut witty_paint::Text) -> Option<Scene> {
        let (title, route) = self.withheld()?;
        let server = self.api.as_ref()?.server().trim_end_matches('/');
        let address = format!("{server}{route}");
        let computer = self.tv_mode();
        let card = television::Card { title, address: &address, computer, note: note(computer) };
        Some(screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            television::card(viewport, theme, text, &card)
        }))
    }
}
