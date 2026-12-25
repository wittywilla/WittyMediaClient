//! What the app does with a module's own view: the screen that holds it, what it asks of the app, and going back.
//! The web view itself and the bridge are `crate::modview` and `witty_webview`.

use witty_scene::{Access, Focus, Role};
use witty_webview::Person;

use super::*;
use crate::modview::{self, Context, Outcome, Want};

/// The screen of a module's view, or of a page of the server's own.
pub(super) struct Opened {
    pub title: String,
    /// The view isn't up yet: the bar says so.
    pub opening: bool,
    /// The address of a page of the server that is shown here, for opening it in the browser instead.
    pub web: Option<String>,
    /// The page can't be shown on this device: the screen is a code to scan, and the button for a browser.
    pub handoff: bool,
    /// The view is a dialog, over the page it was opened from.
    pub dialog: bool,
    /// A film of the server's page is playing: the bar over it makes way.
    pub video: bool,
    /// Why it has to be opened elsewhere, in the place of the usual words.
    pub said: Option<&'static str>,
    /// Focus goes to the view once it is up.
    pub claim: bool,
}

/// The node that stands for a view that is the page.
const WEB: &str = "module/view";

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
            id: api.account().map(str::to_owned).unwrap_or_default(),
            name: api.name().unwrap_or_default().to_owned(),
            profile: None,
            admin: api.admin(),
        };
        let theme = self.view_theme();
        let server_name = Some(modview::server_name(&self.server, &self.page_theme));
        Some(Context { api, person, device, theme, folder: self.folder.clone(), server_name })
    }

    /// Whether a window of this kind can hold a web view: a television can't, and a window the system won't put one
    /// in can't either.
    pub(super) fn can_show_views(&self) -> bool {
        self.viewport.as_ref().is_some_and(|viewport| !viewport.tv) && self.modules.available()
    }

    /// What can't be shown here is said, with where it can be opened.
    fn not_here(&mut self) {
        // With a server to name, its address can be opened in the browser here or scanned with a phone.
        let Some(url) = self.api.as_ref().map(|api| api.server().to_owned()) else {
            self.screen = Screen::Message(modview::NOT_HERE.into());
            return;
        };
        self.screen = Screen::Module(Box::new(Opened {
            title: "Open this on another device".into(),
            opening: false,
            web: Some(url),
            handoff: true,
            dialog: false,
            video: false,
            said: Some(modview::NOT_HERE),
            claim: false,
        }));
    }

    /// A route that opens a module's view, or a page of the server in a web view.
    pub(super) fn module_route(&mut self, to: &str) -> bool {
        if let Some(path) = to.strip_prefix("/web/") {
            self.open_web(path);
            return true;
        }
        if let Some((item, name)) = crate::games::pc::route(to) {
            self.play_pc(item, name);
            return true;
        }
        let Some(want) = modview::route(to) else { return false };
        // The app plays the game itself where this device can't show the module's view, or the person chose so.
        if want.game && (self.plays_itself() || !self.can_show_views()) {
            self.play_game(&want);
            return true;
        }
        self.open_module(want);
        true
    }

    /// Whether games play on the app's own screen, by the person's choice or, where they made none, on an iPhone, iPad
    /// or Vision Pro, where it has the touch controls and comes back to the page it was started from.
    pub(super) fn plays_itself(&self) -> bool {
        self.prefs.own_games.unwrap_or(cfg!(any(target_os = "ios", target_os = "visionos")))
    }

    pub(super) fn open_module(&mut self, want: Want) {
        if !self.can_show_views() {
            return self.not_here();
        }
        let Some(context) = self.module_context() else { return };
        let title = match &want {
            Want { game: true, .. } => "Game".to_owned(),
            Want { view, .. } => view.clone(),
        };
        self.screen =
            Screen::Module(Box::new(Opened {
                title,
                opening: true,
                web: None,
                handoff: false,
                dialog: false,
                video: false,
                said: None,
                claim: true,
            }));
        self.module_open = Some(want.clone());
        self.modules.open(modview::PAGE, want, context);
    }

    /// A page the server draws itself (a web game, a web player), in the system's web view with the sign-in as a header.
    /// Where there is no web view (a television) the page is a code to scan with a phone, and a browser's button where
    /// the device has one.
    pub(super) fn open_web(&mut self, path: &str) {
        let Some(api) = self.api.clone() else { return };
        let url = format!("{}/{}", api.server().trim_end_matches('/'), path.trim_start_matches('/'));
        if !self.can_show_views() {
            let opened = Opened {
                title: "Open this on another device".into(),
                opening: false,
                web: Some(url),
                handoff: true,
                dialog: false,
                video: false,
                said: None,
                claim: false,
            };
            self.screen = Screen::Module(Box::new(opened));
            return;
        }
        let Some(token) = api.token().map(|token| token.expose().to_owned()) else { return };
        let (r, g, b) = (self.theme.background.0[0], self.theme.background.0[1], self.theme.background.0[2]);
        let saved = modview::save_folder(self.folder.as_deref());
        match self.modules.open_page(modview::PAGE, api.server(), path, &token, (r, g, b, 255), saved) {
            Ok(()) => {
                let opened =
                    Opened {
                        title: String::new(),
                        opening: false,
                        web: Some(url),
                        handoff: false,
                        dialog: false,
                        video: false,
                        said: None,
                        claim: true,
                    };
                self.screen = Screen::Module(Box::new(opened));
            }
            Err(words) => self.screen = Screen::Message(words),
        }
    }

    /// The button of a page of the server that opens it in the browser.
    pub(super) fn module_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if name != modview::OPEN_BROWSER {
            return false;
        }
        let Screen::Module(opened) = &self.screen else { return false };
        if let Some(url) = &opened.web
            && let Err(words) = modview::open_in_browser(url)
        {
            ask.announce(words.clone());
            self.toast = Some((words, true, Instant::now() + TOAST));
        }
        ask.refresh();
        true
    }

    /// Back from a view: it is asked first, and leaves if it didn't handle it.
    pub(super) fn module_back(&mut self) -> bool {
        let leaves = matches!(&self.screen, Screen::Module(opened) if opened.opening || opened.handoff);
        if leaves {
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

    /// What the views have to say, and what they ask the app to do. A view of the page is the screen; a view in a page's
    /// slot (or in the corner) is a part of it, and only closes itself.
    pub(super) fn modules_wake(&mut self, ask: &mut Ask) {
        self.views_ask(ask);
        if !self.modules.any() {
            return;
        }
        let Some(context) = self.module_context() else { return };
        for outcome in self.modules.pump(Instant::now(), &context) {
            match outcome {
                Outcome::Opened { key, title, dialog, .. } if key == modview::PAGE => {
                    if let Screen::Module(opened) = &mut self.screen {
                        (opened.opening, opened.dialog) = (false, dialog);
                        if !title.is_empty() {
                            opened.title = title;
                        }
                    }
                }
                Outcome::Opened { .. } => {}
                Outcome::Media(on) => {
                    if let Screen::Module(opened) = &mut self.screen {
                        opened.video = on;
                        // What is heard in the app gives way to the page's film.
                        if on && self.film.as_ref().is_some_and(|film| film.status.state == State::Playing) {
                            self.play_pause();
                        }
                        ask.refresh();
                    }
                }
                // Focus goes on into the app: the next arrow is the app's, which this one is pressed for again.
                Outcome::Edge { key, way } => {
                    let arrow = match way.as_str() {
                        "up" => witty_shell::NamedKey::ArrowUp,
                        "down" => witty_shell::NamedKey::ArrowDown,
                        "left" => witty_shell::NamedKey::ArrowLeft,
                        "right" => witty_shell::NamedKey::ArrowRight,
                        _ => continue,
                    };
                    // A view that is the whole page has only the bar over it to go to.
                    if key == modview::PAGE && arrow != witty_shell::NamedKey::ArrowUp {
                        continue;
                    }
                    self.web_left = true;
                    self.modules.focus(&key, false);
                    ask.press(arrow);
                }
                Outcome::Failed { key, words } if key == modview::PAGE => {
                    self.modules.close(modview::PAGE);
                    self.screen = Screen::Message(words);
                }
                // A view in a page that can't be had leaves the page's own ground, and isn't asked for again.
                Outcome::Failed { key, words } => {
                    log::warn!("A view in a page couldn't be opened: {words}");
                    self.slot_failed.insert(key);
                }
                Outcome::Closed { key } if key == modview::PAGE => self.leave_module(),
                // A view in a page that has nothing to go back to gives the keys back to the page.
                Outcome::Closed { key } => self.modules.focus(&key, false),
                Outcome::Navigate { key, view, page, params } => {
                    let of_page = key == modview::PAGE;
                    if let Some(page) = page {
                        if of_page {
                            self.leave_module();
                        }
                        self.go(&page);
                    } else if let Some(view) = view
                        && of_page
                        && let Some(mut want) = self.module_want()
                    {
                        want.view = view;
                        want.params = params;
                        want.game = false;
                        self.open_module(want);
                    }
                }
                Outcome::Play { item: Some(item), .. } => {
                    if matches!(self.screen, Screen::Module(_)) {
                        self.leave_module();
                    }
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

    /// Where the views a page puts in its slots are (the shell says on every frame that has any): each is opened the
    /// first time it is seen, kept where its slot is, and when its page is left it goes, or if it keeps playing, to the
    /// corner.
    pub(super) fn modules_placed(&mut self, views: &[witty_shell::Placed]) {
        // The password is asked for over the page: its views wait where they were, out of sight.
        if matches!(self.screen, Screen::Sure(_)) {
            for key in self.modules.keys_starting(witty_scene::NATIVE) {
                self.modules.place(&key, None);
            }
            return;
        }
        self.placed_rects.clear();
        let mut here = Vec::new();
        for view in views {
            let Some((name, library)) = witty_page::native_view(&view.slot) else { continue };
            here.push(view.slot.as_str());
            if !self.can_show_views() || self.slot_failed.contains(&view.slot) {
                continue;
            }
            if !self.modules.has(&view.slot) {
                let mut params = witty_webview::Params::new();
                if !library.is_empty() {
                    params.insert("library".into(), modview::param(library));
                }
                let (Some(want), Some(context)) = (Want::of(name, params), self.module_context()) else {
                    self.slot_failed.insert(view.slot.clone());
                    continue;
                };
                let route = self.trail.last().map(|top| top.route.clone()).unwrap_or_default();
                self.slot_routes.insert(view.slot.clone(), route);
                self.modules.open(&view.slot, want, context);
            }
            // Only what of it can be seen: a view past the edge of the screen is cut at the edge.
            let shown = view.rect.intersect(&view.clip);
            let at = (!shown.is_empty()).then_some(witty_webview::Bounds {
                x: shown.x,
                y: shown.y,
                width: shown.w,
                height: shown.h,
            });
            self.modules.place(&view.slot, at);
            self.placed_rects.push((view.slot.clone(), view.rect));
        }
        let corner = self.corner.as_ref().map(|corner| corner.view.clone());
        for key in self.modules.keys_starting(witty_scene::NATIVE) {
            if here.contains(&key.as_str()) {
                continue;
            }
            match self.modules.playing(&key) {
                // It is in the corner already, and stays there.
                Some((id, _)) if corner.as_deref() == Some(id.as_str()) => {}
                Some((id, label)) if corner::SUPPORTED => {
                    let to = self.slot_routes.get(&key).cloned().unwrap_or_default();
                    self.play_in_corner(CornerView { view: id, label, to });
                }
                _ => {
                    self.modules.close(&key);
                    self.slot_routes.remove(&key);
                }
            }
        }
        // What was asked for on a page that isn't there any more may be asked for again on another.
        self.slot_failed.retain(|key| here.contains(&key.as_str()));
    }

    /// Focus moved to a view, or to what one of a slot fills: the keys go to it. Anywhere else they come back to the
    /// app.
    pub(super) fn modules_focused(&mut self, id: NodeId, rect: Rect) {
        self.web_left = false;
        self.web_focus = None;
        let inside = self
            .placed_rects
            .iter()
            .find(|(_, at)| (at.x - rect.x).abs() < 1.0 && (at.y - rect.y).abs() < 1.0 && (at.w - rect.w).abs() < 1.0);
        for key in self.modules.keys_starting(witty_scene::NATIVE) {
            let into = inside.is_some_and(|(of, _)| *of == key);
            if into {
                self.web_focus = Some((id, key.clone()));
            }
            self.modules.focus(&key, into);
        }
        if self.modules.has(modview::PAGE) {
            let into = id == NodeId::of(WEB);
            if into {
                self.web_focus = Some((id, modview::PAGE.to_owned()));
            }
            self.modules.focus(modview::PAGE, into);
        }
    }

    /// Whether arrows at a node are a view's, which has focus there.
    pub(super) fn web_keeps(&self, from: NodeId) -> bool {
        !self.web_left && self.web_focus.as_ref().is_some_and(|(id, _)| *id == from)
    }

    /// An arrow or OK that reached the app while a view has focus, as a controller's does.
    pub(super) fn web_event(&mut self, event: &Event) -> bool {
        let way = match event {
            Event::Up => "up",
            Event::Down => "down",
            Event::Left => "left",
            Event::Right => "right",
            Event::PlayPause => "ok",
            _ => return false,
        };
        let Some((id, key)) = &self.web_focus else { return false };
        if self.remote.focus != Some(*id) {
            return false;
        }
        self.modules.nav(key, way);
        true
    }

    /// Where the corner's view goes: the card the frame draws, or nowhere when the corner has none.
    pub(super) fn modules_corner(&mut self, at: Option<Rect>) {
        let Some(corner) = &self.corner else { return };
        let Some(key) = self.modules.key_of(&corner.view) else { return };
        self.modules.place(&key, at.map(|at| witty_webview::Bounds { x: at.x, y: at.y, width: at.w, height: at.h }));
    }

    /// The module the view on screen belongs to, for a view that opens another of its module.
    fn module_want(&self) -> Option<Want> {
        let mut want = self.module_open.clone()?;
        // A game's player is the server's to name: the module is the one that opened.
        if want.module.is_empty() {
            want.module = self.modules.module_of(modview::PAGE)?.to_owned();
        }
        Some(want)
    }

    pub(super) fn modules_alarm(&self) -> Option<Instant> {
        self.modules.due(Instant::now())
    }

    /// The bar, and the view under it. The view is put where it goes when the scene is made.
    pub(super) fn modules_scene(&mut self, viewport: &Viewport, text: &mut Text) -> Scene {
        let Screen::Module(opened) = &self.screen else {
            return Scene::new("WittyMediaClient", viewport.size, &self.theme);
        };
        // A television shows the code alone, whatever it runs.
        let browser = opened.web.is_some() && modview::CAN_OPEN_BROWSER && !viewport.tv;
        if let Some(url) = opened.web.as_ref().filter(|_| opened.handoff) {
            return modview::handoff(viewport, &self.theme, text, url, browser, opened.said);
        }
        if let Some(card) = modview::dialog_card(viewport).filter(|_| opened.dialog && self.entry_shown()) {
            let screen = std::mem::replace(&mut self.screen, Screen::Page);
            let under = self.scene(viewport, None, text);
            self.screen = screen;
            let Screen::Module(opened) = &self.screen else { return under };
            self.modules.place(modview::PAGE, (!opened.opening).then_some(modview::dialog_bounds(card)));
            return modview::dialog(under, viewport, card, &self.theme, text, &opened.title, opened.opening);
        }
        // A film of the page has the window, but for what the system covers.
        if opened.video {
            let insets = viewport.insets;
            let at = witty_webview::Bounds {
                x: insets.left,
                y: insets.top,
                width: (viewport.size.0 - insets.left - insets.right).max(1.0),
                height: (viewport.size.1 - insets.top - insets.bottom).max(1.0),
            };
            self.modules.place(modview::PAGE, Some(at));
            return Scene::new("WittyMediaClient", viewport.size, &self.theme);
        }
        let at = modview::page_bounds(viewport);
        self.modules.place(modview::PAGE, (!opened.opening).then_some(at));
        let mut scene = modview::screen(viewport, &self.theme, text, &opened.title, opened.opening, browser);
        if !opened.opening {
            // The view is a place focus can be, where it starts.
            let order = scene.nodes.iter().filter_map(|node| node.focus.as_ref()).map(|focus| focus.order).max();
            let rect = Rect::new(at.x, at.y, at.width, at.height);
            let node = scene.push(WEB, rect, None, Paint::None);
            node.focus = Some(Focus { order: order.unwrap_or(0) + 1, group: None });
            node.access = Some(Access::new(Role::Group, opened.title.clone()));
            if let Screen::Module(opened) = &mut self.screen
                && std::mem::take(&mut opened.claim)
            {
                scene.claim = Some(NodeId::of(WEB));
            }
        }
        scene
    }

    /// Whether the page a view was opened from has arrived, to be seen under a dialog.
    fn entry_shown(&self) -> bool {
        self.trail.last().is_some_and(|entry| entry.page.is_some())
    }

    /// The look changed: views are told.
    pub(super) fn modules_restyle(&mut self) {
        if self.modules.any() {
            let theme = self.view_theme();
            self.modules.restyle(&theme);
        }
    }
}
