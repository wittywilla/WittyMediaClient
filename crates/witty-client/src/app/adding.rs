//! What the app adds to the server's pages and does itself: the rest of a title's page and of Home once it is known, a
//! library's further filters and what manages it, a title's new details, and the page its pictures are chosen on. The
//! pages' own parts are [`crate::titles`], [`crate::shelves`] and [`crate::front`].

use witty_client_api::types::{BrowseFilters, FieldChange, Item, MatchPreview, ModuleAction, SavedView, SavedViewChange};
use witty_page::Deed;
use witty_screens::Action as Asked;

use super::paging::{Arrived, entry};
use super::*;
use crate::{front, shelves, titles};

/// How many titles' further facts are kept, so that a page that is asked for again has them at once.
const KEPT_TITLES: usize = 8;
/// The most of a value that is said in a menu.
const SAID: usize = 60;
/// The pictures the server takes.
const PICTURE_KINDS: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

#[derive(Default)]
pub(super) struct State {
    titles: Vec<(titles::About, titles::More)>,
    home: Option<front::More>,
    /// The pages that wait for the above.
    waiting: Vec<u64>,
    /// The further filters of the library that is open.
    filters: Option<(String, BrowseFilters)>,
    /// New details for a title that are being chosen among.
    details: Option<Details>,
}

/// What a refresh of a title's details would change.
struct Details {
    target: String,
    id: String,
    preview: MatchPreview,
    taken: Vec<String>,
}

/// Something of this came back.
pub(super) enum Came {
    Title(titles::About, Box<titles::More>),
    Home(front::More),
    Pick(Option<(Box<Item>, Option<String>)>),
    Filters(String, Result<BrowseFilters, String>),
    /// How many titles wait for a match, and the modules' own.
    Manage(String, i32, Vec<ModuleAction>),
    Details(String, String, Result<Box<MatchPreview>, String>),
    /// Something of a title was changed: what to say, and what undoes it.
    Changed(Result<(&'static str, String), String>),
    /// A view was saved.
    Saved(Result<Box<SavedView>, String>),
}

fn came(came: Came) -> Done {
    Done::Paged(Box::new(Arrived::Added(Box::new(came))))
}

fn leads(label: &str, to: String) -> (String, Deed) {
    (label.to_owned(), Deed { action: Asked::navigate(to), ..Deed::default() })
}

/// What becomes of one of a title's details, for the menu.
fn said(change: &FieldChange, taken: bool) -> String {
    if !taken {
        return format!("{}: stays as it is", change.label);
    }
    if titles::PICTURES.iter().any(|(kind, _)| *kind == change.field) {
        return format!("{}: a new picture", change.label);
    }
    let value = change.incoming.replace('|', ", ");
    let short: String = value.chars().take(SAID).collect();
    let more = if short.len() < value.len() { "…" } else { "" };
    if value.is_empty() { format!("{}: empty", change.label) } else { format!("{}: {short}{more}", change.label) }
}

/// `item/12/poster/<address>`, as the page of pictures names what it is about, and the rest.
fn picture_of(item: &str) -> Option<(titles::Artwork, &str)> {
    let mut parts = item.splitn(4, '/');
    let (target, id, kind) = (parts.next()?, parts.next()?, parts.next()?);
    let of = titles::artwork(&format!("{}{target}/{id}?tab={kind}", titles::ARTWORK))?;
    Some((of, parts.next().unwrap_or_default()))
}

impl Client {
    /// Asks for the rest of a page that has come, where it is one that has more.
    pub(super) fn ask_more(&mut self, id: u64, document: &Document) {
        let Some(api) = self.api.clone() else { return };
        if let Some(about) = titles::about(document) {
            self.paging.adding.waiting.push(id);
            self.aside(move || {
                let more = api.title_more(&about);
                came(Came::Title(about, Box::new(more)))
            });
        } else if front::is_home(document) {
            self.paging.adding.waiting.push(id);
            let kept = self.paging.adding.home.as_ref().is_some_and(|more| more.pick.is_some());
            let pick = front::has_shuffle(document) && !kept;
            self.aside(move || came(Came::Home(api.home_more(pick))));
        }
    }

    /// Does this on a thread of its own: it asks for one thing after another, and what is pressed meanwhile doesn't wait.
    fn aside(&self, job: impl FnOnce() -> Done + Send + 'static) {
        let (sender, waker) = (self.work.sender(), self.waker.clone());
        std::thread::spawn(move || {
            // The window may be gone by then.
            _ = sender.send(job());
            waker.wake();
        });
    }

    /// Fills in what is known by now on the pages that wait for it.
    pub(super) fn add_more(&mut self) {
        let Some(may) = self.api.as_ref().map(Api::may) else { return };
        let adding = &mut self.paging.adding;
        let mut left = Vec::new();
        for id in std::mem::take(&mut adding.waiting) {
            let Some(entry) = self.trail.iter_mut().find(|entry| entry.id == id) else { continue };
            let Some(page) = entry.page.as_deref_mut() else {
                left.push(id);
                continue;
            };
            let nodes = match titles::about(page.document()) {
                Some(about) => {
                    let known = adding.titles.iter().find(|(each, _)| *each == about);
                    known.map(|(_, more)| titles::with_more(page.document(), may, more))
                }
                None => adding.home.as_ref().map(|more| front::with_more(page.document(), may.manage, more)),
            };
            if let Some(nodes) = nodes.filter(|nodes| !nodes.is_empty()) {
                page.swap(nodes);
            }
        }
        adding.waiting = left;
    }

    /// The pages this is for are to be filled in again.
    fn wait_again(&mut self, is: impl Fn(&Document) -> bool) {
        let open = |entry: &Entry| entry.page.as_deref().is_some_and(|page| is(page.document()));
        let ids: Vec<u64> = self.trail.iter().filter(|entry| open(entry)).map(|entry| entry.id).collect();
        self.paging.adding.waiting.extend(ids);
    }

    pub(super) fn added(&mut self, what: Came, ask: &mut Ask) {
        match what {
            Came::Title(about, more) => {
                let known = &mut self.paging.adding.titles;
                known.retain(|(each, _)| *each != about);
                known.push((about.clone(), *more));
                let extra = known.len().saturating_sub(KEPT_TITLES);
                known.drain(..extra);
                self.wait_again(|document| titles::about(document).as_ref() == Some(&about));
            }
            Came::Home(mut more) => {
                let kept = self.paging.adding.home.take().and_then(|more| more.pick);
                more.pick = more.pick.or(kept);
                self.paging.adding.home = Some(more);
                self.wait_again(front::is_home);
            }
            Came::Pick(None) => self.say("There is nothing to choose from yet.", false, ask),
            Came::Pick(Some(pick)) => {
                ask.announce(pick.0.title.clone());
                self.paging.adding.home.get_or_insert_default().pick = Some(pick);
                self.wait_again(front::is_home);
            }
            Came::Filters(library, Ok(filters)) => {
                let lines = shelves::fields(&self.query_now(), &filters);
                self.paging.adding.filters = Some((library, filters));
                let entries = lines.into_iter().map(|(name, label)| entry(&label, "app.filters.field", name)).collect();
                self.open_menu("More filters".into(), entries, ask);
            }
            Came::Manage(library, waiting, modules) => self.manage_menu(&library, waiting, &modules, ask),
            Came::Details(target, id, Ok(preview)) => {
                let taken = preview.changes.iter().filter(|change| change.apply && !change.locked);
                let taken = taken.map(|change| change.field.clone()).collect();
                self.paging.adding.details = Some(Details { target, id, preview: *preview, taken });
                self.details_menu(ask);
            }
            Came::Changed(Ok((words, batch))) => {
                self.changed();
                let entries = vec![entry("Done", "app.stay", ""), entry("Undo", "app.title.undo", &batch)];
                self.open_menu(words.into(), entries, ask);
            }
            Came::Saved(Ok(view)) => {
                self.changed();
                let title = format!("“{}” is saved. Show it on Home too?", view.name);
                let entries = vec![
                    entry("Not on Home", "app.stay", ""),
                    entry("As a row on Home", "app.view.pin", &view.id),
                    entry("Only for part of each year", "app.season", &view.id),
                ];
                self.paging.views.retain(|each| each.id != view.id);
                self.paging.views.push(*view);
                self.open_menu(title, entries, ask);
            }
            Came::Filters(_, Err(problem))
            | Came::Details(_, _, Err(problem))
            | Came::Changed(Err(problem))
            | Came::Saved(Err(problem)) => self.say(problem, true, ask),
        }
        ask.refresh();
    }

    fn manage_menu(&mut self, library: &str, waiting: i32, modules: &[ModuleAction], ask: &mut Ask) {
        let matches = if waiting > 0 { format!("Fix matches: {waiting} waiting") } else { "Fix matches".to_owned() };
        let mut full = entry("Full rescan", "app.scan.full", library);
        full.1.action.confirm = "Read every file and its details again, changed or not? On a big library this can take a long time. The library stays usable meanwhile.".into();
        let mut entries = vec![
            leads(&matches, format!("/manage/matches?library={library}")),
            entry("Scan for changes", "app.scan", library),
            full,
            leads("Library settings", format!("/manage/library/{library}")),
        ];
        for action in modules {
            let Some(button) = titles::module_button(action, "library", library) else { continue };
            if let Ok(action) = serde_json::from_value(button["action"].clone()) {
                let label = button["label"].as_str().unwrap_or_default().to_owned();
                entries.push((label, Deed { action, ..Deed::default() }));
            }
        }
        self.open_menu("Manage this library".into(), entries, ask);
    }

    /// What new details there are, each to be taken or left.
    fn details_menu(&mut self, ask: &mut Ask) {
        let Some(Details { preview, taken, .. }) = &self.paging.adding.details else { return };
        let mut entries = Vec::new();
        let title = if preview.changes.is_empty() {
            entries.push(entry("Look again anyway", "app.title.apply", ""));
            "Nothing would change: everything already says what this says.".to_owned()
        } else {
            if !taken.is_empty() {
                entries.push(entry("Update it", "app.title.apply", ""));
            }
            for change in preview.changes.iter().filter(|change| !change.locked) {
                entries.push(entry(&said(change, taken.contains(&change.field)), "app.title.take", &change.field));
            }
            let locked = preview.changes.iter().filter(|change| change.locked).map(|change| change.label.as_str());
            let locked = locked.collect::<Vec<_>>().join(", ");
            let locked = if locked.is_empty() { locked } else { format!(" Locked, so they stay: {locked}.") };
            format!("New details for {}, from {}.{locked}", preview.title, preview.source_label)
        };
        entries.push(entry("Close", "app.stay", ""));
        self.open_menu(title, entries, ask);
    }

    /// Changes a title off the screen, and says how it went.
    fn change_title(&mut self, words: &'static str, work: impl FnOnce(&Api) -> Result<String, String> + Send + 'static) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || came(Came::Changed(work(&api).map(|batch| (words, batch)))));
    }

    /// Has a picture chosen for a title, and uses it.
    fn upload_picture(&mut self, of: titles::Artwork, ask: &mut Ask) {
        let Some(api) = self.api.clone() else { return };
        let accept = PICTURE_KINDS.map(str::to_owned);
        if !crate::picker::takes(&accept) {
            return self.say("Pictures can't be chosen on this device. Do this from a phone or a computer.", true, ask);
        }
        let (sender, waker) = (self.work.sender(), self.waker.clone());
        let chosen = move |chosen: Result<Option<Vec<u8>>, String>| {
            // Sending takes a while, so it has a thread of its own.
            std::thread::spawn(move || {
                let sent = match chosen {
                    Ok(None) => return,
                    Ok(Some(data)) => api.send_picture(&of, data),
                    Err(problem) => Err(problem),
                };
                _ = sender.send(came(Came::Changed(sent.map(|batch| ("Artwork changed.", batch)))));
                waker.wake();
            });
        };
        crate::picker::file(&accept, Some(crate::api::PICTURE), Box::new(chosen));
    }

    /// Runs a module's command for a title or a library: `item/12/<command>`. It isn't the page's own, so it is sent as
    /// from the first page, which has every module's.
    fn module_command(&mut self, what: &str) {
        let mut parts = what.splitn(3, '/');
        let (Some(about), Some(id), Some(op)) = (parts.next(), parts.next(), parts.next()) else { return };
        let mut pending = Pending {
            op: op.to_owned(),
            item: String::new(),
            section: String::new(),
            params: serde_json::Map::new(),
            confirm: String::new(),
            screen: "home".into(),
            control: None,
            form: None,
        };
        if about == "library" {
            pending.params.insert("library".into(), id.into());
        } else {
            pending.item = id.to_owned();
        }
        self.send(pending, false);
    }

    /// The part of each year a saved view is on Home for, a menu at a time. `item` is the view and what was chosen.
    fn season(&mut self, op: &str, item: &str, ask: &mut Ask) {
        let months = |op: &str| {
            let month = |(at, (name, _)): (usize, &(&str, u32))| entry(name, op, &format!("{item}/{}", at + 1));
            shelves::MONTHS.iter().enumerate().map(month).collect::<Vec<_>>()
        };
        let days = |op: &str| {
            let month = item.rsplit('/').next().and_then(|month| month.parse::<usize>().ok()).unwrap_or(1);
            let (name, most) = shelves::MONTHS.get(month.wrapping_sub(1)).copied().unwrap_or(("", 0));
            (1..=most).map(|day| entry(&format!("{day} {name}"), op, &format!("{item}-{day}"))).collect::<Vec<_>>()
        };
        match op {
            "app.season" => self.open_menu("From which month?".into(), months("app.season.from"), ask),
            "app.season.from" => self.open_menu("From which day?".into(), days("app.season.first"), ask),
            "app.season.first" => self.open_menu("To which month?".into(), months("app.season.to"), ask),
            "app.season.to" => self.open_menu("To which day?".into(), days("app.season.last"), ask),
            _ => {
                let mut parts = item.split('/');
                let view = parts.next().unwrap_or_default().to_owned();
                let mut day = || parts.next().and_then(shelves::day);
                let (from, to) = (day(), day());
                if from.is_none() || to.is_none() {
                    return self.say("Choose the first and the last day.", true, ask);
                }
                let change =
                    SavedViewChange { pinned: Some(true), season_from: from, season_to: to, ..SavedViewChange::default() };
                self.change_view(view, change, "It is a row on Home for that part of each year");
            }
        }
    }

    /// One of these from a menu or a button. `false`: it is something else's.
    pub(super) fn adds(&mut self, op: &str, item: &str, ask: &mut Ask) -> bool {
        // On a page a television only shows, nothing is changed.
        let changes = op.starts_with("app.title.") || op.starts_with("app.art.") || op.starts_with("app.scan") || matches!(op, "app.module" | "app.episodes.usual");
        if changes && op != "app.art.kind" && self.shown_only() {
            let note = self.tv_note();
            self.say(note, true, ask);
            return true;
        }
        match op {
            "app.shuffle" => {
                if let Some(api) = self.api.clone() {
                    self.work.start(move || came(Came::Pick(api.pick())));
                }
            }
            "app.filters" => {
                let (Some(api), library) = (self.api.clone(), item.to_owned()) else { return true };
                self.work.start(move || {
                    let filters = api.browse_filters(&library);
                    came(Came::Filters(library, filters))
                });
            }
            "app.filters.field" => {
                let Some((_, filters)) = &self.paging.adding.filters else { return true };
                let title = shelves::FIELDS.iter().find(|(name, _)| *name == item).map_or("", |(_, label)| label);
                let line = |(value, label): (String, String)| entry(&label, "app.filters.set", &format!("{item}={value}"));
                let entries = shelves::choices(item, filters).into_iter().map(line).collect();
                self.open_menu(title.to_owned(), entries, ask);
            }
            "app.filters.set" => {
                let Some((name, value)) = item.split_once('=') else { return true };
                self.query(&[(name.to_owned(), value.to_owned()), ("tab".into(), "titles".into())]);
            }
            "app.filters.clear" => {
                let cleared = shelves::cleared(&self.query_now());
                self.query(&cleared);
            }
            "app.library.manage" => {
                let (Some(api), library) = (self.api.clone(), item.to_owned()) else { return true };
                self.work.start(move || {
                    let (waiting, modules) = (api.waiting(&library), api.library_actions(&library));
                    came(Came::Manage(library, waiting, modules))
                });
            }
            "app.scan" | "app.scan.full" => {
                let (Some(api), library, full) = (self.api.clone(), item.to_owned(), op == "app.scan.full") else {
                    return true;
                };
                self.work.start(move || Done::Paged(Box::new(Arrived::Changed(api.scan(&library, full)))));
            }
            "app.module" => self.module_command(item),
            "app.episodes.usual" => {
                let (Some(api), show) = (self.api.clone(), item.to_owned()) else { return true };
                self.work.start(move || {
                    let done = api.usual_layout(&show).map(|()| "The show is listed as the others are".to_owned());
                    Done::Paged(Box::new(Arrived::Changed(done)))
                });
            }
            op if op.starts_with("app.season") => self.season(op, item, ask),
            "app.title.refresh" => {
                let (Some(api), Some((target, id))) = (self.api.clone(), item.split_once('/')) else { return true };
                let (target, id) = (target.to_owned(), id.to_owned());
                self.say("Looking for new details…", false, ask);
                self.work.start(move || {
                    let preview = api.preview_details(&target, &id).map(Box::new);
                    came(Came::Details(target, id, preview))
                });
            }
            "app.title.take" => {
                if let Some(Details { taken, .. }) = &mut self.paging.adding.details {
                    match taken.iter().position(|field| field == item) {
                        Some(at) => _ = taken.remove(at),
                        None => taken.push(item.to_owned()),
                    }
                }
                self.details_menu(ask);
            }
            "app.title.apply" => {
                let Some(Details { target, id, preview, taken }) = self.paging.adding.details.take() else { return true };
                // No fields named means all of them, so with changes to choose among at least one has to be taken.
                if !preview.changes.is_empty() && taken.is_empty() {
                    return true;
                }
                let fields = (!preview.changes.is_empty()).then_some(taken);
                self.change_title("The details are updated.", move |api| api.refresh_details(&target, &id, fields));
            }
            "app.title.undo" => {
                let (Some(api), batch) = (self.api.clone(), item.to_owned()) else { return true };
                self.work.start(move || {
                    let done = api.undo_details(&batch).map(|count| match count {
                        1 => "1 change put back".to_owned(),
                        count => format!("{count} changes put back"),
                    });
                    Done::Paged(Box::new(Arrived::Changed(done)))
                });
            }
            "app.art.kind" => self.query(&[("tab".into(), item.to_owned())]),
            "app.art.use" | "app.art.frame" | "app.art.remove" | "app.art.revert" | "app.art.upload" => {
                let Some((of, url)) = picture_of(item) else { return true };
                let url = url.to_owned();
                match op {
                    "app.art.use" => self.change_title("Artwork changed.", move |api| api.use_picture(&of, &url)),
                    "app.art.frame" => self.change_title("Artwork changed.", move |api| api.use_frame(&of)),
                    "app.art.remove" => self.change_title("Picture taken away.", move |api| api.use_picture(&of, "")),
                    "app.art.revert" => {
                        self.change_title("The source’s picture is back.", move |api| api.revert_picture(&of));
                    }
                    _ => self.upload_picture(of, ask),
                }
            }
            _ => return false,
        }
        true
    }

    /// Makes the page a title's pictures are chosen on, when that is the page on top. `true` when it is.
    pub(super) fn pull_artwork(&mut self) -> bool {
        let Some(api) = self.api.clone() else { return false };
        let like = self.top_page().map(|page| page.document().clone()).unwrap_or_default();
        let Some(top) = self.trail.last_mut() else { return false };
        let Some(of) = titles::artwork(&top.route) else { return false };
        if top.changed == top.fresh {
            return true;
        }
        let (id, started) = (top.id, top.changed);
        (top.flying, top.problem) = (true, None);
        self.work.start(move || {
            let result = api.title_pictures(&of).map(|pictures| {
                let mut page = titles::artwork_page(&of, &pictures, &like);
                if !crate::picker::takes(&PICTURE_KINDS.map(str::to_owned)) {
                    // A television has no files to choose from.
                    for row in &mut page.root.children {
                        row.children.retain(|node| node.id != "app-art-upload");
                    }
                }
                Box::new(page)
            });
            Done::Page { id, started, result, kept: false }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_named_with_its_whole_address() {
        let (of, url) = picture_of("item/12/logo/https://a.test/b?c=d/e").unwrap();
        assert_eq!((of.id.as_str(), of.kind, url), ("12", "logo", "https://a.test/b?c=d/e"));
        assert!(picture_of("item/x/logo").is_none());
    }

    #[test]
    fn a_change_says_what_it_would_be() {
        let change = |field: &str, incoming: &str| FieldChange {
            field: field.into(),
            label: "Made up".into(),
            current: String::new(),
            incoming: incoming.into(),
            source: None,
            locked: false,
            change: true,
            apply: true,
            note: String::new(),
        };
        assert_eq!(said(&change("genres", "One|Two"), true), "Made up: One, Two");
        assert_eq!(said(&change("poster", "https://a.test/b"), true), "Made up: a new picture");
        assert_eq!(said(&change("title", "x"), false), "Made up: stays as it is");
        assert!(said(&change("overview", &"é".repeat(200)), true).ends_with('…'));
    }
}
