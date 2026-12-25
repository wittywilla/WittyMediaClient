//! What the app does for a photo library (`crate::gallery`): asking for its months, albums, folders and places, and what
//! its buttons do.

use super::*;
use crate::api::What;
use crate::gallery::{self, Gallery, NAME, Panel, Tab};
use crate::modview::{self, param, route as view_route};
use crate::photo::{Photo, Scope};
use crate::roll::{Album, Filter, Folder, Month, Place, Roll, Shot};

/// What a job for a photo library brought.
pub(super) enum Brought {
    Name(String),
    Months(Filter, Result<Vec<Month>, String>),
    Shots(Filter, usize, Result<Vec<Shot>, String>),
    Albums(Result<Vec<Album>, String>),
    Folders(Result<Vec<Folder>, String>),
    Places(Result<Vec<Place>, String>),
    /// An album was made, changed, filled or deleted: what to say, or what went wrong.
    Changed(Result<String, String>),
}

/// The library a route opens, and an album of it: the module's timeline, wherever a page opens it.
fn route(to: &str) -> Option<(String, Option<i64>)> {
    let want = view_route(to).filter(|want| want.module == "wittyphotos" && want.view == "timeline")?;
    let word =
        |name: &str| want.params.get(name).map(|value| value.as_str().map_or_else(|| value.to_string(), str::to_owned));
    let library = word("library").or_else(|| word("item")).filter(|library| !library.is_empty())?;
    Some((library, word("album").and_then(|album| param(&album).as_i64())))
}

impl Client {
    fn gallery(&mut self) -> Option<&mut Gallery> {
        match &mut self.screen {
            Screen::Gallery(gallery) => Some(gallery),
            _ => None,
        }
    }

    pub(super) fn gallery_route(&mut self, to: &str) -> bool {
        let Some((library, album)) = route(to) else { return false };
        self.gallery_open(&library, album);
        true
    }

    fn gallery_open(&mut self, library: &str, album: Option<i64>) {
        let Some(api) = self.api.clone() else { return };
        self.sharing = None;
        self.screen = Screen::Gallery(Box::new(Gallery::open(library, album)));
        let id = library.to_owned();
        self.work.start(move || Done::Gallery(id.clone(), Box::new(Brought::Name(api.library_name(&id)))));
        self.gallery_tend();
    }

    /// The page of a photo library came: the app's own screen of it takes its place, so Back goes to the page before.
    pub(super) fn gallery_page(&mut self, id: u64, page: &str) -> bool {
        let top = self.trail.last().filter(|top| top.id == id && page == "wittyphotos-library");
        let library = top.and_then(|top| top.route.split('?').next()?.strip_prefix("/library/").map(modview::decode));
        let Some(library) = library.filter(|_| self.trail.len() > 1) else { return false };
        if !matches!(self.screen, Screen::Page | Screen::Loading) {
            return false;
        }
        self.leave_top();
        self.gallery_open(&library, None);
        true
    }

    /// Asks for what the screen needs and hasn't got.
    pub(super) fn gallery_tend(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Some(gallery) = self.gallery().filter(|gallery| gallery.problem.is_none()) else { return };
        let library = gallery.library.clone();
        let mut jobs: Vec<Box<dyn FnOnce() -> Brought + Send>> = Vec::new();
        let mut job = |job: Box<dyn FnOnce(&Api, &str) -> Brought + Send>| {
            let (api, library) = (api.clone(), library.clone());
            jobs.push(Box::new(move || job(&api, &library)));
        };
        if let Some(filter) = gallery.filter() {
            match &mut gallery.roll {
                Some(roll) if roll.filter == filter => {
                    for at in &gallery.near {
                        let Some(month) = roll.months.get(*at).filter(|_| !roll.loaded.contains_key(at)) else {
                            continue;
                        };
                        if roll.asked.insert(*at) {
                            let (filter, at, ym) = (filter.clone(), *at, month.ym);
                            job(Box::new(move |api, library| {
                                let shots = api.photo_month(library, &filter, ym);
                                Brought::Shots(filter, at, shots)
                            }));
                        }
                    }
                }
                _ if gallery.asked.as_ref() != Some(&filter) => {
                    gallery.asked = Some(filter.clone());
                    gallery.roll = None;
                    job(Box::new(move |api, library| {
                        let months = api.photo_months(library, &filter);
                        Brought::Months(filter, months)
                    }));
                }
                _ => {}
            }
        }
        // The albums are wanted with an open one too: they say whose it is.
        let albums = gallery.tab == Tab::Albums || gallery.open.is_some() || gallery.panel == Some(Panel::AddTo);
        if albums && gallery.albums.is_none() && !std::mem::replace(&mut gallery.asked_albums, true) {
            job(Box::new(|api, library| Brought::Albums(api.photo_albums(library))));
        }
        if gallery.tab == Tab::Folders
            && gallery.folders.is_none()
            && !std::mem::replace(&mut gallery.asked_folders, true)
        {
            job(Box::new(|api, library| Brought::Folders(api.photo_folders(library))));
        }
        if gallery.tab == Tab::Places && gallery.places.is_none() && !std::mem::replace(&mut gallery.asked_places, true)
        {
            job(Box::new(|api, library| Brought::Places(api.photo_places(library))));
        }
        for job in jobs {
            let library = library.clone();
            self.work.start(move || Done::Gallery(library, Box::new(job())));
        }
    }

    pub(super) fn gallery_brought(&mut self, library: &str, brought: Brought, ask: &mut Ask) {
        // The viewer goes through the library that is under it, and through one of its own.
        if let Brought::Shots(filter, at, result) = &brought
            && let Screen::Photo(photo) = &mut self.screen
        {
            if let Some(roll) = photo.roll.as_mut().filter(|roll| roll.library == library && roll.filter == *filter) {
                // A month that doesn't come is passed over.
                roll.loaded.insert(*at, result.clone().unwrap_or_default());
                if let Some(way) = photo.after.take() {
                    self.photo_step(way);
                }
            }
            return;
        }
        if let Brought::Changed(result) = &brought {
            let (words, bad) = match result {
                Ok(words) => (words.clone(), false),
                Err(words) => (words.clone(), true),
            };
            ask.announce(words.clone());
            self.toast = Some((words, bad, Instant::now() + TOAST));
        }
        let Some(gallery) = self.gallery().filter(|gallery| gallery.library == library) else { return };
        let mut failed = None;
        match brought {
            Brought::Name(name) => gallery.name = name,
            Brought::Months(filter, Ok(months)) => {
                if gallery.filter().as_ref() == Some(&filter) {
                    gallery.roll = Some(Roll { library: library.to_owned(), filter, months, ..Roll::default() });
                }
            }
            Brought::Shots(filter, at, Ok(shots)) => {
                if let Some(roll) = gallery.roll.as_mut().filter(|roll| roll.filter == filter) {
                    roll.loaded.insert(at, shots);
                }
            }
            Brought::Albums(Ok(albums)) => {
                gallery.albums = Some(albums);
                if let Some(name) = gallery.here().map(|album| album.name.clone()) {
                    gallery.title = name;
                }
            }
            Brought::Folders(Ok(folders)) => gallery.folders = Some(folders),
            Brought::Places(Ok(places)) => gallery.places = Some(places),
            Brought::Changed(_) => {
                (gallery.albums, gallery.asked_albums) = (None, false);
                if matches!(gallery.open, Some(Filter::Album(_))) {
                    (gallery.roll, gallery.asked) = (None, None);
                }
            }
            Brought::Months(_, Err(words)) => failed = Some(words),
            Brought::Shots(_, _, Err(words)) => log::warn!("A month of photos didn't come: {words}"),
            Brought::Albums(Err(words)) => {
                if gallery.tab == Tab::Albums && gallery.open.is_none() {
                    failed = Some(words);
                }
            }
            Brought::Folders(Err(words)) | Brought::Places(Err(words)) => failed = Some(words),
        }
        if failed.is_some() {
            gallery.problem = failed;
        }
        self.gallery_tend();
        ask.refresh();
    }

    pub(super) fn gallery_back(&mut self) -> bool {
        let Some(gallery) = self.gallery() else { return false };
        if gallery.close_one() {
            gallery.asked = gallery.roll.as_ref().map(|roll| roll.filter.clone());
            self.gallery_tend();
            return true;
        }
        self.settle();
        true
    }

    pub(super) fn gallery_scrolled(&mut self, scene: &Scene) -> bool {
        let Some(gallery) = self.gallery() else { return false };
        if let Some(list) = scene.scrollers.first() {
            gallery.offset = list.offset;
        }
        false
    }

    /// What is typed in an album's name.
    pub(super) fn gallery_event(&mut self, event: &Event) -> bool {
        let Some(gallery) = self.gallery() else { return false };
        match event {
            Event::Type(field, words) if *field == NodeId::of(NAME) => gallery.album.name.push_str(words),
            Event::Erase(field) if *field == NodeId::of(NAME) => drop(gallery.album.name.pop()),
            _ => return false,
        }
        true
    }

    /// Changes something of the albums on the server, and says how that went.
    fn gallery_change(&mut self, change: impl FnOnce(&Api) -> Result<String, String> + Send + 'static) {
        let Some(api) = self.api.clone() else { return };
        let Some(library) = self.gallery().map(|gallery| gallery.library.clone()) else { return };
        self.work.start(move || Done::Gallery(library, Box::new(Brought::Changed(change(&api)))));
    }

    pub(super) fn gallery_act(&mut self, part: &str, ask: &mut Ask) -> bool {
        let (name, rest) = part.split_once('/').unwrap_or((part, ""));
        let number: Option<i64> = rest.parse().ok();
        let me = self.api.as_ref().map(|api| (api.account().unwrap_or_default().to_owned(), api.admin()));
        let Some(gallery) = self.gallery() else { return false };
        ask.refresh();
        match name {
            "back" => return self.gallery_back(),
            "close" => gallery.panel = None,
            "tab" => {
                if let Some((tab, ..)) = Tab::ALL.into_iter().find(|(.., part)| *part == rest) {
                    gallery.tab = tab;
                    (gallery.open, gallery.roll, gallery.asked) = (None, None, None);
                    (gallery.offset, gallery.problem, gallery.last) = (0.0, None, None);
                }
            }
            "choose" => gallery.chosen = if gallery.chosen.is_some() { None } else { Some(Default::default()) },
            "photo" => {
                let Some(id) = number else { return true };
                if gallery.chosen.is_some() {
                    gallery.choose(id);
                    return true;
                }
                gallery.last = Some(id);
                let mut photo = Photo::open(&id.to_string(), Scope::Library);
                // A place's photo is gone through with the timeline, which the viewer asks for itself.
                photo.roll = gallery.roll.clone().filter(|roll| roll.shot(&id.to_string()).is_some()).map(Box::new);
                let under = std::mem::replace(&mut self.screen, Screen::Photo(Box::new(photo)));
                if let Screen::Gallery(gallery) = under {
                    self.gallery_under = Some(gallery);
                }
                self.photo_tend("");
                return true;
            }
            "album" => {
                gallery.open = number.map(Filter::Album);
                gallery.title = gallery.here().map(|album| album.name.clone()).unwrap_or_default();
                (gallery.roll, gallery.asked, gallery.offset, gallery.last) = (None, None, 0.0, None);
            }
            "folder" => {
                let folder = number.and_then(|at| gallery.folders.as_ref()?.get(usize::try_from(at).ok()?).cloned());
                if let Some(Folder { folder, .. }) = folder {
                    gallery.title = if folder.is_empty() { "Top folder".into() } else { folder.clone() };
                    gallery.open = Some(Filter::Folder(folder));
                    (gallery.roll, gallery.asked, gallery.offset, gallery.last) = (None, None, 0.0, None);
                }
            }
            "add-to" => {
                if gallery.chosen.as_ref().is_some_and(|chosen| !chosen.is_empty()) {
                    gallery.panel = Some(Panel::AddTo);
                } else {
                    ask.announce("Choose some photos first.");
                    self.toast = Some(("Choose some photos first.".into(), true, Instant::now() + TOAST));
                    return true;
                }
            }
            "add" | "take-out" => {
                let album = if name == "add" { number } else { gallery.here().map(|album| album.id) };
                let photos: Vec<i64> = gallery.chosen.take().unwrap_or_default().into_iter().collect();
                gallery.panel = None;
                let add = name == "add";
                if let Some(album) = album.filter(|_| !photos.is_empty()) {
                    self.gallery_change(move |api| {
                        api.album_photos(album, &photos, add)?;
                        Ok(if add { "Added to the album." } else { "Taken out of the album." }.to_owned())
                    });
                }
            }
            "share-these" => {
                let name = if gallery.title.is_empty() { "Photos".to_owned() } else { gallery.title.clone() };
                let what = match (&gallery.chosen, &gallery.open) {
                    (Some(chosen), _) if chosen.is_empty() => {
                        ask.announce("Choose some photos first.");
                        self.toast = Some(("Choose some photos first.".into(), true, Instant::now() + TOAST));
                        return true;
                    }
                    (Some(chosen), _) => What::Chosen { photos: chosen.iter().copied().collect(), name },
                    (None, Some(Filter::Album(album))) => {
                        What::Album { library: gallery.library.clone(), album: *album, name }
                    }
                    _ => return true,
                };
                self.share_open(what);
                return true;
            }
            "album-new" => {
                gallery.fill = gallery.panel == Some(Panel::AddTo);
                let library_id = gallery.library.parse().unwrap_or_default();
                gallery.album = Album { library_id, ..Album::default() };
                gallery.panel = Some(Panel::Album);
            }
            "album-edit" | "album-delete" => {
                if let Some(album) = gallery.here().cloned() {
                    gallery.album = album;
                    gallery.panel = Some(if name == "album-edit" { Panel::Album } else { Panel::Delete });
                }
            }
            "album-shared" => gallery.album.shared = rest == "on",
            "album-save" => {
                gallery.album.name = gallery.album.name.trim().to_owned();
                if gallery.album.name.is_empty() {
                    ask.announce("Give the album a name.");
                    self.toast = Some(("Give the album a name.".into(), true, Instant::now() + TOAST));
                    return true;
                }
                let album = std::mem::take(&mut gallery.album);
                let photos: Vec<i64> = if std::mem::take(&mut gallery.fill) {
                    gallery.chosen.take().unwrap_or_default().into_iter().collect()
                } else {
                    Vec::new()
                };
                gallery.panel = None;
                self.gallery_change(move |api| {
                    let id = api.keep_album(&album)?;
                    if !photos.is_empty() {
                        api.album_photos(id, &photos, true)?;
                    }
                    Ok("The album is saved.".to_owned())
                });
            }
            "album-deleted" => {
                // Only from the question, and only an album this person may delete.
                let asked = gallery.panel == Some(Panel::Delete);
                let album = std::mem::take(&mut gallery.album);
                gallery.panel = None;
                if !asked || album.id == 0 || !me.is_some_and(|(id, admin)| may(&album, &id, admin)) {
                    return true;
                }
                (gallery.open, gallery.roll, gallery.asked) = (None, None, None);
                gallery.tab = Tab::Albums;
                self.gallery_change(move |api| api.delete_album(album.id).map(|()| "The album is deleted.".to_owned()));
            }
            _ => {}
        }
        self.gallery_tend();
        true
    }

    pub(super) fn gallery_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let theme = self.theme.clone();
        let toast = self.toast.clone();
        let api = self.api.clone();
        let Some(gallery) = self.gallery() else { return Scene::new("Photos", viewport.size, &theme) };
        let me = api.as_ref().map(|api| (api.account().unwrap_or_default().to_owned(), api.admin()));
        let own = |album: &Album| me.as_ref().is_some_and(|(id, admin)| may(album, id, *admin));
        let tile = |id: i64, side: i32| api.as_ref()?.tile_url(id, side);
        let mut scene = gallery::scene(gallery, viewport, before, text, &theme, &own, &tile);
        self.share_panel(&mut scene, viewport, before, text);
        if let Some((words, bad, _)) = &toast {
            screens::toast(&mut scene, viewport, &theme, words, *bad);
        }
        self.gallery_tend();
        scene
    }
}

/// Whether a person may change an album: their own, or any for an administrator. The server checks it again.
fn may(album: &Album, account: &str, admin: bool) -> bool {
    admin || !account.is_empty() && album.owner_id == account
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modules_timeline_is_the_apps_own_screen() {
        assert_eq!(route("/views/wittyphotos/timeline?library=12"), Some(("12".into(), None)));
        assert_eq!(route("/views/wittyphotos/timeline?library=12&album=4"), Some(("12".into(), Some(4))));
        assert_eq!(route("/views/wittyphotos/map?library=12"), None);
        assert_eq!(route("/views/madeup/timeline?library=12"), None);
    }

    #[test]
    fn an_album_is_its_owners_to_change() {
        let album = Album { owner_id: "7".into(), ..Album::default() };
        assert!(may(&album, "7", false) && may(&album, "8", true));
        assert!(!may(&album, "8", false));
        assert!(!may(&Album::default(), "", false), "no one is known: no one may");
    }
}
