//! The calls about what there is to tell a profile. The generated calls don't have these yet.

use std::time::Duration;

use serde_json::json;

use super::{Api, Failed};
use crate::notes::{Ask, Choice, List};

const LIMIT: Duration = Duration::from_secs(20);
const ALL: &str = "/api/v2/me/notifications";
const LIST: &str = "/api/v2/me/notifications?limit=20";
const CHOICES: &str = "/api/v2/me/notifications/choices";

#[derive(serde::Deserialize)]
struct Choices {
    choices: Vec<Choice>,
}

/// What was read, or nothing when the server doesn't have the route.
fn read<T: serde::de::DeserializeOwned>(answer: Result<bytes::Bytes, Failed>) -> Result<Option<T>, Failed> {
    match answer {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(read) => Ok(Some(read)),
            Err(error) => {
                log::warn!("The notifications can't be read: {error}");
                Ok(None)
            }
        },
        Err(failed) if failed.status == 404 => Ok(None),
        Err(failed) => Err(failed),
    }
}

impl Api {
    pub fn notes(&self) -> Result<Option<List>, ()> {
        read(self.within(LIMIT, "GET", LIST, None)).map_err(|failed| {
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
                let body = id.map_or_else(|| json!({}), |id| json!({ "ids": [id] }));
                self.within(LIMIT, "POST", &format!("{ALL}/read"), Some(&body))?;
            }
            Ask::Remove(id) => match self.within(LIMIT, "DELETE", &format!("{ALL}/{id}"), None) {
                // Gone already is removed too.
                Err(failed) if failed.status == 404 => {}
                other => drop(other?),
            },
            Ask::Clear => drop(self.within(LIMIT, "DELETE", ALL, None)?),
        }
        Ok(read(self.within(LIMIT, "GET", LIST, None))?.unwrap_or_default())
    }

    pub(super) fn note_choices(&self) -> Result<Option<Vec<Choice>>, Failed> {
        Ok(read::<Choices>(self.within(LIMIT, "GET", CHOICES, None))?.map(|kept| kept.choices))
    }

    pub(super) fn set_note_choices(&self, choices: &[Choice]) -> Result<(), Failed> {
        self.within(LIMIT, "PUT", CHOICES, Some(&json!({ "choices": choices }))).map(drop)
    }
}
