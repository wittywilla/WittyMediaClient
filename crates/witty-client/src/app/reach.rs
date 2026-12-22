//! Getting about with keys alone: the regions F6 goes between, long lists where a letter jumps, and what is made of a
//! scene for it (the theme's weights, and on a page that is only shown its headings as places to go).

use witty_scene::{Focus, NodeId, Role, Scene};
use witty_shell::{Ask, Hand, Viewport};

use super::{Client, Screen};
use crate::screens;

/// The regions, as F6 goes round them.
const MENU: usize = 0;
const PAGE: usize = 1;
const TOOLS: usize = 2;
const BAR: usize = 3;
const NAMES: [&str; 4] = ["Menu", "Page", "Page tools", "Player bar"];
/// How many places make a list long enough for letters.
const LONG: usize = 12;

#[derive(Default)]
pub(super) struct About {
    /// Every place focus can be on the screen, in reading order, with its region.
    stops: Vec<(NodeId, usize)>,
    /// Where focus was last in the page.
    stage: Option<NodeId>,
    /// What is in a long list, with the list and the first letter of what it says.
    lists: Vec<(NodeId, usize, char)>,
}

fn first_letter(words: &str) -> Option<char> {
    words.chars().find(|c| c.is_alphanumeric()).and_then(|c| c.to_lowercase().next())
}

impl Client {
    /// The screen as it is driven: [`Client::dressed`], and then what arrows go by.
    pub(super) fn reached(
        &mut self,
        scene: Scene,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut witty_paint::Text,
    ) -> Scene {
        let mut scene = self.dressed(scene, viewport, before, text);
        scene.weights = self.finish.nav;
        if self.shown_only() && matches!(self.screen, Screen::Page) && !self.tv_over() {
            // Nothing on it can be used, so its sections are what arrows go between, and the page follows.
            for (at, node) in scene.nodes.iter_mut().enumerate() {
                let heading = node.access.as_ref().is_some_and(|access| access.role == Role::Heading);
                if heading && node.focus.is_none() && node.scroller == Some(0) {
                    node.focus = Some(Focus { order: 200_000 + at as u32, group: None });
                }
            }
        }
        self.places(&scene);
        scene
    }

    fn places(&mut self, scene: &Scene) {
        let mut stops: Vec<_> = scene.nodes.iter().filter_map(|node| Some((node.focus.as_ref()?.order, node))).collect();
        stops.sort_by_key(|(order, _)| *order);
        let region = |id: NodeId| {
            if self.chrome.as_ref().is_some_and(|chrome| chrome.stop_of(id).is_some()) {
                MENU
            } else if self.bar_nodes.contains(&id) {
                BAR
            } else if matches!(self.screen, Screen::Page) && self.page().is_some_and(|page| page.in_dock(id)) {
                TOOLS
            } else {
                PAGE
            }
        };
        let all = stops.iter().map(|(_, node)| (node.id, region(node.id))).collect();
        let mut counts = vec![0usize; scene.scrollers.len()];
        for scroller in stops.iter().filter_map(|(_, node)| node.scroller) {
            if let Some(count) = counts.get_mut(scroller) {
                *count += 1;
            }
        }
        let lists = stops
            .iter()
            .filter_map(|(_, node)| {
                let list = node.scroller.filter(|at| counts.get(*at).is_some_and(|count| *count >= LONG))?;
                Some((node.id, list, first_letter(&node.access.as_ref()?.label)?))
            })
            .collect();
        let about = &mut self.television.about;
        (about.stops, about.lists) = (all, lists);
    }

    fn region_of(&self, id: NodeId) -> Option<usize> {
        self.television.about.stops.iter().find(|(each, _)| *each == id).map(|(_, region)| *region)
    }

    /// Where focus comes into a region.
    fn region_entry(&self, region: usize) -> Option<NodeId> {
        let about = &self.television.about;
        let there = |id: &NodeId| self.region_of(*id) == Some(region);
        let kept = about.stage.filter(there);
        kept.or_else(|| about.stops.iter().find(|(_, each)| *each == region).map(|(id, _)| *id))
    }

    /// F6, and with Shift the other way: the next region of the screen that has somewhere to go.
    pub(super) fn next_region(&mut self, back: bool, ask: &mut Ask) -> bool {
        let at = self.remote.focus.and_then(|id| self.region_of(id)).unwrap_or(PAGE);
        for step in 1..NAMES.len() {
            let region = (at + if back { NAMES.len() - step } else { step }) % NAMES.len();
            if let Some(id) = self.region_entry(region) {
                ask.focus(id);
                ask.announce(NAMES[region]);
                return true;
            }
        }
        false
    }

    pub(super) fn reach_focused(&mut self, id: NodeId) {
        if self.region_of(id) == Some(PAGE) {
            self.television.about.stage = Some(id);
        }
    }

    /// Back, by keys, from the page's tools goes to the page, and on a desk from the menu too.
    pub(super) fn back_to_stage(&mut self, ask: &mut Ask) -> bool {
        let keys = self.tv || self.tv_hand_now() == Hand::Keyboard;
        if !keys || !matches!(self.screen, Screen::Page) || self.page_asks() {
            return false;
        }
        let region = self.remote.focus.and_then(|id| self.region_of(id));
        if !(region == Some(TOOLS) || !self.tv && region == Some(MENU)) {
            return false;
        }
        let Some(id) = self.region_entry(PAGE) else { return false };
        ask.focus(id);
        true
    }

    /// Delete on the card of a server that was used before takes it off the list, which can be undone.
    pub(super) fn delete_saved(&mut self, ask: &mut Ask) -> bool {
        let Some(id) = self.remote.focus.filter(|_| matches!(self.screen, Screen::Servers(_))) else { return false };
        let card = |at: &usize| NodeId::of(&format!("{}{at}", screens::SAVED)) == id;
        let Some(saved) = (0..self.book.list().len()).find(card).and_then(|at| self.book.list().get(at).cloned()) else {
            return false;
        };
        self.remove_servers(vec![saved]);
        ask.refresh();
        true
    }

    /// Whether a letter jumps in what has focus.
    pub(super) fn in_long_list(&self, id: NodeId) -> bool {
        if matches!(
            self.screen,
            Screen::Player | Screen::Disc | Screen::Game | Screen::Live | Screen::Reader(_) | Screen::Photo(_)
        ) || self.tv_over()
        {
            return false;
        }
        matches!(self.screen, Screen::Page) && self.page().is_some_and(|page| page.long_list(id))
            || self.television.about.lists.iter().any(|(each, ..)| *each == id)
    }

    /// Goes to what starts with a letter. `false` when focus is in no long list.
    pub(super) fn jump_letter(&mut self, letter: char, ask: &mut Ask) -> bool {
        let Some(from) = self.remote.focus.filter(|id| self.in_long_list(*id)) else { return false };
        if matches!(self.screen, Screen::Page) && self.page().is_some_and(|page| page.long_list(from)) {
            let outcomes = self.page_mut().map(|page| page.jump_to(from, letter)).unwrap_or_default();
            self.do_page(outcomes, ask);
            return true;
        }
        let lists = &self.television.about.lists;
        let Some(at) = lists.iter().position(|(id, ..)| *id == from) else { return false };
        let list = lists[at].1;
        let wanted = first_letter(&letter.to_string());
        let after = lists[at + 1..].iter().chain(&lists[..at]);
        if let Some((id, ..)) = after.into_iter().find(|(_, each, first)| *each == list && Some(*first) == wanted) {
            ask.focus(*id);
        }
        true
    }

    /// Left held at the start of a long grid: the letters to jump to.
    pub(super) fn left_held(&mut self, from: NodeId, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Page) || self.tv_over() || !self.page().is_some_and(|p| p.long_list(from)) {
            return false;
        }
        let outcomes = self.page_mut().map(|page| page.open_jump(from)).unwrap_or_default();
        self.do_page(outcomes, ask);
        ask.refresh();
        true
    }
}
