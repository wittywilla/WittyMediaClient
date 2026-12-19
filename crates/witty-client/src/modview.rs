//! A module's own view in the app: what opens one, the web view it runs in, and the screen that holds it.
//!
//! A module's view is a static web app that runs in the system's web view, in a sandboxed frame, and talks to the app
//! over the view bridge ([`witty_webview`]). Which view opens is the page's to say: a `NativeView` of the page names
//! `<module>.<name>`, a route does (`/view/<module>.<name>`), and a book opens in the reader that reads its format
//! (`/read/<item>`). Apple TV has no web view: it says so, and says where the page can be opened.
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
    Backend, Bounds, Device, Display, Effect, Event, Open, Params, Person, Problem, Reply, Tokens, Wants, WebHost,
};

use crate::api::{Api, ReaderOpen, ViewInfo};

/// The view that fills the page below the bar.
pub const PAGE: &str = "page";
/// The view that goes on in the corner.
pub const CORNER: &str = "corner";
/// A view in a slot of a page is named by this and its place.
pub const SLOT: &str = "slot/";

/// How tall the bar over a view is, in points: Back, and what the view is called.
pub const BAR: f32 = 56.0;

/// What a page says when it can't be shown here: Apple TV, a window with no web view, and the like.
pub const NOT_HERE: &str = "This can only be opened on a phone, tablet or computer. Open it there.";
/// The same, for something that plays.
pub const NOT_PLAYED_HERE: &str = "That can only be played on an iPhone or iPad.";

/// What is to be opened.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub module: String,
    pub view: String,
    pub params: Params,
    /// A book to open in the reader that reads its format: `module` and `view` come from the server.
    pub book: Option<String>,
}

impl Want {
    /// `<module>.<name>`, as a page names a view.
    pub fn of(id: &str, params: Params) -> Option<Self> {
        let (module, view) = id.split_once('.')?;
        let ok =
            |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
        (ok(module) && ok(view)).then(|| Self { module: module.into(), view: view.into(), params, book: None })
    }

    pub fn book(item: &str) -> Self {
        Self { module: String::new(), view: String::new(), params: Params::new(), book: Some(item.to_owned()) }
    }

    pub fn id(&self) -> String {
        format!("{}.{}", self.module, self.view)
    }
}

/// What a route that opens a view says: `/view/<module>.<name>?key=value`, or `/read/<item>`.
pub fn route(to: &str) -> Option<Want> {
    let (path, query) = to.split_once('?').unwrap_or((to, ""));
    if let Some(item) = path.strip_prefix("/read/") {
        return (!item.is_empty() && !item.contains('/')).then(|| Want::book(&decode(item)));
    }
    let id = path.strip_prefix("/view/")?;
    let mut params = Params::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        params.insert(decode(key), param(&decode(value)));
    }
    Want::of(id, params)
}

/// A number or true or false in a route's query is that; anything else is text.
fn param(value: &str) -> Value {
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

fn decode(text: &str) -> String {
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
}

/// What came of opening, and what a view asked of the app.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The view is open.
    Opened {
        key: String,
        title: String,
        keeps_playing: bool,
    },
    /// It couldn't be opened, in words.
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
    /// Its page said it wants to be this tall, which only matters inside a page.
    Resize {
        key: String,
        height: u32,
    },
}

/// A view that is being opened or is open.
struct Live {
    title: String,
    keeps_playing: bool,
    ready: bool,
    /// Asked to go back, and the answer isn't in yet.
    leaving: bool,
    storage: Option<PathBuf>,
}

struct Fetched {
    key: String,
    context: Context,
    want: Want,
    got: Result<(ViewInfo, Option<ReaderOpen>), String>,
}

/// The views of the app.
pub struct Views {
    host: WebHost,
    live: HashMap<String, Live>,
    arrived: Receiver<Fetched>,
    tell: Sender<Fetched>,
    waker: Waker,
}

/// Asks the server on behalf of a view.
struct Server {
    api: Api,
    module: String,
    view: String,
    /// The book a reader is open on: its calls are about it and no other.
    item: Option<String>,
}

impl Backend for Server {
    fn file(&self, module: &str, view: &str, path: &str) -> Result<Vec<u8>, Problem> {
        if module != self.module || view != self.view {
            return Err(Problem::new(404, "WM5002", "No such file."));
        }
        self.api.view_file(module, view, path)
    }

    fn ask(&self, open: &Open, method: &str, params: &Map<String, Value>) -> Result<Reply, Problem> {
        self.api.view_bridge(&open.module, &open.view, method, params, self.item.as_deref())
    }
}

impl Views {
    pub fn new(waker: &Waker) -> Self {
        let (tell, arrived) = channel();
        let wake = waker.clone();
        Self {
            host: WebHost::new(Arc::new(move || wake.wake())),
            live: HashMap::new(),
            arrived,
            tell,
            waker: waker.clone(),
        }
    }

    /// The app's window is there.
    pub fn attach(&mut self, window: RawWindowHandle) {
        self.host.attach(window);
    }

    /// Whether this device can show a module's view in the window it has.
    pub fn available(&self) -> bool {
        self.host.available()
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.live.contains_key(key)
    }

    /// Whether anything is open or being opened.
    pub fn any(&self) -> bool {
        !self.live.is_empty()
    }

    /// The names of the views that are open or being opened, with this prefix.
    pub fn keys(&self, prefix: &str) -> Vec<String> {
        self.live.keys().filter(|key| key.starts_with(prefix)).cloned().collect()
    }

    /// Opens a view under a name. Asks the server which view it is and what it may load, on a thread of its own, and
    /// opens it when that comes; [`Views::pump`] says how it went. A name that is open is closed first.
    pub fn open(&mut self, key: &str, want: Want, context: Context) {
        self.close(key);
        let storage = context.folder.as_deref().map(|folder| storage_path(folder, &context, &want));
        self.live.insert(
            key.to_owned(),
            Live { title: String::new(), keeps_playing: false, ready: false, leaving: false, storage },
        );
        let (tell, waker, key) = (self.tell.clone(), self.waker.clone(), key.to_owned());
        let spawned = std::thread::Builder::new().name("witty-view-open".into()).spawn(move || {
            let got = fetch(&context.api, &want);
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
    ) -> Result<(), String> {
        self.close(key);
        self.host.open_page(key, server, path, bearer, background)?;
        self.live.insert(
            key.to_owned(),
            Live { title: String::new(), keeps_playing: false, ready: true, leaving: false, storage: None },
        );
        Ok(())
    }

    /// Where a view goes, in points from the window's top left corner; none hides it.
    pub fn place(&mut self, key: &str, at: Option<Bounds>) {
        self.host.place(key, at);
    }

    pub fn close(&mut self, key: &str) {
        self.live.remove(key);
        self.host.close(key);
    }

    pub fn close_all(&mut self) {
        self.live.clear();
        self.host.close_all();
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

    pub fn control(&mut self, key: &str, what: witty_webview::Control, now: Instant) {
        self.host.control(key, what, now);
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
        for (key, event) in self.host.pump(now) {
            self.heard(key, event, context, now, &mut outcomes);
        }
        outcomes
    }

    fn opened(&mut self, fetched: Fetched, outcomes: &mut Vec<Outcome>) {
        let Fetched { key, context, want, got } = fetched;
        let (info, book) = match got {
            Ok(got) => got,
            Err(words) => {
                self.live.remove(&key);
                outcomes.push(Outcome::Failed { key, words });
                return;
            }
        };
        let (module, view, mut params, item) = match &book {
            Some(book) => {
                let item = book.params.get("item").and_then(Value::as_str).map(str::to_owned);
                (book.module.clone(), book.view.clone(), book.params.clone(), item)
            }
            None => (want.module.clone(), want.view.clone(), want.params.clone(), None),
        };
        if book.is_none() {
            // A page may not give a view what only the host knows of a book.
            params.remove("item");
        }
        let stored = self.live.get(&key).and_then(|live| live.storage.as_deref()).map(read_storage).unwrap_or_default();
        let open = Open {
            module: module.clone(),
            view: view.clone(),
            person: context.person.clone(),
            device: context.device,
            platform: platform().into(),
            locale: "en-GB".into(),
            params,
            theme: context.theme.clone(),
            stored,
            server: witty_webview::serve::server_origin(context.api.server()).unwrap_or_default(),
            images: info.images.clone(),
            reader: info.reader || book.is_some(),
            display: if info.display == "dialog" { Display::Dialog } else { Display::Page },
        };
        let backend = Arc::new(Server { api: context.api.clone(), module, view, item });
        match self.host.open(&key, open, backend) {
            Ok(()) => {
                if let Some(live) = self.live.get_mut(&key) {
                    live.title = info.title.clone();
                    live.keeps_playing = info.keeps_playing;
                }
                outcomes.push(Outcome::Opened { key, title: info.title, keeps_playing: info.keeps_playing });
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
            Event::Keep(map) => {
                if let Some(path) = self.live.get(&key).and_then(|live| live.storage.clone()) {
                    write_storage(&path, &map);
                }
            }
            Event::Do(effect) => self.effect(key, effect, outcomes),
            Event::Ask { id, wants } => {
                let answer = self.wanted(wants, context);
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

    /// What the app answers a view that asks it something. This app has no device picker and no logo chooser yet, and
    /// says so as the contract allows: nothing chosen. A file goes to the person's downloads.
    fn wanted(&mut self, wants: Wants, context: &Context) -> Result<Reply, Problem> {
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

/// Asks which view it is, and for a book which view reads it.
fn fetch(api: &Api, want: &Want) -> Result<(ViewInfo, Option<ReaderOpen>), String> {
    match &want.book {
        Some(item) => {
            let book = api.book_reader(item)?;
            let info = api.module_view(&book.module, &book.view)?;
            Ok((info, Some(book)))
        }
        None => Ok((api.module_view(&want.module, &want.view)?, None)),
    }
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
            radius: 6.0,
            font: "system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif".into(),
        },
    }
}

/// Where what a view keeps on this device is: one file for each server, person, module and view.
fn storage_path(folder: &Path, context: &Context, want: &Want) -> PathBuf {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    context.api.server().hash(&mut hasher);
    context.person.id.hash(&mut hasher);
    // A book's reader is only known once the server says.
    let name = if want.book.is_some() { "reader".to_owned() } else { want.id() };
    folder.join("views").join(format!("{:016x}-{name}.json", hasher.finish()))
}

fn read_storage(path: &Path) -> Map<String, Value> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| if let Value::Object(map) = value { Some(map) } else { None })
        .unwrap_or_default()
}

fn write_storage(path: &Path, map: &Map<String, Value>) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(text) = serde_json::to_vec(map) else { return };
    let temporary = path.with_extension("tmp");
    if std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, path)).is_err() {
        log::warn!("What a view keeps couldn't be written.");
    }
}

/// Where a file a view made goes: the person's downloads folder, or the app's own where the system has none.
fn save_folder(app_folder: Option<&Path>) -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let downloads = home.map(|home| home.join("Downloads")).filter(|folder| folder.is_dir());
    downloads.or_else(|| app_folder.map(|folder| folder.join("saved")))
}

/// Puts a file a view made in a folder under its name, and never over a file that is there.
fn save_file(folder: &Path, name: &str, data: &[u8]) -> std::io::Result<PathBuf> {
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

/// The bar over a view, with Back and its name, and while it opens, a word in its place.
pub fn screen(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, title: &str, opening: bool) -> Scene {
    let mut scene = Scene::new("WittyMediaClient", viewport.size, theme);
    let insets = viewport.insets;
    let size = 18.0_f32;
    let bar = Rect::new(0.0, 0.0, viewport.size.0, insets.top + BAR);
    scene.push("bar", bar, None, Paint::Box { fill: Fill::Solid(theme.card), radius: 0.0, border: None });
    let button = Rect::new(insets.left + 12.0, insets.top + 8.0, 96.0, BAR - 16.0);
    let node = scene.push(
        "back",
        button,
        None,
        Paint::Box { fill: Fill::Solid(theme.background), radius: button.h / 2.0, border: Some((1.0, theme.border)) },
    );
    node.focus = Some(Focus { order: 1, group: None });
    node.action = Some(Action::Back);
    node.access = Some(Access::new(Role::Button, "Back"));
    scene.default_focus = Some(NodeId::of("back"));
    let style = TextStyle::new(size, theme.text).bold().centered();
    scene.push(
        "back/label",
        Rect::new(button.x, button.y + (button.h - size * 1.3) / 2.0, button.w, size * 1.3),
        None,
        Paint::Text { text: "Back".into(), style },
    );
    let name = TextStyle::new(size, theme.text).bold();
    let left = button.x + button.w + 16.0;
    let width = (viewport.size.0 - left - insets.right - 12.0).max(1.0);
    let height = text.measure(title, &name, width).height.max(size * 1.3);
    scene
        .push(
            "title",
            Rect::new(left, insets.top + (BAR - height) / 2.0, width, height),
            None,
            Paint::Text { text: title.into(), style: name },
        )
        .access = Some(Access::new(Role::Heading, title));
    if opening {
        let words = "Opening…";
        let style = TextStyle::new(size, theme.text_secondary).centered();
        let at = Rect::new(0.0, bar.h + (viewport.size.1 - bar.h) / 2.0 - size, viewport.size.0, size * 1.6);
        scene.push("opening", at, None, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(Role::Status, words));
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_names_the_view_and_what_it_opens_with() {
        let want = route("/view/wittyphotos.timeline?library=12&dense=true&zoom=2&title=A%20B").unwrap();
        assert_eq!((want.module.as_str(), want.view.as_str()), ("wittyphotos", "timeline"));
        assert_eq!(want.params["library"], 12);
        assert_eq!(want.params["dense"], true);
        assert_eq!(want.params["zoom"], 2);
        assert_eq!(want.params["title"], "A B");
        assert_eq!(route("/view/madeup.shelf").unwrap().params.len(), 0);
        for bad in
            ["/view/", "/view/nodot", "/view/a.b.c", "/view/a./x", "/view/a b.c", "/read/", "/read/1/2", "/library/1"]
        {
            assert_eq!(route(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_book_opens_in_the_reader_the_server_names() {
        let want = route("/read/104").unwrap();
        assert_eq!(want.book.as_deref(), Some("104"));
        assert_eq!(route("/read/a%20b").unwrap().book.as_deref(), Some("a b"));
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
}
