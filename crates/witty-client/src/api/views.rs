//! The calls a module's own view makes through the app. Each is "as the person looking": the view holds no token, so
//! these carry the sign-in, and the server limits what a view may do to its own module's routes.
//!
//! They are the view host's own routes (the server's `api/client/modules.yaml` and `docs/plans/VIEW-HOST.md`): the
//! list of views, a view's files, signed addresses, the person's storage and settings, and the module's routes.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use serde_json::{Map, Value};
use ureq::http::Request;
use witty_client_api::types::{
    GetModuleSettingsQuery, ModuleSettingsChange, ModuleSettingsScope, SaveModuleSettingsQuery,
};
use witty_webview::{Problem, Reply, is_binary_type};

use super::{Api, Failed, encode};
use crate::given::Given;

/// A view's settings are the person's own.
const PERSON: ModuleSettingsScope = ModuleSettingsScope::Person;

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
    pub name: String,
    /// The bridge version its views speak.
    #[serde(default)]
    pub api: String,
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
    /// What the view asks of its frame, as its module's manifest lists it, such as `gamepad`.
    #[serde(default)]
    pub features: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewPlayer {
    pub view: String,
    /// The kinds of item it plays, such as `track` or `game`.
    #[serde(default)]
    pub media_kinds: Vec<String>,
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
    pub socket: bool,
}

/// What the list says about one view, and what the view may call.
#[derive(Debug, Clone)]
pub struct ViewInfo {
    pub api: String,
    pub title: String,
    /// Whether it reads books.
    pub reader: bool,
    /// `page` (the default) or `dialog`.
    pub display: String,
    /// Whether the view goes on playing in a corner of the screen when its page is left: the module names it as a
    /// player of its media, which is what plays on after the page is gone.
    pub keeps_playing: bool,
    /// Whether it may have the controllers: its `features` list `gamepad`.
    pub gamepad: bool,
    pub operations: Vec<Operation>,
}

/// How many pictures' addresses are asked for at the same time.
const IMAGES_AT_ONCE: usize = 8;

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

fn read_views(bytes: &[u8]) -> Result<Vec<ModuleViews>, String> {
    serde_json::from_slice::<ViewList>(bytes).map(|list| list.modules).map_err(|error| {
        log::warn!("The views that can't be read: {error}");
        "The server's answer can't be read. The server or this app may need an update.".to_owned()
    })
}

impl Api {
    /// The views of every module that is on.
    pub fn list_views(&self) -> Result<Vec<ModuleViews>, String> {
        let bytes = self.read("/api/v2/views")?;
        read_views(&bytes)
    }

    /// [`Api::list_views`] with a time limit.
    pub fn list_views_within(&self, limit: Duration) -> Result<Vec<ModuleViews>, String> {
        let bytes = self.within(limit, "GET", "/api/v2/views", None).map_err(|failed| failed.words)?;
        read_views(&bytes)
    }

    /// A module's view, taken from the list: what it is called and how it is shown, and what it may call.
    pub fn module_view(&self, module: &str, view: &str) -> Result<ViewInfo, String> {
        let modules = self.list_views()?;
        let of = modules.into_iter().find(|of| of.module == module);
        let entry = of.as_ref().and_then(|of| of.views.iter().find(|entry| entry.name == view));
        let (Some(of), Some(entry)) = (&of, entry) else { return Err("That isn't there on this server.".to_owned()) };
        Ok(ViewInfo {
            api: of.api.clone(),
            title: if entry.title.is_empty() { entry.name.clone() } else { entry.title.clone() },
            reader: of.readers.iter().any(|reader| reader.view == view),
            display: entry.display.clone(),
            keeps_playing: of.players.iter().any(|player| player.view == view),
            gamepad: entry.features.iter().any(|feature| feature == "gamepad"),
            operations: of.operations.clone(),
        })
    }

    /// The module and view that play a kind of item, from the list: the first that says it does.
    pub fn player_of(&self, kind: &str) -> Result<Option<(String, String)>, String> {
        Ok(first_player(&self.list_views()?, kind))
    }

    /// A file of a module's view, with this person's sign-in.
    pub fn view_file(&self, module: &str, view: &str, path: &str) -> Result<Vec<u8>, Problem> {
        let address = module_route(module, &format!("/views/{}/{}", encode(view), encode(path)));
        self.fetch(&address).map_err(|status| match status.as_str() {
            "404 Not Found" => Problem::new(404, "WM5002", "No such file."),
            other => Problem::new(502, "WM5001", "The file couldn't be had.").detail(other.to_owned()),
        })
    }

    /// One call of the view bridge that the server answers, made for the person looking, on the contract's own routes:
    /// the module's route for `call`, a signed address for `socket`, `media` and `image`, the person's storage and
    /// settings. `given` is the password, for a `call` of a route that asks for it.
    pub fn view_ask(
        &self,
        module: &str,
        view: &str,
        operations: &[Operation],
        method: &str,
        params: &Map<String, Value>,
        given: Option<&Given>,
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
                // The password goes in this request's headers and nowhere else.
                let mut builder = builder;
                if let Some(given) = given {
                    let unfit = || Problem::new(403, "WM2011", "That can't be a password.");
                    for (name, value) in given.headers().ok_or_else(unfit)? {
                        builder = builder.header(name, value);
                    }
                }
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
            "images" => {
                // The contract signs one picture a call; a screenful of a grid is signed a few at a time, and the
                // answer keeps the order. One item's error is its own entry and doesn't fail the rest.
                let items: Vec<&str> = params
                    .get("items")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let picture = params.get("kind").and_then(Value::as_str).unwrap_or("poster");
                let width = params.get("width").cloned();
                let one = |item: &str| {
                    let mut body = serde_json::json!({"kind": "image", "item": item, "picture": picture});
                    if let Some(width) = &width {
                        body["width"] = width.clone();
                    }
                    match self.signed(module, view, &body, false) {
                        Ok(Reply::Json(mut done)) => {
                            done["item"] = Value::from(item);
                            done
                        }
                        Ok(Reply::Bytes { .. }) => unreachable!("a signed address is JSON"),
                        Err(failed) => serde_json::json!({"item": item,
                            "error": {"code": failed.code, "message": failed.detail.unwrap_or(failed.title)}}),
                    }
                };
                let mut images = vec![Value::Null; items.len()];
                let beside = items.len().div_ceil(IMAGES_AT_ONCE).max(1);
                std::thread::scope(|scope| {
                    for (part, out) in items.chunks(beside).zip(images.chunks_mut(beside)) {
                        let one = &one;
                        scope.spawn(move || {
                            for (item, slot) in part.iter().zip(out.iter_mut()) {
                                *slot = one(item);
                            }
                        });
                    }
                });
                Ok(Reply::Json(serde_json::json!({"images": images})))
            }
            "storage.get" => {
                match self
                    .exchange_raw(Request::get(route(&format!("/storage/{}", encode_part(text("key"))))), Bytes::new())
                {
                    Ok(bytes) => {
                        let kept = json_of(&bytes)?;
                        let value = kept
                            .get("json")
                            .and_then(Value::as_str)
                            .and_then(|json| serde_json::from_str::<Value>(json).ok());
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
            "settings.get" => {
                let values = self.view_settings(module)?;
                Ok(Reply::Json(serde_json::json!({"values": values})))
            }
            "settings.save" => {
                let values = params.get("values").and_then(Value::as_object).cloned().unwrap_or_default();
                let (query, body) = (SaveModuleSettingsQuery { scope: PERSON }, ModuleSettingsChange { values });
                let kept = self.attempt(async |client| client.save_module_settings(module, &query, &body).await);
                Ok(Reply::Json(serde_json::json!({"values": kept.map_err(problem)?.values})))
            }
            _ => Err(Problem::new(404, "WM5002", "No such call.")),
        }
    }

    /// The person's own settings of a module, as `on('settings')` gives them to its views.
    pub fn view_settings(&self, module: &str) -> Result<Map<String, Value>, Problem> {
        let query = GetModuleSettingsQuery { scope: PERSON };
        let answer = self.attempt(async |client| client.get_module_settings(module, &query).await);
        Ok(answer.map_err(problem)?.values)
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

/// WittyRigs says it plays games too, but those are the ones on a person's own PC, which have a route of their own
/// ([`crate::games::pc::route`]): a game of the library is never its.
fn first_player(modules: &[ModuleViews], kind: &str) -> Option<(String, String)> {
    let may = |of: &&ModuleViews| kind != "game" || of.module != crate::games::pc::MODULE;
    modules.iter().filter(may).find_map(|of| {
        let player = of.players.iter().find(|player| player.media_kinds.iter().any(|plays| plays == kind))?;
        Some((of.module.clone(), player.view.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use witty_client_api::Secret;
    use witty_mock_server::{Mock, NAME, views::MODULE};

    #[test]
    fn a_game_of_the_library_is_not_for_the_module_of_a_persons_own_pc() {
        // As a server with both lists them.
        let list: ViewList = serde_json::from_value(json!({"modules": [
            {"module": "wittyrigs", "players": [{"view": "play", "mediaKinds": ["game"]}]},
            {"module": "wittyplay", "players": [{"view": "player", "mediaKinds": ["game"]}]}]}))
        .unwrap();
        assert_eq!(first_player(&list.modules, "game"), Some(("wittyplay".into(), "player".into())));
        assert_eq!(first_player(&list.modules[..1], "game"), None);
    }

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
    fn two_hundred_pictures_come_back_in_order_and_a_bad_one_is_its_own_error() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let info = api.module_view(MODULE, "shelf").unwrap();
        let items: Vec<String> =
            (0..200).map(|number| if number == 77 { "missing-1".into() } else { format!("p{number}") }).collect();
        let answer = json_of(ask(&api, &info, "images", json!({"items": items, "kind": "thumbnail", "width": 200})));
        let images = answer["images"].as_array().unwrap();
        assert_eq!(images.len(), 200);
        for (number, entry) in images.iter().enumerate() {
            assert_eq!(entry["item"], items[number], "in the order asked");
            if number == 77 {
                assert!(entry["url"].is_null() && entry["error"]["code"].is_string(), "{entry}");
            } else {
                let url = entry["url"].as_str().unwrap();
                assert!(
                    url.starts_with("http://127.0.0.1:") && url.contains(&format!("/pictures/p{number}?")),
                    "{url}"
                );
            }
        }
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
}
