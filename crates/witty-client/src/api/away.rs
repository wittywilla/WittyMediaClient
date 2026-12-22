//! The calls about private connections: whether the server has them, the devices that may use them, and invites.

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Api, Failed, encode};
use crate::away::wire::{Device, Devices, Info, Invite, Joining};

const BASE: &str = "/api/v2/p2p";
const PATIENCE: Duration = Duration::from_secs(20);

/// Who an invite is for and what proves that it may be made: for a device that signs in as an administrator, the
/// administrator's password again, and the code of two-step sign-in.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Proof {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub password: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub two_factor_code: String,
    /// The code a television shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

fn unreadable(error: impl std::fmt::Display) -> Failed {
    log::warn!("An answer about private connections that can't be read: {error}");
    let words = "The server's answer can't be read. The server or this app may need an update.".into();
    Failed { words, status: 0, code: String::new(), field: None, current: None }
}

impl Api {
    fn roaming<T: DeserializeOwned>(&self, method: &str, path: &str, body: Option<&Value>) -> Result<T, Failed> {
        let answer = self.within(PATIENCE, method, &format!("{BASE}{path}"), body)?;
        serde_json::from_slice(&answer).map_err(unreadable)
    }

    pub(crate) fn away_info(&self, device: &str) -> Result<Info, Failed> {
        let query = if device.is_empty() { String::new() } else { format!("?device={}", encode(device)) };
        self.roaming("GET", &query, None)
    }

    pub(crate) fn away_devices(&self) -> Result<Vec<Device>, Failed> {
        self.roaming::<Devices>("GET", "/devices", None).map(|list| list.devices)
    }

    /// Puts this device on the list, under the profile it is signed in as.
    pub(crate) fn add_away_device(&self, id: &str, name: &str, platform: &str) -> Result<Device, Failed> {
        self.roaming("POST", "/devices", Some(&json!({"id": id, "name": name, "platform": platform})))
    }

    pub(crate) fn remove_away_device(&self, id: &str) -> Result<(), Failed> {
        self.within(PATIENCE, "DELETE", &format!("{BASE}/devices/{}", encode(id)), None).map(drop)
    }

    pub(crate) fn invite_from_away(&self, proof: &Proof) -> Result<Invite, Failed> {
        self.roaming("POST", "/invite", Some(&serde_json::to_value(proof).map_err(unreadable)?))
    }

    /// Signs in a television that shows a code.
    pub(crate) fn join_from_away(&self, proof: &Proof) -> Result<Joining, Failed> {
        self.roaming("POST", "/join", Some(&serde_json::to_value(proof).map_err(unreadable)?))
    }
}
