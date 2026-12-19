//! The calls a module's own view makes through the app. Each is "as the person looking": the view holds no token, so
//! these carry the sign-in, and the server limits what a view may do to its own module's routes.
//!
//! They are the view host's own routes (the server's `api/client/modules.yaml` and `docs/plans/VIEW-HOST.md`): the
//! list of views, a view's files, signed addresses, the person's storage and settings, and the module's routes. Only
//! the book's reader is a hand-written call, until the contract has the readers' routes.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use serde_json::{Map, Value};
use ureq::http::Request;
use witty_webview::{Problem, Reply, is_binary_type};

use super::{Api, Failed, encode};

/// The views of every module that is on, as `GET /api/v2/views` lists them (the contract's `listViews`).
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ViewList {
    #[serde(default)]
    pub modules: Vec<ModuleViews>,
}

/// One module's views, which of them play or read, and the routes this person may call from them.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ModuleViews {
    pub module: String,
    #[serde(default)]
    pub views: Vec<ViewEntry>,
    #[serde(default)]
    pub players: Vec<ViewPlayer>,
    #[serde(default)]
    pub readers: Vec<ViewReader>,
    #[serde(default)]
    pub operations: Vec<Operation>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ViewEntry {
    pub name: String,
    #[serde(default)]
    pub title: String,
    /// `page` (the default) or `dialog`.
    #[serde(default)]
    pub display: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ViewPlayer {
    pub view: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ViewReader {
    pub view: String,
}

/// One route of a module a view may call.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub id: String,
    pub method: String,
    /// With its parameters in braces, such as `/rooms/{id}`.
    pub path: String,
    #[serde(default)]
    pub bytes_body: bool,
    #[serde(default)]
    pub socket: bool,
}

/// What the list says about one view, and what the view may call.
#[derive(Debug, Clone)]
pub struct ViewInfo {
    pub title: String,
    /// Whether it reads books.
    pub reader: bool,
    /// `page` (the default) or `dialog`.
    pub display: String,
    /// Whether the view goes on playing in a corner of the screen when its page is left: the module names it as a
    /// player of its media, which is what plays on after the page is gone.
    pub keeps_playing: bool,
    pub operations: Vec<Operation>,
}

/// What opening a book in a reader needs: which view reads it, and what to open it with (`item`, `format`, `reading`,
/// `start`, `key`, `book`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ReaderOpen {
    pub module: String,
    pub view: String,
    #[serde(default)]
    pub params: Map<String, Value>,
}

/// A reader call's answer, as the made-up server sends it: JSON, or bytes with their type.
#[derive(serde::Deserialize)]
struct Answer {
    #[serde(default)]
    result: Value,
    #[serde(default)]
    bytes: Option<String>,
    #[serde(default, rename = "type")]
    kind: String,
}

fn problem(failed: Failed) -> Problem {
    let status = u16::try_from(failed.status).ok().filter(|status| *status >= 400).unwrap_or(502);
    let code = if failed.code.is_empty() { "WM5001".to_owned() } else { failed.code };
    Problem::new(status, &code, "The server couldn't do that.").detail(failed.words)
}

fn unreadable() -> Problem {
    Problem::new(502, "WM3000", "The server's answer can't be read.")
}

fn module_route(module: &str, rest: &str) -> String {
    format!("/api/v2/modules/{}{rest}", encode(module))
}

/// A path parameter or a query value, as text.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// An operation's route with its parameters filled in and its query on: `/rooms/4/live?since=x`.
fn filled(operation: &Operation, params: &Map<String, Value>) -> Result<String, Problem> {
    let wrong = |words: &str| Problem::new(400, "WM3002", words);
    let given = params.get("path").and_then(Value::as_object);
    let mut path = String::new();
    let mut rest = operation.path.as_str();
    while let Some((before, after)) = rest.split_once('{') {
        let (name, tail) = after.split_once('}').ok_or_else(|| wrong("The route can't be filled in."))?;
        let value = given.and_then(|given| given.get(name)).ok_or_else(|| wrong("A part of the route is missing."))?;
        path.push_str(before);
        path.push_str(&encode_part(&plain(value)));
        rest = tail;
    }
    path.push_str(rest);
    if let Some(query) = params.get("query").and_then(Value::as_object).filter(|query| !query.is_empty()) {
        let pairs: Vec<String> =
            query.iter().map(|(key, value)| format!("{}={}", encode_part(key), encode_part(&plain(value)))).collect();
        path.push('?');
        path.push_str(&pairs.join("&"));
    }
    Ok(path)
}

/// Everything but the unreserved characters, escaped: one path segment or query word.
fn encode_part(word: &str) -> String {
    encode(word).replace('/', "%2F")
}

impl Api {
    /// The views of every module that is on.
    pub fn list_views(&self) -> Result<Vec<ModuleViews>, String> {
        let bytes = self.read("/api/v2/views")?;
        serde_json::from_slice::<ViewList>(&bytes).map(|list| list.modules).map_err(|error| {
            log::warn!("The views that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    /// A module's view, taken from the list: what it is called and how it is shown, and what it may call.
    pub fn module_view(&self, module: &str, view: &str) -> Result<ViewInfo, String> {
        let modules = self.list_views()?;
        let of = modules.into_iter().find(|of| of.module == module);
        let entry = of.as_ref().and_then(|of| of.views.iter().find(|entry| entry.name == view));
        let (Some(of), Some(entry)) = (&of, entry) else { return Err("That isn't there on this server.".to_owned()) };
        Ok(ViewInfo {
            title: if entry.title.is_empty() { entry.name.clone() } else { entry.title.clone() },
            reader: of.readers.iter().any(|reader| reader.view == view),
            display: entry.display.clone(),
            keeps_playing: of.players.iter().any(|player| player.view == view),
            operations: of.operations.clone(),
        })
    }

    /// A file of a module's view, with this person's sign-in.
    pub fn view_file(&self, module: &str, view: &str, path: &str) -> Result<Vec<u8>, Problem> {
        let address = module_route(module, &format!("/views/{}/{}", encode(view), encode(path)));
        self.fetch(&address).map_err(|status| match status.as_str() {
            "404 Not Found" => Problem::new(404, "WM5002", "No such file."),
            other => Problem::new(502, "WM5001", "The file couldn't be had.").detail(other.to_owned()),
        })
    }

    /// Which view reads a book, and what it is opened with. `Err` says why not, in words. (The readers' routes aren't
    /// in the contract yet: this is the made-up server's, until core sends them.)
    pub fn book_reader(&self, item: &str) -> Result<ReaderOpen, String> {
        let bytes = self.read(&format!("/api/v2/items/{}/reader", encode(item)))?;
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("A reader that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    /// Sends a picture the person chose as a logo and answers its reference, which a view keeps. (The contract has no
    /// upload route yet: this is the hand-written `POST /api/v2/logos`, answering `{ref}`, until core sends one.)
    pub fn upload_logo(&self, kind: &str, data: Vec<u8>) -> Result<String, Problem> {
        let request = Request::builder().method("POST").uri("/api/v2/logos").header("Content-Type", kind);
        let bytes = self.exchange_raw(request, Bytes::from(data)).map_err(problem)?;
        serde_json::from_slice::<Value>(&bytes)
            .ok()
            .and_then(|answer| answer.get("ref").and_then(Value::as_str).map(str::to_owned))
            .ok_or_else(unreadable)
    }

    /// One call of the view bridge that the server answers, made for the person looking, on the contract's own routes:
    /// the module's route for `call`, a signed address for `socket`, `media` and `image`, the person's storage and
    /// settings. The reader's calls are the made-up server's until the contract has them.
    pub fn view_ask(
        &self,
        module: &str,
        view: &str,
        operations: &[Operation],
        method: &str,
        params: &Map<String, Value>,
        item: Option<&str>,
    ) -> Result<Reply, Problem> {
        let json_of = |bytes: &[u8]| -> Result<Value, Problem> {
            if bytes.is_empty() {
                Ok(Value::Object(Map::new()))
            } else {
                serde_json::from_slice(bytes).map_err(|_| unreadable())
            }
        };
        let route = |rest: &str| module_route(module, rest);
        let text = |key: &str| params.get(key).and_then(Value::as_str).unwrap_or_default();
        match method {
            "call" => {
                let operation = find(operations, text("operation"), None)?;
                let address = route(&filled(operation, params)?);
                let builder = Request::builder().method(operation.method.as_str()).uri(address);
                let (builder, body) = match params.get("body") {
                    None | Some(Value::Null) => (builder, Bytes::new()),
                    Some(Value::Object(object)) if object.len() == 1 && object.contains_key("$bytes") => {
                        let data = object["$bytes"].as_str().and_then(|text| STANDARD.decode(text).ok());
                        let data = data.ok_or_else(|| Problem::new(400, "WM3002", "The bytes can't be read."))?;
                        (builder.header("Content-Type", "application/octet-stream"), Bytes::from(data))
                    }
                    Some(body) => (builder.header("Content-Type", "application/json"), Bytes::from(body.to_string())),
                };
                let (bytes, kind) = self.exchange_typed(builder, body).map_err(problem)?;
                let kind = kind.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
                if is_binary_type(&kind) {
                    Ok(Reply::Bytes { kind, data: bytes.to_vec() })
                } else {
                    json_of(&bytes).map(Reply::Json)
                }
            }
            "socket" | "media" => {
                let operation = find(operations, text("operationId"), Some(method == "socket"))?;
                let address = filled(operation, params)?;
                self.signed(module, view, &serde_json::json!({"kind": method, "path": address}), method == "socket")
            }
            "image" => {
                let mut body = serde_json::json!({"kind": "image", "item": text("item"),
                    "picture": params.get("kind").and_then(Value::as_str).unwrap_or("poster")});
                if let Some(width) = params.get("width") {
                    body["width"] = width.clone();
                }
                self.signed(module, view, &body, false)
            }
            "storage.get" => {
                match self
                    .exchange_raw(Request::get(route(&format!("/storage/{}", encode_part(text("key"))))), Bytes::new())
                {
                    Ok(bytes) => {
                        let kept = json_of(&bytes)?;
                        let value =
                            kept.get("json").and_then(Value::as_str).and_then(|json| serde_json::from_str(json).ok());
                        Ok(Reply::Json(
                            value.map_or_else(|| serde_json::json!({}), |value| serde_json::json!({"value": value})),
                        ))
                    }
                    Err(failed) if failed.status == 404 => Ok(Reply::Json(serde_json::json!({}))),
                    Err(failed) => Err(problem(failed)),
                }
            }
            "storage.set" => {
                let json = params.get("value").unwrap_or(&Value::Null).to_string();
                let request = Request::builder()
                    .method("PUT")
                    .uri(route(&format!("/storage/{}", encode_part(text("key")))))
                    .header("Content-Type", "application/json");
                let body = Bytes::from(serde_json::json!({"json": json}).to_string());
                self.exchange_raw(request, body).map(|_| Reply::Json(serde_json::json!({}))).map_err(problem)
            }
            "storage.remove" => {
                let request =
                    Request::builder().method("DELETE").uri(route(&format!("/storage/{}", encode_part(text("key")))));
                self.exchange_raw(request, Bytes::new()).map(|_| Reply::Json(serde_json::json!({}))).map_err(problem)
            }
            "storage.keys" => {
                let bytes = self.exchange_raw(Request::get(route("/storage")), Bytes::new()).map_err(problem)?;
                let keys = json_of(&bytes)?.get("keys").cloned().unwrap_or_else(|| serde_json::json!([]));
                Ok(Reply::Json(serde_json::json!({"keys": keys})))
            }
            "settings.get" | "settings.save" => {
                let address = route("/settings?scope=person");
                let (request, body) = if method == "settings.get" {
                    (Request::get(address), Bytes::new())
                } else {
                    let values = params.get("values").cloned().unwrap_or_else(|| serde_json::json!({}));
                    let request =
                        Request::builder().method("PUT").uri(address).header("Content-Type", "application/json");
                    (request, Bytes::from(serde_json::json!({"values": values}).to_string()))
                };
                let bytes = self.exchange_raw(request, body).map_err(problem)?;
                let values = json_of(&bytes)?.get("values").cloned().unwrap_or_else(|| serde_json::json!({}));
                Ok(Reply::Json(serde_json::json!({"values": values})))
            }
            reader if reader.starts_with("reader.") => {
                let item = item.ok_or_else(|| Problem::new(404, "WM4015", "This view isn't reading a book."))?;
                let address = format!("/api/v2/items/{}/reader/bridge", encode(item));
                let body = Bytes::from(serde_json::json!({"method": reader, "params": params}).to_string());
                let request = Request::builder().method("POST").uri(address).header("Content-Type", "application/json");
                let bytes = self.exchange_raw(request, body).map_err(problem)?;
                let answer: Answer = serde_json::from_slice(&bytes).map_err(|_| unreadable())?;
                match answer.bytes {
                    Some(encoded) if is_binary_type(&answer.kind) => STANDARD
                        .decode(encoded)
                        .map(|data| Reply::Bytes { kind: answer.kind, data })
                        .map_err(|_| unreadable()),
                    Some(_) => {
                        Err(Problem::new(502, "WM3000", "The server answered bytes of a type a view isn't given."))
                    }
                    None => Ok(Reply::Json(answer.result)),
                }
            }
            _ => Err(Problem::new(404, "WM5002", "No such call.")),
        }
    }

    /// A signed address for the view's frame, made whole: a socket's as `ws:` or `wss:`.
    fn signed(&self, module: &str, view: &str, body: &Value, socket: bool) -> Result<Reply, Problem> {
        let address = module_route(module, &format!("/views/{}/sign", encode(view)));
        let request = Request::builder().method("POST").uri(address).header("Content-Type", "application/json");
        let bytes = self.exchange_raw(request, Bytes::from(body.to_string())).map_err(problem)?;
        let answer: Value = serde_json::from_slice(&bytes).map_err(|_| unreadable())?;
        let relative = answer.get("url").and_then(Value::as_str).ok_or_else(unreadable)?;
        let whole = self.url(relative);
        let url = match (socket, whole.strip_prefix("https://"), whole.strip_prefix("http://")) {
            (true, Some(rest), _) => format!("wss://{rest}"),
            (true, None, Some(rest)) => format!("ws://{rest}"),
            _ => whole,
        };
        Ok(Reply::Json(serde_json::json!({"url": url})))
    }
}

/// The route a view named, if this person may call it, and (for a socket or media) if it is the right kind.
fn find<'a>(operations: &'a [Operation], id: &str, socket: Option<bool>) -> Result<&'a Operation, Problem> {
    let operation = operations.iter().find(|operation| operation.id == id);
    let operation = operation.ok_or_else(|| Problem::new(404, "WM5002", "The module has no such route."))?;
    match socket {
        Some(wanted) if operation.socket != wanted => {
            Err(Problem::new(400, "WM3002", "That route isn't one of that kind."))
        }
        _ => Ok(operation),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use witty_client_api::Secret;
    use witty_mock_server::{Mock, NAME, views::BOOK, views::MODULE, views::NOT_A_BOOK};

    fn api(mock: &Mock) -> Api {
        Api::resume(mock.url(), NAME.to_owned(), Secret::new("made-up-token"))
    }

    fn ask(api: &Api, info: &ViewInfo, method: &str, params: Value) -> Result<Reply, Problem> {
        api.view_ask(MODULE, "shelf", &info.operations, method, params.as_object().unwrap(), None)
    }

    fn json_of(reply: Result<Reply, Problem>) -> Value {
        match reply.unwrap() {
            Reply::Json(value) => value,
            Reply::Bytes { .. } => panic!("JSON was to come"),
        }
    }

    #[test]
    fn a_view_comes_from_the_list_and_its_files_come_signed_in() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let info = api.module_view(MODULE, "shelf").unwrap();
        assert_eq!((info.title.as_str(), info.reader, info.keeps_playing), ("Shelf", false, false));
        assert!(api.module_view(MODULE, "reader").unwrap().reader);
        assert!(api.module_view(MODULE, "player").unwrap().keeps_playing);
        assert!(api.module_view(MODULE, "nowhere").is_err());
        let page = api.view_file(MODULE, "shelf", "index.html").unwrap();
        assert!(String::from_utf8(page).unwrap().contains("app.js"));
        assert_eq!(api.view_file(MODULE, "shelf", "missing.js").unwrap_err().status, 404);
    }

    #[test]
    fn a_book_is_opened_by_the_view_that_reads_it() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let open = api.book_reader(BOOK).unwrap();
        assert_eq!((open.module.as_str(), open.view.as_str()), (MODULE, "reader"));
        assert_eq!(open.params["item"], BOOK);
        assert_eq!(open.params["format"], "epub");
        assert!(api.book_reader(NOT_A_BOOK).is_err());
    }

    #[test]
    fn a_call_is_the_modules_route_and_only_a_listed_one() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let info = api.module_view(MODULE, "shelf").unwrap();
        let shelves = json_of(ask(&api, &info, "call", json!({"operation": "listShelves"})));
        assert_eq!(shelves["shelves"][1], "two");
        let renamed = json_of(ask(
            &api,
            &info,
            "call",
            json!({"operation": "renameShelf", "path": {"id": 4}, "query": {"to": "a b"}, "body": {"name": "x"}}),
        ));
        assert_eq!(renamed["renamed"], true);
        let said = mock.sent().join("\n");
        assert!(said.contains("PUT /api/v2/modules/madeup/shelves/4?to=a%20b"), "{said}");
        assert_eq!(ask(&api, &info, "call", json!({"operation": "notListed"})).unwrap_err().status, 404);
        assert_eq!(ask(&api, &info, "call", json!({"operation": "renameShelf"})).unwrap_err().status, 400);
        match ask(&api, &info, "call", json!({"operation": "logo", "path": {"id": 1}})).unwrap() {
            Reply::Bytes { kind, data } => assert_eq!((kind.as_str(), &data[1..4]), ("image/png", &b"PNG"[..])),
            Reply::Json(_) => panic!("a picture is bytes"),
        }
    }

    #[test]
    fn a_socket_media_and_picture_are_signed_addresses_made_whole() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let info = api.module_view(MODULE, "shelf").unwrap();
        let socket = json_of(ask(&api, &info, "socket", json!({"operationId": "live"})));
        assert!(socket["url"].as_str().unwrap().starts_with("ws://127.0.0.1:"), "{socket}");
        let media = json_of(ask(&api, &info, "media", json!({"operationId": "logo", "path": {"id": 2}})));
        assert!(media["url"].as_str().unwrap().starts_with("http://127.0.0.1:"), "{media}");
        let picture = json_of(ask(&api, &info, "image", json!({"item": "7", "kind": "poster", "width": 300})));
        assert!(picture["url"].as_str().unwrap().contains("/api/v2/pictures/"), "{picture}");
        // A route that isn't a socket can't be asked for as one, and the other way round.
        assert!(ask(&api, &info, "socket", json!({"operationId": "listShelves"})).is_err());
        assert!(ask(&api, &info, "media", json!({"operationId": "live"})).is_err());
        let said = mock.sent().join("\n");
        assert!(said.contains("\"kind\":\"socket\"") && said.contains("\"path\":\"/live\""), "{said}");
    }

    #[test]
    fn storage_and_settings_are_the_servers_for_this_person() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let info = api.module_view(MODULE, "shelf").unwrap();
        assert_eq!(json_of(ask(&api, &info, "storage.get", json!({"key": "filter"}))), json!({}));
        ask(&api, &info, "storage.set", json!({"key": "filter", "value": {"sort": "new"}})).unwrap();
        assert_eq!(
            json_of(ask(&api, &info, "storage.get", json!({"key": "filter"}))),
            json!({"value": {"sort": "new"}})
        );
        assert_eq!(json_of(ask(&api, &info, "storage.keys", json!({}))), json!({"keys": ["filter"]}));
        ask(&api, &info, "storage.remove", json!({"key": "filter"})).unwrap();
        assert_eq!(json_of(ask(&api, &info, "storage.keys", json!({}))), json!({"keys": []}));
        let saved = json_of(ask(&api, &info, "settings.save", json!({"values": {"zoom": 3}})));
        assert_eq!(saved, json!({"values": {"zoom": 3}}));
        assert_eq!(json_of(ask(&api, &info, "settings.get", json!({}))), saved);
    }

    #[test]
    fn a_readers_calls_are_for_the_book_it_is_open_on() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let params = serde_json::Map::new();
        let info = api.module_view(MODULE, "reader").unwrap();
        let read = api.view_ask(MODULE, "reader", &info.operations, "reader.info", &params, Some(BOOK));
        assert_eq!(json_of(read)["pages"], 3);
        assert!(api.view_ask(MODULE, "reader", &info.operations, "reader.info", &params, None).is_err());
    }
}
