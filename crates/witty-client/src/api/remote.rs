//! The remote control's calls: this device as one others play on, and commands to the others.

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Api, Failed, Stream, encode};
use crate::device;
use crate::remote::rules::capabilities;
use crate::remote::wire::{Announce, Announced, Answer, Command, Info, Sent, State, VERSION};

const BASE: &str = "/api/v2/remote-control";
/// A device may take a while to open a title, and the server waits for it.
const PATIENCE: Duration = Duration::from_secs(30);

fn unreadable(error: impl std::fmt::Display) -> Failed {
    log::warn!("An answer about remote control that can't be read: {error}");
    let words = "The server's answer can't be read. The server or this app may need an update.".into();
    Failed { words, status: 0, code: String::new(), field: None, current: None }
}

impl Api {
    fn remote<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<T, Failed> {
        let answer = self.remote_quiet(method, path, body)?;
        serde_json::from_slice(&answer).map_err(unreadable)
    }

    fn remote_quiet(&self, method: &str, path: &str, body: Option<&impl Serialize>) -> Result<bytes::Bytes, Failed> {
        let body = body.map(serde_json::to_value).transpose().map_err(unreadable)?;
        self.within(PATIENCE, method, &format!("{BASE}{path}"), body.as_ref())
    }

    pub(crate) fn remote_info(&self) -> Result<Info, Failed> {
        self.remote("GET", "", None::<&()>)
    }

    /// Makes this device known. `before` is the id it had, to come back as the same one, or empty.
    pub(crate) fn announce(&self, kind: &str, before: &str) -> Result<Announced, Failed> {
        let body = Announce {
            v: VERSION,
            device_id: Some(before).filter(|id| !id.is_empty()),
            name: device::name(),
            kind,
            capabilities: capabilities(),
        };
        self.remote("POST", "/devices", Some(&body))
    }

    pub(crate) fn remote_channel(&self, id: &str) -> Stream {
        self.open_stream(&format!("{BASE}/devices/{}/channel", encode(id)), None)
    }

    pub(crate) fn remote_events(&self) -> Stream {
        self.open_stream(&format!("{BASE}/events"), None)
    }

    pub(crate) fn report_remote(&self, id: &str, state: &State) -> Result<(), Failed> {
        self.remote_quiet("POST", &format!("/devices/{}/state", encode(id)), Some(state)).map(drop)
    }

    pub(crate) fn answer_remote(&self, id: &str, answer: &Answer) -> Result<(), Failed> {
        self.remote_quiet("POST", &format!("/devices/{}/ack", encode(id)), Some(answer)).map(drop)
    }

    pub(crate) fn forget_remote(&self, id: &str) -> Result<(), Failed> {
        self.remote_quiet("DELETE", &format!("/devices/{}", encode(id)), None::<&()>).map(drop)
    }

    /// Asks a device to do something, and waits for what it says.
    pub(crate) fn send_remote(&self, id: &str, command: &Command) -> Result<Sent, String> {
        let path = format!("/devices/{}/commands", encode(id));
        self.remote("POST", &path, Some(command)).map_err(|failed| failed.words)
    }

    /// Where the picture of a title is: its own, or for an episode its scene.
    pub(crate) fn poster_of(&self, item: &str) -> Option<String> {
        let pictures = self.call(async |client| client.get_item(item).await).ok()?.pictures?;
        self.picture_url(&pictures.poster.or(pictures.thumbnail)?)
    }
}
