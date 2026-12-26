//! TV mode: the look of a television on a computer, for one that is connected to a TV, and what a page offers on a
//! television. A page says how much itself (`page.tv`): all of it, to be looked at only, or not at all, when a card says
//! where to go instead.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use witty_client_api::types::TvSummary;
use witty_scene::{Action, Direction, NodeId, Scene};
use witty_screens::catalogue::catalogue;
use witty_screens::{Document, Node, PropsExt, TvLevel, tv_level_of, tv_part_level, tv_screen_for};
use witty_shell::{App, Ask, Button, Event, Hand, Key, NamedKey, Viewport};

use super::{Client, Done, Screen};
use crate::prefs::Prefs;
use crate::screens::{self, Tab, television};
use crate::video::shortcuts::Command;
use crate::{settings, style};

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
pub const CHOOSES: bool = !cfg!(any(target_os = "android", any(target_os = "ios", target_os = "visionos"), target_os = "tvos", vega));

/// Whether the desktop this runs in is one for a television or a controller, as Plasma Bigscreen is.
pub fn made_for_tv() -> bool {
    let is = |name: &str, what: &str| std::env::var(name).is_ok_and(|value| value.contains(what));
    // A session of nothing but games and films, on a handheld or under a TV, says so of itself.
    CHOOSES
        && (is("PLASMA_PLATFORM", "mediacenter")
            || is("XDG_CURRENT_DESKTOP", "gamescope")
            || is("SteamTenfoot", "1")
            || is("SteamGamepadUI", "1"))
}

/// A page made for a television keeps 5% of this one free at its sides: what stands in the margins and what is as wide as
/// they leave, as the picture of a slideshow, go by the same line.
pub fn margins(document: &mut Document, viewport: &Viewport) {
    let least = screens::page_insets(viewport).left.round() as i64;
    if let Some(layout) = document.layout.as_mut().filter(|layout| layout.safe_area.left > 0) {
        layout.safe_area.left = layout.safe_area.left.max(least);
        layout.safe_area.right = layout.safe_area.right.max(least);
    }
}

/// Turns off what would change something on a page that is only shown. The note over it says so ([`Client::dressed`]).
pub fn only_shown(document: &mut Document, route: &str) {
    fn quiet(node: &mut Node) {
        if let Some(control) = node.props.get_mut("control").and_then(serde_json::Value::as_object_mut) {
            control.insert("disabled".into(), true.into());
        }
        node.children.iter_mut().for_each(quiet);
    }
    // Nobody keeps files on a television: there is nowhere to open them.
    fn no_download(node: &mut Node) {
        if let Some(actions) = node.props.get_mut("actions").and_then(serde_json::Value::as_array_mut) {
            // The server offers it as the app's own action, or as a file to fetch.
            // Nor can anything be shared from one.
            let is = |button: &serde_json::Value, at: &str| {
                matches!(button.pointer(at).and_then(serde_json::Value::as_str), Some("download" | "share"))
            };
            actions.retain(|button| !is(button, "/action/type") && !is(button, "/action/to"));
        }
        node.children.iter_mut().for_each(no_download);
    }
    no_download(&mut document.root);
    if level(document, route) == TvLevel::View {
        quiet(&mut document.root);
    }
}

/// How long the names of the keys stay after something else was taken in hand.
const LEGEND: Duration = Duration::from_secs(10);
/// How much larger what has focus is on a television.
const LIFT: f32 = 1.06;
/// The same on the app's own screens, whose rows are wide: more would lay them over what stands beside them.
pub(crate) const OWN_LIFT: f32 = 1.03;
/// Whether this app has a menu of its own where Back has nowhere left to go. Apple TV goes to its own home there.
const MENU: bool = !cfg!(target_os = "tvos");

/// What is over the screen, and takes the keys before it.
enum Over {
    /// Something to choose from, each with what it does.
    List { title: String, lines: Vec<(String, Action)> },
    /// The keyboard.
    Keys(Keys),
}

/// The keyboard on the screen, for one field.
struct Keys {
    field: NodeId,
    label: String,
    symbols: bool,
    shift: bool,
}

/// What the server said about a page that a television doesn't offer.
pub(super) struct Arrived {
    route: String,
    result: Result<TvSummary, String>,
}

impl State {
    /// The keys a page is to name, once something other than a pointer was in hand.
    pub(super) fn held_keys(&self) -> Option<witty_screens::Held> {
        use witty_screens::Held;
        Some(match self.hand {
            Hand::Pointer => return None,
            Hand::Keyboard if cfg!(vega) => Held::Remote,
            Hand::Keyboard => Held::Keyboard,
            Hand::Remote => Held::Remote,
            Hand::Pad(witty_shell::Pad::Letters) => Held::Letters,
            Hand::Pad(witty_shell::Pad::Crossed) => Held::Crossed,
            Hand::Pad(witty_shell::Pad::Shapes) => Held::Shapes,
        })
    }
}

/// What being driven by a remote or a controller keeps.
#[derive(Default)]
pub(super) struct State {
    /// `--tv` or `--no-tv`, for as long as this runs or until someone chooses.
    pub(super) forced: Option<bool>,
    over: Option<Over>,
    /// It was just opened, so focus goes to it.
    over_new: bool,
    /// Where focus is, and where it goes once what is over the screen has closed.
    focus: Option<NodeId>,
    back_to: Option<NodeId>,
    /// A page was chosen in the menu: focus goes into it when it comes.
    pub(super) enter: bool,
    /// Where focus was last on each page, not in the menu.
    pages: HashMap<NodeId, NodeId>,
    /// The tab this is in, whatever was opened from it.
    tab: Option<String>,
    /// The address that what is set now was asked for, and the answer.
    asked: Option<String>,
    /// The place whose libraries were listed because its page couldn't be had.
    listed: Option<u64>,
    summary: Option<TvSummary>,
    /// The room the note takes over the page on screen, and where that page started without it.
    pub(super) lift: f32,
    pub(super) top: f32,
    pub(super) hand: Hand,
    pub(super) about: super::reach::About,
    legend: Option<Instant>,
    /// What the field being typed in holds, and what Return does in it.
    value: String,
    does: Option<Action>,
}

/// Whether something is a button of the note over a page.
fn of_banner(id: NodeId) -> bool {
    id == NodeId::of(television::BACK) || id == NodeId::of(television::LEAVE)
}

impl Client {
    /// Whether this computer is used as a television now.
    pub(super) fn tv_mode(&self) -> bool {
        CHOOSES && self.television.forced.or(self.prefs.tv).unwrap_or_else(made_for_tv)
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

    /// Goes to the tab beside this one, if a page is on the screen. Focus stays in the menu. Nothing at either end.
    fn step_tab(&mut self, after: bool, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Page) {
            return false;
        }
        // Search and the app's own screens have no menu to go on from.
        let page = |tab: &String| super::router::resolve(&self.routes, tab).is_some_and(|target| target.page != "search");
        let tabs: Vec<String> = self.tabs().into_iter().filter(page).collect();
        let here = self.tab_now().and_then(|tab| tabs.iter().position(|each| *each == tab));
        let beside = here.and_then(|at| tabs.get(if after { at + 1 } else { at.checked_sub(1)? }));
        if let Some(tab) = beside.cloned() {
            self.go_to_tab(&tab, ask);
        }
        true
    }

    /// The places the menu goes to, in its order.
    pub(super) fn tabs(&self) -> Vec<String> {
        self.chrome.as_ref().map(|chrome| chrome.tabs().map(str::to_owned).collect()).unwrap_or_default()
    }

    /// The tab whose own page is on top of the trail. `None` on a page that was opened from one.
    fn tab_now(&self) -> Option<String> {
        self.chrome.as_ref()?.tab_of(&self.trail.last()?.route).map(str::to_owned)
    }

    /// Goes to a tab, with focus on it in the menu.
    pub(super) fn go_to_tab(&mut self, tab: &str, ask: &mut Ask) {
        self.under = None;
        self.go(tab);
        let chrome = self.chrome.as_ref();
        if let Some(stop) = chrome.and_then(|chrome| chrome.stop_for(tab).or_else(|| chrome.enter(self.focus_rect))) {
            self.focus_on(stop, ask);
        }
    }

    /// Back on a television: out of what is open, from a page to the tab it was opened from, from a tab up to the
    /// menu, along the menu to the first tab, and there it asks what to do. `None` leaves it to [`Client::back`].
    fn tv_back(&mut self, ask: &mut Ask) -> Option<()> {
        if !self.tv || !matches!(self.screen, Screen::Page) || self.withheld().is_some() {
            return None;
        }
        // A page that the settings opened goes back to them.
        if self.under.is_some() && !self.chrome.as_ref().is_some_and(witty_page::Chrome::list_open) {
            return None;
        }
        // What a page asks in a card closes first.
        if self.page().is_some_and(witty_page::Page::options_open) || self.page_asks() {
            return None;
        }
        if self.chrome.as_mut()?.close_list() {
            return Some(());
        }
        let first = self.tabs().into_iter().next()?;
        let Some(tab) = self.tab_now() else {
            // Opened from a tab: the page before, or without one the tab it belongs to.
            if self.trail.len() <= 1 {
                let to = self.television.tab.clone().unwrap_or(first);
                self.go_to_tab(&to, ask);
                return Some(());
            }
            return None;
        };
        if let Some(stop) = self.to_menu() {
            if let Some(page) = self.trail.iter_mut().rev().find_map(|entry| entry.page.as_deref_mut()) {
                page.to_top();
            }
            let stop = self.chrome.as_ref().and_then(|chrome| chrome.stop_for(&tab)).unwrap_or(stop);
            self.focus_on(stop, ask);
            return Some(());
        }
        if tab != first {
            self.go_to_tab(&first, ask);
            return Some(());
        }
        MENU.then(|| self.open_tv_menu())
    }

    /// The menu for where Back has nowhere left to go.
    fn open_tv_menu(&mut self) {
        let line = |words: &str, name: &'static str| (words.to_owned(), Action::App(name));
        let mut lines = vec![
            line("Back to WittyMediaClient", television::CLOSE_LIST),
            line("Change server", television::CHANGE),
            line("Manage servers", television::SERVERS),
        ];
        if self.api.is_some() {
            lines.push(line("Away from home", television::AWAY));
        }
        // Where the server can be reached from away, that is stopped or taken up again from here.
        if let Some(on) = self.away_on() {
            let words = if on { "Stop connecting away from home" } else { "Connect again away from home" };
            lines.push(line(words, television::AWAY_TURN));
        }
        if self.tv_mode() {
            lines.push(line("Leave TV mode", television::LEAVE));
        }
        lines.push(line("Quit WittyMediaClient", television::QUIT));
        self.open_list("WittyMediaClient".to_owned(), lines);
    }

    pub(super) fn open_list(&mut self, title: String, lines: Vec<(String, Action)>) {
        self.open_over(Over::List { title, lines });
    }

    fn open_over(&mut self, over: Over) {
        if self.television.over.is_none() {
            self.television.back_to = self.television.focus;
        }
        (self.television.over, self.television.over_new) = (Some(over), true);
    }

    /// Whether something is over the screen, which has the keys to itself.
    pub(super) fn tv_over(&self) -> bool {
        self.television.over.is_some()
    }

    /// Whether Back does something here, where that is for this to say.
    pub(super) fn tv_goes_back(&self) -> bool {
        if self.tv_over() || self.tv && MENU {
            return true;
        }
        let Some(chrome) = self.chrome.as_ref().filter(|_| matches!(self.screen, Screen::Page)) else {
            return false;
        };
        chrome.list_open() || self.tv && self.tab_now().is_none_or(|tab| chrome.tabs().next() != Some(tab.as_str()))
    }

    /// A television's Play/Pause on a title card plays the title. `false` when there is no such card with focus.
    pub(super) fn play_card(&mut self, ask: &mut Ask) -> bool {
        let Some(action) = self.playable() else { return false };
        self.act(action, ask);
        true
    }

    /// How what has focus on a television's page is played without opening it.
    fn playable(&self) -> Option<Action> {
        if !self.tv || !matches!(self.screen, Screen::Page) || self.page_asks() {
            return None;
        }
        self.page_focus.and_then(|id| self.page()?.node_at(id)).and_then(card_play)
    }

    /// What can be done with something of the page besides pressing it.
    fn offered(&self, id: NodeId) -> Vec<(String, Action)> {
        let Some(node) = self.page().and_then(|page| page.node_at(id)) else { return Vec::new() };
        if node.component == "DetailHeader" {
            return Vec::new();
        }
        let section = self.page().map(|page| page.section_of(&node.id)).unwrap_or_default();
        let read = |button: &serde_json::Value| {
            let label = button.get("label")?.as_str()?.to_owned();
            let does = serde_json::from_value::<witty_screens::Action>(button.get("action")?.clone()).ok()?;
            Some((label, witty_page::action(&does, &section)?))
        };
        let buttons = node.props.get("actions").and_then(serde_json::Value::as_array);
        buttons.into_iter().flatten().filter_map(read).collect()
    }

    /// Whether OK held down on something asks what can be done with it.
    pub(super) fn tv_offers(&self, id: NodeId) -> bool {
        if self.tv_over() {
            return false;
        }
        // A card has the page's own menu, and a programme of a guide a page of what can be done with it.
        let page_has = || {
            self.page().is_some_and(|page| {
                page.node_at(id).is_some_and(|node| node.component == "Card")
                    || page.grid_slot(id).is_some_and(|slot| !slot.actions.is_empty())
            })
        };
        matches!(self.screen, Screen::Servers(_)) || !self.offered(id).is_empty() || page_has()
    }

    /// Something else was taken in hand.
    pub(super) fn tv_hand(&mut self, hand: Hand) -> bool {
        self.television.hand = hand;
        // Vega's remote is heard as keys.
        if hand == Hand::Keyboard && !cfg!(vega) {
            crate::keys_page::typed();
        }
        let shows = self.tv || matches!(hand, Hand::Pad(_));
        let had = self.television.legend.take().is_some();
        if shows && !television::legend_of(hand).is_empty() {
            self.television.legend = Some(Instant::now() + LEGEND);
            return true;
        }
        had
    }

    /// What was used last.
    pub(super) fn tv_hand_now(&self) -> Hand {
        self.television.hand
    }

    /// An event for what is over the screen, or for getting something there. `false` leaves it to the screen.
    pub(super) fn tv_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let taken = match event {
            Event::Back if self.tv_over() => {
                // A list of places that was closed led nowhere: focus stays where it was.
                self.television.enter = false;
                self.close_over();
                true
            }
            // A list of the menu's closes first, on every device.
            Event::Back if !self.tv && matches!(self.screen, Screen::Page) => {
                self.chrome.as_mut().is_some_and(witty_page::Chrome::close_list) || self.back_to_stage(ask)
            }
            Event::Back => self.back_to_stage(ask) || self.tv_back(ask).is_some(),
            Event::Key { key: Key::Named(NamedKey::Delete), ctrl: false, .. } => self.delete_saved(ask),
            Event::Key { key: Key::Named(NamedKey::F6), ctrl: false, shift, alt: false } => {
                self.next_region(*shift, ask)
            }
            Event::Typing(field) => self.open_keys(*field),
            Event::Button(button) if self.tv_over() => {
                if matches!(self.television.over, Some(Over::Keys(_))) {
                    match button {
                        Button::Options => self.tv_key(television::ERASE, ask),
                        Button::Search => self.tv_key(television::SPACE, ask),
                        Button::Menu => self.tv_key(television::DONE, ask),
                        Button::LeftBumper => self.tv_key(television::SHIFT, ask),
                        Button::RightBumper => self.tv_key(television::SYMBOLS, ask),
                        _ => {}
                    }
                }
                true
            }
            // Beneath a list nothing is arranged, played or typed.
            Event::Key { .. } | Event::Customise | Event::Context(_) | Event::Remove(_) if self.tv_over() => true,
            Event::Context(node) => {
                let lines = self.offered(*node);
                if lines.is_empty() {
                    return false;
                }
                let named = self.page().and_then(|page| page.node_at(*node)?.props.get("title")?.as_str());
                let title = named.filter(|title| !title.is_empty()).unwrap_or("Options").to_owned();
                self.open_list(title, lines);
                true
            }
            Event::Key { key, ctrl, shift: false, alt: false } => self.shortcut(key, *ctrl, ask),
            _ => false,
        };
        if taken {
            ask.refresh();
        }
        taken
    }

    /// The keys that go about the app from anywhere on its pages.
    fn shortcut(&mut self, key: &Key, ctrl: bool, ask: &mut Ask) -> bool {
        if let (Key::Char(letter), false) = (key, ctrl)
            && letter.is_alphanumeric()
            && self.jump_letter(*letter, ask)
        {
            return true;
        }
        if !matches!(self.screen, Screen::Page | Screen::Search) {
            return false;
        }
        match (key, ctrl) {
            (Key::Char('k' | 'f'), true) if !self.in_field => {
                if !matches!(self.screen, Screen::Search) {
                    self.go("/search");
                }
            }
            (Key::Char('['), true) if cfg!(any(target_os = "macos", target_os = "ios", target_os = "visionos")) => {
                if self.tv_back(ask).is_none() {
                    self.back();
                }
            }
            (Key::Char('['), true) => return self.step_tab(false, ask),
            (Key::Char(']'), true) => return self.step_tab(true, ask),
            (Key::Char('.'), false) if matches!(self.screen, Screen::Page) => {
                return self.chrome.as_mut().is_some_and(witty_page::Chrome::toggle_rail);
            }
            _ => return false,
        }
        true
    }

    /// Opens the keyboard for a field, which has to be on the screen. Search has its own beside what it finds.
    fn open_keys(&mut self, field: NodeId) -> bool {
        if matches!(self.screen, Screen::Search) {
            self.search_by_buttons();
            return true;
        }
        if field == NodeId::of(screens::reaching::BOXES) {
            return false;
        }
        self.open_over(Over::Keys(Keys { field, label: String::new(), symbols: false, shift: false }));
        true
    }

    /// The field that typing goes to while the keyboard is on the screen.
    pub(super) fn tv_types_into(&self) -> Option<NodeId> {
        match &self.television.over {
            Some(Over::Keys(keys)) => Some(keys.field),
            _ => None,
        }
    }

    fn close_over(&mut self) {
        self.television.over = None;
    }

    /// A key of the keyboard on the screen.
    fn tv_key(&mut self, name: &str, ask: &mut Ask) {
        let Some(Over::Keys(keys)) = &mut self.television.over else { return };
        let field = keys.field;
        let words = match name {
            television::SHIFT => {
                keys.shift = !keys.shift;
                return;
            }
            television::SYMBOLS => {
                keys.symbols = !keys.symbols;
                return;
            }
            television::SYSTEM => return ask.keyboard(),
            television::ERASE => {
                self.event(Event::Erase(field), ask);
                return;
            }
            television::DONE => {
                self.close_over();
                // As Return in the field: on to the next, or what the last one is for.
                if let Some(does) = self.television.does.take() {
                    self.act(does, ask);
                }
                self.television.back_to = ask.focusing().or(Some(field));
                return;
            }
            television::SPACE => " ".to_owned(),
            name => {
                let at = screens::numbered_by(name, television::KEY);
                let Some(letter) = at.and_then(|at| television::letter(at, keys.symbols, keys.shift)) else { return };
                // One capital at a time, as most are.
                keys.shift = false;
                letter.to_string()
            }
        };
        self.event(Event::Type(field, words), ask);
    }

    /// Something of what is over the screen was pressed. `false` when it is of the screen.
    pub(super) fn tv_act(&mut self, action: &Action, ask: &mut Ask) -> bool {
        let Action::App(name) = action else { return false };
        match *name {
            television::CLOSE_LIST => self.close_over(),
            television::AWAY => {
                self.close_over();
                self.go("native:away");
            }
            television::AWAY_TURN => {
                self.close_over();
                self.away_toggle();
            }
            television::CHANGE | television::SERVERS => {
                self.close_over();
                self.choose_server();
            }
            television::QUIT => {
                self.close_over();
                self.save();
                ask.quit();
            }
            name if name.starts_with(television::PICK) => {
                let at = screens::numbered_by(name, television::PICK).unwrap_or(usize::MAX);
                let Some(Over::List { lines, .. }) = &mut self.television.over else { return true };
                if at >= lines.len() {
                    return true;
                }
                let (_, does) = lines.swap_remove(at);
                self.close_over();
                self.act(does, ask);
            }
            name if name.starts_with(television::KEY) || name.starts_with("tv/keys/") => {
                self.tv_key(name, ask);
            }
            _ => return false,
        }
        ask.refresh();
        true
    }

    /// Routes that are something else on a television, or that the server has no page for. `false` for the rest.
    pub(super) fn tv_go(&mut self, to: &str) -> bool {
        let (path, _) = to.split_once(['?', '#']).unwrap_or((to, ""));
        let other = match path {
            "/settings/people" => "/settings/users",
            "/settings/port" => "/settings/network",
            "/settings/restore" => "/settings/backup",
            "/you" => {
                self.open_preferences();
                return true;
            }
            "/more" => return self.list_places(),
            _ => return false,
        };
        self.go(other);
        true
    }

    /// The page of libraries couldn't be had: the libraries of the menu are listed instead, once.
    fn list_libraries(&mut self) {
        let failed = self.trail.last().filter(|top| matches!(self.screen, Screen::Failed) && top.route == "/libraries");
        let Some(id) = failed.map(|top| top.id).filter(|id| self.television.listed != Some(*id)) else { return };
        let Some(chrome) = &self.chrome else { return };
        let libraries = chrome.menu().items.iter().filter(|entry| entry.route.starts_with("/library/"));
        let lines: Vec<_> =
            libraries.map(|entry| (entry.label.clone(), Action::Navigate(entry.route.clone()))).collect();
        if !lines.is_empty() {
            self.television.listed = Some(id);
            self.open_list("Libraries".to_owned(), lines);
        }
    }

    /// The menu's places as a list, for a server that draws no page of them. `false` without a menu.
    fn list_places(&mut self) -> bool {
        let Some(chrome) = &self.chrome else { return false };
        let entries = chrome.menu().items.iter().filter(|entry| !entry.route.is_empty() && entry.route != "/more");
        let lines: Vec<_> =
            entries.map(|entry| (entry.label.clone(), Action::Navigate(entry.route.clone()))).collect();
        if lines.is_empty() {
            return false;
        }
        self.open_list("More".to_owned(), lines);
        true
    }

    /// Before a screen is made: whether a note goes over the page, and what is set on one that isn't offered.
    pub(super) fn tv_prepare(&mut self, viewport: &Viewport) {
        let shown = self.shown_only();
        self.television.lift = if shown { television::banner_height(viewport) } else { 0.0 };
        let top = || self.trail.iter().rev().find(|entry| entry.page.is_some()).map(|entry| entry.route.clone());
        let route = self.withheld().map(|(_, route)| route.to_owned()).or_else(|| shown.then(top).flatten());
        if route == self.television.asked {
            return;
        }
        (self.television.asked, self.television.summary) = (route.clone(), None);
        if let (Some(route), Some(api)) = (route, self.api.clone()) {
            let id = tv_screen_for(&route).map(|screen| screen.summary.clone()).filter(|id| !id.is_empty());
            self.work.start(move || {
                let result = api.tv_summary(id.as_deref().unwrap_or("none"));
                Done::Television(Box::new(Arrived { route, result }))
            });
        }
    }

    pub(super) fn tv_arrived(&mut self, arrived: Arrived, ask: &mut Ask) {
        if self.television.asked.as_ref() != Some(&arrived.route) {
            return;
        }
        match arrived.result {
            Ok(summary) => self.television.summary = Some(summary),
            Err(error) => log::warn!("What is set on {} isn't known: {error}", arrived.route),
        }
        ask.refresh();
    }

    /// Where another device opens a page of this server: at home, when this one reaches it as itself.
    fn tv_address(&self, route: &str) -> String {
        let server = self.api.as_ref().map(|api| api.server().trim_end_matches('/')).unwrap_or_default();
        let host = super::host_of(server);
        let itself = ["localhost", "127.", "[::1]"].iter().any(|name| host.starts_with(name));
        let home = self.television.summary.as_ref().and_then(|summary| summary.addresses.first());
        let server = home.filter(|_| itself).map_or(server, |home| home.trim_end_matches('/'));
        let (rest, part) = route.split_once('#').map_or((route, None), |(rest, part)| (rest, Some(part)));
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        // How this app asks for it is nothing to another.
        let kept = query.split('&').filter(|pair| {
            !pair.is_empty() && !pair.starts_with("tv=") && !pair.starts_with("client=")
        });
        let query = kept.collect::<Vec<_>>().join("&");
        let mut address = format!("{server}{path}");
        if !query.is_empty() {
            address += &format!("?{query}");
        }
        if let Some(part) = part {
            address += &format!("#{part}");
        }
        address
    }

    /// Focus moved, or was put somewhere by a new screen.
    pub(super) fn tv_focused(&mut self, scene: &Scene, id: NodeId) {
        self.television.focus = Some(id);
        let on_page = matches!(self.screen, Screen::Page) && !self.in_frame && !self.tv_over();
        if on_page && !of_banner(id) {
            // Pages come and go; only the last ones are worth remembering.
            if self.television.pages.len() > 256 {
                self.television.pages.clear();
            }
            self.television.pages.insert(scene.id, id);
        }
    }

    /// Where focus comes into a page from the menu over it: where it was, or where it starts.
    pub(super) fn tv_into(&self, scene: &Scene, direction: Direction) -> Option<NodeId> {
        if !self.tv || direction != Direction::Down {
            return None;
        }
        let there = |id: &NodeId| scene.node(*id).is_some_and(|node| node.focus.is_some());
        let started = scene.default_focus.filter(|id| self.chrome.as_ref().is_none_or(|c| c.stop_of(*id).is_none()));
        self.television.pages.get(&scene.id).copied().filter(there).or(started.filter(there))
    }

    /// Where focus goes to, from and among the buttons of the note over a page. `None` when it has no part in it.
    pub(super) fn tv_next(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        let first = NodeId::of(if self.tv_mode() { television::LEAVE } else { television::BACK });
        if self.television.lift == 0.0 || scene.node(first).is_none() {
            return None;
        }
        let rect = scene.node(from).map(|node| scene.on_screen(node).0).unwrap_or_default();
        let last = NodeId::of(television::BACK);
        if of_banner(from) {
            let found = match direction {
                Direction::Left => Some(first),
                Direction::Right => Some(last),
                Direction::Up | Direction::Previous => self.chrome.as_ref().and_then(|chrome| chrome.enter(rect)),
                Direction::Down | Direction::Next => {
                    let page = self.page().and_then(|page| page.towards(scene, rect, Direction::Down));
                    page.or_else(|| witty_scene::step(scene, Some(from), Direction::Down))
                }
            };
            return found.or(Some(from));
        }
        let in_menu = self.chrome.as_ref().is_some_and(|chrome| chrome.stop_of(from).is_some());
        match direction {
            Direction::Down if in_menu && self.tv_into(scene, direction).is_none_or(of_banner) => Some(first),
            Direction::Up if !in_menu => {
                let above = self.found_in_page(scene, from, direction).or_else(|| {
                    // The headings of a page that is only shown.
                    witty_scene::spatial::nearest(scene, from, direction, false, |node| !of_banner(node.id))
                });
                let leaves = above.is_none_or(|to| {
                    to == from || self.chrome.as_ref().is_some_and(|chrome| chrome.stop_of(to).is_some())
                });
                leaves.then_some(first)
            }
            _ => None,
        }
    }

    /// What goes over a screen once it is made, and where focus has to go on it.
    pub(super) fn dressed(
        &mut self,
        mut scene: Scene,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut witty_paint::Text,
    ) -> Scene {
        self.keep_to_the_tab();
        if self.tv {
            self.list_libraries();
            // Text as large as a television's needs more room: a screen of the app's own that has no list scrolls.
            let whole = matches!(
                self.screen,
                Screen::Page | Screen::Search | Screen::Player | Screen::Disc | Screen::Photo(_) | Screen::Module(_)
            );
            if !whole {
                scene = screens::reaching::fits(viewport, before, scene);
            }
            scene.far = true;
            television::at_a_distance(&mut scene, &self.theme);
            // Growing is movement, which some people ask to be spared.
            scene.lift = match () {
                () if viewport.comfort.reduce_motion => 1.0,
                () if matches!(self.screen, Screen::Page) => LIFT,
                () => OWN_LIFT,
            };
        }
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        if self.television.lift > 0.0 && matches!(self.screen, Screen::Page) {
            let route = self.television.asked.clone().unwrap_or_default();
            let address = self.tv_address(&route);
            let named = tv_screen_for(&route).map(|screen| screen.title.clone());
            let title = named.or_else(|| self.page().map(|page| page.document().page.title.clone()));
            let banner = television::Banner {
                title: &title.unwrap_or_default(),
                note: self.tv_note(),
                address: &address,
                computer: self.tv_mode(),
                top: self.television.top,
            };
            television::banner(&mut scene, viewport, &theme, &banner);
        }
        if self.television.enter && self.television.over.is_none() {
            match self.screen {
                Screen::Page if self.opening.is_none() => {
                    self.television.enter = false;
                    self.under = None;
                    let was = self.television.pages.get(&scene.id).copied();
                    scene.claim = was.filter(|id| scene.node(*id).is_some_and(|node| node.focus.is_some()));
                    scene.claim = scene.claim.or(scene.default_focus);
                }
                Screen::Page | Screen::Loading => {}
                _ => self.television.enter = false,
            }
        }
        // A field that went away takes its keyboard with it.
        if let Some(Over::Keys(keys)) = &mut self.television.over {
            match scene.node(keys.field).and_then(|node| node.access.as_ref().map(|access| (node, access))) {
                Some((node, access)) => {
                    self.television.does.clone_from(&node.action);
                    self.television.value = access.value.clone().unwrap_or_default();
                    keys.label.clone_from(&access.label);
                }
                None => self.television.over = None,
            }
        }
        match &self.television.over {
            Some(Over::List { title, lines }) => {
                let lines: Vec<String> = lines.iter().map(|(words, _)| words.clone()).collect();
                let before = before.filter(|_| !self.television.over_new);
                television::list(&mut scene, viewport, &theme, text, title, &lines, before);
            }
            Some(Over::Keys(keys)) => {
                let shown = television::Keys {
                    label: &keys.label,
                    value: &self.television.value,
                    symbols: keys.symbols,
                    shift: keys.shift,
                    system: witty_shell::system::has_keyboard(),
                    hint: television::keyboard_hint(self.television.hand),
                };
                television::keyboard(&mut scene, viewport, &theme, &shown);
            }
            None => {
                if let Some(id) = self.television.back_to.take()
                    && scene.node(id).is_some_and(|node| node.focus.is_some())
                {
                    scene.claim = scene.claim.or(Some(id));
                }
                let plays = matches!(self.screen, Screen::Player | Screen::Disc | Screen::Live | Screen::Photo(_) | Screen::Module(_));
                // A server's page has its hints in it.
                let told = matches!(self.screen, Screen::Page);
                // Where the layout is arranged the keys mean other things, and the strip says which for as long as it is up.
                let arranging = match &self.screen {
                    Screen::Customise(view) if view.carrying().is_some() => Some(television::Arranging::Carrying),
                    Screen::Customise(_) => Some(television::Arranging::Sections),
                    Screen::Preferences(view) if view.page == settings::Page::Style(style::Page::Regions) => {
                        Some(television::Arranging::Regions)
                    }
                    _ => None,
                };
                if let Some(what) = arranging.filter(|_| self.tv) {
                    television::arranging_legend(&mut scene, viewport, &theme, text, self.television.hand, what);
                } else if self.television.legend.is_some() && !plays && !told && self.bar_nodes.is_empty() {
                    television::legend(&mut scene, viewport, &theme, text, self.television.hand, self.playable().is_some());
                }
                return scene;
            }
        }
        if std::mem::take(&mut self.television.over_new) {
            scene.claim = scene.default_focus;
        }
        scene
    }

    /// Notes which tab this is in. On a television a tab is a new start: Back doesn't go through those before it.
    fn keep_to_the_tab(&mut self) {
        if !self.tv || self.opening.is_some() || self.under.is_some() || !matches!(self.screen, Screen::Page) {
            return;
        }
        if self.chrome.as_ref().is_some_and(witty_page::Chrome::in_world) {
            return;
        }
        if let Some(tab) = self.tab_now() {
            self.television.tab = Some(tab);
            let before = self.trail.len().saturating_sub(1);
            self.trail.drain(..before);
        }
    }

    /// When the names of the keys go.
    pub(super) const fn tv_alarm(&self) -> Option<Instant> {
        self.television.legend
    }

    pub(super) fn tv_wake(&mut self, ask: &mut Ask) {
        if self.television.legend.is_some_and(|until| until <= Instant::now()) {
            self.television.legend = None;
            ask.refresh();
        }
    }

    /// Is a television for as long as this runs, or isn't one, whatever was chosen before.
    pub fn force_tv(&mut self, on: bool) {
        self.television.forced = Some(on);
    }

    /// Whether the window opens over the whole screen, for a television.
    pub fn opens_as_tv(&self) -> bool {
        self.tv_mode()
    }

    /// A button of a game controller. `false` leaves it to the window, which pages with the triggers.
    pub(super) fn button(&mut self, button: Button, ask: &mut Ask) -> bool {
        if matches!(self.screen, Screen::Player) && self.film.is_some() {
            let command = match button {
                Button::LeftBumper => Command::Back,
                Button::RightBumper => Command::Forward,
                Button::LeftTrigger => Command::PreviousScene,
                Button::RightTrigger => Command::NextScene,
                Button::Options | Button::Search => Command::PlayPause,
                Button::Menu => {
                    self.open_sheet(Tab::Audio);
                    return true;
                }
                Button::RightStick => return true,
            };
            return self.player_command(command, ask);
        }
        match button {
            Button::LeftBumper => self.in_frame && self.step_tab(false, ask),
            Button::RightBumper => self.in_frame && self.step_tab(true, ask),
            Button::Search if matches!(self.screen, Screen::Page) => {
                self.go("/search");
                self.search_by_buttons();
                true
            }
            Button::Options => matches!(self.screen, Screen::Page) && self.customise(),
            Button::Menu if self.tv && MENU && !matches!(self.screen, Screen::Player | Screen::Disc) => {
                self.open_tv_menu();
                true
            }
            _ => false,
        }
    }

    /// Back, with nowhere left to go: a television asks what to do. `false` leaves the app, as it does anywhere else.
    pub(super) fn back_out_of_tv(&mut self) -> bool {
        if !self.tv || !MENU {
            return false;
        }
        self.open_tv_menu();
        true
    }

    /// Stops being a television, and stays that way in a desktop made for one.
    pub(super) fn leave_tv(&mut self, ask: &mut Ask) {
        let tv = made_for_tv().then_some(false);
        self.close_over();
        if self.television.forced.take().is_some() {
            ask.fullscreen(false);
        }
        self.keep_prefs(Prefs { tv, ..self.prefs.clone() }, ask);
        ask.announce("TV mode is off.");
        ask.refresh();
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
    pub(super) fn withheld_scene(
        &self,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut witty_paint::Text,
    ) -> Option<Scene> {
        let (title, route) = self.withheld()?;
        let address = self.tv_address(route);
        let computer = self.tv_mode();
        let name = self.api.as_ref().and_then(|api| api.identity()).map(|(_, name)| name.as_str()).unwrap_or_default();
        let set = self.television.summary.as_ref().map(|summary| summary.lines.as_slice()).unwrap_or_default();
        let card = television::Card { server: name, title, set, address: &address, computer, note: note(computer) };
        let scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            television::card(viewport, theme, text, &card)
        });
        Some(screens::reaching::fits(viewport, before, scene))
    }
}

/// What the "Play" of a title card's menu does, where it has one.
fn card_play(node: &Node) -> Option<Action> {
    if node.component != "Card" {
        return None;
    }
    let item = node.props.id("playId");
    (!item.is_empty()).then(|| Action::Play { item, resume: true, queue: Vec::new(), start: None })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_card_with_something_to_play_is_played() {
        let card = |props| {
            let node = serde_json::json!({"id": "one", "type": "Card", "props": props});
            super::card_play(&serde_json::from_value(node).expect("a node"))
        };
        assert!(card(serde_json::json!({"playId": 7})).is_some());
        assert!(card(serde_json::json!({"itemId": "7"})).is_none());
    }

    #[test]
    fn a_television_is_offered_no_download() {
        let page = witty_mock_server::page("detail", "tv", "101").expect("a page");
        let mut document = witty_page::parse(&page).expect("a page");
        super::only_shown(&mut document, "/item/101");
        let said = serde_json::to_string(&document.root).expect("words");
        assert!(said.contains("\"Play\"") && !said.contains("\"Download\""), "{said}");
    }
}
