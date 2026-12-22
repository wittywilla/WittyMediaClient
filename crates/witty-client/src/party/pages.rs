//! What the watch party's screen holds, as the settings pages' items: starting one, joining one by its code or an
//! invitation, and the room with its people, its queue and the host's choices. Nothing here draws or does anything.

use std::collections::BTreeMap;

use super::wire::{Command, Doing, Info, Member, Policy, Room};
use crate::settings::{Act, Chip, Field, Item, Note, Press, Tone};

/// A code is this many letters and digits.
pub const CODE: usize = 6;

/// What a button of the screen asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Show,
    /// Start a party with what plays here.
    Start,
    /// Join by the code that was typed.
    Join,
    /// Join a party this profile is invited to, or has a seat in.
    Enter(String),
    Decline(String),
    /// Everyone may play, pause and seek in the party that is about to start.
    Open(bool),
    /// The same, for the party there is.
    Policy(Policy),
    Wait(bool),
    Send(Command),
    /// Add what plays here on its own to the party's queue: next or at its end, and maybe play it at once.
    Add {
        next: bool,
        now: bool,
    },
    /// Back to what the party plays, after putting it away.
    Return,
    /// Show who can be invited, or put them away.
    Guests,
    Invite(String),
    /// Show what can be done about a member, or put it away.
    About(String),
    Host(String),
    Kick(String),
    Leave,
    /// Ask once more before ending it for everyone.
    Ending(bool),
    End,
}

/// Someone who can be invited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guest {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub struct View {
    pub code: String,
    /// The host's choice for a party that is about to start.
    pub open: bool,
    /// Whether the people who can be invited are shown.
    pub guests: bool,
    pub invited: Vec<String>,
    /// The member whose choices are shown.
    pub about: Option<String>,
    pub ending: bool,
    pub busy: bool,
    pub note: Option<Note>,
    pub scrolled: Option<f32>,
    pub fresh: bool,
    pub drawn: Vec<Act>,
}

impl View {
    pub fn new() -> Self {
        Self { open: true, fresh: true, ..Self::default() }
    }

    /// Takes what was typed of a code: letters and digits, large, and no more than a code has.
    pub fn typed(&mut self, words: &str) {
        let more = words.chars().filter(char::is_ascii_alphanumeric).map(|letter| letter.to_ascii_uppercase());
        self.code = self.code.chars().chain(more).take(CODE).collect();
    }
}

/// What the app knows that the screen shows.
pub struct Cx<'a> {
    pub signed_in: bool,
    /// `None` until the server said.
    pub info: Option<&'a Info>,
    pub room: Option<&'a Room>,
    /// The stream of the room broke, and is being opened again.
    pub lost: bool,
    /// What the party plays was put away here.
    pub aside: bool,
    /// What plays here and can be shared: its name, and whether it is music.
    pub here: Option<(&'a str, bool)>,
    pub household: &'a [Guest],
    /// Invitations this profile said no to.
    pub declined: &'a [String],
    /// What the queue's titles are called, as far as is known.
    pub titles: &'a BTreeMap<String, String>,
}

fn chip(words: impl Into<String>, what: Do) -> Chip {
    Chip::new(words, Press::Party(what))
}

fn quiet(words: impl Into<String>) -> Item {
    Item::Text(words.into(), Tone::Quiet)
}

fn switch(label: &str, on: bool, what: Do) -> Item {
    Item::Switch { label: label.into(), on, press: Press::Party(what), works: true }
}

/// Why a party is over for this device, in words.
pub fn over(reason: &str) -> &'static str {
    match reason {
        "removed" => "You're no longer in that watch party.",
        "replaced" => "This seat in the watch party was taken on another screen.",
        "not-allowed" => "This profile can't be in watch parties.",
        "disabled" => "Watch parties were turned off on this server.",
        "signed-out" => "You're signed out, so you left the watch party.",
        _ => "The watch party has ended.",
    }
}

/// How a member does, when there is something to say.
fn how(member: &Member) -> &'static str {
    match member.state {
        Doing::Ready | Doing::Unknown => "Ready",
        Doing::Loading => "Loading",
        Doing::Buffering => "Loading more",
        Doing::Lagging => "Connection is slow",
        Doing::Away => "Away",
        Doing::Blocked => "Can't watch this title",
        Doing::TimeUp => "Screen time is over",
    }
}

/// The names of those a party waits for, as people say them.
pub fn waiting_for(room: &Room) -> Option<String> {
    if !room.state.waiting || room.state.paused {
        return None;
    }
    let loads = |member: &&Member| matches!(member.state, Doing::Loading | Doing::Buffering);
    let names: Vec<_> =
        room.members.iter().filter(loads).map(|m| if m.id == room.you { "you" } else { m.name.as_str() }).collect();
    Some(match names.as_slice() {
        [] => "Waiting for everyone".to_owned(),
        [one] => format!("Waiting for {one}"),
        [first, second] => format!("Waiting for {first} and {second}"),
        [first, rest @ ..] => format!("Waiting for {first} and {} others", rest.len()),
    })
}

pub fn title(cx: &Cx<'_>) -> String {
    cx.room.map_or_else(|| "Watch party".to_owned(), |room| room.name.clone())
}

pub fn items(view: &View, cx: &Cx<'_>) -> Vec<Item> {
    match (cx.room, cx.info) {
        _ if !cx.signed_in => vec![quiet("Sign in to a server to watch together.")],
        (Some(room), _) => in_room(view, room, cx),
        (None, None) => vec![quiet("Asking the server…")],
        (None, Some(info)) if !info.enabled => vec![quiet("Watch parties are turned off on this server.")],
        (None, Some(info)) => outside(view, info, cx),
    }
}

/// The parties this profile is asked to and hasn't said no to.
pub fn invitations<'a>(info: &'a Info, declined: &'a [String]) -> impl Iterator<Item = &'a super::wire::Listing> {
    info.rooms.iter().filter(|room| room.invited && room.member_id.is_none() && !declined.contains(&room.id))
}

fn outside(view: &View, info: &Info, cx: &Cx<'_>) -> Vec<Item> {
    let mut out = vec![quiet("Watch or listen to the same thing at the same moment, each on your own screen.")];
    for room in info.rooms.iter().filter(|room| room.member_id.is_some()) {
        out.push(Item::Heading(room.name.clone()));
        out.push(quiet("You still have a seat here."));
        out.push(Item::Chips(vec![
            chip("Go back in", Do::Enter(room.id.clone()))
                .spoken(format!("Go back in to {}", room.name))
                .works(!view.busy)
                .main(),
        ]));
    }
    for room in invitations(info, cx.declined).filter(|_| info.can_join) {
        out.push(Item::Heading(room.name.clone()));
        out.push(quiet(format!("{} invited you", room.host_name)));
        out.push(Item::Chips(vec![
            chip("Join", Do::Enter(room.id.clone())).spoken(format!("Join {}", room.name)).works(!view.busy).main(),
            chip("Decline", Do::Decline(room.id.clone())).spoken(format!("Decline {}", room.name)),
        ]));
    }
    if info.can_join {
        out.push(Item::Heading("Join with a code".into()));
        out.push(Item::Field { field: Field::PartyCode, label: "Code".into(), value: view.code.clone() });
        out.push(Item::Chips(vec![
            chip("Join the party", Do::Join).works(!view.busy && view.code.chars().count() == CODE),
        ]));
    } else {
        out.push(quiet("This profile can't join a watch party right now."));
    }
    match cx.here {
        _ if !info.can_start => {}
        None => out.push(quiet("To start one, play something first, then come back here.")),
        Some((name, music)) => {
            let kind = if music { "Start a listening party" } else { "Start a watch party" };
            out.push(Item::Heading(kind.into()));
            out.push(quiet(format!("It starts with {name}, from where it is now.")));
            out.push(switch("Everyone can play, pause and seek", view.open, Do::Open(!view.open)));
            out.push(Item::Chips(vec![chip("Start", Do::Start).spoken(kind).works(!view.busy).main()]));
        }
    }
    out
}

fn in_room(view: &View, room: &Room, cx: &Cx<'_>) -> Vec<Item> {
    let mut out = Vec::new();
    let notes = [
        (cx.lost, "The connection to the party broke. Trying again."),
        (room.time_up, "Your screen time is over. The party goes on without you."),
        (
            room.blocked,
            "This profile can't watch what plays now. The party goes on, and you're back with the next title.",
        ),
    ];
    out.extend(notes.iter().filter(|(so, _)| *so).map(|(_, words)| Item::Text((*words).into(), Tone::Bad)));
    if let Some(words) = waiting_for(room) {
        out.push(quiet(words));
    }
    if cx.aside {
        out.push(quiet("The party goes on without this screen."));
        out.push(Item::Chips(vec![chip("Back to the party", Do::Return).main()]));
    }
    out.push(Item::Heading("Code".into()));
    out.push(Item::Mono(vec![room.code.clone()]));
    out.push(quiet("Others type it on this same screen to join."));
    if room.can_control && !room.blocked {
        steering(room, &mut out);
    }
    if let Some((name, _)) = cx.here.filter(|_| room.can_control) {
        out.push(Item::Heading(format!("Play {name} in the party")));
        out.push(Item::Chips(vec![
            chip("Now", Do::Add { next: true, now: true }).spoken("Play it in the party now"),
            chip("Next", Do::Add { next: true, now: false }).spoken("Play it in the party next"),
            chip("At the end", Do::Add { next: false, now: false }).spoken("Add it to the end of the party's queue"),
        ]));
    }
    people(view, room, cx, &mut out);
    if room.hosting() {
        out.push(Item::Heading("Party settings".into()));
        let everyone = room.policy == Policy::Everyone;
        let other = if everyone { Policy::Host } else { Policy::Everyone };
        out.push(switch("Everyone can play, pause and seek", everyone, Do::Policy(other)));
        let wait = room.wait_for_all;
        out.push(switch("Wait for everyone when someone's video stalls", wait, Do::Wait(!wait)));
    }
    leaving(view, room, &mut out);
    // The longest part comes last.
    queue(room, cx, &mut out);
    out
}

fn steering(room: &Room, out: &mut Vec<Item>) {
    let to = |kind: &str| Do::Send(Command::new(kind));
    let mut chips = vec![if room.state.paused { chip("Play", to("play")) } else { chip("Pause", to("pause")) }.main()];
    if room.queue.len() > 1 {
        chips.push(chip("Previous", to("previous")).works(room.state.index > 0));
        chips.push(chip("Next", to("next")).works(room.state.index + 1 < room.queue.len()));
    }
    out.push(Item::Chips(chips));
}

fn people(view: &View, room: &Room, cx: &Cx<'_>, out: &mut Vec<Item>) {
    out.push(Item::Heading("People".into()));
    for member in &room.members {
        let mine = member.id == room.you;
        let mut name = member.name.clone();
        if mine {
            name.push_str(" (you)");
        }
        let doing = if member.host { format!("Host · {}", how(member)) } else { how(member).to_owned() };
        if mine || !room.hosting() {
            out.push(Item::Text(format!("{name} · {doing}"), Tone::Plain));
            continue;
        }
        out.push(Item::Row { label: name, value: doing, press: Press::Party(Do::About(member.id.clone())) });
        if view.about.as_ref() == Some(&member.id) {
            out.push(Item::Chips(vec![
                chip("Make host", Do::Host(member.id.clone())).spoken(format!("Make {} the host", member.name)),
                chip("Remove", Do::Kick(member.id.clone()))
                    .spoken(format!("Remove {} from the party", member.name))
                    .danger(),
            ]));
        }
    }
    let there = |guest: &&Guest| !room.members.iter().any(|member| member.user_id == guest.id);
    let guests: Vec<_> = cx.household.iter().filter(there).collect();
    if guests.is_empty() || !room.can_control && !room.hosting() {
        return;
    }
    let words = if view.guests { "Hide who can be invited" } else { "Invite someone" };
    out.push(Item::Chips(vec![chip(words, Do::Guests)]));
    if view.guests {
        out.push(Item::Chips(
            guests
                .into_iter()
                .map(|guest| {
                    let sent = view.invited.contains(&guest.id);
                    let words = if sent { format!("{} · invited", guest.name) } else { guest.name.clone() };
                    chip(words, Do::Invite(guest.id.clone())).works(!sent)
                })
                .collect(),
        ));
    }
}

fn leaving(view: &View, room: &Room, out: &mut Vec<Item>) {
    if view.ending {
        out.push(Item::Text("End the party for everyone?".into(), Tone::Plain));
        out.push(Item::Chips(vec![chip("End party", Do::End).danger(), chip("Keep it going", Do::Ending(false))]));
        return;
    }
    let mut chips = vec![chip("Leave", Do::Leave).spoken("Leave the party")];
    if room.hosting() {
        chips.push(chip("End party for everyone", Do::Ending(true)).danger());
    }
    out.push(Item::Chips(chips));
}

/// The queue after a change to what comes after the title that plays, which goes on.
fn changed(room: &Room, change: impl FnOnce(&mut Vec<String>)) -> Do {
    let mut queue = room.queue.clone();
    change(&mut queue);
    Do::Send(Command {
        queue: Some(queue),
        index: Some(room.state.index),
        if_seq: Some(room.state.seq),
        ..Command::new("queue")
    })
}

fn queue(room: &Room, cx: &Cx<'_>, out: &mut Vec<Item>) {
    let now = room.state.index;
    // A queue with a title in it that this profile may not see can't be sent back, so it can't be arranged here.
    let whole = room.can_control && room.queue.iter().all(|id| !id.is_empty());
    out.push(Item::Heading("Queue".into()));
    for (at, id) in room.queue.iter().enumerate() {
        let name = match cx.titles.get(id) {
            _ if id.is_empty() => "Something you can't see",
            Some(name) => name,
            None => "Loading…",
        };
        if at == now {
            out.push(Item::Text(format!("{name} · now"), Tone::Plain));
            continue;
        }
        out.push(Item::Text(name.to_owned(), Tone::Plain));
        if !room.can_control {
            continue;
        }
        let select = Command { index: Some(at), if_seq: Some(room.state.seq), ..Command::new("select") };
        let mut chips = vec![chip("Play", Do::Send(select)).spoken(format!("Play {name}"))];
        // What already played stays where it is, and nothing is moved past what plays now.
        if whole && at > now {
            if at > now + 1 {
                chips.push(chip("Up", changed(room, |all| all.swap(at, at - 1))).spoken(format!("Move {name} up")));
            }
            if at + 1 < room.queue.len() {
                chips.push(chip("Down", changed(room, |all| all.swap(at, at + 1))).spoken(format!("Move {name} down")));
            }
            chips.push(chip("Take out", changed(room, |all| drop(all.remove(at)))).spoken(format!("Take {name} out")));
        }
        out.push(Item::Chips(chips));
    }
}

#[cfg(test)]
mod tests {
    use super::super::wire::{Listing, State};
    use super::*;

    fn room() -> Room {
        let member = |id: &str, name: &str, host: bool| Member {
            id: id.into(),
            user_id: format!("u{id}"),
            name: name.into(),
            host,
            you: false,
            state: Doing::Ready,
        };
        Room {
            id: "r".into(),
            code: "ABC234".into(),
            name: "Film night".into(),
            host_id: "1".into(),
            you: "1".into(),
            can_control: true,
            members: vec![member("1", "Ada", true), member("2", "Ben", false)],
            queue: ["a", "b", "c", "d"].map(str::to_owned).to_vec(),
            state: State { index: 1, seq: 9, paused: false, ..State::default() },
            ..Room::default()
        }
    }

    fn cx<'a>(info: Option<&'a Info>, room: Option<&'a Room>, titles: &'a BTreeMap<String, String>) -> Cx<'a> {
        Cx { signed_in: true, info, room, lost: false, aside: false, here: None, household: &[], declined: &[], titles }
    }

    fn presses(items: &[Item]) -> Vec<Do> {
        let asks = crate::settings::acts_of(items).into_iter();
        asks.filter_map(|act| if let Act::Press(Press::Party(what)) = act { Some(what) } else { None }).collect()
    }

    #[test]
    fn a_code_is_tidied_as_it_is_typed() {
        let mut view = View::new();
        view.typed("ab c-2");
        view.typed("34zz");
        assert_eq!(view.code, "ABC234");
    }

    #[test]
    fn a_seat_is_gone_back_to_and_an_invitation_can_be_declined() {
        let listing = |id: &str, seat: Option<&str>| Listing {
            id: id.into(),
            name: id.into(),
            member_id: seat.map(str::to_owned),
            invited: true,
            ..Listing::default()
        };
        let info = Info {
            enabled: true,
            can_join: true,
            rooms: vec![listing("mine", Some("4")), listing("asked", None), listing("no", None)],
            ..Info::default()
        };
        let (titles, declined) = (BTreeMap::new(), ["no".to_owned()]);
        let all = presses(&items(&View::new(), &Cx { declined: &declined, ..cx(Some(&info), None, &titles) }));
        let into = |id: &str| Do::Enter(id.into());
        assert!(all.contains(&into("mine")) && all.contains(&into("asked")) && !all.contains(&into("no")));
        assert!(!all.contains(&Do::Start), "this profile may not start one");
    }

    #[test]
    fn a_queue_is_arranged_after_what_plays_and_only_while_nobody_else_did() {
        let (room, titles) = (room(), BTreeMap::new());
        let all = presses(&items(&View::new(), &cx(None, Some(&room), &titles)));
        let queues: Vec<_> = all
            .iter()
            .filter_map(
                |what| if let Do::Send(command) = what { command.queue.clone().zip(command.if_seq) } else { None },
            )
            .collect();
        let of = |ids: &[&str]| (ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>(), 9);
        assert_eq!(
            queues,
            [of(&["a", "b", "d", "c"]), of(&["a", "b", "d"]), of(&["a", "b", "d", "c"]), of(&["a", "b", "c"]),]
        );
    }

    #[test]
    fn only_the_host_has_the_hosts_choices() {
        let (mut room, titles) = (room(), BTreeMap::new());
        let view = View { about: Some("2".into()), ..View::new() };
        let host = presses(&items(&view, &cx(None, Some(&room), &titles)));
        assert!(host.contains(&Do::Kick("2".into())) && host.contains(&Do::Ending(true)));
        (room.you, room.can_control) = ("2".into(), false);
        let guest = presses(&items(&view, &cx(None, Some(&room), &titles)));
        assert_eq!(guest, [Do::Leave]);
    }

    #[test]
    fn those_who_load_are_named() {
        let mut room = room();
        assert_eq!(waiting_for(&room), None);
        room.state.waiting = true;
        room.members[1].state = Doing::Buffering;
        assert_eq!(waiting_for(&room).unwrap(), "Waiting for Ben");
        room.members[0].state = Doing::Loading;
        assert_eq!(waiting_for(&room).unwrap(), "Waiting for you and Ben");
    }
}
