//! A module's own view in the app: what opens one, the web view it runs in, and the screen that holds it.
//!
//! A module's view is a static web app that runs in the system's web view, in a sandboxed frame, and talks to the app
//! over the view bridge ([`witty_webview`]). Which view opens is the page's to say: a `NativeView` of the page names
//! `<module>.<name>`, or a route does (`/views/<module>/<name>`). Books open in the app's own reader. Apple TV has no web view: it says so, and says where the page can be opened.
//!
//! This holds no `Client` state. The client owns one [`Views`], tells it what to open and where it goes on each
//! scene, and does what its [`Outcome`]s say.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use serde_json::{Map, Value};
use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Rect, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::{RawWindowHandle, Viewport, Waker};
use witty_webview::{
    Backend, Bounds, Device, Display, Effect, Event, Host, Open, Params, Person, Problem, Reply, Tokens, Wants,
};

use crate::api::{Api, Operation, ViewInfo};
use crate::given::{Given, NEEDED, Wrong};

/// The view that fills the page below the bar.
pub const PAGE: &str = "page";

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use witty_webview::Library as SystemHost;
#[cfg(any(target_os = "android", target_os = "tvos", target_os = "visionos"))]
use witty_webview::WebHost as SystemHost;
#[cfg(not(any(target_os = "linux", target_os = "freebsd", target_os = "android", target_os = "tvos", target_os = "visionos")))]
use witty_webview_system::WebHost as SystemHost;

/// How tall the bar over a view is, in points: Back, and what the view is called.
pub const BAR: f32 = 56.0;

/// What a page says when it can't be shown here: Apple TV, a window with no web view, and the like.
pub const NOT_HERE: &str = "This can only be opened on a phone, tablet or computer. Open it there.";

/// What is to be opened.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub module: String,
    pub view: String,
    pub params: Params,
    /// A game to play, in the view of the module that plays games: `module` and `view` come from the server's list.
    pub game: bool,
}

impl Want {
    /// `<module>.<name>`, as a page names a view.
    pub fn of(id: &str, params: Params) -> Option<Self> {
        let (module, view) = id.split_once('.')?;
        Self::named(module, view, params)
    }

    fn named(module: &str, view: &str, params: Params) -> Option<Self> {
        let ok =
            |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
        (ok(module) && ok(view)).then(|| Self {
            module: module.into(),
            view: view.into(),
            params,
            game: false,
        })
    }

    /// `params` has the game (`item`), and how to start it: `resume`, `slot`, `safe`, `emulator`, `join` or `invite`.
    pub fn game(params: Params) -> Self {
        Self { module: String::new(), view: String::new(), params, game: true }
    }

    pub fn id(&self) -> String {
        format!("{}.{}", self.module, self.view)
    }
}

/// Where a game is played. `/game/7?resume=1` goes on from where the person left off.
pub const GAME: &str = "/game/";

/// The most a route may give a view, as JSON: the bridge's own limit.
const MOST_PARAMS: usize = 16 * 1024;

/// What a route that opens a view says: `/views/<module>/<name>`, with `?key=value` or `?params=<a JSON object>`, or
/// `/game/<item>` with how to start the game. The web app has the same addresses, so a page of the server opens a view in both.
pub fn route(to: &str) -> Option<Want> {
    let (path, query) = to.split_once('?').unwrap_or((to, ""));
    if let Some(item) = path.strip_prefix(GAME) {
        let mut params = Params::new();
        for (key, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
            params.insert(decode(key), param(&decode(value)));
        }
        params.insert("item".into(), param(&decode(item)));
        return (!item.is_empty() && !item.contains('/')).then(|| Want::game(params));
    }
    let (module, view) = path.strip_prefix("/views/")?.split_once('/')?;
    let mut params = Params::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let (key, value) = (decode(key), decode(value));
        if key == "params" {
            // All of them, in place of a plain query.
            let whole = serde_json::from_str(&value).ok().filter(|_| value.len() <= MOST_PARAMS)?;
            return Want::named(module, view, whole);
        }
        params.insert(key, param(&value));
    }
    Want::named(module, view, params)
}

/// A number or true or false in a route's query is that; anything else is text.
pub fn param(value: &str) -> Value {
    if let Ok(whole) = value.parse::<i64>()
        && whole.to_string() == value
    {
        return whole.into();
    }
    match value {
        "true" => true.into(),
        "false" => false.into(),
        _ => value.into(),
    }
}

pub(crate) fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes.get(at + 1..at + 3).and_then(|pair| std::str::from_utf8(pair).ok());
        match (bytes[at], hex.and_then(|hex| u8::from_str_radix(hex, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// What a view is told about the app around it.
#[derive(Clone)]
pub struct Context {
    pub api: Api,
    pub person: Person,
    pub device: Device,
    pub theme: witty_webview::Theme,
    pub folder: Option<PathBuf>,
    /// The server's name, coloured as its owner did.
    pub server_name: Option<witty_webview::ServerName>,
}

/// What came of opening, and what a view asked of the app.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The view is open.
    Opened {
        key: String,
        title: String,
        keeps_playing: bool,
        /// It is a dialog over the page, rather than a page.
        dialog: bool,
    },
    /// It couldn't be opened, in words.
    /// A film of the server's own page started, or stopped.
    Media(bool),
    Failed {
        key: String,
        words: String,
    },
    /// The view is done (or the person went back and it didn't handle it).
    Closed {
        key: String,
    },
    Navigate {
        key: String,
        view: Option<String>,
        page: Option<String>,
        params: Params,
    },
    Play {
        item: Option<String>,
        stream: Option<String>,
        at: f64,
    },
    Notify {
        text: String,
        tone: String,
    },
    /// Focus reached an edge of the view, and goes on into the app.
    Edge {
        key: String,
        way: String,
    },
    /// Its page said it wants to be this tall, which only matters inside a page.
    Resize {
        key: String,
        height: u32,
    },
}

/// What a view's thread says about the password one of its module's routes asks for.
pub struct Asks {
    /// Which asking it is about.
    pub turn: u64,
    pub what: Asking,
}

pub enum Asking {
    /// The person is to type it. What is sent back goes with the one request; dropping `reply` says that they won't.
    Password { key: String, title: String, reply: Sender<Given> },
    Wrong(Wrong),
    /// The route has answered.
    Over,
}

/// A view that is being opened or is open.
struct Live {
    /// `<module>.<view>`, once the server has said which view it is.
    id: String,
    title: String,
    keeps_playing: bool,
    ready: bool,
    /// Asked to go back, and the answer isn't in yet.
    leaving: bool,
}

struct Fetched {
    key: String,
    context: Context,
    want: Want,
    got: Result<ViewInfo, String>,
}

/// What the server said after its modules or their settings changed, for one open view.
enum News {
    /// The person's settings of its module.
    Settings(String, Map<String, Value>),
    /// The server no longer has the view.
    Gone(String),
}

/// The views of the app.
pub struct Views {
    host: Box<dyn Host>,
    live: HashMap<String, Live>,
    arrived: Receiver<Fetched>,
    tell: Sender<Fetched>,
    news: Receiver<News>,
    tell_news: Sender<News>,
    asked: Receiver<Asks>,
    tell_asks: Sender<Asks>,
    waker: Waker,
}

/// Asks the server on behalf of a view.
struct Server {
    api: Api,
    module: String,
    view: String,
    /// The module's routes this person may call from a view.
    operations: Vec<Operation>,
    /// The name it is open under, and what it is called.
    key: String,
    title: String,
    tell: Sender<Asks>,
    waker: Waker,
}

impl Server {
    fn tell(&self, turn: u64, what: Asking) {
        if self.tell.send(Asks { turn, what }).is_ok() {
            self.waker.wake();
        }
    }
}

impl Backend for Server {
    fn file(&self, module: &str, view: &str, path: &str) -> Result<Vec<u8>, Problem> {
        if module != self.module || view != self.view {
            return Err(Problem::new(404, "WM5002", "No such file."));
        }
        self.api.view_file(module, view, path)
    }

    fn ask(&self, open: &Open, method: &str, params: &Map<String, Value>) -> Result<Reply, Problem> {
        self.answer((&open.module, &open.view), method, params)
    }
}

impl Server {
    fn answer(
        &self,
        (module, view): (&str, &str),
        method: &str,
        params: &Map<String, Value>,
    ) -> Result<Reply, Problem> {
        let made =
            |given: Option<&Given>| self.api.view_ask(module, view, &self.operations, method, params, given);
        let first = made(None);
        if method != "call" || !first.as_ref().is_err_and(|refused| refused.code == NEEDED) {
            return first;
        }
        // The route takes the password. The app asks for it, and the view never sees it; each thing that is typed goes
        // with one request.
        let (reply, typed) = channel();
        let turn = crate::app::sure::turn();
        self.tell(turn, Asking::Password { key: self.key.clone(), title: self.title.clone(), reply });
        while let Ok(given) = typed.recv() {
            let answer = made(Some(&given));
            drop(given);
            let wrong = answer.as_ref().err().and_then(|refused| {
                let words = refused.detail.as_deref().unwrap_or(&refused.title);
                Wrong::of(refused.status.into(), &refused.code, words)
            });
            let Some(wrong) = wrong else {
                self.tell(turn, Asking::Over);
                return answer;
            };
            self.tell(turn, Asking::Wrong(wrong));
        }
        first
    }
}

impl Views {
    pub fn new(waker: &Waker) -> Self {
        let (tell, arrived) = channel();
        let (tell_news, news) = channel();
        let (tell_asks, asked) = channel();
        let wake = waker.clone();
        let wake: witty_webview::Waker = Arc::new(move || wake.wake());
        // Android's and Apple TV's windows have no title to name.
        #[cfg(any(target_os = "android", target_os = "tvos", target_os = "visionos"))]
        let host = SystemHost::new(wake);
        #[cfg(not(any(target_os = "android", target_os = "tvos", target_os = "visionos")))]
        let host = SystemHost::new(crate::TITLE, wake);
        Self {
            host: Box::new(host),
            live: HashMap::new(),
            arrived,
            tell,
            news,
            tell_news,
            asked,
            tell_asks,
            waker: waker.clone(),
        }
    }

    /// What the views' threads said about passwords since last time.
    pub fn asks(&mut self) -> Vec<Asks> {
        self.asked.try_iter().collect()
    }

    /// Something else shows the views: a test's stand-in.
    pub fn set_host(&mut self, host: Box<dyn Host>) {
        self.host = host;
    }

    /// The app's window is there.
    pub fn attach(&mut self, window: RawWindowHandle) {
        self.host.attach(window);
    }

    /// Whether this device can show a module's view in the window it has.
    pub fn available(&self) -> bool {
        self.host.available()
    }

    /// The server says a module changed, or its settings (`only_settings`): its open views are told the person's
    /// settings as they are now, or closed when the server no longer lists them. Asked on a thread of its own.
    pub fn module_changed(&mut self, module: &str, only_settings: bool, api: &Api) {
        let of_module: Vec<(String, String)> = self
            .live
            .iter()
            .filter_map(|(key, live)| {
                let view = live.id.strip_prefix(module)?.strip_prefix('.')?;
                Some((key.clone(), view.to_owned()))
            })
            .collect();
        if of_module.is_empty() {
            return;
        }
        let (tell, waker, api, module) = (self.tell_news.clone(), self.waker.clone(), api.clone(), module.to_owned());
        let asked = move || {
            if only_settings {
                match api.view_settings(&module) {
                    Ok(values) => {
                        for (key, _) in of_module {
                            drop(tell.send(News::Settings(key, values.clone())));
                        }
                    }
                    Err(failed) => log::warn!("A module's settings couldn't be had: {}", failed.title),
                }
            } else {
                // A list that can't be had says nothing about the views.
                let Ok(modules) = api.list_views() else { return };
                let listed = modules.iter().find(|of| of.module == module);
                for (key, view) in of_module {
                    if !listed.is_some_and(|of| of.views.iter().any(|entry| entry.name == view)) {
                        drop(tell.send(News::Gone(key)));
                    }
                }
            }
            waker.wake();
        };
        if let Err(error) = std::thread::Builder::new().name("witty-view-news".into()).spawn(asked) {
            log::warn!("A module's change couldn't be asked about: {error}");
        }
    }

    /// Whether anything is open or being opened.
    pub fn any(&self) -> bool {
        !self.live.is_empty()
    }

    /// Opens a view under a name. Asks the server which view it is and what it may load, on a thread of its own, and
    /// opens it when that comes; [`Views::pump`] says how it went. A name that is open is closed first.
    pub fn open(&mut self, key: &str, mut want: Want, context: Context) {
        self.close(key);
        self.live.insert(
            key.to_owned(),
            Live { id: want.id(), title: String::new(), keeps_playing: false, ready: false, leaving: false },
        );
        let (tell, waker, key) = (self.tell.clone(), self.waker.clone(), key.to_owned());
        let spawned = std::thread::Builder::new().name("witty-view-open".into()).spawn(move || {
            let got = fetch(&context.api, &mut want);
            if tell.send(Fetched { key, context, want, got }).is_ok() {
                waker.wake();
            }
        });
        if let Err(error) = spawned {
            log::warn!("A view couldn't be started: {error}");
        }
    }

    /// Opens a page of the server itself under a name: a game, a web player. It is up at once.
    pub fn open_page(
        &mut self,
        key: &str,
        server: &str,
        path: &str,
        bearer: &str,
        background: (u8, u8, u8, u8),
        save_to: Option<PathBuf>,
    ) -> Result<(), String> {
        self.close(key);
        self.host.open_page(key, server, path, bearer, background, save_to)?;
        self.live.insert(
            key.to_owned(),
            Live { id: String::new(), title: String::new(), keeps_playing: false, ready: true, leaving: false },
        );
        Ok(())
    }

    /// The module of the view that is open under a name, once the server has said which it is.
    pub fn module_of(&self, key: &str) -> Option<&str> {
        self.live.get(key)?.id.split_once('.').map(|(module, _)| module).filter(|module| !module.is_empty())
    }

    /// Whether a view is open or opening under this name.
    pub fn has(&self, key: &str) -> bool {
        self.live.contains_key(key)
    }

    /// The names of the views that are open, and begin with this.
    pub fn keys_starting(&self, prefix: &str) -> Vec<String> {
        self.live.keys().filter(|key| key.starts_with(prefix)).cloned().collect()
    }

    /// What a view that keeps playing is, as `<module>.<name>`, and what it is called. None for any other.
    pub fn playing(&self, key: &str) -> Option<(String, String)> {
        let live = self.live.get(key).filter(|live| live.keeps_playing && live.ready)?;
        Some((live.id.clone(), live.title.clone()))
    }

    /// The name an open view is under, by what it is (`<module>.<name>`).
    pub fn key_of(&self, id: &str) -> Option<String> {
        self.live.iter().find(|(_, live)| live.id == id).map(|(key, _)| key.clone())
    }

    /// Stops every view that is this one (`<module>.<name>`): the corner's Close, or another view taking its place.
    pub fn stop_view(&mut self, id: &str) {
        let keys: Vec<String> =
            self.live.iter().filter(|(_, live)| live.id == id).map(|(key, _)| key.clone()).collect();
        for key in keys {
            self.close(&key);
        }
    }

    /// Keyboard focus into a view, or back to the app.
    pub fn focus(&mut self, key: &str, into: bool) {
        self.host.focus(key, into);
    }

    /// An arrow or OK for the view that has focus.
    pub fn nav(&mut self, key: &str, way: &str) {
        self.host.nav(key, way);
    }

    /// Where a view goes, in points from the window's top left corner; none hides it.
    pub fn place(&mut self, key: &str, at: Option<Bounds>) {
        self.host.place(key, at);
    }

    pub fn close(&mut self, key: &str) {
        if self.live.remove(key).is_some() {
            self.host.close(key);
        }
    }

    /// The person went back: the view is asked whether it handled that, and [`Outcome::Closed`] comes if not.
    pub fn go_back(&mut self, key: &str, now: Instant) {
        match self.live.get_mut(key) {
            Some(live) if live.ready && !live.leaving => {
                live.leaving = true;
                self.host.ask_back(key, now);
            }
            Some(live) if live.ready => {}
            // Not open yet: nothing to ask.
            _ => {}
        }
    }

    /// The look changed.
    pub fn restyle(&mut self, theme: &witty_webview::Theme) {
        self.host.restyle(theme);
    }

    /// When the app must be woken even if nothing else happens.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        self.host.due(now)
    }

    /// Takes what came: views that were asked for and can be opened now, and what the open ones said.
    pub fn pump(&mut self, now: Instant, context: &Context) -> Vec<Outcome> {
        let mut outcomes = Vec::new();
        while let Ok(fetched) = self.arrived.try_recv() {
            // A view that was closed or reopened while the server was asked for it isn't wanted.
            if !self.live.contains_key(&fetched.key) {
                continue;
            }
            self.opened(fetched, &mut outcomes);
        }
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Settings(key, values) => self.host.settings_changed(&key, values),
                News::Gone(key) if self.live.contains_key(&key) => outcomes.push(Outcome::Closed { key }),
                News::Gone(_) => {}
            }
        }
        for (key, event) in self.host.pump(now) {
            self.heard(key, event, context, now, &mut outcomes);
        }
        outcomes
    }

    fn opened(&mut self, fetched: Fetched, outcomes: &mut Vec<Outcome>) {
        let Fetched { key, context, want, got } = fetched;
        let info = match got {
            Ok(got) => got,
            Err(words) => {
                self.live.remove(&key);
                outcomes.push(Outcome::Failed { key, words });
                return;
            }
        };
        let (module, view, mut params) = (want.module.clone(), want.view.clone(), want.params.clone());
        let id = format!("{module}.{view}");
        if info.reader {
            // A page may not give a reader what only the host knows of a book.
            params.remove("item");
        }
        let open = Open {
            api: if info.api.is_empty() { witty_webview::wire::API.into() } else { info.api.clone() },
            module: module.clone(),
            view: view.clone(),
            person: context.person.clone(),
            device: context.device,
            platform: platform().into(),
            locale: "en-GB".into(),
            params,
            theme: context.theme.clone(),
            server: witty_webview::serve::server_origin(context.api.server()).unwrap_or_default(),
            server_name: context.server_name.clone(),
            reader: info.reader,
            gamepad: info.gamepad,
            display: if info.display == "dialog" { Display::Dialog } else { Display::Page },
        };
        let backend = Arc::new(Server {
            api: context.api.clone(),
            module,
            view,
            operations: info.operations.clone(),
            key: key.clone(),
            title: info.title.clone(),
            tell: self.tell_asks.clone(),
            waker: self.waker.clone(),
        });
        match self.host.open(&key, open, backend) {
            Ok(()) => {
                if let Some(live) = self.live.get_mut(&key) {
                    live.id = id;
                    live.title = info.title.clone();
                    live.keeps_playing = info.keeps_playing;
                }
                let dialog = info.display == "dialog";
                outcomes.push(Outcome::Opened { key, title: info.title, keeps_playing: info.keeps_playing, dialog });
            }
            Err(words) => {
                self.live.remove(&key);
                outcomes.push(Outcome::Failed { key, words });
            }
        }
    }

    fn heard(&mut self, key: String, event: Event, context: &Context, now: Instant, outcomes: &mut Vec<Outcome>) {
        match event {
            Event::Ready => {
                if let Some(live) = self.live.get_mut(&key) {
                    live.ready = true;
                }
                // Keys, and a remote's, go to the view while it is the page.
                if key == PAGE {
                    self.host.focus(&key, true);
                }
            }
            // A key that means going back reached the page: the view is asked first.
            Event::BackKey => self.go_back(&key, now),
            Event::Back(handled) => {
                if let Some(live) = self.live.get_mut(&key) {
                    live.leaving = false;
                }
                if !handled {
                    outcomes.push(Outcome::Closed { key });
                }
            }
            Event::Control(_) => {}
            Event::Media(on) => {
                if key == PAGE {
                    outcomes.push(Outcome::Media(on));
                }
            }
            Event::Edge(way) => outcomes.push(Outcome::Edge { key, way }),
            Event::Do(effect) => self.effect(key, effect, outcomes),
            Event::Ask { id, wants } => {
                let answer = wanted(wants, context);
                self.host.answer(&key, id, answer);
            }
        }
    }

    fn effect(&mut self, key: String, effect: Effect, outcomes: &mut Vec<Outcome>) {
        outcomes.push(match effect {
            Effect::Close(_) => Outcome::Closed { key },
            Effect::Navigate { view, page, params } => Outcome::Navigate { key, view, page, params },
            Effect::Play { item, stream, at, .. } => Outcome::Play { item, stream, at },
            Effect::Notify { text, tone } => Outcome::Notify { text, tone },
            Effect::Resize(height) => Outcome::Resize { key, height },
        });
    }
}

/// What the app answers a view that asks it something. A file goes to the person's downloads. A device for
/// casting isn't offered: nothing chosen. A logo isn't either: the server has no route that keeps a view's own
/// picture, so the view hears that nothing was chosen (the bridge's `null`).
fn wanted(wants: Wants, context: &Context) -> Result<Reply, Problem> {
    match wants {
        Wants::Cast { .. } => Ok(Reply::Json(serde_json::json!({"cancelled": true}))),
        Wants::PickImage { .. } => Ok(Reply::Json(Value::Null)),
        Wants::Save { name, data, .. } => {
            let saved = save_folder(context.folder.as_deref())
                .ok_or_else(|| std::io::Error::other("there is nowhere to put it"))
                .and_then(|folder| save_file(&folder, &name, &data));
            if let Err(error) = &saved {
                log::warn!("A file a view made couldn't be saved: {error}");
            }
            Ok(Reply::Json(serde_json::json!({"saved": saved.is_ok()})))
        }
    }
}

/// The bridge's name for this system.
pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        "ios" => "ios",
        "android" => "android",
        "tvos" => "tvos",
        _ => "linux",
    }
}

/// Asks which view it is.
fn fetch(api: &Api, want: &mut Want) -> Result<ViewInfo, String> {
    if want.game {
        (want.module, want.view) = api.player_of("game")?.ok_or("Nothing on this server plays games.")?;
    }
    api.module_view(&want.module, &want.view)
}

/// The tokens of the app's look, as the bridge gives them.
pub fn look(theme: &Theme) -> witty_webview::Theme {
    let css = |c: witty_scene::Rgba| {
        let [r, g, b, a] = c.0;
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("rgba({r}, {g}, {b}, {:.3})", f32::from(a) / 255.0)
        }
    };
    let [r, g, b, _] = theme.background.0;
    let luminance = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
    let radius = 6.0;
    witty_webview::Theme {
        dark: luminance < 128.0,
        tokens: Tokens {
            surface: css(theme.background),
            surface_raised: css(theme.card),
            text: css(theme.text),
            text_muted: css(theme.text_secondary),
            accent: css(theme.accent),
            on_accent: css(theme.on_accent),
            border: css(theme.border),
            field: css(theme.card),
            danger: css(theme.danger),
            focus: css(theme.focus),
            radius,
            font: "system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif".into(),
        },
        // The app's own page buttons are at the foot of a page and in its menu: none lies over a view's first row.
        heading_end: 0.0,
        control_radius: (f64::from(theme.button) != radius).then_some(theme.button),
        heading_font: None,
        values: Default::default(),
    }
}

/// Where a file a view made goes: the person's downloads folder, or the app's own where the system has none. On an
/// iPhone or iPad it is the app's Documents, which the Files app shows.
pub fn save_folder(app_folder: Option<&Path>) -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    if cfg!(any(target_os = "ios", target_os = "visionos")) {
        return home.map(|home| home.join("Documents"));
    }
    let downloads = home.map(|home| home.join("Downloads")).filter(|folder| folder.is_dir());
    downloads.or_else(|| app_folder.map(|folder| folder.join("saved")))
}

/// Puts a file a view made in a folder under its name, and never over a file that is there.
pub fn save_file(folder: &Path, name: &str, data: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    for number in 0..1000 {
        let file = if number == 0 { name.to_owned() } else { format!("{stem} ({number}){extension}") };
        let path = folder.join(file);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut out) => {
                std::io::Write::write_all(&mut out, data)?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::other("there are too many files of that name"))
}

/// Where the view of the page goes: under the bar, inside what the system covers.
pub fn page_bounds(viewport: &Viewport) -> Bounds {
    let top = viewport.insets.top + BAR;
    Bounds {
        x: viewport.insets.left,
        y: top,
        width: (viewport.size.0 - viewport.insets.left - viewport.insets.right).max(1.0),
        height: (viewport.size.1 - top - viewport.insets.bottom).max(1.0),
    }
}

/// The card of a dialog, over the page it was opened from. `None` where there's no room for one beside the page: a
/// dialog fills a phone.
pub fn dialog_card(viewport: &Viewport) -> Option<Rect> {
    let insets = viewport.insets;
    let (width, height) = (viewport.size.0 - insets.left - insets.right, viewport.size.1 - insets.top - insets.bottom);
    let card = (width >= 700.0 && height >= 480.0).then(|| ((width - 64.0).min(960.0), (height - 64.0).min(760.0)));
    let (w, h) = card?;
    Some(Rect::new(insets.left + (width - w) / 2.0, insets.top + (height - h) / 2.0, w, h))
}

/// Where the view of a dialog goes: under its bar, inside the card's corners.
pub fn dialog_bounds(card: Rect) -> Bounds {
    Bounds { x: card.x + 1.0, y: card.y + BAR, width: card.w - 2.0, height: card.h - BAR - DIALOG_CORNER }
}

const DIALOG_CORNER: f32 = 14.0;

/// A dialog over the page it was opened from. What is under it is seen and can't be reached.
pub fn dialog(
    mut under: Scene,
    viewport: &Viewport,
    card: Rect,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    title: &str,
    opening: bool,
) -> Scene {
    let empty = Scene::new("WittyMediaClient", viewport.size, theme);
    (under.id, under.title) = (empty.id, empty.title);
    // A view in the page is drawn by the system over everything, so it would cover the dialog.
    under.nodes.retain(|node| !matches!(node.paint, Paint::View { .. }));
    for node in &mut under.nodes {
        (node.focus, node.action, node.access) = (None, None, None);
    }
    let shade = Paint::Box { fill: Fill::Solid(witty_scene::Rgba([0, 0, 0, 150])), radius: 0.0, border: None };
    under.push("dialog/shade", Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1), None, shade);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: DIALOG_CORNER, border: Some((1.0, theme.border)) };
    under.push("dialog/card", card, None, paint);
    bar(&mut under, theme, text, card, title, Bar { back: "Close", opening, browser: false });
    under
}

/// The button of a page of the server that opens it in the system's browser.
pub const OPEN_BROWSER: &str = "view/browser";

/// Whether this system has a browser to hand a page to. A phone or desktop does; a television shows a code instead.
pub const CAN_OPEN_BROWSER: bool = !cfg!(any(target_os = "tvos", vega));

/// Opens an address in the system's browser.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    witty_shell::system::open_link(url).map_err(|error| format!("The browser couldn't be opened: {error}"))
}

/// The bar over a view, with Back and its name, and while it opens, a word in its place. A page of the server has
/// a button that opens it in the system's browser, where there is one.
pub fn screen(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    title: &str,
    opening: bool,
    browser: bool,
) -> Scene {
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    let insets = viewport.insets;
    let ground = Rect::new(0.0, 0.0, viewport.size.0, insets.top + BAR);
    scene.push("bar", ground, None, Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: None });
    let within = Rect::new(
        insets.left,
        insets.top,
        viewport.size.0 - insets.left - insets.right,
        viewport.size.1 - insets.top - insets.bottom,
    );
    bar(&mut scene, theme, text, within, title, Bar { back: "Back", opening, browser });
    scene
}

/// What the bar over a view has.
struct Bar {
    /// What the button that leaves the view says.
    back: &'static str,
    opening: bool,
    browser: bool,
}

/// The bar along the top of `within`, and what is said in the rest of it while the view opens.
fn bar(scene: &mut Scene, theme: &Theme, text: &mut dyn TextMeasure, within: Rect, title: &str, with: Bar) {
    let size = 18.0_f32;
    let button = Rect::new(within.x + 12.0, within.y + 8.0, 96.0, BAR - 16.0);
    let node = scene.push(
        "back",
        button,
        None,
        Paint::Box { fill: Fill::Solid(theme.background), radius: button.h / 2.0, border: Some((1.0, theme.border)) },
    );
    node.focus = Some(Focus { order: 1, group: None });
    node.action = Some(Action::Back);
    node.access = Some(Access::new(Role::Button, with.back));
    scene.default_focus = Some(NodeId::of("back"));
    let style = TextStyle::new(size, theme.text).bold().centered();
    scene.push(
        "back/label",
        Rect::new(button.x, button.y + (button.h - size * 1.3) / 2.0, button.w, size * 1.3),
        None,
        Paint::Text { text: with.back.into(), style },
    );
    let name = TextStyle::new(size, theme.text).bold();
    let left = button.x + button.w + 16.0;
    let mut room = within.x + within.w - left - 12.0;
    if with.browser {
        let words = "Open in browser";
        let wide = text.measure(words, &TextStyle::new(size, theme.text).bold(), 10_000.0).width + 32.0;
        let at = Rect::new(within.x + within.w - 12.0 - wide, within.y + 8.0, wide, BAR - 16.0);
        let node = scene.push(
            OPEN_BROWSER,
            at,
            None,
            Paint::Box { fill: Fill::Solid(theme.background), radius: at.h / 2.0, border: Some((1.0, theme.border)) },
        );
        node.focus = Some(Focus { order: 2, group: None });
        node.action = Some(Action::App(OPEN_BROWSER));
        node.access = Some(Access::new(Role::Button, words));
        let style = TextStyle::new(size, theme.text).bold().centered();
        let label = Rect::new(at.x, at.y + (at.h - size * 1.3) / 2.0, at.w, size * 1.3);
        scene.push("browser/label", label, None, Paint::Text { text: words.into(), style });
        room -= wide + 12.0;
    }
    let width = room.max(1.0);
    let height = text.measure(title, &name, width).height.max(size * 1.3);
    scene
        .push(
            "title",
            Rect::new(left, within.y + (BAR - height) / 2.0, width, height),
            None,
            Paint::Text { text: title.into(), style: name },
        )
        .access = Some(Access::new(Role::Heading, title));
    if with.opening {
        let words = "Opening…";
        let style = TextStyle::new(size, theme.text_secondary).centered();
        let at = Rect::new(within.x, within.y + BAR + (within.h - BAR) / 2.0 - size, within.w, size * 1.6);
        scene.push("opening", at, None, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(Role::Status, words));
    }
}

/// What a page of the server that can't be shown here says: where it is, as a code to scan with a phone, and where a
/// browser is to be had, a button that opens it there.
pub fn handoff(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    url: &str,
    browser: bool,
    said: Option<&str>,
) -> Scene {
    let mut scene = screen(viewport, theme, text, "Open this on another device", false, browser);
    let size = if viewport.tv { 26.0_f32 } else { 18.0 };
    let top = viewport.insets.top + BAR + size;
    let words = if let Some(said) = said {
        said
    } else if viewport.tv {
        "This can't be shown on this screen. Scan the code with your phone to open it there."
    } else {
        "This can't be shown here. Open it in your browser, or scan the code with your phone."
    };
    let style = TextStyle::new(size, theme.text_secondary).centered().lines(3);
    let room = (viewport.size.0 - 48.0).min(size * 36.0);
    let height = text.measure(words, &style, room).height.max(size * 1.3);
    scene
        .push(
            "handoff/words",
            Rect::new((viewport.size.0 - room) / 2.0, top, room, height),
            None,
            Paint::Text { text: words.into(), style },
        )
        .access = Some(Access::new(Role::Text, words));
    let below = top + height + size;
    let side =
        (viewport.size.1 - below - viewport.insets.bottom - size).min(viewport.size.0 - 48.0).clamp(64.0, size * 22.0);
    // A code is dark on light, whatever the look.
    let card = Rect::new((viewport.size.0 - side) / 2.0, below, side, side);
    scene.push(
        "handoff/ground",
        card,
        None,
        Paint::Box { fill: Fill::Solid(witty_scene::Rgba([255, 255, 255, 255])), radius: 8.0, border: None },
    );
    let inner = Rect::new(card.x + side * 0.06, card.y + side * 0.06, side * 0.88, side * 0.88);
    scene.push("handoff/code", inner, None, Paint::Code { text: url.to_owned() }).access =
        Some(Access::new(Role::Image, format!("A code for {url}")));
    scene
}

/// The server's name as a view takes it: accent parts stay the view's own accent, the rest come with their colours
/// worked out in `theme` (a gradient letter by letter).
pub fn server_name(server: &witty_screens::ServerName, theme: &witty_screens::scene::Theme) -> witty_webview::ServerName {
    let mut parts = Vec::new();
    for part in &server.parts {
        let kind = part.color.as_ref().map_or("", |colour| colour.kind.as_str());
        if matches!(kind, "" | "accent") {
            parts.push(witty_webview::ServerPart { text: part.text.clone(), accent: kind == "accent", color: None });
            continue;
        }
        let one = witty_screens::ServerName { parts: vec![part.clone()], ..server.clone() };
        for run in crate::brand::runs(&one, theme) {
            let [r, g, b, _] = run.colour;
            let color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
            parts.push(witty_webview::ServerPart { text: run.text, accent: false, color });
        }
    }
    witty_webview::ServerName { name: server.name.clone(), parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_names_the_view_and_what_it_opens_with() {
        let want = route("/views/wittyphotos/timeline?library=12&dense=true&zoom=2&title=A%20B").unwrap();
        assert_eq!((want.module.as_str(), want.view.as_str()), ("wittyphotos", "timeline"));
        assert_eq!(want.params["library"], 12);
        assert_eq!(want.params["dense"], true);
        assert_eq!(want.params["zoom"], 2);
        assert_eq!(want.params["title"], "A B");
        assert_eq!(route("/views/madeup/shelf").unwrap().params.len(), 0);
        let whole =
            route("/views/madeup/shelf?params=%7B%22item%22%3A7%2C%22deep%22%3A%7B%22a%22%3A%5B1%5D%7D%7D").unwrap();
        assert_eq!((&whole.params["item"], &whole.params["deep"]["a"][0]), (&Value::from(7), &Value::from(1)));
        assert_eq!(route("/views/madeup/shelf?params=7"), None, "params are an object");
        for bad in [
            "/views/",
            "/views/a",
            "/views/a/b/c",
            "/views/a/",
            "/views/a b/c",
            "/view/a.b",
            "/read/",
            "/read/1/2",
            "/library/1",
        ] {
            assert_eq!(route(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_game_opens_where_the_server_plays_games() {
        let game = route("/game/7?resume=1&invite=a%2Db").unwrap();
        assert!(game.game && game.module.is_empty());
        assert_eq!(Value::Object(game.params), serde_json::json!({"item": 7, "resume": 1, "invite": "a-b"}));
        assert_eq!((route("/game/"), route("/game/7/file")), (None, None));
        // A book is the app's own to read, never a view.
        assert_eq!(route("/read/104"), None);
    }

    #[test]
    fn a_number_stays_text_when_it_isnt_one_exactly() {
        assert_eq!(param("007"), Value::from("007"));
        assert_eq!(param("-3"), Value::from(-3));
        assert_eq!(param("1.5"), Value::from("1.5"));
    }

    #[test]
    fn the_apps_look_goes_to_the_view_as_css() {
        let theme = look(&witty_page::app_theme(&witty_screens::scene::Theme::sample()));
        assert!(theme.tokens.surface.starts_with('#') || theme.tokens.surface.starts_with("rgba("));
        assert_eq!(theme.tokens.radius, 6.0);
    }

    #[test]
    fn the_view_fills_what_is_left_under_the_bar() {
        let viewport = Viewport {
            size: (800.0, 600.0),
            scale: 2.0,
            insets: witty_scene::Insets { top: 20.0, right: 0.0, bottom: 10.0, left: 0.0 },
            tv: false,
            comfort: witty_shell::Comfort::default(),
        };
        let at = page_bounds(&viewport);
        assert_eq!((at.x, at.y, at.width, at.height), (0.0, 20.0 + BAR, 800.0, 600.0 - 20.0 - BAR - 10.0));
    }

    #[test]
    fn a_saved_file_never_replaces_one() {
        let folder = std::env::temp_dir().join(format!("witty-views-save-{}", std::process::id()));
        let first = save_file(&folder, "report.csv", b"a").unwrap();
        let second = save_file(&folder, "report.csv", b"b").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&first).unwrap(), b"a");
        assert_eq!(std::fs::read(&second).unwrap(), b"b");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_route_that_takes_the_password_gets_what_was_typed_once_and_nothing_when_nobody_types() {
        let refused = |code: &str| (403, serde_json::json!({"title": "No", "status": 403, "code": code}).to_string());
        let (address, heard) = crate::given::trial::serve(vec![
            refused("WM4062"),
            refused("WM2011"),
            (200, r#"{"done":true}"#.into()),
            refused("WM4062"),
        ]);
        let (tell, asked) = channel();
        let operation = serde_json::json!({"id": "wipe", "method": "POST", "path": "/wipe"});
        let server = Server {
            api: Api::resume(address, "Sam".into(), "a token".to_owned().into()),
            module: "shelf".into(),
            view: "main".into(),
            operations: vec![serde_json::from_value(operation).unwrap()],
            key: PAGE.into(),
            title: "Shelf".into(),
            tell,
            waker: Waker::new(|| {}),
        };
        let params = Map::from_iter([("operation".to_owned(), Value::from("wipe"))]);
        let call = || server.answer(("shelf", "main"), "call", &params);
        std::thread::scope(|scope| {
            let made = scope.spawn(call);
            let Asking::Password { reply, .. } = asked.recv().unwrap().what else { panic!("it asks first") };
            reply.send(Given::new("not-it".into(), "")).unwrap();
            assert!(matches!(asked.recv().unwrap().what, Asking::Wrong(wrong) if !wrong.code));
            assert_eq!(heard.lock().unwrap().len(), 2, "nothing is sent again by itself");
            reply.send(Given::new("made-up".into(), "123456")).unwrap();
            assert!(matches!(asked.recv().unwrap().what, Asking::Over));
            assert!(made.join().unwrap().is_ok());
            // Cancelled: the view hears the refusal, and nothing more was sent.
            let made = scope.spawn(call);
            drop(asked.recv().unwrap());
            assert_eq!(made.join().unwrap().err().unwrap().code, "WM4062");
        });
        let heard = heard.lock().unwrap();
        let of = |at: usize, words: &str| heard[at].contains(words);
        assert_eq!(heard.len(), 4);
        assert!(!of(0, "x-wms-confirm") && !of(3, "x-wms-confirm"));
        assert!(of(1, "x-wms-confirm-password: not-it") && !of(1, "x-wms-confirm-code"));
        assert!(of(2, "x-wms-confirm-password: made-up") && of(2, "x-wms-confirm-code: 123456"));
        assert!(heard.iter().all(|request| request.starts_with("POST /api/v2/modules/shelf/wipe HTTP")));
    }
}
