//! The calls about what the server is doing. Pausing, taking up again, trying again and cancelling are for administrators, and offered
//! only for a task the server says can do them.

use std::time::Duration;

use witty_client_api::types::TaskState;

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
        let list = self.attempt_within(LIMIT, async |client| client.list_tasks().await)?;
        Ok(list.tasks.into_iter().map(task_of).collect())
    }

    /// Tells a task to `pause`, `resume`, `cancel` or `retry`.
    pub fn tell_task(&self, id: &str, what: &str) -> Result<(), Failed> {
        match what {
            "pause" => self.attempt_within(LIMIT, async |client| client.pause_task(id).await).map(drop),
            "resume" => self.attempt_within(LIMIT, async |client| client.resume_task(id).await).map(drop),
            "retry" => self.attempt_within(LIMIT, async |client| client.retry_task(id).await).map(drop),
            _ => self.attempt_within(LIMIT, async |client| client.cancel_task(id).await),
        }
    }
}

/// The server says with one word whether a task can be held and let go on.
fn task_of(task: witty_client_api::types::Task) -> Task {
    Task {
        can_pause: task.can_pause && task.state == TaskState::Running,
        can_resume: task.can_pause && task.state == TaskState::Paused,
        can_cancel: None,
        can_retry: task.can_retry,
        state: serde_json::to_value(task.state)
            .ok()
            .and_then(|state| state.as_str().map(str::to_owned))
            .unwrap_or_default(),
        id: task.id,
        kind: task.kind,
        title: task.title,
        percent: task.percent,
        detail: task.detail,
        ended_at: task.ended_at,
        done: task.done,
        total: task.total,
        unit: task.unit,
        by: task.by,
        fix: None,
    }
}
