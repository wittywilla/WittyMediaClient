//! The calls about what the server is doing. The contract has the list and cancelling; pausing, taking up again and trying
//! again are the routes it should have, offered only for a task the server says can do them.

use std::time::Duration;

use super::{Api, Failed};
use crate::activity::Task;
use crate::features::Features;

const LIMIT: Duration = Duration::from_secs(15);

impl Api {
    /// The server's version, and what it has of what not every server has.
    pub fn told(&self) -> Result<(Option<String>, Features), Failed> {
        let bytes = self.within(LIMIT, "GET", "/api/v2/server", None)?;
        let version = serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|server| server.get("version")?.as_str().map(str::to_owned));
        Ok((version, Features::read(&bytes)))
    }

    pub fn tasks(&self) -> Result<Vec<Task>, Failed> {
        let bytes = self.within(LIMIT, "GET", "/api/v2/tasks", None)?;
        match serde_json::from_slice::<crate::activity::List>(&bytes) {
            Ok(list) => Ok(list.tasks),
            Err(error) => {
                log::warn!("The server's tasks can't be read: {error}");
                Ok(Vec::new())
            }
        }
    }

    /// Tells a task to `pause`, `resume`, `cancel` or `retry`.
    pub fn tell_task(&self, id: &str, what: &str) -> Result<(), Failed> {
        let id: String = url::form_urlencoded::byte_serialize(id.as_bytes()).collect();
        self.within(LIMIT, "POST", &format!("/api/v2/tasks/{id}/{what}"), None).map(drop)
    }
}
