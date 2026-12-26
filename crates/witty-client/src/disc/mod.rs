//! DVD and Blu-ray discs, played by their module: its menus, films, subtitles and programs, under controls of the
//! client's own. The module says what the disc shows and when; this draws it and carries the viewer's keys back.
//!
//! [`Deck`] is one disc in the player. What it does next is decided in `show.rs`, which knows no server, player or
//! clock; `stage.rs` is the only file that touches the engine. The app keeps the deck across its pages, so a disc plays
//! on in a page's corner.

mod draw;
mod link;
mod place;
mod plan;
pub mod prefs;
mod remote;
mod route;
mod show;
mod sound;
mod sounds;
mod stage;
mod stall;
mod subs;
mod wire;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use witty_paint::Pixmap;
use witty_player::{State, Status};
use witty_scene::{Access, Action, Align, Direction, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Theme};
use witty_shell::{Event, Viewport, Waker};

use draw::{Controls, Layer, Press, Timeline, Words};
use link::{Link, Session};
use prefs::{Begin, Choices, Discs, RemoteStyle};
use remote::{Command, Key};
pub use route::{Found, PREFIX as ROUTE, parse};
use route::{Pick, Route};
use show::{Order, Show, Tracks, Wants};
pub use sounds::Maker;
use subs::{Subs, Window};
use wire::{Act, Answer, Kind, Open, Poll, Start, Stream, SubEvent};

use crate::api::Api;
use crate::artwork::{Artwork, decode};
use crate::engine::{Engine, Fit, ThreeD};
use crate::remote::rules::{self, CANT, NO_TRACK};
use crate::remote::wire::{Command as Asked, State as Said, Status as Doing, Track as Named};
use crate::screens::{self, CHOOSE, Look, MOST_ROWS, Row, SEEK, SEEK_PARTS, WHITE, numbered, numbered_by};
use crate::video::mend::Blank;
use crate::video::pages::{ELSEWHERE, PARTY};
use crate::work::Work;

pub use draw::BACK;
#[cfg(test)]
pub use draw::PANEL_CLOSE;
pub use link::WRONG;

const PREFIX: &str = "disc/";
const BUTTON: &str = "disc/button/";
const KEY: &str = "disc/key/";
/// The most buttons a disc's menu can have, by either kind of disc's own rules.
const MOST_BUTTONS: usize = 256;
/// The clock under a film.
const SECOND: Duration = Duration::from_secs(1);
/// How long a few words stay over the picture.
const NOTE: Duration = Duration::from_secs(4);
/// The insert animation's pictures.
const FRAME: Duration = Duration::from_millis(33);
/// A clip that is loading says so only after this, so a quick one doesn't flash.
const PATIENCE: Duration = Duration::from_millis(400);
/// After a poll of a disc's programs failed.
const POLL_AGAIN: Duration = Duration::from_secs(2);
/// The most menus Back goes up one after another before it leaves, so that a disc whose menus go round can be left.
const MOST_RETURNS: u32 = 6;
/// The same in a Java menu, which only knows its pop-up key: it says nothing of whether Back did something.
const MOST_JAVA_BACKS: u32 = 3;
/// How long a Java menu has to answer a key, and how long a second Back then leaves.
const JAVA_ANSWERS: Duration = Duration::from_millis(900);
const LEAVE_WITHIN: Duration = Duration::from_secs(6);
/// A server that is busy as a clip begins, as the one before it is only just being let go of, is asked again after these.
const BUSY: [Duration; 4] =
    [Duration::from_millis(500), Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4)];
const MENU_WORDS: &str = "Disc menu";
const STARTING: &str = "Starting the disc's menu…";
/// How long the app waits, as it closes, for the server to hear that the disc is over.
const CLOSING: Duration = Duration::from_secs(2);
/// Pictures of a menu fetched before they're needed: the frames of the lit button, and its neighbours'.
const AHEAD: usize = 4;
/// The most tracks of a kind a remote is told of, as many as the server takes.
const MOST_SAID: usize = 64;

/// What the app lends the deck while it works.
pub struct Hands<'a> {
    pub player: Option<&'a mut (dyn Engine + 'static)>,
    /// Why there's no player.
    pub no_player: &'a str,
    pub maker: Option<&'a Maker>,
    pub discs: &'a mut Discs,
    pub art: &'a mut Artwork,
    pub folder: Option<&'a Path>,
    pub muted: bool,
}

enum Done {
    Opened(Result<Box<Answer>, String>),
    /// The module answered an action. `told`: it only matters if the disc went somewhere else, away from this serial.
    Answered {
        told: Option<i64>,
        result: Result<Box<Answer>, String>,
    },
    Named(Option<String>),
    /// The titles the module ranked as a series' episodes.
    Episodes(Vec<i64>),
    Subtitles(Window, Option<Vec<SubEvent>>),
    Sound(i64, Option<Vec<u8>>),
    /// A disc's programs did something, and what they drew.
    Polled(Box<Polled>),
    /// The disc was asked for the menu above the one of this serial.
    Returned(i64, Result<Box<Answer>, String>),
    /// The session is over on the server, in the module's words.
    Over(String),
    Nothing,
}

struct Polled {
    poll: Poll,
    frame: Option<Frame>,
    /// The clip the programs started, with its stream, which a poll only names.
    clip: Option<Answer>,
}

struct Frame {
    url: String,
    picture: Arc<Pixmap>,
    /// There is something on it: discs keep an empty one up all through the film.
    drawn: bool,
}

/// A key that a disc's programs were sent and may do nothing with.
#[derive(Clone, Copy, PartialEq)]
enum Waited {
    Back,
    Skip,
}

struct Waiting {
    what: Waited,
    until: Instant,
    /// What was on the screen then.
    frames: u64,
    serial: i64,
}

enum Stage {
    Opening,
    On,
    /// It can't be played, in these words.
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Settings,
    Tracks(Tracks),
    /// The film's chapters.
    Chapters,
    /// Every title of the disc, for one whose menus can't get there.
    Titles,
}

/// What a chapter is called in the list: its number, and its name where the disc has one.
pub fn chapter_words(at: usize, name: Option<&str>) -> String {
    name.map_or_else(|| format!("Chapter {}", at + 1), |name| format!("{}. {name}", at + 1))
}

/// A line of the title list.
pub fn title_row(number: i64, main: bool, playing: bool) -> Row {
    Row {
        label: format!("Title {number}"),
        chosen: playing,
        works: true,
        look: Look::Radio,
        detail: main.then(|| "The main movie".to_owned()),
        ..Row::default()
    }
}

/// Everything on the screen that changes by itself, so that nothing is drawn while none of it does.
#[derive(Clone, Default, PartialEq)]
struct Seen {
    serial: i64,
    selected: i64,
    in_menu: bool,
    popup: bool,
    controls: bool,
    second: i64,
    picture: (Option<usize>, i64),
    java: Option<String>,
    java_menu: bool,
    lines: Vec<(u64, u64)>,
    note: bool,
    frame: u32,
    waiting: bool,
    state: Option<State>,
}

pub struct Deck {
    route: Route,
    /// Names the disc among the viewer's choices.
    key: String,
    link: Link,
    session: Session,
    /// The viewer's actions, one after the other.
    acts: Work<Done>,
    /// What can come in any order: subtitles, sounds, the title's name.
    side: Work<Done>,
    waker: Waker,
    stage: Stage,
    show: Show,
    name: Option<String>,
    place: place::Place,
    subs: Subs,
    status: Status,
    controls_until: Option<Instant>,
    panel: Option<Panel>,
    /// How far the panel's list is scrolled, as the last scene had it, and that it's new.
    scrolled: Option<f32>,
    fresh: bool,
    /// The remote is up here where its own style doesn't fit, which isn't kept.
    card: bool,
    second: bool,
    inserting: Option<Instant>,
    /// The stream that opens once the disc is in.
    held: Option<(Stream, f64)>,
    /// What the disc's programs drew last, whether anything is on it, and how many pictures there were.
    java: Option<String>,
    drawn: bool,
    frames: u64,
    /// The disc's Java menu was what the viewer is in, at the last look, and it was said.
    java_up: bool,
    java_said: bool,
    /// The button on a television that had focus while the menu wasn't there yet.
    offered: Option<&'static str>,
    /// How many times in a row Back went to the disc, and until when the next one leaves it.
    backs: u32,
    leave_by: Option<Instant>,
    /// The disc is looking for the menu above this one.
    returning: bool,
    waiting: Option<Waiting>,
    /// The screen of the disc whose clip Skip was tried on.
    passed: Option<i64>,
    /// The stream that opened last, how often it was tried, and when it is tried again.
    opened: Option<(Stream, f64)>,
    tries: usize,
    again_at: Option<Instant>,
    /// The clip that is open, for the thread that follows the disc's programs.
    clip: Arc<Mutex<Option<String>>>,
    polling: Option<Arc<AtomicBool>>,
    sounds: sounds::Sounds,
    loading: Option<Instant>,
    /// Whether the clip that was opened has shown a picture yet.
    blank: Blank,
    note: Option<(String, Instant)>,
    say: Option<String>,
    focus: Option<NodeId>,
    focused: Option<NodeId>,
    /// The serial of the menu whose buttons are up.
    menu_up: Option<i64>,
    due: Option<Instant>,
    seen: Seen,
    viewport: Option<Viewport>,
    /// How a 3D picture is shown, in words, while it is.
    three_d: Option<&'static str>,
    /// It plays in the corner of a page.
    pub corner: bool,
    /// It is in the system's small window, which has room for the picture and its subtitles alone.
    pub small: bool,
    /// It is over: the app lets go of it.
    pub leaving: bool,
    /// The full screen key was pressed.
    pub fullscreen: bool,
    /// A choice was made that is to be kept.
    pub keep: bool,
    /// The list of other devices was asked for.
    pub elsewhere: bool,
    /// The same, for the watch party's screen.
    pub party: bool,
    /// Back found nothing above the disc's menu, so it leaves the screen.
    pub out: bool,
    /// The sound is to be turned off, or on again.
    pub hushes: bool,
}

fn button_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, BUTTON, MOST_BUTTONS)
}

fn key_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, KEY, remote::FIRST.len() + remote::SECOND.len())
}

fn key_at(name: &str) -> Option<Key> {
    let at = numbered_by(name, KEY)?;
    remote::FIRST.iter().chain(&remote::SECOND).nth(at).copied()
}

/// The disc's arrows and OK for a pointer or a finger, in the order [`draw::OverMenu`] has them.
const PAD: [Key; 5] = [Key::Up, Key::Left, Key::Enter, Key::Right, Key::Down];

fn wants(query: &route::Query, picked: &prefs::Picked, choices: &Choices) -> Wants {
    Wants {
        audio: query.audio.clone(),
        subtitle: query.subtitle.clone(),
        subtitle_language: picked.subtitle_language.clone(),
        subtitles_off: picked.subtitles_off,
        film: query.film || (query.start.is_none() && choices.begin == Begin::Film),
    }
}

/// Whether this is something on the remote on the screen.
fn on_remote(id: NodeId) -> bool {
    key_names().iter().copied().chain([draw::PAGE, draw::REMOTE]).any(|name| NodeId::of(name) == id)
}

/// Follows what a disc's programs do until the deck is left: the module answers when something changed. `clip` names the
/// stream that is open. A poll names another clip only once and says nothing of where its stream is, so the session is
/// asked, and asked again, until it has said.
fn follow(
    link: &Link,
    sid: &str,
    over: &AtomicBool,
    clip: &Mutex<Option<String>>,
    send: &Sender<Done>,
    wake: &dyn Fn(),
) {
    let gone = |words: String| {
        let _ = send.send(Done::Over(words));
        wake();
    };
    let mut since = -1;
    while !over.load(Ordering::Relaxed) {
        let poll = match link.poll(sid, since) {
            Ok(poll) => poll,
            Err(None) => {
                std::thread::sleep(POLL_AGAIN);
                continue;
            }
            Err(Some(words)) => return gone(words),
        };
        since = poll.change;
        let media = poll.presentation.as_ref().and_then(|on| on.media.as_ref());
        let named = media.filter(|media| media.is_clip() && !media.token.is_empty()).map(|media| &media.token);
        let other =
            named.is_some_and(|token| clip.lock().unwrap_or_else(PoisonError::into_inner).as_ref() != Some(token));
        let mut started = None;
        while other && started.is_none() && !over.load(Ordering::Relaxed) {
            match link.now(sid) {
                Ok(answer) => started = Some(answer),
                Err(None) => std::thread::sleep(POLL_AGAIN),
                Err(Some(words)) => return gone(words),
            }
        }
        let frame = poll.frame.then(|| {
            let url = link.java_frame(sid, poll.change);
            let picture = link.fetch(&url).ok().and_then(|bytes| decode(&bytes, 1920, 1080))?;
            let drawn = plan::drawn_share(picture.data_as_u8_slice()) >= plan::DRAWN_SHARE;
            Some(Frame { url, picture, drawn })
        });
        let last = poll.gone;
        if send.send(Done::Polled(Box::new(Polled { poll, frame: frame.flatten(), clip: started }))).is_err() {
            return;
        }
        wake();
        if last {
            return;
        }
    }
}

fn language(pick: Option<&Pick>) -> Option<String> {
    match pick? {
        Pick::Language(language) => Some(language.clone()),
        Pick::Number(_) | Pick::Off => None,
    }
}

impl Deck {
    pub fn new(route: Route, api: Api, waker: &Waker, hands: &mut Hands<'_>, now: Instant) -> Self {
        let key = format!("{}/{}", route.module, route.item);
        let choices = hands.discs.of(&key);
        let picked = hands.discs.picked(&key);
        let query = &route.query;
        let wants = wants(query, &picked, &choices);
        let inserting = query.insert && query.fx.unwrap_or(choices.insert_animation);
        let link = Link::new(api, &route.module);
        let mut deck = Self {
            key,
            session: Session::default(),
            acts: Work::with(waker, 1),
            side: Work::with(waker, 2),
            waker: waker.clone(),
            stage: Stage::Opening,
            show: Show::new(wants, choices.locks),
            name: None,
            place: place::Place::default(),
            subs: Subs::default(),
            status: Status::default(),
            controls_until: None,
            panel: None,
            scrolled: None,
            fresh: true,
            card: false,
            second: false,
            inserting: inserting.then_some(now),
            held: None,
            java: None,
            drawn: false,
            frames: 0,
            java_up: false,
            java_said: false,
            offered: None,
            backs: 0,
            leave_by: None,
            returning: false,
            waiting: None,
            passed: None,
            opened: None,
            tries: 0,
            again_at: None,
            clip: Arc::default(),
            polling: None,
            sounds: sounds::Sounds::default(),
            loading: Some(now),
            blank: Blank::default(),
            note: None,
            say: None,
            focus: None,
            focused: None,
            menu_up: None,
            due: Some(now),
            seen: Seen::default(),
            viewport: None,
            three_d: None,
            corner: false,
            small: false,
            leaving: false,
            fullscreen: false,
            keep: false,
            elsewhere: false,
            party: false,
            out: false,
            hushes: false,
            route,
            link,
        };
        if hands.player.is_none() {
            deck.stage = Stage::Failed(hands.no_player.to_owned());
            deck.inserting = None;
            return deck;
        }
        if inserting && choices.drive_is_heard() {
            deck.sounds.drive(hands.folder, hands.maker, hands.muted);
        }
        deck.open(choices, &picked);
        deck
    }

    fn open(&mut self, choices: Choices, picked: &prefs::Picked) {
        let query = &self.route.query;
        let off = picked.subtitles_off || query.subtitle == Some(Pick::Off);
        let how = Open {
            start: query.start.clone().unwrap_or_else(Start::root_menu),
            wide: true,
            audio_language: language(query.audio.as_ref()).or_else(|| picked.audio_language.clone()),
            subtitle_language: language(query.subtitle.as_ref())
                .or_else(|| picked.subtitle_language.clone().filter(|_| !off)),
            angle: query.angle.or(picked.angle),
            ignore_locks: !choices.locks,
        };
        let (link, item, session) = (self.link.clone(), self.route.item.clone(), self.session.clone());
        self.acts.start(move || Done::Opened(link.open(&item, &how, &session).map(Box::new)));
        let (link, item) = (self.link.clone(), self.route.item.clone());
        self.side.start(move || Done::Named(link.name(&item)));
        let (link, item) = (self.link.clone(), self.route.item.clone());
        self.side.start(move || Done::Episodes(link.episodes(&item)));
    }

    pub fn is(&self, route: &Route) -> bool {
        self.route == *route
    }

    fn choices(&self, hands: &Hands<'_>) -> Choices {
        hands.discs.of(&self.key)
    }

    /// Tells the module that the viewer left, and lets go of the picture. `wait`: the app closes, so there's no later.
    pub fn leave(&mut self, player: Option<&mut (dyn Engine + 'static)>, wait: bool) {
        self.leaving = true;
        if let Some(save) = self.place.take() {
            let (link, item) = (self.link.clone(), self.route.item.clone());
            if wait {
                link.keep(&item, &save, CLOSING);
            } else {
                std::thread::spawn(move || link.keep(&item, &save, CLOSING));
            }
        }
        if let Some(player) = player {
            player.stop();
        }
        if let Some(polling) = self.polling.take() {
            polling.store(true, Ordering::Relaxed);
        }
        let Some(sid) = self.session.leave() else { return };
        let link = self.link.clone();
        if wait {
            link.close(&sid, CLOSING);
        } else {
            // On a thread of its own, as this deck's are over with it.
            std::thread::spawn(move || link.close(&sid, link::OPENING));
        }
    }

    /// What it is called: its name in the library, or what is printed on the disc.
    pub fn heading(&self) -> String {
        let label = self.show.info.as_ref().map(|info| plan::label_name(&info.label));
        let named = |name: &String| !name.is_empty();
        self.name.clone().filter(named).or(label.filter(named)).unwrap_or_else(|| self.kind().to_owned())
    }

    fn kind(&self) -> &'static str {
        match &self.show.info {
            Some(info) => info.disc(),
            None if self.route.module.contains("blu") => "Blu-ray",
            None => "DVD",
        }
    }

    /// What plays now, under the heading.
    pub fn line(&self) -> String {
        if self.java_menu() {
            return MENU_WORDS.into();
        }
        if let Some(title) = self.show.title() {
            let name = plan::title_name(title, self.show.info.as_ref());
            let scenes = match title.chapters.len() {
                0 | 1 => String::new(),
                many => format!(" · {many} scenes"),
            };
            let popup = match (self.show.has_popup(), self.show.popup_open) {
                (true, true) => " · pop-up menu (Back closes it)",
                (true, false) => " · Menu key: pop-up menu",
                (false, _) => "",
            };
            return format!("{name}{scenes}{popup}");
        }
        if self.show.is_bdj() { "Interactive feature".into() } else { format!("{} menu", self.kind()) }
    }

    /// Whether the viewer is in a menu that the disc's own programs draw.
    fn java_menu(&self) -> bool {
        let main = self.show.info.as_ref().and_then(|info| info.main_title);
        matches!(self.stage, Stage::On) && plan::in_java_menu(&self.show.on, main, self.drawn && self.java.is_some())
    }

    /// The disc's own key that passes the clip that plays. The disc decides: one that did nothing with it isn't asked
    /// again for that clip.
    fn pass_key(&self) -> Option<Key> {
        if self.passed == Some(self.show.on.serial) || !matches!(self.stage, Stage::On) {
            return None;
        }
        plan::skip_key(&self.show.on, self.drawn && self.java.is_some())
            .map(|key| if key == "menu" { Key::Menu } else { Key::Next })
    }

    /// The disc's programs run and have drawn nothing at all yet, which can take half a minute.
    fn starting(&self) -> bool {
        self.java_menu() && self.java.is_none()
    }

    /// What can be done while a Java menu isn't there yet: pass the clip, or go to the film.
    fn meanwhile(&self) -> Vec<Press> {
        if !self.java_menu() {
            return Vec::new();
        }
        let pass = self.pass_key().map(|_| Press::new(draw::PASS, "Skip", "Skip"));
        let film = self.starting().then(|| Press::new(draw::FILM, "Play movie", "Play movie"));
        pass.into_iter().chain(film).collect()
    }

    /// Sends the disc's own key for Skip, and looks soon whether it did anything.
    fn pass(&mut self, hands: &mut Hands<'_>, now: Instant) {
        let Some(key) = self.pass_key() else { return };
        let name = if key == Key::Menu { "menu" } else { "next" };
        self.passed = Some(self.show.on.serial);
        self.wait_for(Waited::Skip, now);
        let act = Act::Key { key: name.into(), position_sec: self.status.position };
        self.run(vec![Order::Java(act)], hands, now);
    }

    fn wait_for(&mut self, what: Waited, now: Instant) {
        let serial = self.show.on.serial;
        self.waiting = Some(Waiting { what, until: now + JAVA_ANSWERS, frames: self.frames, serial });
    }

    /// Back in a Java menu. Blu-ray's Java knows no Back key: its pop-up key closes the menu over the film. A disc that
    /// does nothing with it is left by a second Back. `false` when this one leaves.
    fn java_back(&mut self, hands: &mut Hands<'_>, now: Instant) -> bool {
        if self.leave_by.is_some_and(|by| now < by) || self.backs >= MOST_JAVA_BACKS {
            self.stayed();
            return false;
        }
        self.backs += 1;
        self.wait_for(Waited::Back, now);
        let orders = self.show.key(Key::Menu, &self.status, now);
        self.run(orders, hands, now);
        true
    }

    /// The viewer did something else than going back.
    fn stayed(&mut self) {
        (self.backs, self.leave_by) = (0, None);
    }

    /// Whether the disc's programs did something with the key they were sent, once they had time to.
    fn answered(&mut self, now: Instant) {
        let Some(waiting) = self.waiting.take_if(|waiting| waiting.until <= now) else { return };
        if waiting.serial != self.show.on.serial {
            return;
        }
        let words = match waiting.what {
            Waited::Back if waiting.frames != self.frames => return,
            Waited::Back => {
                self.leave_by = Some(now + LEAVE_WITHIN);
                "Press Back again to leave the disc."
            }
            Waited::Skip => "The disc doesn't skip this part.",
        };
        self.say = Some(words.into());
        self.note = Some((words.into(), now + NOTE));
    }

    /// Turns the sounds beside the film off, or on again. The film's own player is the app's.
    pub fn hush(&mut self, muted: bool) {
        self.sounds.mute(muted);
    }

    /// The mouse moved. `true` when the screen changes with it.
    pub fn stirred(&mut self, hands: &mut Hands<'_>, now: Instant) -> bool {
        if !self.java_menu() || self.panel.is_some() {
            return false;
        }
        let choices = self.choices(hands);
        let away = !self.controls(&choices);
        self.show_controls(&choices, now);
        away
    }

    /// Whether something is over the disc that Back puts away first.
    pub fn covered(&self) -> bool {
        self.inserting.is_some() || self.panel.is_some() || self.card
    }

    // ---- What happens -------------------------------------------------------------------------------------------

    fn send(&self, act: Act, told: Option<i64>) {
        let Some(sid) = self.session.id() else { return };
        let link = self.link.clone();
        self.acts.start(move || Done::Answered { told, result: link.act(&sid, &act).map(Box::new) });
    }

    fn run(&mut self, orders: Vec<Order>, hands: &mut Hands<'_>, now: Instant) {
        for order in orders {
            match order {
                Order::Open(stream, at) if self.inserting.is_some() => self.held = Some((stream, at)),
                Order::Open(stream, at) => self.open_stream(&stream, at, hands, now),
                Order::Close => {
                    (self.held, self.opened, self.again_at) = (None, None, None);
                    if let Some(player) = &mut hands.player {
                        player.stop();
                    }
                }
                Order::Seek(to) => {
                    if let Some(player) = &mut hands.player {
                        let over = player.status().state == State::Ended;
                        player.seek(to);
                        if over {
                            player.play();
                        }
                    }
                }
                Order::Play if self.show.has_clip() => {
                    if let Some(player) = &mut hands.player {
                        player.play();
                    }
                }
                Order::Pause if self.show.has_clip() => {
                    if let Some(player) = &mut hands.player {
                        player.pause();
                    }
                }
                Order::Play | Order::Pause => {}
                Order::Music(song) => {
                    let url = song.map(|song| self.link.stream(&song.url));
                    self.sounds.music(url.as_deref(), hands.maker, hands.muted, &self.waker);
                }
                Order::MusicHeld(held) => self.sounds.hold(held),
                Order::MusicStep(by) => self.sounds.step(by),
                Order::Send(act) => self.send(act, None),
                Order::Tell(act) => self.send(act, Some(self.show.on.serial)),
                Order::Java(act) => {
                    let Some(sid) = self.session.id() else { continue };
                    let link = self.link.clone();
                    self.acts.start(move || {
                        if let Err(error) = link.act(&sid, &act) {
                            log::warn!("The disc's programs didn't hear a key: {error}");
                        }
                        Done::Nothing
                    });
                }
                Order::Sound(id) => self.sound(id, hands),
                Order::Say(words) => {
                    self.say = Some(words.clone());
                    self.note = Some((words, now + NOTE));
                }
                Order::Choose(tracks) => self.open_panel(Some(Panel::Tracks(tracks))),
                Order::Leave => self.leaving = true,
            }
        }
        self.due = Some(now);
    }

    fn open_stream(&mut self, stream: &Stream, at: f64, hands: &mut Hands<'_>, now: Instant) {
        if self.opened.as_ref().is_none_or(|(before, _)| before.token != stream.token) {
            self.tries = 0;
        }
        (self.opened, self.again_at) = (Some((stream.clone(), at)), None);
        self.loading = Some(now);
        self.blank = Blank::default();
        let url = self.link.stream(&stream.url);
        let three_d = hands.discs.three_d(&self.key);
        let Some(player) = &mut hands.player else { return };
        if let Err(problem) = stage::open(*player, &url, at, hands.muted, three_d) {
            self.stage = Stage::Failed(problem);
        }
    }

    fn sound(&mut self, id: i64, hands: &Hands<'_>) {
        if !self.sounds.play(id, hands.maker, hands.muted) {
            return;
        }
        let Some(sid) = self.session.id() else { return };
        let link = self.link.clone();
        self.side.start(move || Done::Sound(id, link.fetch(&link.sound(&sid, id)).ok()));
    }

    fn take(&mut self, answer: Answer, hands: &mut Hands<'_>, now: Instant) {
        let (serial, selected) = (self.show.on.serial, self.show.selected);
        let first = !matches!(self.stage, Stage::On);
        let orders = self.show.take(answer, &self.status, now);
        self.stage = Stage::On;
        self.name_clip();
        self.run(orders, hands, now);
        self.took(serial, selected, first, now);
    }

    fn name_clip(&self) {
        *self.clip.lock().unwrap_or_else(PoisonError::into_inner) = self.show.clip().map(str::to_owned);
    }

    /// After something new came: what is said of it, and where focus goes.
    fn took(&mut self, serial: i64, selected: i64, first: bool, now: Instant) {
        if self.show.is_bdj() && self.polling.is_none() {
            self.poll();
        }
        if !self.show.is_bdj() {
            (self.java, self.drawn) = (None, false);
        }
        let java = self.java_menu();
        if java && !self.java_said {
            // Said once as it starts, and once when it's there.
            self.java_said = self.java.is_some();
            if self.java_said || !self.java_up {
                self.say = Some(if self.java_said { MENU_WORDS.into() } else { STARTING.into() });
            }
        }
        self.java_said &= java;
        if java {
            // Its menu's clips and loops are nothing to tell of each time.
        } else if first || self.show.on.serial != serial {
            self.say = Some(match self.show.on.kind {
                Kind::Title => {
                    let title = self.show.title().map(|title| plan::title_name(title, self.show.info.as_ref()));
                    format!("Playing {}", title.unwrap_or_default())
                }
                Kind::Menu => match self.show.buttons().len() {
                    0 => format!("{} menu", self.kind()),
                    many => format!("Disc menu, {many} options. Use the arrow keys and Enter."),
                },
                Kind::Stop if self.show.on.reason.is_empty() => "Playback stopped.".into(),
                Kind::Stop => self.show.on.reason.clone(),
            });
        }
        if first || self.show.on.serial != serial {
            if matches!(self.panel, Some(Panel::Tracks(_) | Panel::Chapters | Panel::Titles)) {
                self.panel = None;
            }
            if first {
                self.controls_until = Some(now + Duration::from_secs(4));
            }
        } else if self.show.selected != selected && self.focused.is_some_and(|id| self.button_of(id).is_some()) {
            self.focus = self.selected_node();
        }
    }

    /// Follows what a disc's programs do, on a thread of its own: the module answers when something changed.
    fn poll(&mut self) {
        let Some(sid) = self.session.id() else { return };
        let over = Arc::new(AtomicBool::new(false));
        self.polling = Some(over.clone());
        let (link, waker, clip) = (self.link.clone(), self.waker.clone(), self.clip.clone());
        let send = self.side.sender();
        std::thread::spawn(move || follow(&link, &sid, &over, &clip, &send, &|| waker.wake()));
    }

    fn finish(&mut self, done: Done, hands: &mut Hands<'_>, now: Instant) {
        match done {
            Done::Opened(Ok(answer)) => self.take(*answer, hands, now),
            Done::Opened(Err(words)) => {
                self.say = Some(words.clone());
                self.stage = Stage::Failed(words);
                self.inserting = None;
                self.sounds.hush();
            }
            Done::Answered { told, result } => match result {
                Ok(answer) if told.is_some_and(|serial| serial == answer.presentation.serial) => {}
                Ok(answer) => self.take(*answer, hands, now),
                Err(words) if told.is_some() => log::warn!("The disc didn't hear of a button: {words}"),
                Err(words) => self.run(vec![Order::Say(words)], hands, now),
            },
            Done::Named(name) => self.name = name,
            Done::Episodes(episodes) => self.place.ranked(&episodes),
            Done::Subtitles(window, events) => self.subs.arrived(window, events),
            Done::Sound(id, Some(bytes)) => {
                self.sounds.arrived(id, &bytes, hands.folder, hands.maker, hands.muted);
            }
            Done::Returned(before, result) => {
                self.returning = false;
                if let Ok(answer) = result {
                    self.take(*answer, hands, now);
                }
                // Nothing above this menu, or nobody to say: out of the disc.
                self.out = self.show.on.serial == before;
            }
            Done::Polled(polled) => {
                let Polled { mut poll, frame, clip } = *polled;
                if poll.gone {
                    self.polling = None;
                }
                if let Some(Frame { url, picture, drawn }) = frame {
                    hands.art.arrived(url.clone(), picture);
                    (self.java, self.drawn) = (Some(url), drawn);
                    self.frames += 1;
                }
                let (serial, selected) = (self.show.on.serial, self.show.selected);
                let mut orders = Vec::new();
                if let Some(clip) = clip {
                    poll.presentation = None;
                    orders = self.show.take(clip, &self.status, now);
                }
                orders.extend(self.show.heard(poll, &self.status, now));
                self.name_clip();
                self.run(orders, hands, now);
                self.took(serial, selected, false, now);
            }
            Done::Over(words) => {
                // Try again opens the disc anew: this session has nothing more to say.
                (self.session, self.polling) = (Session::default(), None);
                self.say = Some(words.clone());
                self.stage = Stage::Failed(words);
            }
            Done::Sound(_, None) | Done::Nothing => {}
        }
    }

    /// Something came, or it's time. `true` when the screen changes with it.
    pub fn wake(&mut self, hands: &mut Hands<'_>, now: Instant) -> bool {
        self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
        self.sounds.starts_over(self.show.song_loops());
        let mut changed = false;
        while let Some(done) = self.acts.finished().or_else(|| self.side.finished()) {
            self.finish(done, hands, now);
            self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
            changed = true;
        }
        if self.inserting.is_some_and(|since| (now - since).as_secs_f32() >= sound::LONG) {
            self.inserted(hands, now);
        }
        if matches!(self.stage, Stage::On) && self.held.is_none() {
            let orders = self.show.look(&self.status, &[], now);
            if !orders.is_empty() {
                self.run(orders, hands, now);
                self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
            }
            let error = hands.player.as_ref().and_then(|player| player.snapshot().error);
            let unplayable = error.as_deref().is_some_and(witty_player::unplayable);
            let failed = self.show.has_clip() && self.status.state == State::Failed;
            if !failed {
                self.again_at = None;
            }
            // It never began: its server didn't have it ready, as far as can be told.
            let began = self.opened.as_ref().is_none_or(|(_, from)| self.status.position > from + 0.5);
            if failed && !unplayable && !began && self.tries < BUSY.len() {
                let at = *self.again_at.get_or_insert(now + BUSY[self.tries]);
                self.loading.get_or_insert(now);
                if at <= now
                    && let Some((stream, from)) = self.opened.clone()
                {
                    self.tries += 1;
                    self.open_stream(&stream, from, hands, now);
                    self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
                }
            } else if failed {
                let words = match error {
                    Some(words) if witty_player::unplayable(&words) => witty_player::UNPLAYABLE,
                    _ => "The disc's picture stopped, and can't be played on.",
                };
                self.stage = Stage::Failed(words.into());
            }
        }
        // No first picture after as long as a film is given: said, with the same ways on.
        if matches!(self.stage, Stage::On)
            && self.show.has_clip()
            && let Some(player) = &mut hands.player
        {
            let grew = self.blank.filling(player.snapshot().buffered);
            if !self.blank.seen {
                self.blank.look(player.stats().map(|stats| stats.shown), player.waiting());
            }
            let going = self.held.is_none() && matches!(self.status.state, State::Playing | State::Loading);
            if self.blank.too_long(going, grew, now) {
                player.pause();
                let words = "No picture came from this disc.";
                self.stage = Stage::Failed(words.into());
                self.say = Some(words.into());
                changed = true;
            }
        }
        if self.status.state != State::Loading && self.again_at.is_none() {
            self.loading = None;
        } else if self.show.has_clip() {
            self.loading.get_or_insert(now);
        }
        if self.controls_until.is_some_and(|until| until <= now) {
            self.controls_until = None;
        }
        if self.note.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.note = None;
        }
        self.answered(now);
        self.look_at_java();
        let up = self.show.in_menu(&self.status, now).then_some(self.show.on.serial);
        if up != self.menu_up {
            self.menu_up = up;
            // Focus goes to a menu that comes up, unless the viewer works it with the remote.
            if up.is_some() && self.panel.is_none() && !self.remote_has_focus() {
                self.focus = self.selected_node();
            }
        }
        self.keep_place(now);
        let choices = self.choices(hands);
        self.ask_for_subtitles(choices.forced);
        self.due = self.next_due(&choices, now);
        let seen = self.look(&choices, now);
        changed |= seen != self.seen;
        self.seen = seen;
        changed
    }

    /// A Java menu that comes up has the keys, wherever focus was. On a television, which has no pointer and no Tab, what
    /// can be done while there is no menu yet has focus instead.
    fn look_at_java(&mut self) {
        let up = self.java_menu();
        let tv = self.viewport.is_some_and(|viewport| viewport.tv);
        let offered = self.meanwhile().first().map(|press| press.key).filter(|_| tv);
        if up && (!self.java_up || offered != self.offered) && self.panel.is_none() && !self.remote_has_focus() {
            self.focus = Some(NodeId::of(offered.unwrap_or(draw::PICTURE)));
        }
        (self.java_up, self.offered) = (up, offered);
    }

    /// Tells the server where the film got to: every so often, on pause, at the end and on moving to another title.
    fn keep_place(&mut self, now: Instant) {
        if !matches!(self.stage, Stage::On) || self.held.is_some() {
            return;
        }
        let state = self.status.state;
        // A stream that is still opening has no place yet.
        if state == State::Loading {
            return;
        }
        let playing = self.show.title().map(|title| (title.ttn, title.duration_sec, self.status.position));
        let main = self.show.info.as_ref().and_then(|info| info.main_title);
        if let Some(save) = self.place.look(playing, main, state == State::Playing, now) {
            let (link, item) = (self.link.clone(), self.route.item.clone());
            self.side.start(move || {
                link.keep(&item, &save, link::USUAL);
                Done::Nothing
            });
        }
    }

    fn inserted(&mut self, hands: &mut Hands<'_>, now: Instant) {
        self.inserting = None;
        if let Some((stream, at)) = self.held.take() {
            self.open_stream(&stream, at, hands, now);
            self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
        }
        self.controls_until = Some(now + Duration::from_secs(4));
    }

    fn ask_for_subtitles(&mut self, forced: bool) {
        let (Some(title), Some(sid)) = (self.show.title(), self.session.id()) else { return };
        for window in self.subs.wanted(title, forced, self.status.position) {
            let (link, sid) = (self.link.clone(), sid.clone());
            self.side.start(move || {
                let events = link.subtitles(&sid, window);
                Done::Subtitles(window, events.map_err(|error| log::warn!("No subtitles: {error}")).ok())
            });
        }
    }

    fn look(&self, choices: &Choices, now: Instant) -> Seen {
        let controls = self.controls(choices);
        let lines = self.show.title().map(|title| self.subs.now(title, choices.forced, self.status.position));
        Seen {
            serial: self.show.on.serial,
            selected: self.show.selected,
            in_menu: self.show.in_menu(&self.status, now),
            popup: self.show.popup_open,
            controls,
            second: if controls && self.show.title().is_some() { self.status.position as i64 } else { 0 },
            picture: (self.show.opening(now), self.show.highlight(&self.status, now).0),
            java: self.java.clone(),
            java_menu: self.java_menu(),
            lines: lines.unwrap_or_default().iter().map(|line| (line.start.to_bits(), line.end.to_bits())).collect(),
            note: self.note.is_some(),
            frame: self.inserting.map_or(0, |since| ((now - since).as_millis() / FRAME.as_millis()) as u32 + 1),
            waiting: self.waits(now),
            state: Some(self.status.state),
        }
    }

    fn still(&self) -> bool {
        self.viewport.is_some_and(|viewport| viewport.comfort.reduce_motion)
    }

    /// A clip has been loading long enough to say so.
    fn waits(&self, now: Instant) -> bool {
        matches!(self.stage, Stage::Opening | Stage::On) && self.loading.is_some_and(|since| now >= since + PATIENCE)
    }

    fn next_due(&self, choices: &Choices, now: Instant) -> Option<Instant> {
        if let Some(since) = self.inserting {
            let end = since + Duration::from_secs_f32(sound::LONG);
            return Some(if self.still() || self.corner { end } else { (now + FRAME).min(end) });
        }
        let mut dues: Vec<Instant> = self.controls_until.into_iter().collect();
        dues.extend(self.note.as_ref().map(|(_, until)| *until));
        dues.extend(self.loading.map(|since| since + PATIENCE).filter(|at| *at > now));
        if !matches!(self.stage, Stage::On) {
            return dues.into_iter().min();
        }
        dues.extend(self.show.due(&self.status, now));
        dues.extend(self.blank.due());
        dues.extend(self.again_at);
        dues.extend(self.waiting.as_ref().map(|waiting| waiting.until));
        if let Some(title) = self.show.title()
            && self.status.state == State::Playing
        {
            if self.controls(choices) && !self.corner {
                dues.push(now + SECOND);
            }
            dues.extend(self.place.due().filter(|at| *at > now));
            let next = self.subs.next_change(title, choices.forced, self.status.position);
            let wait = next.map(|at| (at - self.status.position).clamp(0.02, 600.0));
            dues.extend(wait.map(|wait| now + Duration::from_secs_f64(wait)));
        }
        dues.into_iter().min()
    }

    pub const fn alarm(&self) -> Option<Instant> {
        self.due
    }

    /// What is to be said to someone who can't see the screen, and where focus is to go.
    pub fn told(&mut self) -> (Option<String>, Option<NodeId>) {
        (self.say.take(), self.focus.take())
    }

    // ---- What the viewer does -----------------------------------------------------------------------------------

    /// Whether the controls are over the picture: while they're wanted, and always when a film isn't going.
    fn controls(&self, choices: &Choices) -> bool {
        if !matches!(self.stage, Stage::On) || self.show.on.kind == Kind::Stop {
            return matches!(self.stage, Stage::Opening);
        }
        // Over a disc's own menu they come when they are asked for: the disc has its own picture, and its own keys.
        if self.java_menu() {
            return self.controls_until.is_some() || choices.hide_after == 0;
        }
        let film = self.show.title().is_some() && self.show.has_clip() && self.status.state != State::Playing;
        // A picture that is held until the viewer goes on has nothing else on it to press.
        let held = plan::onward(&self.show.on) == Some(plan::Onward::Continue);
        self.controls_until.is_some() || choices.hide_after == 0 || film || held
    }

    fn show_controls(&mut self, choices: &Choices, now: Instant) {
        // Nothing put them away would leave a menu under them for good, so "never" is a while there.
        let tenths = if choices.hide_after == 0 { 60 } else { u64::from(choices.hide_after) };
        self.controls_until = Some(now + Duration::from_millis(tenths * 100));
        self.due = Some(now);
    }

    fn open_panel(&mut self, panel: Option<Panel>) {
        (self.panel, self.scrolled, self.fresh) = (panel, None, true);
    }

    /// Whether the remote is a card here whatever its style: on a small window, on a television, and in the corner.
    fn only_card(&self) -> bool {
        self.corner
            || self.viewport.is_none_or(|viewport| viewport.tv || viewport.size.0 <= 700.0 || viewport.size.1 <= 560.0)
    }

    fn remote_up(&self, choices: &Choices) -> bool {
        if self.only_card() { self.card } else { choices.remote }
    }

    fn turn_remote(&mut self, hands: &mut Hands<'_>, now: Instant) {
        let choices = self.choices(hands);
        if self.only_card() {
            self.card = !self.card;
        } else {
            hands.discs.pick(&self.key, prefs::Pick::Remote(!choices.remote));
            self.keep = true;
        }
        self.show_controls(&choices, now);
        // A disc's menu keeps the arrows on its picture, so a television's viewer is taken to the remote.
        if self.card && self.java_menu() && self.viewport.is_some_and(|viewport| viewport.tv) {
            self.focus = remote::FIRST.iter().position(|key| *key == Key::Enter).map(|at| NodeId::of(key_names()[at]));
        }
    }

    fn key(&mut self, key: Key, hands: &mut Hands<'_>, now: Instant) {
        if self.java_menu() && key == Key::Return {
            self.out |= !self.java_back(hands, now);
            return;
        }
        self.stayed();
        if self.java_menu() {
            // A remote's Next key, or its fast forward where it has no Next, passes a clip.
            if matches!(key, Key::Next | Key::Forward) && self.pass_key().is_some() {
                return self.pass(hands, now);
            }
        }
        let before = self.show.selected;
        let orders = self.show.key(key, &self.status, now);
        self.run(orders, hands, now);
        if self.show.selected != before {
            self.focus = self.selected_node().filter(|_| !self.remote_has_focus());
        }
        if self.show.title().is_some() && !self.show.is_bdj() {
            let choices = self.choices(hands);
            self.show_controls(&choices, now);
        }
    }

    fn remote_has_focus(&self) -> bool {
        // Over a Java menu nothing but the remote has the keys that turn it and put it away.
        self.focused.is_some_and(|id| {
            key_names().iter().any(|name| NodeId::of(name) == id) || self.java_menu() && on_remote(id)
        })
    }

    /// One of its buttons was pressed. `false` for what isn't its own.
    pub fn act(&mut self, name: &str, hands: &mut Hands<'_>, now: Instant) -> bool {
        self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
        let choices = self.choices(hands);
        self.backs = 0;
        if let Some(at) = numbered_by(name, BUTTON) {
            let button = self.show.buttons().get(at).map(|button| button.n);
            let orders = button.map(|button| self.show.pressed(button, &self.status)).unwrap_or_default();
            self.run(orders, hands, now);
            return true;
        }
        if let Some(key) = key_at(name) {
            self.key(key, hands, now);
            if self.java_menu() {
                self.show_controls(&choices, now);
            }
            return true;
        }
        if let Some(at) = numbered_by(name, CHOOSE) {
            self.chosen(at, hands, now);
            return true;
        }
        if let Some(part) = numbered_by(name, SEEK) {
            let all = self.show.title().map_or(0.0, |title| title.duration_sec);
            let orders = self.show.seek_to(all * (part as f64 + 0.5) / SEEK_PARTS as f64);
            self.run(orders, hands, now);
            self.show_controls(&choices, now);
            return true;
        }
        let orders = match name {
            draw::PICTURE => return self.picture_pressed(&choices, hands, now),
            draw::SKIP_INSERT => {
                self.sounds.hush();
                self.inserted(hands, now);
                Vec::new()
            }
            draw::SETTINGS => {
                self.open_panel(Some(Panel::Settings));
                return true;
            }
            draw::PANEL_CLOSE => {
                self.close_panel(&choices, now);
                return true;
            }
            draw::AUDIO => return self.pressed_key(Key::Audio, hands, now),
            draw::SUBTITLES => return self.pressed_key(Key::Subtitle, hands, now),
            draw::ANGLE => return self.pressed_key(Key::Angle, hands, now),
            draw::MENU => return self.pressed_key(Key::Menu, hands, now),
            draw::CHAPTERS => {
                self.open_panel(Some(Panel::Chapters));
                return true;
            }
            draw::TITLES => {
                self.open_panel(Some(Panel::Titles));
                return true;
            }
            draw::REMOTE => {
                self.turn_remote(hands, now);
                return true;
            }
            draw::PAGE => {
                self.second = !self.second;
                Vec::new()
            }
            draw::FULLSCREEN => {
                self.fullscreen = true;
                Vec::new()
            }
            draw::FLAT => {
                hands.discs.pick(&self.key, prefs::Pick::ThreeD(ThreeD::Stored));
                self.changed_3d(hands);
                Vec::new()
            }
            draw::PASS => {
                self.pass(hands, now);
                return true;
            }
            draw::HUSH => {
                self.hushes = true;
                Vec::new()
            }
            draw::OPEN => {
                (self.corner, self.card) = (false, false);
                Vec::new()
            }
            draw::STOP => vec![Order::Leave],
            draw::AGAIN => return self.again(&choices, hands, now),
            draw::TITLE_MENU => vec![self.show.title_menu(&self.status)],
            draw::FILM => vec![self.show.play_film()],
            draw::RESUME => vec![Order::Send(Act::Resume)],
            draw::ONWARD => vec![Order::Send(Act::Ended)],
            draw::PLAY => self.show.toggle(&self.status),
            draw::PREVIOUS => self.show.chapter(false, &self.status),
            draw::NEXT => self.show.chapter(true, &self.status),
            draw::REWIND => self.show.step(-10.0, &self.status),
            draw::FORWARD => self.show.step(30.0, &self.status),
            _ => return name.starts_with(PREFIX),
        };
        self.run(orders, hands, now);
        self.show_controls(&choices, now);
        true
    }

    fn pressed_key(&mut self, key: Key, hands: &mut Hands<'_>, now: Instant) -> bool {
        self.key(key, hands, now);
        true
    }

    /// The picture itself: Enter for a disc's programs, play or pause in a film, and the controls anywhere else.
    fn picture_pressed(&mut self, choices: &Choices, hands: &mut Hands<'_>, now: Instant) -> bool {
        if self.panel.is_some() {
            self.close_panel(choices, now);
        } else if self.show.is_bdj() {
            self.key(Key::Enter, hands, now);
        } else if self.show.title().is_some() {
            let orders = self.show.toggle(&self.status);
            self.run(orders, hands, now);
            self.show_controls(choices, now);
        } else if self.controls_until.take().is_none() {
            self.show_controls(choices, now);
        }
        true
    }

    fn close_panel(&mut self, choices: &Choices, now: Instant) {
        let back_to = match self.panel {
            Some(Panel::Settings) => draw::SETTINGS,
            Some(Panel::Tracks(Tracks::Audio)) => draw::AUDIO,
            Some(Panel::Tracks(Tracks::Subtitles)) => draw::SUBTITLES,
            Some(Panel::Tracks(Tracks::Angles)) => draw::ANGLE,
            Some(Panel::Chapters) => draw::CHAPTERS,
            Some(Panel::Titles) => draw::TITLES,
            None => return,
        };
        self.panel = None;
        self.focus = Some(NodeId::of(back_to));
        self.show_controls(choices, now);
    }

    /// After a failure: opens what played again from where it stood, or the disc from the start.
    fn again(&mut self, choices: &Choices, hands: &mut Hands<'_>, now: Instant) -> bool {
        self.loading = Some(now);
        let picked = hands.discs.picked(&self.key);
        (self.tries, self.again_at) = (0, None);
        if self.session.id().is_none() {
            self.stage = Stage::Opening;
            self.show = Show::new(wants(&self.route.query, &picked, choices), choices.locks);
            (self.java, self.drawn) = (None, false);
            self.open(*choices, &picked);
            return true;
        }
        self.stage = Stage::On;
        let at = self.status.position;
        let Some(title) = self.show.title().map(|title| title.ttn) else {
            self.run(vec![self.show.title_menu(&self.status)], hands, now);
            return true;
        };
        // A track chosen again is a new stream from this place on.
        let audio = self.show.title().map_or(0, |title| title.audio_stream);
        log::info!("Playing title {title} again from {at}");
        self.run(vec![Order::Send(Act::Audio { stream: audio, position_sec: at })], hands, now);
        true
    }

    fn changed_3d(&mut self, hands: &mut Hands<'_>) {
        self.keep = true;
        let mode = hands.discs.three_d(&self.key);
        self.say = Some(match prefs::three_d_words(mode) {
            Some(words) => format!("3D on: {words}, for this disc only"),
            None => "3D off".into(),
        });
        if let Some(player) = &mut hands.player {
            stage::shape(*player, mode);
        }
    }

    /// A line of the panel was pressed.
    fn chosen(&mut self, at: usize, hands: &mut Hands<'_>, now: Instant) {
        let choices = self.choices(hands);
        match self.panel {
            Some(Panel::Settings) => {
                let lines = self.settings(hands);
                let Some(pick) = lines.get(at).and_then(|(_, pick)| *pick) else { return };
                if pick == prefs::Pick::Elsewhere {
                    self.elsewhere = true;
                    return self.close_panel(&choices, now);
                }
                if pick == prefs::Pick::Party {
                    self.party = true;
                    return self.close_panel(&choices, now);
                }
                hands.discs.pick(&self.key, pick);
                self.keep = true;
                self.show.obey = self.choices(hands).locks;
                if matches!(pick, prefs::Pick::ThreeD(_)) {
                    self.changed_3d(hands);
                }
                self.focus = screens::choose_name(at).map(NodeId::of);
            }
            Some(Panel::Tracks(kind)) => {
                let Some((_, stream)) = self.tracks(kind, &choices).into_iter().nth(at) else { return };
                let Some(stream) = stream else { return };
                self.remember(kind, stream, hands);
                let orders = self.show.choose(kind, stream, &self.status);
                self.run(orders, hands, now);
                self.close_panel(&choices, now);
            }
            Some(Panel::Chapters) => {
                let start = self.show.title().and_then(|title| title.chapters.get(at).copied());
                let Some(start) = start else { return };
                let orders = self.show.seek_to(start);
                self.run(orders, hands, now);
                self.close_panel(&choices, now);
            }
            Some(Panel::Titles) => {
                let title = self.show.info.as_ref().and_then(|info| info.titles.get(at));
                let Some(ttn) = title.map(|title| title.n) else { return };
                self.run(vec![Order::Send(Act::Title { ttn })], hands, now);
                self.close_panel(&choices, now);
            }
            None => {}
        }
    }

    /// The lines of the chapter list, each with where it starts.
    fn chapters(&self) -> Vec<Row> {
        let Some(title) = self.show.title() else { return Vec::new() };
        let here = plan::chapter_at(&title.chapters, self.status.position);
        let line = |(at, start): (usize, &f64)| {
            let label = chapter_words(at, self.show.chapter_name(at));
            let chosen = here == Some(at);
            Row {
                label,
                chosen,
                works: true,
                look: Look::Radio,
                detail: Some(screens::clock(*start)),
                ..Row::default()
            }
        };
        title.chapters.iter().enumerate().take(MOST_ROWS).map(line).collect()
    }

    /// The lines of the title list.
    fn titles(&self) -> Vec<Row> {
        let playing = self.show.title().map(|title| title.ttn);
        let Some(info) = &self.show.info else { return Vec::new() };
        info.titles.iter().take(MOST_ROWS).map(|one| title_row(one.n, one.main, playing == Some(one.n))).collect()
    }

    fn remember(&mut self, kind: Tracks, stream: i64, hands: &mut Hands<'_>) {
        let Some(title) = self.show.title() else { return };
        let language = |tracks: &[wire::Track]| {
            tracks.iter().find(|track| track.n == stream).map(|t| t.language.clone()).filter(|l| !l.is_empty())
        };
        let (audio, subtitle) = (language(&title.audio), language(&title.subtitles));
        hands.discs.keep(&self.key, |own| match kind {
            Tracks::Audio => own.picked.audio_language = audio,
            Tracks::Angles => own.picked.angle = Some(stream),
            Tracks::Subtitles => {
                own.picked.subtitles_off = stream < 0;
                if stream >= 0 {
                    own.picked.subtitle_language = subtitle;
                }
            }
        });
        self.keep = true;
    }

    fn settings(&self, hands: &mut Hands<'_>) -> Vec<(Row, Option<prefs::Pick>)> {
        let shows = hands.player.as_ref().is_some_and(|player| stage::shows_3d(*player));
        let mut lines = prefs::lines(hands.discs, &self.key, shows);
        let row = Row { label: ELSEWHERE.into(), works: true, look: Look::Link, ..Row::default() };
        lines.push((row, Some(prefs::Pick::Elsewhere)));
        let row = Row { label: PARTY.into(), works: true, look: Look::Link, ..Row::default() };
        lines.push((row, Some(prefs::Pick::Party)));
        let notes = self.show.info.as_ref().map(|info| info.notes.clone()).unwrap_or_default();
        for note in notes.into_iter().take(3) {
            lines.push((Row { label: note, look: Look::Text, ..Row::default() }, None));
        }
        lines
    }

    /// The lines of a picker, each with the track it chooses. Below zero is none.
    fn tracks(&self, kind: Tracks, choices: &Choices) -> Vec<(Row, Option<i64>)> {
        let Some(title) = self.show.title() else { return Vec::new() };
        let text = |label: &str| (Row { label: label.into(), look: Look::Text, ..Row::default() }, None);
        let line = |label: String, detail: Option<String>, chosen, stream| {
            (Row { label, chosen, works: true, look: Look::Radio, detail, ..Row::default() }, Some(stream))
        };
        let own = |words: String| Some(words).filter(|words| !words.is_empty());
        match kind {
            Tracks::Audio => {
                let mut lines = vec![text("Changes what you hear. Playback continues from the same moment.")];
                lines.extend(title.audio.iter().map(|track| {
                    let detail = own(plan::sound_words(track));
                    line(plan::track_words(track), detail, track.n == title.audio_stream, track.n)
                }));
                lines
            }
            Tracks::Subtitles => {
                let forced = match choices.forced {
                    true => "Forced captions still show (turn them off in the viewing settings).",
                    false => "Forced captions are off too.",
                };
                let mut lines = vec![line("Off".into(), None, title.subtitle_stream < 0, -1), text(forced)];
                lines.extend(
                    title
                        .subtitles
                        .iter()
                        .map(|track| line(plan::track_words(track), None, track.n == title.subtitle_stream, track.n)),
                );
                lines
            }
            Tracks::Angles => (1..=title.angles)
                .map(|angle| {
                    let words = if self.kind() == "DVD" { "Camera angle" } else { "Version" };
                    line(format!("{words} {angle}"), None, angle == title.angle, angle)
                })
                .collect(),
        }
    }

    /// Back: what is over the picture goes first. `false` when there's nothing left but the disc.
    pub fn back(&mut self, hands: &mut Hands<'_>, now: Instant) -> bool {
        let choices = self.choices(hands);
        if self.inserting.is_some() {
            self.sounds.hush();
            self.inserted(hands, now);
        } else if self.panel.is_some() {
            self.close_panel(&choices, now);
        } else if self.card {
            self.card = false;
            self.focus = Some(NodeId::of(draw::REMOTE));
        } else if self.show.popup_open {
            self.show.popup_open = false;
            self.due = Some(now);
        } else if self.java_menu() {
            return self.java_back(hands, now);
        } else if self.returning {
            // The disc is asked already.
        } else if self.goes_up() {
            self.backs += 1;
            self.returning = true;
            // As the remote's Return key does. A disc with nothing above this menu answers with the same one.
            let Some(sid) = self.session.id() else { return false };
            let (link, before) = (self.link.clone(), self.show.on.serial);
            let act = Act::Key { key: "return".into(), position_sec: 0.0 };
            self.acts.start(move || Done::Returned(before, link.act(&sid, &act).map(Box::new)));
        } else {
            self.backs = 0;
            return false;
        }
        true
    }

    /// Whether Back asks the disc for the menu above this one.
    fn goes_up(&self) -> bool {
        matches!(self.stage, Stage::On)
            && self.show.on.kind == Kind::Menu
            && !self.show.is_bdj()
            && self.backs < MOST_RETURNS
            && self.session.id().is_some()
    }

    /// Whether it may go on in a corner: not when it never started, or is over.
    pub fn plays_on(&self) -> bool {
        matches!(self.stage, Stage::On) && self.show.on.kind != Kind::Stop
    }

    pub fn event(&mut self, event: &Event, hands: &mut Hands<'_>, now: Instant) -> bool {
        self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
        let choices = self.choices(hands);
        match event {
            Event::PlayPause => self.toggle(hands, now),
            Event::SetValue(id, to) if *id == NodeId::of("seek") => {
                let orders = self.show.seek_to(*to);
                self.run(orders, hands, now);
                self.show_controls(&choices, now);
            }
            Event::Up | Event::Down | Event::Left | Event::Right => {
                let (direction, key) = match event {
                    Event::Up => (Direction::Up, Key::Up),
                    Event::Down => (Direction::Down, Key::Down),
                    Event::Left => (Direction::Left, Key::Left),
                    _ => (Direction::Right, Key::Right),
                };
                self.arrow(direction, key, &choices, hands, now);
            }
            Event::Key { key, ctrl: false, .. } => match remote::command(key) {
                Some(Command::Key(key)) => self.key(key, hands, now),
                Some(Command::Toggle) => self.toggle(hands, now),
                Some(Command::Remote) => self.turn_remote(hands, now),
                Some(Command::Fullscreen) => self.fullscreen = true,
                None => return false,
            },
            _ => return false,
        }
        true
    }

    // ---- For a remote on another device ---------------------------------------------------------------------------

    /// The disc's number in the library.
    pub fn item(&self) -> &str {
        &self.route.item
    }

    /// What it does, as another device is told it: in a menu it has no place and no tracks.
    pub fn said(&self, status: &Status) -> Said {
        let held = if self.show.has_clip() { status.state == State::Paused } else { self.show.music_held };
        let doing = match self.stage {
            Stage::Opening => Doing::Buffering,
            Stage::Failed(_) => Doing::Idle,
            Stage::On if self.show.on.kind == Kind::Stop => Doing::Idle,
            Stage::On if held || self.show.stopped => Doing::Paused,
            Stage::On if self.show.has_clip() && status.state == State::Loading => Doing::Buffering,
            Stage::On => Doing::Playing,
        };
        let Some(title) = self.show.title() else { return Said { status: doing, ..Said::default() } };
        let named = |tracks: &[wire::Track], words: fn(&wire::Track) -> String| {
            let name = |track: &wire::Track| Named {
                id: track.n.to_string(),
                label: Some(words(track)),
                lang: Some(track.language.clone()).filter(|language| !language.is_empty()),
            };
            tracks.iter().take(MOST_SAID).map(name).collect::<Vec<_>>()
        };
        let length = status.duration.filter(|all| *all > 0.0).or(Some(title.duration_sec).filter(|all| *all > 0.0));
        let off = title.subtitle_stream < 0;
        Said {
            status: doing,
            position_sec: length.map(|_| status.position.max(0.0)),
            duration_sec: length,
            audio: Some(title.audio_stream.to_string()).filter(|_| !title.audio.is_empty()),
            subtitle: Some(if off { "off".to_owned() } else { title.subtitle_stream.to_string() }),
            audio_tracks: named(&title.audio, |track| {
                let sound = plan::sound_words(track);
                let words = plan::track_words(track);
                if sound.is_empty() { words } else { format!("{words} · {sound}") }
            }),
            subtitle_tracks: named(&title.subtitles, plan::track_words),
            ..Said::default()
        }
    }

    /// Does what a remote asked, or says in words why the disc won't.
    pub fn steer(&mut self, command: &Asked, hands: &mut Hands<'_>, now: Instant) -> Result<(), String> {
        self.status = hands.player.as_ref().map(|player| player.status()).unwrap_or_default();
        let has = |kind: Tracks, id: Option<&String>| {
            let title = self.show.title().ok_or(NO_TRACK)?;
            let tracks = if kind == Tracks::Audio { &title.audio } else { &title.subtitles };
            let id = id.and_then(|id| id.parse::<i64>().ok()).ok_or(NO_TRACK)?;
            tracks.iter().any(|track| track.n == id).then_some(id).ok_or(NO_TRACK)
        };
        let orders = match command.kind.as_str() {
            "resume" => self.show.play(),
            "pause" => self.show.pause(),
            "next" | "previous" => self.show.chapter(command.kind == "next", &self.status),
            "seek" => {
                let title = self.show.title().ok_or(CANT)?;
                let length = self.status.duration.or(Some(title.duration_sec).filter(|all| *all > 0.0));
                let to = rules::seek_to(command, self.status.position, length).ok_or(CANT)?;
                self.show.seek_to(to)
            }
            "audio" => {
                let stream = has(Tracks::Audio, command.audio.as_ref())?;
                self.show.choose(Tracks::Audio, stream, &self.status)
            }
            "subtitle" => {
                let off = command.subtitle.as_deref() == Some("off");
                let stream = if off { -1 } else { has(Tracks::Subtitles, command.subtitle.as_ref())? };
                self.show.choose(Tracks::Subtitles, stream, &self.status)
            }
            _ => return Err(CANT.into()),
        };
        // What the disc forbids is said to whoever asked, and not over the picture here.
        if let [Order::Say(words)] = orders.as_slice() {
            return Err(words.clone());
        }
        self.run(orders, hands, now);
        Ok(())
    }

    /// Out of the menus, to the disc's film.
    pub fn to_film(&mut self, hands: &mut Hands<'_>, now: Instant) {
        let order = self.show.play_film();
        self.run(vec![order], hands, now);
    }

    fn toggle(&mut self, hands: &mut Hands<'_>, now: Instant) {
        let orders = self.show.toggle(&self.status);
        self.run(orders, hands, now);
        let choices = self.choices(hands);
        self.show_controls(&choices, now);
    }

    /// An arrow that moves no focus: a key for a disc's programs, a step in a film, or the way from the picture to the
    /// controls.
    fn arrow(&mut self, direction: Direction, key: Key, choices: &Choices, hands: &mut Hands<'_>, now: Instant) {
        if self.panel.is_some() || !matches!(self.stage, Stage::On) {
            return;
        }
        let on_picture = self.focused.is_none_or(|id| id == NodeId::of(draw::PICTURE));
        if self.show.is_bdj() && on_picture || self.java_menu() && !self.remote_has_focus() {
            return self.key(key, hands, now);
        }
        if self.java_menu() {
            return;
        }
        let film = self.show.title().is_some() && !self.show.popup_open;
        if film && matches!(direction, Direction::Left | Direction::Right) {
            let by = if direction == Direction::Left { -plan::STEP } else { plan::STEP };
            let orders = self.show.step(by, &self.status);
            self.run(orders, hands, now);
        } else {
            let up = matches!(direction, Direction::Up | Direction::Left);
            self.focus = Some(NodeId::of(if up { draw::BACK } else { self.first_of_the_foot() }));
        }
        self.show_controls(choices, now);
    }

    fn first_of_the_foot(&self) -> &'static str {
        if self.show.title().is_some() { draw::PLAY } else { draw::FILM }
    }

    // ---- Focus and the pointer ----------------------------------------------------------------------------------

    fn button_key(&self, at: usize) -> String {
        format!("{BUTTON}{}/{at}", self.show.on.serial)
    }

    fn button_of(&self, id: NodeId) -> Option<i64> {
        self.show
            .buttons()
            .iter()
            .take(MOST_BUTTONS)
            .enumerate()
            .find(|(at, _)| NodeId::of(&self.button_key(*at)) == id)
            .map(|(_, button)| button.n)
    }

    fn node_of(&self, button: i64) -> Option<NodeId> {
        let at = self.show.buttons().iter().position(|each| each.n == button)?;
        Some(NodeId::of(&self.button_key(at)))
    }

    fn selected_node(&self) -> Option<NodeId> {
        self.node_of(self.show.selected)
    }

    /// Whether an arrow is the disc's own here and moves no focus: a disc's programs take them all, and out of a menu
    /// whose controls are away there's nothing yet to move to.
    pub fn keeps(&self, scene: &Scene, from: NodeId, direction: Direction) -> bool {
        if self.panel.is_some() || matches!(direction, Direction::Next | Direction::Previous) {
            return false;
        }
        if self.offers(from) {
            return self.offered_beside(scene, from, direction).is_none();
        }
        if from == NodeId::of(draw::PICTURE) {
            // In a film left and right step through it, as the picture says, with the controls up or not.
            let steps = matches!(direction, Direction::Left | Direction::Right)
                && self.show.title().is_some()
                && !self.show.popup_open;
            return steps || self.show.is_bdj() || scene.node(NodeId::of(draw::BACK)).is_none();
        }
        self.button_of(from).is_some()
            && self.show.towards(direction).is_none()
            && scene.node(NodeId::of(draw::BACK)).is_none()
    }

    /// Whether this is one of the buttons for the time before a Java menu is there.
    fn offers(&self, id: NodeId) -> bool {
        self.meanwhile().iter().any(|press| NodeId::of(press.key) == id)
    }

    /// The one beside it. Up and down go to the disc from there.
    fn offered_beside(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        let to = match direction {
            Direction::Left if from == NodeId::of(draw::FILM) => draw::PASS,
            Direction::Right if from == NodeId::of(draw::PASS) => draw::FILM,
            _ => return None,
        };
        scene.node(NodeId::of(to)).map(|node| node.id)
    }

    /// Where focus goes: along the disc's own links in a menu, and out of it to the controls where they lead nowhere.
    pub fn next(&self, scene: &Scene, from: NodeId, direction: Direction) -> Option<NodeId> {
        if matches!(direction, Direction::Next | Direction::Previous) || self.panel.is_some() {
            return None;
        }
        let there = |id: NodeId| scene.node(id).map(|node| node.id);
        if self.java_menu() && on_remote(from) {
            // The menu's picture is under all of it, and is no key of the remote's.
            let near = witty_scene::spatial::nearest(scene, from, direction, false, |node| on_remote(node.id));
            return near.or(Some(from));
        }
        if self.java_menu() {
            // From what stands along the top, up and down go back to the disc.
            let down = matches!(direction, Direction::Up | Direction::Down);
            return self
                .offered_beside(scene, from, direction)
                .or_else(|| there(NodeId::of(draw::PICTURE)).filter(|_| down));
        }
        let up = matches!(direction, Direction::Up | Direction::Left);
        let controls = || {
            let foot = [self.first_of_the_foot(), draw::RESUME, draw::SETTINGS];
            if up { there(NodeId::of(draw::BACK)) } else { foot.into_iter().find_map(|key| there(NodeId::of(key))) }
        };
        if self.button_of(from).is_some() {
            return match self.show.towards(direction) {
                Some(to) => self.node_of(to).and_then(there),
                None => controls().or(Some(from)),
            };
        }
        if from == NodeId::of(draw::PICTURE) {
            return if matches!(direction, Direction::Up | Direction::Down) { controls() } else { None };
        }
        // Up out of the top row goes back to the picture.
        let top = scene.node(from)?.focus.as_ref()?.group.as_deref() == Some("disc/top");
        (top && direction == Direction::Up)
            .then(|| self.selected_node().and_then(there).or_else(|| there(NodeId::of(draw::PICTURE))))
            .flatten()
    }

    /// Focus moved. In a menu that moves the disc's highlight.
    pub fn focused(&mut self, id: NodeId, hands: &mut Hands<'_>, now: Instant) -> bool {
        let mut changed = self.focused.replace(id) != Some(id) && self.java_menu();
        if let Some(button) = self.button_of(id) {
            let orders = self.show.reach(button, &self.status, now);
            let reached = !orders.is_empty();
            changed |= reached;
            self.run(orders, hands, now);
            if reached {
                self.backs = 0;
                self.waker.wake();
            }
        } else if self.controls_until.is_some() && id != NodeId::of(draw::PICTURE) {
            // Moving about the controls is using them.
            let choices = self.choices(hands);
            self.show_controls(&choices, now);
        }
        changed
    }

    /// The pointer is on something else. In a menu the highlight goes with it.
    pub fn hovered(&mut self, id: Option<NodeId>) {
        let passes = |button: i64| {
            // One that is pressed by being reached would be pressed by the pointer merely passing over it.
            button != self.show.selected && !self.show.buttons().iter().any(|each| each.n == button && each.auto)
        };
        if id.is_some_and(|id| self.button_of(id).is_some_and(passes)) {
            self.focus = id;
            self.waker.wake();
        }
    }

    /// A press at a place. `true` when a disc's programs took it, so nothing else is to be done with it.
    pub fn pointed(&mut self, id: NodeId, (x, y): (f32, f32), hands: &mut Hands<'_>, now: Instant) -> bool {
        if !self.show.is_bdj() || id != NodeId::of(draw::PICTURE) {
            return false;
        }
        self.stayed();
        let Some(bdj) = self.show.on.bdj.as_ref() else { return false };
        let choices = hands.discs.of(&self.key);
        let place = plan::frame_point(x, y, self.picture(&choices)).filter(|_| bdj.pointer && self.panel.is_none());
        match place {
            Some((x, y)) => self.run(vec![Order::Java(Act::Pointer { x, y })], hands, now),
            None if self.panel.is_some() => return false,
            None => {}
        }
        self.show_controls(&choices, now);
        true
    }

    // ---- What it looks like -------------------------------------------------------------------------------------

    fn aspect(&self) -> &str {
        match (self.show.title(), self.show.menu()) {
            (Some(title), _) => &title.aspect,
            (None, Some(menu)) => &menu.aspect,
            (None, None) => "",
        }
    }

    /// Where the disc's picture is in the full player. A film may fill the window; a menu is always seen whole.
    fn picture(&self, choices: &Choices) -> Rect {
        let size = self.viewport.map_or((0.0, 0.0), |viewport| viewport.size);
        let fills = choices.fit == Fit::Fill && self.show.title().is_some() && !self.show.is_bdj();
        plan::picture_rect(size, self.aspect(), fills)
    }

    /// Draws the picture in its place: the clip, and over it the menu's pictures or what the disc's programs drew.
    fn draw_picture(&self, scene: &mut Scene, picture: Rect, now: Instant) -> Vec<Layer> {
        let scale = self.viewport.map_or(1.0, |viewport| viewport.scale);
        if self.show.has_clip() && self.held.is_none() {
            let place = match &self.show.on.bdj {
                Some(bdj) => plan::film_rect(picture, &bdj.video),
                None => picture,
            };
            scene.push("disc/video", place, None, Paint::Video);
        }
        let (now_shown, ahead) = self.layers(picture, scale, now);
        draw::layers(scene, &now_shown);
        ahead
    }

    /// The pictures over the film now, and those that are fetched so they're here when they're needed.
    fn layers(&self, picture: Rect, scale: f32, now: Instant) -> (Vec<Layer>, Vec<Layer>) {
        let (mut shown, mut ahead) = (Vec::new(), Vec::new());
        let Some(sid) = self.session.id() else { return (shown, ahead) };
        if self.show.is_bdj() {
            shown.extend(self.java.iter().map(|url| Layer { url: url.clone(), rect: picture }));
            return (shown, ahead);
        }
        let Some(menu) = self.show.menu().filter(|_| self.show.menu_shows()) else { return (shown, ahead) };
        let side = |points: f32, most: u32| ((points * scale).round() as u32).clamp(16, most);
        let size = (side(picture.w, 7680), side(picture.h, 4320));
        let layer = |what: &str, n: i64, frame: i64| Layer {
            url: self.link.art(&sid, menu.art, what, n, frame, size),
            rect: picture,
        };
        if let Some(opening) = self.show.opening(now) {
            shown.push(layer("effect", opening as i64, 0));
            if opening + 1 < menu.in_effect.len() {
                ahead.push(layer("effect", opening as i64 + 1, 0));
            }
            if menu.has_overlay {
                ahead.push(layer("overlay", 0, 0));
            }
            return (shown, ahead);
        }
        if menu.has_overlay {
            shown.push(layer("overlay", 0, 0));
        }
        if !menu.has_highlights || !self.show.in_menu(&self.status, now) {
            return (shown, ahead);
        }
        let Some(button) = menu.buttons.iter().find(|button| button.n == self.show.selected) else {
            return (shown, ahead);
        };
        if button.lit {
            let (frame, frames) = self.show.highlight(&self.status, now);
            shown.push(layer("highlight", button.n, frame));
            let next = (1..frames).map(|on| layer("highlight", button.n, (frame + on) % frames));
            ahead.extend(next.take(AHEAD));
        }
        let around = [button.up, button.down, button.left, button.right];
        for to in around.into_iter().filter(|to| *to != button.n) {
            if ahead.len() < AHEAD
                && menu.buttons.iter().any(|each| each.n == to && each.lit)
                && !ahead.iter().any(|each| each.url == layer("highlight", to, 0).url)
            {
                ahead.push(layer("highlight", to, 0));
            }
        }
        (shown, ahead)
    }

    /// The menu's buttons, each where the disc has it, for a pointer, a finger and a screen reader.
    fn draw_buttons(&self, scene: &mut Scene, theme: &Theme, picture: Rect, now: Instant) {
        let Some(menu) = self.show.menu().filter(|_| self.show.in_menu(&self.status, now)) else { return };
        let (across, down) = (picture.w / menu.width.max(1.0) as f32, picture.h / menu.height.max(1.0) as f32);
        let many = menu.buttons.len();
        for (at, button) in menu.buttons.iter().take(MOST_BUTTONS).enumerate() {
            let rect = Rect::new(
                picture.x + button.x1 as f32 * across,
                picture.y + button.y1 as f32 * down,
                (button.x2 - button.x1).max(1.0) as f32 * across,
                (button.y2 - button.y1).max(1.0) as f32 * down,
            );
            let selected = button.n == self.show.selected;
            // The disc's own picture shows which one is lit. Where it has none, this does.
            let bare = selected && !(menu.has_highlights && button.lit);
            let paint = match bare {
                true => Paint::Box {
                    fill: Fill::Solid(WHITE.with_opacity(0.14)),
                    radius: 4.0,
                    border: Some((2.0, theme.focus)),
                },
                false => Paint::None,
            };
            let node = scene.push(&self.button_key(at), rect, None, paint);
            node.focus = Some(Focus { order: 1 + at as u32, group: None });
            node.action = Some(Action::App(button_names()[at]));
            node.access =
                Some(Access::new(Role::Button, format!("Menu option {} of {many}", at + 1)).selected(selected));
            if selected {
                scene.default_focus = Some(NodeId::of(&self.button_key(at)));
            }
        }
    }

    fn draw_subtitles(&self, scene: &mut Scene, picture: Rect, floor: f32, choices: &Choices) {
        let (Some(title), Some(sid)) = (self.show.title(), self.session.id()) else { return };
        let events = self.subs.now(title, choices.forced, self.status.position);
        if events.is_empty() {
            return;
        }
        let size = choices.subtitle_scale();
        let lift = subs::lift(&events, title, picture, floor);
        let mut lines = Vec::new();
        let mut pictures = Vec::new();
        for event in events {
            let rect = subs::place(event, title, picture, size).translated(0.0, -lift);
            if event.text.is_empty() {
                pictures.push(Layer { url: self.link.subpicture(&sid, &event.pic), rect });
                continue;
            }
            lines.push(Words {
                text: event.text.clone(),
                rect,
                size: subs::letters(event, title, picture, size),
                color: Rgba::parse(&event.color).unwrap_or(WHITE),
                outline: Rgba::parse(&event.outline),
                align: match event.halign {
                    1 => Align::Left,
                    3 => Align::Right,
                    _ => Align::Center,
                },
                down: event.valign,
                bold: event.bold,
                italic: event.italic,
            });
        }
        for (at, layer) in pictures.into_iter().enumerate() {
            let paint = Paint::Image { url: layer.url, fill: true, radius: 0.0, placeholder: Rgba::TRANSPARENT };
            scene.push(&format!("disc/subtitle/{at}"), layer.rect, None, paint);
        }
        draw::words(scene, &lines);
    }

    fn remote_keys(&self, page: &[Key], from: usize, now: Instant) -> Vec<(Key, Press)> {
        let state = self.show.now(&self.status, now);
        let names = key_names();
        page.iter()
            .enumerate()
            .map(|(at, key)| {
                let (words, spoken) = key.words();
                let main = matches!(key, Key::Enter | Key::Play);
                let press = Press::new(names[from + at], words, spoken).works(remote::works(*key, &state));
                (*key, if main { press.main() } else { press })
            })
            .collect()
    }

    fn page(&self, now: Instant) -> Vec<(Key, Press)> {
        match self.second {
            true => self.remote_keys(&remote::SECOND, remote::FIRST.len(), now),
            false => self.remote_keys(&remote::FIRST, 0, now),
        }
    }

    fn draw_card(&self, scene: &mut Scene, viewport: &Viewport, theme: &Theme, foot: f32, now: Instant) -> Vec<NodeId> {
        let note = remote::note(&self.show.now(&self.status, now));
        draw::card(scene, viewport, theme, &self.page(now), (self.second, note), foot)
    }

    fn foot(&self, now: Instant) -> Vec<Press> {
        let state = self.show.now(&self.status, now);
        let has_menus = state.has_menus;
        let mut foot = Vec::new();
        if let Some(title) = self.show.title() {
            let paused = self.status.state == State::Paused || self.show.stopped;
            let play = if paused { "Play" } else { "Pause" };
            foot.push(Press::new(draw::PREVIOUS, "Previous", "Previous chapter"));
            foot.push(Press::new(draw::PLAY, play, play).main());
            foot.push(Press::new(draw::NEXT, "Next", "Next chapter"));
            foot.push(Press::new(draw::REWIND, "−10 s", "Back 10 seconds"));
            foot.push(Press::new(draw::FORWARD, "+30 s", "Forward 30 seconds"));
            if title.chapters.len() > 1 && !self.show.locked("skip") && !self.show.locked("seek") {
                foot.push(Press::new(draw::CHAPTERS, "Chapters", "List of chapters"));
            }
            if title.audio.len() > 1 {
                foot.push(Press::new(draw::AUDIO, "Audio", "Audio and language"));
            }
            if !title.subtitles.is_empty() {
                foot.push(Press::new(draw::SUBTITLES, "Subtitles", "Subtitles"));
            }
            if title.angles > 1 {
                let words = if self.kind() == "DVD" { "Angle" } else { "Version" };
                foot.push(Press::new(draw::ANGLE, words, words));
            }
        } else {
            foot.push(Press::new(draw::RESUME, "Resume", "Resume the movie"));
            foot.push(Press::new(draw::FILM, "Play movie", "Play movie").main());
            match plan::onward(&self.show.on) {
                Some(plan::Onward::Skip) => foot.push(Press::new(draw::ONWARD, "Skip", "Skip")),
                Some(plan::Onward::Continue) => foot.push(Press::new(draw::ONWARD, "Continue", "Continue")),
                None => {}
            }
            if self.show.music.is_some() {
                let play = if self.show.music_held { "Play" } else { "Pause" };
                foot.push(Press::new(draw::PLAY, play, play));
            }
        }
        if !self.show.is_bdj() && self.show.info.as_ref().is_some_and(|info| info.titles.len() > 1) {
            foot.push(Press::new(draw::TITLES, "Titles", "Every title on the disc"));
        }
        if has_menus || self.show.is_bdj() {
            foot.push(Press::new(draw::TITLE_MENU, "Title menu", "Title menu"));
            foot.push(Press::new(draw::MENU, "Menu", if state.popup { "Pop-up menu" } else { "Disc menu" }));
        }
        foot
    }

    /// The whole screen while the disc is in the full player. Also says which pictures to fetch ahead, and how large.
    pub fn scene(
        &mut self,
        viewport: &Viewport,
        theme: &Theme,
        before: Option<&Scene>,
        hands: &mut Hands<'_>,
        now: Instant,
    ) -> (Scene, Vec<Layer>) {
        self.viewport = Some(*viewport);
        // Where the list was scrolled to is only in the scene on the screen.
        if self.panel.is_some()
            && let Some(before) = before
            && !std::mem::take(&mut self.fresh)
            && before.id == NodeId::of("Disc player")
        {
            self.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        let choices = self.choices(hands);
        self.three_d = prefs::three_d_words(hands.discs.three_d(&self.key));
        let mut scene = Scene::new("Disc player", viewport.size, theme);
        scene.background = if self.show.has_clip() { Rgba::TRANSPARENT } else { screens::black(255) };
        let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
        if let Some(since) = self.inserting {
            let at = (!self.still()).then(|| (now - since).as_secs_f32());
            draw::insert(&mut scene, viewport, theme, (&self.heading(), self.kind()), at);
            return (scene, Vec::new());
        }
        let picture = self.picture(&choices);
        let ahead = self.draw_picture(&mut scene, picture, now);
        if let Stage::Failed(words) = &self.stage {
            let presses = [
                Press::new(draw::AGAIN, "Try again", "Try again").main(),
                Press::new(draw::STOP, "Back", "Back").works(true),
            ];
            draw::notice(&mut scene, viewport, theme, words, true, &presses);
            return (scene, Vec::new());
        }
        if matches!(self.stage, Stage::On) && self.show.on.kind == Kind::Stop {
            let words = Some(self.show.on.reason.as_str()).filter(|words| !words.is_empty());
            let presses = [
                Press::new(draw::TITLE_MENU, "Title menu", "Title menu").main(),
                Press::new(draw::FILM, "Play movie", "Play movie"),
                Press::new(draw::STOP, "Back", "Back"),
            ];
            draw::notice(&mut scene, viewport, theme, words.unwrap_or("Playback stopped."), false, &presses);
            return (scene, Vec::new());
        }

        if self.small {
            self.draw_subtitles(&mut scene, picture, everything.h, &choices);
            return (scene, ahead);
        }

        // The panel is over everything, and a press beside it puts it away.
        if let Some(panel) = self.panel {
            self.draw_subtitles(&mut scene, picture, everything.h, &choices);
            let dim = Paint::Box { fill: Fill::Solid(screens::black(150)), radius: 0.0, border: None };
            let node = scene.push(draw::PICTURE, everything, None, dim);
            node.action = Some(Action::App(draw::PANEL_CLOSE));
            node.access = Some(Access::new(Role::Button, "Close"));
            let (heading, rows) = self.panel_rows(panel, &choices, hands);
            screens::list_panel(&mut scene, viewport, theme, heading, &rows, self.scrolled, draw::PANEL_CLOSE);
            return (scene, ahead);
        }

        let shown = self.controls(&choices);
        let picture_node = scene.push(draw::PICTURE, everything, None, Paint::None);
        picture_node.action = Some(Action::App(draw::PICTURE));
        picture_node.access = Some(Access::new(Role::Button, "Show or hide the controls"));
        let menu = self.show.in_menu(&self.status, now);
        if !menu {
            let words = match (self.show.is_bdj(), self.show.title()) {
                (true, _) => "Disc's own programs. The arrows and Enter go to the disc.",
                (false, Some(_)) => "The movie. Enter plays or pauses, left and right step through it.",
                (false, None) => "The disc's picture. Enter shows the controls.",
            };
            picture_node.focus = Some(Focus { order: 0, group: None });
            picture_node.access = Some(Access::new(Role::Button, words));
            scene.default_focus = Some(NodeId::of(draw::PICTURE));
        }
        self.draw_buttons(&mut scene, theme, picture, now);
        let lit = self.show.menu().is_some_and(|menu| menu.has_highlights);
        let java = self.java_menu();
        let on_picture = self.focused.is_none_or(|id| id == NodeId::of(draw::PICTURE));
        // Over a disc's own menu, only what is the player's shows that it has focus.
        let hidden = if java { on_picture } else { !shown && (!menu || lit) };
        if hidden {
            scene.ring = None;
        }
        let mut floor = everything.h;
        let remote = self.remote_up(&choices);
        if java {
            self.draw_subtitles(&mut scene, picture, everything.h, &choices);
            self.draw_over_java(&mut scene, viewport, theme, picture, (shown, remote), hands.muted, now);
            return (scene, ahead);
        }
        let as_card = self.only_card() || choices.remote_style == RemoteStyle::Sheet;
        // The subtitles go under the controls, which are only known to cover them once they're drawn.
        let under = scene.nodes.len();
        let card = remote && as_card;
        let mut foot = 0.0;
        if shown {
            floor = self.draw_controls(&mut scene, viewport, theme, &choices, remote && !as_card, true, now);
            foot = everything.h - viewport.insets.bottom - floor;
            if card && !draw::card_fits(viewport, foot) {
                // The remote has the foot of a small window to itself: it has all the keys that would stand there.
                scene.nodes.truncate(under);
                (floor, foot) = (self.draw_controls(&mut scene, viewport, theme, &choices, false, false, now), 0.0);
            }
        }
        let over = scene.nodes.split_off(under);
        self.draw_subtitles(&mut scene, picture, floor, &choices);
        scene.nodes.extend(over);
        if card {
            self.draw_card(&mut scene, viewport, theme, foot, now);
        }
        if let Some((words, _)) = &self.note {
            draw::passing(&mut scene, viewport, theme, words);
        } else if self.show.stopped {
            draw::passing(&mut scene, viewport, theme, "Stopped · press Play to continue");
        } else if self.waits(now) {
            draw::passing(&mut scene, viewport, theme, "Loading…");
        }
        (scene, ahead)
    }

    /// A Java menu has the picture to itself: over it stand only the way out, the sound, the full screen, and what helps
    /// where the disc's own keys aren't at hand.
    #[expect(clippy::too_many_arguments, reason = "a place, a look and what is wanted of it, used once")]
    fn draw_over_java(
        &self,
        scene: &mut Scene,
        viewport: &Viewport,
        theme: &Theme,
        picture: Rect,
        (up, remote): (bool, bool),
        muted: bool,
        now: Instant,
    ) {
        let hush = if muted { ("Sound on", "Turn the sound on") } else { ("Mute", "Turn the sound off") };
        let top = match viewport.tv {
            // Its own remote has the sound, and it is full already.
            true => Vec::new(),
            false => {
                vec![Press::new(draw::HUSH, hush.0, hush.1), Press::new(draw::FULLSCREEN, "Full screen", "Full screen")]
            }
        };
        let pointer = self.show.on.bdj.as_ref().is_some_and(|bdj| bdj.pointer);
        let pad = (!pointer && !remote && !viewport.tv).then(|| {
            PAD.map(|key| {
                let at = remote::FIRST.iter().position(|each| *each == key).unwrap_or_default();
                let (words, spoken) = key.words();
                Press::new(key_names()[at], words, spoken)
            })
        });
        let shown = draw::OverMenu {
            heading: &self.heading(),
            line: &self.line(),
            top,
            up,
            starting: self.starting().then_some(STARTING),
            meanwhile: self.meanwhile(),
            pad,
        };
        draw::over_menu(scene, viewport, theme, picture, &shown);
        if remote {
            self.draw_card(scene, viewport, theme, 0.0, now);
        }
        if let Some((words, _)) = &self.note {
            draw::passing(scene, viewport, theme, words);
        } else if self.waits(now) && !self.starting() {
            draw::passing(scene, viewport, theme, "Loading…");
        }
    }

    fn panel_rows(&self, panel: Panel, choices: &Choices, hands: &mut Hands<'_>) -> (&'static str, Vec<Row>) {
        match panel {
            Panel::Settings => ("Viewing settings", self.settings(hands).into_iter().map(|(row, _)| row).collect()),
            Panel::Tracks(kind) => {
                let heading = match kind {
                    Tracks::Audio => "Audio & language",
                    Tracks::Subtitles => "Subtitles",
                    Tracks::Angles => "Video version",
                };
                (heading, self.tracks(kind, choices).into_iter().map(|(row, _)| row).collect())
            }
            Panel::Chapters => ("Chapters", self.chapters()),
            Panel::Titles => ("Titles", self.titles()),
        }
    }

    /// `foot`: whether the timeline and the buttons under the picture are among them.
    #[expect(clippy::too_many_arguments, reason = "a place, a look and what is wanted of it, used twice")]
    fn draw_controls(
        &self,
        scene: &mut Scene,
        viewport: &Viewport,
        theme: &Theme,
        choices: &Choices,
        bar: bool,
        foot: bool,
        now: Instant,
    ) -> f32 {
        let opening = matches!(self.stage, Stage::Opening);
        let menu = self.show.in_menu(&self.status, now);
        let title = self.show.title();
        let timeline =
            title.filter(|title| foot && choices.seek_bar && title.duration_sec > 0.0 && !self.show.locked("seek"));
        let chapter = title.and_then(|title| plan::chapter_at(&title.chapters, self.status.position));
        let name = chapter.map(|at| match self.show.chapter_name(at) {
            Some(name) => name.to_owned(),
            None => format!("Chapter {}", at + 1),
        });
        let mut top = Vec::new();
        if !opening {
            top.push(Press::new(draw::SETTINGS, "Settings", "Viewing settings"));
            let turned = if self.remote_up(choices) { "Put the remote away" } else { "Show the remote" };
            top.push(Press::new(draw::REMOTE, "Remote", turned));
        }
        if !viewport.tv {
            top.push(Press::new(draw::FULLSCREEN, "Full screen", "Full screen"));
        }
        let heading = self.heading();
        let shown = Controls {
            heading: &heading,
            line: &if opening { "Loading…".to_owned() } else { self.line() },
            three_d: None,
            top,
            timeline: timeline.map(|title| Timeline {
                position: self.status.position,
                duration: title.duration_sec,
                ticks: match choices.chapter_marks {
                    true => title.chapters.iter().skip(1).map(|at| (at / title.duration_sec) as f32).collect(),
                    false => Vec::new(),
                },
                scene: name.as_deref(),
            }),
            foot: if opening || !foot { Vec::new() } else { self.foot(now) },
            hint: match () {
                () if !foot => "",
                () if menu => "Arrows / mouse to choose · Enter to select",
                () if title.is_none() && self.show.menu().is_some_and(|menu| menu.buttons_from_sec > 0.0) => {
                    "Waiting for the menu…"
                }
                () => "",
            },
            bar: bar.then(|| {
                let mut keys: Vec<Press> = self.page(now).into_iter().map(|(_, press)| press).collect();
                let turn = if self.second { "Keys" } else { "123" };
                keys.push(Press::new(draw::PAGE, turn, "The remote's other keys"));
                (choices.remote_style == RemoteStyle::BarBelow, keys)
            }),
        };
        draw::controls(scene, viewport, theme, &Controls { three_d: self.three_d, ..shown })
    }

    /// The small player over a page. Says which buttons it made, in the order they are reached, and what to fetch ahead.
    pub fn mini(
        &mut self,
        scene: &mut Scene,
        viewport: &Viewport,
        theme: &Theme,
        lift: f32,
        hands: &mut Hands<'_>,
        now: Instant,
    ) -> Vec<NodeId> {
        self.viewport = Some(*viewport);
        let paused = match self.show.has_clip() {
            true => self.status.state == State::Paused || self.show.stopped,
            false => self.show.music_held,
        };
        let play = if paused { "Play" } else { "Pause" };
        let menus = self.show.now(&self.status, now).has_menus || self.show.is_bdj();
        let presses = [
            Press::new(draw::PREVIOUS, "Previous", "Previous chapter"),
            Press::new(draw::PLAY, play, play).main(),
            Press::new(draw::NEXT, "Next", "Next chapter"),
            Press::new(draw::OPEN, "Open", "Open the player"),
            Press::new(draw::MENU, "Menu", "Disc menu").works(menus),
            Press::new(draw::TITLE_MENU, "Title", "Title menu").works(menus),
            Press::new(draw::REMOTE, "Remote", if self.card { "Put the remote away" } else { "Show the remote" }),
            Press::new(draw::STOP, "Stop", "Stop"),
        ];
        let line = self.line();
        let (space, mut ids) = draw::mini(scene, viewport, theme, (&self.heading(), &line), &presses, lift);
        let picture = plan::picture_rect((space.w, space.h), self.aspect(), false).translated(space.x, space.y);
        self.draw_picture(scene, picture, now);
        let choices = self.choices(hands);
        self.draw_subtitles(scene, picture, picture.bottom(), &choices);
        // The picture is over its ground, which has the press that opens the player.
        if self.card {
            let foot = viewport.size.1 - viewport.insets.bottom - space.y + 16.0;
            let foot = if foot > viewport.size.1 * 0.45 { 0.0 } else { foot };
            ids.extend(self.draw_card(scene, viewport, theme, foot, now));
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::channel;

    use serde_json::json;

    use super::*;

    /// A server that answers each request, in turn, with one of these, and says what it was asked.
    fn answers(all: Vec<(u16, serde_json::Value)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", door.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for (status, body) in all {
                let (mut stream, _) = door.accept().unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                asked.push(lines.next().unwrap().unwrap());
                while !lines.next().unwrap().unwrap().is_empty() {}
                let body = body.to_string();
                let head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\n");
                write!(stream, "{head}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            }
            asked
        });
        (address, served)
    }

    #[test]
    fn a_clip_the_discs_programs_start_is_asked_for_until_the_session_has_said_where_its_stream_is() {
        let clip = |token: &str| json!({"kind": "menu", "serial": 2, "media": {"type": "clip", "token": token}});
        let (address, served) = answers(vec![
            (200, json!({"change": 1, "presentation": clip("a")})),
            (200, json!({"change": 2, "presentation": clip("b"), "sounds": [4]})),
            (503, json!({"title": "Busy", "status": 503, "code": "busy"})),
            (200, json!({"sessionId": "s", "presentation": clip("b"), "stream": {"url": "/b", "token": "b"}})),
            (200, json!({"change": 3, "gone": true})),
        ]);
        let link = Link::new(Api::new(address), "wittybluray");
        let (send, got) = channel();
        let clip = Mutex::new(Some("a".to_owned()));
        follow(&link, "s", &AtomicBool::new(false), &clip, &send, &|| {});
        let polled: Vec<Polled> = got
            .try_iter()
            .map(|done| match done {
                Done::Polled(polled) => *polled,
                _ => panic!("something else came"),
            })
            .collect();
        let streams: Vec<_> = polled
            .iter()
            .map(|one| one.clip.as_ref().and_then(|clip| Some(clip.stream.as_ref()?.url.as_str())))
            .collect();
        assert_eq!(streams, [None, Some("/b"), None], "the one that plays already isn't asked for");
        assert_eq!(polled[1].poll.sounds, [4]);
        let asked = served.join().unwrap();
        assert!(asked[2].contains("/sessions/s ") && asked[3].contains("/sessions/s "), "{asked:?}");
    }
}
