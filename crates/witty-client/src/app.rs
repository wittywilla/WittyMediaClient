use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use witty_client_api::Secret;
use witty_client_api::types::{FormFactor, Pairing, Playback};
use witty_page::{Page, Space, app_theme};
use witty_paint::{Pictures, Pixmap, Text, Video};
use witty_player::{Player, State, Status};
use witty_scene::{Action, Direction, NodeId, Scene, Theme};
use witty_screens::{Document, SectionItems};
use witty_shell::{App, Ask, Event, RawWindowHandle, Viewport, Waker};

use crate::address;
use crate::api::{Api, Window};
use crate::artwork::{Artwork, decode};
use crate::events::{Events, Heard};
use crate::keep::{self, Kept};
use crate::screens::{self, CANCEL, CONNECT, FORWARD, Field, PAIR, PLAY_PAUSE, Playing, REWIND};
use crate::work::Work;

const ADDRESS: &str = "address";
const NAME: &str = "name";
const PASSWORD: &str = "password";
/// The player's clock, and its controls going away.
const TICK: Duration = Duration::from_secs(1);
const CONTROLS_STAY: Duration = Duration::from_secs(4);
/// The same on every client: see "Rules every client shares" in the server's CLIENT-API.md.
const SAVE_EVERY: Duration = Duration::from_secs(10);
const SAVE_NOT_BEFORE: f64 = 5.0;
const SKIP: f64 = 10.0;
/// How often the server wants to be asked about a code.
const ASK_EVERY: Duration = Duration::from_secs(3);

enum Done {
    SignedIn(Result<Api, String>),
    Pairing(Result<(Api, Pairing), String>),
    /// The device is signed in once this holds something.
    Claimed(Result<Option<Api>, String>),
    /// A kept sign-in was tried. If it failed, whether the server said it's over.
    Resumed(Result<Api, (String, bool)>),
    Home(Result<Box<Document>, String>),
    Items(String, Result<Box<SectionItems>, String>),
    Playback(String, Result<Playback, String>),
    Picture(String, Option<Arc<Pixmap>>),
    Saved,
}

enum Screen {
    Connect { problem: Option<String>, busy: bool },
    Pair(Code),
    Loading,
    Page(Box<Page>),
    Message(String),
    Player(Film),
}

/// A code on the screen, waiting for someone to approve it.
struct Code {
    api: Api,
    pairing: Pairing,
    /// `None` while the server is being asked.
    next_ask: Option<Instant>,
}

struct Film {
    item: String,
    /// The server's name for this playing of it, to end it by.
    playback: String,
    duration: Option<f64>,
    status: Status,
    controls_until: Option<Instant>,
    saved: Instant,
    next_tick: Instant,
}

fn fill(player: &mut dyn Player, viewport: &Viewport) {
    player.place(0.0, 0.0, viewport.size.0.into(), viewport.size.1.into(), viewport.scale.into());
}

fn space(viewport: &Viewport) -> Space {
    Space { size: viewport.size, insets: viewport.insets, text_scale: 1.0, right_to_left: false }
}

fn form_for(viewport: &Viewport) -> FormFactor {
    let (width, height) = viewport.size;
    match () {
        () if viewport.tv => FormFactor::Tv,
        // A phone on its side is still a phone.
        () if width.min(height) < 600.0 => FormFactor::Phone,
        () => FormFactor::Desktop,
    }
}

/// The whole app.
pub struct Client {
    theme: Theme,
    page_theme: witty_screens::scene::Theme,
    screen: Screen,
    /// Home, while something is open over it.
    behind: Option<Box<Page>>,
    /// A page that came, and isn't laid out yet: that takes the window and its letters.
    arrived: Option<Box<Document>>,
    /// Rows' items, the same.
    items: Vec<SectionItems>,
    /// Addresses of items that have been asked for, so each is asked for once.
    asked: HashSet<String>,
    address: String,
    name: String,
    password: String,
    api: Option<Api>,
    artwork: Artwork,
    work: Work<Done>,
    player: Option<Box<dyn Player>>,
    /// Why there's no player, to say when someone wants to play.
    no_player: String,
    muted: bool,
    /// `None` until there's a window.
    viewport: Option<Viewport>,
    /// The kind of page Home was last asked for.
    form: Option<FormFactor>,
    /// Whether this is a television, as the shell last said.
    tv: bool,
    /// Where the sign-in is kept, if the system has a place.
    folder: Option<PathBuf>,
    /// The server's live updates, while signed in.
    events: Option<Events>,
    waker: Waker,
    /// Pages asked for and not here yet.
    homes_pending: usize,
    /// Something changed while a page was on its way, so it's asked for again when it comes.
    stale: bool,
}

impl Client {
    /// `folder` is the app's own data folder, where the sign-in is kept between starts.
    pub fn new(waker: &Waker, player: Result<Box<dyn Player>, String>, folder: Option<PathBuf>) -> Self {
        // For tests and development only: fills the form in, and keeps tests quiet.
        let given = |name: &str| std::env::var(name).unwrap_or_default();
        // The house theme, until the server sends its own.
        let page_theme = witty_screens::scene::Theme::sample();
        let mut client = Self {
            theme: app_theme(&page_theme),
            page_theme,
            screen: Screen::Connect { problem: None, busy: false },
            behind: None,
            arrived: None,
            items: Vec::new(),
            asked: HashSet::new(),
            address: given("WITTY_ADDRESS"),
            name: given("WITTY_NAME"),
            password: given("WITTY_PASSWORD"),
            api: None,
            artwork: Artwork::default(),
            work: Work::new(waker),
            no_player: player.as_ref().err().cloned().unwrap_or_default(),
            player: player.map_err(|error| log::warn!("{error}")).ok(),
            muted: std::env::var_os("WITTY_MUTE").is_some(),
            viewport: None,
            form: None,
            tv: false,
            folder,
            events: None,
            waker: waker.clone(),
            homes_pending: 0,
            stale: false,
        };
        if let Some(player) = &mut client.player {
            // An engine that draws into memory wakes the window for each new picture.
            let waker = waker.clone();
            player.wake_with(Box::new(move || waker.wake()));
        }
        // What's given wins over what's kept.
        if !client.password.is_empty() {
            client.sign_in();
        } else if let Some(kept) = client.folder.as_deref().and_then(keep::load) {
            client.resume(kept);
        }
        client
    }

    /// Goes on with a sign-in kept from before, if the server still takes it.
    fn resume(&mut self, kept: Kept) {
        self.address.clone_from(&kept.server);
        self.name.clone_from(&kept.name);
        self.screen = Screen::Loading;
        self.work.start(move || {
            let api = Api::resume(kept.server, kept.name, Secret::new(kept.token));
            let result = api.me();
            Done::Resumed(match result {
                Ok(()) => Ok(api),
                Err(problem) => Err((problem, api.ended())),
            })
        });
    }

    /// Signs out: the sign-in is forgotten here, and ended on the server.
    pub fn sign_out(&mut self) {
        self.leave(true, None);
    }

    /// Goes back to signing in. Whoever's there keeps the address and name to start from.
    fn leave(&mut self, tell_server: bool, problem: Option<String>) {
        self.events = None;
        if let Some(folder) = &self.folder {
            keep::forget(folder);
        }
        if let (Some(api), true) = (self.api.take(), tell_server) {
            self.work.start(move || {
                if let Err(error) = api.sign_out() {
                    log::warn!("The server didn't hear about signing out: {error}");
                }
                Done::Saved
            });
        }
        if let (Screen::Player(_), Some(player)) = (&self.screen, &mut self.player) {
            player.stop();
        }
        (self.behind, self.arrived) = (None, None);
        self.items.clear();
        self.asked.clear();
        self.password.clear();
        self.form = None;
        self.homes_pending = 0;
        self.stale = false;
        self.screen = Screen::Connect { problem, busy: false };
    }

    /// The server accepted this sign-in: keep it, listen for changes, and ask for Home.
    fn signed_in(&mut self, api: Api, keeping: bool) {
        if let (Some(folder), Some(token), true) = (&self.folder, api.token(), keeping) {
            let name = api.name().map_or_else(|| self.name.clone(), str::to_owned);
            keep::save(folder, &Kept { server: api.server().to_owned(), name, token: token.expose().to_owned() });
        }
        // It has done its job, and needn't stay in memory.
        self.password.clear();
        self.events = Some(Events::start(api.clone(), &self.waker));
        self.api = Some(api);
        self.form = None;
        self.screen = Screen::Loading;
        self.ask_for_home();
    }

    /// Something Home shows has changed: ask for it again, and keep the place in it.
    fn refresh_home(&mut self) {
        if self.homes_pending > 0 {
            self.stale = true;
        } else {
            self.form = None;
            self.ask_for_home();
        }
    }

    fn sign_in(&mut self) {
        let server = match address::normalise(&self.address) {
            Ok(server) => server,
            Err(wrong) => {
                self.screen = Screen::Connect { problem: Some(wrong.to_string()), busy: false };
                return;
            }
        };
        self.screen = Screen::Connect { problem: None, busy: true };
        let (name, password) = (self.name.trim().to_owned(), self.password.clone());
        self.work.start(move || {
            let mut api = Api::new(server);
            Done::SignedIn(api.check().and_then(|()| api.sign_in(&name, &password)).map(|()| api))
        });
    }

    /// Asks the server for a code, for a device that's no good for typing on.
    fn pair(&mut self) {
        let server = match address::normalise(&self.address) {
            Ok(server) => server,
            Err(wrong) => {
                self.screen = Screen::Connect { problem: Some(wrong.to_string()), busy: false };
                return;
            }
        };
        self.screen = Screen::Connect { problem: None, busy: true };
        let tv = self.tv;
        self.work.start(move || {
            let api = Api::new(server);
            Done::Pairing(api.check().and_then(|()| api.pair(tv)).map(|pairing| (api, pairing)))
        });
    }

    /// Asks whether someone has approved the code yet.
    fn claim(&mut self) {
        let Screen::Pair(code) = &mut self.screen else { return };
        if code.next_ask.is_none_or(|ask| Instant::now() < ask) {
            return;
        }
        code.next_ask = None;
        let (mut api, pairing) = (code.api.clone(), code.pairing.clone());
        self.work.start(move || Done::Claimed(api.claim(&pairing).map(|approved| approved.then_some(api))));
    }

    /// Asks for Home if it isn't the one for this window: there's none yet, or the window now has another shape.
    fn ask_for_home(&mut self) {
        let (Some(api), Some(viewport)) = (self.api.clone(), self.viewport) else { return };
        let window = Window { form: form_for(&viewport), size: viewport.size, scale: viewport.scale };
        if self.form.replace(window.form) == Some(window.form) {
            return;
        }
        self.homes_pending += 1;
        self.work.start(move || {
            let page = api.home(window).and_then(|page| {
                witty_page::parse(&page).map_err(|error| {
                    log::warn!("A page that can't be read: {error}");
                    "The server's page can't be read. The server or this app may need an update.".to_owned()
                })
            });
            Done::Home(page.map(Box::new))
        });
    }

    fn open(&mut self, screen: Screen) {
        if let Screen::Page(page) = std::mem::replace(&mut self.screen, screen) {
            self.behind = Some(page);
        }
    }

    fn back(&mut self) -> bool {
        match &self.screen {
            Screen::Player(_) => {
                self.save();
                if let Some(player) = &mut self.player {
                    player.stop();
                }
                self.end();
            }
            Screen::Message(_) | Screen::Pair(_) => {}
            _ => return false,
        }
        match self.behind.take() {
            Some(page) => self.screen = Screen::Page(page),
            None => self.screen = Screen::Connect { problem: None, busy: false },
        }
        true
    }

    /// Tells the server the film is over, so it can stop its work on it.
    fn end(&self) {
        let (Screen::Player(film), Some(api)) = (&self.screen, self.api.clone()) else { return };
        let playback = film.playback.clone();
        self.work.start(move || {
            if let Err(error) = api.stop(&playback) {
                log::warn!("The server didn't hear that the film is over: {error}");
            }
            Done::Saved
        });
    }

    fn play(&mut self, item: String, resume: bool) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let playback = api.play(&item, resume);
            Done::Playback(item, playback)
        });
    }

    fn start(&mut self, item: String, playback: Playback) {
        let opened = match &mut self.player {
            Some(player) => {
                player.mute(self.muted);
                if let Some(viewport) = &self.viewport {
                    fill(player.as_mut(), viewport);
                }
                player.open(playback.url.expose(), playback.position_ms as f64 / 1000.0)
            }
            None => Err(self.no_player.clone()),
        };
        let now = Instant::now();
        self.open(match opened {
            Ok(()) => Screen::Player(Film {
                item,
                playback: playback.id,
                duration: playback.runtime_ms.map(|all| all as f64 / 1000.0),
                status: Status::default(),
                controls_until: Some(now + CONTROLS_STAY),
                saved: now,
                next_tick: now + TICK,
            }),
            Err(problem) => Screen::Message(problem),
        });
    }

    fn save(&mut self) {
        let (Screen::Player(film), Some(api)) = (&mut self.screen, self.api.clone()) else { return };
        film.saved = Instant::now();
        let (item, position) = (film.item.clone(), film.status.position);
        if position < SAVE_NOT_BEFORE {
            return;
        }
        self.work.start(move || {
            if let Err(error) = api.progress(&item, position) {
                log::warn!("The place in the film wasn't saved: {error}");
            }
            Done::Saved
        });
    }

    /// Reads the player, saves the place now and then, and hides controls nobody is using.
    fn tick(&mut self) {
        let (Screen::Player(film), Some(player)) = (&mut self.screen, &self.player) else { return };
        let now = Instant::now();
        if now < film.next_tick {
            return;
        }
        film.next_tick = now + TICK;
        film.status = player.status();
        log::debug!("{:?}", film.status);
        if film.status.state == State::Playing && film.controls_until.is_some_and(|until| until <= now) {
            film.controls_until = None;
        }
        match film.status.state {
            State::Ended => drop(self.back()),
            State::Failed => {
                self.back();
                self.open(Screen::Message("This title couldn't be played. The server's log may say why.".into()));
            }
            State::Playing if film.saved.elapsed() >= SAVE_EVERY => self.save(),
            _ => {}
        }
    }

    fn play_pause(&mut self) {
        let (Screen::Player(film), Some(player)) = (&mut self.screen, &mut self.player) else { return };
        match film.status.state {
            State::Paused => player.play(),
            _ => player.pause(),
        }
        film.controls_until = Some(Instant::now() + CONTROLS_STAY);
        film.next_tick = Instant::now() + Duration::from_millis(100);
        film.status = player.status();
        // Someone who pauses may not come back.
        self.save();
    }

    fn skip(&mut self, by: f64) {
        let (Screen::Player(film), Some(player)) = (&mut self.screen, &mut self.player) else { return };
        let end = film.status.duration.unwrap_or(f64::MAX);
        let to = (player.status().position + by).clamp(0.0, end);
        player.seek(to);
        film.status.position = to;
        film.controls_until = Some(Instant::now() + CONTROLS_STAY);
    }

    fn field(&mut self, id: NodeId) -> Option<&mut String> {
        match id {
            _ if id == NodeId::of(ADDRESS) => Some(&mut self.address),
            _ if id == NodeId::of(NAME) => Some(&mut self.name),
            _ if id == NodeId::of(PASSWORD) => Some(&mut self.password),
            _ => None,
        }
    }

    fn finish(&mut self, done: Done, ask: &mut Ask) {
        match done {
            Done::Saved => return,
            Done::Picture(url, picture) => {
                if let Some(picture) = picture {
                    self.artwork.arrived(url, picture);
                    ask.redraw();
                }
                return;
            }
            Done::Pairing(Ok((api, pairing))) => {
                self.screen = Screen::Pair(Code { api, pairing, next_ask: Some(Instant::now() + ASK_EVERY) });
            }
            Done::Pairing(Err(problem)) => self.screen = Screen::Connect { problem: Some(problem), busy: false },
            // Someone went back while the answer was on its way.
            Done::Claimed(_) if !matches!(self.screen, Screen::Pair(_)) => return,
            Done::Claimed(Ok(None)) => {
                if let Screen::Pair(code) = &mut self.screen {
                    code.next_ask = Some(Instant::now() + ASK_EVERY);
                }
                return;
            }
            Done::Claimed(Err(problem)) => {
                self.screen = Screen::Connect { problem: Some(format!("{problem} Ask for a new code.")), busy: false };
            }
            Done::SignedIn(Ok(api)) | Done::Claimed(Ok(Some(api))) => {
                log::info!("Signed in");
                self.signed_in(api, true);
            }
            Done::Resumed(Ok(api)) => {
                log::info!("Still signed in");
                self.signed_in(api, false);
            }
            Done::Resumed(Err((problem, true))) => {
                log::info!("The kept sign-in is over: {problem}");
                self.leave(false, Some("You were signed out. Sign in again.".into()));
            }
            // The server may only be away: the sign-in stays kept.
            Done::Resumed(Err((problem, false))) => {
                self.screen = Screen::Connect { problem: Some(problem), busy: false };
            }
            Done::SignedIn(Err(problem)) => self.screen = Screen::Connect { problem: Some(problem), busy: false },
            // Signed out while it was on its way.
            Done::Home(_) | Done::Items(..) | Done::Playback(..) if self.api.is_none() => return,
            Done::Home(page) => {
                self.homes_pending = self.homes_pending.saturating_sub(1);
                match page {
                    Ok(page) => {
                        log::info!("Home is here");
                        self.arrived = Some(page);
                        self.asked.clear();
                    }
                    Err(problem) if matches!(self.screen, Screen::Loading) => self.screen = Screen::Message(problem),
                    // Home is there to use: a new one failing isn't worth taking it away.
                    Err(problem) => {
                        log::warn!("Home wasn't asked for again: {problem}");
                        return;
                    }
                }
                if std::mem::take(&mut self.stale) {
                    self.refresh_home();
                }
            }
            Done::Items(_, Ok(items)) => self.items.push(*items),
            Done::Items(url, Err(problem)) => {
                // It's asked for again when the row next comes near.
                log::warn!("No items at {url}: {problem}");
                self.asked.remove(&url);
                return;
            }
            Done::Playback(item, Ok(playback)) => self.start(item, playback),
            Done::Playback(_, Err(problem)) => self.open(Screen::Message(problem)),
        }
        ask.refresh();
    }
}

impl App for Client {
    fn attach(&mut self, window: RawWindowHandle) {
        if let Some(player) = &mut self.player {
            player.attach(window);
        }
    }

    fn pictures(&mut self) -> &mut Pictures {
        &mut self.artwork.pictures
    }

    fn sources(&mut self) -> (&mut Pictures, Option<Video<'_>>) {
        let playing = matches!(self.screen, Screen::Player(_));
        let video = self.player.as_mut().filter(|_| playing).and_then(|player| player.frame()).map(|frame| Video {
            width: frame.width,
            height: frame.height,
            pixels: frame.pixels,
            serial: frame.serial,
        });
        (&mut self.artwork.pictures, video)
    }

    fn showing(&mut self, url: &str, width: u32, height: u32) {
        if !self.artwork.showing(url) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let url = url.to_owned();
        self.work.start(move || {
            let bytes = api.fetch(&url).map_err(|error| log::warn!("No picture: {error}")).ok();
            let picture = bytes.and_then(|bytes| decode(&bytes, width, height));
            Done::Picture(url, picture)
        });
    }

    fn next(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        match &self.screen {
            Screen::Page(page) => page.next(scene, from, direction),
            _ => None,
        }
    }

    fn focused(&mut self, scene: &Scene, id: NodeId) {
        if let Screen::Page(page) = &mut self.screen {
            page.focused(scene, id);
        }
    }

    fn reveal(&self, scene: &mut Scene, id: NodeId) {
        match &self.screen {
            Screen::Page(page) => page.reveal(scene, id),
            _ => scene.reveal(id),
        }
    }

    fn scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        self.tv = viewport.tv;
        self.viewport = Some(*viewport);
        self.ask_for_home();
        if let Some(document) = self.arrived.take() {
            let page = Box::new(Page::new(*document, space(viewport), &self.page_theme, text));
            match self.screen {
                Screen::Loading | Screen::Page(_) => self.screen = Screen::Page(page),
                _ => self.behind = Some(page),
            }
        }
        match &mut self.screen {
            Screen::Connect { problem, busy } => {
                let fields = [
                    Field { key: ADDRESS, label: "Server address", value: &self.address, secret: false },
                    Field { key: NAME, label: "Name", value: &self.name, secret: false },
                    Field { key: PASSWORD, label: "Password", value: &self.password, secret: true },
                ];
                screens::connect(viewport, &self.theme, text, &fields, problem.as_deref(), *busy)
            }
            Screen::Pair(code) => screens::pair(viewport, &self.theme, text, &code.pairing.code),
            Screen::Loading => screens::message(viewport, &self.theme, text, "Loading…", false),
            Screen::Message(words) => screens::message(viewport, &self.theme, text, words, true),
            Screen::Page(page) => {
                for items in self.items.drain(..) {
                    page.fill(items, text);
                }
                let scene = page.scene(&space(viewport), before, text);
                for url in page.wanted() {
                    if let (Some(api), true) = (self.api.clone(), self.asked.insert(url.to_owned())) {
                        let url = url.to_owned();
                        self.work.start(move || {
                            let items = api.fetch(&url).and_then(|json| witty_page::parse_items(&json));
                            Done::Items(url, items.map(Box::new))
                        });
                    }
                }
                scene
            }
            Screen::Player(film) => {
                if let Some(player) = &mut self.player {
                    fill(player.as_mut(), viewport);
                }
                let state = film.status.state;
                let playing = Playing {
                    status: if state == State::Loading { "Loading…" } else { "" },
                    paused: state == State::Paused,
                    position: film.status.position,
                    duration: film.duration,
                    controls: film.controls_until.is_some() || state != State::Playing,
                };
                screens::player(viewport, &self.theme, &playing)
            }
        }
    }

    fn act(&mut self, action: Action, ask: &mut Ask) {
        match action {
            Action::Play { item, resume } => return self.play(item, resume),
            Action::Back => drop(self.back()),
            Action::Navigate(_) | Action::Command { .. } => {
                self.open(Screen::Message("This page isn't in the new app yet.".into()));
            }
            Action::App(CONNECT) => self.sign_in(),
            Action::App(PAIR) => self.pair(),
            Action::App(CANCEL) => drop(self.back()),
            Action::App(PLAY_PAUSE) => self.play_pause(),
            Action::App(REWIND) => self.skip(-SKIP),
            Action::App(FORWARD) => self.skip(SKIP),
            Action::App("controls") => {
                if let Screen::Player(film) = &mut self.screen {
                    let show = film.controls_until.is_none();
                    film.controls_until = show.then(|| Instant::now() + CONTROLS_STAY);
                }
            }
            // Return in a field goes on to the next thing, and signs in after the last.
            Action::App(ADDRESS) => ask.focus(NodeId::of(NAME)),
            Action::App(NAME) => ask.focus(NodeId::of(PASSWORD)),
            Action::App(PASSWORD) => self.sign_in(),
            Action::App(other) => log::error!("Nothing does {other}"),
        }
        ask.refresh();
    }

    fn event(&mut self, event: Event, ask: &mut Ask) -> bool {
        let playing = matches!(self.screen, Screen::Player(_));
        let connecting = matches!(self.screen, Screen::Connect { busy: false, .. });
        match event {
            Event::Back => {
                if !self.back() {
                    return false;
                }
            }
            Event::PlayPause if playing => self.play_pause(),
            Event::Left if playing => self.skip(-SKIP),
            Event::Right if playing => self.skip(SKIP),
            Event::Up | Event::Down if playing => {
                if let Screen::Player(film) = &mut self.screen {
                    film.controls_until = Some(Instant::now() + CONTROLS_STAY);
                }
            }
            Event::Type(field, words) if connecting => match self.field(field) {
                Some(field) => field.push_str(&words),
                None => return false,
            },
            Event::Erase(field) if connecting => drop(self.field(field).and_then(String::pop)),
            Event::Hidden => {
                self.save();
                return false;
            }
            _ => return false,
        }
        ask.refresh();
        true
    }

    fn goes_back(&self) -> bool {
        matches!(self.screen, Screen::Player(_) | Screen::Message(_) | Screen::Pair(_))
    }

    fn wake(&mut self, ask: &mut Ask) {
        while let Some(done) = self.work.finished() {
            self.finish(done, ask);
        }
        while let Some(heard) = self.events.as_ref().and_then(Events::heard) {
            match heard {
                Heard::Home => {
                    self.refresh_home();
                }
                Heard::SignedOut => self.leave(false, Some("You were signed out. Sign in again.".into())),
            }
            ask.refresh();
        }
        if self.api.as_ref().is_some_and(Api::ended) {
            self.leave(false, Some("You were signed out. Sign in again.".into()));
            ask.refresh();
        }
        self.claim();
        // Only when mpv says there's a new picture: a film that's paused, or isn't there, draws nothing.
        if self.player.as_ref().is_some_and(|player| player.waiting()) {
            ask.redraw();
        }
        if let Screen::Player(film) = &self.screen {
            let (before, shown) = (film.next_tick, film.controls_until.is_some());
            self.tick();
            // With the controls away there's nothing to draw, so nothing is drawn.
            let changed = match &self.screen {
                Screen::Player(film) => film.next_tick != before && (shown || film.status.state != State::Playing),
                _ => true,
            };
            if changed {
                ask.refresh();
            }
        }
    }

    fn alarm(&self) -> Option<Instant> {
        match &self.screen {
            Screen::Player(film) => Some(film.next_tick),
            Screen::Pair(code) => code.next_ask,
            _ => None,
        }
    }
}
