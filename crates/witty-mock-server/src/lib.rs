//! Answers enough of the client API for tests: capabilities, signing in, Home, pictures, and a film that is a test
//! pattern. Every title is made up, and nothing is read from or sent to anywhere else.

use std::io::{Cursor, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub const NAME: &str = "Sam";
pub const PASSWORD: &str = "made-up-password";
const TOKEN: &str = "made-up-token";
const STREAM: &str = "made-up-stream";
/// A real server's line is every 30 seconds. Tests needn't wait that long.
const KEEP_ALIVE: Duration = Duration::from_secs(5);

/// What the made-up server is doing that tests may change.
#[derive(Default)]
struct State {
    /// A way into each open live stream: an event to send, or `None` to close it.
    streams: Mutex<Vec<Sender<Option<String>>>>,
    next_event: AtomicU64,
    /// Once set, the token isn't taken any more.
    revoked: AtomicBool,
    /// What `Last-Event-ID` said at each connection to the live stream.
    resumed: Mutex<Vec<Option<String>>>,
}

const PAGES: [(&str, &str); 3] = [
    ("tv", include_str!("../fixtures/home-tv-hd.json")),
    ("phone", include_str!("../fixtures/home-phone.json")),
    ("desktop", include_str!("../fixtures/home-desktop.json")),
];

/// A server that runs until it's dropped.
pub struct Mock {
    server: Arc<Server>,
    address: SocketAddr,
    seen: Arc<Mutex<Vec<String>>>,
    state: Arc<State>,
}

impl Mock {
    /// `film` is an MP4 to play for every title. Without one, playing answers 404.
    pub fn start(address: &str, film: Option<Vec<u8>>) -> Result<Self, String> {
        let server = Arc::new(Server::http(address).map_err(|error| error.to_string())?);
        let address = server.server_addr().to_ip().ok_or("not an internet address")?;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let film = Arc::new(film);
        let state = Arc::new(State::default());
        // A player keeps one connection open while the app asks for other things.
        for _ in 0..4 {
            let (server, seen, film, state) = (server.clone(), seen.clone(), film.clone(), state.clone());
            std::thread::spawn(move || {
                while let Ok(request) = server.recv() {
                    seen.lock().unwrap().push(format!("{} {}", request.method(), request.url()));
                    answer(request, film.as_deref(), &state);
                }
            });
        }
        Ok(Self { server, address, seen, state })
    }

    /// Tells every open live stream that something changed: `kind` is `libraries`, `tasks` and so on.
    pub fn send(&self, kind: &str) {
        let id = self.state.next_event.fetch_add(1, Ordering::Relaxed) + 1;
        let event = format!("id: {id}\ndata: {}\n\n", json!({"kind": kind}));
        self.state.streams.lock().unwrap().retain(|stream| stream.send(Some(event.clone())).is_ok());
    }

    /// Closes every open live stream, as a network that drops would.
    pub fn cut(&self) {
        for stream in self.state.streams.lock().unwrap().drain(..) {
            let _ = stream.send(None);
        }
    }

    /// Ends the sign-in: every call after this is refused as signed out, and live streams close.
    pub fn revoke(&self) {
        self.state.revoked.store(true, Ordering::Relaxed);
        self.cut();
    }

    /// What `Last-Event-ID` said each time the live stream was asked for, `None` when it said nothing.
    pub fn resumed(&self) -> Vec<Option<String>> {
        self.state.resumed.lock().unwrap().clone()
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Every request so far, such as `GET /api/v2/server`.
    pub fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.cut();
        for _ in 0..4 {
            self.server.unblock();
        }
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("a plain header")
}

fn reply(request: Request, status: u16, kind: &str, body: Vec<u8>) {
    let response = Response::from_data(body).with_status_code(status).with_header(header("Content-Type", kind));
    // The app may have gone; that's its business.
    let _ = request.respond(response);
}

fn say(request: Request, status: u16, body: &Value) {
    reply(request, status, "application/json", body.to_string().into_bytes());
}

fn refuse(request: Request, status: u16, words: &str) {
    let body = json!({"title": "It can't be done", "status": status, "code": "made-up", "detail": words});
    reply(request, status, "application/problem+json", body.to_string().into_bytes());
}

fn signed_in_as() -> Value {
    json!({"token": TOKEN, "account": {"id": "made-up-account", "name": NAME, "role": "admin",
        "createdAt": "2026-01-01T00:00:00Z"}})
}

/// Keeps a connection open and writes events to it, until it's cut or the app goes.
fn stream(request: Request, state: &State) {
    let last = request.headers().iter().find(|h| h.field.equiv("Last-Event-ID")).map(|h| h.value.to_string());
    state.resumed.lock().unwrap().push(last);
    let (send, events) = channel();
    state.streams.lock().unwrap().push(send);
    std::thread::spawn(move || {
        let mut out = request.into_writer();
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\n\
                    Transfer-Encoding: chunked\r\n\r\n";
        if out.write_all(head.as_bytes()).and_then(|()| out.flush()).is_err() {
            return;
        }
        loop {
            let chunk = match events.recv_timeout(KEEP_ALIVE) {
                Ok(Some(event)) => event,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => ": still here\n\n".to_owned(),
                // The last chunk ends the answer, as a server that closes the stream does.
                _ => {
                    let _ = out.write_all(b"0\r\n\r\n").and_then(|()| out.flush());
                    return;
                }
            };
            let chunk = format!("{:x}\r\n{chunk}\r\n", chunk.len());
            if out.write_all(chunk.as_bytes()).and_then(|()| out.flush()).is_err() {
                return;
            }
        }
    });
}

fn answer(mut request: Request, film: Option<&[u8]>, state: &State) {
    let url = request.url().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let query_has = |pair: &str| query.split('&').any(|part| part == pair);
    let get = *request.method() == Method::Get;
    let bearer = format!("Bearer {TOKEN}");
    let signed_in = !state.revoked.load(Ordering::Relaxed)
        && request.headers().iter().any(|h| h.field.equiv("Authorization") && h.value.as_str() == bearer.as_str());

    match path {
        "/api/v2/server" => say(
            request,
            200,
            &json!({"product": "WittyMediaServer", "name": "Test server", "id": "made-up-server", "api": "2.0.0",
                "setupRequired": false}),
        ),
        "/api/v2/sessions" => {
            let asked: Value = serde_json::from_reader(request.as_reader()).unwrap_or_default();
            if asked["name"] == NAME && asked["password"] == PASSWORD {
                say(request, 200, &signed_in_as());
            } else {
                refuse(request, 401, "That name or password isn't right.");
            }
        }
        "/api/v2/pairings" => say(
            request,
            200,
            &json!({"id": "made-up-pairing", "code": "K7MP2Q", "secret": "made-up-secret",
                "expiresAt": "2030-01-01T00:00:00Z"}),
        ),
        // Nobody approves it here: asking is enough.
        "/api/v2/pairings/made-up-pairing/claim" => {
            say(request, 200, &json!({"approved": true, "signedIn": signed_in_as()}));
        }
        // The film carries a token of its own, as a player can't send headers.
        "/api/media/film.mp4" if query_has(&format!("st={STREAM}")) => match film {
            Some(film) => send_film(request, film),
            None => refuse(request, 404, "There's no film on this test server."),
        },
        _ if !signed_in => refuse(request, 401, "Sign in again."),
        "/api/v2/me" => say(request, 200, &signed_in_as()["account"]),
        "/api/v2/events" => stream(request, state),
        "/api/v2/sessions/current" if *request.method() == Method::Delete => reply(request, 204, "", Vec::new()),
        "/api/v2/screens/home" => {
            let asked: Value = serde_json::from_reader(request.as_reader()).unwrap_or_default();
            let page = PAGES.iter().find(|(form, _)| asked["formFactor"] == *form);
            let (_, page) = page.unwrap_or(&PAGES[2]);
            reply(request, 200, "application/json", page.as_bytes().to_vec());
        }
        _ if get && path.contains("/pages/home/sections/") => match section(path) {
            Some(items) => say(request, 200, &items),
            None => refuse(request, 404, "Not found."),
        },
        _ if path.starts_with("/api/v2/items/") && path.ends_with("/playback") => say(
            request,
            200,
            &json!({"id": "made-up-playback", "method": "direct", "reasons": [], "mimeType": "video/mp4",
                "url": format!("/api/media/film.mp4?st={STREAM}"), "positionMs": 0, "runtimeMs": 20_000,
                "audioTracks": [], "subtitleTracks": []}),
        ),
        _ if path.starts_with("/api/v2/items/") && path.ends_with("/progress") => reply(request, 204, "", Vec::new()),
        _ if path.starts_with("/api/v2/playbacks/") => reply(request, 204, "", Vec::new()),
        _ if get && (path.starts_with("/api/items/") || path.starts_with("/api/channels/")) => {
            let picture = pattern(path, 480, if path.ends_with("poster") { 720 } else { 270 });
            reply(request, 200, "image/png", picture);
        }
        _ => refuse(request, 404, "Not found."),
    }
}

/// The items of a row that came without them: the ones of another row, under names of their own.
fn section(path: &str) -> Option<Value> {
    let name = path.strip_suffix("/items")?.rsplit('/').next()?;
    let page: Value = serde_json::from_str(PAGES[0].1).ok()?;
    let row = page["root"]["children"].as_array()?.iter().find(|row| row["id"] == "foryou")?;
    let mut items = row["children"].clone();
    for (at, item) in items.as_array_mut()?.iter_mut().enumerate() {
        item["id"] = json!(format!("{name}:{at}"));
        item.as_object_mut()?.remove("focus");
    }
    let mut props = row["props"].clone();
    props["title"] = json!(format!("More of {name}"));
    Some(json!({"version": page["version"], "section": name, "items": items, "props": props}))
}

fn send_film(request: Request, film: &[u8]) {
    let asked = request.headers().iter().find(|h| h.field.equiv("Range")).and_then(|h| {
        let (start, end) = h.value.as_str().strip_prefix("bytes=")?.split_once('-')?;
        let end = end.parse().unwrap_or(film.len() - 1).min(film.len() - 1);
        Some((start.parse::<usize>().ok()?, end))
    });
    let mut headers = vec![header("Content-Type", "video/mp4"), header("Accept-Ranges", "bytes")];
    let (status, part) = match asked {
        Some((start, end)) if start <= end => {
            headers.push(header("Content-Range", &format!("bytes {start}-{end}/{}", film.len())));
            (206, &film[start..=end])
        }
        Some(_) => (416, &film[..0]),
        None => (200, film),
    };
    let response = Response::new(StatusCode(status), headers, Cursor::new(part), Some(part.len()), None)
        // Never in chunks: players want to know the length.
        .with_chunked_threshold(usize::MAX);
    let _ = request.respond(response);
}

/// A picture unlike the next one: two colours made from the address, in stripes.
fn pattern(path: &str, width: u32, height: u32) -> Vec<u8> {
    let seed = path.bytes().fold(7_u32, |seed, byte| seed.wrapping_mul(31).wrapping_add(byte.into()));
    let part = |shift: u32, low: u8| low + ((seed >> shift) as u8) / 2;
    let colors = [[part(0, 40), part(8, 40), part(16, 60)], [part(16, 100), part(4, 80), part(12, 90)]];
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&colors[((x + y) / 60 % 2) as usize]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("writing to memory");
    writer.write_image_data(&pixels).expect("writing to memory");
    writer.finish().expect("writing to memory");
    out
}
