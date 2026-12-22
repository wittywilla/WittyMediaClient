//! The server's answers about private connections, as its contract has them (`p2p` in its API).
//!
//! Written here until the pinned `witty-client-api` has them.

use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Info {
    pub enabled: bool,
    pub server_id: String,
    pub addrs: Vec<String>,
    pub static_relays: Vec<String>,
    /// Whether the device asked about is on the list for this profile.
    pub enrolled: bool,
}

/// A device that may connect from away.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub connected: bool,
    /// `local`, `direct` or `relayed`, while it is connected.
    pub path: Option<String>,
    /// It never made a request.
    pub pending: bool,
    /// Why it isn't connected, when there is something to say.
    pub why: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Devices {
    pub devices: Vec<Device>,
}

/// An invite. The link is a way in for as long as it lasts, so it is never written to the log.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Invite {
    pub link: String,
    pub expires_in_sec: u64,
    pub id_ending: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Joining {
    pub expires_in_sec: u64,
}
