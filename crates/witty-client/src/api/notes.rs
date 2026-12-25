//! The calls about what there is to tell a profile.

use std::time::Duration;

use serde_json::Value;

use witty_client_api::types::{
    ListNotificationChangesQuery, ListNotificationsQuery, Notification, NotificationActionKind, NotificationChoice,
    NotificationChoices, NotificationDeviceChange, NotificationKind, NotificationLater, NotificationsRead,
};

use super::{Api, Failed};
use crate::notes::outbox::{self, Did};
use crate::notes::system::{Action, Button};
use crate::notes::{is_invited, Ask, Changes, Choice, List, Note};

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
    let mut link = note.link;
    let actions = note.actions.into_iter().filter_map(|offer| {
        let action = match offer.kind {
            NotificationActionKind::Open => Action::Open,
            NotificationActionKind::Play => Action::Play,
            NotificationActionKind::Later => Action::Later,
            NotificationActionKind::Accept => Action::Accept,
            NotificationActionKind::Dismiss => Action::Dismiss,
            NotificationActionKind::Answer => Action::Answer,
            NotificationActionKind::Unknown => return None,
        };
        // An answer button with nothing to send is not offered.
        let answer = offer.answer.filter(|answer| !answer.is_empty());
        if action == Action::Answer && answer.is_none() {
            return None;
        }
        // Pressing the notice goes where its button does, when it names no page itself.
        link = link.take().or(offer.link);
        Some(Button { action, label: offer.title, item: offer.item.or_else(|| note.item.clone()), answer })
    });
    let mut actions: Vec<Button> = actions.take(3).collect();
    // Who comes in is decided only where the number is asked for, so a notice of it offers that page or nothing.
    if is_invited(link.as_deref()) {
        let button = |action, label: &str| Button { action, label: label.into(), item: None, answer: None };
        actions = vec![button(Action::Open, "Open"), button(Action::Later, "Not now")];
    }
    Some(Note {
        id: note.id.parse().ok()?,
        title: note.title,
        body: note.body,
        read: note.read,
        link,
        created_at: note.created_at,
        kind: note.kind.as_str().to_owned(),
        urgent: note.urgent,
        show: note.show.as_str().to_owned(),
        lock_title: note.lock_title,
        count: u32::try_from(note.count).unwrap_or_default(),
        expires_at: note.expires_at,
        actions,
    })
}

impl Api {
    fn note_list(&self) -> Result<Option<List>, Failed> {
        let query = ListNotificationsQuery { before: None, limit: Some(100) };
        let list = had(self.attempt_within(LIMIT, async |client| client.list_notifications(&query).await))?;
        Ok(list.map(|list| List {
            notifications: list.notifications.into_iter().filter_map(note_of).collect(),
            unread: i64::from(list.unread),
        }))
    }

    /// One was opened, so it is read. Not being told so harms nothing: it stays new.
    pub fn note_read(&self, id: i64) {
        if let Err(failed) = self.change_notes(&Ask::Read(Some(id))) {
            log::info!("The server didn't hear that a notification was read: {}", failed.words);
        }
    }

    /// What is new and gone since a version. `None` when the server has no notifications.
    pub fn note_changes(&self, since: Option<i64>) -> Result<Option<Changes>, ()> {
        let query = ListNotificationChangesQuery { since: since.map(|since| since.to_string()) };
        let changes = had(self.attempt_within(LIMIT, async |client| client.list_notification_changes(&query).await));
        let changes = changes.map_err(|failed| {
            log::info!("The notifications couldn't be asked for: {}", failed.words);
        })?;
        let Some(changes) = changes else { return Ok(None) };
        let version = changes.version.parse().map_err(|_| {
            log::warn!("The version of the notifications can't be read");
        })?;
        Ok(Some(Changes {
            version,
            notifications: changes.notifications.into_iter().filter_map(note_of).collect(),
            gone: changes.gone.iter().filter_map(|id| id.parse().ok()).collect(),
            whole: changes.whole,
            unread: i64::from(changes.unread),
        }))
    }

    /// One was swiped away or dismissed: gone on every device. Says whether the server heard.
    pub fn note_dismissed(&self, id: i64) -> bool {
        let id = id.to_string();
        had(self.attempt_within(LIMIT, async |client| client.remove_notification(&id).await)).is_ok()
    }

    /// The answer a notice's button gives, as the server takes it. Says whether the server heard.
    pub fn note_answer(&self, id: i64, answer: &str) -> bool {
        if answer.is_empty() || answer.len() > 20 {
            return false;
        }
        let path = format!("/api/v2/me/notifications/{id}/answer");
        let body = serde_json::json!({ "answer": answer });
        self.within(LIMIT, "POST", &path, Some(&body)).is_ok()
    }

    /// Put off: the server brings it again. Says whether the server heard.
    pub fn note_later(&self, id: i64) -> bool {
        let (id, body) = (id.to_string(), NotificationLater { minutes: 60 });
        had(self.attempt_within(LIMIT, async |client| client.remind_notification_later(&id, &body).await)).is_ok()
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

    /// The choices beyond the kinds: quiet hours and the locked screen (`person`), and this device's.
    pub(super) fn note_more(&self) -> Result<Option<Value>, Failed> {
        let device = had(self.attempt_within(LIMIT, async |client| client.get_notification_device().await))?;
        let Some(device) = device else { return Ok(None) };
        let person = had(self.attempt_within(LIMIT, async |client| client.get_notification_choices().await))?;
        Ok(Some(serde_json::json!({ "person": person, "device": device })))
    }

    /// Changes the named fields of the person's or this device's choices; the server keeps the others.
    pub(crate) fn put_notes(&self, device: bool, change: &Value) -> Result<(), Failed> {
        let unreadable = |error: serde_json::Error| Failed {
            words: "That choice can't be sent to the server.".into(),
            status: 0,
            code: error.to_string(),
            field: None,
            current: None,
        };
        let mut change = change.clone();
        if device {
            // A kind this app has no name for can't be said back.
            if let Some(muted) = change.get_mut("muted").and_then(Value::as_array_mut) {
                muted.retain(|kind| kind != "unknown");
            }
            let body: NotificationDeviceChange = serde_json::from_value(change).map_err(unreadable)?;
            self.attempt_within(LIMIT, async |client| client.set_notification_device(&body).await).map(drop)
        } else {
            // No kind is named, so each stays as it is.
            if let Some(change) = change.as_object_mut() {
                change.entry("choices").or_insert_with(|| Value::Array(Vec::new()));
            }
            let body: NotificationChoices = serde_json::from_value(change).map_err(unreadable)?;
            self.attempt_within(LIMIT, async |client| client.set_notification_choices(&body).await).map(drop)
        }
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
        let choices = choices.iter().filter_map(choice).collect();
        let body = NotificationChoices { choices, quiet_hours: None, lock_screen: None };
        self.attempt_within(LIMIT, async |client| client.set_notification_choices(&body).await).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_of_somebody_at_the_door_lets_nobody_in_and_vouches_for_nobody() {
        let note: Notification = serde_json::from_value(serde_json::json!({
            "id": "4", "kind": "signins", "title": "Phone wants to come in", "link": "/settings/p2p", "count": 1,
            "show": "alert", "urgent": false, "read": false, "createdAt": "2030-01-01T12:00:00Z",
            "actions": [{"kind": "open", "title": "Look at your sign-ins", "link": "/settings/p2p"},
                        {"kind": "dismiss", "title": "It was me"}],
        }))
        .expect("a notification");
        let actions = note_of(note).expect("a note").actions;
        let offered: Vec<_> = actions.iter().map(|one| (one.action, one.label.as_str())).collect();
        assert_eq!(offered, [(Action::Open, "Open"), (Action::Later, "Not now")]);
    }
}
