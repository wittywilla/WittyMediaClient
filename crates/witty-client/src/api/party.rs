//! The watch parties' calls.

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Api, Failed, Stream, encode};
use crate::party::wire::{Command, Draft, Info, Join, Policy, Pong, Room};

const BASE: &str = "/api/v2/syncplay";
const PATIENCE: Duration = Duration::from_secs(15);

fn unreadable(error: impl std::fmt::Display) -> Failed {
    log::warn!("An answer about watch parties that can't be read: {error}");
    let words = "The server's answer can't be read. The server or this app may need an update.".into();
    Failed { words, status: 0, code: String::new(), field: None, current: None }
}

fn of(room: &str, what: &str) -> String {
    format!("/rooms/{}{what}", encode(room))
}

impl Api {
    fn party_quiet(&self, method: &str, path: &str, body: Option<&impl Serialize>) -> Result<bytes::Bytes, Failed> {
        let body = body.map(serde_json::to_value).transpose().map_err(unreadable)?;
        self.within(PATIENCE, method, &format!("{BASE}{path}"), body.as_ref())
    }

    fn party<T: DeserializeOwned>(&self, method: &str, path: &str, body: Option<&impl Serialize>) -> Result<T, Failed> {
        serde_json::from_slice(&self.party_quiet(method, path, body)?).map_err(unreadable)
    }

    pub(crate) fn party_info(&self) -> Result<Info, Failed> {
        self.party("GET", "", None::<&()>)
    }

    pub(crate) fn start_party(&self, draft: &Draft) -> Result<Room, Failed> {
        self.party("POST", "/rooms", Some(draft))
    }

    pub(crate) fn join_party(&self, join: &Join) -> Result<Room, Failed> {
        self.party("POST", "/join", Some(join))
    }

    pub(crate) fn party_events(&self, room: &str, seat: &str) -> Stream {
        self.open_stream(&format!("{BASE}{}?member={}", of(room, "/events"), encode(seat)), None)
    }

    pub(crate) fn change_party(
        &self,
        (room, seat): (&str, &str),
        policy: Option<Policy>,
        wait_for_all: Option<bool>,
    ) -> Result<Room, Failed> {
        let mut body = json!({"member": seat});
        if let Some(policy) = policy {
            body["policy"] = json!(policy);
        }
        if let Some(wait) = wait_for_all {
            body["waitForAll"] = json!(wait);
        }
        self.party("PATCH", &of(room, ""), Some(&body))
    }

    pub(crate) fn tell_party(&self, room: &str, command: &Command) -> Result<Room, Failed> {
        self.party("POST", &of(room, "/commands"), Some(command))
    }

    pub(crate) fn report_party(&self, (room, seat): (&str, &str), ready: bool, rev: i64) -> Result<(), Failed> {
        let state = if ready { "ready" } else { "buffering" };
        let body = json!({"member": seat, "state": state, "rev": rev});
        self.party_quiet("POST", &of(room, "/report"), Some(&body)).map(drop)
    }

    /// `now` is this device's clock, in milliseconds, and `trip` how long the last ping took.
    pub(crate) fn ping_party(&self, (room, seat): (&str, &str), now: f64, trip: Option<f64>) -> Result<Pong, Failed> {
        let mut body = json!({"member": seat, "t0": now});
        if let Some(trip) = trip {
            body["rttMs"] = json!(trip);
        }
        self.party("POST", &of(room, "/ping"), Some(&body))
    }

    pub(crate) fn invite_to_party(&self, (room, seat): (&str, &str), accounts: &[String]) -> Result<(), Failed> {
        let body = json!({"member": seat, "accounts": accounts});
        self.party_quiet("POST", &of(room, "/invites"), Some(&body)).map(drop)
    }

    pub(crate) fn hand_over_party(&self, (room, seat): (&str, &str), to: &str) -> Result<(), Failed> {
        self.party_quiet("POST", &of(room, "/host"), Some(&json!({"member": seat, "to": to}))).map(drop)
    }

    pub(crate) fn kick_from_party(&self, (room, seat): (&str, &str), whom: &str) -> Result<(), Failed> {
        self.party_quiet("POST", &of(room, "/kick"), Some(&json!({"member": seat, "whom": whom}))).map(drop)
    }

    pub(crate) fn leave_party(&self, (room, seat): (&str, &str)) -> Result<(), Failed> {
        self.party_quiet("POST", &of(room, "/leave"), Some(&json!({"member": seat}))).map(drop)
    }

    pub(crate) fn end_party(&self, (room, seat): (&str, &str)) -> Result<(), Failed> {
        let path = format!("{}?member={}", of(room, ""), encode(seat));
        self.party_quiet("DELETE", &path, None::<&Value>).map(drop)
    }
}
