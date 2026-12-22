//! Watch parties, in the app: the seat this device has in one, its player kept where the room is, what the person does
//! with the player sent to the room instead, and the screen. The rules are in `crate::party`.

use super::remote::uncovered;
use super::*;
use crate::engine::{Engine, Today};
use crate::party::link::{Heard as Told, Link, clock_ms};
use crate::party::pages::{self, Cx, Guest, View};
use crate::party::sync::{Keeper, Mine, Move, moving, place};
use crate::party::wire::{Command, Draft, Info, Join, Limits, Policy, Room};
use crate::settings::{Act, Note, Press};
use crate::settings_screens::{self, Show as Shown};

pub(super) use crate::party::pages::Do as Asked;

/// How often a playing title is compared with the room.
const LOOK: Duration = Duration::from_millis(500);
/// The same while the player is on its way to where the room is.
const CLOSE_LOOK: Duration = Duration::from_millis(100);
/// How often invitations are looked for.
const INVITES: Duration = Duration::from_secs(60);
/// One app has one seat in a room, and comes back to it after a restart.
const WINDOW: &str = "app";
const HOST_ONLY: &str = "Only the host controls this watch party.";

pub(super) struct Over {
    view: View,
    under: Screen,
}

/// What came back from the server.
pub(super) enum Arrived {
    Info(Result<Info, String>),
    Household(Vec<Guest>),
    Titles(Vec<(String, String)>),
    In(Result<Room, String>),
    /// The room after a command, or why it wasn't taken.
    Sent(Result<Room, String>),
    /// Something else was done, and what to say about it.
    Did(Result<Option<String>, String>),
}

/// This device's place in a room.
struct Seat {
    room: Room,
    link: Link,
    limits: Limits,
    keeper: Keeper,
    lost: bool,
    /// The title and the place in the queue that were opened for the room, and whether the title has been here.
    opened: Option<(String, usize)>,
    here: bool,
    /// The person put the party's title away or plays something else. The room goes on without this player.
    aside: bool,
    /// The room's command the queue ended at.
    ended: Option<i64>,
    told: Option<(bool, i64)>,
    /// A filter jumped ahead of the room, to here. The player waits there for it.
    ahead: Option<f64>,
    look_at: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Party {
    info: Option<Info>,
    seat: Option<Seat>,
    household: Vec<Guest>,
    declined: Vec<String>,
    titles: BTreeMap<String, String>,
    /// Invitations the person was told of.
    told: Vec<String>,
    ask_at: Option<Instant>,
    turn: u32,
}

impl Party {
    /// Where the room is in this title, when it is the room's and is opened for it.
    pub(super) fn place_of(&self, item: &str) -> Option<f64> {
        let seat = self.seat.as_ref().filter(|seat| !seat.aside)?;
        let state = &seat.room.state;
        (state.item_id.as_deref() == Some(item)).then(|| place(state, seat.link.server_ms()))
    }

    /// A filter went past something. The player waits there until the room has gone past it too.
    pub(super) fn jumped(&mut self, to: f64) {
        if let Some(seat) = self.seat.as_mut().filter(|seat| !seat.aside && seat.here) {
            (seat.ahead, seat.look_at) = (Some(to), Some(Instant::now()));
        }
    }
}

fn shareable(film: &Film) -> bool {
    // A copy kept on the device has no title the others could be sent.
    film.local.is_none()
}

impl Client {
    pub(super) fn party_signed_out(&mut self) {
        self.party = Party { turn: self.party.turn + 1, ..Party::default() };
    }

    /// Asks what the server allows and which parties there are for this profile.
    pub(super) fn party_ask(&mut self) {
        self.party.ask_at = None;
        self.party_work(|api| Arrived::Info(api.party_info().map_err(|failed| failed.words)));
    }

    fn party_work(&self, ask: impl FnOnce(&Api) -> Arrived + Send + 'static) {
        let Some(api) = self.api.clone() else { return };
        let turn = self.party.turn;
        self.work.start(move || Done::Party(turn, Box::new(ask(&api))));
    }

    /// Whether the title that plays is the party's, and is kept where the room is.
    pub(super) fn in_party(&self) -> bool {
        let (Some(seat), Some(film)) = (&self.party.seat, &self.film) else { return false };
        !seat.aside && seat.room.state.item_id.as_ref() == Some(&film.item)
    }

    /// What the person does with the party's title is asked of the room, which moves everyone. `true` when it was.
    pub(super) fn party_takes(&mut self, command: Command) -> bool {
        if !self.in_party() {
            return false;
        }
        let allowed = self.party.seat.as_ref().is_some_and(|seat| seat.room.can_control);
        if allowed {
            self.party_send(command);
        } else {
            self.toast = Some((HOST_ONLY.into(), true, Instant::now() + TOAST));
        }
        if let Some(film) = &mut self.film {
            film.show_controls();
        }
        true
    }

    pub(super) fn party_play_pause(&mut self) -> bool {
        let paused = self.party.seat.as_ref().is_some_and(|seat| seat.room.state.paused);
        self.party_takes(Command::new(if paused { "play" } else { "pause" }))
    }

    fn party_send(&self, mut command: Command) {
        let Some(seat) = &self.party.seat else { return };
        command.member.clone_from(&seat.room.you);
        let room = seat.room.id.clone();
        self.party_work(move |api| Arrived::Sent(api.tell_party(&room, &command).map_err(|failed| failed.words)));
    }

    // ---- Keeping up with the room ----------------------------------------------------------------------------------

    pub(super) fn party_wake(&mut self, ask: &mut Ask) {
        let now = Instant::now();
        if self.party.ask_at.is_some_and(|at| at <= now) {
            self.party_ask();
        }
        while let Some(told) = self.party.seat.as_ref().and_then(|seat| seat.link.heard()) {
            match told {
                Told::Room(room) => self.party_room(*room),
                Told::Lost => {
                    if let Some(seat) = &mut self.party.seat {
                        seat.lost = true;
                    }
                }
                Told::Closed(reason) => {
                    self.party_over();
                    let words = pages::over(&reason);
                    ask.announce(words);
                    self.toast = Some((words.into(), false, now + TOAST));
                    self.party_ask();
                }
            }
            ask.refresh();
        }
        if self.party.seat.as_ref().is_some_and(|seat| seat.look_at.is_some_and(|at| at <= now)) {
            self.party_follow(ask);
        }
    }

    /// The room as it is now.
    fn party_room(&mut self, room: Room) {
        let Some(seat) = &mut self.party.seat else { return };
        // An answer to a command may come after a newer word from the stream.
        if room.id != seat.room.id || room.state.rev < seat.room.state.rev {
            return;
        }
        if room.state.seq != seat.room.state.seq {
            seat.ahead = None;
        }
        (seat.room, seat.lost, seat.look_at) = (room, false, Some(Instant::now()));
        self.party_titles();
    }

    /// Asks what the queue's titles are called, those that aren't known.
    fn party_titles(&self) {
        let Some(seat) = self.party.seat.as_ref().filter(|_| matches!(self.screen, Screen::Party(_))) else { return };
        let mut unknown: Vec<String> = Vec::new();
        for id in &seat.room.queue {
            if !id.is_empty() && !self.party.titles.contains_key(id) && !unknown.contains(id) {
                unknown.push(id.clone());
            }
        }
        // The next time asks for more, when these are here.
        unknown.truncate(10);
        if !unknown.is_empty() {
            self.party_work(move |api| {
                let named = |id: String| {
                    let title = api.title(&id).unwrap_or_else(|| "A title that is gone".into());
                    (id, title)
                };
                Arrived::Titles(unknown.into_iter().map(named).collect())
            });
        }
    }

    /// Brings the player to where the room is, and says how it does.
    fn party_follow(&mut self, ask: &mut Ask) {
        let playing = self.playing_item().map(str::to_owned);
        let Some(seat) = &mut self.party.seat else { return };
        seat.look_at = None;
        let state = seat.room.state.clone();
        let item = state.item_id.clone().filter(|_| !seat.room.blocked && !seat.room.time_up);
        let Some(item) = item else {
            // It may not be watched here: what plays stops, and the room goes on.
            if seat.here && !seat.aside {
                (seat.here, seat.opened) = (false, None);
                self.stop_film();
                ask.refresh();
            }
            return;
        };
        if seat.opened.as_ref() != Some(&(item.clone(), state.index)) && !seat.aside && seat.ended != Some(state.seq) {
            seat.opened = Some((item.clone(), state.index));
            (seat.here, seat.ahead, seat.keeper) = (false, None, Keeper::default());
            if playing.as_ref() != Some(&item) {
                self.play(item, false, None);
                return;
            }
        }
        if playing.as_ref() != Some(&item) {
            // It was here and was put away, or something else was put on.
            if std::mem::take(&mut seat.here) {
                seat.aside = true;
                ask.refresh();
            }
            if seat.aside {
                seat.says(true);
            }
            return;
        }
        seat.here = true;
        if seat.aside {
            return seat.says(true);
        }
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let status = player.status();
        let server = seat.link.server_ms();
        let want = place(&state, server);
        seat.ahead = seat.ahead.filter(|to| want < *to);
        let speed = player.speed();
        let mine = Mine {
            at: status.position,
            duration: status.duration.or(film.duration),
            playing: status.state == State::Playing,
            busy: status.state == State::Loading,
            speed,
        };
        let step = match seat.ahead {
            Some(_) if mine.playing => Move::Pause,
            Some(_) => Move::Stay,
            None => seat.keeper.next(&state, mine, &seat.limits, clock_ms(), server),
        };
        let mut engine = Today(player.as_mut());
        match step {
            Move::Stay => {}
            Move::Pause => engine.pause(),
            Move::Play => engine.play(),
            Move::Speed(to) => engine.set_speed(to),
            Move::Seek(to) => {
                engine.seek(to);
                film.status.position = to;
            }
            Move::Next => {}
        }
        if matches!(step, Move::Pause | Move::Play | Move::Seek(_)) {
            film.status = player.status();
            film.next_tick = Instant::now() + CLOSE_LOOK;
            ask.refresh();
        }
        let settled = !mine.busy && seat.keeper.settled();
        seat.says(settled);
        // A room that stands still says so when it moves: until then nothing is looked at.
        let until_start = Duration::from_secs_f64(((state.at_ms - server) / 1000.0).clamp(0.0, 60.0));
        let wait = if !settled || matches!(step, Move::Pause | Move::Play) {
            Some(CLOSE_LOOK)
        } else if moving(&state, server) {
            Some(LOOK)
        } else if state.paused || state.waiting {
            None
        } else {
            Some(until_start)
        };
        seat.look_at = wait.map(|wait| Instant::now() + wait);
        if step == Move::Next {
            self.party_ended(&state);
        }
    }

    /// The room's title is over. Whoever may asks for the next one; the first to ask is the one that counts.
    fn party_ended(&mut self, state: &crate::party::wire::State) {
        let Some(seat) = &mut self.party.seat else { return };
        if state.index + 1 < seat.room.queue.len() {
            if seat.room.can_control {
                self.party_send(Command { if_seq: Some(state.seq), ..Command::new("next") });
            }
            return;
        }
        (seat.ended, seat.here, seat.look_at) = (Some(state.seq), false, None);
        self.stop_film();
    }

    /// The seat is gone. What plays goes on here, by itself and at the person's own speed.
    fn party_over(&mut self) {
        let kept = self.in_party();
        self.party.seat = None;
        if let (true, Some(film), Some(player)) = (kept, &self.film, &mut self.player) {
            Today(player.as_mut()).set_speed(film.speed);
        }
    }

    // ---- The screen ------------------------------------------------------------------------------------------------

    pub(super) fn party_route(&mut self, to: &str) -> bool {
        if !matches!(to, "/party" | "native:party") {
            return false;
        }
        self.open_party();
        true
    }

    pub(super) fn open_party(&mut self) {
        if !matches!(self.screen, Screen::Party(_)) {
            if let (Screen::Disc, Some(deck)) = (&self.screen, &mut self.disc) {
                deck.corner = true;
            }
            let under = std::mem::replace(&mut self.screen, Screen::Loading);
            self.screen = Screen::Party(Box::new(Over { view: View::new(), under }));
        }
        self.party_ask();
        self.party_titles();
        if self.party.household.is_empty() {
            self.party_work(|api| {
                let (_, people) = api.profiles().unwrap_or_default();
                let guest = |one: Profile| {
                    let name = one.display_name.filter(|name| !name.is_empty()).unwrap_or(one.name);
                    Guest { id: one.id, name }
                };
                Arrived::Household(people.into_iter().map(guest).collect())
            });
        }
    }

    pub(super) fn leave_party_screen(&mut self) -> bool {
        if !matches!(self.screen, Screen::Party(_)) {
            return false;
        }
        if let Screen::Party(over) = std::mem::replace(&mut self.screen, Screen::Loading) {
            uncovered(self, over.under);
        }
        true
    }

    pub(super) fn party_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        // What plays can be shared unless it is the party's already.
        let shared = self.in_party();
        let film = self.film.as_ref().filter(|film| !shared && shareable(film));
        let seat = self.party.seat.as_ref();
        let cx = Cx {
            signed_in: self.api.is_some(),
            info: self.party.info.as_ref(),
            room: seat.map(|seat| &seat.room),
            lost: seat.is_some_and(|seat| seat.lost),
            aside: seat.is_some_and(|seat| seat.aside || seat.ended.is_some()),
            here: film.map(|film| (film.title.as_str(), film.audio_only)),
            household: &self.party.household,
            declined: &self.party.declined,
            titles: &self.party.titles,
        };
        let Screen::Party(over) = &mut self.screen else { unreachable!("only asked for while it is open") };
        let view = &mut over.view;
        let (items, title) = (pages::items(view, &cx), pages::title(&cx));
        view.drawn = crate::settings::acts_of(&items);
        let fresh = std::mem::take(&mut view.fresh);
        if let Some(before) = before
            && !fresh
            && before.id == NodeId::of(&title)
        {
            view.scrolled = before.scrollers.first().map(|list| list.offset);
        }
        let show = Shown {
            title: &title,
            items: &items,
            note: view.note.as_ref(),
            busy: view.busy,
            scrolled: view.scrolled,
            fresh,
            names: &self.page_theme,
            leaving: "Back",
        };
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(viewport, theme, text, &show)
        })
    }

    /// A button of the party's screen. `true` when it was one.
    pub(super) fn party_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        let Screen::Party(over) = &self.screen else { return false };
        if name == settings_screens::BACK {
            return self.back();
        }
        let Some(at) = settings_screens::which(name) else { return false };
        match over.view.drawn.get(at).cloned() {
            Some(Act::Press(Press::Party(what))) => self.party_do(what),
            // Enter in the code's line joins.
            Some(Act::Field(_)) if over.view.code.chars().count() == pages::CODE => self.party_do(Asked::Join),
            _ => {}
        }
        ask.refresh();
        true
    }

    /// Typed into the code's line, or its last letter taken away. `false` when it isn't that line.
    pub(super) fn party_typed(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let Screen::Party(over) = &mut self.screen else { return false };
        let ours = over.view.drawn.iter().enumerate().any(|(at, act)| {
            matches!(act, Act::Field(_)) && settings_screens::act_name(at).is_some_and(|name| NodeId::of(name) == id)
        });
        if ours {
            match words {
                Some(words) => over.view.typed(words),
                None => drop(over.view.code.pop()),
            }
        }
        ours
    }

    pub(super) fn party_do(&mut self, what: Asked) {
        if let Screen::Party(over) = &mut self.screen {
            over.view.note = None;
        }
        match what {
            Asked::Show => self.open_party(),
            Asked::Start => self.party_start(),
            Asked::Join => {
                let Some(code) = self.party_view().map(|view| view.code.clone()) else { return };
                self.party_join(Join { code: Some(code), room_id: None, window: WINDOW.into() });
            }
            Asked::Enter(id) => self.party_join(Join { code: None, room_id: Some(id), window: WINDOW.into() }),
            Asked::Decline(id) => self.party.declined.push(id),
            Asked::Send(command) => self.party_send(command),
            Asked::Add { next, now } => self.party_add(next, now),
            Asked::Return => {
                if let Some(seat) = &mut self.party.seat {
                    (seat.aside, seat.ended, seat.opened) = (false, None, None);
                    seat.look_at = Some(Instant::now());
                }
                self.leave_party_screen();
            }
            Asked::Policy(policy) => self.party_change(Some(policy), None),
            Asked::Wait(wait) => self.party_change(None, Some(wait)),
            Asked::Invite(id) => {
                if let Some(view) = self.party_view() {
                    view.invited.push(id.clone());
                }
                self.party_seat_work(move |api, at| {
                    api.invite_to_party(at, &[id]).map(|()| Some("Invited".to_owned()))
                });
            }
            Asked::Host(id) => self.party_seat_work(move |api, at| api.hand_over_party(at, &id).map(|()| None)),
            Asked::Kick(id) => self.party_seat_work(move |api, at| api.kick_from_party(at, &id).map(|()| None)),
            Asked::Leave => {
                self.party_seat_work(|api, at| api.leave_party(at).map(|()| None));
                self.party_over();
            }
            // The room says it ended, to this device as to the others.
            Asked::End => self.party_seat_work(|api, at| api.end_party(at).map(|()| None)),
            Asked::Open(_) | Asked::Guests | Asked::About(_) | Asked::Ending(_) => {
                let Some(view) = self.party_view() else { return };
                match what {
                    Asked::Open(open) => view.open = open,
                    Asked::Guests => view.guests = !view.guests,
                    Asked::About(id) => view.about = Some(id).filter(|id| view.about.as_ref() != Some(id)),
                    Asked::Ending(ending) => view.ending = ending,
                    _ => {}
                }
            }
        }
    }

    fn party_view(&mut self) -> Option<&mut View> {
        if let Screen::Party(over) = &mut self.screen { Some(&mut over.view) } else { None }
    }

    fn party_seat_work(
        &self,
        ask: impl FnOnce(&Api, (&str, &str)) -> Result<Option<String>, crate::api::Failed> + Send + 'static,
    ) {
        let Some(seat) = &self.party.seat else { return };
        let (room, you) = (seat.room.id.clone(), seat.room.you.clone());
        self.party_work(move |api| Arrived::Did(ask(api, (&room, &you)).map_err(|failed| failed.words)));
    }

    fn party_change(&self, policy: Option<Policy>, wait: Option<bool>) {
        let Some(seat) = &self.party.seat else { return };
        let (room, you) = (seat.room.id.clone(), seat.room.you.clone());
        self.party_work(move |api| {
            Arrived::Sent(api.change_party((&room, &you), policy, wait).map_err(|failed| failed.words))
        });
    }

    /// Starts a party with what plays here, and the rest of the queue it plays in.
    fn party_start(&mut self) {
        let Some(film) = self.film.as_ref().filter(|film| shareable(film)) else { return };
        let (items, index) = self.playing_queue().unwrap_or_else(|| (vec![film.item.clone()], 0));
        let position_sec = self.player.as_ref().map_or(0.0, |player| player.status().position);
        let Some(view) = self.party_view() else { return };
        view.busy = true;
        let policy = if view.open { Policy::Everyone } else { Policy::Host };
        let draft = Draft { items, index, position_sec, policy, window: WINDOW.into() };
        self.party_work(move |api| Arrived::In(api.start_party(&draft).map_err(|failed| failed.words)));
    }

    fn party_join(&mut self, join: Join) {
        if let Some(view) = self.party_view() {
            view.busy = true;
        }
        self.party_work(move |api| Arrived::In(api.join_party(&join).map_err(|failed| failed.words)));
    }

    /// Adds what plays here on its own to the party's queue.
    fn party_add(&mut self, next: bool, now: bool) {
        let (Some(seat), Some(film)) = (&mut self.party.seat, &self.film) else { return };
        let mut queue = seat.room.queue.clone();
        let index = seat.room.state.index;
        let at = if next { (index + 1).min(queue.len()) } else { queue.len() };
        queue.insert(at, film.item.clone());
        let command = Command {
            queue: Some(queue),
            index: Some(if now { at } else { index }),
            if_seq: Some(seat.room.state.seq),
            ..Command::new("queue")
        };
        if now {
            (seat.aside, seat.ended) = (false, None);
        }
        self.party_send(command);
    }

    fn party_enter(&mut self, room: Room) {
        let Some(api) = self.api.clone() else { return };
        let limits = self.party.info.as_ref().map(|info| info.limits).unwrap_or_default();
        let every = Duration::from_secs_f64(limits.ping_every_sec.clamp(1.0, 60.0));
        let link = Link::start(&api, &room.id, &room.you, every, &self.waker);
        self.party.seat = Some(Seat {
            link,
            limits,
            keeper: Keeper::default(),
            lost: false,
            opened: None,
            here: false,
            aside: false,
            ended: None,
            told: None,
            ahead: None,
            look_at: Some(Instant::now()),
            room,
        });
        self.party_titles();
    }

    pub(super) fn party_arrived(&mut self, turn: u32, arrived: Arrived, ask: &mut Ask) {
        if turn != self.party.turn {
            return;
        }
        match arrived {
            Arrived::Info(Ok(info)) => self.party_informed(info, ask),
            Arrived::Info(Err(problem)) => {
                log::info!("No word on watch parties: {problem}");
                self.party.ask_at = Some(Instant::now() + INVITES * 5);
                self.party.info.get_or_insert_default();
            }
            Arrived::Household(guests) => self.party.household = guests,
            Arrived::Titles(titles) => {
                self.party.titles.extend(titles);
                self.party_titles();
            }
            Arrived::In(result) => {
                if let Some(view) = self.party_view() {
                    (view.busy, view.fresh) = (false, result.is_ok());
                    view.code.clear();
                }
                match result {
                    Ok(room) => {
                        ask.announce(format!("You're in {}", room.name));
                        self.party_enter(room);
                    }
                    Err(problem) => self.party_say(problem, true, ask),
                }
            }
            Arrived::Sent(Ok(room)) => self.party_room(room),
            Arrived::Did(Ok(None)) => {}
            Arrived::Did(Ok(Some(words))) => self.party_say(words, false, ask),
            Arrived::Sent(Err(problem)) | Arrived::Did(Err(problem)) => self.party_say(problem, true, ask),
        }
        ask.refresh();
    }

    fn party_informed(&mut self, info: Info, ask: &mut Ask) {
        // An invitation that is gone was answered or ran out: nothing more to remember of it.
        let there = |id: &String| info.rooms.iter().any(|room| room.id == *id);
        self.party.declined.retain(there);
        self.party.told.retain(there);
        if self.party.seat.is_none() && info.can_join {
            let fresh: Vec<_> = pages::invitations(&info, &self.party.declined)
                .filter(|room| !self.party.told.contains(&room.id))
                .cloned()
                .collect();
            for room in fresh {
                if !matches!(self.screen, Screen::Party(_)) {
                    let words = format!("{} invited you to {}. Join it from Watch party.", room.host_name, room.name);
                    ask.announce(words.clone());
                    self.toast = Some((words, false, Instant::now() + TOAST));
                }
                self.party.told.push(room.id);
            }
        }
        // Nobody can be invited while they are off, or while the app is put away.
        let every = if info.enabled { INVITES } else { INVITES * 5 };
        self.party.ask_at = (!self.remote.is_away()).then(|| Instant::now() + every);
        self.party.info = Some(info);
    }

    fn party_say(&mut self, words: String, bad: bool, ask: &mut Ask) {
        ask.announce(words.clone());
        match self.party_view() {
            Some(view) => view.note = Some(Note { words, bad }),
            None => self.toast = Some((words, bad, Instant::now() + TOAST)),
        }
    }

    pub(super) fn party_alarm(&self) -> Option<Instant> {
        let look = self.party.seat.as_ref().and_then(|seat| seat.look_at);
        [look, self.party.ask_at].into_iter().flatten().min()
    }
}

impl Seat {
    /// Tells the room how the player does, when that is news.
    fn says(&mut self, ready: bool) {
        let now = (ready, self.room.state.rev);
        if self.told.replace(now) != Some(now) {
            self.link.says(now.0, now.1);
        }
    }
}
