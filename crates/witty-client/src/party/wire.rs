//! What the app and the server say to each other about watch parties.
//!
//! Written here until the pinned `witty-client-api` has them.

use serde::{Deserialize, Serialize};

/// What the server says of watch parties to this profile.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub enabled: bool,
    pub can_start: bool,
    pub can_join: bool,
    pub limits: Limits,
    /// The parties this profile sits in or is invited to.
    pub rooms: Vec<Listing>,
}

/// The server's own numbers for keeping in step.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Limits {
    /// How many letters and digits a room's code has.
    pub code_length: usize,
    pub ping_every_sec: f64,
    pub drift_still_sec: f64,
    pub drift_settled_sec: f64,
    pub drift_seek_sec: f64,
    pub drift_rate: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            code_length: 6,
            ping_every_sec: 5.0,
            drift_still_sec: 0.12,
            drift_settled_sec: 0.04,
            drift_seek_sec: 3.0,
            drift_rate: 0.03,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Listing {
    pub id: String,
    pub name: String,
    pub host_name: String,
    pub members: u32,
    /// The seat this sign-in has there.
    pub member_id: Option<String>,
    pub invited: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    Host,
    #[default]
    #[serde(other)]
    Everyone,
}

/// How a member's player does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Doing {
    Ready,
    Loading,
    Buffering,
    Lagging,
    Away,
    Blocked,
    TimeUp,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Member {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub host: bool,
    pub you: bool,
    pub state: Doing,
}

/// What the room plays, and where it is.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    /// Goes up with every change.
    pub rev: i64,
    /// Goes up with every command.
    pub seq: i64,
    /// `None` for a title this profile may not see.
    pub item_id: Option<String>,
    pub index: usize,
    /// Where it was, or will be, at `at_ms` of the server's clock.
    pub position_sec: f64,
    pub at_ms: f64,
    pub paused: bool,
    /// It would play, and waits for members that load.
    pub waiting: bool,
    pub rate: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rev: 0,
            seq: 0,
            item_id: None,
            index: 0,
            position_sec: 0.0,
            at_ms: 0.0,
            paused: true,
            waiting: false,
            rate: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Room {
    pub id: String,
    /// The short code people type.
    pub code: String,
    pub name: String,
    pub policy: Policy,
    pub wait_for_all: bool,
    pub host_id: String,
    /// This device's seat.
    pub you: String,
    pub can_control: bool,
    pub blocked: bool,
    pub time_up: bool,
    pub members: Vec<Member>,
    /// Title ids, with an empty word for one this profile may not see.
    pub queue: Vec<String>,
    pub state: State,
}

impl Room {
    pub fn hosting(&self) -> bool {
        !self.you.is_empty() && self.you == self.host_id
    }
}

/// What starts a party.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub items: Vec<String>,
    pub index: usize,
    pub position_sec: f64,
    /// Left out, the server names it after its host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub policy: Policy,
    pub wait_for_all: bool,
    pub window: String,
}

/// What the host changes about a room.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Whose it is is added when it is sent.
    pub member: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<Policy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_for_all: Option<bool>,
}

/// How a party is joined: by one of its code, the secret of an invitation's link, and its id.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Join {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<String>,
    pub window: String,
}

/// An invitation's link, which the server shows once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Invite {
    pub secret: String,
}

/// What a member asks of the room.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    pub member: String,
    /// `play`, `pause`, `seek`, `next`, `previous`, `select`, `rate` or `queue`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue: Option<Vec<String>>,
    /// Refused unless the room is still at this command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub if_seq: Option<i64>,
}

impl Command {
    /// One with nothing but its kind. Whose it is is added when it is sent.
    pub fn new(kind: &str) -> Self {
        Self { kind: kind.into(), ..Self::default() }
    }
}

/// The server's answer to a ping, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Pong {
    pub t0: f64,
    pub t1: f64,
    pub t2: f64,
}

/// Why a room's stream ended: `ended`, `removed`, `replaced`, `not-allowed`, `signed-out` or `disabled`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Closed {
    pub reason: String,
}
