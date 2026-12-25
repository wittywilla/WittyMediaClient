//! The games module's calls, over the client's own connection to the server.

use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use bytes::Bytes;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use url::{Host, Url};
use witty_client_api::types::LimitFeature;
use witty_game::{Address, Loss, Way};
use witty_webview::session::Reply;

use super::wire::{Controls, Item, Layout, Preparing, Save, Session, Table, Values, Want};
use super::words::Problem;
use crate::address::{Plain, plain_http};
use crate::api::games::Refused;
use crate::api::{Api, Operation, encode};

const USUAL: Duration = Duration::from_secs(20);
/// A game may take this long to start: its file is read, and its console with it.
const STARTING: Duration = Duration::from_secs(90);
/// How often the file is asked after while it is unpacked, and for how long at the most without a change.
const ASK: Duration = Duration::from_secs(1);
const STUCK: Duration = Duration::from_secs(300);
/// The module's name for its stream's route.
const SOCKET: &str = "openPlayStreamSocket";
/// What the module's own view is offered for, which says who plays games.
const KIND: &str = "game";

/// How the game may come, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// WebRTC.
    Direct,
    /// H.264 over a WebSocket.
    Socket,
    /// A JPEG for every picture over a WebSocket.
    Pictures,
}

impl Line {
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Direct => Some(Self::Socket),
            Self::Socket => Some(Self::Pictures),
            Self::Pictures => None,
        }
    }

    /// How long the first picture may take.
    pub fn patience(self) -> Duration {
        Duration::from_secs(if self == Self::Direct { 8 } else { 12 })
    }
}

/// What this device can show, for the hello.
#[derive(Clone, Debug, Default)]
pub struct Showing {
    pub width: u32,
    pub height: u32,
    pub latency: String,
    pub ports: Vec<u8>,
}

/// Everything a game needs to be played here.
pub struct Begun {
    pub link: Link,
    pub item: Item,
    pub session: Session,
    pub controls: Controls,
    pub values: Values,
    /// The seat in another person's game, from 1; `None` is this person's own game.
    pub seat: Option<i64>,
}

/// How starting goes, as it goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub words: String,
    /// How much of it is done, when that is known.
    pub share: Option<f32>,
}

impl Step {
    pub fn new(words: impl Into<String>) -> Self {
        Self { words: words.into(), share: None }
    }
}

/// Someone this person plays with, who can be asked into the game.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Friend {
    pub id: i64,
    pub name: String,
    /// `playing`, `online`, `away` or `offline`.
    pub state: String,
}

#[derive(Clone)]
pub struct Link {
    api: Api,
    module: String,
    view: String,
    operations: Vec<Operation>,
    base: String,
    device: &'static str,
}

/// Whether this profile may play. What it may do has to be known: an answer that doesn't come, or can't be read, is no.
pub fn may_play(off: Result<Option<&[LimitFeature]>, &str>) -> Result<(), Problem> {
    match off {
        Ok(off) if off.unwrap_or_default().contains(&LimitFeature::Games) => Err(Problem::off()),
        Ok(_) => Ok(()),
        Err(words) => Err(Problem::new(
            "Can’t check whether this profile may play games",
            format!("{words} Games stay off until that is known."),
        )
        .again()),
    }
}

impl Link {
    /// Finds who plays games on this server, whether this profile may, and starts the game or takes the seat in one. It
    /// takes as long as it takes: `step` says how it goes, and answers whether anyone still waits.
    pub fn begin(api: Api, want: &Want, device: &'static str, step: &dyn Fn(Step) -> bool) -> Result<Begun, Problem> {
        step(Step::new("Getting the game ready…"));
        match api.limits() {
            Ok(limits) => may_play(Ok(limits.off.as_deref()))?,
            Err(failed) => may_play(Err(&failed.words))?,
        }
        let link = Self::player(api, device)?;
        let admin = link.api.admin();
        // A typed code says which game it is, which may not be the one that was on the screen.
        let coded = match &want.code {
            Some(code) => {
                let body = Some(json!({"code": code}));
                Some(link.joined("/play/join", body).map_err(|no| Problem::of(&no, admin, ""))?)
            }
            None => None,
        };
        let id = coded.as_ref().and_then(|(_, _, item)| item.clone()).unwrap_or_else(|| want.item.clone());
        let item: Item = link.get(&format!("/games/{}", encode(&id))).map_err(|no| Problem::of(&no, admin, ""))?;
        let console = if item.console_name.is_empty() { item.console.clone() } else { item.console_name.clone() };
        let refused = |no: Refused| {
            let mut problem = Problem::of(&no, admin, &console);
            // The page that installs the very core that is missing.
            if problem.settings && no.body.get("needCore").and_then(Value::as_bool) == Some(true) {
                problem.page = Some(link.core_page(&item.console, &console));
            }
            problem
        };
        // How the game is held is asked for first: the settings say how the sound is to start.
        let values = link.values(&item.console, &id).unwrap_or_default();
        let (session, seat) = match (&want.invite, &want.join) {
            _ if coded.is_some() => {
                let (sid, seat, _) = coded.unwrap_or_default();
                (link.session(&sid).map_err(refused)?, seat)
            }
            (Some(invite), _) => {
                let path = format!("/games/online/invites/{}/accept", encode(invite));
                let (sid, seat, _) = link.joined(&path, None).map_err(refused)?;
                (link.session(&sid).map_err(refused)?, seat)
            }
            (None, Some(room)) => {
                let (sid, seat, _) = link.joined("/play/join", Some(json!({"room": room}))).map_err(refused)?;
                (link.session(&sid).map_err(refused)?, seat)
            }
            (None, None) => (link.start(want, step).map_err(refused)?, None),
        };
        // Whoever left meanwhile doesn't keep a seat.
        if seat.is_some() && !step(Step::new("Connecting to this device…")) {
            _ = link.leave_seat(&session.id);
        }
        let controls = link.controls(&item.console, &id).map_err(refused)?;
        Ok(Begun { link, item, session, controls, values, seat })
    }

    /// Finds the module that plays games.
    fn player(api: Api, device: &'static str) -> Result<Self, Problem> {
        let unreachable = |words: String| Problem::new("Can’t reach the server", words).again();
        let (module, view) = api.player_of(KIND).map_err(unreachable)?.ok_or_else(|| {
            Problem::new("Nothing plays games on this server", "The games module isn’t installed or isn’t running.")
        })?;
        let operations = api.module_view(&module, &view).map_err(unreachable)?.operations;
        let base = format!("/api/v2/modules/{}", encode(&module));
        Ok(Self { api, module, view, operations, base, device })
    }

    fn at(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn ask<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        limit: Duration,
    ) -> Result<T, Refused> {
        let bytes = self.api.games_call(limit, method, &self.at(path), body)?;
        // Some answer nothing, which is fine where nothing is wanted.
        let bytes = if bytes.is_empty() { Bytes::from_static(b"null") } else { bytes };
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("The games module's answer to {method} {path}: {error}");
            let words = "The games module’s answer can’t be read. The module or this app may need an update.";
            Refused { status: 200, words: words.into(), body: Value::Null }
        })
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Refused> {
        self.ask("GET", path, None, USUAL)
    }

    fn session(&self, sid: &str) -> Result<Session, Refused> {
        self.get(&format!("/play/{}?client=native", encode(sid)))
    }

    /// Has the file got ready, and starts the game.
    fn start(&self, want: &Want, step: &dyn Fn(Step) -> bool) -> Result<Session, Refused> {
        let prepare = format!("/games/{}/prepare", encode(&want.item));
        let left = || Refused { status: 0, words: String::new(), body: Value::Null };
        let (mut last, mut since) = (Preparing::default(), Instant::now());
        loop {
            let now: Preparing = self.ask("POST", &prepare, Some(&json!({})), USUAL)?;
            let share = (now.total > 0.0).then(|| (now.done / now.total).clamp(0.0, 1.0) as f32);
            let words = match now.state.as_str() {
                "waiting" => "Waiting for another game to finish unpacking…".to_owned(),
                "unpacking" => match share {
                    Some(share) => format!("Unpacking the game… {}%", (share * 100.0).floor()),
                    None => "Unpacking the game…".to_owned(),
                },
                "reading" => "Reading the game…".to_owned(),
                _ => break,
            };
            if !step(Step { words, share }) {
                return Err(left());
            }
            if now.state != last.state || now.done > last.done {
                (last, since) = (now, Instant::now());
            } else if since.elapsed() > STUCK {
                let words = "The server stopped getting this game ready.".to_owned();
                return Err(Refused { status: 503, words, body: Value::Null });
            }
            std::thread::sleep(ASK);
        }
        if !step(Step::new("Starting the console…")) {
            return Err(left());
        }
        let resume = want.resume && want.slot.is_none();
        let body = json!({"resume": resume, "safeMode": want.safe, "client": "native", "device": self.device});
        let session: Session =
            self.ask("POST", &format!("/games/{}/play", encode(&want.item)), Some(&body), STARTING)?;
        // Whoever left while it started doesn't leave a game running.
        if !step(Step::new("Connecting to this device…")) {
            _ = self.stop(&session.id, false);
            return Err(left());
        }
        if let Some(slot) = want.slot {
            self.act(&session.id, &json!({"type": "load", "slot": slot}))?;
        }
        Ok(session)
    }

    pub fn values(&self, console: &str, item: &str) -> Result<Values, Refused> {
        let answer: Value = self.get(&format!("/games/settings?console={}&item={}", encode(console), encode(item)))?;
        Ok(Values::read(&answer))
    }

    /// Changes one of this person's settings, for every game.
    pub fn set_value(&self, key: &str, to: Value) -> Result<(), Refused> {
        let body = json!({"level": "person", "settings": {key: to}});
        self.ask::<Value>("PUT", "/games/settings", Some(&body), USUAL).map(drop)
    }

    pub fn controls(&self, console: &str, item: &str) -> Result<Controls, Refused> {
        self.get(&format!("/consoles/{}/controls?device={}&game={}", encode(console), self.device, encode(item)))
    }

    /// Keeps a person's arrangement for one shape of device.
    pub fn keep_layout(&self, console: &str, shape: &str, layout: &Value) -> Result<(), Refused> {
        let body = json!({"kind": "layout", "key": shape, "data": layout});
        let path = format!("/consoles/{}/controls?device={}", encode(console), self.device);
        self.ask::<Value>("PUT", &path, Some(&body), USUAL).map(drop)
    }

    /// The game's own save, as its cartridge or memory card holds it.
    pub fn card(&self, item: &str) -> Result<Vec<u8>, Refused> {
        let path = self.at(&format!("/games/{}/battery", encode(item)));
        self.api.games_call(STARTING, "GET", &path, None).map(|bytes| bytes.to_vec())
    }

    /// Puts a file in place of the game's own save.
    pub fn put_card(&self, item: &str, file: Vec<u8>) -> Result<(), String> {
        self.api.games_put_file(&self.at(&format!("/games/{}/battery", encode(item))), file)
    }

    /// Keeps where the drawn pad's parts are on this kind of device, or with `None` puts them back.
    pub fn keep_touch(&self, console: &str, portrait: bool, layout: Option<&Layout>) -> Result<(), Refused> {
        let orientation = if portrait { "portrait" } else { "landscape" };
        let body = json!({"kind": "touch", "key": self.device, "orientation": orientation, "data": layout});
        let path = format!("/consoles/{}/controls?device={}", encode(console), self.device);
        self.ask::<Value>("PUT", &path, Some(&body), USUAL).map(drop)
    }

    pub fn act(&self, sid: &str, action: &Value) -> Result<Value, Refused> {
        self.ask("POST", &format!("/play/{}/action", encode(sid)), Some(action), USUAL)
    }

    /// Ends the game. `save` keeps where it is; what the game itself saved is kept either way.
    pub fn stop(&self, sid: &str, save: bool) -> Result<(), Refused> {
        let how = if save { "" } else { "?save=false" };
        self.ask::<Value>("DELETE", &format!("/play/{}{how}", encode(sid)), None, STARTING).map(drop)
    }

    /// Keeps the picture as it is now in the person's Memories.
    pub fn screenshot(&self, sid: &str) -> Result<(), Refused> {
        self.api.games_call(USUAL, "POST", &self.at(&format!("/play/{}/screenshot", encode(sid))), None).map(drop)
    }

    pub fn saves(&self, item: &str) -> Result<Vec<Save>, Refused> {
        let answer: Value = self.get(&format!("/games/{}/saves", encode(item)))?;
        let list = if answer.is_array() { answer } else { answer.get("saves").cloned().unwrap_or(json!([])) };
        let mut saves: Vec<Save> = serde_json::from_value(list).unwrap_or_default();
        saves.sort_by_key(|save| std::cmp::Reverse(save.updated_at));
        Ok(saves)
    }

    /// The address of a save's picture, which the app fetches as it does every picture of the server.
    pub fn thumb(&self, item: &str, save: &Save) -> String {
        self.at(&format!("/games/{}/saves/{}/thumb?at={}", encode(item), save.slot, save.updated_at))
    }

    pub fn background(&self, version: i64) -> String {
        self.at(&format!("/game-background/image?v={version}"))
    }

    /// One of this person's own pictures to set round a game.
    pub fn bezel(&self, number: i64) -> String {
        self.at(&format!("/game-bezels/{number}"))
    }

    pub fn name_save(&self, item: &str, slot: i64, name: &str) -> Result<(), Refused> {
        let body = json!({"name": name});
        self.ask::<Value>("PATCH", &format!("/games/{}/saves/{slot}", encode(item)), Some(&body), USUAL).map(drop)
    }

    pub fn delete_save(&self, item: &str, slot: i64) -> Result<(), Refused> {
        self.ask::<Value>("DELETE", &format!("/games/{}/saves/{slot}", encode(item)), None, USUAL).map(drop)
    }

    pub fn table(&self, sid: &str) -> Result<Table, Refused> {
        self.get(&format!("/play/{}/seats", encode(sid)))
    }

    /// Makes a code that lets others into this game.
    pub fn invite(&self, sid: &str) -> Result<String, Refused> {
        let answer: Value = self.ask("POST", &format!("/play/{}/invite", encode(sid)), None, USUAL)?;
        Ok(answer.get("code").and_then(Value::as_str).unwrap_or_default().to_owned())
    }

    pub fn friends(&self) -> Result<Vec<Friend>, Refused> {
        let answer: Value = self.get("/games/online/friends")?;
        let list = if answer.is_array() { answer } else { answer.get("friends").cloned().unwrap_or(json!([])) };
        Ok(serde_json::from_value(list).unwrap_or_default())
    }

    pub fn ask_friend(&self, id: i64) -> Result<(), Refused> {
        self.ask::<Value>("POST", &format!("/games/online/friends/{id}/invite"), Some(&json!({})), USUAL).map(drop)
    }

    /// The module's page where a console's core is installed.
    pub fn core_page(&self, console: &str, name: &str) -> String {
        format!("/page/{}-store-console?item={}&name={}", self.module, encode(console), encode(name))
    }

    /// The module's own pages for games, at one of their tabs.
    pub fn online(&self, tab: &str) -> String {
        format!("/page/{}-online?tab={tab}", self.module)
    }

    /// Takes someone out of the game, by the number of their account.
    pub fn free_seat(&self, sid: &str, user: i64) -> Result<(), Refused> {
        self.ask::<Value>("DELETE", &format!("/play/{}/seats/{user}", encode(sid)), None, USUAL).map(drop)
    }

    /// Takes a seat in another's game: the session, the seat (`-1` watches; `None` is this person's own game), and the
    /// game it is, where the module says.
    fn joined(&self, path: &str, body: Option<Value>) -> Result<(String, Option<i64>, Option<String>), Refused> {
        let answer: Value = self.ask("POST", path, body.as_ref(), USUAL).map_err(|no| {
            // An older module doesn't have this.
            if no.words.is_empty() && matches!(no.status, 400 | 404 | 405) {
                let words = "Joining from this app isn’t offered by this server, or the game has ended.".into();
                return Refused { words, ..no };
            }
            no
        })?;
        let sid = answer.get("sid").and_then(Value::as_str).unwrap_or_default().to_owned();
        let yours = answer.get("yours").and_then(Value::as_bool) == Some(true);
        let seat = answer.get("seat").and_then(Value::as_i64).unwrap_or(-1);
        let item = answer.get("itemId").and_then(Value::as_i64).map(|item| item.to_string());
        Ok((sid, (!yours).then_some(seat), item))
    }

    /// Gives up this person's own seat: the other's game goes on. Without one there is nothing to give up.
    pub fn leave_seat(&self, sid: &str) -> Result<(), Refused> {
        let path = format!("/play/{}/seats/me", encode(sid));
        match self.ask::<Value>("DELETE", &path, None, USUAL) {
            Err(no) if no.status != 404 => Err(no),
            _ => Ok(()),
        }
    }

    /// Starts the game in a standalone emulator, whose picture is streamed as a console's is.
    pub fn emulator(api: Api, item: &str, emulator: &str, step: &dyn Fn(Step) -> bool) -> Result<Emulated, Problem> {
        match api.limits() {
            Ok(limits) => may_play(Ok(limits.off.as_deref()))?,
            Err(failed) => may_play(Err(&failed.words))?,
        }
        let link = Self::player(api, "desktop")?;
        let admin = link.api.admin();
        if !step(Step::new("Starting the emulator…")) {
            return Err(Problem::new("Canceled", ""));
        }
        let path = format!("/games/{}/play/emulator", encode(item));
        let body = json!({"emulator": emulator, "device": crate::device::name()});
        let answer: EmulatorSession =
            link.ask("POST", &path, Some(&body), STARTING).map_err(|no| Problem::of(&no, admin, ""))?;
        let emulated = Emulated { link, session: answer };
        if emulated.session.connect.is_empty() && emulated.session.socket.is_empty() {
            _ = emulated.stop();
            let words = "This emulator shows only as a desktop, which the app’s own screen can’t.";
            return Err(Problem::new("Can’t be played here", words));
        }
        if !step(Step::new("Connecting to this device…")) {
            _ = emulated.stop();
            return Err(Problem::new("Canceled", ""));
        }
        Ok(emulated)
    }

    fn hello(&self, line: Line, showing: &Showing) -> Value {
        json!({
            "type": "hello",
            "v": 2,
            "app": "WittyMediaClient",
            "device": format!("app-{}", self.device),
            "name": crate::device::name().chars().take(40).collect::<String>(),
            "watch": true,
            "video": [if line == Line::Pictures { "jpeg" } else { "h264" }],
            "audio": ["opus", "pcm"],
            "seats": showing.ports,
            "display": {"width": showing.width, "height": showing.height},
            "latency": if showing.latency.is_empty() { "auto" } else { showing.latency.as_str() },
        })
    }

    /// Makes ready to connect: finds the server, and has the socket's address signed.
    pub fn way(&self, sid: &str, line: Line, showing: &Showing) -> Result<Way, Loss> {
        let hello = self.hello(line, showing);
        if line == Line::Direct {
            let (_, at) = found(self.api.server())?;
            let server = *at.first().ok_or_else(|| Loss::Unreachable("The server has no address.".into()))?;
            let (link, path) = (self.clone(), format!("/play/{}/stream", encode(sid)));
            let exchange = move |offer: String| {
                let body = json!({"hello": hello, "sdp": offer});
                let answer: Value = link.ask("POST", &path, Some(&body), USUAL).map_err(lost)?;
                let sdp = answer.get("sdp").and_then(Value::as_str).unwrap_or_default().to_owned();
                Ok((answer.get("stream").cloned().unwrap_or_default(), sdp))
            };
            return Ok(Way::Rtc { server, exchange: Box::new(exchange) });
        }
        self.socket(sid, SOCKET, hello)
    }

    /// The WebSocket of a stream, signed, by the way the server is reached now.
    fn socket(&self, sid: &str, operation: &str, hello: Value) -> Result<Way, Loss> {
        let params = json!({"operationId": operation, "path": {"sid": sid}});
        let signed = self
            .api
            .view_ask(
                &self.module,
                &self.view,
                &self.operations,
                "socket",
                params.as_object().unwrap_or(&Default::default()),
                None,
            )
            .map_err(|problem| Loss::Refused(problem.status as u16, problem.title.clone()))?;
        let Reply::Json(signed) = signed else { return Err(Loss::Unreachable("The address can’t be read.".into())) };
        let mut url = signed.get("url").and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut header = None;
        // From away the socket goes through the connection this app keeps to the server.
        if let Some((near, secret)) = witty_player::way::through(&url.replacen("ws", "http", 1)) {
            url = near.replacen("http", "ws", 1);
            header = Some((witty_player::way::SECRET, secret));
        }
        let (host, at) = found(&url)?;
        Ok(Way::Socket { address: Address { url, host, at, header }, hello })
    }
}

/// A game in a standalone emulator: what starts and ends it, and how its stream is reached.
#[derive(Clone)]
pub struct Emulated {
    link: Link,
    pub session: EmulatorSession,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct EmulatorSession {
    pub id: String,
    pub name: String,
    /// Paths from the server's root.
    pub connect: String,
    pub socket: String,
    pub stop: String,
    pub pause: String,
    pub resume: String,
    pub width: u32,
    pub height: u32,
    pub notices: Vec<String>,
}

impl Emulated {
    pub fn way(&self, line: Line, showing: &Showing) -> Result<Way, Loss> {
        let hello = self.link.hello(line, showing);
        if line == Line::Direct && !self.session.connect.is_empty() {
            let (_, at) = found(self.link.api.server())?;
            let server = *at.first().ok_or_else(|| Loss::Unreachable("The server has no address.".into()))?;
            let (api, path) = (self.link.api.clone(), self.session.connect.clone());
            let exchange = move |offer: String| {
                let body = json!({"hello": hello, "offer": offer});
                let bytes = api.games_call(USUAL, "POST", &path, Some(&body)).map_err(lost)?;
                let answer: Value = serde_json::from_slice(&bytes).unwrap_or_default();
                let sdp = answer.get("sdp").and_then(Value::as_str).unwrap_or_default().to_owned();
                Ok((answer.get("stream").cloned().unwrap_or_default(), sdp))
            };
            return Ok(Way::Rtc { server, exchange: Box::new(exchange) });
        }
        self.link.socket(&self.session.id, "openDockerSessionSocket", hello)
    }

    fn tell(&self, method: &str, path: &str) -> Result<(), Refused> {
        let body = (method == "POST").then(|| json!({}));
        self.link.api.games_call(STARTING, method, path, body.as_ref()).map(drop)
    }

    pub fn stop(&self) -> Result<(), Refused> {
        self.tell("DELETE", &self.session.stop)
    }

    pub fn pause(&self, on: bool) -> Result<(), Refused> {
        self.tell("POST", if on { &self.session.pause } else { &self.session.resume })
    }
}

pub(super) fn lost(refused: Refused) -> Loss {
    match refused.status {
        0 => Loss::Unreachable(refused.words),
        404 | 410 => Loss::Gone,
        status => Loss::Refused(status, refused.words),
    }
}

/// Where an address leads. What isn't encrypted only goes to the home network, by the same rule as every other call.
pub(super) fn found(url: &str) -> Result<(String, Vec<SocketAddr>), Loss> {
    let no = |words: String| Loss::Unreachable(words);
    let url = Url::parse(url).map_err(|error| no(error.to_string()))?;
    let host = url.host().ok_or_else(|| no("The address names no server.".into()))?;
    let safe = matches!(url.scheme(), "https" | "wss");
    let port = url.port().unwrap_or(if safe { 443 } else { 80 });
    let name = host.to_string();
    let bare = name.trim_start_matches('[').trim_end_matches(']').to_owned();
    let mut at: Vec<SocketAddr> =
        (bare.as_str(), port).to_socket_addrs().map_err(|error| no(error.to_string()))?.collect();
    if !safe {
        let host = match &host {
            Host::Domain(name) => Host::Domain(*name),
            Host::Ipv4(at) => Host::Ipv4(*at),
            Host::Ipv6(at) => Host::Ipv6(*at),
        };
        at.retain(|at| plain_http(&host, Some(at.ip())) == Plain::Allowed);
    }
    if at.is_empty() { Err(no("The address leads out of the home network.".into())) } else { Ok((bare, at)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_off_unless_the_limits_say_otherwise() {
        assert_eq!(may_play(Ok(Some(&[LimitFeature::Downloads, LimitFeature::Games]))), Err(Problem::off()));
        assert!(may_play(Ok(Some(&[LimitFeature::Downloads]))).is_ok());
        assert!(may_play(Ok(None)).is_ok());
        // Not knowing is no.
        let unknown = may_play(Err("The server didn't answer.")).unwrap_err();
        assert!(unknown.body.contains("stay off") && !unknown.defaults);
    }

    #[test]
    fn a_plain_socket_only_goes_home() {
        assert!(found("ws://192.168.1.20:9000/x").is_ok_and(|(_, at)| at.len() == 1));
        assert!(found("ws://203.0.113.9/x").is_err());
        assert!(found("wss://203.0.113.9/x").is_ok_and(|(host, at)| host == "203.0.113.9" && at[0].port() == 443));
    }

    #[test]
    fn each_way_gives_way_to_the_next() {
        assert_eq!(Line::Direct.next(), Some(Line::Socket));
        assert_eq!(Line::Socket.next().and_then(Line::next), None);
    }
}
