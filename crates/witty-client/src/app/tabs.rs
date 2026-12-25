//! Each place of the main menu keeps the pages that were opened from it, so going to another and back finds them as they
//! were. And a part of a page that couldn't be had is asked for again.
//!
//! The trail holds the pages of Home at its foot and those of one other place over them. The others wait here.

use std::collections::BTreeMap;

use super::*;

/// The pages that wait, by the menu's route they were opened from.
pub type Waiting = BTreeMap<String, Vec<Entry>>;

/// How many places keep their pages. A menu has fewer.
const MOST_WAITING: usize = 12;

impl Client {
    fn tab_of(&self, route: &str) -> Option<String> {
        self.chrome.as_ref()?.tab_of(route).map(str::to_owned)
    }

    /// Where the place starts that is on top of the trail.
    fn root(&self) -> usize {
        (1..self.trail.len()).rev().find(|at| self.tab_of(&self.trail[*at].route).is_some()).unwrap_or(0)
    }

    /// Goes to a place of the menu that has pages waiting, or to the first page of the one that is open. `false` when
    /// it isn't one of those, and is opened as any page is.
    pub(super) fn to_tab(&mut self, to: &str) -> bool {
        let Some(tab) = self.tab_of(to) else { return false };
        let Some(home) = self.trail.first().map(|first| first.route.clone()) else { return false };
        let root = self.root();
        let now = self.tab_of(&self.trail[root].route);
        if now.as_ref() == Some(&tab) {
            if self.trail.len() == root + 1 {
                return true;
            }
            self.trail.truncate(root + 1);
        } else if self.tab_of(&home).as_ref() == Some(&tab) {
            // Home is under whatever else there is, as it was left.
            self.put_away(1.max(root));
        } else if let Some(mut pages) = self.waiting.remove(&tab) {
            self.put_away(1.max(root));
            for page in &mut pages {
                // Whatever happened meanwhile, they didn't hear of it.
                page.changed = page.changed.wrapping_add(1);
            }
            self.trail.append(&mut pages);
        } else {
            return false;
        }
        self.arrived_at_tab();
        true
    }

    fn arrived_at_tab(&mut self) {
        let top = self.trail.last();
        self.opening = top.filter(|top| top.page.is_none() && !top.is_search()).map(|top| top.id);
        self.let_go();
        self.settle();
        self.pull();
    }

    /// Takes the pages of the place that is over Home off the trail, and keeps them.
    fn put_away(&mut self, from: usize) {
        if from >= self.trail.len() || self.tab_of(&self.trail[from].route).is_none() {
            return;
        }
        let pages = self.trail.split_off(from);
        if let Some(tab) = self.tab_of(&pages[0].route) {
            self.waiting.insert(tab, pages);
        }
    }

    /// Puts away the place that was left, once the page of the new one is here: until then it is what is seen.
    pub(super) fn tabs_wake(&mut self) {
        if self.trail.is_empty() {
            self.waiting.clear();
            return;
        }
        if self.opening.is_some() {
            return;
        }
        while self.waiting.len() > MOST_WAITING {
            self.waiting.pop_first();
        }
        let root = self.root();
        if root < 2 || !self.trail[root].page.is_some() {
            return;
        }
        let Some(before) = (1..root).find(|at| self.tab_of(&self.trail[*at].route).is_some()) else { return };
        let top = self.trail.split_off(root);
        self.put_away(before);
        self.trail.extend(top);
    }

    /// Asks again for the items of a part of the page that couldn't be had.
    pub(super) fn section_retry(&mut self, op: &str, params: &str) -> bool {
        if op != "section.retry" {
            return false;
        }
        let url = serde_json::from_str::<serde_json::Value>(params)
            .ok()
            .and_then(|params| params.get("url")?.as_str().map(str::to_owned));
        let (Some(url), Some(api)) = (url.filter(|url| url.starts_with("/api/")), self.api.clone()) else {
            return true;
        };
        let Some(entry) = self.trail.last_mut() else { return true };
        if !entry.asked.insert(url.clone()) {
            return true;
        }
        let (id, epoch) = (entry.id, entry.epoch);
        self.toast = Some((crate::words::tr("Trying again…"), false, Instant::now() + TOAST));
        self.work.start(move || {
            let items = api.fetch(&url).and_then(|json| witty_page::parse_items(&json));
            Done::Items { id, epoch, url, result: items.map(Box::new) }
        });
        true
    }
}
