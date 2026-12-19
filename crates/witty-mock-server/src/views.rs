//! What the made-up server does for a module's own views: a view's description, its static files, the bridge's calls
//! made for the person looking, and which view reads a book. The views are made up: a shelf, and a reader.

use serde_json::{Value, json};
use tiny_http::Request;

use super::{State, body, reply, say};

/// The made-up module whose views these are.
pub const MODULE: &str = "madeup";
/// A made-up book, and the one that is not a book a reader reads.
pub const BOOK: &str = "900";
pub const NOT_A_BOOK: &str = "101";

/// The page of the made-up view: it answers the host with the bridge's hello and does nothing else.
const INDEX: &str = "<!doctype html><html><head><meta charset=utf-8><title>Shelf</title></head>\
<body><p id=hello>Shelf</p><script src=\"app.js\"></script></body></html>";
const SCRIPT: &str = "document.getElementById('hello').textContent='A made-up shelf';";

pub(crate) fn handles(path: &str) -> bool {
    path.starts_with("/api/v2/modules/madeup/views/")
        || (path.starts_with("/api/v2/items/") && path.ends_with("/reader"))
}

pub(crate) fn answer(mut request: Request, path: &str, state: &State) {
    if let Some(item) = path.strip_prefix("/api/v2/items/").and_then(|rest| rest.strip_suffix("/reader")) {
        if item == BOOK {
            let params = json!({"item": item, "format": "epub", "start": {"at": 0}, "key": "made-up-key",
                "book": {"title": "A Made-up Book"}});
            return say(request, 200, &json!({"module": MODULE, "view": "reader", "params": params}));
        }
        return refuse(request, 404, "No reader reads this.");
    }
    let rest = path.trim_start_matches("/api/v2/modules/madeup/views/");
    let (view, tail) = rest.split_once('/').unwrap_or((rest, ""));
    if !matches!(view, "shelf" | "reader") {
        return refuse(request, 404, "No such view.");
    }
    match tail {
        "" => say(
            request,
            200,
            &json!({"title": if view == "shelf" { "Shelf" } else { "Reader" }, "images": [], "reader": view == "reader",
                "display": "page", "keepsPlaying": false}),
        ),
        "files/index.html" => reply(request, 200, "text/html; charset=utf-8", INDEX.as_bytes().to_vec()),
        "files/app.js" => reply(request, 200, "text/javascript", SCRIPT.as_bytes().to_vec()),
        "bridge" => {
            let sent = body(&mut request, state);
            let method = sent["method"].as_str().unwrap_or_default();
            match method {
                "call" => say(request, 200, &json!({"result": {"shelves": ["one", "two"]}})),
                "image" => {
                    // One white pixel, as a PNG.
                    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
                    say(request, 200, &json!({"bytes": png, "type": "image/png"}));
                }
                "reader.info" => say(request, 200, &json!({"result": {"title": "A Made-up Book", "pages": 3}})),
                "" => refuse(request, 400, "Say which call."),
                _ => refuse(request, 404, "No such call."),
            }
        }
        _ => refuse(request, 404, "No such file."),
    }
}

fn refuse(request: Request, status: u16, words: &str) {
    let body = json!({"title": "It can't be done", "status": status, "code": "WM5002", "detail": words});
    reply(request, status, "application/problem+json", Value::to_string(&body).into_bytes());
}
