//! The calls a module's own view makes through the app. Each is "as the person looking": the view holds no token, so
//! these carry the sign-in, and the server limits what a view may do to its own module's routes.
//!
//! The server's side of these (a module's views are served, and the bridge's calls are made for the person) is the
//! module-views host of the 0.10 server; the narrow addresses used are listed in docs/RUST-REBUILD.md, "Module views".

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use serde_json::{Map, Value};
use ureq::http::Request;
use witty_webview::{Problem, Reply, is_binary_type};

use super::{Api, Failed, encode};

/// What the server says about a module's view before it is opened.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewInfo {
    #[serde(default)]
    pub title: String,
    /// Outside hosts its manifest lists for pictures.
    #[serde(default)]
    pub images: Vec<String>,
    /// Whether it reads books.
    #[serde(default)]
    pub reader: bool,
    /// `page` (the default) or `dialog`.
    #[serde(default)]
    pub display: String,
    /// Whether the view goes on playing in a corner of the screen when its page is left.
    #[serde(default)]
    pub keeps_playing: bool,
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

/// A bridge call's answer, as the server sends it: JSON, or bytes with their type.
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

impl Api {
    /// A module's view: what it is called, and what its page may load.
    pub fn module_view(&self, module: &str, view: &str) -> Result<ViewInfo, String> {
        let bytes = self.read(&format!("/api/v2/modules/{}/views/{}", encode(module), encode(view)))?;
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("A view that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    /// A file of a module's view, signed for this server.
    pub fn view_file(&self, module: &str, view: &str, path: &str) -> Result<Vec<u8>, Problem> {
        let address = format!("/api/v2/modules/{}/views/{}/files/{}", encode(module), encode(view), encode(path));
        self.fetch_for_view(&address)
    }

    /// Which view reads a book, and what it is opened with. `Err` says why not, in words.
    pub fn book_reader(&self, item: &str) -> Result<ReaderOpen, String> {
        let bytes = self.read(&format!("/api/v2/items/{}/reader", encode(item)))?;
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("A reader that can't be read: {error}");
            "The server's answer can't be read. The server or this app may need an update.".to_owned()
        })
    }

    /// One call of the view bridge, made for the person looking.
    pub fn view_bridge(
        &self,
        module: &str,
        view: &str,
        method: &str,
        params: &Map<String, Value>,
        item: Option<&str>,
    ) -> Result<Reply, Problem> {
        let address = format!("/api/v2/modules/{}/views/{}/bridge", encode(module), encode(view));
        let mut body = serde_json::json!({"method": method, "params": params});
        if let Some(item) = item {
            body["item"] = item.into();
        }
        let request = Request::builder().method("POST").uri(address).header("Content-Type", "application/json");
        let bytes = self.exchange_raw(request, Bytes::from(body.to_string())).map_err(problem)?;
        let answer: Answer = serde_json::from_slice(&bytes)
            .map_err(|_| Problem::new(502, "WM3000", "The server's answer can't be read."))?;
        match answer.bytes {
            Some(encoded) if is_binary_type(&answer.kind) => STANDARD
                .decode(encoded)
                .map(|data| Reply::Bytes { kind: answer.kind, data })
                .map_err(|_| Problem::new(502, "WM3000", "The server's bytes can't be read.")),
            Some(_) => Err(Problem::new(502, "WM3000", "The server answered bytes of a type a view isn't given.")),
            None => Ok(Reply::Json(answer.result)),
        }
    }

    fn fetch_for_view(&self, address: &str) -> Result<Vec<u8>, Problem> {
        self.fetch(address).map_err(|status| match status.as_str() {
            "404 Not Found" => Problem::new(404, "WM5002", "No such file."),
            other => Problem::new(502, "WM5001", "The file couldn't be had.").detail(other.to_owned()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_client_api::Secret;
    use witty_mock_server::{Mock, NAME, views::BOOK, views::MODULE, views::NOT_A_BOOK};

    fn api(mock: &Mock) -> Api {
        Api::resume(mock.url(), NAME.to_owned(), Secret::new("made-up-token"))
    }

    #[test]
    fn a_view_is_described_and_its_files_come_signed_in() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let info = api.module_view(MODULE, "shelf").unwrap();
        assert_eq!((info.title.as_str(), info.reader, info.keeps_playing), ("Shelf", false, false));
        assert!(api.module_view(MODULE, "reader").unwrap().reader);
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
    fn the_bridges_calls_are_made_for_the_person_and_may_answer_bytes() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        let api = api(&mock);
        let params = serde_json::Map::new();
        match api.view_bridge(MODULE, "shelf", "call", &params, None).unwrap() {
            Reply::Json(value) => assert_eq!(value["shelves"][1], "two"),
            Reply::Bytes { .. } => panic!("a call answers JSON"),
        }
        match api.view_bridge(MODULE, "shelf", "image", &params, None).unwrap() {
            Reply::Bytes { kind, data } => assert_eq!((kind.as_str(), &data[1..4]), ("image/png", &b"PNG"[..])),
            Reply::Json(_) => panic!("an image answers bytes"),
        }
        assert_eq!(api.view_bridge(MODULE, "shelf", "nothing", &params, None).unwrap_err().status, 404);
        let said = mock.sent().join("\n");
        assert!(said.contains("\"method\":\"call\""), "{said}");
    }
}
