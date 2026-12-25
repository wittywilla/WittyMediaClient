//! Watch parties, in the app: the seat this device has in one, its player kept where the room is, what the person does
//! with the player sent to the room instead, and the screen. The rules are in `crate::party`.

use std::collections::{BTreeMap, BTreeSet};

use super::remote::uncovered;
use super::*;
use crate::diagnostics::outside;
use crate::party::link::{Heard as Told, Link, clock_ms};
use crate::party::pages::{self, Cx, Guest, Offered, View};
use crate::party::sync::{Keeper, Mine, Move, moving, place};
use crate::party::wire::{Change, Command, Draft, Info, Join, Limits, Policy, Room};
use crate::settings::{Act, Field as Typed, Note, Press};
use crate::settings_screens::{self, Show as Shown};

pub(super) use crate::party::pages::Do as Asked;

/// How often a playing title is compared with the room.
const LOOK: Duration = Duration::from_millis(500);
/// The same while the player is on its way to where the room is.
const CLOSE_LOOK: Duration = Duration::from_millis(100);
/// How long an answer about invitations is taken as new when another page is opened. Nothing asks by itself: an app that
/// does nothing sleeps, and the server's events wake it.
const INVITES: Duration = Duration::from_secs(60);
/// How long an invitation stands over the screen. It stays on the party's own screen after that.
const BANNER: Duration = Duration::from_secs(30);
/// Where this device keeps the invitations that were declined.
const KEPT: &str = "watch party";
/// The narrowest window the party fits in beside the picture.
const BESIDE: f32 = 900.0;
const JOIN: &str = "party/join";
const DECLINE: &str = "party/decline";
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
    /// What a title's page asked to play, and whether to play it on another device rather than in a party.
    Offered(Result<Offered, String>, bool),
    /// The secret of an invitation's link.
    Link(Result<String, String>),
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
    /// How far the player is behind the room, in seconds, while it follows it.
    drift: Option<f64>,
}

/// An invitation that stands over the screen.
struct Banner {
    room: String,
    words: String,
    until: Instant,
    /// Focus was given to its first button.
    entered: bool,
}

#[derive(Default)]
pub(super) struct Party {
    info: Option<Info>,
    seat: Option<Seat>,
    household: Vec<Guest>,
    declined: BTreeSet<String>,
    titles: BTreeMap<String, String>,
    /// Invitations the person was told of.
    told: Vec<String>,
    banner: Option<Banner>,
    /// The scene under the banner is being drawn.
    under_banner: bool,
    /// When the server was last asked, and the page that was the newest then.
    asked: Option<(Instant, u64)>,
    turn: u32,
}

impl Party {
    /// The room this device sits in.
    pub(super) fn room(&self) -> Option<&Room> {
        self.seat.as_ref().map(|seat| &seat.room)
    }

    /// Lets the room go on without this player for a while. `false` when it already does, or there is no room.
    pub(super) fn step_aside(&mut self) -> bool {
        let Some(seat) = self.seat.as_mut().filter(|seat| !seat.aside) else { return false };
        seat.aside = true;
        true
    }

    /// Back with the room: the player is taken to where it is.
    pub(super) fn come_back(&mut self) {
        if let Some(seat) = &mut self.seat {
            (seat.aside, seat.look_at) = (false, Some(Instant::now()));
        }
    }

    /// The party this device sits in, and who else is in it, by id and name.
    pub(super) fn others(&self) -> Option<(String, Vec<(String, String)>)> {
        let room = &self.seat.as_ref()?.room;
        let others = room.members.iter().filter(|member| !member.you);
        Some((room.id.clone(), others.map(|member| (member.id.clone(), member.name.clone())).collect()))
    }

    /// How many are in the party this device sits in, for the player's button. `None` where there are no parties.
    pub(super) fn on_button(&self) -> Option<usize> {
        let there = self.info.as_ref().is_some_and(|info| info.enabled && (info.can_start || info.can_join));
        match &self.seat {
            Some(seat) => Some(seat.room.members.len()),
            None => there.then_some(0),
        }
    }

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
        self.party.asked = Some((Instant::now(), self.next_id));
        self.party_work(|api| Arrived::Info(api.party_info().map_err(|failed| failed.words)));
    }

    /// The app is on the screen again, maybe after the device slept.
    pub(super) fn party_shown(&mut self) {
        if let Some(seat) = &mut self.party.seat {
            seat.link.woke();
            seat.look_at = Some(Instant::now());
        }
        self.party_ask();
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
        // Somebody uses the app and opened another page: a server that doesn't tell of invitations is asked with it.
        let news = |(at, page): (Instant, u64)| page != self.next_id && now.duration_since(at) >= INVITES;
        if self.party.seat.is_none() && !self.remote.is_away() && self.party.asked.is_some_and(news) {
            self.party_ask();
        }
        if self.party.banner.as_ref().is_some_and(|banner| banner.until <= now) {
            self.party.banner = None;
            ask.refresh();
        }
        if let Some(banner) = self.party.banner.as_mut().filter(|banner| !banner.entered) {
            banner.entered = true;
            // Nothing else has focus over a film.
            if matches!(self.screen, Screen::Player) {
                ask.focus(NodeId::of(JOIN));
            }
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
        let before = seat.drift.take();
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
        // To a tenth: the words on the party's screen change no more often than that.
        seat.drift = Some(((want - mine.at) * 10.0).round() / 10.0).filter(|_| moving(&state, server));
        if seat.drift != before && matches!(self.screen, Screen::Party(_)) {
            ask.refresh();
        }
        let step = match seat.ahead {
            Some(_) if mine.playing => Move::Pause,
            Some(_) => Move::Stay,
            None => seat.keeper.next(&state, mine, &seat.limits, clock_ms(), server),
        };
        let engine = player.as_mut();
        match step {
            Move::Stay => {}
            Move::Pause => engine.pause(),
            Move::Play => engine.play(),
            Move::Speed(to) => engine.set_speed(to),
            Move::Seek(to) => {
                engine.seek(to);
                film.status.position = to;
                film.view.sent(status.position, to, Instant::now());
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
            player.set_speed(film.speed);
        }
    }

    // ---- The screen ------------------------------------------------------------------------------------------------

    pub(super) fn party_route(&mut self, to: &str) -> bool {
        if let Some(item) = to.strip_prefix("native:watchParty/") {
            self.party_offer(item, false);
            return true;
        }
        if let Some(item) = to.strip_prefix("native:playOn/") {
            self.party_offer(item, true);
            return true;
        }
        let place = to.split(['?', '#']).next().unwrap_or(to);
        let code = pages::code_of(place);
        if !matches!(place, "/party" | "native:party") && !(place.starts_with("/party/") && code.is_some()) {
            return false;
        }
        self.open_party();
        if let Some(secret) = pages::secret_of(to) {
            self.party_join(Join { invite: Some(secret), window: WINDOW.into(), ..Join::default() });
        } else if code.is_some() {
            self.party_join(Join { code, window: WINDOW.into(), ..Join::default() });
        } else if let Some(room_id) = pages::room_of(to) {
            // An invitation's notice names the room.
            self.party_join(Join { room_id: Some(room_id), window: WINDOW.into(), ..Join::default() });
        }
        true
    }

    /// Asks what a title's page means by its title: a show is an episode, with the rest of its season after it.
    fn party_offer(&self, item: &str, elsewhere: bool) {
        let item = item.to_owned();
        self.party_work(move |api| Arrived::Offered(api.offered(&item), elsewhere));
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
        let outside = outside::get();
        let declined: Vec<String> = self.party.declined.iter().cloned().collect();
        let beside = self.party_beside();
        let cx = Cx {
            disc: self.disc.is_some(),
            drift: seat.and_then(|seat| seat.drift),
            letters: self.tv || viewport.tv,
            can_copy: outside.can_copy(),
            can_share: outside.can_share(),
            elsewhere: (shared || self.disc.is_some()) && self.remote.offered(),
            signed_in: self.api.is_some(),
            info: self.party.info.as_ref(),
            room: seat.map(|seat| &seat.room),
            lost: seat.is_some_and(|seat| seat.lost),
            aside: seat.is_some_and(|seat| seat.aside || seat.ended.is_some()),
            here: film.map(|film| (film.title.as_str(), film.audio_only)),
            household: &self.party.household,
            declined: &declined,
            titles: &self.party.titles,
        };
        let Screen::Party(over) = &mut self.screen else { unreachable!("only asked for while it is open") };
        let view = &mut over.view;
        if let Some(info) = cx.info {
            view.length = info.limits.code_length.clamp(4, 32);
        }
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
        // Beside the picture, where there is room for both.
        let panel =
            if beside { Viewport { size: (panel_of(viewport), viewport.size.1), ..*viewport } } else { *viewport };
        let mut scene = screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            settings_screens::page(&panel, theme, text, &show)
        });
        if beside {
            put_beside(&mut scene, viewport, panel.size.0);
        }
        scene
    }

    /// Whether the party is shown beside the picture it is about, and not over it.
    pub(super) fn party_beside(&self) -> bool {
        let Screen::Party(over) = &self.screen else { return false };
        let wide = self.viewport.is_some_and(|viewport| viewport.size.0 >= BESIDE);
        wide && matches!(over.under, Screen::Player) && self.film.as_ref().is_some_and(|film| !film.audio_only)
    }

    // ---- An invitation, over whatever is on the screen ----------------------------------------------------------------

    /// The whole scene with the invitation over it, while there is one to show.
    pub(super) fn party_banner(
        &mut self,
        viewport: &Viewport,
        before: Option<&Scene>,
        text: &mut Text,
    ) -> Option<Scene> {
        if self.party.under_banner || self.party.banner.is_none() || matches!(self.screen, Screen::Party(_)) {
            return None;
        }
        self.party.under_banner = true;
        let mut scene = App::scene(self, viewport, before, text);
        self.party.under_banner = false;
        let banner = self.party.banner.as_ref()?;
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        screens::invitation(&mut scene, viewport, &theme, &banner.words, (JOIN, DECLINE));
        Some(scene)
    }

    /// Over a film the arrows seek, so while an invitation is there they go between its two buttons instead, and Back
    /// puts it away. `true` when the key was its.
    pub(super) fn party_banner_key(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if self.party.banner.is_none() || !matches!(self.screen, Screen::Player) {
            return false;
        }
        match event {
            Event::Left => ask.focus(NodeId::of(JOIN)),
            Event::Right => ask.focus(NodeId::of(DECLINE)),
            Event::Back => {
                self.party.banner = None;
                ask.refresh();
            }
            _ => return false,
        }
        true
    }

    fn party_decline(&mut self, room: String) {
        self.party.banner.take_if(|banner| banner.room == room);
        self.party.declined.insert(room);
        self.party_keep_declined();
    }

    /// Each profile of each server has its own.
    fn party_declined_key(&self) -> Option<String> {
        let api = self.api.as_ref()?;
        Some(format!("declined {} {}", api.server(), api.account().unwrap_or_default()))
    }

    fn party_keep_declined(&mut self) {
        if let Some(key) = self.party_declined_key() {
            let declined = serde_json::json!(self.party.declined);
            self.here.set(self.folder.as_deref(), KEPT, &key, declined);
        }
    }

    fn party_declined(&self) -> BTreeSet<String> {
        let kept = self.party_declined_key().and_then(|key| self.here.get(KEPT, &key).cloned());
        kept.and_then(|kept| serde_json::from_value(kept).ok()).unwrap_or_default()
    }

    /// A button of the party's screen. `true` when it was one.
    pub(super) fn party_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if let Some(banner) = self.party.banner.as_ref().filter(|_| matches!(name, JOIN | DECLINE)) {
            let room = banner.room.clone();
            if name == JOIN {
                self.open_party();
                self.party_do(Asked::Enter(room));
            } else {
                self.party_decline(room);
            }
            ask.refresh();
            return true;
        }
        if name == screens::PARTY_OPEN {
            self.open_party();
            ask.refresh();
            return true;
        }
        let Screen::Party(over) = &self.screen else { return false };
        if name == settings_screens::BACK {
            return self.back();
        }
        let Some(at) = settings_screens::which(name) else { return false };
        match over.view.drawn.get(at).cloned() {
            Some(Act::Press(Press::Party(what))) => self.party_do(what),
            // Enter in the code's line joins, and in the name's line it names or starts.
            Some(Act::Field(Typed::PartyCode)) if over.view.ready() => self.party_do(Asked::Join),
            Some(Act::Field(Typed::PartyName)) if self.party.seat.is_none() => self.party_do(Asked::Start),
            Some(Act::Field(Typed::PartyName)) => self.party_do(Asked::Rename),
            _ => {}
        }
        ask.refresh();
        true
    }

    /// Typed into one of the screen's lines, or its last letter taken away. `false` when it isn't one of them.
    pub(super) fn party_typed(&mut self, id: NodeId, words: Option<&str>) -> bool {
        let Screen::Party(over) = &mut self.screen else { return false };
        let line = over.view.drawn.iter().enumerate().find_map(|(at, act)| match act {
            Act::Field(field) if settings_screens::act_name(at).is_some_and(|name| NodeId::of(name) == id) => {
                Some(*field)
            }
            _ => None,
        });
        let view = &mut over.view;
        match (line, words) {
            (Some(Typed::PartyName), Some(words)) => {
                let more = words.chars().filter(|letter| !letter.is_control());
                view.name = view.name.chars().chain(more).take(pages::LONGEST_NAME).collect();
            }
            (Some(Typed::PartyName), None) => drop(view.name.pop()),
            (Some(_), Some(words)) => view.typed(words),
            (Some(_), None) => drop(view.code.pop()),
            (None, _) => return false,
        }
        true
    }

    pub(super) fn party_do(&mut self, what: Asked) {
        if let Screen::Party(over) = &mut self.screen {
            over.view.note = None;
        }
        match what {
            Asked::Show => self.open_party(),
            Asked::Start => self.party_start(),
            Asked::Join => {
                let Some(view) = self.party_view() else { return };
                let invite = view.secret();
                let code = view.party_code().filter(|_| invite.is_none());
                self.party_join(Join { code, invite, room_id: None, window: WINDOW.into() });
            }
            Asked::Enter(id) => {
                self.party_join(Join { room_id: Some(id), window: WINDOW.into(), ..Join::default() });
            }
            Asked::Decline(id) => self.party_decline(id),
            Asked::Send(command) => self.party_send(command),
            Asked::Add { next, now } => self.party_add(next, now),
            Asked::Return => {
                if let Some(seat) = &mut self.party.seat {
                    (seat.aside, seat.ended, seat.opened) = (false, None, None);
                    seat.look_at = Some(Instant::now());
                }
                self.leave_party_screen();
            }
            Asked::Policy(policy) => self.party_change(Change { policy: Some(policy), ..Change::default() }),
            Asked::Wait(wait) => self.party_change(Change { wait_for_all: Some(wait), ..Change::default() }),
            Asked::Rename => {
                let Some(view) = self.party_view() else { return };
                let name = view.name.trim().to_owned();
                if !name.is_empty() {
                    view.naming = false;
                    self.party_change(Change { name: Some(name), ..Change::default() });
                }
            }
            Asked::Link => {
                let Some(seat) = &self.party.seat else { return };
                let (room, you) = (seat.room.id.clone(), seat.room.you.clone());
                self.party_work(move |api| {
                    let made = api.invite_to_party((&room, &you), &[]);
                    Arrived::Link(made.map(|made| made.secret).map_err(|failed| failed.words))
                });
            }
            Asked::CopyCode | Asked::CopyLink | Asked::ShareLink => self.party_hand_out(&what),
            Asked::Elsewhere => {
                let now = self.handed();
                self.leave_party_screen();
                self.open_remote(now);
            }
            Asked::Invite(id) => {
                if let Some(view) = self.party_view() {
                    view.invited.push(id.clone());
                }
                self.party_seat_work(move |api, at| api.invite_to_party(at, &[id]).map(|_| Some("Invited".to_owned())));
            }
            Asked::Host(id) => self.party_seat_work(move |api, at| api.hand_over_party(at, &id).map(|()| None)),
            Asked::Kick(id) => self.party_seat_work(move |api, at| api.kick_from_party(at, &id).map(|()| None)),
            Asked::Leave => {
                let left = "You left the watch party.".to_owned();
                self.party_seat_work(|api, at| api.leave_party(at).map(|()| Some(left)));
                self.party_over();
            }
            // The room says it ended, to this device as to the others.
            Asked::End => self.party_seat_work(|api, at| api.end_party(at).map(|()| None)),
            Asked::Open(_)
            | Asked::Patience(_)
            | Asked::Rest(_)
            | Asked::Letter(_)
            | Asked::Rub
            | Asked::Naming(_)
            | Asked::Guests
            | Asked::About(_)
            | Asked::Ending(_) => {
                let Some(view) = self.party_view() else { return };
                match what {
                    Asked::Open(open) => view.open = open,
                    Asked::Patience(wait) => view.wait = wait,
                    Asked::Rest(rest) => view.rest = rest,
                    Asked::Letter(letter) => view.typed(letter.encode_utf8(&mut [0; 4])),
                    Asked::Rub => drop(view.code.pop()),
                    Asked::Naming(naming) => (view.naming, view.name) = (naming, String::new()),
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

    fn party_change(&self, mut change: Change) {
        let Some(seat) = &self.party.seat else { return };
        let room = seat.room.id.clone();
        change.member.clone_from(&seat.room.you);
        self.party_work(move |api| Arrived::Sent(api.change_party(&room, &change).map_err(|failed| failed.words)));
    }

    /// Puts the code or the link on the clipboard, or hands the link to the system's share sheet.
    fn party_hand_out(&mut self, what: &Asked) {
        let code = self.party.seat.as_ref().map(|seat| seat.room.code.clone());
        let Some(view) = self.party_view() else { return };
        let words = if *what == Asked::CopyCode { code } else { view.link.clone() };
        let Some(words) = words else { return };
        let outside = outside::get();
        let (done, said) = match what {
            Asked::ShareLink => (outside.share("Watch party", &words), "Shared"),
            _ => (outside.copy(&words), "Copied"),
        };
        view.note = Some(match done {
            Ok(()) => Note { words: said.into(), bad: false },
            Err(why) => Note { words: format!("That didn't work: {why}"), bad: true },
        });
    }

    /// Starts a party with the title whose page asked for it, or what plays here and the queue it plays in.
    fn party_start(&mut self) {
        let offered = self.party_view().and_then(|view| view.offered.clone().map(|offered| (offered, view.rest)));
        let (items, index, position_sec) = match (offered, self.film.as_ref().filter(|film| shareable(film))) {
            (Some((offered, true)), _) => {
                let (items, index) = crate::remote::rules::part_of(&offered.items, offered.index);
                (items, index, 0.0)
            }
            (Some((offered, false)), _) => (vec![offered.item], 0, 0.0),
            (None, Some(film)) => {
                let (items, index) = self.playing_queue().unwrap_or_else(|| (vec![film.item.clone()], 0));
                (items, index, self.player.as_ref().map_or(0.0, |player| player.status().position))
            }
            (None, None) => return,
        };
        let Some(view) = self.party_view() else { return };
        view.busy = true;
        let policy = if view.open { Policy::Everyone } else { Policy::Host };
        let name = Some(view.name.trim().to_owned()).filter(|name| !name.is_empty());
        let wait_for_all = view.wait;
        let draft = Draft { items, index, position_sec, name, policy, wait_for_all, window: WINDOW.into() };
        self.party_work(move |api| Arrived::In(api.start_party(&draft).map_err(|failed| failed.words)));
    }

    fn party_join(&mut self, join: Join) {
        if let Some(view) = self.party_view() {
            view.busy = true;
        }
        self.party_work(move |api| Arrived::In(api.join_party(&join).map_err(|failed| failed.words)));
    }

    /// Adds the title whose page asked for it, or what plays here on its own, to the party's queue.
    fn party_add(&mut self, next: bool, now: bool) {
        let offered = self.party_view().and_then(|view| view.offered.take()).map(|offered| offered.item);
        let Some(item) = offered.or_else(|| self.film.as_ref().map(|film| film.item.clone())) else { return };
        let Some(seat) = &mut self.party.seat else { return };
        let mut queue = seat.room.queue.clone();
        let index = seat.room.state.index;
        let at = if next { (index + 1).min(queue.len()) } else { queue.len() };
        queue.insert(at, item);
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
            drift: None,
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
                    if result.is_ok() {
                        (view.offered, view.link, view.name) = (None, None, String::new());
                    }
                }
                match result {
                    Ok(room) => {
                        ask.announce(format!("You're in {}", room.name));
                        self.party_enter(room);
                    }
                    Err(problem) => self.party_say(problem, true, ask),
                }
            }
            Arrived::Offered(Ok(offered), true) => self.open_remote(Some(crate::remote::pages::Handed::of(offered))),
            Arrived::Offered(Ok(offered), false) if offered.disc.is_some() => {
                self.party_say(
                    "A disc can't be watched in a party. Play it here, or on another device from its page.".into(),
                    true,
                    ask,
                );
            }
            Arrived::Offered(Ok(offered), false) => {
                self.open_party();
                if let Some(view) = self.party_view() {
                    view.offered = Some(offered);
                }
            }
            Arrived::Offered(Err(problem), _) => self.party_say(problem, true, ask),
            Arrived::Link(Ok(secret)) => {
                let code = self.party.seat.as_ref().map(|seat| seat.room.code.as_str());
                let link = self.api.as_ref().zip(code).map(|(api, code)| pages::link_of(api.server(), code, &secret));
                if let Some(view) = self.party_view() {
                    view.link = link;
                }
            }
            Arrived::Link(Err(problem)) => self.party_say(problem, true, ask),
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
        let kept = self.party_declined();
        self.party.declined = kept.iter().filter(|id| there(id)).cloned().collect();
        if self.party.declined != kept {
            self.party_keep_declined();
        }
        self.party.told.retain(there);
        self.party.banner.take_if(|banner| !there(&banner.room));
        if self.party.seat.is_none() && info.can_join {
            let declined: Vec<String> = self.party.declined.iter().cloned().collect();
            let fresh: Vec<_> = pages::invitations(&info, &declined)
                .filter(|room| !self.party.told.contains(&room.id))
                .cloned()
                .collect();
            for room in fresh {
                if !matches!(self.screen, Screen::Party(_)) {
                    let words = format!("{} invited you to {}.", room.host_name, room.name);
                    ask.announce(format!("{words} Join or decline it at the top of the screen."));
                    let until = Instant::now() + BANNER;
                    self.party.banner = Some(Banner { room: room.id.clone(), words, until, entered: false });
                }
                self.party.told.push(room.id);
            }
        }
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
        let banner = self.party.banner.as_ref().map(|banner| banner.until);
        [look, banner].into_iter().flatten().min()
    }
}

/// How wide the party is beside the picture.
fn panel_of(viewport: &Viewport) -> f32 {
    (viewport.size.0 * 0.4).clamp(360.0, 620.0)
}

/// Moves a page that was laid out for its own part of the window to the right edge, and puts the picture beside it.
fn put_beside(scene: &mut Scene, viewport: &Viewport, panel: f32) {
    let (width, height) = viewport.size;
    let left = width - panel;
    for node in scene.nodes.iter_mut().filter(|node| node.scroller.is_none()) {
        node.rect = node.rect.translated(left, 0.0);
    }
    for list in scene.scrollers.iter_mut().filter(|list| list.parent.is_none()) {
        list.viewport = list.viewport.translated(left, 0.0);
    }
    scene.size = viewport.size;
    let picture = Rect::new(0.0, 0.0, left, height);
    let black = Paint::Box { fill: Fill::Solid(screens::black(255)), radius: 0.0, border: None };
    scene.push("party/behind", picture, None, black);
    let node = scene.push("party/picture", picture, None, Paint::Video);
    node.access = Some(witty_scene::Access::new(witty_scene::Role::Image, "What the party plays"));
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
