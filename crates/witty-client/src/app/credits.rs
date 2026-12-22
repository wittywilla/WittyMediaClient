//! The open-source credits in the app: opening them from the settings or the sign-in screen, searching, reading a part's
//! licence, copying it, opening its source. What they hold is `crate::credits`; how they're drawn is `credits_screens`.
//! Nothing of them is in memory until the screen is opened, and they are let go of when it's closed.

use witty_scene::{NodeId, Scene};
use witty_shell::{Ask, Viewport};

use super::{Client, Screen};
use crate::credits::Credits;
use crate::credits_screens::{self as cs, DetailView, ListView, Measured};

/// The credits screen, and the screen that is under it, which it goes back to.
pub(super) struct Open {
    back: Screen,
    credits: Credits,
    query: String,
    /// The entries the query finds, in order, as the last scene drew them, so that a press acts on what was drawn.
    shown: Vec<usize>,
    scrolled: Option<f32>,
    /// The search just changed, so the last scene's scroll isn't this list's.
    fresh: bool,
    part: Option<Part>,
}

/// A part's page.
struct Part {
    at: usize,
    paragraphs: Vec<String>,
    scrolled: Option<f32>,
    fresh: bool,
    measured: Measured,
}

impl Client {
    /// Opens the credits over what is on the screen.
    pub(super) fn open_credits(&mut self) {
        if matches!(self.screen, Screen::Credits(_)) {
            return;
        }
        match Credits::open() {
            Ok(credits) => {
                let shown = credits.search("");
                let back = std::mem::replace(&mut self.screen, Screen::Loading);
                self.screen = Screen::Credits(Box::new(Open {
                    back,
                    credits,
                    query: String::new(),
                    shown,
                    scrolled: None,
                    fresh: true,
                    part: None,
                }));
            }
            Err(why) => self.screen = Screen::Message(format!("The credits couldn't be read: {why}")),
        }
    }

    /// Goes back one step: from a part to the list, from the list to where it was opened from. `false` when the credits
    /// aren't open.
    pub(super) fn back_in_credits(&mut self) -> bool {
        let Screen::Credits(open) = &mut self.screen else { return false };
        if open.part.take().is_some() {
            return true;
        }
        let Screen::Credits(open) = std::mem::replace(&mut self.screen, Screen::Loading) else { return false };
        self.screen = open.back;
        true
    }

    /// A button of the credits, or of the sign-in screen that opens them. `true` when it was one.
    pub(super) fn credits_pressed(&mut self, name: &str, ask: &mut Ask) -> bool {
        if name == cs::OPEN {
            self.open_credits();
            return true;
        }
        let Screen::Credits(open) = &mut self.screen else { return false };
        match name {
            cs::SEARCH => {
                if let Some(first) = open.part.is_none().then(|| cs::row_name(0)).flatten() {
                    ask.focus(NodeId::of(first));
                }
            }
            cs::COPY => {
                if let Some(part) = &open.part {
                    let words = open.credits.text_of(part.at).join("\n\n");
                    ask.copy(words);
                }
            }
            cs::LINK => {
                if let Some(entry) = open.part.as_ref().and_then(|part| open.credits.entry(part.at)) {
                    ask.open_link(entry.source.clone());
                }
            }
            _ => {
                let Some(at) = cs::row_of(name).and_then(|row| open.shown.get(row).copied()) else { return false };
                open.part = Some(Part {
                    at,
                    paragraphs: open.credits.text_of(at),
                    scrolled: None,
                    fresh: true,
                    measured: Measured::default(),
                });
                let who = open.credits.entry(at).map(|entry| format!("{} {}", entry.name, entry.version));
                ask.announce(who.unwrap_or_default());
            }
        }
        true
    }

    /// Typed into the search, or its last letter taken away. `false` when it isn't the search.
    pub(super) fn typed_in_credits(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let Screen::Credits(open) = &mut self.screen else { return false };
        if id != NodeId::of(cs::SEARCH) || open.part.is_some() {
            return false;
        }
        match words {
            Some(words) => open.query.push_str(words),
            None => drop(open.query.pop()),
        }
        open.shown = open.credits.search(&open.query);
        open.scrolled = None;
        open.fresh = true;
        true
    }

    /// The credits as a scene.
    pub(super) fn credits_scene(
        &mut self,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut witty_paint::Text,
    ) -> Scene {
        let Screen::Credits(open) = &mut self.screen else { unreachable!("only asked for while the credits are open") };
        let Open { credits, query, shown, scrolled, fresh, part, .. } = &mut **open;
        if let Some(part) = part {
            let entry = credits.entry(part.at).expect("a part that was opened is there");
            // Where the text was scrolled to is only in the scene on the screen.
            let title = format!("{} {}", entry.name, entry.version);
            let fresh = std::mem::take(&mut part.fresh);
            if let Some(before) = before
                && before.id == NodeId::of(&title)
                && !fresh
            {
                part.scrolled = before.scrollers.first().map(|found| found.offset);
            }
            let view = DetailView {
                entry,
                paragraphs: &part.paragraphs,
                scrolled: part.scrolled,
                can_open: witty_shell::system::can_open(),
                can_copy: witty_shell::system::can_copy(),
            };
            return crate::screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                cs::detail(viewport, theme, text, &view, &mut part.measured)
            });
        }
        let fresh = std::mem::take(fresh);
        if let Some(before) = before
            && before.id == NodeId::of(cs::LIST)
            && !fresh
        {
            *scrolled = before.scrollers.first().map(|found| found.offset);
        }
        let view = ListView { credits, shown, query, scrolled: *scrolled };
        crate::screens::own(&viewport.comfort, &self.theme, text, |theme, text| cs::list(viewport, theme, text, &view))
    }
}
