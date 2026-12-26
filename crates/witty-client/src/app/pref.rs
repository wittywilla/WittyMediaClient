//! The app's own settings, in the app: opening them, doing what a press on them asks, and keeping what they change.
//! What a page holds and does is in `settings`; how it's drawn is in `settings_screens`.

use std::sync::Arc;

use url::Url;
use witty_client_api::types::FormFactor;
use witty_page::{Chrome, Page};
use witty_scene::{NodeId, Scene};
use witty_screens::{Menu, PersonalInfo};
use witty_shell::{Ask, Key, Viewport};

use crate::servers::Reach;
use super::leaving::Then;
use super::{Client, Done, Screen};
use crate::modroutes::Routes;
use crate::api::Api;
use crate::first::{self, First};
use crate::here::Here;
use crate::keep::{self, Kept};
use crate::ops::{Answer, Op, Refused};
use crate::router;
use crate::settings::{Act, Context, Effect, Press, Settled, View};
use crate::settings_screens::{self, Show};
use crate::style::{Chosen, File};

/// What is kept of who was asked which look they like, in `device.json`.
const FIRST: &str = "app";

/// What a server that was told to restart did.
pub enum Restarted {
    /// It's back, here.
    Back(Box<Api>),
    /// It wouldn't, or wanted the password again first.
    Refused(Refused),
    /// It didn't come back.
    Lost(String),
}

/// The places the main menu goes to, as a route and its name, for the page that chooses where the app opens.
pub fn destinations(menu: Option<&Menu>, modules: &Routes) -> Vec<(String, String)> {
    let Some(menu) = menu else { return Vec::new() };
    menu.items
        .iter()
        .filter(|entry| entry.kind != "native" && router::resolve(modules, &entry.route).is_some())
        .map(|entry| (entry.route.clone(), entry.label.clone()))
        .collect()
}

/// The look the server draws with here, and the kind of device it draws for.
fn wearing(menu: Option<&Menu>, form: Option<FormFactor>) -> (&str, FormFactor, Option<&PersonalInfo>) {
    let look = menu.and_then(|menu| menu.shell.as_ref()).map_or("", |shell| &shell.experience);
    (look, form.unwrap_or(FormFactor::Desktop), menu.and_then(|menu| menu.personal.as_ref()))
}

/// The addresses a server may come back at after a restart: where it was, and with the port it was told to take, when
/// the address has a port to change. A name with no port is a proxy's, which stays where it is.
fn addresses(server: &str, port: i32) -> Vec<String> {
    let mut found = vec![server.to_owned()];
    if let Ok(mut url) = Url::parse(server)
        && url.port().is_some()
        && u16::try_from(port).is_ok_and(|port| port > 0 && url.set_port(Some(port)).is_ok())
    {
        let new = url.to_string().trim_end_matches('/').to_owned();
        if new != server {
            found.insert(0, new);
        }
    }
    found
}

impl Client {
    /// Opens the app's own settings over what is on the screen.
    pub(super) fn open_preferences(&mut self) {
        let Some(api) = self.api.clone() else { return };
        if !matches!(self.screen, Screen::Page | Screen::Preferences(_)) {
            return;
        }
        let (mut view, op) = View::open(api.admin());
        (view.doing, view.features) = self.what_it_does();
        self.screen = Screen::Preferences(Box::new(view));
        self.effect(Effect::Run(op), &mut Ask::default());
    }

    /// Asks again for the rows modules add, when the settings are on the screen.
    pub(super) fn module_menus_again(&mut self) {
        if let Screen::Preferences(view) = &mut self.screen {
            let effect = view.ask_module_menus();
            self.effect(effect, &mut Ask::default());
        }
    }

    /// What is kept on this device once its person was asked which look and theme they like.
    fn asked_key(&self) -> Option<String> {
        let api = self.api.as_ref()?;
        Some(format!("asked look {} {}", api.server(), api.account()?))
    }

    /// Finds out whether to ask somebody who is new here which look and theme they like. Once for each sign-in.
    pub(super) fn look_for_newcomer(&mut self) {
        let Some(key) = self.asked_key() else { return };
        if std::mem::replace(&mut self.newcomer_checked, true) || self.here.get(FIRST, &key).is_some() {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || Done::Newcomer(api.run(&Op::Looks)));
    }

    /// The looks and themes there are came: kept until Home is on the screen, if there's something to ask.
    pub(super) fn newcomer(&mut self, result: Result<Answer, Refused>) {
        match result {
            Ok(Answer::Looks(there)) if first::asks(&there) => self.welcome = Some(there),
            Ok(_) => self.was_asked(),
            Err(_) => log::info!("The looks couldn't be asked for: somebody new isn't asked which they like."),
        }
    }

    fn was_asked(&mut self) {
        if let Some(key) = self.asked_key() {
            self.here.set(self.folder.as_deref(), FIRST, &key, true.into());
        }
    }

    /// Asks, when the first page is on the screen and nothing was opened over it.
    pub(super) fn welcome_newcomer(&mut self, ask: &mut Ask) {
        if self.welcome.is_none()
            || !matches!(self.screen, Screen::Page)
            || self.trail.len() != 1
            || self.film.is_some()
        {
            return;
        }
        let Some(there) = self.welcome.take() else { return };
        self.was_asked();
        let (look, form, _) = wearing(self.menu.as_ref(), self.frame_form);
        let (view, effect) = View::first(First::new(*there, look, form));
        self.screen = Screen::Preferences(Box::new(view));
        self.effect(effect, ask);
    }

    /// Something on the settings was pressed. `false` when it isn't from there.
    pub(super) fn preferring(&mut self, name: &str, ask: &mut Ask) -> bool {
        let reach = self.api.as_ref().map_or(Reach::Unknown, |api| self.reach_now(api.server()));
        let canvas = self.hear_canvas_wanted();
        let Screen::Preferences(view) = &mut self.screen else { return false };
        if name == settings_screens::BACK {
            self.back();
            return true;
        }
        let Some(at) = settings_screens::which(name) else { return false };
        let destinations = destinations(self.menu.as_ref(), &self.routes);
        let cx = Self::context(
            &self.prefs,
            (&self.habits, &self.viewing),
            &destinations,
            self.api.as_ref(),
            &self.server,
            wearing(self.menu.as_ref(), self.frame_form),
            (self.shows, self.notes.unread, self.connect.fingerprint(&self.book, self.api.as_ref().map(Api::server)), reach, canvas),
        );
        let acts = view.acts(&cx);
        let effect = match acts.get(at) {
            Some(Act::Press(press)) => {
                let speaks =
                    !matches!(press, Press::SignOut | Press::StaySignedIn | Press::ChooseServer | Press::ApproveDevice | Press::Open(_));
                let effect = view.press(press.clone(), &cx);
                if speaks && let Some(note) = &view.note {
                    ask.announce(note.words.clone());
                }
                effect
            }
            Some(Act::Field(field)) => {
                let effect = view.enter(*field, &cx);
                if matches!(effect, Effect::Next)
                    && let Some(next) = settings_screens::act_name(at + 1)
                {
                    ask.focus(NodeId::of(next));
                }
                effect
            }
            None => return false,
        };
        self.effect(effect, ask);
        true
    }

    /// What the pages know of the app, to show.
    pub(super) fn context<'a>(
        prefs: &'a crate::prefs::Prefs,
        (habits, viewing): (&'a crate::habits::Habits, &'a crate::video::viewing::Kept),
        destinations: &'a [(String, String)],
        api: Option<&'a Api>,
        server: &'a witty_screens::ServerName,
        (look, form, arranged): (&'a str, FormFactor, Option<&'a PersonalInfo>),
        (shows, unread, fingerprint, reach, canvas): (crate::notes::Shows, i64, Option<&'a str>, Reach, bool),
    ) -> Context<'a> {
        Context {
            look,
            form,
            arranged,
            shows,
            canvas,
            unread,
            fingerprint,
            reach,
            prefs,
            habits,
            viewing,
            destinations,
            who: api.and_then(Api::name).unwrap_or_default(),
            server_name: &server.name,
            address: api.map_or("", Api::server),
            version: crate::built::SHOWN,
        }
    }

    /// Typed into a line of the settings, or the last letter of it taken away. `false` when it isn't a line.
    pub(super) fn typed_in_preferences(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let reach = self.api.as_ref().map_or(Reach::Unknown, |api| self.reach_now(api.server()));
        let canvas = self.hear_canvas_wanted();
        let Screen::Preferences(view) = &mut self.screen else { return false };
        let destinations = destinations(self.menu.as_ref(), &self.routes);
        let cx = Self::context(
            &self.prefs,
            (&self.habits, &self.viewing),
            &destinations,
            self.api.as_ref(),
            &self.server,
            wearing(self.menu.as_ref(), self.frame_form),
            (self.shows, self.notes.unread, self.connect.fingerprint(&self.book, self.api.as_ref().map(Api::server)), reach, canvas),
        );
        let acts = view.acts(&cx);
        let found = acts.iter().enumerate().find_map(|(at, act)| match act {
            Act::Field(field) if settings_screens::act_name(at).is_some_and(|name| NodeId::of(name) == id) => {
                Some(*field)
            }
            _ => None,
        });
        let Some(field) = found else { return false };
        match words {
            Some(words) => view.type_into(field, words),
            None => view.erase_from(field),
        }
        true
    }

    /// Does what a page of the settings asked for.
    pub(super) fn effect(&mut self, effect: Effect, ask: &mut Ask) {
        match effect {
            Effect::None => {}
            Effect::Run(mut op) => {
                if let (Op::Sample(trial), Some(viewport)) = (&mut op, &self.viewport) {
                    (trial.size, trial.light) = (viewport.size, viewport.comfort.light);
                }
                let Some(api) = self.api.clone() else { return };
                self.work.start(move || {
                    let result = api.run(&op);
                    Done::Pref(Settled::Op(op, result))
                });
            }
            Effect::Confirm { password, code, then } => {
                let Some(api) = self.api.clone() else { return };
                self.work.start(move || {
                    let result = api.confirm(&password, &code);
                    Done::Pref(Settled::Confirmed(then, result))
                });
            }
            Effect::Restart { port } => self.restart(port),
            Effect::Canvas(on) => {
                self.hear_canvas_set(on);
                ask.announce("Saved on this device.");
            }
            Effect::Prefs(prefs) => {
                self.keep_prefs(prefs, ask);
                ask.announce("Saved on this device.");
            }
            Effect::Habits(habits) => {
                self.habits = habits;
                self.keep_habits();
                ask.announce("Saved on this device.");
            }
            Effect::Viewing(kept) => {
                self.viewing = *kept;
                if let Some(folder) = &self.folder {
                    crate::video::viewing::save(folder, &self.viewing);
                }
                ask.announce("Saved on this device.");
            }
            Effect::Wipe => self.ask_to_leave(Then::Wipe, ask),
            Effect::Tasks(what) => self.doing_do(what, ask),
            Effect::Notes(what) => self.notes_do(&what),
            Effect::SignOut => self.ask_to_leave(Then::Out, ask),
            Effect::Left(then) => self.let_go_by_pin(then, ask),
            Effect::Leave => self.settle(),
            Effect::ChooseServer => self.ask_to_leave(Then::Other, ask),
            Effect::SignedOutEverywhere => self.sign_out(),
            Effect::Servers => self.ask_to_leave(Then::List, ask),
            Effect::Choose(file) => self.choose_file(file),
            Effect::Copy(words) => {
                let copied = crate::diagnostics::outside::get().copy(&words);
                if let Screen::Preferences(view) = &mut self.screen {
                    match copied {
                        Ok(()) => view.told("Copied.", false),
                        Err(words) => view.told(&words, true),
                    }
                    ask.announce(view.note.as_ref().map(|note| note.words.clone()).unwrap_or_default());
                }
            }
            Effect::Authenticator(link) => {
                if let (Err(words), Screen::Preferences(view)) =
                    (crate::authenticator::open(&link), &mut self.screen)
                {
                    view.told(&words, true);
                    ask.announce(words);
                }
            }
            Effect::Route(route) => self.visit(&route),
            Effect::Credits => self.open_credits(),
            Effect::ApproveDevice => self.approve_from_settings(),
            Effect::Diagnostics(what) => self.diagnose(what, ask),
            Effect::Remote(what) => self.remote_do(what),
            Effect::Party(what) => self.party_do(what),
            Effect::Away(what) => self.away_do(what),
            Effect::SwitchProfile => {
                self.settle();
                self.switch_profile();
            }
            Effect::Next => {}
        }
        ask.refresh();
    }

    /// Connect a device, from the settings: Cancel and Back come back to them.
    fn approve_from_settings(&mut self) {
        match std::mem::replace(&mut self.screen, Screen::Loading) {
            Screen::Preferences(mut view) => {
                view.fresh = false;
                self.under = Some((self.trail.len(), view));
            }
            other => self.screen = other,
        }
        self.open_approve(None);
    }

    /// Opens a page of the server from the settings, which are there again on the way back.
    pub(super) fn visit(&mut self, route: &str) {
        // One of the settings' own pages: they stay where they are.
        if route.split('?').next() == Some("/settings/security") {
            return self.go(route);
        }
        let screen = std::mem::replace(&mut self.screen, Screen::Loading);
        self.settle();
        let from = self.trail.len();
        self.visiting = true;
        self.go(route);
        self.visiting = false;
        let opened = self.trail.len() > from || !matches!(self.screen, Screen::Page | Screen::Loading | Screen::Failed);
        if let (Screen::Preferences(mut view), true) = (screen, opened) {
            view.fresh = false;
            self.under = Some((from, view));
        }
    }

    /// The page on top was opened from the settings, so it is shown inside them: without the main menu, and not to be
    /// arranged.
    pub(super) fn in_settings(&self) -> bool {
        self.under.as_ref().is_some_and(|(from, _)| self.trail.len() > *from)
    }

    /// The settings a page was opened from, once Back is where they were.
    pub(super) fn settings_under(&mut self) -> Option<Screen> {
        let (from, _) = self.under.as_ref()?;
        if self.trail.len() > *from {
            return None;
        }
        let (from, view) = self.under.take()?;
        (self.trail.len() == from && self.api.is_some()).then_some(Screen::Preferences(view))
    }

    /// Deletes everything the app keeps on this device, and starts as it did the first time. The servers are told that
    /// the sign-ins are over, where they answer.
    pub(super) fn wipe(&mut self, ask: &mut Ask) {
        // A removal that could still be undone is done.
        self.finish_removal();
        let Some(folder) = self.folder.clone() else { return };
        let mut servers = crate::wipe::servers(&folder);
        servers.extend(self.book.list().iter().map(|saved| saved.url.clone()));
        servers.sort();
        servers.dedup();
        let here = self.current_server();
        for server in &servers {
            // The one in use is told by signing out.
            if here.as_ref() != Some(server)
                && let Some(kept) = keep::load(&folder, server)
            {
                self.tell_forgotten(kept, self.known_as(server).unwrap_or_default());
            }
        }
        self.sign_out();
        for server in &servers {
            self.downloads.forget_server(server);
        }
        let wiped = crate::wipe::wipe(&folder, &servers);
        let tv = self.tv_mode();
        self.here = Here::default();
        (self.habits, self.viewing) = Default::default();
        self.prefs = crate::prefs::Prefs::load(&self.here);
        self.book = Default::default();
        self.shows = Default::default();
        self.last = None;
        self.diag = super::diagnosing::Diag::new(Some(&folder));
        self.connect = super::connecting::State::new(Some(&folder));
        self.address.clear();
        self.name.clear();
        if self.tv_mode() != tv {
            ask.fullscreen(self.tv_mode());
        }
        let words = match wiped {
            Ok(()) => "Everything was deleted from this device.".to_owned(),
            Err(left) => format!("Not everything could be deleted: {} is still here.", left.join(", ")),
        };
        ask.announce(words.clone());
        self.screen = Screen::Connect { problem: Some(words), busy: false };
    }

    /// Asks the system for a file. It is read away from the window, and comes back as [`Done::Chosen`].
    fn choose_file(&mut self, file: File) {
        let (tell, waker) = (self.work.sender(), self.waker.clone());
        match file {
            File::Logo => crate::picker::pick(Box::new(move |picked| {
                let Some((kind, data)) = picked else { return };
                if tell.send(Done::Chosen(file, Ok((String::new(), kind, data)))).is_ok() {
                    waker.wake();
                }
            })),
            File::Colour(_, now) | File::NameColour(now) => crate::colour::pick(
                now,
                Box::new(move |[red, green, blue]| {
                    let colour = format!("#{red:02x}{green:02x}{blue:02x}");
                    if tell.send(Done::Chosen(file, Ok((colour, "", Vec::new())))).is_ok() {
                        waker.wake();
                    }
                }),
            ),
            File::Theme(_) => {
                crate::picker::theme(Box::new(move |brought| {
                    if tell.send(Done::Chosen(file, brought)).is_ok() {
                        waker.wake();
                    }
                }));
            }
        }
    }

    pub(super) fn chosen_file(&mut self, file: File, chosen: Result<Chosen, String>, ask: &mut Ask) {
        let Screen::Preferences(view) = &mut self.screen else { return };
        let effect = view.chosen(file, chosen);
        if let Some(note) = &view.note {
            ask.announce(note.words.clone());
        }
        self.effect(effect, ask);
    }

    /// Keeps what this device was told about the app. A computer that becomes a television fills its screen.
    pub(super) fn keep_prefs(&mut self, prefs: crate::prefs::Prefs, ask: &mut Ask) {
        let before = self.tv_mode();
        // Choosing it says more than how the app was started.
        if prefs.tv != self.prefs.tv {
            self.television.forced = None;
        }
        if prefs.letters != self.prefs.letters {
            (self.letters_new, self.frame_new) = (true, true);
        }
        if prefs.language != self.prefs.language {
            crate::words::speak(prefs.language.as_deref());
        }
        prefs.store(&mut self.here, self.folder.as_deref());
        crate::screens::fold_legal(prefs.legal_folded == Some(true));
        witty_shell::swap_confirm(prefs.swapped == Some(true));
        self.prefs = prefs;
        let now = self.tv_mode();
        if now != before {
            ask.fullscreen(now);
        }
    }

    /// Tells the server to start again, and waits for it, here or at the port it was given.
    fn restart(&mut self, port: i32) {
        let Some(api) = self.api.clone() else { return };
        let addresses = addresses(api.server(), port);
        let (trusted, known) = (self.connect_trusted(), self.known_as(api.server()).unwrap_or_default());
        self.work.start(move || {
            if let Err(refused) = api.run(&Op::Restart) {
                return Done::Restarted(Restarted::Refused(refused));
            }
            let proves = |address: &str| {
                let (at, outcome) = super::verify(address.to_owned(), &known, &trusted);
                matches!(outcome, super::Outcome::Fine) && at.server() == address
            };
            match api.restarted(proves, &addresses) {
                Ok(back) => Done::Restarted(Restarted::Back(Box::new(back))),
                Err(words) => Done::Restarted(Restarted::Lost(words)),
            }
        });
    }

    /// The restart is over: the server is back, perhaps somewhere else, or it isn't.
    pub(super) fn restarted(&mut self, done: Restarted, ask: &mut Ask) {
        let effect = match done {
            Restarted::Back(api) => {
                let from = self.api.as_ref().map(|old| old.server().to_owned()).filter(|old| old != api.server());
                let moved = from.is_some();
                if let Some(from) = from {
                    self.move_kept(&from, api.server());
                }
                if let (Some(folder), Some(token)) = (&self.folder, api.token()) {
                    let name = api.name().map_or_else(|| self.name.clone(), str::to_owned);
                    keep::save(
                        folder,
                        &Kept {
                            server: api.server().to_owned(),
                            name,
                            token: token.expose().to_owned(),
                            grown_up: api.grown_up(),
                        },
                    );
                }
                self.address = api.server().to_owned();
                self.events = Some(crate::events::Events::start((*api).clone(), &self.waker));
                self.api = Some(*api);
                self.frame_stale = true;
                if moved {
                    ask.announce("Connected at the new address.");
                }
                let Screen::Preferences(view) = &mut self.screen else { return };
                view.settled(Settled::Back(Ok(())))
            }
            Restarted::Refused(refused) => {
                let Screen::Preferences(view) = &mut self.screen else { return };
                view.settled(Settled::Op(Op::Restart, Err(refused)))
            }
            Restarted::Lost(words) => {
                let Screen::Preferences(view) = &mut self.screen else { return };
                view.settled(Settled::Back(Err(words)))
            }
        };
        self.effect(effect, ask);
    }

    /// What the server answered to something the settings asked.
    pub(super) fn settled(&mut self, settled: Settled, ask: &mut Ask) {
        // Read or removed there: the bell and the cards follow.
        if matches!(&settled, Settled::Op(Op::Notes(_), Ok(_))) {
            self.notes.look();
        }
        // A name that was kept is on every screen at once: the frame is asked for again.
        if matches!(&settled, Settled::Op(Op::SaveSettings(_), Ok(_))) {
            self.frame_stale = true;
        }
        // Another look is another menu, theme and set of pages.
        if matches!(&settled, Settled::Op(Op::ChooseLook(_) | Op::ResetLook(_), Ok(_)))
            || matches!(&settled, Settled::Op(Op::Style(ask), Ok(_)) if ask.changes())
        {
            self.changed();
        }
        let Screen::Preferences(view) = &mut self.screen else { return };
        let effect = view.settled(settled);
        if let Some(note) = &view.note {
            ask.announce(note.words.clone());
        }
        self.effect(effect, ask);
    }

    /// The settings page as a scene.
    pub(super) fn preferences_scene(
        &mut self,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut witty_paint::Text,
    ) -> Scene {
        let reach = self.api.as_ref().map_or(Reach::Unknown, |api| self.reach_now(api.server()));
        let canvas = self.hear_canvas_wanted();
        let Screen::Preferences(view) = &mut self.screen else {
            unreachable!("only asked for while the settings are open")
        };
        // Something else was on the screen: the row it was opened with has focus again.
        if let Some(before) = before
            && !view.fresh
            && before.id != NodeId::of(view.page.title())
        {
            view.returning = view.focused;
        }
        let came_back = view.returning.is_some();
        // Where the list was scrolled to is only in the scene on the screen.
        let fresh = std::mem::take(&mut view.fresh);
        if let Some(before) = before
            && !fresh
            && before.id == NodeId::of(view.page.title())
        {
            view.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        view.set_surfaces(surfaces(&self.page_theme));
        if let Some(trying) = &mut view.trying
            && let Some(sample) = &trying.sample
            && trying.drawn.as_ref().is_none_or(|(size, _)| *size != viewport.size)
        {
            trying.drawn =
                Some((viewport.size, Arc::new(draw_sample(sample, (viewport, self.letters), &self.server, text))));
        }
        if let Some(first) = &mut view.first {
            first.draw(|sample| draw_sample(sample, (viewport, self.letters), &self.server, text));
        }
        let destinations = destinations(self.menu.as_ref(), &self.routes);
        let cx = Self::context(
            &self.prefs,
            (&self.habits, &self.viewing),
            &destinations,
            self.api.as_ref(),
            &self.server,
            wearing(self.menu.as_ref(), self.frame_form),
            (self.shows, self.notes.unread, self.connect.fingerprint(&self.book, self.api.as_ref().map(Api::server)), reach, canvas),
        );
        view.logo = super::connecting::badge_picture(&self.artwork, self.api.as_ref().map(Api::server));
        let items = view.items(&cx);
        // On a computer the top menu stays, as the web keeps it: the page stands under it, with nothing at its foot to
        // close it.
        let wide = !viewport.tv && !crate::host::in_headset() && viewport.size.0 >= 600.0;
        let under = self.trail.iter().rev().find_map(|entry| entry.page.as_deref()).map(Page::document);
        let framed = under.filter(|under| wide && view.first.is_none() && witty_page::framed(under));
        let around = framed.map(|under| {
            let mut around = witty_screens::Document {
                regions: under.regions.clone(),
                page: under.page.clone(),
                layout: under.layout.clone(),
                ..Default::default()
            };
            around.page.route = "/settings".into();
            around
        });
        let chrome = self.chrome.as_ref().filter(|_| around.is_some());
        let room = chrome.zip(around.as_ref()).map_or(*viewport, |(chrome, around)| {
            let space = chrome.page_space(around);
            Viewport { size: space.size, insets: space.insets, ..*viewport }
        });
        let leaving = match view.leaving() {
            "Done" if around.is_some() => "",
            other => other,
        };
        let over = view.over();
        let logo = view.logo.clone();
        let show = Show {
            title: view.page.title(),
            items: &items,
            note: view.note.as_ref(),
            busy: view.busy(),
            scrolled: view.scrolled,
            fresh,
            names: &self.page_theme,
            leaving,
            over: &over,
        };
        let mut scene = crate::screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(&room, theme, text, &show)
        });
        if let (Some(chrome), Some(around)) = (&mut self.chrome, &around) {
            chrome.show(around, false);
            chrome.set_logo(Some(logo));
            chrome.paint(&mut scene, before, text);
        }
        // Buttons are named by their place, so without this a new page leaves focus where the old one's button was.
        if fresh || came_back {
            let returning = view.returning.take().filter(|id| scene.node(*id).is_some_and(|node| node.focus.is_some()));
            scene.claim = scene.claim.or(returning).or(scene.default_focus);
        }
        scene
    }

    /// Ctrl and a comma, as most apps have it, opens the settings from a page.
    pub(super) fn settings_key(&mut self, key: &Key, ctrl: bool) -> bool {
        if ctrl && *key == Key::Char(',') && matches!(self.screen, Screen::Page) {
            self.open_preferences();
            return true;
        }
        false
    }

    /// The form of window the frame was last made for: the settings are the same on all of them.
    #[allow(dead_code)]
    fn form(&self) -> Option<FormFactor> {
        self.frame_form
    }

    /// What this device keeps, for the settings that need it.
    #[allow(dead_code)]
    fn here(&self) -> &Here {
        &self.here
    }
}

/// The colours the name sits on, for the check of what can be read: the frame's own background and surface.
pub(super) fn surfaces(theme: &witty_screens::scene::Theme) -> Vec<(&'static str, [u8; 3])> {
    let rgb = |colour: witty_screens::scene::Colour| {
        let [r, g, b, _] = colour.parts();
        [r, g, b]
    };
    vec![
        ("the menu's background", rgb(theme.role("Frame", "background"))),
        ("the badge's surface", rgb(theme.role("Frame", "surface"))),
    ]
}

/// A made-up Home with its menu, as this window would show it.
fn draw_sample(
    sample: &crate::looks::Sample,
    (viewport, letters): (&Viewport, u64),
    server: &witty_screens::ServerName,
    text: &mut witty_paint::Text,
) -> Scene {
    let here = super::space(viewport, letters);
    let mut chrome = Chrome::new(sample.menu.clone(), server.clone(), &here, &sample.theme, text);
    let around = chrome.as_ref().map_or(here, |chrome| chrome.page_space(&sample.document));
    let mut page = Page::new(sample.document.clone(), around.clone(), &sample.theme, text);
    let mut scene = page.scene(&around, None, text);
    if let Some(chrome) = &mut chrome {
        chrome.show(&sample.document, false);
        chrome.set_logo(Some(crate::artwork::MARK.to_owned()));
        chrome.paint(&mut scene, None, text);
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::Prefs;

    #[test]
    fn a_restarted_server_may_come_back_at_the_new_port() {
        assert_eq!(addresses("http://192.168.1.5:9797", 9898), ["http://192.168.1.5:9898", "http://192.168.1.5:9797"]);
        assert_eq!(addresses("http://192.168.1.5:9797", 9797), ["http://192.168.1.5:9797"]);
        // A proxy's address has no port to change, and stays.
        assert_eq!(addresses("https://media.example.org", 9898), ["https://media.example.org"]);
        assert_eq!(addresses("http://192.168.1.5:9797", 0), ["http://192.168.1.5:9797"]);
    }

    #[test]
    fn the_settings_name_a_place_of_the_menu_only_when_the_app_can_open_it() {
        assert!(destinations(None, &Default::default()).is_empty());
    }

    use witty_paint::Text;
    use witty_scene::{Insets, Paint, Rgba};
    use witty_shell::{App, Comfort, Waker};

    fn client(prefs: Prefs) -> Client {
        let mut client = Client::new(&Waker::new(|| {}), Err("no movie plays in this test".into()), None);
        client.prefs = prefs;
        client
    }

    #[test]
    fn back_from_another_screen_the_row_it_was_opened_with_has_focus() {
        let mut client = client(Prefs::default());
        let view = Viewport { size: (2304.0, 1296.0), scale: 1.0, insets: Insets::default(), tv: true, comfort: Comfort::USUAL };
        let mut text = Text::default();
        client.screen = Screen::Preferences(Box::new(View::sample(crate::settings::Page::Device)));
        let first = client.preferences_scene(&view, None, &mut text);
        let row = first.nodes.iter().filter(|node| node.focus.is_some()).nth(1).expect("two things to press").id;
        let Screen::Preferences(settings) = &mut client.screen else { unreachable!() };
        settings.focused = Some(row);
        settings.fresh = false;
        // Drawn again over itself, focus is left where it is.
        assert_eq!(client.preferences_scene(&view, Some(&first), &mut text).claim, None);
        let other = Scene::new("Another screen", view.size, &client.theme);
        assert_eq!(client.preferences_scene(&view, Some(&other), &mut text).claim, Some(row));
    }

    #[test]
    fn leaving_connect_a_device_comes_back_to_the_settings() {
        let mut client = client(Prefs::default());
        client.api = Some(Api::resume("http://127.0.0.1:9".into(), "Sam".into(), "a token".to_owned().into()));
        client.screen = Screen::Preferences(Box::new(View::open(false).0));
        client.approve_from_settings();
        assert!(matches!(client.screen, Screen::Approve(_)));
        assert!(client.connect_back());
        assert!(matches!(client.screen, Screen::Preferences(_)));
    }

    fn drawn(client: &mut Client, system: Comfort) -> Scene {
        let view = Viewport { size: (393.0, 852.0), scale: 1.0, insets: Insets::default(), tv: false, comfort: system };
        client.scene(&view, None, &mut Text::default())
    }

    fn inks(scene: &Scene) -> Vec<(f32, u16, Rgba)> {
        scene
            .nodes
            .iter()
            .filter_map(|node| match &node.paint {
                Paint::Text { style, .. } => Some((style.size, style.weight, style.color)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn this_devices_text_size_makes_every_word_larger_or_smaller_than_the_systems() {
        let biggest = |scene: &Scene| inks(scene).iter().map(|(size, ..)| *size).fold(0.0, f32::max);
        let usual = biggest(&drawn(&mut client(Prefs::default()), Comfort::USUAL));
        let larger = biggest(&drawn(&mut client(Prefs { text: Some(1.5), ..Prefs::default() }), Comfort::USUAL));
        assert!((larger / usual - 1.5).abs() < 0.01, "{usual} became {larger}");
        // It wins over what the system says, either way.
        let system = Comfort { text_scale: 2.0, ..Comfort::USUAL };
        let smaller = biggest(&drawn(&mut client(Prefs { text: Some(1.0), ..Prefs::default() }), system));
        assert!((smaller - usual).abs() < 0.01, "{smaller} is not {usual}");
        let follows = biggest(&drawn(&mut client(Prefs::default()), system));
        assert!((follows / usual - 2.0).abs() < 0.01);
    }

    #[test]
    fn this_devices_bold_text_is_heavier_and_usual_cancels_the_systems() {
        let weights = |scene: &Scene| inks(scene).into_iter().map(|(_, weight, _)| weight).collect::<Vec<_>>();
        let usual = weights(&drawn(&mut client(Prefs::default()), Comfort::USUAL));
        let bold = weights(&drawn(&mut client(Prefs { bold: Some(true), ..Prefs::default() }), Comfort::USUAL));
        assert_eq!(usual.len(), bold.len());
        assert!(usual.iter().zip(&bold).all(|(before, after)| *after == (before + 200).min(900)));
        let system = Comfort { bold_text: true, ..Comfort::USUAL };
        let cancelled = weights(&drawn(&mut client(Prefs { bold: Some(false), ..Prefs::default() }), system));
        assert_eq!(cancelled, usual);
    }

    #[test]
    fn this_devices_contrast_draws_the_words_in_fewer_inks() {
        let inks_of = |scene: &Scene| {
            let mut colours: Vec<String> = inks(scene).into_iter().map(|(.., colour)| format!("{colour:?}")).collect();
            colours.sort();
            colours.dedup();
            colours.len()
        };
        let usual = inks_of(&drawn(&mut client(Prefs::default()), Comfort::USUAL));
        let high = inks_of(&drawn(&mut client(Prefs { contrast: Some(true), ..Prefs::default() }), Comfort::USUAL));
        assert!(high < usual, "{usual} inks became {high}");
        let system = Comfort { high_contrast: true, ..Comfort::USUAL };
        let off = inks_of(&drawn(&mut client(Prefs { contrast: Some(false), ..Prefs::default() }), system));
        assert_eq!(off, usual);
    }

    #[test]
    fn this_devices_reduce_motion_reaches_what_animates() {
        // The pages' space and the music visualizer both read the window's comfort as the app kept it.
        let calm = |prefs: Prefs, system: Comfort| {
            let mut client = client(prefs);
            drawn(&mut client, system);
            let viewport = client.viewport.expect("the window was drawn");
            (viewport.comfort.reduce_motion, super::super::space(&viewport, 0).reduce_motion)
        };
        assert_eq!(calm(Prefs::default(), Comfort::USUAL), (false, false));
        assert_eq!(calm(Prefs { motion: Some(true), ..Prefs::default() }, Comfort::USUAL), (true, true));
        let system = Comfort { reduce_motion: true, ..Comfort::USUAL };
        assert_eq!(calm(Prefs::default(), system), (true, true));
        assert_eq!(calm(Prefs { motion: Some(false), ..Prefs::default() }, system), (false, false));
    }
}
