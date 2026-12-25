//! What the server is doing: its tasks, as the button at the corner of a page counts them and the page about them shows
//! them. The asking is in `app/doing.rs`.

use serde::Deserialize;

use crate::people::when;
use crate::settings::{Chip, Item, Press, Tone};
use crate::words::tr;

/// A task as the server tells it. Whether it can be paused, taken up again or tried again is said by the server for each
/// of them: one that says nothing about it can't be.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Task {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub state: String,
    pub percent: Option<i32>,
    pub detail: Option<String>,
    pub ended_at: Option<String>,
    pub done: Option<i64>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub by: Option<String>,
    pub can_pause: bool,
    pub can_resume: bool,
    pub can_cancel: Option<bool>,
    pub can_retry: bool,
    /// What to do about it, when it failed.
    pub fix: Option<String>,
}

impl Task {
    fn is_running(&self) -> bool {
        self.state == "running"
    }

    /// Started, and not over: a paused one is too.
    fn is_open(&self) -> bool {
        matches!(self.state.as_str(), "running" | "paused" | "queued")
    }

    fn state_words(&self) -> String {
        match self.state.as_str() {
            "running" => self.percent.map_or_else(|| tr("Running"), |percent| format!("{percent}%")),
            "paused" => tr("Paused"),
            "queued" => tr("Waiting"),
            "done" => tr("Done"),
            "failed" => tr("Failed"),
            "cancelled" => tr("Canceled"),
            "interrupted" => tr("Interrupted"),
            other => other.to_owned(),
        }
    }

    fn counted(&self) -> Option<String> {
        let unit = self.unit.as_deref().unwrap_or_default();
        match (self.done, self.total) {
            (Some(done), Some(total)) => Some(format!("{done} of {total} {unit}").trim_end().to_owned()),
            (Some(done), None) => Some(format!("{done} {unit}").trim_end().to_owned()),
            _ => None,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct List {
    #[serde(default)]
    pub tasks: Vec<Task>,
}

/// What a press on the page asks.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    History(bool),
    Failed(bool),
    /// `pause`, `resume`, `cancel` or `retry`, of a task.
    Tell(String, &'static str),
}

/// What is known of the tasks, and which of them the page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// `None`: they weren't told yet.
    pub tasks: Option<Vec<Task>>,
    /// The server didn't answer the last time.
    pub lost: bool,
    pub history: bool,
    pub failed: bool,
    /// The account may change them.
    pub admin: bool,
}

/// The average of what is known, over all that is running.
fn average(tasks: &[&Task]) -> Option<i32> {
    let known: Vec<i32> = tasks.iter().filter_map(|task| task.percent).collect();
    (!known.is_empty()).then(|| known.iter().sum::<i32>() / known.len() as i32)
}

impl Kept {
    fn open(&self) -> Vec<&Task> {
        self.tasks.iter().flatten().filter(|task| task.is_open()).collect()
    }

    pub fn busy(&self) -> bool {
        self.tasks.iter().flatten().any(Task::is_running)
    }

    /// How many tasks the button counts and how far they are, together. `None`: there is no button.
    pub fn button(&self) -> Option<(usize, Option<i32>)> {
        let open = self.open();
        (!open.is_empty()).then(|| (open.len(), average(&open)))
    }

    /// What the page holds.
    pub fn items(&self) -> Vec<Item> {
        let tell = |what: Do| Press::Tasks(what);
        let open = self.open();
        let now = if open.is_empty() { tr("Now") } else { format!("{} {}", tr("Now"), open.len()) };
        let mut items = Vec::new();
        if self.lost {
            let words = "Reconnecting to the server. This may be out of date.";
            items.push(Item::Text(words.into(), Tone::Bad));
        }
        if !self.admin {
            let words = "You can see what the server is doing here. Only an administrator can change it.";
            items.push(Item::Text(words.into(), Tone::Quiet));
        }
        if self.admin {
            // Task by task, with the server's own log beside them.
            let press = Press::Route("/activity".into());
            let settings = Press::Route("/settings/activity".into());
            items.push(Item::Chips(vec![
                Chip::new("Activity on the server", press),
                Chip::new("Activity settings", settings),
            ]));
        }
        items.push(Item::Chips(vec![
            Chip::new(now, tell(Do::History(false))).chosen(!self.history),
            Chip::new("History", tell(Do::History(true))).chosen(self.history),
        ]));
        let Some(tasks) = &self.tasks else {
            if !self.lost {
                items.push(Item::Text("Loading…".into(), Tone::Quiet));
            }
            return items;
        };
        if self.history {
            self.past(tasks, &mut items)
        } else {
            self.present(&open, &mut items)
        }
        items
    }

    fn present(&self, open: &[&Task], items: &mut Vec<Item>) {
        if open.is_empty() {
            items.push(Item::Text("Nothing is running now.".into(), Tone::Quiet));
        }
        let mut names: Vec<&str> = Vec::new();
        for task in open {
            if !names.contains(&task.title.as_str()) {
                names.push(&task.title);
            }
        }
        for name in names {
            let group: Vec<&Task> = open.iter().copied().filter(|task| task.title == name).collect();
            items.push(Item::Heading(match (group.len(), average(&group)) {
                (1, _) => name.to_owned(),
                (count, Some(percent)) => format!("{name}: {count}, {percent}%"),
                (count, None) => format!("{name}: {count}"),
            }));
            for task in group {
                let by = task.by.as_ref().map(|by| format!("started by {by}"));
                let parts = [Some(task.state_words()), task.counted(), by];
                let words: Vec<String> = parts.into_iter().flatten().collect();
                items.push(Item::Text(words.join(" · "), Tone::Plain));
                if task.percent.is_some() || task.is_running() {
                    items.push(Item::Progress(task.percent, name.to_owned()));
                }
                if let Some(detail) = task.detail.as_ref().filter(|detail| !detail.is_empty()) {
                    items.push(Item::Text(detail.clone(), Tone::Quiet));
                }
                let mut chips = Vec::new();
                let mut chip = |may: bool, words: &str, what: &'static str| {
                    if may && self.admin {
                        let press = tell_task(task, what);
                        chips.push(Chip::new(words, press).spoken(format!("{words}: {name}")));
                    }
                };
                chip(task.can_pause, "Pause", "pause");
                chip(task.can_resume, "Resume", "resume");
                chip(task.can_cancel.unwrap_or_else(|| task.is_running()), "Cancel", "cancel");
                if !chips.is_empty() {
                    items.push(Item::Chips(chips));
                }
            }
        }
    }

    fn past(&self, tasks: &[Task], items: &mut Vec<Item>) {
        items.push(Item::Chips(vec![
            Chip::new("All", Press::Tasks(Do::Failed(false))).chosen(!self.failed),
            Chip::new("Failed", Press::Tasks(Do::Failed(true))).chosen(self.failed),
        ]));
        let over: Vec<&Task> =
            tasks.iter().filter(|task| !task.is_open() && (!self.failed || task.state == "failed")).collect();
        if over.is_empty() {
            let words = if self.failed { "Nothing has failed." } else { "Nothing has finished yet." };
            items.push(Item::Text(words.into(), Tone::Quiet));
        }
        let now = jiff::Timestamp::now();
        for task in over {
            let failed = task.state == "failed";
            items.push(Item::Heading(task.title.clone()));
            let ago = task.ended_at.as_ref().and_then(|at| when::ago(at, now));
            let words: Vec<String> = [Some(task.state_words()), ago].into_iter().flatten().collect();
            items.push(Item::Text(words.join(" · "), if failed { Tone::Bad } else { Tone::Quiet }));
            for more in [&task.detail, &task.fix].into_iter().flatten().filter(|words| !words.is_empty()) {
                items.push(Item::Text(more.clone(), Tone::Quiet));
            }
            if self.admin && task.can_retry {
                let words = if task.kind.contains("scan") { "Scan again" } else { "Try again" };
                let chip = Chip::new(words, tell_task(task, "retry")).spoken(format!("{words}: {}", task.title));
                items.push(Item::Chips(vec![chip]));
            }
        }
    }
}

fn tell_task(task: &Task, what: &'static str) -> Press {
    Press::Tasks(Do::Tell(task.id.clone(), what))
}

/// The outline of a ring, or of the part of one a task has done, on a grid of 24.
pub fn ring(percent: i32) -> String {
    let (outer, inner) = (11.0_f32, 8.6_f32);
    let share = (percent.clamp(0, 100) as f32 / 100.0).min(0.9999);
    let turn = share * std::f32::consts::TAU;
    let at = |r: f32| (12.0 + r * turn.sin(), 12.0 - r * turn.cos());
    let ((ax, ay), (bx, by)) = (at(outer), at(inner));
    let far = u8::from(share > 0.5);
    format!(
        "outline:M12 {}A{outer} {outer} 0 {far} 1 {ax:.3} {ay:.3}L{bx:.3} {by:.3}A{inner} {inner} 0 {far} 0 12 {}z",
        12.0 - outer,
        12.0 - inner
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(kept: &Kept) -> Vec<String> {
        let chips = kept.items().into_iter().filter_map(|item| match item {
            Item::Chips(chips) => Some(chips),
            _ => None,
        });
        chips.flatten().map(|chip| chip.words).collect()
    }

    #[test]
    fn only_an_administrator_is_offered_what_changes_a_task_and_only_what_it_can_do() {
        let task =
            Task { id: "1".into(), title: "Scan".into(), state: "running".into(), can_pause: true, ..Task::default() };
        let mut kept = Kept { tasks: Some(vec![task]), admin: true, ..Kept::default() };
        let offered = pressed(&kept);
        assert!(offered.iter().any(|words| words == "Pause") && offered.iter().any(|words| words == "Cancel"));
        assert!(!offered.iter().any(|words| words == "Resume"));
        assert!(offered.iter().any(|words| words == "Activity settings"));
        kept.admin = false;
        assert!(!pressed(&kept).iter().any(|words| matches!(words.as_str(), "Pause" | "Resume" | "Cancel")));
    }

    #[test]
    fn a_failed_task_is_tried_again_only_where_the_server_says_it_can_be() {
        let task = |retry| Task { state: "failed".into(), kind: "scan".into(), can_retry: retry, ..Task::default() };
        let mut kept = Kept { tasks: Some(vec![task(true)]), admin: true, history: true, ..Kept::default() };
        assert!(pressed(&kept).iter().any(|words| words == "Scan again"));
        kept.tasks = Some(vec![task(false)]);
        assert!(!pressed(&kept).iter().any(|words| words == "Scan again"));
    }
}
