//! The calls about what there is to tell a profile. The server keeps the notifications but has no routes for them in its
//! contract yet: these are the ones it should have, and a server without them says 404.

use std::time::Duration;

use serde_json::json;

use super::{Api, Failed};
use crate::notes::{Choice, List};

const LIMIT: Duration = Duration::from_secs(20);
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

    pub(super) fn note_choices(&self) -> Result<Option<Vec<Choice>>, Failed> {
        Ok(read::<Choices>(self.within(LIMIT, "GET", CHOICES, None))?.map(|kept| kept.choices))
    }

    pub(super) fn set_note_choices(&self, choices: &[Choice]) -> Result<(), Failed> {
        self.within(LIMIT, "PUT", CHOICES, Some(&json!({ "choices": choices }))).map(drop)
    }
}
