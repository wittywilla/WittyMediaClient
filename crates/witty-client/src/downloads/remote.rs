//! What the app asks of the server to keep a title on this device.
//!
//! **Missing from `witty-client-api`:** the server has no call for saving a title to a device yet, so the four below
//! are written by hand against the contract proposed in docs/RUST-REBUILD.md ("Downloads and offline"), and the
//! made-up server answers them. A server that answers 404 or 501 to the first two is asked for the title as it is
//! with the generated playback call instead, which is the only size it can offer. What *is* generated is used:
//! `get_item` for a title's words and place, `start_playback` for the file as it is, and `save_progress` for sending
//! back where this device got to.

use std::collections::BTreeMap;

use bytes::Bytes;
use serde::Deserialize;
use ureq::http::Request;
use witty_client_api::types::{PlaybackMethod, PlaybackRequest};

use crate::api::{Api, Failed};
use crate::device;

/// The sizes a title can be kept at, and what the server says about keeping it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Offer {
    #[serde(default)]
    pub title: String,
    /// `film`, `episode`, `music`...
    #[serde(default)]
    pub kind: String,
    #[serde(rename = "runtimeMs", default)]
    pub runtime_ms: Option<i64>,
    /// Whether it has a picture. A song hasn't.
    #[serde(rename = "hasVideo", default = "yes")]
    pub has_video: bool,
    /// Where this account got to, so that the copy starts there.
    #[serde(rename = "positionMs", default)]
    pub position_ms: i64,
    pub options: Vec<Choice>,
    /// How long a copy lasts before it has to be asked for again, when the server has such a rule.
    #[serde(rename = "expiresDays", default)]
    pub expires_days: Option<u32>,
}

fn yes() -> bool {
    true
}

/// One size.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Choice {
    pub quality: String,
    pub label: String,
    #[serde(default)]
    pub bytes: Option<u64>,
}

/// The file to fetch.
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Source {
    /// An address of the server's, as the playback call gives them: whole, or only a path.
    pub url: String,
    #[serde(default)]
    pub bytes: Option<u64>,
    #[serde(rename = "contentType", default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub extension: Option<String>,
    /// When the server's licence for the copy ends, in seconds since 1970.
    #[serde(rename = "expiresAt", default)]
    pub expires_at: Option<u64>,
    /// The playback to end once the file is here, when the file is the playback's own.
    #[serde(skip)]
    pub stop: Option<String>,
}

/// What the server says of copies that were kept.
#[derive(Deserialize, Default)]
pub struct Renewal {
    #[serde(default)]
    pub items: BTreeMap<String, Renewed>,
}

#[derive(Deserialize)]
pub struct Renewed {
    #[serde(rename = "expiresAt", default)]
    pub expires_at: Option<u64>,
    /// The server no longer lets this account keep it: a new limit, or the title was taken away.
    #[serde(default)]
    pub revoked: bool,
}

/// Whether a failure is the server saying it has no such call.
fn missing(failed: &Failed) -> bool {
    matches!(failed.status, 404 | 501)
}

fn unreadable(error: &serde_json::Error) -> String {
    log::warn!("An answer about downloads that can't be read: {error}");
    "The server's answer can't be read. The server or this app may need an update.".to_owned()
}

impl Api {
    /// The sizes a title can be kept at. A server without the call offers the title as it is.
    pub fn offer(&self, item: &str) -> Result<Offer, String> {
        let path = format!("/api/v2/offline/items/{}", encode(item));
        match self.exchange_raw(Request::get(path), Bytes::new()) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| unreadable(&error)),
            Err(failed) if missing(&failed) => self.offer_as_it_is(item),
            Err(failed) => Err(failed.words),
        }
    }

    /// What can be said of a title with the generated calls only: its words, and the one size there is.
    fn offer_as_it_is(&self, item: &str) -> Result<Offer, String> {
        let found = self.call(async |client| client.get_item(item).await).ok();
        let kind = found.as_ref().map_or("", |found| found.kind.as_str());
        Ok(Offer {
            title: found.as_ref().map_or_else(|| format!("Title {item}"), |found| found.title.clone()),
            has_video: !matches!(kind, "track"),
            kind: kind.to_owned(),
            runtime_ms: found.as_ref().and_then(|found| found.runtime_ms),
            position_ms: found
                .as_ref()
                .and_then(|found| found.progress.as_ref())
                .map_or(0, |progress| progress.position_ms),
            options: vec![Choice { quality: "original".into(), label: "As it is".into(), bytes: None }],
            expires_days: None,
        })
    }

    /// Where to fetch a title at a size from. The address works for a while, so it is asked for again at each resume.
    pub fn source(&self, item: &str, quality: &str) -> Result<Source, String> {
        let path = format!("/api/v2/offline/items/{}", encode(item));
        let body = Bytes::from(serde_json::json!({"quality": quality}).to_string());
        let request = Request::post(path).header("Content-Type", "application/json");
        let mut source = match self.exchange_raw(request, body) {
            Ok(bytes) => serde_json::from_slice::<Source>(&bytes).map_err(|error| unreadable(&error))?,
            Err(failed) if missing(&failed) && quality == "original" => return self.source_as_it_is(item),
            Err(failed) => return Err(failed.words),
        };
        source.url = self.same_server(&source.url)?;
        Ok(source)
    }

    /// The file as it is, from the generated playback: only possible when the server doesn't have to convert it.
    fn source_as_it_is(&self, item: &str) -> Result<Source, String> {
        let body = PlaybackRequest {
            device: device::plays(),
            position_ms: Some(0),
            max_bitrate_kbps: None,
            audio_track: None,
            subtitle_track: None,
        };
        let playback = self.call(async |client| client.start_playback(item, &body).await)?;
        if playback.method != PlaybackMethod::Direct {
            let stop = playback.id.clone();
            let _ = self.stop(&stop);
            return Err("This title would have to be converted to be saved. The server can't do that yet.".into());
        }
        Ok(Source {
            url: self.same_server(playback.url.expose())?,
            bytes: None,
            content_type: Some(playback.mime_type),
            extension: None,
            expires_at: None,
            stop: Some(playback.id),
        })
    }

    /// An address that is the signed-in server's, whole. A page of one server can't send the sign-in to another.
    fn same_server(&self, url: &str) -> Result<String, String> {
        if url.starts_with("http://") || url.starts_with("https://") {
            return if url.starts_with(&format!("{}/", self.server())) {
                Ok(url.to_owned())
            } else {
                Err("The server pointed somewhere else for the file, so it wasn't fetched.".into())
            };
        }
        Ok(self.url(url))
    }

    /// Asks the server whether the copies still stand, and until when.
    pub fn renew(&self, items: &[String]) -> Result<Renewal, String> {
        let request = Request::post("/api/v2/offline/renew").header("Content-Type", "application/json");
        let body = Bytes::from(serde_json::json!({"items": items}).to_string());
        match self.exchange_raw(request, body) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| unreadable(&error)),
            // A server that doesn't set rules has nothing to renew.
            Err(failed) if missing(&failed) => Ok(Renewal::default()),
            Err(failed) => Err(failed.words),
        }
    }

    /// Whether this profile may keep downloads: `features.downloads` of what it may do. Not saying is yes.
    pub fn downloads_allowed(&self) -> Result<bool, String> {
        let request = Request::get("/api/v2/me/limits");
        match self.exchange_raw(request, Bytes::new()) {
            Ok(bytes) => {
                let said: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| unreadable(&error))?;
                Ok(said["features"]["downloads"].as_bool().unwrap_or(true))
            }
            Err(failed) if missing(&failed) => Ok(true),
            Err(failed) => Err(failed.words),
        }
    }
}

/// A word safe to put in an address.
fn encode(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for byte in word.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
