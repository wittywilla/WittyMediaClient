//! The watch parties' calls.

use std::time::Duration;

use witty_client_api::types::{
    CloseSyncRoomQuery, Item, ItemKind, ListItemsQuery, StreamSyncRoomQuery, SyncCommand, SyncHandOver,
    SyncInviteDraft, SyncJoin, SyncKick, SyncListing, SyncMember, SyncMemberState, SyncPing, SyncPlayerState,
    SyncPolicy, SyncReport, SyncRoom, SyncRoomChange, SyncRoomDraft, SyncSeat, SyncplayInfo,
};

use super::{Api, Failed, Stream};
use crate::party::pages::Offered;
use crate::party::wire::{
    Change, Command, Doing, Draft, Info, Invite, Join, Limits, Listing, Member, Policy, Pong, Room, State,
};

const PATIENCE: Duration = Duration::from_secs(15);

/// A count or a place in a list, as the contract writes it.
fn counted(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn policy_of(policy: SyncPolicy) -> Policy {
    match policy {
        SyncPolicy::Host => Policy::Host,
        SyncPolicy::Everyone | SyncPolicy::Unknown => Policy::Everyone,
    }
}

fn policy_said(policy: Policy) -> SyncPolicy {
    match policy {
        Policy::Host => SyncPolicy::Host,
        Policy::Everyone => SyncPolicy::Everyone,
    }
}

fn info_of(info: SyncplayInfo) -> Info {
    let listing = |room: SyncListing| Listing {
        id: room.id,
        name: room.name,
        host_name: room.host_name,
        members: u32::try_from(room.members).unwrap_or_default(),
        member_id: room.member_id,
        invited: room.invited.unwrap_or_default(),
    };
    Info {
        enabled: info.enabled,
        can_start: info.can_start,
        can_join: info.can_join,
        limits: Limits {
            code_length: usize::try_from(info.limits.code_length).unwrap_or_default(),
            ping_every_sec: f64::from(info.limits.ping_every_sec),
            drift_still_sec: info.limits.drift_still_sec,
            drift_settled_sec: info.limits.drift_settled_sec,
            drift_seek_sec: info.limits.drift_seek_sec,
            drift_rate: info.limits.drift_rate,
        },
        rooms: info.rooms.into_iter().map(listing).collect(),
    }
}

fn member_of(member: SyncMember) -> Member {
    Member {
        id: member.id,
        user_id: member.user_id,
        name: member.name,
        host: member.host,
        you: member.you.unwrap_or_default(),
        state: match member.state {
            SyncMemberState::Ready => Doing::Ready,
            SyncMemberState::Loading => Doing::Loading,
            SyncMemberState::Buffering => Doing::Buffering,
            SyncMemberState::Lagging => Doing::Lagging,
            SyncMemberState::Away => Doing::Away,
            SyncMemberState::Blocked => Doing::Blocked,
            SyncMemberState::TimeUp => Doing::TimeUp,
            SyncMemberState::Unknown => Doing::Unknown,
        },
    }
}

fn room_of(room: SyncRoom) -> Room {
    Room {
        id: room.id,
        code: room.code,
        name: room.name,
        policy: policy_of(room.policy),
        wait_for_all: room.wait_for_all,
        host_id: room.host_id,
        you: room.you,
        can_control: room.can_control,
        blocked: room.blocked,
        time_up: room.time_up,
        members: room.members.into_iter().map(member_of).collect(),
        queue: room.queue,
        state: State {
            rev: room.state.rev,
            seq: room.state.seq,
            item_id: room.state.item_id,
            index: usize::try_from(room.state.index).unwrap_or_default(),
            position_sec: room.state.position_sec,
            at_ms: room.state.at_ms as f64,
            paused: room.state.paused,
            waiting: room.state.waiting,
            rate: room.state.rate,
        },
    }
}

impl Api {
    pub(crate) fn party_info(&self) -> Result<Info, Failed> {
        self.attempt_within(PATIENCE, async |client| client.get_syncplay().await).map(info_of)
    }

    pub(crate) fn start_party(&self, draft: &Draft) -> Result<Room, Failed> {
        let body = SyncRoomDraft {
            items: draft.items.clone(),
            index: Some(counted(draft.index)),
            position_sec: Some(draft.position_sec),
            name: draft.name.clone(),
            policy: Some(policy_said(draft.policy)),
            wait_for_all: Some(draft.wait_for_all),
            window: Some(draft.window.clone()),
        };
        self.attempt_within(PATIENCE, async |client| client.create_sync_room(&body).await).map(room_of)
    }

    pub(crate) fn join_party(&self, join: &Join) -> Result<Room, Failed> {
        let body = SyncJoin {
            code: join.code.clone(),
            invite: join.invite.clone(),
            room_id: join.room_id.clone(),
            window: Some(join.window.clone()),
        };
        self.attempt_within(PATIENCE, async |client| client.join_sync_room(&body).await).map(room_of)
    }

    pub(crate) fn party_events(&self, room: &str, seat: &str) -> Stream {
        let query = StreamSyncRoomQuery { member: seat.to_owned() };
        match self.call(async |client| client.stream_sync_room_path(room, &query)) {
            Ok(path) => self.open_stream(&path, None),
            Err(words) => Stream::Failed(words),
        }
    }

    pub(crate) fn change_party(&self, room: &str, change: &Change) -> Result<Room, Failed> {
        let body = SyncRoomChange {
            member: change.member.clone(),
            name: change.name.clone(),
            policy: change.policy.map(policy_said),
            wait_for_all: change.wait_for_all,
        };
        self.attempt_within(PATIENCE, async |client| client.change_sync_room(room, &body).await).map(room_of)
    }

    pub(crate) fn tell_party(&self, room: &str, command: &Command) -> Result<Room, Failed> {
        let body = SyncCommand {
            member: command.member.clone(),
            r#type: command.kind.clone(),
            position_sec: command.position_sec,
            index: command.index.map(counted),
            rate: command.rate,
            queue: command.queue.clone(),
            if_seq: command.if_seq,
        };
        self.attempt_within(PATIENCE, async |client| client.send_sync_command(room, &body).await).map(room_of)
    }

    pub(crate) fn report_party(&self, (room, seat): (&str, &str), ready: bool, rev: i64) -> Result<(), Failed> {
        let state = if ready { SyncPlayerState::Ready } else { SyncPlayerState::Buffering };
        let body = SyncReport { member: seat.to_owned(), state, rev };
        self.attempt_within(PATIENCE, async |client| client.report_sync_state(room, &body).await)
    }

    /// `now` is this device's clock, in milliseconds, and `trip` how long the last ping took.
    pub(crate) fn ping_party(&self, (room, seat): (&str, &str), now: f64, trip: Option<f64>) -> Result<Pong, Failed> {
        let body = SyncPing { member: seat.to_owned(), t0: now, rtt_ms: trip };
        let pong = self.attempt_within(PATIENCE, async |client| client.ping_sync_room(room, &body).await)?;
        Ok(Pong { t0: pong.t0, t1: pong.t1 as f64, t2: pong.t2 as f64 })
    }

    pub(crate) fn invite_to_party(&self, (room, seat): (&str, &str), accounts: &[String]) -> Result<Invite, Failed> {
        let body = SyncInviteDraft { member: seat.to_owned(), accounts: Some(accounts.to_vec()) };
        let invite = self.attempt_within(PATIENCE, async |client| client.invite_to_sync_room(room, &body).await)?;
        Ok(Invite { secret: invite.secret })
    }

    pub(crate) fn hand_over_party(&self, (room, seat): (&str, &str), to: &str) -> Result<(), Failed> {
        let body = SyncHandOver { member: Some(seat.to_owned()), to: to.to_owned() };
        self.attempt_within(PATIENCE, async |client| client.hand_over_sync_room(room, &body).await)
    }

    pub(crate) fn kick_from_party(&self, (room, seat): (&str, &str), whom: &str) -> Result<(), Failed> {
        let body = SyncKick { member: Some(seat.to_owned()), whom: whom.to_owned() };
        self.attempt_within(PATIENCE, async |client| client.kick_sync_member(room, &body).await)
    }

    pub(crate) fn leave_party(&self, (room, seat): (&str, &str)) -> Result<(), Failed> {
        let body = SyncSeat { member: seat.to_owned() };
        self.attempt_within(PATIENCE, async |client| client.leave_sync_room(room, &body).await)
    }

    pub(crate) fn end_party(&self, (room, seat): (&str, &str)) -> Result<(), Failed> {
        let query = CloseSyncRoomQuery { member: Some(seat.to_owned()) };
        self.attempt_within(PATIENCE, async |client| client.close_sync_room(room, &query).await)
    }

    fn inside(&self, parent: &str) -> Result<Vec<Item>, String> {
        let query = ListItemsQuery { parent: Some(parent.to_owned()), limit: Some(200), ..Default::default() };
        let mut inside = self.call(async |client| client.list_items(&query).await)?.items;
        // A season has its episodes and an album its tracks in the order of their numbers.
        inside.sort_by_key(|item| item.index.unwrap_or(i32::MAX));
        Ok(inside)
    }

    /// What is played when a title's page sends the title to a party or to another device: the title itself, with what
    /// comes after it in its season or on its album. A show goes on with the first episode that wasn't watched.
    pub(crate) fn offered(&self, id: &str) -> Result<Offered, String> {
        let item = self.call(async |client| client.get_item(id).await)?;
        let music = matches!(item.kind, ItemKind::Track | ItemKind::Album);
        let name = item.title.clone();
        let (list, at) = match item.kind {
            ItemKind::Episode | ItemKind::Track => {
                let list = item.parent_id.as_deref().and_then(|parent| self.inside(parent).ok()).unwrap_or_default();
                match list.iter().position(|one| one.id == item.id) {
                    Some(at) => (list, at),
                    None => (vec![item], 0),
                }
            }
            ItemKind::Season | ItemKind::Album | ItemKind::Show => {
                let mut lists = Vec::new();
                if item.kind == ItemKind::Show {
                    // The specials come after the seasons.
                    let mut seasons = self.inside(&item.id)?;
                    seasons.sort_by_key(|season| season.index.filter(|at| *at > 0).unwrap_or(i32::MAX));
                    for season in seasons {
                        lists.push(self.inside(&season.id)?);
                        if lists.last().is_some_and(|list| next_of(list).is_some()) {
                            break;
                        }
                    }
                } else {
                    lists.push(self.inside(&item.id)?);
                }
                let next = lists.iter().rev().find_map(|list| Some((list.clone(), next_of(list)?)));
                next.or_else(|| Some((lists.into_iter().find(|list| !list.is_empty())?, 0)))
                    .ok_or("There is nothing to play in it.")?
            }
            _ => (vec![item], 0),
        };
        let Some(first) = list.get(at) else { return Err("There is nothing to play in it.".into()) };
        let title = if first.title == name { name } else { format!("{name} · {}", first.title) };
        Ok(Offered {
            item: first.id.clone(),
            name: title,
            music,
            disc: first.disc.as_ref().map(|disc| (disc.kind, first.source)),
            items: list.iter().map(|one| one.id.clone()).collect(),
            index: at,
        })
    }
}

/// The first that wasn't watched. An album has none, and begins at its beginning.
fn next_of(list: &[Item]) -> Option<usize> {
    list.iter().position(|one| one.progress.as_ref().is_none_or(|progress| !progress.watched))
}
