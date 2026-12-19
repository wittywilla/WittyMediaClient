//! What the app does with a module's own view: the screen that holds it, what it asks of the app, and going back.
//! The web view itself and the bridge are `crate::modview` and `witty_webview`.

use witty_webview::Person;

use super::*;
use crate::modview::{self, Context, Outcome, Want};

/// The screen of a module's view, or of a page of the server's own.
pub(super) struct Opened {
    pub title: String,
    /// The view isn't up yet: the bar says so.
    pub opening: bool,
}

impl Client {
    fn module_context(&self) -> Option<Context> {
        let (api, viewport) = (self.api.clone()?, self.viewport.as_ref()?);
        let device = match form_for(viewport) {
            FormFactor::Tv => witty_webview::Device::Tv,
            FormFactor::Phone => witty_webview::Device::Phone,
            _ if viewport.size.0.min(viewport.size.1) < 900.0 => witty_webview::Device::Tablet,
            _ => witty_webview::Device::Desktop,
        };
        let person = Person {
            id: api.account().and_then(|account| account.parse().ok()).unwrap_or(0),
            name: api.name().unwrap_or_default().to_owned(),
            profile: None,
            admin: api.admin(),
        };
        let theme = modview::look(&self.theme);
        Some(Context { api, person, device, theme, folder: self.folder.clone() })
    }

    /// Whether a window of this kind can hold a web view: a television can't, and a window the system won't put one
    /// in can't either.
    fn can_show_views(&self) -> bool {
        self.viewport.as_ref().is_some_and(|viewport| !viewport.tv) && self.modules.available()
    }

    /// What can't be shown here is said, with where it can be opened.
    fn not_here(&mut self, played: bool) {
        let tv = self.viewport.as_ref().is_some_and(|viewport| viewport.tv);
        let words = if played && !tv { modview::NOT_PLAYED_HERE } else { modview::NOT_HERE };
        self.screen = Screen::Message(words.into());
    }

    /// A route that opens a module's view, a book in its reader, or a page of the server in a web view.
    pub(super) fn module_route(&mut self, to: &str) -> bool {
        if let Some(path) = to.strip_prefix("/web/") {
            self.open_web(path);
            return true;
        }
        let Some(want) = modview::route(to) else { return false };
        self.open_module(want);
        true
    }

    fn open_module(&mut self, want: Want) {
        if !self.can_show_views() {
            return self.not_here(false);
        }
        let Some(context) = self.module_context() else { return };
        let title = if want.book.is_some() { "Reading".to_owned() } else { want.view.clone() };
        self.screen = Screen::Module(Box::new(Opened { title, opening: true }));
        self.module_open = Some(want.clone());
        self.modules.open(modview::PAGE, want, context);
    }

    /// A page the server draws itself (a web game, a web player), in the system's web view with the sign-in as a header.
    fn open_web(&mut self, path: &str) {
        if !self.can_show_views() {
            return self.not_here(true);
        }
        let Some(api) = self.api.clone() else { return };
        let Some(token) = api.token().map(|token| token.expose().to_owned()) else { return };
        let (r, g, b) = (self.theme.background.0[0], self.theme.background.0[1], self.theme.background.0[2]);
        match self.modules.open_page(modview::PAGE, api.server(), path, &token, (r, g, b, 255)) {
            Ok(()) => self.screen = Screen::Module(Box::new(Opened { title: String::new(), opening: false })),
            Err(words) => self.screen = Screen::Message(words),
        }
    }

    /// Back from a view: it is asked first, and leaves if it didn't handle it.
    pub(super) fn module_back(&mut self) -> bool {
        let opening = matches!(&self.screen, Screen::Module(opened) if opened.opening);
        if opening {
            self.leave_module();
        } else {
            self.modules.go_back(modview::PAGE, Instant::now());
        }
        true
    }

    fn leave_module(&mut self) {
        self.modules.close(modview::PAGE);
        self.settle();
    }

    /// What the views have to say, and what they ask the app to do.
    pub(super) fn modules_wake(&mut self, ask: &mut Ask) {
        if !self.modules.any() {
            return;
        }
        let Some(context) = self.module_context() else { return };
        for outcome in self.modules.pump(Instant::now(), &context) {
            match outcome {
                Outcome::Opened { title, .. } => {
                    if let Screen::Module(opened) = &mut self.screen {
                        opened.opening = false;
                        if !title.is_empty() {
                            opened.title = title;
                        }
                    }
                }
                Outcome::Failed { words, .. } => {
                    self.modules.close(modview::PAGE);
                    self.screen = Screen::Message(words);
                }
                Outcome::Closed { .. } => self.leave_module(),
                Outcome::Navigate { view, page, params, .. } => {
                    if let Some(page) = page {
                        self.leave_module();
                        self.go(&page);
                    } else if let Some(view) = view
                        && let Some(Screen::Module(_)) = Some(&self.screen)
                        && let Some(mut want) = self.module_want()
                    {
                        want.view = view;
                        want.params = params;
                        want.book = None;
                        self.open_module(want);
                    }
                }
                Outcome::Play { item: Some(item), .. } => {
                    self.leave_module();
                    self.play(item, false, None);
                }
                Outcome::Play { .. } | Outcome::Resize { .. } => {}
                Outcome::Notify { text, tone } => {
                    ask.announce(text.clone());
                    self.toast = Some((text, matches!(tone.as_str(), "warning" | "error"), Instant::now() + TOAST));
                }
            }
            ask.refresh();
        }
    }

    /// The module the view on screen belongs to, for a view that opens another of its module.
    fn module_want(&self) -> Option<Want> {
        self.module_open.clone()
    }

    pub(super) fn modules_alarm(&self) -> Option<Instant> {
        self.modules.due(Instant::now())
    }

    /// The bar, and the view under it. The view is put where it goes when the scene is made.
    pub(super) fn modules_scene(&mut self, viewport: &Viewport, text: &mut dyn witty_scene::TextMeasure) -> Scene {
        let Screen::Module(opened) = &self.screen else {
            return Scene::new("WittyMediaClient", viewport.size, &self.theme);
        };
        let at = modview::page_bounds(viewport);
        self.modules.place(modview::PAGE, (!opened.opening).then_some(at));
        modview::screen(viewport, &self.theme, text, &opened.title, opened.opening)
    }

    /// The look changed: views are told.
    pub(super) fn modules_restyle(&mut self) {
        if self.modules.any() {
            self.modules.restyle(&modview::look(&self.theme));
        }
    }
}
