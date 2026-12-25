//! The play queue's rules, apart from the screen. The queue is the server's, one per sign-in, kept in step by version:
//! these say what the player shows of it, what Previous does, and what happens to an edit when another device changed
//! the queue first. The same rules as the web player's `queue.ts`.

use witty_client_api::types::{ItemKind, Queue, QueueEntry, RepeatMode};

/// Within the first seconds of a title, Previous goes back an entry; after that it starts this one again.
pub const PREVIOUS_WITHIN: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Previous {
    /// Go back an entry.
    Entry,
    /// Start this title again.
    Restart,
}

pub fn previous_or_restart(seconds: f64) -> Previous {
    if seconds <= PREVIOUS_WITHIN { Previous::Entry } else { Previous::Restart }
}

/// Where the current entry is.
pub fn current_index(queue: &Queue) -> Option<usize> {
    let current = queue.current.as_deref()?;
    queue.items.iter().position(|entry| entry.entry_id == current)
}

pub fn current(queue: &Queue) -> Option<&QueueEntry> {
    current_index(queue).map(|at| &queue.items[at])
}

/// Whether Previous and Next have somewhere to go: past either end only when the queue repeats all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    pub previous: bool,
    pub next: bool,
}

pub fn steps(queue: &Queue) -> Steps {
    let Some(at) = current_index(queue) else { return Steps::default() };
    let around = queue.repeat == RepeatMode::All && queue.items.len() > 1;
    Steps { previous: at > 0 || around, next: at + 1 < queue.items.len() || around }
}

/// Whether what Next goes to is an episode of the same show as the current one. An episode's subtitle is its show and
/// number, the number last.
pub fn next_is_episode(queue: &Queue) -> bool {
    let Some(at) = current_index(queue) else { return false };
    let around = || queue.items.first().filter(|_| queue.repeat == RepeatMode::All && queue.items.len() > 1);
    let Some(next) = queue.items.get(at + 1).or_else(around) else { return false };
    let show = |entry: &QueueEntry| {
        let subtitle = entry.subtitle.as_deref().filter(|_| entry.kind == ItemKind::Episode)?;
        Some(subtitle.rsplit_once(" \u{b7} ").map_or(subtitle, |(show, _)| show).to_owned())
    };
    show(&queue.items[at]).is_some_and(|now| show(next) == Some(now))
}

/// Whether the queue is about the title that plays: its current entry is that title.
pub fn is_playing(queue: &Queue, item: &str) -> bool {
    current(queue).is_some_and(|entry| entry.item_id == item)
}

/// The seconds still to hear: `here` of the current entry and everything after it. `None` when a length isn't known, or
/// nothing comes after.
pub fn left(queue: &Queue, here: f64) -> Option<f64> {
    let coming = queue.items.get(current_index(queue)? + 1..).filter(|coming| !coming.is_empty())?;
    coming.iter().try_fold(here, |sum, entry| (entry.runtime_ms > 0).then(|| sum + entry.runtime_ms as f64 / 1000.0))
}

/// An entry as one line for a person: its title, and what it is from.
pub fn line(entry: &QueueEntry) -> String {
    match &entry.subtitle {
        Some(subtitle) if !subtitle.is_empty() => format!("{}, {subtitle}", entry.title),
        _ => entry.title.clone(),
    }
}

/// The place to send to move an entry by one: `None` at an end.
pub fn moved(queue: &Queue, entry: &str, by: i32) -> Option<usize> {
    let at = queue.items.iter().position(|each| each.entry_id == entry)?;
    let to = at as i64 + i64::from(by);
    (0..queue.items.len() as i64).contains(&to).then_some(to as usize)
}

/// What Repeat becomes when it is pressed: off, all, one, and round.
pub fn next_repeat(repeat: RepeatMode) -> RepeatMode {
    match repeat {
        RepeatMode::Off | RepeatMode::Unknown => RepeatMode::All,
        RepeatMode::All => RepeatMode::One,
        RepeatMode::One => RepeatMode::Off,
    }
}

pub fn repeat_words(repeat: RepeatMode) -> &'static str {
    match repeat {
        RepeatMode::All => "all",
        RepeatMode::One => "one",
        RepeatMode::Off | RepeatMode::Unknown => "off",
    }
}

/// A change to the queue that someone asked for. Each is sent at the version the person saw; when another device got
/// there first, the server says so with the queue as it is, and the change is made once more on that if it still means
/// the same thing.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Start over from these titles, at one of them.
    Start {
        items: Vec<String>,
        start: usize,
        shuffle: bool,
    },
    /// Take another device's queue.
    Take {
        from: String,
    },
    Remove {
        entry: String,
    },
    Move {
        entry: String,
        index: usize,
    },
    /// Make an entry the one that plays.
    Play {
        entry: String,
    },
    Shuffle(bool),
    Repeat(RepeatMode),
    /// Start over with a station: a song, an artist or an album, then others like it.
    Station {
        item: String,
    },
}

impl Edit {
    /// Whether the change still means something on a queue that is not the one it was made on. A whole new queue, or a
    /// setting, always does; a change to an entry needs the entry.
    pub fn applies(&self, queue: &Queue) -> bool {
        let there = |entry: &str| queue.items.iter().any(|each| each.entry_id == entry);
        match self {
            Self::Remove { entry } | Self::Move { entry, .. } | Self::Play { entry } => there(entry),
            _ => true,
        }
    }

    /// What is said when the change can't be made on the queue another device made.
    pub fn lost(&self) -> &'static str {
        "Another device changed the queue first, and what you did no longer fits. Nothing was changed."
    }
}

/// How an edit that was sent came out.
#[derive(Debug, PartialEq)]
pub enum Sent {
    /// The queue as it is now.
    Done(Box<Queue>),
    /// The version was old: the queue as it is now.
    Stale(Box<Queue>),
}

/// What came of an edit: the queue to show, and words for the person when the edit could not be made on it.
#[derive(Debug, PartialEq)]
pub struct Made {
    pub queue: Queue,
    pub said: Option<&'static str>,
}

/// Makes an edit at a version, and once more on the newer queue if the first was stale and the edit still applies.
/// `send` makes the call. `Err` is words for the screen when the server could not be asked.
pub fn edit(
    version: i64,
    change: &Edit,
    mut send: impl FnMut(&Edit, i64) -> Result<Sent, String>,
) -> Result<Made, String> {
    let lost = |queue: Box<Queue>| Made { queue: *queue, said: Some(change.lost()) };
    Ok(match send(change, version)? {
        Sent::Done(queue) => Made { queue: *queue, said: None },
        Sent::Stale(fresh) if change.applies(&fresh) => match send(change, fresh.version)? {
            Sent::Done(queue) => Made { queue: *queue, said: None },
            // It changed again in between: the person is told, and sees the queue that is there.
            Sent::Stale(newest) => lost(newest),
        },
        Sent::Stale(fresh) => lost(fresh),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use witty_client_api::types::ItemKind;

    fn entry(id: &str) -> QueueEntry {
        QueueEntry {
            entry_id: id.into(),
            item_id: format!("item-{id}"),
            title: format!("Title {id}"),
            subtitle: (id != "c").then(|| "Band".to_owned()),
            picture: None,
            kind: ItemKind::Track,
            module: None,
            module_kind: None,
            has_video: false,
            runtime_ms: 1000,
            played: false,
        }
    }

    #[test]
    fn what_is_left_counts_this_one_and_what_comes() {
        let three = queue(&["a", "b", "c"], "a", RepeatMode::Off);
        assert_eq!(left(&three, 5.0), Some(7.0));
        assert_eq!(left(&queue(&["a", "b"], "b", RepeatMode::Off), 5.0), None);
    }

    fn queue(ids: &[&str], current: &str, repeat: RepeatMode) -> Queue {
        Queue {
            version: 3,
            items: ids.iter().map(|id| entry(id)).collect(),
            current: Some(current.into()),
            shuffle: false,
            repeat,
        }
    }

    #[test]
    fn previous_goes_back_an_entry_only_at_the_start() {
        assert_eq!(previous_or_restart(0.0), Previous::Entry);
        assert_eq!(previous_or_restart(3.0), Previous::Entry);
        assert_eq!(previous_or_restart(3.1), Previous::Restart);
    }

    #[test]
    fn steps_stop_at_the_ends_unless_everything_repeats() {
        let ends = |at: &str, repeat| steps(&queue(&["a", "b", "c"], at, repeat));
        assert_eq!(ends("a", RepeatMode::Off), Steps { previous: false, next: true });
        assert_eq!(ends("c", RepeatMode::Off), Steps { previous: true, next: false });
        assert_eq!(ends("a", RepeatMode::All), Steps { previous: true, next: true });
        assert_eq!(ends("c", RepeatMode::One), Steps { previous: true, next: false });
        assert_eq!(steps(&queue(&["a"], "a", RepeatMode::All)), Steps::default());
        let mut none = queue(&["a"], "a", RepeatMode::Off);
        none.current = None;
        assert_eq!(steps(&none), Steps::default());
    }

    #[test]
    fn the_queue_is_about_the_title_that_is_its_current_entry() {
        let queue = queue(&["a", "b"], "b", RepeatMode::Off);
        assert!(is_playing(&queue, "item-b"));
        assert!(!is_playing(&queue, "item-a"));
    }

    #[test]
    fn a_line_is_the_title_and_what_it_is_from() {
        assert_eq!(line(&entry("a")), "Title a, Band");
        assert_eq!(line(&entry("c")), "Title c");
    }

    #[test]
    fn an_entry_moves_by_one_but_not_past_the_ends() {
        let queue = queue(&["a", "b", "c"], "a", RepeatMode::Off);
        assert_eq!(moved(&queue, "b", -1), Some(0));
        assert_eq!(moved(&queue, "b", 1), Some(2));
        assert_eq!(moved(&queue, "a", -1), None);
        assert_eq!(moved(&queue, "c", 1), None);
        assert_eq!(moved(&queue, "zz", 1), None);
    }

    #[test]
    fn repeat_goes_round_off_all_one() {
        let mut mode = RepeatMode::Off;
        let mut seen = Vec::new();
        for _ in 0..4 {
            mode = next_repeat(mode);
            seen.push(repeat_words(mode));
        }
        assert_eq!(seen, ["all", "one", "off", "all"]);
    }

    #[test]
    fn a_stale_edit_is_made_again_on_the_new_queue_when_it_still_means_something() {
        let fresh = Queue { version: 9, ..queue(&["a", "b"], "a", RepeatMode::Off) };
        let mut calls = Vec::new();
        let result = edit(3, &Edit::Remove { entry: "b".into() }, |_, version| {
            calls.push(version);
            Ok(if version == 3 {
                Sent::Stale(Box::new(fresh.clone()))
            } else {
                Sent::Done(Box::new(Queue { version: 10, ..fresh.clone() }))
            })
        });
        let made = result.unwrap();
        assert_eq!((made.queue.version, made.said), (10, None));
        assert_eq!(calls, [3, 9]);
    }

    #[test]
    fn a_stale_edit_that_no_longer_fits_is_said_and_not_sent_again() {
        let fresh = Queue { version: 9, ..queue(&["a"], "a", RepeatMode::Off) };
        let mut calls = 0;
        let result = edit(3, &Edit::Move { entry: "b".into(), index: 0 }, |_, _| {
            calls += 1;
            Ok(Sent::Stale(Box::new(fresh.clone())))
        });
        let made = result.unwrap();
        assert!(made.said.is_some_and(|words| words.contains("Another device")));
        assert_eq!(made.queue.version, 9);
        assert_eq!(calls, 1);
    }

    #[test]
    fn an_edit_that_goes_stale_twice_is_said_and_stops() {
        let fresh = Queue { version: 9, ..queue(&["a"], "a", RepeatMode::Off) };
        let mut calls = 0;
        let result = edit(3, &Edit::Shuffle(true), |_, _| {
            calls += 1;
            Ok(Sent::Stale(Box::new(fresh.clone())))
        });
        assert!(result.unwrap().said.is_some());
        assert_eq!(calls, 2);
    }
}
