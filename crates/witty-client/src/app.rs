use std::sync::Arc;
use std::time::{Duration, Instant};

use witty_paint::{Pictures, Pixmap, Text};
use witty_player::{Player, State, Status};
use witty_scene::sdui::{self, Document};
use witty_scene::{Action, NodeId, Scene, Theme};
use witty_shell::{App, Ask, Event, RawWindowHandle, Viewport, Waker};

use crate::address;
use crate::api::{Api, Playback};
use crate::artwork::{Artwork, decode};
use crate::screens::{self, CONNECT, FORWARD, Field, PLAY_PAUSE, Playing, REWIND};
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

enum Done {
    SignedIn(Result<Api, String>),
    Home(Result<Box<Document>, String>),
    Playback(String, Result<Playback, String>),
    Picture(String, Option<Arc<Pixmap>>),
    Saved,
}

enum Screen {
    Connect { problem: Option<String>, busy: bool },
    Loading,
    Page(Box<Document>),
    Message(String),
    Player(Film),
}

struct Film {
    item: String,
    offset: f64,
    duration: Option<f64>,
    status: Status,
    controls_until: Option<Instant>,
    saved: Instant,
    next_tick: Instant,
}

impl Film {
    fn position(&self) -> f64 {
        self.status.position + self.offset
    }
}

fn fill(player: &mut dyn Player, viewport: &Viewport) {
    player.place(0.0, 0.0, viewport.size.0.into(), viewport.size.1.into(), viewport.scale.into());
}

fn form_for(viewport: &Viewport) -> &'static str {
    let (width, height) = viewport.size;
    match () {
        () if viewport.tv => "tv",
        // A phone on its side is still a phone.
        () if width.min(height) < 600.0 => "phone",
        () => "desktop",
    }
}

/// The whole app.
pub struct Client {
    theme: Theme,
    screen: Screen,
    /// Home, while something is open over it.
    behind: Option<Box<Document>>,
    address: String,
    name: String,
    password: String,
    api: Option<Api>,
    artwork: Artwork,
    work: Work<Done>,
    player: Option<Box<dyn Player>>,
    muted: bool,
    /// `None` until there's a window.
    viewport: Option<Viewport>,
    /// The kind of page Home was last asked for.
    form: &'static str,
}

impl Client {
    pub fn new(waker: &Waker, player: Result<Box<dyn Player>, String>) -> Self {
        // For tests and development only: fills the form in, and keeps tests quiet.
        let given = |name: &str| std::env::var(name).unwrap_or_default();
        let mut client = Self {
            theme: Theme::default(),
            screen: Screen::Connect { problem: None, busy: false },
            behind: None,
            address: given("WITTY_ADDRESS"),
            name: given("WITTY_NAME"),
            password: given("WITTY_PASSWORD"),
            api: None,
            artwork: Artwork::default(),
            work: Work::new(waker),
            player: player.map_err(|error| log::warn!("{error}")).ok(),
            muted: std::env::var_os("WITTY_MUTE").is_some(),
            viewport: None,
            form: "",
        };
        if !client.password.is_empty() {
            client.sign_in();
        }
        client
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

    /// Asks for Home if it isn't the one for this window: there's none yet, or the window now has another shape.
    fn ask_for_home(&mut self) {
        let (Some(api), Some(viewport)) = (self.api.clone(), self.viewport) else { return };
        let (form, size) = (form_for(&viewport), viewport.size);
        if self.form == form {
            return;
        }
        self.form = form;
        self.work.start(move || Done::Home(api.home(form, size).and_then(|page| Document::parse(&page)).map(Box::new)));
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
            }
            Screen::Message(_) => {}
            _ => return false,
        }
        match self.behind.take() {
            Some(page) => self.screen = Screen::Page(page),
            None => self.screen = Screen::Connect { problem: None, busy: false },
        }
        true
    }

    fn play(&mut self, item: String, resume: bool) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let playback = api.playback(&item, resume);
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
                player.open(&playback.url, playback.start_at_sec)
            }
            None => Err("This version of the app can't play video here yet.".into()),
        };
        let now = Instant::now();
        self.open(match opened {
            Ok(()) => Screen::Player(Film {
                item,
                offset: playback.time_offset_sec,
                duration: playback.duration_sec,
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
        let (item, position, duration) = (film.item.clone(), film.position(), film.duration);
        if position < SAVE_NOT_BEFORE {
            return;
        }
        self.work.start(move || {
            if let Err(error) = api.progress(&item, position, duration) {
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
            Done::SignedIn(Ok(api)) => {
                log::info!("Signed in");
                // It has done its job, and needn't stay in memory.
                self.password.clear();
                self.api = Some(api);
                self.form = "";
                self.screen = Screen::Loading;
                self.ask_for_home();
            }
            Done::SignedIn(Err(problem)) => self.screen = Screen::Connect { problem: Some(problem), busy: false },
            Done::Home(Ok(page)) => {
                log::info!("Home is here");
                match self.screen {
                    Screen::Loading | Screen::Page(_) => self.screen = Screen::Page(page),
                    _ => self.behind = Some(page),
                }
            }
            Done::Home(Err(problem)) => self.screen = Screen::Message(problem),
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

    fn showing(&mut self, url: &str, width: u32, height: u32) {
        if !self.artwork.showing(url) {
            return;
        }
        let Some(api) = self.api.clone() else { return };
        let url = url.to_owned();
        self.work.start(move || {
            let bytes = api.picture(&url).map_err(|error| log::warn!("No picture: {error}")).ok();
            let picture = bytes.and_then(|bytes| decode(&bytes, width, height));
            Done::Picture(url, picture)
        });
    }

    fn scene(&mut self, viewport: &Viewport, text: &mut Text) -> Scene {
        self.viewport = Some(*viewport);
        self.ask_for_home();
        match &self.screen {
            Screen::Connect { problem, busy } => {
                let fields = [
                    Field { key: ADDRESS, label: "Server address", value: &self.address, secret: false },
                    Field { key: NAME, label: "Name", value: &self.name, secret: false },
                    Field { key: PASSWORD, label: "Password", value: &self.password, secret: true },
                ];
                screens::connect(viewport, &self.theme, text, &fields, problem.as_deref(), *busy)
            }
            Screen::Loading => screens::message(viewport, &self.theme, text, "Loading…", false),
            Screen::Message(words) => screens::message(viewport, &self.theme, text, words, true),
            Screen::Page(page) => sdui::layout(page, viewport.size, viewport.insets, &self.theme, text),
            Screen::Player(film) => {
                if let Some(player) = &mut self.player {
                    fill(player.as_mut(), viewport);
                }
                let state = film.status.state;
                let playing = Playing {
                    status: if state == State::Loading { "Loading…" } else { "" },
                    paused: state == State::Paused,
                    position: film.position(),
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
            Action::Navigate(_) => {
                self.open(Screen::Message("This page isn't in the new app yet.".into()));
            }
            Action::App(CONNECT) => self.sign_in(),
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
        matches!(self.screen, Screen::Player(_) | Screen::Message(_))
    }

    fn wake(&mut self, ask: &mut Ask) {
        while let Some(done) = self.work.finished() {
            self.finish(done, ask);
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
            _ => None,
        }
    }
}
