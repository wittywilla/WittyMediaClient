//! What the app does for the server's pages beyond showing them: their filters and forms, the menus of their cards, what
//! their buttons ask for that only the app can do (a file, the clipboard, a page over a page), and the page's own menu.
//! What a control is and does is `witty_page`'s; this carries out what it answers.

use serde_json::{Map, Value};
use witty_client_api::types::{EpisodeLayout, SavedView, SavedViewChange, SavedViewInput, UpdatePhase, UpdateStatus};
use witty_page::{Deed, Outcome};
use witty_screens::PropsExt;

use super::livetv;
use super::*;
use crate::api::{encode, filter_of};
use crate::given::{Given, Way};

/// The page's own menu, at its foot.
pub(super) const MENU: &str = "page/menu";
/// Where the version that "Later" was said to is kept.
const LATER: &str = "laterVersion";
/// How far a finger pulls a page that is at its top to ask for it again.
const PULL: f32 = 110.0;
/// How long after a page couldn't be had it is tried again, at first and at most.
const TRY_AGAIN: Duration = Duration::from_secs(5);
const TRY_AT_MOST: Duration = Duration::from_secs(60);

/// What pages keep in the app.
#[derive(Default)]
pub(super) struct State {
    /// What the app adds to the pages itself.
    pub(super) adding: adding::State,
    /// A finger pulls the page down: how far, and when it last moved.
    pulled: Option<(f32, Instant)>,
    /// The page that failed is asked for again then, and how long was waited last.
    again: Option<(Instant, Duration)>,
    /// The views someone saved, as they were last asked for.
    pub(super) views: Vec<SavedView>,
    /// A newer server is ready, which an administrator hasn't been told of here.
    newer: Option<Box<UpdateStatus>>,
    /// A server update waits for an administrator: "You" has a dot until it is installed.
    pub(super) waits: bool,
    /// The colour the window's title bar was last set to go with.
    dark: Option<(bool, [u32; 3])>,
    /// The covers of a music library, where a page has room for them.
    pub(super) covers: covers::Covers,
    /// What has focus.
    pub(super) focused: Option<NodeId>,
    /// What the page's menu was opened from, and on which page: focus goes back to it once the menu has closed.
    opener: Option<(u64, NodeId)>,
}

/// Something a page asked for came back.
pub(super) enum Arrived {
    /// The items of a section a person asked for by hand: the address, and how it went.
    Items { id: u64, epoch: u32, url: String, result: Result<Box<SectionItems>, String> },
    /// A live section as it is now, which nobody asked for by hand.
    Live { id: u64, epoch: u32, result: Result<Box<SectionItems>, String> },
    /// The page again, of which only these sections are taken.
    Sections { id: u64, sections: Vec<String>, result: Result<Box<Document>, String> },
    /// How a section is shown was kept, or not.
    Shown(Result<(), String>),
    /// A file was sent for this command.
    Sent(Box<Deed>, Option<Given>, Result<String, String>),
    /// A file of the server's was kept on this device.
    Kept(Result<PathBuf, String>),
    Views(Result<Vec<SavedView>, String>),
    /// Something the app adds itself.
    Added(Box<adding::Came>),
    /// Covers of a music library.
    Covers(covers::Came),
    /// What the server says of a newer version of itself.
    Newer(Result<Box<UpdateStatus>, String>),
    /// Something about the saved views was done, with words for it.
    Changed(Result<String, String>),
}

/// A card that starts a station from its song says so among its parameters, which a scene's own "play" can't carry:
/// those cards are turned into the station command.
pub(super) fn stations(page: &Page, scene: &mut Scene) {
    for node in &mut scene.nodes {
        let Some(Action::Play { item, queue, .. }) = &node.action else { continue };
        let radio = queue.is_empty()
            && page.node_at(node.id).and_then(|from| from.action.as_ref()).is_some_and(|action| {
                action.item == *item && action.params.flag("radio", false)
            });
        if radio {
            node.action = Some(Action::Command {
                op: witty_page::STATION.to_owned(),
                item: item.clone(),
                section: String::new(),
                params: String::new(),
                confirm: String::new(),
            });
        }
    }
}

/// The dot on the menu's way to "You", over its top right corner.
pub(super) fn dot_on_you(scene: &mut Scene, chrome: &witty_page::Chrome, colour: witty_scene::Rgba) {
    let you = chrome.menu().items.iter().find(|entry| entry.screen == "profiles");
    let Some(id) = you.and_then(|entry| chrome.stop_for(&entry.route)) else { return };
    let Some(at) = scene.node(id).map(|node| node.rect) else { return };
    let paint = Paint::Box { fill: Fill::Solid(colour), radius: 5.0, border: None };
    let dot = scene.push("you/dot", Rect::new(at.right() - 12.0, at.y + 2.0, 10.0, 10.0), None, paint);
    dot.access = Some(witty_scene::Access::new(witty_scene::Role::Status, "A server update is waiting"));
}

impl Client {
    /// The page that is seen, for changing.
    pub(super) fn page_mut(&mut self) -> Option<&mut Page> {
        self.trail.iter_mut().rev().find_map(|entry| entry.page.as_deref_mut())
    }

    pub(super) fn say(&mut self, words: impl Into<String>, bad: bool, ask: &mut Ask) {
        let words = words.into();
        ask.announce(words.clone());
        self.spoken.toast = Some(words.clone());
        self.toast = Some((words, bad, Instant::now() + TOAST));
    }

    /// A control of the page was pressed.
    pub(super) fn control(&mut self, node: &str, part: &str, ask: &mut Ask) {
        let shown_only = self.shown_only();
        let Some(page) = self.page_mut() else { return };
        let outcomes = page.press(node, part);
        // On a page a television only shows, nothing is changed: what was pressed goes back.
        if shown_only && outcomes.iter().any(|outcome| matches!(outcome, Outcome::Run(_))) {
            for outcome in &outcomes {
                if let Outcome::Run(deed) = outcome
                    && let Some(control) = &deed.control
                {
                    page.put_back(control);
                }
            }
            let note = self.tv_note();
            return self.say(note, true, ask);
        }
        self.do_page(outcomes, ask);
    }

    /// Does what a page answered.
    pub(super) fn do_page(&mut self, outcomes: Vec<Outcome>, ask: &mut Ask) {
        for outcome in outcomes {
            match outcome {
                Outcome::Query(changes) => self.query(&changes),
                Outcome::Run(deed) => self.run(*deed, ask),
                Outcome::Items(url) => self.fetch_items(url),
                Outcome::View { section, view } => {
                    let page = self.top_page().map(|page| page.document().page.id.clone());
                    if let (Some(api), Some(page)) = (self.api.clone(), page) {
                        self.work.start(move || {
                            Done::Paged(Box::new(Arrived::Shown(api.show_as(&page, &section, &view))))
                        });
                    }
                }
                Outcome::Focus(id) => ask.focus(id),
                Outcome::Say(words) => ask.announce(words),
                Outcome::Again => {
                    ask.announce("Asking again");
                    self.page_again();
                }
                // By themselves, so nothing is said.
                Outcome::Reread(url) => self.reread(url),
                Outcome::RereadPage => self.page_again(),
                Outcome::Search(words) if words.is_empty() => self.go("/search"),
                Outcome::Search(words) => self.go(&format!("/search?q={}", encode(&words))),
                Outcome::Words { what, words } => self.named(&what, words),
            }
        }
        ask.refresh();
    }

    /// The page's address changes, as by a filter: it is asked for again in its place.
    pub(super) fn query(&mut self, changes: &[(String, String)]) {
        if let Some(entry) = self.trail.iter_mut().rev().find(|entry| entry.page.is_some()) {
            entry.route = router::with_query(&entry.route, changes);
            entry.by_hand = true;
            entry.changed = entry.changed.wrapping_add(1);
        }
        self.pull();
    }

    fn fetch_items(&mut self, url: String) {
        if url.is_empty() {
            return self.page_again();
        }
        let Some(api) = self.api.clone() else { return };
        let Some(entry) = self.trail.iter_mut().rev().find(|entry| entry.page.is_some()) else { return };
        entry.asked.insert(url.clone());
        let (id, epoch) = (entry.id, entry.epoch);
        self.work.start(move || {
            let items = api.fetch(&url).and_then(|json| witty_page::parse_items(&json));
            Done::Paged(Box::new(Arrived::Items { id, epoch, url, result: items.map(Box::new) }))
        });
    }

    /// Asks for a live section again. When it can't be had, what is shown stays until it is next due.
    fn reread(&mut self, url: String) {
        let Some(api) = self.api.clone() else { return };
        let Some(entry) = self.trail.iter().rev().find(|entry| entry.page.is_some()) else { return };
        let (id, epoch) = (entry.id, entry.epoch);
        self.work.start(move || {
            let items = api.fetch(&url).and_then(|json| witty_page::parse_items(&json));
            Done::Paged(Box::new(Arrived::Live { id, epoch, result: items.map(Box::new) }))
        });
    }

    /// Carries out an action of the server's, all of what it says.
    pub(super) fn run(&mut self, mut deed: Deed, ask: &mut Ask) {
        let given = Given::taken(&mut deed.action.params);
        self.run_given(deed, given, ask);
    }

    /// The same, with the password the page's own question took for it.
    fn run_given(&mut self, deed: Deed, given: Option<Given>, ask: &mut Ask) {
        let action = &deed.action;
        // What has to be asked first is asked by the page it is on.
        if !action.reauth.is_empty() || !action.phrase.is_empty() || !action.confirm.is_empty() {
            let on_page = matches!(self.screen, Screen::Page);
            let outcomes = match self.page_mut() {
                Some(page) if on_page => page.ask(deed),
                _ => return self.say("This has to be asked on the page it is on.", true, ask),
            };
            return self.do_page(outcomes, ask);
        }
        match action.kind.as_str() {
            "command" if action.op.starts_with("app.") => {
                let (op, item) = (action.op.clone(), action.item.clone());
                self.own(&op, &item, ask);
            }
            "command" if action.op == CUSTOMISE_OP => _ = self.customise(),
            "command" => {
                let screen = self.top_screen();
                let pending = Pending {
                    op: deed.action.op,
                    item: deed.action.item,
                    section: deed.section,
                    params: deed.action.params,
                    confirm: String::new(),
                    screen,
                    control: deed.control,
                    form: deed.form,
                };
                match given {
                    Some(given) => {
                        let way = Way::of(&pending.op);
                        self.send_given(pending, given, way, sure::BY_PAGE);
                    }
                    None => self.send(pending, false),
                }
            }
            "navigate" if action.present == "layer" => {
                let to = action.to.clone();
                let before = self.trail.last().map(|entry| entry.id);
                self.go(&to);
                if let Some(top) = self.trail.last_mut().filter(|top| Some(top.id) != before) {
                    top.layer = true;
                }
            }
            "play" if Self::streams_play(action) => self.stream_action(&deed.action, ask),
            "copy" => {
                let words = action.params.text("text").to_owned();
                if witty_shell::system::can_copy() {
                    ask.copy(words);
                    self.say("Copied", false, ask);
                } else {
                    // A television has no clipboard: the words are there to be read and written down.
                    self.screen = Screen::Message(words);
                }
            }
            "download" => {
                let (url, name) = (action.url.clone(), action.params.text("filename").to_owned());
                self.keep_file(url, name, ask);
            }
            "upload" => self.send_file(deed, given, ask),
            _ => {
                if let Some(action) = witty_page::action(action, &deed.section) {
                    self.act(action, ask);
                }
            }
        }
    }

    /// Keeps a file of the server's in the person's downloads.
    fn keep_file(&mut self, url: String, name: String, ask: &mut Ask) {
        let Some(api) = self.api.clone() else { return };
        // Only this server's own files, wherever a page says they are.
        if !url.starts_with("/api/") || url.contains("..") {
            return self.say("This can't be downloaded here.", true, ask);
        }
        let Some(folder) = crate::modview::save_folder(self.folder.as_deref()) else {
            return self.say("There is nowhere on this device to keep files.", true, ask);
        };
        self.say("Downloading…", false, ask);
        self.work.start(move || {
            let last = url.split('?').next().and_then(|path| path.rsplit('/').next()).unwrap_or_default();
            let name = if name.trim().is_empty() { last } else { name.trim() };
            // A name is a name, never a way to another folder.
            let name = name.replace(['/', '\\', ':'], "-").trim_start_matches('.').to_owned();
            let name = if name.is_empty() { "download".to_owned() } else { name };
            let kept = api.fetch(&url).and_then(|data| {
                crate::modview::save_file(&folder, &name, &data).map_err(|error| format!("It couldn't be kept: {error}"))
            });
            Done::Paged(Box::new(Arrived::Kept(kept)))
        });
    }

    /// Has a file chosen, sends it, and then runs the command it is for.
    fn send_file(&mut self, deed: Deed, given: Option<Given>, ask: &mut Ask) {
        let Some(api) = self.api.clone() else { return };
        let params = &deed.action.params;
        let accept = params.texts("accept").unwrap_or_else(|| {
            params.text("accept").split(',').map(|each| each.trim().to_owned()).filter(|each| !each.is_empty()).collect()
        });
        let most = params.num("maxMb").filter(|most| *most > 0.0).map(|most| (most * 1024.0 * 1024.0) as u64);
        if !crate::picker::takes(&accept) {
            return self.say("This device can only choose pictures. Do this from a computer.", true, ask);
        }
        let screen = self.top_screen();
        let action = format!("{screen}/{}", params.text("name"));
        let (sender, waker) = (self.work.sender(), self.waker.clone());
        let taken = accept.clone();
        let chosen = move |chosen: Result<Option<Vec<u8>>, String>| {
            // Sending takes as long as the file is big, so it has a thread of its own.
            std::thread::spawn(move || {
                let sent = match chosen {
                    Ok(None) => return,
                    Ok(Some(data)) => api.upload(&action, &taken, data),
                    Err(problem) => Err(problem),
                };
                _ = sender.send(Done::Paged(Box::new(Arrived::Sent(Box::new(deed), given, sent))));
                waker.wake();
            });
        };
        crate::picker::file(&accept, most, Box::new(chosen));
    }

    pub(super) fn paged(&mut self, arrived: Arrived, ask: &mut Ask) {
        match arrived {
            Arrived::Added(came) => self.added(*came, ask),
            Arrived::Covers(came) => self.covers_came(came),
            Arrived::Items { id, epoch, result: Ok(items), .. } => self.items.push((id, epoch, *items)),
            Arrived::Live { id, epoch, result: Ok(items) } => self.items.push((id, epoch, *items)),
            Arrived::Live { result: Err(problem), .. } => log::info!("A live section wasn't had: {problem}"),
            Arrived::Items { id, url, result: Err(problem), .. } => {
                log::warn!("No items at {url}: {problem}");
                if let Some(entry) = self.trail.iter_mut().find(|entry| entry.id == id) {
                    entry.asked.remove(&url);
                }
                self.say("That couldn't be loaded. Try again.", true, ask);
            }
            Arrived::Sections { id, sections, result: Ok(document) } => {
                let entry = self.trail.iter_mut().find(|entry| entry.id == id);
                if let Some(page) = entry.and_then(|entry| entry.page.as_deref_mut()) {
                    page.renew(&document, &sections);
                }
            }
            Arrived::Sections { result: Err(problem), .. } => {
                log::warn!("Sections weren't asked for again: {problem}");
            }
            Arrived::Shown(Ok(())) => self.page_again(),
            Arrived::Shown(Err(problem)) => {
                self.say(problem, true, ask);
                self.page_again();
            }
            Arrived::Sent(mut deed, given, Ok(id)) => {
                let action = &mut deed.action;
                action.kind = "command".into();
                action.params.retain(|name, _| !matches!(name.as_str(), "name" | "accept" | "maxMb"));
                action.params.insert("upload".into(), id.into());
                self.run_given(*deed, given, ask);
            }
            Arrived::Kept(Ok(path)) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.say(format!("{name} is in your downloads"), false, ask);
            }
            Arrived::Views(Ok(views)) => {
                self.paging.views = views;
                self.list_views(ask);
            }
            Arrived::Newer(Ok(status)) => {
                // "Later" puts away the message, not the dot.
                self.paging.waits = status.latest.is_some() && status.withdrawn.is_none();
                let new = status.latest.as_ref().is_some_and(|latest| {
                    status.withdrawn.is_none()
                        && status.phase == UpdatePhase::Idle
                        && self.here.get("app", LATER).and_then(Value::as_str) != Some(latest.version.as_str())
                });
                self.paging.newer = Some(status).filter(|_| new);
            }
            // Nobody asked for this, so it isn't said.
            Arrived::Newer(Err(problem)) => log::info!("Whether there is a newer server wasn't had: {problem}"),
            Arrived::Changed(Ok(words)) => {
                self.say(words, false, ask);
                // Home shows the pinned ones.
                self.changed();
            }
            Arrived::Sent(.., Err(problem))
            | Arrived::Kept(Err(problem))
            | Arrived::Views(Err(problem))
            | Arrived::Changed(Err(problem)) => self.say(problem, true, ask),
        }
        ask.refresh();
    }

    // What a command answers about the page it was run from.

    /// The page values go to, or that is to be renewed: under a layer, the page the layer is over.
    fn under_layer(&mut self) -> Option<&mut Entry> {
        let layer = self.trail.last().is_some_and(|top| top.layer);
        self.trail.iter_mut().rev().skip(usize::from(layer)).find(|entry| entry.page.is_some())
    }

    pub(super) fn set_controls(&mut self, values: &Map<String, Value>) {
        if let Some(page) = self.under_layer().and_then(|entry| entry.page.as_deref_mut()) {
            page.set(values);
        }
    }

    pub(super) fn swap_nodes(&mut self, nodes: Vec<witty_screens::Node>) {
        if let Some(page) = self.page_mut() {
            page.swap(nodes);
        }
    }

    /// Asks again for the page, or only for some of its sections.
    pub(super) fn renew(&mut self, sections: Option<Vec<String>>) {
        // What a layer changed shows on the page under it, too.
        if self.trail.last().is_some_and(|top| top.layer)
            && let Some(under) = self.under_layer()
        {
            under.changed = under.changed.wrapping_add(1);
        }
        let Some(sections) = sections else { return self.page_again() };
        let (Some(api), Some(viewport)) = (self.api.clone(), self.viewport) else { return };
        let Some(top) = self.trail.iter().rev().find(|entry| entry.page.is_some()) else { return };
        let Some(target) = router::resolve(&self.routes, &top.route) else { return };
        let id = top.id;
        let window = Window {
            form: form_for(&viewport),
            size: viewport.size,
            scale: viewport.scale,
            views: !viewport.tv && self.modules.available(),
        };
        self.work.start(move || {
            let result = api.screen(&target, window).and_then(|page| witty_page::parse(&page)).map(Box::new);
            Done::Paged(Box::new(Arrived::Sections { id, sections, result }))
        });
    }

    /// What is wrong, said beside the controls it is about. What the page has no control for is answered.
    pub(super) fn wrong(&mut self, errors: Vec<(String, String)>, ask: &mut Ask) -> Vec<(String, String)> {
        let Some(page) = self.page_mut() else { return errors };
        let (outcomes, rest) = page.errors(&errors);
        self.do_page(outcomes, ask);
        rest
    }

    /// A command that a control or a form sent has been answered.
    pub(super) fn page_answered(&mut self, pending: &Pending, taken: bool) {
        let Some(page) = self.page_mut() else { return };
        if let Some(control) = &pending.control {
            if taken { page.kept(control) } else { page.put_back(control) }
        }
        if let Some(form) = pending.form.as_ref().filter(|_| taken) {
            page.saved(form);
        }
    }

    // Keys, fingers and time.

    /// Typing, sliding and menus on a page. `false` when the event isn't for one.
    pub(super) fn page_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        if self.page().is_none() {
            return false;
        }
        if self.covers_event(event, ask) {
            return true;
        }
        let admin = self.api.as_ref().is_some_and(Api::admin) && !self.shown_only();
        let in_frame = self.in_frame;
        let Some(page) = self.page_mut() else { return false };
        let outcomes = match event {
            Event::Type(field, words) => page.type_into(*field, Some(words)),
            Event::Erase(field) => page.type_into(*field, None),
            Event::SetValue(node, to) => page.set_value(*node, *to),
            // Left and right come here from a slider, or from a finger that swiped along the page.
            Event::Left | Event::Right => {
                let on = *event == Event::Right;
                page.step(on).or_else(|| (!in_frame && page.swiped(on)).then(Vec::new))
            }
            Event::Context(node) => page.context(*node, admin),
            // Nothing under what is open can be used.
            Event::Customise | Event::Remove(_) | Event::PlayPause if page.is_asking() => Some(Vec::new()),
            Event::Key { key: witty_shell::Key::Named(witty_shell::NamedKey::F5), .. } => Some(vec![Outcome::Again]),
            _ => None,
        };
        let Some(outcomes) = outcomes else { return false };
        self.do_page(outcomes, ask);
        true
    }

    /// Whether left and right are the page's own at a node: a slider's.
    pub(super) fn page_keeps(&self, from: NodeId, direction: Direction) -> bool {
        // Past a hero's last button, left and right turn its slides, unless the menu lies that way.
        let menu = self.chrome.as_ref().and_then(|chrome| chrome.edge()) == Some(direction);
        self.covers_keep(from, direction)
            || self.page().is_some_and(|page| {
                page.keeps(from, direction) || !menu && page.hero_edge(from, direction).is_some()
            })
    }

    /// Back closes what is open over the page first.
    pub(super) fn page_back(&mut self, ask: &mut Ask) -> bool {
        if !self.page_asks() {
            return false;
        }
        let outcomes = self.page_mut().map(Page::close).unwrap_or_default();
        self.do_page(outcomes, ask);
        true
    }

    pub(super) fn page_asks(&self) -> bool {
        self.page().is_some_and(Page::is_asking)
    }

    /// A finger pulls the page down past its top: it is asked for again. `true` while it does.
    pub(super) fn page_pulled(&mut self, dx: f32, dy: f32, ask: &mut Ask) -> bool {
        let settings = matches!(&self.screen, Screen::Preferences(view) if view.pulls());
        if !settings && (self.page().is_none() || self.page_asks()) || dy <= 0.0 || dx.abs() > dy {
            return false;
        }
        let now = Instant::now();
        let before = self.paging.pulled.filter(|(_, last)| now - *last < Duration::from_millis(400));
        let far = before.map_or(0.0, |(far, _)| far) + dy;
        self.paging.pulled = Some((far, now));
        // Once is enough for one pull: it is endless after that.
        if far > PULL && far.is_finite() {
            self.paging.pulled = Some((f32::INFINITY, now));
            self.say("Asking for the page again…", false, ask);
            if let Screen::Preferences(view) = &mut self.screen {
                let effect = view.pulled();
                self.effect(effect, ask);
            } else {
                self.page_again();
                self.frame_stale = true;
                self.pull_frame();
            }
        }
        true
    }

    pub(super) fn page_alarm(&self) -> Option<Instant> {
        let again = self.paging.again.filter(|_| matches!(self.screen, Screen::Failed)).map(|(due, _)| due);
        self.page().and_then(Page::alarm).into_iter().chain(again).min()
    }

    /// Asks whether there is a newer server, for an administrator.
    pub(super) fn look_for_newer(&mut self) {
        // What was said of the last server, or the last profile, isn't this one's.
        self.paging.waits = false;
        let Some(api) = self.api.clone().filter(Api::admin) else { return };
        self.work.start(move || Done::Paged(Box::new(Arrived::Newer(api.newer().map(Box::new)))));
    }

    /// Says so on the first page, once for each version.
    fn tell_newer(&mut self, ask: &mut Ask) {
        let ready = self.trail.len() == 1 && self.page().is_some() && !self.page_asks() && self.film.is_none();
        if !ready || self.shown_only() {
            return;
        }
        let Some(status) = self.paging.newer.take() else { return };
        let Some(latest) = &status.latest else { return };
        let mut entries = Vec::new();
        if status.can_apply {
            let mut update = entry("Update now", "app.newer.apply", "");
            update.1.action.confirm =
                format!("Install version {} now? The server starts again, and what plays stops.", latest.version);
            entries.push(update);
        }
        let mut how = entry("How to update", "", "");
        how.1.action = witty_screens::Action { kind: "external".into(), url: status.page.clone(), ..Default::default() };
        if status.page.starts_with("https://") {
            entries.push(how);
        }
        entries.push(entry("Later", "app.newer.later", &latest.version));
        // Where it can't be done from here, the server says why, such as that a container is updated by its owner.
        let why = status.reason.as_deref().filter(|_| !status.can_apply).unwrap_or_default();
        let title = format!("A newer version of the server is ready to install: {}. {why}", latest.version);
        self.open_menu(title.trim().to_owned(), entries, ask);
    }

    /// The window's title bar, or an iPhone's clock and battery, go with the theme.
    fn dress_window(&mut self, ask: &mut Ask) {
        let page = pref::surfaces(&self.page_theme).first().map(|(_, colour)| colour.map(u32::from));
        let Some([r, g, b]) = page else { return };
        let dark = r * 3 + g * 6 + b < 1280;
        if self.paging.dark != Some((dark, [r, g, b])) {
            self.paging.dark = Some((dark, [r, g, b]));
            let part = |token: &str| self.page_theme.colour(token).over(self.page_theme.colour("bg")).parts();
            let [ground, text, line] = ["bg", "fg", "border"].map(|token| witty_scene::Rgba(part(token)));
            ask.dark_window(dark, [ground, text, line]);
        }
    }

    pub(super) fn page_wake(&mut self, ask: &mut Ask) {
        let now = Instant::now();
        self.tell_newer(ask);
        self.dress_window(ask);
        if self.page().and_then(Page::alarm).is_some_and(|due| due <= now) {
            let outcomes = self.page_mut().map(|page| page.wake(now)).unwrap_or_default();
            self.do_page(outcomes, ask);
        }
        match self.screen {
            Screen::Failed => {}
            Screen::Loading => return,
            _ => {
                self.paging.again = None;
                return;
            }
        }
        // A page that couldn't be had is tried again by itself, less and less often.
        match self.paging.again {
            None => self.paging.again = Some((now + TRY_AGAIN, TRY_AGAIN)),
            Some((due, waited)) if due <= now => {
                let wait = (waited * 2).min(TRY_AT_MOST);
                self.paging.again = Some((now + wait, wait));
                if let Some(top) = self.trail.last_mut() {
                    top.changed = top.changed.wrapping_add(1);
                }
                self.pull();
            }
            Some(_) => {}
        }
    }

    /// Lays the theme's finish over a scene.
    pub(super) fn polish(&mut self, scene: &mut Scene, viewport: &Viewport) {
        // A module's world has its own look: nothing of the server's goes on it.
        if matches!(self.screen, Screen::Page) && self.chrome.as_ref().is_some_and(witty_page::Chrome::in_world) {
            return;
        }
        let plain = crate::finish::Plain {
            panels: ["bg2", "bg3"].map(|token| witty_scene::Rgba(self.page_theme.colour(token).parts())),
            button: self.theme.accent,
            high_contrast: viewport.comfort.high_contrast,
            reduce_motion: viewport.comfort.reduce_motion,
            solid: viewport.comfort.reduce_transparency,
        };
        let artwork = &mut self.artwork;
        let ready = |name: &str| {
            artwork.showing(name);
            artwork.pictures.contains(name)
        };
        if let Some((name, picture)) = self.finish.dress(scene, &plain, ready) {
            self.artwork.arrived(name, picture);
        }
        scene.washes = crate::frame::washes();
        self.tag_version(scene);
        self.backdrop(scene, viewport);
    }

    /// The server's version, small and quiet, after the last of a page.
    fn tag_version(&self, scene: &mut Scene) {
        let tag = crate::frame::tag();
        // A guide fills its window: every row is a channel's.
        let guide = self.page().and_then(witty_page::Page::grid).is_some();
        if tag.is_empty() || guide || !matches!(self.screen, Screen::Page) {
            return;
        }
        let Some(page) = scene.scrollers.first_mut().filter(|page| page.axis == witty_scene::Axis::Vertical) else {
            return;
        };
        let (width, end) = (page.viewport.w, page.content);
        page.content += 28.0;
        let style = witty_scene::TextStyle::new(12.0, self.theme.text_secondary).centered();
        let rect = witty_scene::Rect::new(0.0, end + 4.0, width, 18.0);
        scene.push("version", rect, Some(0), witty_scene::Paint::Text { text: tag, style });
    }

    // The page's own menu.

    /// The app's own buttons at the foot of a page.
    pub(super) fn foot_of(document: &Document) -> Vec<(&'static str, &'static str)> {
        let mut foot = Vec::new();
        // A guide keeps the room for channels: these are in its own menu.
        if livetv::is_guide(document) {
            return foot;
        }
        if document.personal.as_ref().is_some_and(|info| info.editable) {
            // A library has it in its title's row, where there is room.
            if !crate::shelves::has_customise(document) {
                foot.push(("Customize", CUSTOMISE));
            }
        }
        if witty_page::framed(document) {
            foot.push(("More", MENU));
        }
        foot
    }

    pub(super) fn open_page_menu(&mut self, ask: &mut Ask) {
        let admin = self.api.as_ref().is_some_and(Api::admin);
        let library = self.library_now();
        let show = self.show_now().filter(|_| admin);
        let expands = self.menu.as_ref().and_then(|menu| menu.shell.as_ref()).is_some_and(menu_expands);
        let pinned = self.prefs.menu_open == Some(true);
        let inside = self.in_settings();
        let Some(page) = self.page_mut() else { return };
        let mut entries = vec![entry("Ask for this page again", "refresh", "")];
        if let Some(grid) = games_grid(&page.document().root) {
            // Kept under the grid's own ID, as a grid's view as a list is.
            entries.push(entry("How games are shown", "app.games", grid));
        }
        if !inside && page.document().personal.as_ref().is_some_and(|info| info.editable) {
            entries.push(entry("Customize this page", CUSTOMISE_OP, ""));
        }
        if expands {
            entries.push(entry(if pinned { "Let the menu close" } else { "Keep the menu open" }, "app.menu.pin", ""));
        }
        let action = witty_screens::Action::navigate("native:arrange-menu");
        entries.push(("Arrange the menu".into(), Deed { action, ..Deed::default() }));
        if let Some(show) = &show {
            entries.push(entry("How episodes are listed", "app.episodes", show));
        }
        if let Some(library) = &library {
            entries.push(entry("My saved views", "app.views", ""));
            entries.push(entry("Save this view", "app.view.save", ""));
            if admin {
                entries.push(entry("Scan this library for new files", "app.scan", library));
                let action = witty_screens::Action::navigate(format!("/manage/library/{library}"));
                entries.push(("Library settings".into(), Deed { action, ..Deed::default() }));
            }
        }
        let outcomes = page.menu("This page".into(), entries);
        self.paging.opener = self.trail.last().map(|top| top.id).zip(self.paging.focused);
        self.do_page(outcomes, ask);
    }

    /// Gives focus back to what opened the page's menu, once it has closed.
    pub(super) fn menu_closed(&mut self, scene: &mut Scene) {
        let here = matches!(self.screen, Screen::Page) && !self.page_asks();
        let top = self.trail.last().map(|top| top.id);
        if here
            && let Some((_, id)) = self.paging.opener.take_if(|(page, _)| Some(*page) == top)
            && scene.node(id).is_some_and(|node| node.focus.is_some())
        {
            scene.claim = scene.claim.or(Some(id));
        }
    }

    fn view(&self, id: &str) -> Option<SavedView> {
        self.paging.views.iter().find(|view| view.id == id).cloned()
    }

    pub(super) fn open_menu(&mut self, title: String, entries: Vec<(String, Deed)>, ask: &mut Ask) {
        let outcomes = self.page_mut().map(|page| page.menu(title, entries)).unwrap_or_default();
        self.do_page(outcomes, ask);
    }

    fn ask_words(&mut self, title: &str, text: String, what: String, ask: &mut Ask) {
        let outcomes = self.page_mut().map(|page| page.ask_words(title, "What to call it", text, what));
        self.do_page(outcomes.unwrap_or_default(), ask);
    }

    /// The places of the catalogue a page or the menu names, that are asked about first or have another name here.
    pub(super) fn page_route(&mut self, to: &str) -> bool {
        if matches!(to, "/sign-out" | "native:signOut") {
            if self.api.is_none() {
                return true;
            }
            let entries = vec![entry("Sign out", "app.signOut", ""), entry("Stay signed in", "app.stay", "")];
            if let Some(page) = self.page_mut() {
                page.menu("Sign out of this device?".into(), entries);
            }
            return true;
        }
        for (own, place) in [("native:reader/", "/read/"), ("native:game/", crate::modview::GAME)] {
            if let Some(item) = to.strip_prefix(own) {
                self.go(&format!("{place}{item}"));
                return true;
            }
        }
        false
    }

    /// One of the app's own things from a menu.
    pub(super) fn own(&mut self, op: &str, item: &str, ask: &mut Ask) {
        match op {
            "app.signOut" => self.ask_to_leave(leaving::Then::Out, ask),
            "app.stay" => {}
            "app.guide" => self.live_guide_own(item, ask),
            "app.menu.pin" => {
                let open = self.prefs.menu_open != Some(true);
                self.keep_prefs(Prefs { menu_open: open.then_some(true), ..self.prefs.clone() }, ask);
                // The frame is laid out again.
                self.frame_new = true;
                ask.announce(if open { "The menu stays open" } else { "The menu closes by itself" });
            }
            "app.newer.later" => self.here.set(self.folder.as_deref(), "app", LATER, item.into()),
            "app.newer.apply" => {
                let Some(api) = self.api.clone() else { return };
                self.work.start(move || {
                    let done = api.update_server().map(|()| "The server is updating".to_owned());
                    Done::Paged(Box::new(Arrived::Changed(done)))
                });
            }
            "app.games" => {
                let entries = GAME_VIEWS.iter().map(|(words, op, _)| entry(words, op, item)).collect();
                self.open_menu("How games are shown".into(), entries, ask);
            }
            op if op.starts_with("app.games.") => {
                let Some((.., view)) = GAME_VIEWS.iter().find(|(_, each, _)| *each == op) else { return };
                let page = self.top_page().map(|page| page.document().page.id.clone());
                if let (Some(api), Some(page)) = (self.api.clone(), page) {
                    let section = item.to_owned();
                    self.work.start(move || Done::Paged(Box::new(Arrived::Shown(api.show_as(&page, &section, view)))));
                }
            }
            "app.episodes" => {
                let entries = vec![
                    entry("Cards, for everyone", "app.episodes.cards", item),
                    entry("A list, for everyone", "app.episodes.list", item),
                    entry("As the server usually does", "app.episodes.usual", item),
                    entry("Every show as cards", "app.episodes.all.cards", ""),
                    entry("Every show as a list", "app.episodes.all.list", ""),
                ];
                self.open_menu("How episodes are listed".into(), entries, ask);
            }
            "app.episodes.all.cards" | "app.episodes.all.list" => {
                let Some(api) = self.api.clone() else { return };
                let layout = if op.ends_with("list") { EpisodeLayout::List } else { EpisodeLayout::Cards };
                self.work.start(move || Done::Paged(Box::new(Arrived::Shown(api.list_all_episodes(layout)))));
            }
            "app.episodes.cards" | "app.episodes.list" | "app.episodes.usual" => {
                let Some(api) = self.api.clone() else { return };
                let (show, layout) = (item.to_owned(), match op {
                    "app.episodes.cards" => Some(EpisodeLayout::Cards),
                    "app.episodes.list" => Some(EpisodeLayout::List),
                    _ => None,
                });
                self.work.start(move || Done::Paged(Box::new(Arrived::Shown(api.list_episodes(&show, layout)))));
            }
            "app.views" => {
                let Some(api) = self.api.clone() else { return };
                self.work.start(move || Done::Paged(Box::new(Arrived::Views(api.saved_views()))));
            }
            "app.view.save" => self.ask_words("Save this view", String::new(), "save".into(), ask),
            "app.view.open" => {
                if let Some(view) = self.view(item) {
                    self.go(&view.link);
                }
            }
            "app.view.change" => {
                let Some(view) = self.view(item) else { return };
                let place = self.paging.views.iter().position(|each| each.id == view.id).unwrap_or(0);
                let pin = if view.pinned { "Take it off Home" } else { "Show it as a row on Home" };
                let mut entries = vec![entry("Rename", "app.view.rename", item), entry(pin, "app.view.pin", item)];
                if self.library_now().is_some() {
                    entries.push(entry("Keep what this page is filtered by now", "app.view.refilter", item));
                }
                entries.push(entry("Show it for part of each year", "app.season", item));
                if place > 0 {
                    entries.push(entry("Move it up", "app.view.up", item));
                }
                if place + 1 < self.paging.views.len() {
                    entries.push(entry("Move it down", "app.view.down", item));
                }
                let mut delete = entry("Delete", "app.view.delete", item);
                delete.1.action.confirm = format!("Delete the view “{}”? This can't be undone.", view.name);
                entries.push(delete);
                self.open_menu(view.name, entries, ask);
            }
            "app.view.rename" => {
                let Some(view) = self.view(item) else { return };
                self.ask_words("Rename this view", view.name, format!("rename/{}", view.id), ask);
            }
            "app.view.pin" | "app.view.up" | "app.view.down" | "app.view.refilter" => {
                let Some(view) = self.view(item) else { return };
                let mut change = SavedViewChange::default();
                let words = match op {
                    "app.view.pin" => {
                        change.pinned = Some(!view.pinned);
                        if view.pinned { "It is no longer on Home" } else { "It is a row on Home" }
                    }
                    "app.view.refilter" => {
                        change.filter = Some(filter_of(&self.query_now()));
                        "The view keeps these filters"
                    }
                    "app.view.up" => {
                        change.position = Some((view.position - 1).max(0));
                        "Moved up"
                    }
                    _ => {
                        change.position = Some(view.position + 1);
                        "Moved down"
                    }
                };
                self.change_view(view.id, change, words);
            }
            "app.view.delete" => {
                let (Some(api), id) = (self.api.clone(), item.to_owned()) else { return };
                self.work.start(move || {
                    let done = api.delete_view(&id).map(|()| "The view is deleted".to_owned());
                    Done::Paged(Box::new(Arrived::Changed(done)))
                });
            }
            other if self.adds(other, item, ask) => {}
            other => log::error!("Nothing does {other}"),
        }
    }

    pub(super) fn change_view(&mut self, id: String, change: SavedViewChange, words: &'static str) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || {
            let done = api.change_view(&id, &change).map(|_| words.to_owned());
            Done::Paged(Box::new(Arrived::Changed(done)))
        });
    }

    fn route_now(&self) -> Option<&str> {
        self.trail.iter().rev().find(|entry| entry.page.is_some()).map(|entry| entry.route.as_str())
    }

    /// What the page on the screen is filtered and sorted by.
    pub(super) fn query_now(&self) -> Vec<(String, String)> {
        self.route_now().and_then(|route| router::resolve(&self.routes, route)).map(|target| target.query).unwrap_or_default()
    }

    /// The library the page on the screen is of.
    fn library_now(&self) -> Option<String> {
        let library = self.route_now()?.strip_prefix("/library/")?.split(['?', '/']).next()?;
        (!library.is_empty()).then(|| library.to_owned())
    }

    /// The show the page is of.
    fn show_now(&self) -> Option<String> {
        // A show has a section of its episodes, whichever way its page was opened.
        fn lists(node: &witty_screens::Node) -> bool {
            node.id == "episodes" || node.children.iter().any(lists)
        }
        let document = self.page()?.document();
        let of = |name: &str| document.page.params.get(name).filter(|id| !id.is_empty()).cloned();
        of("show").or_else(|| of("item").filter(|_| lists(&document.root)))
    }

    fn list_views(&mut self, ask: &mut Ask) {
        let views = &self.paging.views;
        if views.is_empty() {
            return self.say("There are no saved views yet. Filter a library, then save its view.", false, ask);
        }
        let mut entries: Vec<_> = views.iter().map(|view| entry(&view.name, "app.view.open", &view.id)).collect();
        entries
            .extend(views.iter().map(|view| entry(&format!("Change “{}”", view.name), "app.view.change", &view.id)));
        self.open_menu("My saved views".into(), entries, ask);
    }

    /// Words were typed for something of the app's own.
    fn named(&mut self, what: &str, words: String) {
        let name: String = words.chars().take(60).collect();
        if let Some(id) = what.strip_prefix("rename/") {
            let change = SavedViewChange { name: Some(name), ..SavedViewChange::default() };
            return self.change_view(id.to_owned(), change, "Renamed");
        }
        let (Some(api), Some(library_id)) = (self.api.clone(), self.library_now()) else { return };
        let input = SavedViewInput { name, library_id, filter: filter_of(&self.query_now()), pinned: None, season_from: None, season_to: None };
        self.work.start(move || {
            let saved = api.save_view(&input).map(Box::new);
            Done::Paged(Box::new(Arrived::Added(Box::new(adding::Came::Saved(saved)))))
        });
    }
}

/// Whether the menu is one that is narrow until it is reached.
fn menu_expands(shell: &witty_screens::Shell) -> bool {
    matches!(shell.nav.as_str(), "rail" | "railDrawer" | "tvSideMenu")
}

/// The menu as this device keeps it: one that would close is a side menu that doesn't.
pub(super) fn held_open(mut menu: Menu, open: bool) -> Menu {
    if let Some(shell) = menu.shell.as_mut().filter(|shell| open && menu_expands(shell)) {
        shell.size = if shell.open > 0 { shell.open } else { shell.size * 3 };
        (shell.nav, shell.open, shell.overlay) = ("sidebar".into(), 0, false);
    }
    menu
}

/// An entry of a menu that runs a command.
/// The ways a grid of games can be shown: what is said, what the menu does, and what the server keeps.
const GAME_VIEWS: [(&str, &str, &str); 4] = [
    ("Covers", "app.games.covers", "grid"),
    ("Cases", "app.games.cases", "cases"),
    ("Cartridges", "app.games.carts", "carts"),
    ("Shelf", "app.games.shelf", "spines"),
];

/// The first grid of games under this node, however it is shown now.
fn games_grid(node: &witty_screens::Node) -> Option<&str> {
    let style = node.props.get("cardStyle").and_then(serde_json::Value::as_str);
    if node.component == "Grid" && matches!(style, Some("game" | "case" | "cart" | "spine")) {
        return Some(&node.id);
    }
    node.children.iter().find_map(games_grid)
}

pub(super) fn entry(label: &str, op: &str, item: &str) -> (String, Deed) {
    (label.to_owned(), Deed { action: witty_screens::Action::command(op, item), ..Deed::default() })
}
