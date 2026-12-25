//! The remote control's calls: this device as one others play on, and commands to the others.

use std::time::Duration;

use witty_client_api::types::{RemoteAnnounce, RemoteCapabilities, RemoteDeviceState};

use super::{Api, Failed, Stream};
use crate::device;
use crate::remote::rules::capabilities;
use crate::remote::wire::{Announced, Answer, Command, Info, Sent, State, Status, VERSION};

/// A device may take a while to open a title, and the server waits for it.
const PATIENCE: Duration = Duration::from_secs(30);

fn counted(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

/// An empty list is left out of what is said.
fn some<T: Clone>(list: &[T]) -> Option<Vec<T>> {
    (!list.is_empty()).then(|| list.to_vec())
}

fn said(state: &State) -> RemoteDeviceState {
    let status = match state.status {
        Status::Playing => "playing",
        Status::Paused => "paused",
        Status::Buffering => "buffering",
        Status::Idle => "idle",
    };
    RemoteDeviceState {
        v: Some(state.v),
        status: Some(status.to_owned()),
        item_id: state.item_id.clone(),
        position_sec: state.position_sec,
        duration_sec: state.duration_sec,
        rate: state.rate,
        volume: state.volume,
        muted: state.muted,
        audio: state.audio.clone(),
        subtitle: state.subtitle.clone(),
        audio_tracks: some(&state.audio_tracks),
        subtitle_tracks: some(&state.subtitle_tracks),
        queue: some(&state.queue),
        queue_index: state.queue_index.map(counted),
        screen: None,
        actions: None,
    }
}

fn asked(command: &Command) -> witty_client_api::types::RemoteCommand {
    witty_client_api::types::RemoteCommand {
        v: None,
        // The server gives every command its own.
        id: None,
        r#type: command.kind.clone(),
        item_id: command.item_id.clone(),
        queue: some(&command.queue),
        queue_index: command.queue_index.map(counted),
        position_sec: command.position_sec,
        by_sec: command.by_sec,
        audio: command.audio.clone(),
        subtitle: command.subtitle.clone(),
        level: command.level,
        muted: command.muted,
        rate: command.rate,
        key: command.key.clone(),
        from: command.from.clone(),
        text: None,
    }
}

impl Api {
    pub(crate) fn remote_info(&self) -> Result<Info, Failed> {
        let info = self.attempt_within(PATIENCE, async |client| client.get_remote_control().await)?;
        Ok(Info { enabled: info.enabled, can_control: info.can_control })
    }

    /// Makes this device known. `before` is the id it had, to come back as the same one, or empty.
    pub(crate) fn announce(&self, kind: &str, before: &str) -> Result<Announced, Failed> {
        let can = capabilities();
        let body = RemoteAnnounce {
            v: Some(VERSION),
            device_id: Some(before.to_owned()).filter(|id| !id.is_empty()),
            name: Some(device::name().to_owned()),
            kind: Some(kind.to_owned()),
            capabilities: Some(RemoteCapabilities {
                media_kinds: Some(can.media_kinds),
                features: Some(can.features),
            }),
        };
        let known = self.attempt_within(PATIENCE, async |client| client.announce_remote_device(&body).await)?;
        Ok(Announced { device_id: known.device_id })
    }

    pub(crate) fn remote_channel(&self, id: &str) -> Stream {
        self.open_named(self.call(async |client| client.open_remote_channel_path(id)))
    }

    pub(crate) fn remote_events(&self) -> Stream {
        self.open_named(self.call(async |client| client.stream_remote_events_path()))
    }

    fn open_named(&self, path: Result<String, String>) -> Stream {
        match path {
            Ok(path) => self.open_stream(&path, None),
            Err(words) => Stream::Failed(words),
        }
    }

    pub(crate) fn report_remote(&self, id: &str, state: &State) -> Result<(), Failed> {
        let body = said(state);
        self.attempt_within(PATIENCE, async |client| client.report_remote_state(id, &body).await).map(drop)
    }

    pub(crate) fn answer_remote(&self, id: &str, answer: &Answer) -> Result<(), Failed> {
        self.attempt_within(PATIENCE, async |client| client.answer_remote_command(id, answer).await)
    }

    pub(crate) fn forget_remote(&self, id: &str) -> Result<(), Failed> {
        self.attempt_within(PATIENCE, async |client| client.forget_remote_device(id).await)
    }

    /// Asks a device to do something, and waits for what it says.
    pub(crate) fn send_remote(&self, id: &str, command: &Command) -> Result<Sent, String> {
        let body = asked(command);
        let done = self.attempt_within(PATIENCE, async |client| client.send_remote_command(id, &body).await);
        done.map_err(|failed| failed.words)
    }

    /// Where the picture of a title is: its own, or for an episode its scene.
    pub(crate) fn poster_of(&self, item: &str) -> Option<String> {
        let pictures = self.call(async |client| client.get_item(item).await).ok()?.pictures?;
        self.picture_url(&pictures.poster.or(pictures.thumbnail)?)
    }
}
