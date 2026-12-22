//! What the diagnostics screen remembers while it is open: which page, how far back it can go, what it read, and what it last
//! said. What a page holds is `pages`; what a press does is the app's (`app/diagnosing.rs`).

use std::sync::{Arc, Mutex};

use super::check::Report;
use super::logfile;
use super::{Page, SHOWN_LINES};
use crate::settings::Note;

pub struct View {
    pub page: Page,
    trail: Vec<Page>,
    /// The log, oldest first, as read when the page was opened or read again.
    pub lines: Vec<String>,
    /// Only what the connection steps wrote.
    pub connecting_only: bool,
    /// The check that is running or ran, and how many changes of it the screen has drawn.
    pub check: Option<Arc<Mutex<Report>>>,
    pub check_seen: u32,
    /// Everything the check's report says is shown.
    pub details: bool,
    /// The crash report being read, by its name, with its words.
    pub crash_text: Option<String>,
    pub note: Option<Note>,
    pub scrolled: Option<f32>,
    pub fresh: bool,
}

impl View {
    pub fn new(page: Page) -> Self {
        Self {
            page,
            trail: Vec::new(),
            lines: Vec::new(),
            connecting_only: false,
            check: None,
            check_seen: 0,
            details: false,
            crash_text: None,
            note: None,
            scrolled: None,
            fresh: true,
        }
    }

    /// Goes to a page, which can be gone back from.
    pub fn go(&mut self, page: Page) {
        if page != self.page {
            self.trail.push(std::mem::replace(&mut self.page, page));
        }
        self.settle();
    }

    /// Back to the page before, if there was one.
    pub fn back(&mut self) -> bool {
        let Some(page) = self.trail.pop() else { return false };
        self.page = page;
        self.settle();
        true
    }

    fn settle(&mut self) {
        self.note = None;
        self.scrolled = None;
        self.fresh = true;
    }

    pub fn say(&mut self, words: impl Into<String>, bad: bool) {
        self.note = Some(Note { words: words.into(), bad });
    }

    /// Reads the log again from its files.
    pub fn read_log(&mut self, app: Option<&std::path::Path>) {
        let folder = app.map(logfile::folder_of);
        let wanted = if self.connecting_only { SHOWN_LINES * 5 } else { SHOWN_LINES };
        let mut lines = folder.map(|folder| logfile::tail(&folder, wanted)).unwrap_or_default();
        if self.connecting_only {
            lines.retain(|line| line.contains("connecting"));
            let from = lines.len().saturating_sub(SHOWN_LINES);
            lines.drain(..from);
        }
        self.lines = lines;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_gone_to_and_back_from_in_order() {
        let mut view = View::new(Page::Home);
        view.go(Page::Log);
        view.go(Page::Log);
        view.go(Page::Help);
        assert!(view.back());
        assert_eq!(view.page, Page::Log);
        assert!(view.back());
        assert_eq!(view.page, Page::Home);
        assert!(!view.back());
    }

    #[test]
    fn only_the_connecting_lines_are_kept_when_asked() {
        let folder = std::env::temp_dir().join(format!("witty-diag-view-{}", std::process::id()));
        std::fs::create_dir_all(logfile::folder_of(&folder)).unwrap();
        std::fs::write(
            logfile::folder_of(&folder).join(logfile::FILE),
            "INFO witty_client::api: one\nINFO witty_client::connecting: two\nWARN x: three\n",
        )
        .unwrap();
        let mut view = View::new(Page::Log);
        view.read_log(Some(&folder));
        assert_eq!(view.lines.len(), 3);
        view.connecting_only = true;
        view.read_log(Some(&folder));
        assert_eq!(view.lines, vec!["INFO witty_client::connecting: two".to_owned()]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
