//! The calls about what there is to tell a profile.

use std::time::Duration;

use serde_json::Value;
use ureq::http::Request;
use bytes::Bytes;

use witty_client_api::types::{
    ListNotificationsQuery, Notification, NotificationChoice, NotificationChoices, NotificationKind, NotificationsRead,
};

use super::{Api, Failed};
use crate::notes::outbox::{self, Did};
use crate::notes::{Ask, Changes, Choice, List, Note};

const LIMIT: Duration = Duration::from_secs(20);

/// What was read, or nothing when the server doesn't have the route.
fn had<T>(answer: Result<T, Failed>) -> Result<Option<T>, Failed> {
    match answer {
        Ok(read) => Ok(Some(read)),
        Err(failed) if failed.status == 404 => Ok(None),
        Err(failed) => Err(failed),
    }
}

/// The server's ids are numbers in quotes; one that isn't can't be kept track of here.
fn note_of(note: Notification) -> Option<Note> {
    Some(Note {
        id: note.id.parse().ok()?,
        title: note.title,
        body: note.body,
        read: note.read,
        link: note.link,
        created_at: note.created_at,
        kind: note.kind.as_str().to_owned(),
        urgent: false,
        show: String::new(),
        lock_title: None,
        count: 0,
        expires_at: None,
        actions: Vec::new(),
    })
}

impl Api {
    fn note_list(&self) -> Result<Option<List>, Failed> {
        let query = ListNotificationsQuery { before: None, limit: Some(20) };
        let list = had(self.attempt_within(LIMIT, async |client| client.list_notifications(&query).await))?;
        Ok(list.map(|list| List {
            notifications: list.notifications.into_iter().filter_map(note_of).collect(),
            unread: i64::from(list.unread),
        }))
    }

    pub fn notes(&self) -> Result<Option<List>, ()> {
        self.note_list().map_err(|failed| {
            log::info!("The notifications couldn't be asked for: {}", failed.words);
        })
    }

    /// One was opened, so it is read. Not being told so harms nothing: it stays new.
    pub fn note_read(&self, id: i64) {
        if let Err(failed) = self.change_notes(&Ask::Read(Some(id))) {
            log::info!("The server didn't hear that a notification was read: {}", failed.words);
        }
    }

    /// A call of the server's that the generated client doesn't have yet, under `/me/notifications`.
    fn note_call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Vec<u8>, Failed> {
        let mut request = Request::builder().method(method).uri(format!("/api/v2/me/notifications{path}"));
        if body.is_some() {
            request = request.header("Content-Type", "application/json");
        }
        let body = body.map(|body| Bytes::from(body.to_string())).unwrap_or_default();
        self.exchange_by(Some(LIMIT), request, body).map(|(bytes, _)| bytes.to_vec())
    }

    /// What is new and gone since a version. A server without that call gives all the unread ones of its list.
    pub fn note_changes(&self, since: Option<i64>) -> Result<Option<Changes>, ()> {
        let path = since.map_or_else(|| "/changes".to_owned(), |since| format!("/changes?since={since}"));
        match self.note_call("GET", &path, None) {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|error| {
                log::warn!("The changes to the notifications can't be read: {error}");
            }),
            Err(failed) if failed.status == 404 => Ok(self.notes()?.map(|list| Changes {
                unread: list.unread,
                notifications: list.notifications.into_iter().filter(|note| !note.read).collect(),
                whole: true,
                ..Changes::default()
            })),
            Err(failed) => {
                log::info!("The notifications couldn't be asked for: {}", failed.words);
                Err(())
            }
        }
    }

    /// One was swiped away or dismissed: gone on every device. Says whether the server heard.
    pub fn note_dismissed(&self, id: i64) -> bool {
        had(self.note_call("DELETE", &format!("/{id}"), None)).is_ok()
    }

    /// Put off: the server brings it again. Says whether the server heard.
    pub fn note_later(&self, id: i64) -> bool {
        let body = serde_json::json!({ "minutes": 60 });
        had(self.note_call("POST", &format!("/{id}/later"), Some(&body))).is_ok()
    }

    /// Tells the server what was done with notices while it couldn't be told.
    pub fn note_waiting(&self, folder: &std::path::Path) {
        let (server, profile) = (self.server(), self.account().unwrap_or_default());
        for (id, did) in outbox::waiting(folder, server, profile) {
            let heard = match did {
                Did::Dismiss => self.note_dismissed(id),
                Did::Later => self.note_later(id),
                Did::Read => self.change_notes(&Ask::Read(Some(id))).is_ok(),
            };
            if heard {
                outbox::told(folder, server, profile, id);
            }
        }
    }

    pub(super) fn note_more(&self) -> Result<Option<Value>, Failed> {
        let read = |path| -> Result<Option<Value>, Failed> {
            Ok(had(self.note_call("GET", path, None))?.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
        };
        // A server with a choice for each device has the rest too.
        let Some(device) = read("/device")? else { return Ok(None) };
        let person = read("/choices")?.unwrap_or_default();
        Ok(Some(serde_json::json!({ "person": person, "device": device })))
    }

    /// Changes some fields of the person's or this device's choices and keeps the others.
    pub(crate) fn put_notes(&self, device: bool, change: &Value) -> Result<(), Failed> {
        let Some(more) = self.note_more()? else { return Ok(()) };
        let mut body = serde_json::Map::new();
        let now = &more[if device { "device" } else { "person" }];
        let keys: &[&str] = if device { &["on", "muted", "permission"] } else { &["choices", "quietHours", "lockScreen"] };
        for key in keys {
            if let Some(value) = change.get(*key).or_else(|| now.get(*key)) {
                body.insert((*key).to_owned(), value.clone());
            }
        }
        let path = if device { "/device" } else { "/choices" };
        self.note_call("PUT", path, Some(&Value::Object(body))).map(drop)
    }

    /// Does something about the notifications, and gives them as they are then.
    pub(super) fn change_notes(&self, ask: &Ask) -> Result<List, Failed> {
        match ask {
            Ask::List => {}
            Ask::Read(id) => {
                // Without any named, all of them are read.
                let body = NotificationsRead { ids: id.map(|id| vec![id.to_string()]) };
                self.attempt_within(LIMIT, async |client| client.read_notifications(&body).await)?;
            }
            Ask::Remove(id) => {
                let id = id.to_string();
                // Gone already is removed too.
                had(self.attempt_within(LIMIT, async |client| client.remove_notification(&id).await))?;
            }
            Ask::Clear => drop(self.attempt_within(LIMIT, async |client| client.clear_notifications().await)?),
        }
        Ok(self.note_list()?.unwrap_or_default())
    }

    pub(super) fn note_choices(&self) -> Result<Option<Vec<Choice>>, Failed> {
        let kept = had(self.attempt_within(LIMIT, async |client| client.get_notification_choices().await))?;
        // A kind this app has no name for is left as the server has it.
        let choice = |choice: NotificationChoice| {
            let kind = serde_json::to_value(choice.kind).ok()?.as_str()?.to_owned();
            (choice.kind != NotificationKind::Unknown).then_some(Choice { kind, on: choice.on })
        };
        Ok(kept.map(|kept| kept.choices.into_iter().filter_map(choice).collect()))
    }

    pub(super) fn set_note_choices(&self, choices: &[Choice]) -> Result<(), Failed> {
        let choice = |choice: &Choice| {
            let kind: NotificationKind = serde_json::from_value(choice.kind.as_str().into()).ok()?;
            (kind != NotificationKind::Unknown).then_some(NotificationChoice { kind, on: choice.on })
        };
        let body = NotificationChoices { choices: choices.iter().filter_map(choice).collect() };
        self.attempt_within(LIMIT, async |client| client.set_notification_choices(&body).await).map(drop)
    }
}
