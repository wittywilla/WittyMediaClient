//! The calls about what there is to tell a profile.

use std::time::Duration;

use witty_client_api::types::{
    ListNotificationsQuery, Notification, NotificationChoice, NotificationChoices, NotificationKind, NotificationsRead,
};

use super::{Api, Failed};
use crate::notes::{Ask, Choice, List, Note};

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
