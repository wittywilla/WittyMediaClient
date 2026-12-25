//! The choice of language: the first screen of a new install, and what the globe leads to from any page before
//! sign-in.

use witty_scene::{NodeId, Scene};
use witty_shell::{App, Ask, Viewport};
use witty_paint::Text;

use super::{Client, HERE, Screen};
use crate::screens::{self, language};
use crate::words;

/// Kept on the device once Continue was pressed: the question isn't asked again.
const ASKED: &str = "languageAsked";

#[derive(Default)]
pub(super) struct Choosing {
    typed: String,
    /// The page the globe was pressed on, gone back to after. `None` on a new install's first screen.
    from: Option<Screen>,
}

impl Choosing {
    pub(super) fn goes_back(&self) -> bool {
        self.from.is_some()
    }
}

impl Client {
    /// Whether nothing about the language was decided on this device yet.
    pub(super) fn asks_language(&self) -> bool {
        self.folder.is_some() && self.prefs.language.is_none() && self.here.get(HERE, ASKED).is_none()
    }

    /// Whether the page on the screen is one from before sign-in, which has the globe.
    pub(super) fn globe_shown(&self) -> bool {
        !self.keys_sheet
            && !self.cards.showing()
            && match &self.screen {
                Screen::Servers(_)
                | Screen::Connect { .. }
                | Screen::Code { .. }
                | Screen::Pair(_)
                | Screen::Status(_)
                | Screen::Trust(_)
                | Screen::Enter(_)
                | Screen::Scan(_) => true,
                Screen::Who { switching, .. } => !switching,
                Screen::Secret(asking) => !asking.switching,
                Screen::Message(_) => self.api.is_none(),
                _ => false,
            }
    }

    /// Back from the choice to where the globe was pressed. `false` on the first screen, which has nothing before it.
    pub(super) fn language_back(&mut self) -> bool {
        let Screen::Language(choosing) = &mut self.screen else { return false };
        let Some(from) = choosing.from.take() else { return false };
        self.screen = from;
        true
    }

    pub(super) fn language_pressed(&mut self, name: &str, ask: &mut Ask) {
        if name == language::GLOBE {
            if self.globe_shown() {
                let from = std::mem::replace(&mut self.screen, Screen::Loading);
                self.screen = Screen::Language(Box::new(Choosing { typed: String::new(), from: Some(from) }));
            }
        } else if let Some(tag) = name.strip_prefix(language::CHOICE) {
            // The device's own language is kept as following the device.
            let chosen = (tag != words::spoken(None).tag).then(|| tag.to_owned());
            let mut prefs = self.prefs.clone();
            prefs.language = chosen;
            self.keep_prefs(prefs, ask);
            ask.focus(NodeId::of(language::DONE));
        } else if name == language::DONE {
            self.language_done();
        }
    }

    fn language_done(&mut self) {
        if !matches!(self.screen, Screen::Language(_)) {
            return;
        }
        self.here.set(self.folder.as_deref(), HERE, ASKED, true.into());
        if !self.language_back() {
            self.choose_server();
        }
    }

    /// Presses Continue on the first screen, as a test that starts further on does.
    #[doc(hidden)]
    pub fn keep_language(&mut self) {
        self.language_done();
    }

    pub(super) fn language_typing(&mut self, field: NodeId, words: Option<&str>) -> bool {
        let Screen::Language(choosing) = &mut self.screen else { return false };
        if field != NodeId::of(language::FIND) {
            return false;
        }
        match words {
            Some(words) if choosing.typed.len() + words.len() <= 100 => {
                choosing.typed.extend(words.chars().filter(|char| !char.is_control()));
            }
            Some(_) => {}
            None => drop(choosing.typed.pop()),
        }
        true
    }

    pub(super) fn language_scene(&self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let Screen::Language(choosing) = &self.screen else { unreachable!("only the choice of language comes here") };
        let scrolled = before.filter(|before| before.id == NodeId::of("Language"));
        let view = language::Languages {
            chosen: words::spoken(self.prefs.language.as_deref()).tag,
            typed: &choosing.typed,
            scrolled: scrolled.and_then(|before| before.scrollers.first()).map(|list| list.offset),
        };
        let device = words::device();
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            language::languages(viewport, theme, text, &view, &device)
        })
    }

    /// On a page before sign-in, the page drawn under the globe, with the globe over its corner. `None` where
    /// there is no globe, and while the page under it is being drawn.
    pub(super) fn globed(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Option<Scene> {
        if self.globing || !self.globe_shown() {
            return None;
        }
        let at = Viewport { comfort: self.prefs.comfort(viewport.comfort), ..*viewport };
        let mut under = *viewport;
        under.insets.top = screens::safe(&at).insets.top + language::globe_room(&at);
        self.globing = true;
        let mut scene = self.scene(&under, before, text);
        self.globing = false;
        let theme = screens::comfortable(&at.comfort, &self.theme);
        language::globe(&mut scene, &at, &theme, text, self.prefs.language.as_deref());
        Some(scene)
    }
}
