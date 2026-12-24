//! Away from home, in the app: the connection to a server that doesn't answer where it lives, going back home when it
//! does, joining a server by an invite or a code, and the screen. The rest of the app asks a server at its own address
//! all the time: `witty_player::way` sends that to the node while there is one.

use witty_away::{Heard as Told, Key, Limits, Node, Path, Route};
use witty_player::way::{self, Carries, Fault};
use witty_scene::{Access, Focus, Role, TextStyle};

use super::connecting::Next;
use super::remote::uncovered;
use super::*;
use crate::api::away::Proof;
use crate::away::pages::{self, Cx, For, Person, View};
use crate::away::wire::{Device, Info, Invite};
use crate::away::learn::{self, Learned};
use crate::away::{self, Known};
use crate::connect::trust::Trusted;
use crate::device;
use crate::diagnostics::outside;
use crate::screens::reaching::{self, Way};
use crate::servers::Reach;
use crate::settings::{Act, Field as Typed, Note, Press};
use crate::settings_screens::{self, Show as Shown};
use crate::vault::Vault;
use crate::video::quality::Quality;

pub(super) use crate::away::pages::Do as Asked;

/// How long a server is looked for from away before the app goes on without it. The first time takes the longest.
const PATIENCE: Duration = Duration::from_secs(60);
/// The least time between two looks at whether the server answers at home again. Nothing looks by itself: somebody uses
/// the app, or the network changed.
const HOME: Duration = Duration::from_secs(60);
/// How long a connection is kept for what is still being said when somebody signs out.
const FAREWELL: Duration = Duration::from_secs(8);
/// How long a new way has to hold before it is said, and before a film is asked for again because of it.
const SETTLE: Duration = Duration::from_secs(4);
/// When a film that is paused is looked at again for that.
const PAUSED: Duration = Duration::from_secs(60);
/// The least time between two questions to the node why a server isn't reached.
const ASK_WHY: Duration = Duration::from_secs(3);
/// The press on the words at the top of a page that say how an away server is reached.
const STATUS: &str = "app/away/status";

/// Puts those words at the top of a page, `top` below the window's edge.
pub(super) fn status_strip(scene: &mut Scene, viewport: &Viewport, theme: &Theme, words: &str, top: f32) {
    let size = screens::bar_height(viewport) / 9.0;
    let high = size * 2.2;
    let wide = (size * 18.0).min(viewport.size.0 - viewport.insets.left - viewport.insets.right);
    let rect = Rect::new(viewport.size.0 - viewport.insets.right - wide - size * 0.5, top, wide, high);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: high / 2.0, border: Some((1.0, theme.border)) };
    let node = scene.push(STATUS, rect, None, paint);
    node.focus = Some(Focus { order: 0, group: None });
    node.action = Some(Action::App(STATUS));
    node.access = Some(Access::new(Role::Button, format!("Connection: {words}. Open Away from home")));
    let style = TextStyle::new(size * 0.85, theme.text).bold().centered();
    let inside = Rect::new(rect.x, rect.y + (high - size * 1.1) / 2.0, rect.w, size * 1.1);
    scene.push("app/away/status/words", inside, None, Paint::Text { text: words.to_owned(), style });
}

/// What a film is asked for at first, in kilobits a second, until the player has learned better.
const RELAYED_KBPS: i32 = 3_000;
const DIRECT_KBPS: i32 = 8_000;
/// Where this device keeps what it knows of the servers it reaches from away.
const KEPT: &str = "away";

pub(super) struct Over {
    view: View,
    under: Screen,
}

/// What came back from the server.
pub(super) enum Arrived {
    /// The server's word, and whether it came from the server at its own address after it proved who it is.
    Info(Result<Info, String>, bool),
    Devices(Vec<Device>),
    People(Vec<Person>),
    /// This device is on the list, with this key. The server had proved who it is.
    Listed(Key, Result<Info, String>),
    /// This device was taken off it.
    Stopped(Result<(), String>),
    Removed(Result<(), String>),
    Invited(Result<Invite, String>),
    /// A television's code was taken.
    Joined(Result<(), String>),
    /// Whether the server of this address answers where it lives.
    Home(String, bool),
    /// Why the node on this port has no way to the server of this address.
    Why(String, u16, Option<Fault>),
}

/// What waits for the connection.
pub(super) enum Why {
    /// Nothing: whoever is signed in goes on.
    Keep,
    Probe(Next),
    /// A kept sign-in, and what is said when the server isn't reached.
    Verify(Kept, String),
    /// An invite's secret, which the server is shown first.
    Invite(String),
}

/// What a film is asked for at first over such a connection, held under what a relay says it allows.
fn carries(path: Path, limits: Option<Limits>) -> Carries {
    if path != Path::Relayed {
        return Carries { kbps: DIRECT_KBPS, height: None };
    }
    let allowed = limits.and_then(|limits| limits.kbps).and_then(|kbps| i32::try_from(kbps).ok());
    // The server takes no smaller picture than this for a choice of size.
    let height = limits.and_then(|limits| limits.height).filter(|lines| *lines >= 144);
    Carries { kbps: allowed.map_or(RELAYED_KBPS, |kbps| RELAYED_KBPS.min(kbps)), height }
}

/// Whether the server of this address, asked there and not through a connection from away, proves that it is the one
/// kept as `known`.
fn proves_home(server: &str, known: &str, trusted: &Trusted) -> bool {
    way::straight(|| {
        let (api, seen) = Api::reach(server.to_owned());
        let Ok(seen) = seen else { return false };
        // It moved: what is asked of this address would lead nowhere.
        api.server() == server
            && api.challenge(&seen.id).is_ok_and(|offered| learn::is_the_one(known, &seen.id, trusted, &offered))
    })
}

/// A new key for this device.
fn new_key() -> Result<Key, String> {
    Key::new().map_err(|error| {
        log::warn!("No key for this device: {error}");
        "This device couldn't make a key for the connection. Restart it, then try again.".to_owned()
    })
}

/// The connection to one server.
struct Road {
    server: String,
    node: Node,
    why: Option<Why>,
    until: Instant,
    ready: Option<(u16, String)>,
    /// It was given up on, and the screen says why until somebody says what next.
    failed: bool,
    path: Path,
    limits: Option<Limits>,
    /// Why it isn't there or is slow, in words for the person.
    error: String,
    /// Whether it was last said to go by a relay.
    said: Option<bool>,
    /// When a way that changed has held long enough to be said.
    settles: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Away {
    road: Option<Road>,
    /// The app was put away, and the connection to this server with it.
    resting: Option<String>,
    /// This device shows a code, and waits for a server that takes it.
    joiner: Option<(Node, Key)>,
    code: Option<String>,
    problem: String,
    /// When the server was last looked for at home, and the newest page then.
    looked: Option<(Instant, u64)>,
    looking: bool,
    info: Option<Info>,
    failed: Option<String>,
    /// The camera was opened from the screen to read a television's code.
    scanning: bool,
    devices: Vec<Device>,
    people: Vec<Person>,
    turn: u32,
    /// The server that has taken this device off its list, as far as was heard.
    removed: Option<String>,
    /// The server whose private connection was set up anew, once that was said.
    renewed: Option<String>,
    /// Whether what plays was asked for with a relay in between.
    planned: bool,
}

/// The name a server's key goes by in the secret store.
fn key_name(server: &str) -> String {
    format!("away:{server}")
}

/// Whether this device holds a way to a server from away from home.
pub(super) fn has_way(here: &crate::here::Here, server: &str) -> bool {
    let known = here.get(KEPT, server).and_then(|kept| serde_json::from_value::<Known>(kept.clone()).ok());
    known.is_some_and(|known| known.on && !known.server_id.is_empty())
}

impl Client {
    fn away_known(&self, server: &str) -> Option<Known> {
        serde_json::from_value(self.here.get(KEPT, server)?.clone()).ok()
    }

    fn away_remember(&mut self, server: &str, known: &Known) {
        self.here.set(self.folder.as_deref(), KEPT, server, serde_json::json!(known));
    }

    fn away_key(&self, server: &str) -> Option<Key> {
        Key::read(&Vault::open(self.folder.as_deref()?).get(&key_name(server))?)
    }

    fn away_keep_key(&self, server: &str, key: &Key) {
        if let Some(folder) = &self.folder {
            Vault::open(folder).set(&key_name(server), &key.text);
        }
    }

    /// Whether this server is reached from away when it isn't at home. `None` when it never could be.
    pub(super) fn away_on(&self) -> Option<bool> {
        let server = self.api.as_ref()?.server().to_owned();
        self.away_known(&server).filter(|known| !known.server_id.is_empty()).map(|known| known.on)
    }

    /// Stops reaching this server from away, or takes it up again.
    pub(super) fn away_toggle(&mut self) {
        let Some(server) = self.api.as_ref().map(|api| api.server().to_owned()) else { return };
        let Some(mut known) = self.away_known(&server) else { return };
        known.on = !known.on;
        self.away_remember(&server, &known);
        if known.on {
            // It isn't looked for where nothing can be read: then it waits until the server is next silent.
            drop(self.away_rescue(&server, Why::Keep));
        } else {
            self.away_end();
        }
    }

    // ---- The connection --------------------------------------------------------------------------------------------

    /// A server doesn't answer where it lives. When this device can reach it from away, that is tried, and what waits for
    /// it goes on once it is there. Otherwise what waits is given back.
    pub(super) fn away_rescue(&mut self, server: &str, why: Why) -> Result<(), Why> {
        if let Some(road) = self.away.road.as_ref().filter(|road| road.server == server) {
            // It is connected and the server is silent all the same.
            road.node.network_changed();
            return Err(why);
        }
        let Some(known) = self.away_known(server).filter(|known| known.on && !known.server_id.is_empty()) else {
            return Err(why);
        };
        let Some(key) = self.away_key(server) else {
            log::warn!("The key for {server} can't be read: it is made again at home");
            return Err(why);
        };
        let shows = matches!(why, Why::Probe(_)) || matches!(&why, Why::Verify(..) if self.offline.is_none());
        self.away_start(server, &key, &known, why);
        if shows {
            self.away_open(For::Reaching);
        }
        Ok(())
    }

    fn away_start(&mut self, server: &str, key: &Key, known: &Known, why: Why) {
        self.away_end();
        let route = Route {
            server: known.server_id.clone(),
            addrs: known.addrs.clone(),
            relays: known.relays.clone(),
            port: known.port,
        };
        let waker = self.waker.clone();
        let node = Node::start(key, &route, move || waker.wake());
        if matches!(why, Why::Keep) {
            // What is asked meanwhile waits for it, rather than failing.
            way::opening(server);
        }
        log::info!("Looking for {server} from away");
        self.away.road = Some(Road {
            server: server.to_owned(),
            node,
            why: Some(why),
            until: Instant::now() + PATIENCE,
            ready: None,
            failed: false,
            path: Path::Connecting,
            limits: None,
            error: String::new(),
            said: None,
            settles: None,
        });
    }

    /// Lets go of the connection. What is asked of the server goes to where it lives again.
    fn away_end(&mut self) -> Option<Road> {
        let road = self.away.road.take()?;
        way::close(&road.server);
        Some(road)
    }

    pub(super) fn away_wake(&mut self, ask: &mut Ask) {
        while let Some(told) = self.away.road.as_ref().and_then(|road| road.node.heard()) {
            self.away_heard(told, ask);
            ask.refresh();
        }
        while let Some(told) = self.away.joiner.as_ref().and_then(|(node, _)| node.heard()) {
            self.away_joining(told, ask);
            ask.refresh();
        }
        let now = Instant::now();
        if self.away.road.as_ref().is_some_and(|road| road.why.is_some() && !road.failed && road.until <= now) {
            self.away_fail(ask);
        }
        self.away_faulted(ask);
        if self.away.road.as_ref().is_some_and(|road| road.settles.is_some_and(|at| at <= now)) {
            self.away_settled(ask);
        }
        // Somebody opened another page: maybe this device is home again.
        let due = |(at, page): (Instant, u64)| page != self.next_id && now.duration_since(at) >= HOME;
        if self.away.looked.is_none_or(due) {
            self.away_look_home();
        }
    }

    fn away_heard(&mut self, told: Told, ask: &mut Ask) {
        let Some(road) = &mut self.away.road else { return };
        let server = road.server.clone();
        match told {
            Told::Ready { port, secret } => {
                if !matches!(road.why, Some(Why::Invite(_) | Why::Probe(Next::Redeem(_)))) {
                    let (server, secret) = (server.clone(), secret.clone());
                    let turn = self.away.turn;
                    self.work.start(move || {
                        Done::Away(turn, Box::new(Arrived::Why(server, port, way::ask_why(port, &secret))))
                    });
                }
                road.ready = Some((port, secret));
                if let Some(Why::Invite(secret)) = &road.why {
                    road.node.enrol(secret, device::name(), device::platform(self.tv));
                }
                if let Some(mut known) = self.away_known(&server).filter(|known| known.port != port) {
                    known.port = port;
                    self.away_remember(&server, &known);
                }
                self.away_through(ask);
            }
            Told::State { path, error, reason, limits } => {
                if std::mem::replace(&mut road.limits, limits) != limits {
                    way::carries(&server, carries(path, limits));
                }
                let changed = std::mem::replace(&mut road.path, path) != path;
                // The plain reason is what is shown, when the node gives one for a way that is slow or gone.
                if !error.is_empty() {
                    log::info!("{server} from away: {error}");
                }
                road.error = match path {
                    Path::Relayed | Path::Offline => reason,
                    _ => String::new(),
                };
                if changed {
                    log::info!("{server} from away: {}", away::words(path));
                    way::carries(&server, carries(path, limits));
                    // A session that goes on is told, once it does.
                    if road.why.is_none() && path.through() {
                        road.settles = Some(Instant::now() + SETTLE);
                        self.away_look_home();
                    }
                }
                self.away_through(ask);
            }
            Told::Addrs { addrs } => {
                if let Some(mut known) = self.away_known(&server).filter(|known| known.addrs != addrs) {
                    known.addrs = addrs;
                    self.away_remember(&server, &known);
                }
            }
            Told::Enrol(answer) if answer.ok => {
                let mut known = self.away_known(&server).unwrap_or_default();
                if !answer.addrs.is_empty() {
                    known.addrs = answer.addrs;
                }
                known.on = true;
                self.away_remember(&server, &known);
                if let Some(road) = &mut self.away.road {
                    (road.why, road.until) = (Some(Why::Probe(Next::Redeem(answer.code))), Instant::now() + PATIENCE);
                }
                self.away_through(ask);
            }
            Told::Enrol(answer) => {
                road.error = refusal(&answer.reason, &answer.error);
                self.away_fail(ask);
            }
            Told::Error { message, fatal } => {
                log::warn!("Reaching {server} from away: {message}");
                if fatal {
                    road.error = "This device couldn't start the connection. Close the app, then open it again.".into();
                    self.away_fail(ask);
                }
            }
            Told::Code { .. } | Told::Joined(_) | Told::Other => {}
        }
    }

    /// Once the server is there, what waited for it goes on.
    fn away_through(&mut self, ask: &mut Ask) {
        let Some(road) = &mut self.away.road else { return };
        let (true, Some((port, secret))) = (road.path.through(), &road.ready) else { return };
        if matches!(road.why, None | Some(Why::Invite(_))) {
            return;
        }
        way::open(&road.server, *port, secret);
        way::carries(&road.server, carries(road.path, road.limits));
        let (server, path) = (road.server.clone(), road.path);
        // What plays may have been asked for at home.
        road.said = Some(path == Path::Relayed);
        road.settles = Some(Instant::now() + SETTLE);
        self.away.removed = None;
        self.away.looked = Some((Instant::now(), self.next_id));
        match road.why.take() {
            Some(Why::Probe(next)) => {
                self.away_put_away();
                self.address.clone_from(&server);
                self.reach(server, next);
            }
            Some(Why::Verify(kept, _)) => {
                if matches!(&self.screen, Screen::Away(over) if over.view.what != For::Settings) {
                    self.away_put_away();
                    self.screen = Screen::Loading;
                }
                self.verify_server(kept);
            }
            _ => {
                let words = away::words(path);
                ask.announce(words);
                self.toast = Some((words.into(), false, Instant::now() + TOAST));
                self.away_page_again();
            }
        }
    }

    /// The page that couldn't be had is asked for again.
    fn away_page_again(&mut self) {
        if matches!(self.screen, Screen::Failed) {
            self.retry();
        }
    }

    /// It can't be reached. Where the screen that shows the steps is up, it stays and says why, with a way to try
    /// again; elsewhere what waited goes on at once.
    fn away_fail(&mut self, ask: &mut Ask) {
        let shows = matches!(&self.screen, Screen::Away(over) if matches!(over.view.what, For::Reaching | For::Joining));
        match &mut self.away.road {
            Some(road) if shows && road.why.is_some() => {
                road.failed = true;
                ask.announce(failure(&road.error, &road.server));
                ask.refresh();
            }
            _ => self.away_give_up(ask),
        }
    }

    /// Looks for the server once more, with what was waiting for it still waiting.
    fn away_again(&mut self) {
        let Some(server) = self.away.road.as_ref().map(|road| road.server.clone()) else { return };
        let (Some(known), Some(key)) = (self.away_known(&server), self.away_key(&server)) else { return };
        let Some(why) = self.away.road.as_mut().and_then(|road| road.why.take()) else { return };
        self.away_start(&server, &key, &known, why);
    }

    /// How a server is connected: the one place that decides what is shown of it everywhere.
    pub(super) fn reach_now(&self, url: &str) -> Reach {
        if self.away.removed.as_deref() == Some(url) && self.away.road.as_ref().is_some_and(|road| road.server == url) {
            return Reach::Offline;
        }
        let live = self.away.road.as_ref().filter(|road| road.server == url);
        if let Some(reach) = live.and_then(|road| Reach::live(road.path)) {
            return reach;
        }
        let Some(saved) = self.book.list().iter().find(|saved| saved.url == url) else { return Reach::Unknown };
        let heard = self.browser.as_ref().map(Browser::list).unwrap_or_default();
        servers::reach_of(
            saved,
            heard.iter().map(|found| (found.id.as_str(), found.url.as_str())),
            has_way(&self.here, url),
            self.connect.is_down(url),
        )
    }

    /// How far looking for the server from away got.
    fn way(&self) -> Way {
        match &self.away.road {
            Some(road) if road.path.through() => Way::Connected { relayed: road.path == Path::Relayed },
            Some(road) if road.ready.is_some() => Way::Direct,
            _ => Way::Finding,
        }
    }

    /// The server isn't reached from away either: what waited goes on without it.
    fn away_give_up(&mut self, ask: &mut Ask) {
        let Some(mut road) = self.away_end() else { return };
        let error = std::mem::take(&mut road.error);
        self.away_put_away();
        match road.why.take() {
            Some(Why::Probe(next)) => self.reach_failed(road.server.clone(), next),
            Some(Why::Verify(_, words)) => self.go_offline(if error.is_empty() { words } else { error }),
            Some(Why::Invite(_)) => {
                let words = if error.is_empty() {
                    "The server wasn't reached. Ask for a new invite, or try again later.".to_owned()
                } else {
                    error
                };
                ask.announce(words.clone());
                self.screen = Screen::Connect { problem: Some(words), busy: false };
            }
            Some(Why::Keep) | None => self.away_page_again(),
        }
        ask.refresh();
    }

    /// How the server is reached now, in words, while that is through a private connection.
    pub(super) fn away_words(&self, server: &str) -> Option<&'static str> {
        let road = self.away.road.as_ref().filter(|road| road.server == server && road.path.through())?;
        Some(crate::away::words(road.path))
    }

    /// Whether this server proved who it is by the connection itself: nothing else can answer at the other end of it.
    pub(super) fn away_proves(&self, server: &str) -> bool {
        self.away.road.as_ref().is_some_and(|road| road.server == server && road.path.through())
    }

    /// How this server is being reached from away just now, in words. Nothing when it isn't.
    pub(super) fn away_says(&self, server: &str) -> Option<&'static str> {
        self.away.road.as_ref().filter(|road| road.server == server).map(|road| away::words(road.path))
    }

    /// The live updates broke more than once: the device may have left home, or changed its network.
    pub(super) fn away_lost(&mut self) {
        if let Some(road) = &self.away.road {
            road.node.network_changed();
            return;
        }
        let Some(server) = self.api.as_ref().map(|api| api.server().to_owned()) else { return };
        if self.away_known(&server).is_some_and(|known| known.on) {
            self.away_look(server);
        }
    }

    /// Finds out whether the server answers at home, when it is reached from away and has a home this device knows.
    pub(super) fn away_look_home(&mut self) {
        let Some(road) = self.away.road.as_ref().filter(|road| road.why.is_none()) else { return };
        let server = road.server.clone();
        if self.api.is_some() && !away::only_away(&server) {
            self.away_look(server);
        }
    }

    fn away_look(&mut self, server: String) {
        self.away.looked = Some((Instant::now(), self.next_id));
        if std::mem::replace(&mut self.away.looking, true) {
            return;
        }
        let (trusted, known) = (self.connect_trusted(), self.known_as(&server).unwrap_or_default());
        self.away_work(move |_| {
            // It must be this server, and not whatever has the same address on the network this device is on.
            let home = proves_home(&server, &known, &trusted);
            Arrived::Home(server, home)
        });
    }

    /// The app is put away or on the screen again. A connection nobody uses is not held open meanwhile: a phone would
    /// stop it anyway.
    pub(super) fn away_shown(&mut self, shown: bool) {
        if !shown {
            let plays = self.film.is_some() || self.disc.is_some();
            let idle = self.away.road.as_ref().is_some_and(|road| road.why.is_none()) && !plays;
            if idle && cfg!(any(target_os = "android", any(target_os = "ios", target_os = "visionos"), target_os = "tvos", vega)) {
                self.away.resting = self.away_end().map(|road| road.server);
            }
            return;
        }
        if let Some(server) = self.away.resting.take() {
            // Home is looked at once it is there, so nothing waits for that.
            let _ = self.away_rescue(&server, Why::Keep);
        } else if let Some(road) = &self.away.road {
            road.node.network_changed();
            self.away_look_home();
        }
    }

    /// Signed out: the connection goes too, once the server heard of it.
    pub(super) fn away_signed_out(&mut self) {
        let turn = self.away.turn + 1;
        let before = std::mem::replace(&mut self.away, Away { turn, ..Away::default() });
        if let Some(road) = before.road {
            std::thread::spawn(move || {
                std::thread::sleep(FAREWELL);
                if let Some((port, _)) = road.ready {
                    way::close_port(&road.server, port);
                }
            });
        }
    }

    /// Forgets a server that was taken off the list of servers.
    pub(super) fn away_forget(&mut self, server: &str) {
        if self.away_known(server).is_none() {
            return;
        }
        if self.away.road.as_ref().is_some_and(|road| road.server == server) {
            self.away_end();
        }
        self.away_remember(server, &Known::default());
        if let Some(folder) = &self.folder {
            Vault::open(folder).remove(&key_name(server));
        }
    }

    pub(super) fn away_alarm(&self) -> Option<Instant> {
        let road = self.away.road.as_ref()?;
        if road.why.is_some() { Some(road.until).filter(|_| !road.failed) } else { road.settles }
    }

    /// The camera read a television's code, or anything while it was open for one: back to the screen, with the code
    /// in its line. `false` when it isn't one.
    pub(super) fn away_scanned(&mut self, read: &str) -> bool {
        let code = away::code_in(read).or_else(|| {
            let bare = self.away.scanning && read.len() <= pages::CODE + 2 && !read.contains("://");
            bare.then(|| read.to_owned())
        });
        let (Some(code), true) = (code, self.api.is_some()) else { return false };
        self.stop_camera();
        self.away.scanning = false;
        self.settle();
        self.away_do(Asked::Show);
        if let Screen::Away(over) = &mut self.screen {
            over.view.typed_code(&code);
        }
        true
    }

    /// Back from the camera that was opened for a television's code: to that screen. `false` when it wasn't.
    pub(super) fn away_scan_left(&mut self) -> bool {
        if !std::mem::take(&mut self.away.scanning) {
            return false;
        }
        self.settle();
        self.away_do(Asked::Show);
        true
    }

    /// The words that stand at the top of every page while the server is reached from away. `None` at home.
    pub(super) fn away_status(&self) -> Option<&'static str> {
        let road = self.away.road.as_ref().filter(|road| road.why.is_none())?;
        Some(way::fault(&road.server).and_then(away::short_fault).unwrap_or(away::short(road.path)))
    }

    /// The way has held for a moment. A change between a relay and a straight connection is said wherever the person is,
    /// and what plays is asked for again to fit it.
    fn away_settled(&mut self, ask: &mut Ask) {
        let Some(road) = self.away.road.as_mut() else { return };
        road.settles = None;
        if road.why.is_some() || !road.path.through() {
            return;
        }
        let relayed = road.path == Path::Relayed;
        if road.said.replace(relayed) != Some(relayed) {
            self.away_say(away::changed(relayed), false, ask);
        }
        self.away_replan();
        ask.refresh();
    }

    fn away_relayed(&self) -> bool {
        self.away.road.as_ref().is_some_and(|road| road.path == Path::Relayed)
    }

    /// A title was asked for just now, for the way there is.
    pub(super) fn away_planned(&mut self) {
        self.away.planned = self.away_relayed();
    }

    /// Asks for the film again when it was asked for by another kind of way: smaller for a relay, and as large as the
    /// connection carries without one. A size the person chose stays.
    fn away_replan(&mut self) {
        let relayed = self.away_relayed();
        if self.away.planned == relayed || self.stream_now().is_some() {
            return;
        }
        let Some(film) = &self.film else { return };
        let served = film.local.is_none() && !film.audio_only && !film.playback.is_empty() && film.view.over.is_none();
        if !served || film.view.guard.chosen() != Quality::Auto {
            return;
        }
        // One that is being asked for again is looked at once it is here, and one that is paused stays so.
        let paused = film.status.state == State::Paused;
        if paused || self.replaying.is_some() || film.view.trouble.is_some() {
            if let Some(road) = &mut self.away.road {
                road.settles = Some(Instant::now() + if paused { PAUSED } else { SETTLE });
            }
            return;
        }
        self.away.planned = relayed;
        let want = crate::video::Request { quality: Quality::Auto, ..film.view.asked };
        let words = if relayed { "Smaller now, for the relay." } else { "Back to full quality." };
        self.replay_saying(want, words.into());
    }

    /// Notices that the server doesn't take this device any more, from what the connection answers.
    fn away_faulted(&mut self, ask: &mut Ask) {
        let Some(road) = self.away.road.as_ref().filter(|road| road.why.is_none()) else { return };
        match way::fault(&road.server) {
            Some(Fault::NotListed) => self.away_removed(ask),
            None if self.away.removed.as_ref() == Some(&road.server) => self.away.removed = None,
            _ => {}
        }
    }

    /// Says once that this device was taken off the server's list.
    fn away_removed(&mut self, ask: &mut Ask) {
        let Some(road) = &mut self.away.road else { return };
        road.error = Fault::NotListed.words().to_owned();
        if self.away.removed.as_ref() != Some(&road.server) {
            self.away.removed = Some(road.server.clone());
            self.away_say(Fault::NotListed.words(), true, ask);
            ask.refresh();
        }
    }

    /// What the node said of why the server isn't there yet. It is asked again until there is a way or no more waiting.
    fn away_why(&mut self, server: String, port: u16, why: Option<Fault>, ask: &mut Ask) {
        let Some(road) = &mut self.away.road else { return };
        let Some((at, secret)) = road.ready.clone() else { return };
        if road.server != server || at != port || road.why.is_none() || road.failed || road.path.through() {
            return;
        }
        match why {
            Some(Fault::NotListed) => {
                let shows = matches!(&self.screen, Screen::Away(over) if over.view.what == For::Reaching);
                road.error = Fault::NotListed.words().to_owned();
                if !shows {
                    self.away_removed(ask);
                }
                return self.away_fail(ask);
            }
            Some(Fault::Starting) => road.error = Fault::Starting.words().to_owned(),
            Some(Fault::Away) | None => {}
        }
        self.away_work(move |_| {
            std::thread::sleep(ASK_WHY);
            Arrived::Why(server, port, way::ask_why(port, &secret))
        });
    }

    // ---- Joining a server from away ---------------------------------------------------------------------------------

    /// An invite's link was scanned, typed or pasted. `false` when the words are something else.
    pub(super) fn away_invited(&mut self, words: &str) -> bool {
        if self.api.is_some() || !witty_away::looks_like(words) {
            return false;
        }
        let made = witty_away::invite(words).ok_or("That invite can't be read. Ask for a new one.".to_owned());
        match made.and_then(|invite| new_key().map(|key| (invite, key))) {
            Ok((invite, key)) => {
                // With an address at home, the server goes by that, and is asked there once this device is home.
                let home = invite.home.as_ref().and_then(|(url, _)| address::normalise(url).ok());
                // Anyone can write an address into an invite: it never takes the place of the server this device
                // already dials for that address.
                let free = |url: &String| {
                    self.away_known(url).is_none_or(|known| known.server_id.is_empty() || known.server_id == invite.server)
                };
                let server = home.filter(free).unwrap_or_else(|| away::address_of(&invite.server));
                let known = Known { server_id: invite.server, addrs: invite.addrs, ..Known::default() };
                self.away_keep_key(&server, &key);
                self.away_remember(&server, &known);
                // The link is a way in, and has done its job.
                self.address.clone_from(&server);
                self.away_start(&server, &key, &known, Why::Invite(invite.secret));
                self.screen = Screen::Connect { problem: None, busy: false };
                self.away_open(For::Joining);
            }
            Err(words) => self.screen = Screen::Connect { problem: Some(words), busy: false },
        }
        true
    }

    /// An invite's link was opened outside the app. Whoever opened it may not have meant to join, so it only stands where
    /// the address is typed until they say so.
    pub(super) fn away_offered(&mut self, link: String, ask: &mut Ask) {
        let words = if self.api.is_some() {
            "That is an invite to a server. Choose another server first, then open it again."
        } else {
            self.address = link;
            self.screen = Screen::Connect { problem: None, busy: false };
            "The invite is in the address line. Sign in to use it."
        };
        ask.announce(words);
        self.toast = Some((words.into(), false, Instant::now() + TOAST));
        ask.refresh();
    }

    fn away_show_code(&mut self) {
        (self.away.code, self.away.problem) = (None, String::new());
        match new_key() {
            Ok(key) => {
                let waker = self.waker.clone();
                let node =
                    Node::show_code(&key, device::name(), device::platform(self.tv), move || waker.wake());
                self.away.joiner = Some((node, key));
            }
            Err(words) => self.away.problem = words,
        }
        self.away_open(For::Code);
    }

    fn away_joining(&mut self, told: Told, ask: &mut Ask) {
        match told {
            Told::Code { code, .. } => {
                ask.announce(format!("The code is {}", code.chars().map(|c| format!("{c} ")).collect::<String>()));
                self.away.code = Some(code);
            }
            Told::Joined(answer) if answer.ok && witty_away::server_id(&answer.server_id).is_some() => {
                let Some((_, key)) = self.away.joiner.take() else { return };
                let server = away::address_of(&answer.server_id);
                let known = Known { server_id: answer.server_id, addrs: answer.addrs, on: true, ..Known::default() };
                self.away_keep_key(&server, &key);
                self.away_remember(&server, &known);
                self.away_put_away();
                self.away_start(&server, &key, &known, Why::Probe(Next::Redeem(answer.code)));
                self.away_open(For::Joining);
            }
            Told::Joined(answer) => self.away_code_over(refusal(&answer.reason, &answer.error)),
            Told::Error { message, .. } if message == "expired" => {
                self.away_code_over("The code ran out. Make a new one.".into());
            }
            Told::Error { message, .. } => {
                log::warn!("Showing a code: {message}");
                self.away_code_over("No code could be made. Check this device's network, then try again.".into());
            }
            _ => {}
        }
    }

    fn away_code_over(&mut self, words: String) {
        (self.away.joiner, self.away.code, self.away.problem) = (None, None, words);
    }

    // ---- What the server says ---------------------------------------------------------------------------------------

    fn away_work(&self, ask: impl FnOnce(Option<&Api>) -> Arrived + Send + 'static) {
        let (api, turn) = (self.api.clone(), self.away.turn);
        self.work.start(move || Done::Away(turn, Box::new(ask(api.as_ref()))));
    }

    fn away_ask(&self, ask: impl FnOnce(&Api) -> Arrived + Send + 'static) {
        if self.api.is_some() {
            self.away_work(move |api| match api {
                Some(api) => ask(api),
                None => Arrived::Info(Err("Sign in again.".into()), false),
            });
        }
    }

    /// Asks where the server can be found, to keep that while this device is at home.
    pub(super) fn away_learn(&mut self) {
        let Some(server) = self.api.as_ref().map(|api| api.server().to_owned()) else { return };
        // The connection to a server that was used before isn't kept for this one.
        if self.away.road.as_ref().is_some_and(|road| road.server != server) {
            self.away_end();
        }
        let me = self.away_key(&server).map(|key| key.id).unwrap_or_default();
        let dialled = self.away_known(&server).filter(|known| known.on).map(|known| known.server_id);
        let (trusted, known) = (self.connect_trusted(), self.known_as(&server).unwrap_or_default());
        self.away_ask(move |api| {
            let said = api.away_info(&me).map_err(|failed| failed.words);
            // Another id than the one this device dials is only believed from the server itself, at home. So it is asked
            // once more there, after it has proved who it is, and only that answer counts.
            let other = |info: &Info| dialled.is_some() && info.server_id.is_some() && info.server_id != dialled;
            if said.as_ref().is_ok_and(other)
                && !away::only_away(api.server())
                && proves_home(api.server(), &known, &trusted)
                && let Ok(info) = way::straight(|| api.away_info(&me))
            {
                return Arrived::Info(Ok(info), true);
            }
            Arrived::Info(said, false)
        });
    }

    fn away_lists(&self) {
        self.away_ask(|api| Arrived::Devices(api.away_devices().unwrap_or_default()));
        self.away_ask(|api| {
            // Only an adult may invite, and the server lists people only to who looks after them.
            let people = api.looks_after().unwrap_or_default().into_iter().map(|account| {
                let name = account.display_name.filter(|name| !name.is_empty()).unwrap_or(account.name);
                Person { id: account.id, name }
            });
            Arrived::People(people.collect())
        });
    }

    pub(super) fn away_arrived(&mut self, turn: u32, arrived: Arrived, ask: &mut Ask) {
        if turn != self.away.turn {
            return;
        }
        if let (Screen::Away(over), false) = (
            &mut self.screen,
            matches!(
                arrived,
                Arrived::Info(..) | Arrived::Devices(_) | Arrived::People(_) | Arrived::Home(..) | Arrived::Why(..)
            ),
        ) {
            over.view.busy = false;
        }
        match arrived {
            Arrived::Info(Ok(info), proved) => self.away_informed(info, proved, ask),
            Arrived::Info(Err(problem), _) => {
                log::info!("No word on private connections: {problem}");
                self.away.failed = Some(problem);
            }
            Arrived::Devices(devices) => self.away.devices = devices,
            Arrived::People(people) => self.away.people = people,
            Arrived::Listed(key, Ok(info)) => {
                let Some(server) = self.api.as_ref().map(|api| api.server().to_owned()) else { return };
                self.away_keep_key(&server, &key);
                let port = self.away_known(&server).map_or(0, |known| known.port);
                self.away_remember(&server, &Known { on: true, port, ..Known::default() });
                self.away_informed(info, true, ask);
                self.away_lists();
                self.away_say("This device can now reach its server from away.", false, ask);
            }
            Arrived::Stopped(Ok(())) => {
                let Some(server) = self.api.as_ref().map(|api| api.server().to_owned()) else { return };
                self.away_forget(&server);
                if let Screen::Away(over) = &mut self.screen {
                    over.view.stopping = false;
                }
                self.away_lists();
                self.away_say("This device no longer connects from away.", false, ask);
            }
            Arrived::Removed(Ok(())) => {
                if let Screen::Away(over) = &mut self.screen {
                    over.view.removing = None;
                }
                self.away_lists();
                self.away_say("Removed", false, ask);
            }
            Arrived::Invited(Ok(invite)) => {
                if let Screen::Away(over) = &mut self.screen {
                    (over.view.password, over.view.second) = (String::new(), String::new());
                    over.view.invite = Some(invite);
                }
                ask.announce("The invite is ready");
            }
            Arrived::Joined(Ok(())) => {
                if let Screen::Away(over) = &mut self.screen {
                    let view = &mut over.view;
                    (view.password, view.second, view.code) = (String::new(), String::new(), String::new());
                }
                self.away_say("The server is waiting for the TV. It signs in by itself.", false, ask);
            }
            Arrived::Listed(_, Err(problem))
            | Arrived::Stopped(Err(problem))
            | Arrived::Removed(Err(problem))
            | Arrived::Invited(Err(problem))
            | Arrived::Joined(Err(problem)) => self.away_say(&problem, true, ask),
            Arrived::Home(server, home) => {
                self.away.looking = false;
                let away = self.away.road.as_ref().is_some_and(|road| road.server == server);
                let ours = self.api.as_ref().is_some_and(|api| api.server() == server);
                if away && home {
                    self.away_end();
                    self.away_say("Back on the server's own address", false, ask);
                    self.away_replan();
                } else if ours && !away && !home {
                    let _ = self.away_rescue(&server, Why::Keep);
                }
            }
            Arrived::Why(server, port, why) => self.away_why(server, port, why, ask),
        }
        ask.refresh();
    }

    /// Where the server is now is kept for when this device is away. `proved`: it is the word of the server at its own
    /// address, which had just proved who it is. Only that may change which server is dialled: see [`learn`].
    fn away_informed(&mut self, info: Info, proved: bool, ask: &mut Ask) {
        let server = self.api.as_ref().map(|api| api.server().to_owned());
        if let Some((server, known)) = server.and_then(|server| Some((server.clone(), self.away_known(&server)?))) {
            match learn::learn(&known, &info, proved, away::only_away(&server)) {
                Learned::Nothing => {}
                Learned::Keep(next) if next == known => {}
                Learned::Keep(next) => self.away_remember(&server, &next),
                Learned::Renewed(next) => {
                    log::info!("{server} has a new key for private connections, and proved at home that it is its own");
                    self.away_remember(&server, &next);
                    // It answers at home, and the connection there may be goes to the one before.
                    if self.away.road.as_ref().is_some_and(|road| road.server == server) {
                        self.away_end();
                    }
                }
                again @ (Learned::InviteAgain | Learned::ComeHome) => {
                    if self.away.renewed.as_ref() != Some(&server) {
                        self.away.renewed = Some(server);
                        let words = if again == Learned::InviteAgain {
                            "The server's private connection was set up anew. Ask to be invited again."
                        } else {
                            "The server's private connection was set up anew. Open the app at home once to keep reaching it from away."
                        };
                        self.away_say(words, true, ask);
                    }
                }
            }
        }
        (self.away.info, self.away.failed) = (Some(info), None);
    }

    fn away_say(&mut self, words: &str, bad: bool, ask: &mut Ask) {
        ask.announce(words);
        match &mut self.screen {
            Screen::Away(over) => over.view.note = Some(Note { words: words.into(), bad }),
            _ => self.toast = Some((words.into(), bad, Instant::now() + TOAST)),
        }
    }

    // ---- The screen -------------------------------------------------------------------------------------------------

    pub(super) fn away_route(&mut self, to: &str) -> bool {
        let ours = matches!(to, "/away" | "native:away");
        if ours {
            self.away_do(Asked::Show);
        }
        ours
    }

    fn away_open(&mut self, what: For) {
        if let Screen::Away(over) = &mut self.screen {
            over.view = View::new(what);
            return;
        }
        let under = std::mem::replace(&mut self.screen, Screen::Loading);
        self.screen = Screen::Away(Box::new(Over { view: View::new(what), under }));
    }

    /// Goes back to what the screen was opened over. `false` when it isn't open.
    fn away_put_away(&mut self) -> bool {
        if !matches!(self.screen, Screen::Away(_)) {
            return false;
        }
        if let Screen::Away(over) = std::mem::replace(&mut self.screen, Screen::Loading) {
            uncovered(self, over.under);
        }
        true
    }

    /// Back from it. Leaving what is being waited for gives that up.
    pub(super) fn away_back(&mut self) -> bool {
        let Screen::Away(over) = &self.screen else { return false };
        match over.view.what {
            For::Settings => {}
            For::Code => self.away_code_over(String::new()),
            For::Reaching | For::Joining => {
                self.away_give_up(&mut Ask::default());
                return true;
            }
        }
        self.away_put_away()
    }

    pub(super) fn away_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        if matches!(&self.screen, Screen::Away(over) if matches!(over.view.what, For::Reaching | For::Joining))
            && let Some(road) = &self.away.road
        {
            let brand = self.face_of(&road.server);
            let failed = road.failed.then(|| failure(&road.error, &road.server));
            let view = reaching::FromAway { brand: &brand, way: self.way(), failed: failed.as_deref() };
            return screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
                reaching::from_away(viewport, theme, text, &view)
            });
        }
        let server = match (&self.away.road, &self.api) {
            (Some(road), _) => Some(road.server.clone()),
            (None, Some(api)) => Some(api.server().to_owned()),
            (None, None) => None,
        };
        let on = server.as_deref().and_then(|server| self.away_known(server)).is_some_and(|known| known.on);
        // Taken off the list, it can be put on it again at home.
        let listed = self.away.road.is_some() || self.away.info.as_ref().is_none_or(|info| info.enrolled != Some(false));
        let me = self.away.devices.iter().find(|_| on).and_then(|_| self.away_key(server.as_deref()?));
        let outside = outside::get();
        let road = self.away.road.as_ref();
        let cx = Cx {
            signed_in: self.api.is_some(),
            admin: self.api.as_ref().is_some_and(Api::admin),
            info: self.away.info.as_ref(),
            failed: self.away.failed.as_deref(),
            on: on && listed,
            path: road.map(|road| road.path),
            limits: road.and_then(|road| road.limits),
            can_scan: self.can_scan(),
            error: road.map_or(self.away.problem.as_str(), |road| road.error.as_str()),
            devices: &self.away.devices,
            me: me.as_ref().map_or("", |key| key.id.as_str()),
            people: &self.away.people,
            code: self.away.code.as_deref(),
            can_copy: outside.can_copy(),
            can_share: outside.can_share(),
        };
        let Screen::Away(over) = &mut self.screen else { unreachable!("only asked for while it is open") };
        let view = &mut over.view;
        let (items, title) = (pages::items(view, &cx), pages::title(view));
        view.drawn = crate::settings::acts_of(&items);
        let fresh = std::mem::take(&mut view.fresh);
        if let Some(before) = before
            && !fresh
            && before.id == NodeId::of(title)
        {
            view.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        let show = Shown {
            title,
            items: &items,
            note: view.note.as_ref(),
            busy: view.busy,
            scrolled: view.scrolled,
            fresh,
            names: &self.page_theme,
            leaving: "Back",
        };
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(viewport, theme, text, &show)
        })
    }

    /// A button of the screen. `true` when it was one.
    pub(super) fn away_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if name == STATUS {
            self.away_do(Asked::Show);
            ask.refresh();
            return true;
        }
        if name == screens::AWAY_CODE {
            self.away_show_code();
            ask.refresh();
            return true;
        }
        let Screen::Away(over) = &self.screen else { return false };
        if name == settings_screens::BACK {
            return self.back();
        }
        let again = name == reaching::AWAY_AGAIN;
        if again || name == reaching::AWAY_STOP {
            if again {
                self.away_again();
            } else {
                self.away_give_up(ask);
            }
            ask.refresh();
            return true;
        }
        let Some(at) = settings_screens::which(name) else { return false };
        match over.view.drawn.get(at).cloned() {
            Some(Act::Press(Press::Away(what))) => self.away_do(what),
            Some(Act::Field(Typed::AwayCode)) if over.view.code.chars().count() == pages::CODE => {
                self.away_do(Asked::Join);
            }
            Some(Act::Field(Typed::AwaySecond)) => self.away_do(Asked::Invite),
            _ => {}
        }
        ask.refresh();
        true
    }

    /// Typed into one of the screen's lines, or its last letter taken away. `false` when it isn't one of them.
    pub(super) fn away_typed(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let Screen::Away(over) = &mut self.screen else { return false };
        let line = over.view.drawn.iter().enumerate().find_map(|(at, act)| match act {
            Act::Field(field) if settings_screens::act_name(at).is_some_and(|name| NodeId::of(name) == id) => Some(*field),
            _ => None,
        });
        let view = &mut over.view;
        let kept = match line {
            Some(Typed::AwayCode) => {
                match words {
                    Some(words) => view.typed_code(words),
                    None => drop(view.code.pop()),
                }
                return true;
            }
            Some(Typed::AwayPassword) => &mut view.password,
            Some(Typed::AwaySecond) => &mut view.second,
            _ => return false,
        };
        match words {
            Some(words) => {
                kept.extend(words.chars().filter(|letter| !letter.is_control()));
                *kept = kept.chars().take(256).collect();
            }
            None => drop(kept.pop()),
        }
        true
    }

    /// Who an invite or a television's code is for, and what proves it may be made.
    fn away_proof(&self, code: Option<String>) -> Option<Proof> {
        let Screen::Away(over) = &self.screen else { return None };
        let view = &over.view;
        let user_id = self.away.people.get(view.whose).filter(|_| view.whose > 0).map(|person| person.id.clone());
        let own = user_id.is_none();
        let given = |words: &str| if own { words.to_owned() } else { String::new() };
        Some(Proof { user_id, password: given(&view.password), two_factor_code: given(view.second.trim()), code })
    }

    pub(super) fn away_do(&mut self, what: Asked) {
        if let Screen::Away(over) = &mut self.screen {
            over.view.note = None;
            over.view.busy = matches!(
                what,
                Asked::Connect | Asked::Stop | Asked::Remove(_) | Asked::Invite | Asked::Join
            );
        }
        let words = |failed: crate::api::Failed| failed.words;
        match what {
            Asked::Show => {
                self.away_open(For::Settings);
                self.away_learn();
                self.away_lists();
            }
            Asked::ShowCode => self.away_show_code(),
            Asked::Scan => {
                self.away.scanning = true;
                self.open_scan();
            }
            Asked::Connect => {
                let platform = device::platform(self.tv);
                // The key that was made before is used again: the server knows this device by it.
                let kept = self.api.as_ref().and_then(|api| self.away_key(api.server()));
                let known = self.api.as_ref().and_then(|api| self.known_as(api.server())).unwrap_or_default();
                let trusted = self.connect_trusted();
                self.away_ask(move |api| {
                    let key = match kept.map_or_else(new_key, Ok) {
                        Ok(key) => key,
                        Err(problem) => return Arrived::Stopped(Err(problem)),
                    };
                    // From here on this device dials the id that comes back, so it has to be the server's own word.
                    if away::only_away(api.server()) || !proves_home(api.server(), &known, &trusted) {
                        let words = "This can only be done at home, where the server answers at its own address.";
                        return Arrived::Listed(key, Err(words.into()));
                    }
                    let listed = way::straight(|| {
                        api.add_away_device(&key.id, device::name(), platform).and_then(|_| api.away_info(&key.id))
                    });
                    Arrived::Listed(key, listed.map_err(words))
                });
            }
            Asked::Stop => {
                let me = self.api.as_ref().and_then(|api| self.away_key(api.server())).map(|key| key.id);
                self.away_ask(move |api| {
                    let gone = me.map_or(Ok(()), |me| api.remove_away_device(&me));
                    // One that isn't on the list any more is what was asked for.
                    Arrived::Stopped(gone.or_else(|failed| if failed.status == 404 { Ok(()) } else { Err(failed.words) }))
                });
            }
            Asked::Remove(id) => {
                self.away_ask(move |api| Arrived::Removed(api.remove_away_device(&id).map_err(words)));
            }
            Asked::Invite => {
                let Some(proof) = self.away_proof(None) else { return };
                self.away_ask(move |api| Arrived::Invited(api.invite_from_away(&proof).map_err(words)));
            }
            Asked::Join => {
                let code = if let Screen::Away(over) = &self.screen { over.view.code.clone() } else { return };
                let Some(proof) = self.away_proof(Some(code)) else { return };
                self.away_ask(move |api| Arrived::Joined(api.join_from_away(&proof).map(drop).map_err(words)));
            }
            Asked::Copy | Asked::Share => {
                let Screen::Away(over) = &mut self.screen else { return };
                let Some(link) = over.view.invite.as_ref().map(|invite| invite.link.clone()) else { return };
                let outside = outside::get();
                let (done, said) = match what {
                    Asked::Share => (outside.share("Invite", &link), "Shared"),
                    _ => (outside.copy(&link), "Copied"),
                };
                over.view.note = Some(match done {
                    Ok(()) => Note { words: said.into(), bad: false },
                    Err(why) => {
                        log::warn!("The invite wasn't passed on: {why}");
                        Note { words: "That didn't work. Try again, or type the invite.".into(), bad: true }
                    }
                });
            }
            Asked::Stopping(_) | Asked::Removing(_) | Asked::Whose(_) => {
                let Screen::Away(over) = &mut self.screen else { return };
                match what {
                    Asked::Stopping(stopping) => over.view.stopping = stopping,
                    Asked::Removing(removing) => over.view.removing = removing,
                    Asked::Whose(whose) => over.view.whose = whose,
                    _ => {}
                }
            }
        }
    }
}

/// The plain reason a server wasn't reached from away. What the node itself says of a fault is for the log.
fn failure(error: &str, server: &str) -> String {
    if error.is_empty() && away::only_away(server) {
        "The server didn't answer in time. Check that it is switched on and that this device is online. If its connection was set up anew, this device needs a new invitation."
            .to_owned()
    } else if error.is_empty() {
        "The server didn't answer in time. Check that it is switched on and that this device is online.".to_owned()
    } else {
        error.to_owned()
    }
}

/// Why a server didn't take an invite or a code, in words.
fn refusal(reason: &str, said: &str) -> String {
    match reason {
        "wrong" => "The server doesn't know that invite. Ask for a new one.".into(),
        "used" => "That invite was used already. Each works once: ask for a new one.".into(),
        "expired" => "That invite ran out. Ask for a new one.".into(),
        "too-many-tries" => "There were too many tries. Wait a few minutes, then try again.".into(),
        "off" => "Private connections are turned off on that server.".into(),
        "unreachable" => "The server wasn't reached. Check that it is switched on, then try again.".into(),
        _ => {
            log::warn!("The server refused: {reason} {said}");
            "The server didn't take it. Ask for a new one.".into()
        }
    }
}
