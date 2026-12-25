//! What the app does with Search: it is a place in the trail like a page, but the app's own, so opening a title from it
//! and coming back finds it as it was left. The words and the answers are `crate::search`; this asks the server, away
//! from the window's thread, and puts what comes back where it belongs.

use std::sync::atomic::Ordering;

use super::*;
use crate::api::{Kinds, Window};
use crate::screens::search as drawn;
use crate::search::{Found, Search, Wanted};
use witty_shell::speech::{self, Spoken};

/// Every search in the trail, and what this account searched for lately.
#[derive(Default)]
pub(super) struct State {
    /// By the number of its place in the trail.
    open: Vec<(u64, Search)>,
    recent: Vec<String>,
    /// The recent searches have to be asked for again.
    recent_stale: bool,
    /// Why the last thing asked about them didn't happen.
    note: Option<String>,
    /// What each library holds, as far as it was needed.
    kinds: Arc<Kinds>,
    /// The place of the search that was drawn last, whose scrolling the last scene has.
    drawn: Option<u64>,
    /// Counts the sign-ins, so that an answer for one never lands in the next.
    session: u64,
    /// Whether the server takes wishes from this person, and whether that has to be asked. Not until it has said so.
    wishes: bool,
    wishes_stale: bool,
    /// The server's legal notice for results, once it came.
    notice: Option<String>,
    /// Listening to somebody, and the number of this time, so that an earlier one is no longer heeded.
    listening: bool,
    heard: u64,
}

/// Something about searching came back.
pub(super) enum Arrived {
    /// It was for older words before it was even asked.
    Stale,
    Found {
        place: u64,
        serial: u64,
        more: bool,
        result: Result<(Found, Option<Kinds>), String>,
    },
    /// What was searched for lately, for the sign-in with this number.
    Recent(u64, Result<Vec<String>, String>),
    /// Searches were forgotten, or not.
    Forgotten(u64, Result<(), String>),
    /// The legal notice for results.
    Notice(u64, Result<String, String>),
    /// Whether a title that isn't here can be asked for.
    Wishes(u64, bool),
    /// What the system heard somebody say, for this time of listening.
    Spoke(u64, Spoken),
}

/// What a route searches for, when it opens Search: nothing for one that doesn't say.
fn searched(route: &str) -> Option<String> {
    let target = router::resolve(&Default::default(), route).filter(|target| target.page == "search")?;
    Some(target.params.into_iter().find(|(name, _)| *name == "q").map(|(_, words)| words).unwrap_or_default())
}

impl Entry {
    /// Whether this place is Search, which has no page of the server's.
    pub(super) fn is_search(&self) -> bool {
        searched(&self.route).is_some()
    }
}

impl Client {
    /// The place on top of the trail is Search: opens it there. `false` when it is a page.
    pub(super) fn open_search(&mut self) -> bool {
        let Some(top) = self.trail.last() else { return false };
        let Some(words) = searched(&top.route) else { return false };
        let place = top.id;
        // Those whose place has gone go too.
        self.search.open.retain(|(place, _)| self.trail.iter().any(|entry| entry.id == *place));
        let mut search = Search::new(self.tv);
        search.set(&words, Instant::now());
        self.search.open.push((place, search));
        (self.search.recent_stale, self.search.note) = (true, None);
        (self.search.wishes, self.search.wishes_stale) = (false, true);
        if matches!(self.screen, Screen::Page | Screen::Loading | Screen::Failed | Screen::Search) {
            self.screen = Screen::Search;
        }
        true
    }

    /// A route that searches, while Search is on the screen: the words are put in it. `true` when it was one.
    pub(super) fn search_route(&mut self, to: &str) -> bool {
        if !matches!(self.screen, Screen::Search) {
            return false;
        }
        let Some(words) = searched(to) else { return false };
        if let Some(search) = self.searching().filter(|_| !words.is_empty()) {
            search.set(&words, Instant::now());
        }
        true
    }

    /// Whether the place that Back would show is Search, with a page on its way over it.
    pub(super) fn search_under(&self) -> bool {
        self.trail.iter().rev().nth(1).is_some_and(Entry::is_search)
    }

    /// The newest search in the trail, which is the one on the screen when one is.
    fn searching(&mut self) -> Option<&mut Search> {
        let place = self.trail.iter().rev().find(|entry| entry.is_search())?.id;
        self.search.open.iter_mut().find(|(at, _)| *at == place).map(|(_, search)| search)
    }

    /// The same, to read.
    pub(super) fn search_at_top(&self) -> Option<&Search> {
        let place = self.trail.iter().rev().find(|entry| entry.is_search())?.id;
        self.search.open.iter().find(|(at, _)| *at == place).map(|(_, search)| search)
    }

    /// The same, only while it is on the screen.
    pub(super) fn search_shown(&mut self) -> Option<&mut Search> {
        if matches!(self.screen, Screen::Search) { self.searching() } else { None }
    }

    /// Signed out: nothing of what was searched for stays.
    pub(super) fn end_searches(&mut self) {
        self.stop_listening();
        let heard = self.search.heard + 1;
        self.search = State { session: self.search.session + 1, heard, ..State::default() };
    }

    fn stop_listening(&mut self) {
        if self.search.listening
            && let Some(speech) = speech::system()
        {
            speech.stop();
        }
    }

    /// The button: starts listening, or stops. The system asks for the microphone the first time.
    fn listen(&mut self, ask: &mut Ask) {
        if self.search.listening {
            return self.stop_listening();
        }
        let Some(speech) = speech::system() else { return };
        self.search.heard += 1;
        let (tell, waker, heard) = (self.work.sender(), self.waker.clone(), self.search.heard);
        let report = Arc::new(move |spoken| {
            if tell.send(Done::Search(Box::new(Arrived::Spoke(heard, spoken)))).is_ok() {
                waker.wake();
            }
        });
        self.search.note = None;
        match speech.start(report) {
            Ok(()) => {
                self.search.listening = true;
                ask.announce("Listening");
            }
            Err(why) => self.search.note = Some(why),
        }
    }

    fn spoke(&mut self, spoken: Spoken, ask: &mut Ask) {
        match spoken {
            Spoken::Words { words, done } => {
                if let Some(search) = self.search_shown() {
                    let now = Instant::now();
                    if done {
                        search.set(&words, now);
                        ask.announce(words);
                    } else {
                        search.replace(&words, now);
                    }
                }
                self.search_due();
            }
            Spoken::Stopped => self.search.listening = false,
            Spoken::Failed(why) => {
                self.search.listening = false;
                ask.announce(why.clone());
                self.search.note = Some(why);
            }
        }
    }

    /// A controller is in use, which can't type: the keyboard on the screen comes.
    pub(super) fn search_by_buttons(&mut self) {
        if let Some(search) = self.search_shown() {
            (search.keys, search.offers_keys) = (true, true);
        }
    }

    /// Where typing goes that isn't in a field: from anywhere on the screen into the search, but for Space, which presses
    /// what has focus unless that is a key of the keyboard on the screen.
    pub(super) fn search_types(&self, focused: Option<NodeId>, words: &str) -> Option<NodeId> {
        let on_key = focused.is_some_and(drawn::is_key);
        (matches!(self.screen, Screen::Search) && (on_key || !words.trim().is_empty()))
            .then(|| NodeId::of(drawn::FIELD))
    }

    /// The field was tapped or clicked while the keyboard on the screen was there: it is typed in from now on.
    pub(super) fn search_pointed(&mut self, id: NodeId, ask: &mut Ask) -> bool {
        let Some(search) = self.search_shown().filter(|search| search.keys) else { return false };
        if id != NodeId::of(drawn::FIELD) {
            return false;
        }
        search.keys = false;
        ask.focus(id);
        ask.refresh();
        true
    }

    /// Typing in the field, by a real keyboard or the system's own. `false` when the event isn't about that.
    pub(super) fn search_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Search) {
            return false;
        }
        let field = NodeId::of(drawn::FIELD);
        match event {
            Event::Button(_) => {
                self.search_by_buttons();
                ask.refresh();
                return false;
            }
            Event::Type(id, _) | Event::Erase(id) if *id == field => {}
            _ => return false,
        }
        let Some(search) = self.searching() else { return false };
        match event {
            Event::Type(_, words) => search.type_in(words, Instant::now()),
            _ => search.erase(Instant::now()),
        }
        // Whoever types on a keyboard needs none on the screen, and goes on in the field.
        search.keys = false;
        ask.focus(field);
        ask.refresh();
        true
    }

    /// Something on the screen was pressed. `false` when it isn't from there.
    pub(super) fn search_act(&mut self, action: &Action, ask: &mut Ask) -> bool {
        if let Action::Navigate(to) = action {
            // The search led somewhere, so it is one to keep. Where it led is for the app to open.
            if to.starts_with("/item/") {
                self.remember_search();
            }
            return false;
        }
        let Action::App(name) = action else { return false };
        if let Some(key) = drawn::key_of(name) {
            let Some(search) = self.search_shown() else { return true };
            let now = Instant::now();
            match key {
                drawn::Key::Type(letter) => search.type_in(letter.encode_utf8(&mut [0; 4]), now),
                drawn::Key::Delete => search.erase(now),
                drawn::Key::Clear => search.clear(),
            }
            // The field hasn't got focus, so a screen reader is told what it holds now.
            ask.announce(match key {
                drawn::Key::Type(' ') => "Space".to_owned(),
                _ if search.words().is_empty() => "Empty".to_owned(),
                _ => search.words().to_owned(),
            });
        } else if let Some(at) = drawn::recent_of(name) {
            let words = self.search.recent.get(at).cloned();
            if let (Some(words), Some(search)) = (words, self.search_shown()) {
                search.set(&words, Instant::now());
            }
        } else if let Some(at) = drawn::forget_of(name) {
            if at < self.search.recent.len() {
                let words = self.search.recent.remove(at);
                ask.announce(format!("Forgot {words}"));
                // On to the one that takes its place, or the one before it.
                let left = self.search.recent.len();
                if let Some(id) = drawn::forget_id(at.min(left.saturating_sub(1))).filter(|_| left > 0) {
                    ask.focus(id);
                }
                self.forget_searches(Some(words));
            }
        } else {
            match *name {
                drawn::FIELD => {
                    if let Some(search) = self.search_shown() {
                        search.hurry(Instant::now());
                    }
                }
                drawn::CLEAR => {
                    if let Some(search) = self.search_shown() {
                        search.clear();
                        if !search.keys {
                            ask.focus(NodeId::of(drawn::FIELD));
                        }
                    }
                }
                drawn::KEYBOARD => self.search_by_buttons(),
                drawn::VOICE => self.listen(ask),
                drawn::AGAIN => {
                    let wanted = self.search_shown().and_then(Search::again);
                    self.ask_search(wanted);
                }
                drawn::MORE => {
                    let wanted = self.search_shown().and_then(Search::more);
                    self.ask_search(wanted);
                }
                drawn::FORGET_ALL => {
                    self.search.recent.clear();
                    ask.announce("Forgot all recent searches");
                    self.forget_searches(None);
                }
                _ => return false,
            }
        }
        self.search_due();
        ask.refresh();
        true
    }

    /// Asks the server, for the search on the screen.
    fn ask_search(&mut self, wanted: Option<Wanted>) {
        let (Some(Wanted { serial, words, cursor }), Some(api)) = (wanted, self.api.clone()) else { return };
        let Some(place) = self.trail.iter().rev().find(|entry| entry.is_search()).map(|entry| entry.id) else { return };
        let Some(newest) = self.searching().map(|search| search.newest()) else { return };
        let kinds = self.search.kinds.clone();
        self.work.start(move || {
            // Someone typed on while this waited for its turn.
            let arrived = if newest.load(Ordering::Relaxed) == serial {
                let more = cursor.is_some();
                Arrived::Found { place, serial, more, result: api.search(&words, cursor, &kinds) }
            } else {
                Arrived::Stale
            };
            Done::Search(Box::new(arrived))
        });
    }

    /// Searches, when the words have stood still for long enough.
    fn search_due(&mut self) {
        let wanted = self.search_shown().and_then(|search| search.take_due(Instant::now()));
        self.ask_search(wanted);
    }

    pub(super) fn search_wake(&mut self, ask: &mut Ask) {
        if self.search_alarm().is_some_and(|due| due <= Instant::now()) {
            self.search_due();
            ask.refresh();
        }
    }

    /// When the words on the screen are to be searched for.
    pub(super) fn search_alarm(&self) -> Option<Instant> {
        if !matches!(self.screen, Screen::Search) {
            return None;
        }
        let place = self.trail.iter().rev().find(|entry| entry.is_search())?.id;
        self.search.open.iter().find(|(at, _)| *at == place)?.1.due()
    }

    pub(super) fn search_arrived(&mut self, arrived: Arrived, ask: &mut Ask) {
        let session = self.search.session;
        match arrived {
            Arrived::Stale => return,
            Arrived::Found { place, serial, more, result } => {
                let Some((_, search)) = self.search.open.iter_mut().find(|(at, _)| *at == place) else { return };
                let (found, learnt) = match result {
                    Ok((found, learnt)) => (Ok(found), learnt),
                    Err(problem) => (Err(problem), None),
                };
                let first = found.as_ref().ok().and_then(|found| found.hits.first()).map(|hit| hit.id.clone());
                if !search.answered(serial, more, found) {
                    return;
                }
                if let Some(learnt) = learnt {
                    Arc::make_mut(&mut self.search.kinds).extend(learnt);
                }
                if matches!(self.screen, Screen::Search) {
                    let status = search.status();
                    // Why it failed is an alert on the screen, which is said by itself.
                    if !status.is_empty() {
                        ask.announce(status);
                    }
                    // The button that was pressed may be gone: on to what it brought.
                    if let Some(first) = first.filter(|_| more) {
                        ask.focus(drawn::hit_id(&first));
                    }
                }
            }
            Arrived::Recent(of, _) | Arrived::Forgotten(of, _) if of != session => return,
            Arrived::Wishes(of, _) if of != session => return,
            Arrived::Wishes(_, takes) => self.search.wishes = takes,
            Arrived::Recent(_, Ok(recent)) => self.search.recent = recent,
            Arrived::Recent(_, Err(problem)) => {
                self.search.note = Some(format!("Your recent searches aren't here. {problem}"));
            }
            Arrived::Forgotten(_, Ok(())) => return,
            Arrived::Notice(of, _) if of != session => return,
            Arrived::Notice(_, Ok(notice)) => self.search.notice = Some(notice),
            // An older server has none to show.
            Arrived::Notice(_, Err(problem)) => log::info!("No notice for search results: {problem}"),
            Arrived::Spoke(heard, _) if heard != self.search.heard => return,
            Arrived::Spoke(_, spoken) => self.spoke(spoken, ask),
            Arrived::Forgotten(_, Err(problem)) => {
                // What is on the screen is what the server has, so those that weren't forgotten come back.
                self.search.recent_stale = true;
                self.search.note = Some(format!("That wasn't forgotten. {problem}"));
            }
        }
        ask.refresh();
    }

    /// Keeps the words on the screen among the recent searches, and asks for those again.
    fn remember_search(&mut self) {
        let Some(words) = self.search_shown().map(|search| search.tidied()).filter(|words| !words.is_empty()) else {
            return;
        };
        let (Some(api), session) = (self.api.clone(), self.search.session) else { return };
        self.work.start(move || {
            if let Err(problem) = api.remember_search(&words) {
                log::warn!("A search wasn't kept: {problem}");
            }
            Done::Search(Box::new(Arrived::Recent(session, api.recent_searches())))
        });
    }

    fn forget_searches(&mut self, words: Option<String>) {
        let (Some(api), session) = (self.api.clone(), self.search.session) else { return };
        self.search.note = None;
        self.work
            .start(move || Done::Search(Box::new(Arrived::Forgotten(session, api.forget_searches(words.as_deref())))));
    }

    /// How far the results were scrolled is only in the scene that was on the screen.
    pub(super) fn search_left(&mut self, before: &Scene) {
        if before.id != NodeId::of(drawn::TITLE) {
            return;
        }
        if !matches!(self.screen, Screen::Search) {
            self.stop_listening();
        }
        let drawn = self.search.drawn;
        let search = self.search.open.iter_mut().find(|(place, _)| Some(*place) == drawn).map(|(_, search)| search);
        let offset = before.scrollers.first().map(|list| list.offset);
        if let (Some(search), Some(offset)) = (search.filter(|search| !search.fresh), offset) {
            search.scrolled = offset;
        }
    }

    pub(super) fn search_scene(&mut self, viewport: &Viewport, text: &mut Text) -> Scene {
        if std::mem::take(&mut self.search.recent_stale)
            && let Some(api) = self.api.clone()
        {
            let session = self.search.session;
            self.work.start(move || Done::Search(Box::new(Arrived::Recent(session, api.recent_searches()))));
        }
        // The server's own search page ends with a button for it while wishes are taken from this person.
        if std::mem::take(&mut self.search.wishes_stale)
            && let Some(api) = self.api.clone()
            && let Some(target) = router::resolve(&self.routes, "/search")
        {
            let session = self.search.session;
            let window = Window {
                form: form_for(viewport),
                size: viewport.size,
                scale: viewport.scale,
                views: false,
            };
            self.work.start(move || {
                let takes = api.screen(&target, window).is_ok_and(|page| drawn::takes_wishes(&page));
                Done::Search(Box::new(Arrived::Wishes(session, takes)))
            });
        }
        if self.search.notice.is_none()
            && let Some(api) = self.api.clone()
        {
            let session = self.search.session;
            self.work.start(move || Done::Search(Box::new(Arrived::Notice(session, api.legal_notice("searchResults")))));
            // Asked once; an empty one is not shown.
            self.search.notice = Some(String::new());
        }
        let rtl = space(viewport, self.letters).right_to_left;
        let theme = self.theme.clone();
        let (recent, note) = (self.search.recent.clone(), self.search.note.clone());
        let notice = self.search.notice.clone().filter(|notice| !notice.is_empty());
        let voice = speech::system().map(|_| self.search.listening);
        let wishes = self.search.wishes;
        self.search.drawn = self.trail.iter().rev().find(|entry| entry.is_search()).map(|entry| entry.id);
        let Some(search) = self.searching() else {
            unreachable!("Search is on the screen only while it is in the trail");
        };
        search.fresh = false;
        let notice = notice.as_deref();
        let page = drawn::Page { search, recent: &recent, note: note.as_deref(), rtl, voice, notice, wishes };
        screens::own(&viewport.comfort, &theme, text, |theme, text| drawn::scene(viewport, theme, text, &page))
    }
}
