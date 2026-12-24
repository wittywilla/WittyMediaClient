//! The play queue's calls. Every change is sent at the version the person saw; the rules for a change that is refused
//! as stale are in [`crate::queue`].

use witty_client_api::types::{
    AdvanceQueueQuery, ChangeQueueQuery, MoveInQueueQuery, Queue, QueueAdvance, QueueAdvanceInput, QueueCurrentInput,
    QueueDirection, QueuePosition, QueueSettings, QueueStart, QueueSummary, RemoveFromQueueQuery, SetQueueCurrentQuery,
    StartQueueQuery, StartStationQuery, StationStart,
};

use super::{Api, Failed};
use crate::device;
use crate::queue::{self, Edit, Made, Sent};

impl Api {
    /// The queue of this sign-in.
    pub fn queue(&self) -> Result<Queue, String> {
        self.call(async |client| client.get_queue().await)
    }

    /// What this profile's other sign-ins are playing, the newest first.
    pub fn queues(&self) -> Result<Vec<QueueSummary>, String> {
        self.call(async |client| client.list_queues().await).map(|list| list.queues)
    }

    /// Makes a change at the version that was seen. A change that is stale is made again once on the newer queue, when
    /// it still means something.
    pub fn edit_queue(&self, version: i64, change: &Edit) -> Result<Made, String> {
        queue::edit(version, change, |change, version| self.send_edit(change, version))
    }

    fn send_edit(&self, change: &Edit, version: i64) -> Result<Sent, String> {
        let version = Some(version);
        let answer = match change {
            Edit::Start { items, start, shuffle } => {
                let body = QueueStart {
                    items: Some(items.clone()),
                    start: i32::try_from(*start).ok(),
                    shuffle: shuffle.then_some(true),
                    from: None,
                };
                self.attempt(async |client| client.start_queue(&StartQueueQuery { version }, &body).await)
            }
            Edit::Take { from } => {
                let body = QueueStart { items: None, start: None, shuffle: None, from: Some(from.clone()) };
                self.attempt(async |client| client.start_queue(&StartQueueQuery { version }, &body).await)
            }
            Edit::Remove { entry } => {
                self.attempt(async |client| client.remove_from_queue(entry, &RemoveFromQueueQuery { version }).await)
            }
            Edit::Move { entry, index } => {
                let body = QueuePosition { index: i32::try_from(*index).unwrap_or(i32::MAX) };
                self.attempt(async |client| client.move_in_queue(entry, &MoveInQueueQuery { version }, &body).await)
            }
            Edit::Play { entry } => {
                let body = QueueCurrentInput { entry_id: entry.clone() };
                self.attempt(async |client| client.set_queue_current(&SetQueueCurrentQuery { version }, &body).await)
            }
            Edit::Shuffle(on) => {
                let body = QueueSettings { shuffle: Some(*on), repeat: None };
                self.attempt(async |client| client.change_queue(&ChangeQueueQuery { version }, &body).await)
            }
            Edit::Repeat(mode) => {
                let body = QueueSettings { shuffle: None, repeat: Some(*mode) };
                self.attempt(async |client| client.change_queue(&ChangeQueueQuery { version }, &body).await)
            }
            Edit::Station { item } => {
                let body = StationStart { song_id: self.station_song(item)?, limit: None };
                self.attempt(async |client| client.start_station(&StartStationQuery { version }, &body).await)
            }
        };
        match answer {
            Ok(queue) => Ok(Sent::Done(Box::new(queue))),
            Err(Failed { status: 412, current: Some(current), .. }) => Ok(Sent::Stale(current)),
            Err(failed) => Err(failed.words),
        }
    }

    /// Goes to the next or the previous entry, when `from` is still the one that plays: another device that moved
    /// first leaves things as they are, and the answer is the queue alone. The playback has its address whole.
    pub fn advance(&self, direction: QueueDirection, from: &str) -> Result<QueueAdvance, String> {
        let body = QueueAdvanceInput {
            direction,
            from: from.to_owned(),
            device: device::plays(),
            max_bitrate_kbps: super::metered_most(),
        };
        let mut moved =
            self.call(async |client| client.advance_queue(&AdvanceQueueQuery { version: None }, &body).await)?;
        moved.playback = moved.playback.map(|playback| self.whole(playback));
        Ok(moved)
    }
}
