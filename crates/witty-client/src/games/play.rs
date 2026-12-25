//! One game on the screen: getting it ready, its connection and the ways around one that breaks, the hands on it, its menu
//! and its end. It knows no window: the app tells it what was done and draws what it says (`screens/games.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use witty_game::{Loss, Pad, Picture, Start, Stats, Stream, Told, Way};
use witty_scene::Rect;
use witty_shell::{Held, Input, MOUSE, Phase, Rumble, Sense, Waker};

use super::keys::{self, Hot, Hotkeys};
use super::link::{Begun, Emulated, Friend, Line, Link, Showing, Step};
use super::pc::{self, Pc, Plan};
use super::moonlight;
use super::touch::{self, Grip};
use super::wire::{self, Controls, Item, Layout, Save, Session, Table, Values, Want};
use super::words::Problem;
use crate::api::Api;
use crate::api::games::Refused;
use crate::work::Work;

/// How often a lost connection is tried again, and how much longer each wait is than the one before.
const TRIES: u32 = 8;
const LONGER: Duration = Duration::from_secs(2);
/// A break shorter than this isn't said.
const QUIET: Duration = Duration::from_millis(1500);
/// A game that is running brings pictures all the time: this long without one, and the connection is made again.
const STALL: Duration = Duration::from_secs(4);
/// A game that ends by itself is started again once in this long.
const RESTART: Duration = Duration::from_secs(120);
/// A remote's button says only that it was pressed: the game sees it held this long.
const TAP: Duration = Duration::from_millis(110);
/// A remote's Play/Pause, as the key it is.
const PLAY_PAUSE: &str = "MediaPlayPause";
/// How far Rewind in the menu goes back.
const REWIND: Duration = Duration::from_secs(3);
const NOTE: Duration = Duration::from_secs(4);
/// The players one device can hold.
const PLAYERS: u8 = 4;
/// The most the module has players for, and the most a memory card file may be.
const MOST_PORTS: u64 = 8;
const LARGEST_CARD: u64 = 64 * 1024 * 1024;
/// A controller says that its battery is low from here down.
const LOW: u8 = 20;

/// Where it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// On its way: what happens now, and how far it is.
    Coming(Step),
    Playing,
    /// The connection broke, and is made again. The last picture stays.
    Again,
    Trouble(Problem),
    /// It is being saved, or ended.
    Leaving(&'static str),
    /// It is over, with a word about why.
    Over(String),
    /// The ways there are to play a PC's game.
    Choose(Box<Plan>),
}

/// A game no console core runs: on someone's own PC, or in a standalone emulator.
pub enum Apart {
    Pc(Pc),
    Emulator(Box<Emulated>),
}

/// What can be chosen of a PC's plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Method(usize),
    Start,
    Wake,
    Setup,
    Get,
    Again,
}

/// A page of the game's menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Main,
    Load,
    Save,
    /// One save of a person's own.
    One(i64),
    /// Naming a save: a new one in this slot, or one that is there.
    Name { slot: i64, new: bool, words: String },
    Discs,
    /// The game's own save: its memory card or cartridge.
    Card,
    /// Typing the code of another person's game.
    Code { words: String },
    Connection,
    Picture,
    Players,
    /// What the player at this port, from 0, has plugged in.
    Kind(u8),
    /// Whether to, before it is done.
    Sure(Sure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sure {
    QuitUnsaved,
    Reset,
    Replace(i64),
    Load(i64),
    Delete(i64),
    /// To put the chosen file in place of the game's own save.
    Card,
    /// To close a PC's or an emulator's game.
    End,
    /// It couldn't be saved.
    SaveFailed,
}

/// Moving the parts of the drawn pad.
#[derive(Clone, Debug, PartialEq)]
pub struct Editing {
    pub layout: Layout,
    /// The one that is chosen, by its key.
    pub chosen: Option<String>,
    finger: Option<(u64, f32, f32)>,
    /// Moving one face button moves them all.
    pub together: bool,
}

enum Done {
    Step(Step),
    Begun(Result<Box<Begun>, Problem>),
    Way(u32, Result<Way, Loss>),
    Acted(Result<Value, Refused>, After),
    Saves(Result<Vec<Save>, Refused>),
    Players(Result<(Table, Vec<Friend>), Refused>),
    Code(Result<String, Refused>),
    Left(Result<(), Refused>, bool),
    Planned(Result<Box<Plan>, Problem>),
    PcBegun(Result<Session, Problem>),
    PcStarted(Result<(String, Vec<String>), Problem>),
    Woken(Result<String, Problem>),
    Emulating(Result<Box<Emulated>, Problem>),
    /// The game's own save, to be kept on this device.
    CardOut(Result<Vec<u8>, Refused>),
    /// A file that was chosen to go in its place.
    CardChosen(Result<Option<Vec<u8>>, String>),
    CardIn(Result<(), String>),
}

/// What is said or done once the module did what was asked.
enum After {
    Nothing,
    Say(String),
    Saves,
    Speed,
    Players,
    Screens,
    /// A port and the kind of controller that is in it now.
    Plugged(u8, u32),
}

/// What the app is to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// It is over: back to where the game was opened, or to this page.
    Leave(Option<String>),
    Say(String, bool),
    /// The module's own view is to be opened in place of this screen.
    Module(String),
    Link(String),
    /// A file of the game's to keep on this device, with its name.
    Keep(String, Vec<u8>),
}

struct Hooked {
    held: Held,
    port: u8,
    way: keys::Way,
    motors: [f32; 2],
    warned: bool,
}

pub struct Game {
    want: Want,
    api: Api,
    device: &'static str,
    waker: Waker,
    work: Work<Done>,
    alive: Arc<AtomicBool>,
    quiet: bool,
    pub stage: Stage,

    link: Option<Link>,
    pub apart: Option<Apart>,
    /// The last plan of a PC's game, and whether its setup steps are shown.
    plan: Option<Box<Plan>>,
    pub setup_shown: bool,
    /// The steps for playing a PC's game from another app, while they stand on the panel.
    pub how: Vec<String>,
    /// The module's view may be used to play here.
    web: bool,
    pub item: Item,
    pub session: Session,
    pub controls: Controls,
    pub values: Values,
    /// The seat in someone else's game.
    pub seat: Option<i64>,
    /// The file that waits for a yes to become the game's own save.
    card: Option<Vec<u8>>,

    stream: Option<Stream>,
    pub line: Line,
    /// The way the person chose. `None` finds the best that works.
    pub chosen_line: Option<Line>,
    /// Counts the connections, so an answer about an old one is told apart.
    round: u32,
    tries: u32,
    /// When a connection has to have brought a picture, or is to be made again.
    due: Option<Instant>,
    /// When the last picture of this connection came, or when the game was last let go on.
    seen: Option<Instant>,
    lost_at: Option<Instant>,
    waiting: bool,
    restarted: Option<Instant>,
    info: Value,
    pub picture: Option<Arc<Picture>>,
    fresh: bool,
    pub stats: Stats,
    pub server_stats: Value,
    pub numbers: bool,
    screen: (u32, u32),

    pads: Vec<Hooked>,
    /// This device's own battery, and whether it was said to be low.
    pub power: Option<(u8, bool)>,
    power_said: bool,
    keyboard: keys::Way,
    keys_down: BTreeSet<String>,
    hot_down: BTreeMap<String, Hot>,
    taps: Vec<(&'static str, Instant)>,
    fingers: BTreeMap<u64, (Grip, f32, f32)>,
    hotkeys: Hotkeys,
    sent: [Pad; 8],
    ports: Vec<u8>,
    /// The ports that were looked at for a new player, one bit each: each is plugged in by itself only once.
    plugged_for: u8,
    started: Instant,
    menu_held: bool,
    /// What an Apple TV's own remote holds of OK and Play/Pause.
    remote_down: [bool; 2],
    /// Each port's buttons that were down when the menu closed: the game hears them once they were let go.
    spent: [u16; 8],
    start_hold: keys::StartHold,
    /// How often the menu was opened here.
    pub menus: u32,
    rumbles: Vec<Rumble>,
    /// The players whose controller's movement the game reads.
    moved: BTreeSet<u8>,
    moved_at: Instant,
    /// The game's lights that are on.
    lights: Option<BTreeSet<i64>>,
    sensed: Sense,

    /// Whether the drawn pad shows. `None` goes by whether a finger is used.
    pub touch: Option<bool>,
    finger_seen: bool,
    pub layout: Layout,
    portrait: bool,
    /// Where things were in the last scene.
    pub area: Rect,
    pub shown_at: Rect,
    /// The screen effects of the picture, as the last scene had it.
    pub effects: Option<witty_paint::Effects>,

    pub menu: Option<Page>,
    /// The menu page changed, so focus goes to its first tile.
    pub turned: bool,
    pub editing: Option<Editing>,
    /// Where the buttons for moving the pad are, which a finger means before what is under them.
    pub edit_bar: Rect,
    /// What the tiles of the menu on the screen do, in their order.
    pub tiles: Vec<super::menu::Do>,
    pub saves: Vec<Save>,
    pub table: Table,
    pub friends: Vec<Friend>,
    pub speed: f64,
    pub rewinding: Option<Instant>,
    slow: bool,
    paused: bool,
    hidden: bool,
    pub muted: bool,
    pub note: Option<(String, bool, Instant)>,
    next: Vec<Next>,
    /// A page to go to once the game is saved and over.
    then: Option<String>,
}

impl Game {
    pub fn open(api: Api, want: Want, device: &'static str, waker: &Waker, quiet: bool) -> Self {
        let mut game = Self::new(api, want, device, waker, quiet);
        game.begin();
        game
    }

    /// A game on someone's own PC: first what can be done about it here. `web` says that "Play here" may open the
    /// module's view.
    pub fn open_pc(api: Api, item: String, name: String, device: &'static str, waker: &Waker, quiet: bool, web: bool) -> Self {
        let want = Want { item: item.clone(), ..Want::default() };
        let mut game = Self::new(api.clone(), want, device, waker, quiet);
        game.apart = Some(Apart::Pc(Pc::new(api, item)));
        game.item.title = name;
        game.web = web;
        // There is one way the PC's picture comes.
        game.chosen_line = Some(Line::Direct);
        game.hotkeys = Hotkeys::default();
        game.begin();
        game
    }

    fn new(api: Api, want: Want, device: &'static str, waker: &Waker, quiet: bool) -> Self {
        let none = Rect::new(0.0, 0.0, 0.0, 0.0);
        Self {
            want,
            api,
            device,
            waker: waker.clone(),
            work: Work::with(waker, 2),
            alive: Arc::new(AtomicBool::new(true)),
            quiet,
            stage: Stage::Coming(Step::new("Getting the game ready…")),
            link: None,
            apart: None,
            plan: None,
            setup_shown: false,
            how: Vec::new(),
            web: false,
            item: Item::default(),
            session: Session::default(),
            controls: Controls::default(),
            values: Values::default(),
            seat: None,
            card: None,
            stream: None,
            line: Line::Direct,
            chosen_line: None,
            round: 0,
            tries: 0,
            due: None,
            seen: None,
            lost_at: None,
            waiting: false,
            restarted: None,
            info: Value::Null,
            picture: None,
            fresh: false,
            stats: Stats::default(),
            server_stats: Value::Null,
            numbers: false,
            screen: (1920, 1080),
            pads: Vec::new(),
            power: None,
            power_said: false,
            keyboard: keys::Way::default(),
            keys_down: BTreeSet::new(),
            hot_down: BTreeMap::new(),
            taps: Vec::new(),
            fingers: BTreeMap::new(),
            hotkeys: Hotkeys::default(),
            sent: Default::default(),
            ports: Vec::new(),
            plugged_for: 0,
            started: Instant::now(),
            menu_held: false,
            remote_down: [false; 2],
            spent: [0; 8],
            start_hold: keys::StartHold::default(),
            menus: 0,
            rumbles: Vec::new(),
            moved: BTreeSet::new(),
            moved_at: Instant::now(),
            lights: None,
            sensed: Sense::default(),
            touch: None,
            finger_seen: false,
            layout: Layout::new(),
            portrait: false,
            area: none,
            shown_at: none,
            effects: None,
            menu: None,
            turned: false,
            editing: None,
            edit_bar: none,
            tiles: Vec::new(),
            saves: Vec::new(),
            table: Table::default(),
            friends: Vec::new(),
            speed: 1.0,
            rewinding: None,
            slow: false,
            paused: false,
            hidden: false,
            muted: false,
            note: None,
            next: Vec::new(),
            then: None,
        }
    }

    /// "tv", "phone", "desktop" or "tablet".
    pub fn device(&self) -> &'static str {
        self.device
    }

    fn begin(&mut self) {
        self.how.clear();
        self.stage = Stage::Coming(Step::new("Getting the game ready…"));
        let (api, want, device) = (self.api.clone(), self.want.clone(), self.device);
        if let Some(Apart::Pc(pc)) = &self.apart {
            let (pc, tv) = (pc.clone(), device == "tv");
            self.work.start(move || Done::Planned(pc.plan(tv).map(Box::new)));
            return;
        }
        let step = self.stepper();
        if let Some(emulator) = want.emulator.clone() {
            self.work.start(move || Done::Emulating(Link::emulator(api, &want.item, &emulator, &step).map(Box::new)));
            return;
        }
        self.work.start(move || Done::Begun(Link::begin(api, &want, device, &step).map(Box::new)));
    }

    /// Says how a long start goes, and answers whether anyone still waits for it.
    fn stepper(&self) -> impl Fn(Step) -> bool + Send + 'static {
        let (say, waker, alive) = (self.work.sender(), self.waker.clone(), self.alive.clone());
        move |step| {
            _ = say.send(Done::Step(step));
            waker.wake();
            alive.load(Ordering::Acquire)
        }
    }

    /// Starts the PC's game, with or without a stream of it here.
    fn pc_start(&mut self, stream: bool) {
        let Some(Apart::Pc(pc)) = &self.apart else { return };
        let (pc, screen, step) = (pc.clone(), self.screen, self.stepper());
        self.how.clear();
        self.stage = Stage::Coming(Step::new("Starting the game on the PC…"));
        self.turned = true;
        if stream {
            self.work.start(move || Done::PcBegun(pc.stream(screen, &step)));
        } else {
            self.work.start(move || Done::PcStarted(pc.start(&step)));
        }
    }

    /// The choices of a plan, with their words.
    pub fn choices(&self) -> Vec<(Choice, String)> {
        let Stage::Choose(plan) = &self.stage else { return Vec::new() };
        let mut choices: Vec<(Choice, String)> = plan
            .methods
            .iter()
            .enumerate()
            .take(4)
            .map(|(at, method)| {
                let usual = match method.kind.as_str() {
                    "client" => "Play here",
                    "steps" => "How to play from another app",
                    _ => "Open in Moonlight",
                };
                (Choice::Method(at), if method.label.is_empty() { usual.into() } else { method.label.clone() })
            })
            .collect();
        let rig = if plan.rig.name.is_empty() { "the PC" } else { &plan.rig.name };
        choices.push((Choice::Start, format!("Start it on {rig}")));
        if plan.rig.can_wake {
            choices.push((Choice::Wake, "Wake PC".into()));
        }
        if !plan.setup.is_empty() {
            let words = if self.setup_shown { "Hide the setup steps" } else { "How to set up Moonlight" };
            choices.push((Choice::Setup, words.into()));
        }
        // A TV has nowhere to fetch it from.
        if let Some(install) = plan.install.as_ref().filter(|install| !install.url.is_empty() && self.device != "tv") {
            let name = if install.name.is_empty() { "Moonlight" } else { &install.name };
            choices.push((Choice::Get, format!("Get {name}")));
        }
        if !plan.ready {
            choices.push((Choice::Again, "Check again".into()));
        }
        choices
    }

    pub fn choose(&mut self, at: usize) {
        let Some((choice, _)) = self.choices().into_iter().nth(at) else { return };
        let Stage::Choose(plan) = self.stage.clone() else { return };
        match choice {
            Choice::Method(at) => {
                let Some(method) = plan.methods.get(at) else { return };
                match method.kind.as_str() {
                    "client" if self.web => {
                        let to = format!("/views/{}/play?item={}", pc::MODULE, crate::api::encode(&self.want.item));
                        self.next.push(Next::Module(to));
                    }
                    "client" => self.pc_start(true),
                    "steps" => {
                        self.how = if self.how.is_empty() { method.steps.clone() } else { Vec::new() };
                        (self.setup_shown, self.turned) = (false, true);
                    }
                    _ => match moonlight::open(method) {
                        Ok(()) => self.say("Moonlight is opening.".into(), false),
                        Err(words) => self.say(words, true),
                    },
                }
            }
            Choice::Start => self.pc_start(false),
            Choice::Wake => {
                let Some(Apart::Pc(pc)) = &self.apart else { return };
                let (pc, rig) = (pc.clone(), plan.rig.id);
                self.work.start(move || Done::Woken(pc.wake(rig)));
            }
            Choice::Setup => {
                self.how.clear();
                self.setup_shown = !self.setup_shown;
                self.turned = true;
            }
            Choice::Get => {
                if let Some(install) = &plan.install {
                    self.next.push(Next::Link(install.url.clone()));
                }
            }
            Choice::Again => {
                self.stage = Stage::Coming(Step::new("Checking the PC…"));
                self.begin();
            }
        }
    }

    fn connect(&mut self, line: Line, wait: Duration) {
        if self.link.is_none() && self.apart.is_none() {
            return;
        }
        (self.stream, self.seen) = (None, None);
        self.sent = Default::default();
        self.line = line;
        self.round += 1;
        self.waiting = !wait.is_zero();
        let round = self.round;
        if self.waiting {
            self.due = Some(Instant::now() + wait);
            return;
        }
        self.due = Some(Instant::now() + line.patience() + Duration::from_secs(20));
        let showing = Showing {
            width: self.screen.0,
            height: self.screen.1,
            latency: self.values.words("emulation.latency").to_owned(),
            ports: self.ports.clone(),
        };
        let sid = self.session.id.clone();
        match &self.apart {
            Some(Apart::Pc(pc)) => {
                let pc = pc.clone();
                self.work.start(move || Done::Way(round, pc.way(&sid)));
            }
            Some(Apart::Emulator(emulated)) => {
                let emulated = emulated.clone();
                self.work.start(move || Done::Way(round, emulated.way(line, &showing)));
            }
            None => {
                let Some(link) = self.link.clone() else { return };
                self.work.start(move || Done::Way(round, link.way(&sid, line, &showing)));
            }
        }
    }

    fn came(&mut self, begun: Begun) {
        let Begun { link, item, session, controls, values, seat } = begun;
        self.link = Some(link);
        if self.want.code.is_some() && !item.id.is_null() {
            self.want.item = item.id.as_str().map_or_else(|| item.id.to_string(), str::to_owned);
        }
        (self.item, self.session, self.controls, self.values, self.seat) = (item, session, controls, values, seat);
        self.hotkeys = Hotkeys::new(&self.values);
        self.keyboard = keys::Way::keyboard(&self.controls, self.device == "tv");
        self.numbers = self.values.on("osd.on", false);
        self.muted = self.values.on("audio.mute", false);
        self.layout = touch::layout(&self.controls, self.portrait);
        self.ports = vec![self.first_port()];
        self.plugged_for = 0;
        let held: Vec<Held> = std::mem::take(&mut self.pads).into_iter().map(|pad| pad.held).collect();
        self.take_pads(held);
        if !self.session.notices.is_empty() {
            self.say(self.session.notices.join(" "), false);
        }
        self.stage = Stage::Coming(Step::new("Connecting to this device…"));
        self.connect(self.first_line(), Duration::ZERO);
    }

    /// The way that is tried first: from away, the one that goes through the connection the app keeps.
    fn first_line(&self) -> Line {
        let away = || witty_player::way::through(self.api.server()).is_some();
        self.chosen_line.unwrap_or_else(|| if away() { Line::Socket } else { Line::Direct })
    }

    /// The way after this one, of those this kind of game has.
    fn next_line(&self) -> Option<Line> {
        let next = self.line.next();
        match self.apart {
            Some(Apart::Pc(_)) => None,
            Some(Apart::Emulator(_)) => next.filter(|next| *next != Line::Pictures),
            None => next,
        }
    }

    /// A PC's game or an emulator's is ready: a controller as most have, and no console's saves or states.
    fn came_apart(&mut self, session: Session) {
        self.session = session;
        self.controls = pc::controls();
        self.keyboard = keys::Way::keyboard(&self.controls, self.device == "tv");
        self.layout = touch::layout(&self.controls, self.portrait);
        self.ports = vec![0];
        let held: Vec<Held> = std::mem::take(&mut self.pads).into_iter().map(|pad| pad.held).collect();
        self.take_pads(held);
        self.stage = Stage::Coming(Step::new("Connecting to this device…"));
        self.connect(self.first_line(), Duration::ZERO);
    }

    /// The player this device is first: 0 in this person's own game, and the seat's in another's.
    fn first_port(&self) -> u8 {
        self.seat.map_or(0, |seat| u8::try_from(seat).unwrap_or(0).min(7))
    }

    pub fn say(&mut self, words: String, bad: bool) {
        self.note = Some((words.clone(), bad, Instant::now() + NOTE));
        self.next.push(Next::Say(words, bad));
    }

    // ---- what comes back ----

    /// Looks at what has happened. `(scene, picture)`: whether the screen is to be made again, or only drawn.
    pub fn wake(&mut self) -> (bool, bool) {
        let mut changed = false;
        while let Some(done) = self.work.finished() {
            changed = true;
            self.done(done);
        }
        let told = self.stream.as_ref().map(Stream::told).unwrap_or_default();
        for told in told {
            changed = true;
            self.told(told);
        }
        let mut picture = false;
        if let Some(stream) = &self.stream {
            let stats = stream.stats();
            if stats != self.stats {
                self.stats = stats;
                changed |= self.numbers;
            }
            if let Some(newest) = stream.picture()
                && self.picture.as_ref().is_none_or(|shown| !Arc::ptr_eq(shown, &newest))
            {
                let shape = |picture: &Picture| (picture.width, picture.height);
                changed |= self.picture.as_deref().map(shape) != Some(shape(&newest));
                self.picture = Some(newest);
                (picture, self.fresh) = (true, true);
                let hints = self.values.on("controller.hints", true);
                if hints && self.only_remote() && self.device == "tv" && self.started_once() {
                    self.say(self.remote_words(), false);
                }
                // Also after a break that was too short to be said.
                (self.due, self.lost_at, self.tries) = (None, None, 0);
                self.seen = Some(Instant::now());
                if matches!(self.stage, Stage::Coming(_) | Stage::Again) {
                    // As a game starts, whose profile plays it is said once.
                    if matches!(self.stage, Stage::Coming(_)) {
                        let used: Vec<String> = self
                            .pads
                            .iter()
                            .filter(|pad| !pad.way.profile.is_empty())
                            .map(|pad| format!("Player {}: {}", pad.port + 1, pad.way.profile))
                            .collect();
                        if !used.is_empty() {
                            self.say(used.join(". "), false);
                        }
                    }
                    self.stage = Stage::Playing;
                    changed = true;
                    self.plug_new();
                    self.hold(self.menu.is_some());
                    // Only a console with two screens answers this with anything.
                    if self.session.screens.is_none() && self.apart.is_none() {
                        self.ask_screens();
                    }
                }
            }
        }
        changed |= self.tick(Instant::now());
        (changed, picture)
    }

    /// Whether no controller is here: none at all, or only the TV's own remote.
    fn only_remote(&self) -> bool {
        self.pads.iter().all(|pad| is_remote(&pad.held))
    }

    /// What someone with only a TV's remote is told as the game starts.
    fn remote_words(&self) -> String {
        let id = self.keyboard.target(PLAY_PAUSE);
        let button = self.controls.targets.iter().find(|target| Some(target.id) == id);
        let (has, does) = match button {
            Some(target) if !target.label.is_empty() => {
                (", OK and Play/Pause", format!(" Play/Pause is the {} button.", target.label))
            }
            Some(_) => (", OK and Play/Pause", String::new()),
            None => (" and OK", String::new()),
        };
        format!("A remote has only arrows{has}.{does} Connect a controller for every button. Menu or Back opens the menu.")
    }

    /// The first picture there ever was of this game, and not one after a break.
    fn started_once(&self) -> bool {
        self.tries == 0 && matches!(self.stage, Stage::Coming(_))
    }

    fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        if self.due.is_some_and(|due| due <= now) {
            self.due = None;
            changed = true;
            if self.waiting {
                self.connect(self.line, Duration::ZERO);
            } else {
                self.broken(Loss::Unreachable("No picture came.".into()));
            }
        }
        if self.stalls().is_some_and(|at| at <= now) {
            changed = true;
            self.broken(Loss::Unreachable("The picture stopped.".into()));
        }
        // A break long enough to be worth a word.
        if self.lost_at.is_some_and(|at| now >= at + QUIET) && self.stage == Stage::Playing {
            self.stage = Stage::Again;
            changed = true;
        }
        if self.rewinding.is_some_and(|until| until <= now) {
            self.rewinding = None;
            self.act(json!({"type": "rewind", "on": false}), After::Nothing);
            changed = true;
        }
        if self.note.as_ref().is_some_and(|(.., until)| *until <= now) {
            self.note = None;
            changed = true;
        }
        if self.taps.iter().any(|(_, until)| *until <= now) {
            self.taps.retain(|(_, until)| *until > now);
            self.send();
        }
        if self.turbo() {
            self.send();
        }
        if self.start_hold.over(now) && self.playing() {
            self.menu_held = true;
            self.open_menu();
            changed = true;
        }
        changed
    }

    pub fn alarm(&self) -> Option<Instant> {
        let turbo = self.turbo().then(|| Instant::now() + Duration::from_millis(16));
        let quiet = self.lost_at.filter(|_| self.stage == Stage::Playing).map(|at| at + QUIET);
        let note = self.note.as_ref().map(|(.., until)| *until);
        let taps = self.taps.iter().map(|(_, until)| *until).min();
        [self.due, self.stalls(), turbo, quiet, note, taps, self.rewinding, self.start_hold.due()]
            .into_iter()
            .flatten()
            .min()
    }

    /// When the picture counts as stopped. Only for this person's own console game while it runs: a paused one, one
    /// others can pause, and a PC's still screen may rightly bring nothing.
    fn stalls(&self) -> Option<Instant> {
        let running = self.stream.is_some()
            && self.stage == Stage::Playing
            && self.menu.is_none()
            && !self.paused
            && !self.hidden
            && self.apart.is_none()
            && self.alone();
        self.seen.filter(|_| running).map(|at| at + STALL)
    }

    fn turbo(&self) -> bool {
        self.playing() && (self.keyboard.repeats() || self.pads.iter().any(|pad| pad.way.repeats()))
    }

    fn done(&mut self, done: Done) {
        match done {
            Done::Step(step) => {
                if matches!(self.stage, Stage::Coming(_)) && self.link.is_none() && self.session.id.is_empty() {
                    self.stage = Stage::Coming(step);
                }
            }
            Done::Planned(Ok(plan)) => {
                if !plan.game.title.is_empty() {
                    self.item.title = plan.game.title.clone();
                }
                self.plan = Some(plan.clone());
                (self.stage, self.turned) = (Stage::Choose(plan), true);
            }
            Done::Planned(Err(problem)) | Done::PcBegun(Err(problem)) | Done::Emulating(Err(problem)) => {
                self.stage = Stage::Trouble(problem);
            }
            Done::PcBegun(Ok(session)) => self.came_apart(session),
            Done::Woken(Ok(note)) => self.say(note, false),
            Done::Woken(Err(problem)) => self.say(problem.body, true),
            Done::PcStarted(Ok((note, steps))) => {
                self.how = steps;
                (self.stage, self.turned) = (Stage::Over(note), true);
            }
            Done::PcStarted(Err(problem)) => self.stage = Stage::Trouble(problem),
            Done::Emulating(Ok(emulated)) => {
                let told = &emulated.session;
                self.item.title = told.name.clone();
                let session = Session {
                    id: told.id.clone(),
                    title: told.name.clone(),
                    width: told.width,
                    height: told.height,
                    notices: told.notices.clone(),
                    ..Session::default()
                };
                if !told.notices.is_empty() {
                    self.say(told.notices.join(" "), false);
                }
                self.apart = Some(Apart::Emulator(emulated));
                self.came_apart(session);
            }
            Done::Begun(Ok(begun)) => self.came(*begun),
            Done::Begun(Err(problem)) => {
                let problem = if self.device == "tv" { problem.on_tv() } else { problem };
                self.stage = Stage::Trouble(problem);
            }
            Done::Way(round, _) if round != self.round => {}
            Done::Way(_, Err(loss)) => self.broken(loss),
            Done::Way(_, Ok(way)) => {
                let waker = self.waker.clone();
                let start = Start {
                    way,
                    within: self.line.patience(),
                    hold_ms: self.values.hold_ms(),
                    pace: self.values.pace(),
                    volume: self.volume(),
                    quiet: self.quiet,
                };
                self.due = Some(Instant::now() + self.line.patience());
                self.stream = Some(Stream::open(start, move || waker.wake()));
                if matches!(self.stage, Stage::Coming(_)) {
                    self.stage = Stage::Coming(Step::new("Waiting for the first picture…"));
                }
            }
            Done::Acted(Ok(answer), after) => match after {
                After::Nothing => {}
                After::Say(words) => self.say(words, false),
                After::Saves => {
                    self.say("Saved.".into(), false);
                    self.load_saves();
                }
                After::Speed => {
                    self.speed = answer.get("speed").and_then(Value::as_f64).unwrap_or(self.speed);
                }
                After::Players => self.load_players(),
                After::Plugged(port, kind) => {
                    if let Some(one) = self.session.devices.iter_mut().find(|one| one.port == port) {
                        one.current = kind;
                    }
                }
                After::Screens => {
                    if let Some(screens) = answer.get("screens").and_then(|now| serde_json::from_value(now.clone()).ok()) {
                        self.session.screens = Some(screens);
                    }
                }
            },
            Done::Acted(Err(_), After::Screens) if self.menu.is_none() && self.session.screens.is_none() => {}
            Done::Acted(Err(refused), after) => {
                if matches!(after, After::Speed) {
                    self.speed = 1.0;
                }
                let words = if refused.words.is_empty() { "That didn’t work.".into() } else { refused.words };
                self.say(words, true);
            }
            Done::Saves(Ok(saves)) => self.saves = saves,
            Done::Saves(Err(refused)) => self.say(refused.words, true),
            Done::Players(Ok((table, friends))) => {
                let code = std::mem::take(&mut self.table.code);
                (self.table, self.friends) = (table, friends);
                if self.table.code.is_empty() {
                    self.table.code = code;
                }
            }
            Done::Players(Err(refused)) => self.say(refused.words, true),
            Done::CardOut(Ok(file)) if !file.is_empty() => {
                let title = if self.item.title.is_empty() { &self.session.title } else { &self.item.title };
                let kept: String = title.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(80).collect();
                let kept = if kept.trim().is_empty() { "game" } else { kept.trim() };
                self.next.push(Next::Keep(format!("{kept}.srm"), file));
            }
            Done::CardOut(Ok(_)) => self.say("This game hasn’t saved anything of its own yet.".into(), true),
            Done::CardOut(Err(refused)) => {
                let words = if refused.words.is_empty() {
                    "This game has no save of its own yet.".into()
                } else {
                    refused.words
                };
                self.say(words, true);
            }
            Done::CardChosen(Ok(Some(file))) if !file.is_empty() => {
                // The game waits behind the question.
                self.open_menu();
                if self.menu.is_some() {
                    self.card = Some(file);
                    self.open_page(Page::Sure(Sure::Card));
                }
            }
            Done::CardChosen(Ok(_)) => {}
            Done::CardChosen(Err(words)) => self.say(words, true),
            Done::CardIn(result) => {
                // The game was closed with a state saved: it goes on from there when the file didn't go in, and starts
                // from its title screen when it did, so that the new save is read.
                let failed = result.is_err();
                if let Err(words) = result {
                    self.say(words, true);
                }
                self.start_again(failed, self.want.safe);
            }
            Done::Code(Ok(code)) => self.table.code = code,
            Done::Code(Err(refused)) => self.say(refused.words, true),
            Done::Left(Err(refused), true) if refused.status != 404 => {
                // Not saved: the game still runs, and the person decides.
                self.stage = Stage::Playing;
                self.then = None;
                self.say(refused.words, true);
                self.open_page(Page::Sure(Sure::SaveFailed));
            }
            Done::Left(..) => {
                let to = self.then.take();
                self.next.push(Next::Leave(to));
            }
        }
    }

    fn told(&mut self, told: Told) {
        match told {
            Told::Open(info) => {
                self.note_shape(&info);
                let list = |key: &str| info.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
                self.moved.clear();
                list("motion").iter().for_each(|want| self.note_motion(want));
                list("leds").iter().for_each(|light| self.note_light(light));
                self.info = info;
                if let Some(stream) = &self.stream {
                    stream.words(json!({"type": "stats", "on": self.numbers}));
                }
                self.seated();
                self.send();
            }
            Told::Lost(loss) => self.broken(loss),
            Told::Event(event) => self.event(&event),
        }
    }

    fn note_shape(&mut self, event: &Value) {
        let number = |key: &str| event.get(key).and_then(Value::as_f64);
        if let Some(width) = number("width").filter(|width| *width > 0.0) {
            self.session.width = width as u32;
        }
        if let Some(height) = number("height").filter(|height| *height > 0.0) {
            self.session.height = height as u32;
        }
        if let Some(aspect) = number("aspect") {
            self.session.aspect = aspect as f32;
        }
        if let Some(turns) = event.get("turns").and_then(Value::as_i64) {
            self.session.turns = turns as i32;
        }
        self.turn();
    }

    /// Quarter turns with the clock: what the game asks for, which it counts against it, and what the person chose.
    pub fn turns(&self) -> u8 {
        let own: i32 = self.values.words("display.rotate").parse().unwrap_or(0);
        (own / 90 - self.session.turns).rem_euclid(4) as u8
    }

    fn turn(&self) {
        if let Some(stream) = &self.stream {
            stream.turn(self.turns());
        }
    }

    fn event(&mut self, event: &Value) {
        let words = |key: &str| event.get(key).and_then(Value::as_str).unwrap_or_default();
        let number = |key: &str| event.get(key).and_then(Value::as_i64).unwrap_or(0);
        match words("type") {
            // The PC's own words: both motors at once, by the controller's number.
            "rumble" if event.get("controller").is_some() => {
                let part = |key: &str| number(key).clamp(0, 65535);
                let each = |effect: u8, strength: i64| {
                    json!({"port": number("controller"), "effect": effect, "strength": strength, "ms": 5000})
                };
                let (low, high) = (each(0, part("low")), each(1, part("high")));
                self.rumble(&low);
                self.rumble(&high);
            }
            "rumble" => self.rumble(event),
            "status" if event.get("poor").and_then(Value::as_bool) == Some(true) => {
                self.say("The connection to the PC is poor.".into(), true);
            }
            "terminated" => {
                (self.stream, self.due) = (None, None);
                self.stage = Stage::Over(pc::ended(number("code")));
            }
            "video" => self.note_shape(event),
            "message" if !words("text").is_empty() => self.say(words("text").chars().take(200).collect(), false),
            "stats" => self.server_stats = event.clone(),
            "geometry" | "avinfo" | "frame" | "rotation" => self.note_shape(event),
            "motion" => self.note_motion(event),
            "led" => self.note_light(event),
            "disc" => self.session.disc = number("index"),
            "seats" => {
                self.info["seats"] = event.get("seats").cloned().unwrap_or_default();
                self.seated();
            }
            "ended" | "shutdown" => {
                let text = words("text").to_owned();
                match words("code") {
                    "crashed" => self.fell(&text),
                    "stopped" | "quit" | "" => {
                        self.stream = None;
                        self.due = None;
                        self.stage = Stage::Over(if text.is_empty() { "The game has ended.".into() } else { text });
                    }
                    _ => {
                        self.stream = None;
                        self.due = None;
                        let text = if text.is_empty() { "The server ended the game.".into() } else { text };
                        self.stage = Stage::Over(text);
                    }
                }
            }
            "error" => {
                let text = words("text").to_owned();
                match words("code") {
                    "seat-taken" => self.say(or(text, "Someone else plays that player."), true),
                    // The first word on a socket, when there is no game to show.
                    "no-session" => self.broken(Loss::Gone),
                    _ if self.stage == Stage::Playing => self.say(or(text, "Something went wrong."), true),
                    code => self.broken(Loss::Refused(400, or(text, code))),
                }
            }
            _ => {}
        }
    }

    /// A connection isn't there, or is no more.
    fn broken(&mut self, loss: Loss) {
        self.stream = None;
        self.seen = None;
        self.due = None;
        if matches!(self.stage, Stage::Leaving(_) | Stage::Over(_) | Stage::Trouble(_)) {
            return;
        }
        log::info!("The game's connection ({:?}): {loss:?}", self.line);
        if loss == Loss::Gone {
            return self.fell("The game stopped.");
        }
        let played = self.picture.is_some();
        if played {
            // It worked before: the same way again, then with longer and longer between.
            self.lost_at.get_or_insert_with(Instant::now);
            self.tries += 1;
            if self.tries <= TRIES {
                let wait = LONGER * (self.tries - 1);
                // From the third time on another way may do better.
                let line = match self.next_line().filter(|_| self.tries > 2 && self.chosen_line.is_none()) {
                    Some(next) => next,
                    None => self.line,
                };
                return self.connect(line, wait);
            }
        } else if let Some(next) = self.next_line().filter(|_| self.chosen_line.is_none()) {
            self.stage = Stage::Coming(Step::new("Trying another way to connect…"));
            return self.connect(next, Duration::ZERO);
        }
        let words = match loss {
            Loss::Unreachable(words) | Loss::Refused(_, words) | Loss::Broken(words) => words,
            Loss::Gone => String::new(),
        };
        self.stage = Stage::Trouble(Problem::no_way(&words));
    }

    /// The game itself is gone. Once it is started again from its last save; twice, something is wrong with it.
    fn fell(&mut self, words: &str) {
        self.stream = None;
        self.due = None;
        let lately = self.restarted.is_some_and(|at| at.elapsed() < RESTART);
        if self.apart.is_some() {
            self.stage = Stage::Over(words.to_owned());
            return;
        }
        if self.seat.is_some() || lately || self.picture.is_none() {
            self.stage = if self.seat.is_some() {
                Stage::Over("The game you joined has ended.".into())
            } else {
                Stage::Trouble(Problem::stops(words))
            };
            return;
        }
        self.restarted = Some(Instant::now());
        self.start_again(true, self.want.safe);
        self.stage = Stage::Coming(Step::new("The game stopped. Starting it again…"));
    }

    fn start_again(&mut self, resume: bool, safe: bool) {
        (self.want.resume, self.want.safe) = (resume, safe);
        // An invite is used once, and the save that was asked for was loaded.
        (self.want.slot, self.want.invite) = (None, None);
        (self.link, self.stream, self.picture) = (None, None, None);
        self.session.id.clear();
        (self.tries, self.lost_at, self.due) = (0, None, None);
        self.menu = None;
        self.begin();
    }

    /// Try again, from the problem's own screen.
    pub fn retry(&mut self, safe: bool) {
        self.restarted = None;
        // A game that runs is connected to again; nothing was lost.
        if !self.session.id.is_empty() && !safe && matches!(&self.stage, Stage::Trouble(problem) if !problem.defaults) {
            self.tries = 0;
            self.lost_at = None;
            self.stage = Stage::Coming(Step::new("Connecting to this device…"));
            return self.connect(self.first_line(), Duration::ZERO);
        }
        let resume = self.want.resume || self.link.is_some();
        self.start_again(resume, safe || self.want.safe);
    }

    // ---- hands ----

    /// Whether what is pressed goes to the game, and not to the screen.
    pub fn playing(&self) -> bool {
        self.stage == Stage::Playing && self.menu.is_none() && self.editing.is_none()
    }

    /// Whether keys, fingers and controllers are wanted as they are: while it plays, and while the drawn pad is moved.
    pub fn takes_hands(&self) -> bool {
        self.playing() || self.editing.is_some()
    }

    /// Something was pressed, moved or let go. `true` when it is the game's.
    pub fn input(&mut self, input: Input) -> bool {
        if self.editing.is_some() {
            return match input {
                Input::Finger { id, x, y, phase } => self.edit_finger(id, x, y, phase),
                _ => false,
            };
        }
        if !self.playing() {
            return false;
        }
        match input {
            // A PC takes keys as they are; Escape stays the way to the menu.
            Input::Key { code, down } if matches!(self.apart, Some(Apart::Pc(_))) => {
                if code == "Escape" {
                    return false;
                }
                if down {
                    self.keys_down.insert(code.clone());
                } else {
                    self.keys_down.remove(&code);
                }
                let mods = self.mods();
                self.stream.as_ref().is_some_and(|stream| stream.key(&code, down, mods))
            }
            Input::Tap { code } if matches!(self.apart, Some(Apart::Pc(_))) && self.pads.is_empty() => {
                self.stream.as_ref().is_some_and(|stream| stream.key(code, true, 0) && stream.key(code, false, 0))
            }
            Input::Key { code, down: true } => {
                if self.keyboard.has_key(&code) {
                    self.keys_down.insert(code);
                    self.send();
                    return true;
                }
                let Some(hot) = self.hotkeys.key(&code) else { return false };
                self.hot_down.insert(code, hot);
                self.shortcut(hot, true);
                true
            }
            Input::Key { code, down: false } => {
                if let Some(hot) = self.hot_down.remove(&code) {
                    if hot.held() {
                        self.shortcut(hot, false);
                    }
                    return true;
                }
                let was = self.keys_down.remove(&code);
                if was {
                    self.send();
                }
                was
            }
            Input::Tap { code } => {
                // With a controller in hand its presses come twice; the controller's own are the ones that count.
                if !self.pads.is_empty() {
                    return true;
                }
                if !self.keyboard.has_key(code) {
                    return false;
                }
                self.press_key(code);
                true
            }
            Input::Finger { id, x, y, phase } => self.finger(id, x, y, phase),
            Input::Power(full, charging) => {
                self.power = Some((full, charging));
                if full <= LOW && !charging && !self.power_said {
                    self.power_said = true;
                    self.say(format!("This device’s battery is low: {full}%. Plug it in soon."), true);
                }
                true
            }
            Input::Pads(held) => {
                self.take_pads(held);
                true
            }
        }
    }

    /// A key that is only said to be pressed: the game sees it held a moment.
    fn press_key(&mut self, code: &'static str) {
        self.taps.retain(|(each, _)| *each != code);
        self.taps.push((code, Instant::now() + TAP));
        self.send();
    }

    /// OK on a TV's remote, where the system hands it over as a press of the screen and not as a key (Android TV and Fire
    /// TV): the game's button for it, and the menu where the game has none.
    pub fn ok(&mut self) {
        if !self.playing() {
            return;
        }
        if !self.keyboard.has_key("Enter") {
            return self.open_menu();
        }
        self.press_key("Enter");
    }

    /// Play/Pause, where the system tells of it as such and not as a key. On a TV it is the remote's button: the game's
    /// button for it, and the menu where the game has none. Elsewhere it opens the menu.
    pub fn play_pause(&mut self) {
        if self.device == "tv" && self.playing() && self.keyboard.has_key(PLAY_PAUSE) {
            return self.press_key(PLAY_PAUSE);
        }
        self.open_menu();
    }

    /// An Apple TV's own remote is read as a controller, whose buttons are not the remote's: its OK and Play/Pause are
    /// what the remote map says they are, and its Menu button is Back, and no Start of the game's.
    fn remote_pad(&mut self, held: &mut Held) {
        held.buttons[9] = 0.0;
        // A PC has no remote map.
        if matches!(self.apart, Some(Apart::Pc(_))) {
            return;
        }
        for (at, (button, code)) in [(0, "Enter"), (1, PLAY_PAUSE)].into_iter().enumerate() {
            let down = std::mem::take(&mut held.buttons[button]) > 0.5;
            let was = std::mem::replace(&mut self.remote_down[at], down);
            if down && self.keyboard.has_key(code) {
                self.keys_down.insert(code.to_owned());
            } else if was {
                self.keys_down.remove(code);
            }
        }
    }

    /// The PC's bits for the modifier keys that are down.
    fn mods(&self) -> u8 {
        let held = |name: &str| self.keys_down.iter().any(|code| code.starts_with(name));
        [("Shift", 1), ("Control", 2), ("Alt", 4), ("Meta", 8)]
            .into_iter()
            .filter(|(name, _)| held(name))
            .fold(0, |all, (_, bit)| all | bit)
    }

    fn finger(&mut self, id: u64, x: f32, y: f32, phase: Phase) -> bool {
        let turns = self.turns();
        match phase {
            Phase::Down => {
                if id != MOUSE && !self.finger_seen {
                    self.finger_seen = true;
                    self.waker.wake();
                }
                let none = Layout::new();
                let layout = if self.touch_shown() { &self.layout } else { &none };
                let Some(grip) = touch::grip(&self.controls, layout, self.area, self.shown_at, (x, y)) else {
                    return false;
                };
                self.fingers.insert(id, (grip, x, y));
                if grip == Grip::Screen {
                    self.point(touch::pointer(self.shown_at, (x, y), true, turns));
                } else {
                    self.send();
                }
                true
            }
            Phase::Moved => {
                let Some(finger) = self.fingers.get_mut(&id) else { return false };
                (finger.1, finger.2) = (x, y);
                if finger.0 == Grip::Screen {
                    self.point(touch::pointer(self.shown_at, (x, y), true, turns));
                } else {
                    self.send();
                }
                true
            }
            Phase::Up => {
                let Some((grip, ..)) = self.fingers.remove(&id) else { return false };
                if grip == Grip::Screen {
                    self.point(touch::pointer(self.shown_at, (x, y), false, turns));
                } else {
                    self.send();
                }
                true
            }
        }
    }

    fn point(&self, pointer: witty_game::Pointer) {
        if let Some(stream) = &self.stream {
            stream.pointer(pointer);
        }
    }

    /// Milliseconds since the game was opened.
    pub fn age(&self) -> f32 {
        self.started.elapsed().as_millis() as f32
    }

    pub fn touch_shown(&self) -> bool {
        // An iPhone or iPad has nothing else in hand, so they are there before the first touch.
        self.touch.unwrap_or((self.finger_seen || cfg!(target_os = "ios")) && self.pads.is_empty())
    }

    /// Puts the touch controls away at one press; the menu shows them again.
    pub fn hide_touch(&mut self) {
        self.touch = Some(false);
        self.let_go();
    }

    /// The controls that are drawn and pressed now, for lighting them up.
    pub fn pressed(&self) -> u16 {
        self.touch_pad().buttons
    }

    fn touch_pad(&self) -> Pad {
        let fingers: Vec<(Grip, f32, f32)> = self.fingers.values().copied().collect();
        touch::pad(&self.controls, &self.layout, self.area, &fingers)
    }

    /// Ports someone else plays, on another device.
    fn taken(&self) -> Vec<u8> {
        let seats = self.info.get("seats").and_then(Value::as_array);
        let others = seats.into_iter().flatten().filter(|seat| seat.get("you").and_then(Value::as_bool) != Some(true));
        others.filter_map(|seat| u8::try_from(seat.get("port")?.as_u64()?).ok()).collect()
    }

    /// The controllers as they are now. A new one is the next player that nobody is.
    fn take_pads(&mut self, held: Vec<Held>) {
        let (kept, gone): (Vec<Hooked>, Vec<Hooked>) =
            std::mem::take(&mut self.pads).into_iter().partition(|pad| held.iter().any(|held| held.id == pad.held.id));
        self.pads = kept;
        let mut changed = !gone.is_empty();
        for pad in gone {
            self.say(format!("Player {}’s controller disconnected.", pad.port + 1), true);
        }
        for mut held in held {
            if cfg!(target_os = "tvos") && is_remote(&held) {
                self.remote_pad(&mut held);
            }
            if let Some(pad) = self.pads.iter_mut().find(|pad| pad.held.id == held.id) {
                let was = pad.held.touchpad;
                if let Some(now) = held.touchpad.filter(|now| Some(*now) != was)
                    && (self.controls.pad.pointer || self.controls.pad.aim)
                    && let Some(stream) = &self.stream
                {
                    // A lost release would hold the stylus down: it goes more than once.
                    let times = if was.is_some_and(|(_, pressed)| pressed) && !now.1 { 3 } else { 1 };
                    for _ in 0..times {
                        stream.pointer(touch::touchpad(now));
                    }
                }
                pad.held = held;
                continue;
            }
            // One that lies there isn't a player until it is picked up.
            if !held.busy() && !self.pads.is_empty() {
                continue;
            }
            let first = self.first_port();
            let taken = self.taken();
            let free = (first..self.most_players().max(first + 1))
                .find(|port| !taken.contains(port) && self.pads.iter().all(|pad| pad.port != *port));
            // In someone else's game there is the one seat.
            let port = if self.seat.is_some() { first } else { free.unwrap_or(first) };
            let way = keys::Way::controller(&self.controls, &held);
            if self.playing() {
                let name = if held.name.is_empty() { "Controller" } else { &held.name };
                let words = match way.profile.as_str() {
                    "" => format!("{name}: Player {}", port + 1),
                    profile => format!("Player {}: {profile}", port + 1),
                };
                self.say(words, false);
            }
            self.pads.push(Hooked { held, port, way, motors: [0.0; 2], warned: false });
            changed = true;
        }
        let low: Vec<String> = self
            .pads
            .iter_mut()
            .filter(|pad| !pad.warned && matches!(pad.held.battery, Some((full, false)) if full <= LOW && full > 0))
            .map(|pad| {
                pad.warned = true;
                format!("The controller of player {} is almost empty.", pad.port + 1)
            })
            .collect();
        for words in low {
            self.say(words, true);
        }
        if changed {
            self.seated();
        }
        let start = self.pads.iter().any(|pad| keys::holds_start(&pad.held));
        self.start_hold.seen(start, self.playing(), Instant::now());
        let asks = self.pads.iter().any(|pad| keys::asks_menu(&pad.held));
        if asks && !self.menu_held && self.playing() {
            self.menu_held = true;
            return self.open_menu();
        }
        self.menu_held = asks;
        // Sixty times a second is what the module takes.
        if self.moved_at.elapsed() >= Duration::from_millis(16)
            && let Some(stream) = self.stream.as_ref().filter(|_| !self.moved.is_empty())
        {
            self.moved_at = Instant::now();
            for pad in self.pads.iter().filter(|pad| self.moved.contains(&pad.port)) {
                if let Some((accel, gyro)) = pad.held.motion {
                    stream.motion(pad.port, accel, gyro);
                }
            }
        }
        self.send();
    }

    /// Tells the module which players are played here, when that changes.
    fn seated(&mut self) {
        let mut ports: Vec<u8> = self.pads.iter().map(|pad| pad.port).chain([self.first_port()]).collect();
        ports.sort_unstable();
        ports.dedup();
        if ports == self.ports {
            return;
        }
        for port in self.ports.iter().filter(|port| !ports.contains(port)) {
            if let Some(stream) = &self.stream {
                stream.leave(*port);
            }
            self.sent[usize::from(*port)] = Pad::default();
        }
        self.ports = ports;
        if let Some(stream) = &self.stream {
            stream.words(json!({"type": "seats", "ports": self.ports}));
        }
        if self.stage == Stage::Playing {
            self.plug_new();
        }
    }

    /// Plugs a controller in where someone now plays at a port with nothing sure in it. In one's own game only.
    fn plug_new(&mut self) {
        if self.seat.is_some() || self.apart.is_some() {
            return;
        }
        for port in self.ports.clone() {
            let bit = 1u8.checked_shl(port.into()).unwrap_or(0);
            if self.plugged_for & bit != 0 {
                continue;
            }
            self.plugged_for |= bit;
            let wanted = self.session.devices.iter().find(|one| one.port == port).and_then(|one| one.for_a_player());
            if let Some(kind) = wanted {
                self.plug(port, kind);
            }
        }
    }

    /// Puts this kind of controller in a player's port.
    pub fn plug(&mut self, port: u8, kind: u32) {
        self.act(json!({"type": "device", "port": port, "device": kind}), After::Plugged(port, kind));
    }

    /// The controllers, their players and how full they are, for the menu.
    pub fn hooked(&self) -> Vec<(String, u8, Option<(u8, bool)>)> {
        self.pads.iter().map(|pad| (pad.held.name.clone(), pad.port, pad.held.battery)).collect()
    }

    /// Who holds which controller, and whether more are looked for: while the menu's page of them is open.
    pub fn wants_pads(&self) -> witty_shell::GamePads {
        let mut players = [0; 8];
        for pad in &self.pads {
            if let Some(player) = players.get_mut(usize::from(pad.port)) {
                *player = pad.held.id;
            }
        }
        witty_shell::GamePads { players, seek: self.menu == Some(Page::Players) }
    }

    /// How many players the game takes, as the stream says; four where it says nothing.
    fn most_players(&self) -> u8 {
        let said = self.info.get("ports").and_then(Value::as_u64).filter(|ports| *ports > 0);
        said.map_or(PLAYERS, |ports| ports.min(MOST_PORTS) as u8)
    }

    /// Makes a controller the next player, and whoever was that player gets its place.
    pub fn next_player(&mut self, at: usize) {
        if self.seat.is_some() {
            return;
        }
        let taken = self.taken();
        let Some(from) = self.pads.get(at).map(|pad| pad.port) else { return };
        let most = self.most_players().max(from + 1);
        let to = (1..=most).map(|by| (from + by) % most).find(|port| !taken.contains(port)).unwrap_or(from);
        if let Some(other) = self.pads.iter_mut().find(|pad| pad.port == to) {
            other.port = from;
        }
        self.pads[at].port = to;
        self.seated();
    }

    /// Sends what every player holds, where it changed.
    fn send(&mut self) {
        let playing = self.playing();
        let ms = self.started.elapsed().as_millis() as u64;
        let mut now = [Pad::default(); 8];
        let mut fired = Vec::new();
        if playing {
            let first = usize::from(self.first_port());
            let typed = matches!(self.apart, Some(Apart::Pc(_)));
            let keys = self.keys_down.iter().filter(|_| !typed).map(String::as_str).chain(self.taps.iter().map(|(code, _)| *code));
            now[first] = self.keyboard.read_keys(keys, ms);
            now[first] = keys::both(now[first], self.touch_pad());
            for pad in &mut self.pads {
                let port = usize::from(pad.port);
                now[port] = keys::both(now[port], pad.way.read(&pad.held, ms));
            }
            for (port, pad) in now.iter_mut().enumerate() {
                self.spent[port] &= pad.buttons;
                pad.buttons &= !self.spent[port];
                pad.buttons = self.hotkeys.filter(port, pad.buttons, &mut fired);
            }
        }
        for (port, pad) in now.into_iter().enumerate() {
            if pad != self.sent[port]
                && let Some(stream) = &self.stream
            {
                self.sent[port] = pad;
                stream.pad(port as u8, pad);
            }
        }
        for (hot, on) in fired {
            self.shortcut(hot, on);
        }
    }

    fn let_go(&mut self) {
        if let (Some(Apart::Pc(_)), Some(stream)) = (&self.apart, &self.stream) {
            self.keys_down.iter().for_each(|code| _ = stream.key(code, false, 0));
        }
        self.keys_down.clear();
        self.taps.clear();
        if self.fingers.values().any(|(grip, ..)| *grip == Grip::Screen) {
            self.point(witty_game::Pointer::default());
        }
        self.fingers.clear();
        for hot in std::mem::take(&mut self.hot_down).into_values().filter(|hot| hot.held()) {
            self.shortcut(hot, false);
        }
        self.send();
    }

    fn rumble(&mut self, event: &Value) {
        let number = |key: &str| event.get(key).and_then(Value::as_u64);
        let Some(port) = number("port") else { return };
        if !self.playing() {
            return;
        }
        let most = self.values.number("controller.rumble", 1.0).clamp(0.0, 1.0) as f32;
        let strength = (number("strength").unwrap_or(0) as f32 / 65535.0).clamp(0.0, 1.0) * most;
        let motor = usize::from(number("effect") == Some(1));
        let ms = number("ms").filter(|ms| *ms > 0).unwrap_or(1_000).min(5_000) as u32;
        // The first player on a phone with no controller feels it in the phone.
        let own = self.first_port();
        if cfg!(target_os = "ios")
            && self.device == "phone"
            && strength > 0.0
            && port == u64::from(own)
            && self.pads.iter().all(|pad| pad.port != own)
        {
            self.rumbles.push(Rumble { pad: 0, strong: strength, weak: 0.0, ms });
        }
        for pad in self.pads.iter_mut().filter(|pad| u64::from(pad.port) == port && pad.held.rumbles) {
            if pad.way.no_rumble {
                continue;
            }
            pad.motors[motor] = strength;
            self.rumbles.push(Rumble { pad: pad.held.id, strong: pad.motors[0], weak: pad.motors[1], ms });
        }
    }

    fn note_motion(&mut self, want: &Value) {
        let Some(port) = want.get("port").and_then(Value::as_u64).and_then(|port| u8::try_from(port).ok()) else { return };
        let on = |key: &str| want.get(key).and_then(Value::as_bool) == Some(true);
        if on("accel") || on("gyro") {
            self.moved.insert(port);
        } else {
            self.moved.remove(&port);
        }
    }

    fn note_light(&mut self, light: &Value) {
        let number = |key: &str| light.get(key).and_then(Value::as_i64).unwrap_or(0);
        let lights = self.lights.get_or_insert_default();
        if number("state") == 0 {
            lights.remove(&number("index"));
        } else {
            lights.insert(number("index"));
        }
    }

    /// What is wanted of the controllers now, when that is something else than before.
    pub fn take_sense(&mut self) -> Option<Sense> {
        let motion = self.playing() && self.pads.iter().any(|pad| self.moved.contains(&pad.port));
        let most = self.values.number("controller.lights", 1.0).clamp(0.0, 1.0) as f32;
        let light = self.lights.as_ref().map(|lights| if lights.is_empty() { 0.0 } else { most });
        let sense = Sense { motion, light };
        (sense != self.sensed).then(|| {
            self.sensed = sense;
            sense
        })
    }

    pub fn take_rumbles(&mut self) -> Vec<Rumble> {
        std::mem::take(&mut self.rumbles)
    }

    pub fn take_next(&mut self) -> Vec<Next> {
        std::mem::take(&mut self.next)
    }

    // ---- doing things to the game ----

    fn act(&self, action: Value, after: After) {
        let (Some(link), sid) = (self.link.clone(), self.session.id.clone()) else { return };
        self.work.start(move || Done::Acted(link.act(&sid, &action), after));
    }

    fn shortcut(&mut self, hot: Hot, on: bool) {
        let fast = self.fastest();
        match hot {
            Hot::FastForward if self.values.words("emulation.ffMode") == "hold" => {
                self.set_speed(if on { fast } else { 1.0 });
            }
            Hot::FastForward if on => self.fast_forward(),
            Hot::Slow => {
                self.slow = on;
                self.set_speed(if on { self.values.number("emulation.slowSpeed", 0.5) } else { 1.0 });
            }
            Hot::Rewind => {
                self.rewinding = None;
                self.act(json!({"type": "rewind", "on": on}), After::Nothing);
            }
            Hot::QuickSave if on => self.quick_save(),
            Hot::QuickLoad if on => self.quick_load(),
            Hot::Pause if on => {
                self.paused = !self.paused;
                self.seen = self.seen.map(|_| Instant::now());
                self.act(json!({"type": "pause", "on": self.paused}), After::Nothing);
                self.say(if self.paused { "Paused." } else { "Going on." }.into(), false);
            }
            Hot::Advance if on && self.paused => self.act(json!({"type": "advance", "value": 1}), After::Nothing),
            Hot::Screenshot if on => self.screenshot(),
            Hot::Menu if on => self.open_menu(),
            Hot::Mute if on => self.mute(),
            Hot::Numbers if on => self.show_numbers(),
            _ => {}
        }
        self.waker.wake();
    }

    fn fastest(&self) -> f64 {
        let most = if self.session.max_speed > 1.0 { self.session.max_speed } else { f64::INFINITY };
        self.values.number("emulation.ffSpeed", 4.0).min(most)
    }

    fn set_speed(&mut self, to: f64) {
        if self.speed != to {
            self.speed = to;
            self.act(json!({"type": "speed", "value": to}), After::Speed);
        }
    }

    pub fn fast_forward(&mut self) {
        self.set_speed(if self.speed > 1.0 { 1.0 } else { self.fastest() });
    }

    pub fn can_hurry(&self) -> bool {
        self.seat.is_none() && self.fastest() > 1.0
    }

    pub fn rewind(&mut self) {
        self.close_menu();
        self.rewinding = Some(Instant::now() + REWIND);
        self.act(json!({"type": "rewind", "on": true}), After::Nothing);
    }

    fn quick_slot(&self) -> i64 {
        let slot = self.values.number("states.quickSlot", 1.0) as i64;
        if wire::SLOTS.contains(&slot) { slot } else { 1 }
    }

    pub fn quick_save(&mut self) {
        let slot = self.quick_slot();
        self.act(json!({"type": "save", "slot": slot}), After::Saves);
    }

    pub fn quick_load(&mut self) {
        let slot = self.quick_slot();
        self.act(json!({"type": "load", "slot": slot}), After::Say("Loaded.".into()));
    }

    pub fn screenshot(&mut self) {
        let (Some(link), sid) = (self.link.clone(), self.session.id.clone()) else { return };
        let kept = After::Say("Kept in Memories.".into());
        self.work.start(move || Done::Acted(link.screenshot(&sid).map(|()| Value::Null), kept));
    }

    fn volume(&self) -> f32 {
        if self.muted || self.hidden { 0.0 } else { Values(without(&self.values.0, "audio.mute")).volume() }
    }

    pub fn mute(&mut self) {
        self.muted = !self.muted;
        if let Some(stream) = &self.stream {
            stream.set_volume(self.volume());
        }
        self.keep("audio.mute", json!(self.muted));
    }

    /// Louder or quieter, by tenths.
    pub fn louder(&mut self, by: f64) {
        // Kept from 0 to 1, as WittyPlay has it; `by` is in hundredths.
        let to = ((self.values.number("audio.volume", 1.0) * 100.0 + by).round() / 100.0).clamp(0.0, 1.0);
        self.muted = false;
        self.keep("audio.volume", json!(to));
        if let Some(stream) = &self.stream {
            stream.set_volume(self.volume());
        }
    }

    /// Changes one of the person's settings, here now and on the server for next time.
    pub fn keep(&mut self, key: &'static str, to: Value) {
        self.values.0.insert(key.into(), to.clone());
        self.turn();
        let Some(link) = self.link.clone() else { return };
        self.work.start(move || Done::Acted(link.set_value(key, to).map(|()| Value::Null), After::Nothing));
    }

    pub fn show_numbers(&mut self) {
        self.numbers = !self.numbers;
        if let Some(stream) = &self.stream {
            stream.words(json!({"type": "stats", "on": self.numbers}));
        }
    }

    /// Presses a button of the console by itself, for a device that has none for it.
    pub fn tap(&mut self, id: u8) {
        self.close_menu();
        let port = self.first_port();
        let pad = Pad { buttons: 1 << id, ..Pad::default() };
        if let Some(stream) = &self.stream {
            stream.pad(port, pad);
            // Let go by the next look at what is held.
            self.sent[usize::from(port)] = pad;
            self.taps.push(("", Instant::now() + TAP));
        }
    }

    pub fn change_disc(&mut self, to: usize) {
        self.close_menu();
        self.act(json!({"type": "disc", "slot": to}), After::Say(format!("Disc {} is in.", to + 1)));
    }

    pub fn choose_line(&mut self, line: Option<Line>) {
        self.chosen_line = line;
        self.close_menu();
        self.tries = 0;
        self.stage = Stage::Coming(Step::new("Connecting to this device…"));
        self.picture = None;
        self.connect(line.unwrap_or(Line::Direct), Duration::ZERO);
    }

    // ---- the menu ----

    /// Whether the menu may hold the game: not when others play in it.
    fn alone(&self) -> bool {
        self.seat.is_none() && self.table.seats.is_empty() && self.taken().is_empty()
    }

    fn hold(&mut self, on: bool) {
        // The wait for a picture starts over when the game goes on.
        self.seen = self.seen.map(|_| Instant::now());
        if let Some(Apart::Emulator(emulated)) = &self.apart {
            let (emulated, on) = (emulated.clone(), on || self.hidden);
            self.work.start(move || Done::Acted(emulated.pause(on).map(|()| Value::Null), After::Nothing));
            return;
        }
        if self.alone() && !self.paused {
            self.act(json!({"type": "pause", "on": on || self.hidden}), After::Nothing);
        }
    }

    pub fn open_menu(&mut self) {
        if self.stage != Stage::Playing || self.menu.is_some() {
            return;
        }
        self.menus = self.menus.saturating_add(1);
        self.open_page(Page::Main);
        self.let_go();
        self.hold(true);
        self.load_saves();
        self.waker.wake();
    }

    pub fn open_page(&mut self, page: Page) {
        if page == Page::Players {
            self.load_players();
        }
        (self.menu, self.turned) = (Some(page), true);
    }

    pub fn close_menu(&mut self) {
        if self.menu.take().is_some() {
            self.turned = true;
            self.hold(false);
            // What is still held from the menu isn't pressed in the game until it is pressed again.
            self.menu_held = true;
            self.start_hold.spent();
            // Down until seen otherwise.
            self.spent = [u16::MAX; 8];
        }
    }

    /// Back. `false` when there is nothing here to go back from, and the game's screen is left.
    pub fn back(&mut self) -> bool {
        if self.editing.is_some() {
            self.editing = None;
            self.turned = true;
            return true;
        }
        match (&self.stage, self.menu.take()) {
            (Stage::Playing, None) => self.open_menu(),
            (Stage::Playing | Stage::Again, Some(Page::Main)) => {
                self.menu = Some(Page::Main);
                self.close_menu();
            }
            (_, Some(page)) => {
                let to = match page {
                    Page::One(_) | Page::Sure(Sure::Load(_)) => Page::Load,
                    Page::Name { slot, new: false, .. } | Page::Sure(Sure::Delete(slot)) => Page::One(slot),
                    Page::Name { .. } | Page::Sure(Sure::Replace(_)) => Page::Save,
                    Page::Kind(_) => Page::Players,
                    _ => Page::Main,
                };
                self.open_page(to);
            }
            (Stage::Again, None) => self.quit(self.apart.is_none()),
            (Stage::Leaving(_), None) => {}
            (Stage::Coming(_) | Stage::Trouble(_) | Stage::Over(_) | Stage::Choose(_), None) => return false,
        }
        true
    }

    fn load_saves(&self) {
        let (Some(link), item) = (self.link.clone(), self.want.item.clone()) else { return };
        if self.seat.is_none() {
            self.work.start(move || Done::Saves(link.saves(&item)));
        }
    }

    fn load_players(&self) {
        let (Some(link), sid, own) = (self.link.clone(), self.session.id.clone(), self.seat.is_none()) else { return };
        self.work.start(move || {
            Done::Players(link.table(&sid).map(|table| {
                // Who can be asked in is only for the one whose game it is, and may be off for this profile.
                let friends = if own { link.friends().unwrap_or_default() } else { Vec::new() };
                (table, friends)
            }))
        });
    }

    pub fn make_code(&self) {
        let (Some(link), sid) = (self.link.clone(), self.session.id.clone()) else { return };
        self.work.start(move || Done::Code(link.invite(&sid)));
    }

    pub fn ask_friend(&mut self, at: usize) {
        let (Some(link), Some(friend)) = (self.link.clone(), self.friends.get(at).cloned()) else { return };
        let said = After::Say(format!("{} was asked to join.", friend.name));
        self.work.start(move || Done::Acted(link.ask_friend(friend.id).map(|()| Value::Null), said));
    }

    pub fn free_seat(&mut self, at: usize) {
        let (Some(link), Some(holder)) = (self.link.clone(), self.table.seats.get(at).cloned()) else { return };
        let sid = self.session.id.clone();
        self.work.start(move || Done::Acted(link.free_seat(&sid, holder.user_id).map(|()| Value::Null), After::Players));
    }

    pub fn save(&self, slot: i64) -> Option<&Save> {
        self.saves.iter().find(|save| save.slot == slot)
    }

    pub fn thumb(&self, save: &Save) -> Option<String> {
        save.has_thumb.then(|| self.link.as_ref().map(|link| link.thumb(&self.want.item, save))).flatten()
    }

    /// The person's own picture behind the drawn pad.
    pub fn background(&self) -> Option<String> {
        let version = self.controls.background.version;
        self.link.as_ref().filter(|_| version > 0).map(|link| link.background(version))
    }

    /// The person's own picture round the game's, when their settings ask for one.
    pub fn bezel_picture(&self) -> Option<String> {
        let number = self.values.number("display.bezelImage", 0.0) as i64;
        let asked = self.values.words("display.bezel") == "image" && number > 0;
        self.link.as_ref().filter(|_| asked).map(|link| link.bezel(number))
    }

    /// A slot was chosen to save in. One with a save in it is asked about first.
    pub fn save_in(&mut self, slot: i64) {
        if self.save(slot).is_some() {
            return self.open_page(Page::Sure(Sure::Replace(slot)));
        }
        self.open_page(Page::Name { slot, new: true, words: suggested_name(today()) });
    }

    pub fn new_save(&mut self) {
        match wire::free_slot(&self.saves) {
            Some(slot) => self.save_in(slot),
            None => self.say("Every slot has a save. Replace one, or delete one first.".into(), true),
        }
    }

    /// The name was typed: a new save is made with it, or one that is there gets it.
    pub fn named(&mut self) {
        let Some(Page::Name { slot, new, words }) = self.menu.clone() else { return };
        let name = wire::clean_name(&words);
        if new {
            self.act(json!({"type": "save", "slot": slot, "name": name}), After::Saves);
            return self.close_menu();
        }
        let (Some(link), item) = (self.link.clone(), self.want.item.clone()) else { return };
        self.work.start(move || Done::Saves(link.name_save(&item, slot, &name).and_then(|()| link.saves(&item))));
        self.open_page(Page::One(slot));
    }

    pub fn type_name(&mut self, more: Option<&str>) {
        if let Some(Page::Name { words, .. } | Page::Code { words }) = &mut self.menu {
            match more {
                Some(more) => words.extend(more.chars().filter(|c| !c.is_control())),
                None => _ = words.pop(),
            }
            if let Some((at, _)) = words.char_indices().nth(wire::LONGEST_NAME) {
                words.truncate(at);
            }
        }
    }

    /// Joins the game a typed code was made for. This person's own game is saved and closed first, or their seat in
    /// another's given up.
    pub fn join_by_code(&mut self) {
        let Some(Page::Code { words }) = self.menu.clone() else { return };
        let code: String = words.chars().filter(|c| !c.is_whitespace()).collect();
        if code.is_empty() {
            return self.say("Type the code first.".into(), true);
        }
        self.let_go();
        if let (Some(link), false) = (self.link.clone(), self.session.id.is_empty()) {
            let (sid, seat) = (self.session.id.clone(), self.seat);
            std::thread::spawn(move || match seat {
                Some(_) => _ = link.leave_seat(&sid),
                None => _ = link.stop(&sid, true),
            });
        }
        self.seat = None;
        (self.want.code, self.want.join) = (Some(code), None);
        self.start_again(false, false);
    }

    /// Asks for the game's own save, to keep it here.
    pub fn save_card(&mut self) {
        let (Some(link), item) = (self.link.clone(), self.want.item.clone()) else { return };
        self.close_menu();
        self.work.start(move || Done::CardOut(link.card(&item)));
    }

    /// Has a file chosen to put in place of the game's own save.
    pub fn choose_card(&mut self) {
        self.close_menu();
        let (say, waker) = (self.work.sender(), self.waker.clone());
        let done = Box::new(move |chosen| {
            _ = say.send(Done::CardChosen(chosen));
            waker.wake();
        });
        crate::picker::file(&[".srm".to_owned()], Some(LARGEST_CARD), done);
    }

    /// The game is closed with its state saved, and the file takes the place of its own save.
    fn put_card(&mut self) {
        let (Some(link), Some(file)) = (self.link.clone(), self.card.take()) else { return };
        let (sid, item) = (self.session.id.clone(), self.want.item.clone());
        self.let_go();
        self.menu = None;
        self.stream = None;
        self.stage = Stage::Leaving("Putting the save in…");
        self.work.start(move || {
            let closed = link.stop(&sid, true).map_err(|refused| refused.words);
            Done::CardIn(closed.and_then(|()| link.put_card(&item, file)))
        });
    }

    pub fn load_now(&mut self, slot: i64) {
        self.close_menu();
        self.act(json!({"type": "load", "slot": slot}), After::Say("Loaded.".into()));
    }

    /// Yes, to what was asked.
    pub fn sure(&mut self) {
        let Some(Page::Sure(sure)) = self.menu.clone() else { return };
        match sure {
            Sure::QuitUnsaved | Sure::SaveFailed => self.quit(false),
            Sure::Card => self.put_card(),
            Sure::End => self.quit(true),
            Sure::Reset => {
                self.close_menu();
                self.act(json!({"type": "reset"}), After::Say("Started over.".into()));
            }
            Sure::Load(slot) => self.load_now(slot),
            Sure::Replace(slot) => {
                let kept = self.save(slot).map(|save| save.name.clone()).filter(|name| !name.is_empty());
                let words = kept.unwrap_or_else(|| suggested_name(today()));
                self.open_page(Page::Name { slot, new: true, words });
            }
            Sure::Delete(slot) => {
                let (Some(link), item) = (self.link.clone(), self.want.item.clone()) else { return };
                self.work.start(move || Done::Saves(link.delete_save(&item, slot).and_then(|()| link.saves(&item))));
                self.open_page(Page::Load);
            }
        }
    }

    /// Ends the game, or in someone else's gives the seat up.
    pub fn quit(&mut self, save: bool) {
        if self.apart.is_some() {
            // For a PC or an emulator `save` says to close the game there, not only the stream here.
            self.let_go();
            self.menu = None;
            self.stage = Stage::Leaving("Leaving…");
            let (end, sid) = (self.ender(save), self.session.id.clone());
            self.work.start(move || Done::Left(end(&sid), false));
            return;
        }
        let Some(link) = self.link.clone() else { return self.next.push(Next::Leave(None)) };
        self.let_go();
        self.menu = None;
        self.stage = Stage::Leaving(if save && self.seat.is_none() { "Saving…" } else { "Leaving…" });
        let (sid, seat) = (self.session.id.clone(), self.seat);
        self.work.start(move || match seat {
            Some(_) => Done::Left(link.leave_seat(&sid), false),
            None => Done::Left(link.stop(&sid, save), save),
        });
    }

    /// Ends a PC's or an emulator's stream; `quit` closes a PC's game with it.
    fn ender(&self, quit: bool) -> impl FnOnce(&str) -> Result<(), Refused> + Send + 'static {
        let (pc, emulated) = match &self.apart {
            Some(Apart::Pc(pc)) => (Some(pc.clone()), None),
            Some(Apart::Emulator(emulated)) => (None, Some(emulated.clone())),
            None => (None, None),
        };
        move |sid| match (pc, emulated) {
            (Some(pc), _) => pc.end(sid, quit),
            (_, Some(emulated)) => emulated.stop(),
            _ => Ok(()),
        }
    }

    /// The two screens change places, or are laid out another way.
    pub fn screens(&mut self, layout: Option<&str>) {
        self.close_menu();
        let action = match layout {
            Some(layout) => json!({"type": "screens", "text": layout}),
            None => json!({"type": "swap"}),
        };
        self.act(action, After::Screens);
    }

    /// Asked once it runs: the core says a moment after the start what it can do.
    fn ask_screens(&self) {
        self.act(json!({"type": "screens"}), After::Screens);
    }

    /// Saves the game, leaves it, and opens a page of the module's.
    pub fn leave_to(&mut self, tab: &str) {
        let Some(link) = &self.link else { return };
        self.then = Some(link.online(tab));
        self.quit(true);
    }

    /// The screen is left before the game was there, or after it is over: nobody waits for it any more.
    pub fn abandon(&mut self) {
        self.alive.store(false, Ordering::Release);
        self.stream = None;
        let over = matches!(self.stage, Stage::Over(_) | Stage::Leaving(_));
        if self.apart.is_some() && !self.session.id.is_empty() && !over {
            let (end, sid) = (self.ender(false), std::mem::take(&mut self.session.id));
            std::thread::spawn(move || _ = end(&sid));
        }
        if let (Some(link), false) = (self.link.take(), matches!(self.stage, Stage::Over(_) | Stage::Leaving(_))) {
            let (sid, seat) = (self.session.id.clone(), self.seat);
            // On a thread of its own: this game's workers go with it.
            std::thread::spawn(move || match seat {
                Some(_) => _ = link.leave_seat(&sid),
                None => _ = link.stop(&sid, true),
            });
        }
    }

    /// How many pictures a second the game makes, as the server said; 0 when it hasn't.
    pub fn rate(&self) -> f64 {
        let said = self.info.get("fps").and_then(Value::as_f64);
        said.filter(|rate| *rate > 0.0).unwrap_or_else(|| f64::from(self.session.fps))
    }

    /// Tells the server how often this screen draws now, so that it paces the game to it.
    pub fn report_rate(&self, hz: f64) {
        if let Some(stream) = &self.stream {
            stream.words(json!({"type": "report", "hz": (hz * 1000.0).round() / 1000.0}));
        }
    }

    /// The app went out of sight, or came back.
    pub fn away(&mut self, hidden: bool) {
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        if hidden {
            self.let_go();
        }
        if let Some(stream) = &self.stream {
            stream.set_volume(self.volume());
        }
        if self.link.is_some() && self.stage == Stage::Playing && self.values.on("emulation.pauseHidden", true) {
            self.hold(self.menu.is_some());
        }
    }

    // ---- the drawn pad ----

    /// The scene says how big the window is, and where it put the picture.
    pub fn placed(&mut self, area: Rect, picture: Rect, pixels: (u32, u32)) {
        self.screen = pixels;
        let portrait = area.h > area.w;
        if portrait != self.portrait {
            self.portrait = portrait;
            self.layout = touch::layout(&self.controls, portrait);
            self.editing = None;
        }
        (self.area, self.shown_at) = (area, picture);
    }

    pub fn edit(&mut self) {
        self.menu = None;
        self.touch = Some(true);
        self.turned = true;
        let together = self.kept_layout().get("faceTogether").and_then(Value::as_bool) == Some(true);
        self.editing = Some(Editing { layout: self.layout.clone(), chosen: None, finger: None, together });
    }

    fn edit_finger(&mut self, id: u64, x: f32, y: f32, phase: Phase) -> bool {
        let area = self.area;
        if phase == Phase::Down && self.edit_bar.contains(x, y) {
            return false;
        }
        let Some(editing) = &mut self.editing else { return false };
        match phase {
            Phase::Down => {
                let hit = self.controls.controls.iter().find(|control| {
                    editing.layout.get(&control.key).is_some_and(|at| touch::place(control, at, area).contains(x, y))
                });
                let Some(control) = hit else { return false };
                editing.chosen = Some(control.key.clone());
                editing.finger = Some((id, x, y));
            }
            Phase::Moved => {
                let Some((_, from_x, from_y)) = editing.finger.filter(|(finger, ..)| *finger == id) else { return false };
                for key in together(&self.controls, editing) {
                    if let Some(at) = editing.layout.get_mut(&key) {
                        touch::moved(at, x - from_x, y - from_y, area);
                    }
                }
                editing.finger = Some((id, x, y));
            }
            Phase::Up => editing.finger = None,
        }
        self.waker.wake();
        self.fresh = true;
        true
    }

    /// The next control is chosen, for who moves them with keys.
    pub fn edit_next(&mut self) {
        let Some(editing) = &mut self.editing else { return };
        let keys: Vec<&String> = self.controls.controls.iter().map(|control| &control.key).collect();
        let at = editing.chosen.as_ref().and_then(|key| keys.iter().position(|each| *each == key));
        editing.chosen = keys.get(at.map_or(0, |at| (at + 1) % keys.len().max(1))).map(|key| (*key).clone());
    }

    /// Changes the chosen control: moves it by steps, makes it larger or smaller, clearer or fainter, or hides it.
    pub fn edit_by(&mut self, change: Change) {
        let area = self.area;
        let Some(editing) = &mut self.editing else { return };
        if let Change::Together = change {
            editing.together = !editing.together;
            return;
        }
        if let Change::Move(x, y) = change {
            for key in together(&self.controls, editing) {
                if let Some(at) = editing.layout.get_mut(&key) {
                    touch::moved(at, x * area.w * 0.02, y * area.h * 0.02, area);
                }
            }
            return;
        }
        let Some(at) = editing.chosen.as_ref().and_then(|key| editing.layout.get_mut(key)) else { return };
        match change {
            Change::Move(..) | Change::Together => {}
            Change::Size(by) => at.size = (at.size * by).clamp(touch::SIZES.0, touch::SIZES.1),
            Change::Opacity(by) => at.opacity = (at.opacity + by).clamp(0.1, 1.0),
            Change::Hide => at.hidden = !at.hidden,
        }
    }

    /// Keeps the layout for this kind of device, or puts the console's own back.
    /// The name the module has for this shape of device.
    fn shape(&self) -> String {
        match self.device {
            "phone" | "tablet" if self.portrait => format!("{}-portrait", self.device),
            "phone" | "tablet" => format!("{}-landscape", self.device),
            device => device.to_owned(),
        }
    }

    /// What is arranged for this shape of device, empty where nothing is.
    fn kept_layout(&self) -> serde_json::Map<String, Value> {
        let kept = self.controls.saved.layouts.get(&self.shape()).and_then(Value::as_object);
        kept.cloned().unwrap_or_default()
    }

    /// Keeps "Face buttons together" for this shape of device, in every game, beside whatever else is arranged.
    fn keep_together(&mut self, on: bool) {
        let mut layout = self.kept_layout();
        if (layout.get("faceTogether").and_then(Value::as_bool) == Some(true)) == on {
            return;
        }
        layout.insert("faceTogether".into(), on.into());
        let (shape, layout) = (self.shape(), Value::Object(layout));
        self.controls.saved.layouts.insert(shape.clone(), layout.clone());
        let (Some(link), console) = (self.link.clone(), self.item.console.clone()) else { return };
        self.work.start(move || {
            Done::Acted(link.keep_layout(&console, &shape, &layout).map(|()| Value::Null), After::Nothing)
        });
    }

    pub fn edit_done(&mut self, reset: bool) {
        let Some(editing) = self.editing.take() else { return };
        self.turned = true;
        self.keep_together(editing.together);
        let portrait = self.portrait;
        let layout = (!reset).then_some(editing.layout);
        let kept = &mut self.controls.saved.touch;
        *(if portrait { &mut kept.portrait } else { &mut kept.landscape }) = layout.clone();
        self.layout = touch::layout(&self.controls, portrait);
        let (Some(link), console) = (self.link.clone(), self.item.console.clone()) else { return };
        let said = After::Say(if reset { "The buttons are back where they were." } else { "Kept." }.into());
        self.work.start(move || {
            Done::Acted(link.keep_touch(&console, portrait, layout.as_ref()).map(|()| Value::Null), said)
        });
    }

    /// What the connection does, in short lines.
    pub fn numbers(&self) -> Vec<String> {
        let server = |key: &str| self.server_stats.get(key).and_then(Value::as_f64);
        let stats = &self.stats;
        let way = match self.line {
            Line::Direct => "WebRTC",
            Line::Socket => "WebSocket, H.264",
            Line::Pictures => "WebSocket, JPEG",
        };
        let mut lines = vec![format!("{way} · {:.0} pictures a second · {:.1} Mbit/s", stats.fps, stats.kbps / 1000.0)];
        let mut delay = Vec::new();
        if let Some(rtt) = stats.rtt_ms {
            delay.push(format!("There and back {rtt:.0} ms"));
        }
        if let Some(encode) = server("encodeMs") {
            delay.push(format!("encoding {encode:.1} ms"));
        }
        delay.push(format!("decoding {:.1} ms", stats.decode_ms));
        delay.push(format!("sound {:.0} ms", stats.sound_ms));
        lines.push(delay.join(" · "));
        let mut lost = Vec::new();
        if let Some(jitter) = stats.jitter_ms {
            lost.push(format!("Jitter {jitter:.1} ms"));
        }
        if let Some(share) = stats.lost {
            lost.push(format!("lost {:.1}%", share * 100.0));
        }
        lost.push(format!("left out {}", stats.dropped));
        if let Some(fps) = server("gameFps") {
            lost.push(format!("the game runs at {fps:.1}"));
        }
        lines.push(lost.join(" · "));
        lines
    }

    /// Whether there is a picture the window hasn't taken yet.
    pub fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Move(f32, f32),
    Size(f32),
    Opacity(f32),
    Hide,
    /// Turns "Face buttons together" on or off.
    Together,
}

fn or(words: String, other: &str) -> String {
    if words.is_empty() { other.to_owned() } else { words }
}

fn without(values: &serde_json::Map<String, Value>, key: &str) -> serde_json::Map<String, Value> {
    values.iter().filter(|(each, _)| *each != key).map(|(key, value)| (key.clone(), value.clone())).collect()
}
/// The controls that move with the chosen one.
fn together(controls: &Controls, editing: &Editing) -> Vec<String> {
    let Some(chosen) = &editing.chosen else { return Vec::new() };
    let face = |key: &String| controls.controls.iter().any(|control| control.key == *key && control.kind == "face");
    if editing.together && face(chosen) {
        controls.controls.iter().filter(|control| control.kind == "face").map(|control| control.key.clone()).collect()
    } else {
        vec![chosen.clone()]
    }
}

/// The remote of a TV that the system lists among the controllers, as an Apple TV does.
fn is_remote(held: &Held) -> bool {
    held.name.contains("Remote")
}

fn today() -> jiff::ZonedDateTime {
    jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system())
}

/// What a new save is called until the person says otherwise: the day and the time.
fn suggested_name(now: jiff::ZonedDateTime) -> String {
    let time = crate::frame::time_of_day(now.hour().into(), now.minute().into());
    format!("{}, {time}", now.strftime("%-d %b %Y"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::wire::Target;

    #[test]
    fn a_new_save_is_named_by_the_day_and_time() {
        let at = "2026-12-25T14:05:09+00:00[UTC]".parse().unwrap();
        assert_eq!(suggested_name(at), "25 Dec 2026, 14:05");
    }

    /// A game that plays, on a TV, whose server is never there.
    fn playing(remote: serde_json::Value) -> Game {
        let waker = Waker::new(|| {});
        let mut game = Game::new(Api::new("http://127.0.0.1:1".into()), Want::default(), "tv", &waker, true);
        game.controls = serde_json::from_value(json!({
            "targets": [{"id": 0}, {"id": 8}], "defaults": { "remote": remote },
        }))
        .unwrap();
        game.keyboard = keys::Way::keyboard(&game.controls, true);
        game.stage = Stage::Playing;
        game
    }

    #[test]
    fn a_remotes_ok_is_the_games_button_also_beside_a_controller() {
        let mut game = playing(json!({"8": "OK"}));
        game.take_pads(vec![Held { name: "Controller".into(), ..Held::default() }]);
        game.ok();
        assert_eq!(game.taps.iter().map(|(code, _)| *code).collect::<Vec<_>>(), ["Enter"]);
        assert!(game.menu.is_none());
        // A game with no button for OK opens its menu instead.
        let mut game = playing(json!({}));
        game.ok();
        assert!(game.menu.is_some() && game.taps.is_empty());
    }

    #[test]
    fn a_tv_remotes_play_pause_is_the_games_button() {
        let mut game = playing(json!({"0": "MediaPlayPause", "8": "OK"}));
        game.controls.targets = vec![Target { id: 0, label: "B".into() }, Target { id: 8, label: "A".into() }];
        game.keyboard = keys::Way::keyboard(&game.controls, true);
        assert!(game.remote_words().contains("Play/Pause is the B button."));
        // As a key, and as the system's own word for it.
        assert!(game.input(Input::Key { code: "MediaPlayPause".into(), down: true }));
        game.input(Input::Key { code: "MediaPlayPause".into(), down: false });
        game.play_pause();
        assert_eq!(game.taps.iter().map(|(code, _)| *code).collect::<Vec<_>>(), [PLAY_PAUSE]);
        assert!(game.menu.is_none());
        // As an Apple TV's remote holds it, read as a controller: the map's button, not the controller's.
        let mut held = Held { name: "Apple TV Remote".into(), ..Held::default() };
        (held.buttons[0], held.buttons[1], held.buttons[9]) = (1.0, 1.0, 1.0);
        game.remote_pad(&mut held);
        assert!(held.buttons.iter().all(|button| *button == 0.0));
        assert!(game.keys_down.contains("Enter") && game.keys_down.contains(PLAY_PAUSE));
        game.remote_pad(&mut held);
        assert!(game.keys_down.is_empty());
        // A game with no button for it opens its menu.
        let mut game = playing(json!({"8": "OK"}));
        assert!(!game.remote_words().contains("Play/Pause"));
        game.play_pause();
        assert!(game.menu.is_some() && game.taps.is_empty());
    }

    #[test]
    fn a_tv_remote_is_told_it_isnt_a_controller() {
        let mut game = playing(json!({}));
        assert!(game.only_remote());
        game.take_pads(vec![Held { name: "Apple TV Remote".into(), ..Held::default() }]);
        assert!(game.only_remote());
        let mut game = playing(json!({}));
        game.take_pads(vec![Held { name: "Controller".into(), ..Held::default() }]);
        assert!(!game.only_remote());
    }

    #[test]
    fn a_tvs_menu_has_nothing_for_fingers() {
        let mut game = playing(json!({}));
        game.open_menu();
        let words: Vec<String> = game.sheet().unwrap().tiles.iter().map(|tile| tile.words.clone()).collect();
        assert!(words.iter().any(|words| words == "Save and quit"));
        assert!(!words.iter().any(|words| words.contains("touch")), "{words:?}");
    }

    #[test]
    fn saving_and_quitting_keeps_the_save_and_goes_back() {
        let mut game = playing(json!({}));
        game.done(Done::Left(Ok(()), true));
        assert_eq!(game.take_next(), [Next::Leave(None)]);
    }
}
