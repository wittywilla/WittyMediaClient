//! The watch parties' calls.

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Api, Failed, Stream, encode};
use crate::party::pages::Offered;
use crate::party::wire::{Change, Command, Draft, Info, Invite, Join, Pong, Room};
use witty_client_api::types::{Item, ItemKind, ListItemsQuery};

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

    pub(crate) fn change_party(&self, room: &str, change: &Change) -> Result<Room, Failed> {
        self.party("PATCH", &of(room, ""), Some(change))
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

    pub(crate) fn invite_to_party(&self, (room, seat): (&str, &str), accounts: &[String]) -> Result<Invite, Failed> {
        let body = json!({"member": seat, "accounts": accounts});
        self.party("POST", &of(room, "/invites"), Some(&body))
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

    fn inside(&self, parent: &str) -> Result<Vec<Item>, String> {
        let query = ListItemsQuery { parent: Some(parent.to_owned()), limit: Some(200), ..Default::default() };
        let mut inside = self.call(async |client| client.list_items(&query).await)?.items;
        // A season has its episodes and an album its tracks in the order of their numbers.
        inside.sort_by_key(|item| item.index.unwrap_or(i32::MAX));
        Ok(inside)
    }

    /// What is played when a title's page sends the title to a party or to another device: the title itself, with what
    /// comes after it in its season or on its album. A show goes on with the first episode that wasn't watched.
    pub(crate) fn offered(&self, id: &str) -> Result<Offered, String> {
        let item = self.call(async |client| client.get_item(id).await)?;
        let music = matches!(item.kind, ItemKind::Track | ItemKind::Album);
        let name = item.title.clone();
        let (list, at) = match item.kind {
            ItemKind::Episode | ItemKind::Track => {
                let list = item.parent_id.as_deref().and_then(|parent| self.inside(parent).ok()).unwrap_or_default();
                match list.iter().position(|one| one.id == item.id) {
                    Some(at) => (list, at),
                    None => (vec![item], 0),
                }
            }
            ItemKind::Season | ItemKind::Album | ItemKind::Show => {
                let mut lists = Vec::new();
                if item.kind == ItemKind::Show {
                    // The specials come after the seasons.
                    let mut seasons = self.inside(&item.id)?;
                    seasons.sort_by_key(|season| season.index.filter(|at| *at > 0).unwrap_or(i32::MAX));
                    for season in seasons {
                        lists.push(self.inside(&season.id)?);
                        if lists.last().is_some_and(|list| next_of(list).is_some()) {
                            break;
                        }
                    }
                } else {
                    lists.push(self.inside(&item.id)?);
                }
                let next = lists.iter().rev().find_map(|list| Some((list.clone(), next_of(list)?)));
                next.or_else(|| Some((lists.into_iter().find(|list| !list.is_empty())?, 0)))
                    .ok_or("There is nothing to play in it.")?
            }
            _ => (vec![item], 0),
        };
        let Some(first) = list.get(at) else { return Err("There is nothing to play in it.".into()) };
        let title = if first.title == name { name } else { format!("{name} · {}", first.title) };
        Ok(Offered {
            item: first.id.clone(),
            name: title,
            music,
            disc: first.disc.as_ref().map(|disc| (disc.kind, first.source)),
            items: list.iter().map(|one| one.id.clone()).collect(),
            index: at,
        })
    }
}

/// The first that wasn't watched. An album has none, and begins at its beginning.
fn next_of(list: &[Item]) -> Option<usize> {
    list.iter().position(|one| one.progress.as_ref().is_none_or(|progress| !progress.watched))
}
