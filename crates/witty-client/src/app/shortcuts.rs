//! What a keyboard does from anywhere on the pages, beside the television's own keys, and the menu of a title that
//! was found: a card of a page has the page's menu, and a result of a search is drawn by the app.

use witty_paint::Text;
use witty_scene::{Action, NodeId, Scene};
use witty_shell::{Ask, Event, Key, Viewport};

use super::{Client, Screen};
use crate::screens;
use crate::settings_screens::{self, Show};
use crate::screens::search as drawn;
use crate::search::{Group, Hit, Search, View};

/// The title of the list of keys, which is also its scene's name.
pub(super) const KEYS_TITLE: &str = "Keyboard shortcuts";

impl Client {
    /// `?` shows the list of keys, on a page, a search and where a server is chosen, and `?` or Back puts it away.
    /// The player has a list of its own. While it is up it takes every key; the arrows still move and scroll it.
    pub(super) fn keys_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let asked = matches!(event, Event::Key { key: Key::Char('?'), ctrl: false, alt: false, .. });
        if !self.keys_sheet {
            let here = matches!(self.screen, Screen::Page | Screen::Search | Screen::Servers(_) | Screen::Preferences(_));
            if !asked || !here || self.in_field || self.page_asks() || self.tv_over() {
                return false;
            }
            self.keys_sheet = true;
        } else if asked || *event == Event::Back {
            self.keys_sheet = false;
        } else {
            // A file that is dropped or handed over is still opened.
            if matches!(event, Event::FilesDropped(_) | Event::FilesOpened(_)) {
                self.keys_sheet = false;
                ask.refresh();
            }
            return false;
        }
        ask.refresh();
        true
    }

    pub(super) fn keys_scene(&self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let before = before.filter(|scene| scene.id == NodeId::of(KEYS_TITLE));
        let items = crate::keys_page::items();
        let show = Show {
            title: KEYS_TITLE,
            items: &items,
            note: None,
            busy: false,
            scrolled: before.and_then(|scene| scene.scrollers.first()).map(|list| list.offset),
            fresh: before.is_none(),
            names: &self.page_theme,
            over: "",
            leaving: "Back",
        };
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(viewport, theme, text, &show)
        })
    }

    /// `/` searches, and Ctrl or Cmd with a number goes to that place of the menu. Never while a field is typed in,
    /// or under what the page asks. `false` when the key is neither.
    pub(super) fn go_key(&mut self, key: &Key, ctrl: bool, ask: &mut Ask) -> bool {
        if self.in_field || self.page_asks() || !matches!(self.screen, Screen::Page | Screen::Search) {
            return false;
        }
        match (key, ctrl) {
            (Key::Char('/'), false) if matches!(self.screen, Screen::Page) => self.go("/search"),
            (Key::Char(digit @ '1'..='9'), true) => {
                let at = usize::from(*digit as u8 - b'1');
                let Some(tab) = self.tabs().into_iter().nth(at) else { return false };
                self.go_to_tab(&tab, ask);
            }
            _ => return false,
        }
        true
    }

    /// The result of a search that a node is, while the results are on the screen.
    fn hit_at(&mut self, node: NodeId) -> Option<&Hit> {
        let search = self.search_shown()?;
        let View::Found(found) = search.view() else { return None };
        found.hits.iter().find(|hit| drawn::hit_id(&hit.id) == node)
    }

    /// Whether OK held down on a node asks what can be done with a result.
    pub(super) fn hit_offers(&self, node: NodeId) -> bool {
        if self.tv_over() || !matches!(self.screen, Screen::Search) {
            return false;
        }
        let Some(View::Found(found)) = self.search_at_top().map(Search::view) else { return false };
        found.hits.iter().any(|hit| drawn::hit_id(&hit.id) == node)
    }

    /// What can be done with a result was asked for. The server lists only what the profile may see, and answers for
    /// each command. `false` when the node is no result.
    pub(super) fn hit_menu(&mut self, node: NodeId) -> bool {
        let Some(hit) = self.hit_at(node) else { return false };
        let (title, lines) = (hit.title.clone(), lines(hit));
        self.open_list(title, lines);
        true
    }
}

/// Apple's keyboards go back with Command and [ or a full stop, and many an iPad's has no Escape. Elsewhere every key
/// stays what it is.
pub(super) fn back_of(event: Event) -> Event {
    match event {
        Event::Key { key: Key::Char('[' | '.'), ctrl: true, shift: false, alt: false } if cfg!(target_vendor = "apple") => {
            Event::Back
        }
        event => event,
    }
}

/// The lines of a result's menu, by what it is: a show is not played itself, and only what is watched is marked.
fn lines(hit: &Hit) -> Vec<(String, Action)> {
    let item = hit.id.clone();
    let plays = matches!(hit.group, Group::Films | Group::Discs | Group::Videos);
    let command = |op: &str| Action::Command {
        op: op.to_owned(),
        item: item.clone(),
        section: String::new(),
        params: String::new(),
        confirm: String::new(),
    };
    let play = |resume| Action::Play { item: item.clone(), resume, queue: Vec::new(), start: None };
    let mut lines = vec![("Open".to_owned(), Action::Navigate(format!("/item/{item}")))];
    if plays {
        lines.push(("Play".to_owned(), play(true)));
        lines.push(("Play from the start".to_owned(), play(false)));
    }
    if plays || hit.group == Group::Shows {
        lines.push(("Add to Watch later".to_owned(), command("watchLater.add")));
    }
    if plays && item.bytes().all(|byte| byte.is_ascii_digit()) {
        lines.push(("Mark as watched".to_owned(), command("watched.set")));
        lines.push(("Mark as not watched".to_owned(), command("watched.clear")));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_shell::App;

    fn client() -> Client {
        Client::new(&witty_shell::Waker::new(|| {}), Err("no movie plays in this test".into()), None)
    }

    #[test]
    fn command_and_bracket_or_full_stop_go_back_on_apples_keyboards() {
        for letter in ['[', '.'] {
            let mut client = client();
            client.keys_sheet = true;
            client.event(Event::Key { key: Key::Char(letter), ctrl: true, shift: false, alt: false }, &mut Ask::default());
            assert_eq!(client.keys_sheet, !cfg!(target_vendor = "apple"), "{letter}");
        }
    }

    #[test]
    fn menu_stays_in_the_app_while_a_part_of_the_first_page_shows() {
        let mut client = client();
        client.tv_part = Some(("Part".into(), "/part".into()));
        assert!(client.goes_back());
    }
}
