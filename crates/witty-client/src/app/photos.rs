//! What the app does for the photo viewer (`crate::photo`): opening a photo from a route, asking the server for it and
//! its neighbours, the keys and swipes, and the slideshow's due time.

use witty_shell::Key;

use super::*;
use crate::photo::{self, Look, Order, Photo, Scope, Shown, Way};
use crate::readers::sheet::{self, Line};

/// A route that opens a photo: `/photo/<item>`, with `?in=album:<id>` or `?in=collection:<id>` when it is looked at
/// from one (in the library when it doesn't say).
pub(super) fn route(to: &str) -> Option<(String, Scope)> {
    let rest = to.strip_prefix("/photo/")?;
    let (item, query) = rest.split_once('?').unwrap_or((rest, ""));
    if item.is_empty() || item.contains('/') {
        return None;
    }
    let scope = query.split('&').find_map(|pair| pair.strip_prefix("in=")).map_or(Some(Scope::Library), Scope::of)?;
    Some((crate::modview::decode(item), scope))
}

impl Client {
    pub(super) fn photo_route(&mut self, to: &str) -> bool {
        let Some((item, scope)) = route(to) else { return false };
        if self.api.is_none() {
            return true;
        }
        (self.gallery_under, self.sharing) = (None, None);
        self.screen = Screen::Photo(Box::new(Photo::open(&item, scope)));
        self.ask_photo(&item, scope);
        true
    }

    /// Asks for the photo that is to be shown, when it isn't the one that was, and for a month that a step waits for.
    pub(super) fn photo_tend(&mut self, asked: &str) {
        let Screen::Photo(photo) = &mut self.screen else { return };
        let (item, scope) = (photo.item.clone(), photo.scope);
        let month = photo.wants.take().and_then(|at| {
            let roll = photo.roll.as_mut()?;
            let ym = roll.months.get(at)?.ym;
            roll.asked.insert(at).then(|| (roll.library.clone(), roll.filter.clone(), at, ym))
        });
        if item != asked {
            self.ask_photo(&item, scope);
        }
        if let (Some(api), Some((library, filter, at, ym))) = (self.api.clone(), month) {
            self.work.start(move || {
                let shots = api.photo_month(&library, &filter, ym);
                Done::Gallery(library, Box::new(gallery::Brought::Shots(filter, at, shots)))
            });
        }
    }

    /// Leaving a photo that was opened from the timeline goes back to it, where it was.
    pub(super) fn photo_back(&mut self) -> bool {
        let Screen::Photo(photo) = &mut self.screen else { return false };
        if std::mem::take(&mut photo.options) {
            photo.deleting = false;
            return true;
        }
        let last = photo.item.parse().ok();
        let likes = photo.detail().map(|detail| (photo.item.clone(), detail.favorite));
        let Some(mut under) = self.gallery_under.take() else { return false };
        under.last = last;
        if let (Some(roll), Some((id, on))) = (&mut under.roll, likes) {
            roll.like(&id, on);
        }
        self.screen = Screen::Gallery(under);
        true
    }

    /// The player is about to open: the photo whose clip it plays, if it is one, waits under it.
    pub(super) fn photo_below(&mut self) {
        if matches!(self.screen, Screen::Player) {
            return;
        }
        self.photo_under = None;
        if matches!(self.screen, Screen::Photo(_))
            && let Screen::Photo(mut photo) = std::mem::replace(&mut self.screen, Screen::Player)
        {
            // The slideshow doesn't go on by itself after a clip someone chose to see.
            photo.slideshow = None;
            self.photo_under = Some(photo);
        }
    }

    /// The player was left: back to the photo whose clip it played.
    pub(super) fn photo_again(&mut self) -> bool {
        if !matches!(self.screen, Screen::Player) || self.api.is_none() {
            return false;
        }
        let Some(photo) = self.photo_under.take() else { return false };
        self.screen = Screen::Photo(photo);
        true
    }

    /// The choices of the slideshow.
    pub(super) fn photo_part(&mut self, part: &str) -> bool {
        match part {
            "turn" => return self.photo_turn(),
            "gone" => return self.photo_delete(),
            _ => {}
        }
        let Screen::Photo(photo) = &mut self.screen else { return false };
        match part.split_once('/').unwrap_or((part, "")) {
            ("close", _) => (photo.options, photo.deleting) = (false, false),
            ("delete", _) => photo.deleting = true,
            ("keep", _) => photo.deleting = false,
            ("pace", seconds) => {
                if let Some(seconds) = seconds.parse().ok().filter(|seconds| photo::PACES.contains(seconds)) {
                    photo.pace = Duration::from_secs(seconds);
                    if photo.slideshow.is_some() {
                        photo.slideshow = Some(Instant::now() + photo.pace);
                    }
                }
            }
            ("order", order) => {
                photo.order = match order {
                    "back" => Order::Backward,
                    "shuffle" => Order::Shuffle,
                    _ => Order::Forward,
                };
            }
            ("start", _) => {
                photo.options = false;
                photo.toggle_slideshow(Instant::now());
            }
            _ => return false,
        }
        true
    }

    /// Turns the photo a quarter clockwise. Only an administrator is offered it.
    fn photo_turn(&mut self) -> bool {
        let Some(api) = self.api.clone().filter(Api::admin) else { return true };
        let Screen::Photo(photo) = &mut self.screen else { return false };
        photo.options = false;
        let id = photo.item.clone();
        self.work.start(move || {
            let turned = api.rotate_photo(&id, 90).map(drop);
            Done::PhotoTurned(id, turned)
        });
        true
    }

    /// Deletes the photo's file: only from the question, and only for an administrator.
    fn photo_delete(&mut self) -> bool {
        let Some(api) = self.api.clone().filter(Api::admin) else { return true };
        let Screen::Photo(photo) = &mut self.screen else { return false };
        if !std::mem::take(&mut photo.deleting) {
            return true;
        }
        photo.options = false;
        photo.slideshow = None;
        let id = photo.item.clone();
        self.work.start(move || {
            let gone = api.delete_photo_file(&id);
            Done::PhotoGone(id, gone)
        });
        true
    }

    /// The server turned a photo, or wouldn't. Its pictures are asked for again.
    pub(super) fn photo_turned(&mut self, item: &str, result: Result<(), String>, ask: &mut Ask) {
        if result.is_ok() {
            self.artwork.forget();
            if let Screen::Photo(photo) = &self.screen
                && photo.item == item
            {
                let scope = photo.scope;
                self.ask_photo(item, scope);
            }
        }
        self.photo_said(item, result.map(|()| "Turned.".to_owned()), ask);
    }

    /// The server deleted a photo's file, or wouldn't. A deleted photo is left, and the timeline is read again.
    pub(super) fn photo_gone(&mut self, item: &str, result: Result<(), String>, ask: &mut Ask) {
        if result.is_ok() && matches!(&self.screen, Screen::Photo(photo) if photo.item == item) {
            if let Some(under) = &mut self.gallery_under {
                (under.roll, under.asked) = (None, None);
            }
            drop(self.back());
            self.gallery_tend();
        }
        self.photo_said(item, result.map(|()| "The photo is deleted.".to_owned()), ask);
    }

    /// Something that was asked about a photo went well, or it didn't.
    pub(super) fn photo_said(&mut self, item: &str, result: Result<String, String>, ask: &mut Ask) {
        let bad = result.is_err();
        let words = result.unwrap_or_else(|words| words);
        if let Screen::Photo(photo) = &mut self.screen
            && photo.item == item
        {
            photo.saving = false;
        }
        ask.announce(words.clone());
        self.toast = Some((words, bad, Instant::now() + TOAST));
        ask.refresh();
    }

    fn photo_like(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Screen::Photo(photo) = &mut self.screen else { return };
        let Some(Shown { item, detail: Some(detail), .. }) = &mut photo.shown else { return };
        detail.favorite = !detail.favorite;
        let (id, on) = (item.id.clone(), detail.favorite);
        if let Some(roll) = &mut photo.roll {
            roll.like(&id, on);
        }
        self.work.start(move || {
            let said = if on { "A favorite now." } else { "Not a favorite any more." };
            let result = api.favorite_photo(&id, on).map(|()| said.to_owned());
            Done::PhotoSaid(id, result)
        });
    }

    /// Saves the photo's own file on this device.
    fn photo_save(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let folder = crate::modview::save_folder(self.folder.as_deref());
        let Screen::Photo(photo) = &mut self.screen else { return };
        let Some(Shown { item, detail: Some(detail), .. }) = &photo.shown else { return };
        let (id, name) = (item.id.clone(), detail.file_name.clone());
        if std::mem::replace(&mut photo.saving, true) {
            return;
        }
        self.work.start(move || {
            let saved = folder
                .ok_or_else(|| "There is no folder on this device to save it in.".to_owned())
                .and_then(|folder| api.save_photo(&id, &name, &folder))
                .map(|place| format!("Saved as {}.", place.display()));
            Done::PhotoSaid(id, saved)
        });
    }

    fn ask_photo(&mut self, item: &str, scope: Scope) {
        let Some(api) = self.api.clone() else { return };
        let item = item.to_owned();
        let alone = matches!(&self.screen, Screen::Photo(photo) if photo.roll.is_none());
        self.work.start(move || Done::Photo(item.clone(), api.photo(&item, scope, alone).map(Box::new)));
    }

    /// The server said what a photo is, and what is beside it.
    pub(super) fn photo_arrived(&mut self, item: &str, result: Result<Box<Shown>, String>) {
        let Screen::Photo(photo) = &mut self.screen else { return };
        if photo.arrived(item, result.map(|shown| *shown), Instant::now()) {
            self.photo_tend(item);
        }
    }

    /// Goes to the photo beside this one.
    pub(super) fn photo_step(&mut self, way: Way) -> bool {
        let Screen::Photo(photo) = &mut self.screen else { return false };
        let asked = photo.item.clone();
        if !photo.step(way) {
            return false;
        }
        self.photo_tend(&asked);
        true
    }

    /// The keys of the viewer. Left and Right go to the neighbours, or pan when the picture is zoomed in.
    pub(super) fn photo_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        let shared = self.sharing.is_some();
        let Screen::Photo(photo) = &mut self.screen else { return false };
        // A panel is open: the keys are its own.
        if shared || photo.options {
            return matches!(
                event,
                Event::Left
                    | Event::Right
                    | Event::Up
                    | Event::Down
                    | Event::PlayPause
                    | Event::Key { key: Key::Char(_), .. }
            );
        }
        let step = size.0.min(size.1) * photo::PAN_STEP;
        let now = Instant::now();
        match event {
            Event::Left if photo.zoomed() => photo.pan_by(step, 0.0, size),
            Event::Right if photo.zoomed() => photo.pan_by(-step, 0.0, size),
            Event::Up if photo.zoomed() => photo.pan_by(0.0, step, size),
            Event::Down if photo.zoomed() => photo.pan_by(0.0, -step, size),
            Event::Left => {
                if !self.photo_step(Way::Previous) {
                    ask.announce("This is the first photo.");
                }
            }
            Event::Right => {
                if !self.photo_step(Way::Next) {
                    ask.announce("This is the last photo.");
                }
            }
            Event::PlayPause => photo.toggle_slideshow(now),
            Event::Key { key: Key::Char(c), ctrl: false, .. } => match *c {
                '+' | '=' => photo.zoom_by(photo::ZOOM_STEP, size),
                '-' | '_' => photo.zoom_by(1.0 / photo::ZOOM_STEP, size),
                '0' => photo.fit(),
                'i' => photo.info = !photo.info,
                's' => photo.toggle_slideshow(now),
                'f' => self.photo_like(),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// A finger moved a zoomed picture. `false` when it isn't zoomed, so the drag can be a swipe.
    pub(super) fn photo_drag(&mut self, dx: f32, dy: f32) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        match &mut self.screen {
            Screen::Photo(photo) if photo.zoomed() => {
                photo.pan_by(dx, dy, size);
                true
            }
            _ => false,
        }
    }

    /// Two fingers, or the wheel: the photo grows around them.
    pub(super) fn photo_pinched(&mut self, by: f32, at: (f32, f32)) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        let Screen::Photo(photo) = &mut self.screen else { return false };
        photo.zoom_at(by, at, size);
        true
    }

    /// The wheel makes the photo larger or smaller.
    pub(super) fn photo_wheeled(&mut self, dy: f32) -> bool {
        let middle =
            self.viewport.as_ref().map_or((0.0, 0.0), |viewport| (viewport.size.0 / 2.0, viewport.size.1 / 2.0));
        self.photo_pinched((-dy / 400.0).exp(), middle)
    }

    /// The buttons of the viewer.
    pub(super) fn photo_act(&mut self, name: &str) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        let now = Instant::now();
        match name {
            photo::FAVORITE => self.photo_like(),
            photo::SAVE => self.photo_save(),
            photo::OPTIONS => {
                if let Screen::Photo(photo) = &mut self.screen {
                    photo.options = true;
                }
            }
            photo::PLAY => {
                if let Screen::Photo(photo) = &self.screen {
                    let item = photo.item.clone();
                    self.play(item, false, None);
                }
            }
            photo::BACK => drop(self.back()),
            photo::PREVIOUS => drop(self.photo_step(Way::Previous)),
            photo::NEXT => drop(self.photo_step(Way::Next)),
            photo::INFO | photo::SLIDESHOW | photo::ZOOM_IN | photo::ZOOM_OUT | photo::FIT => {
                let Screen::Photo(photo) = &mut self.screen else { return false };
                match name {
                    photo::INFO => photo.info = !photo.info,
                    photo::SLIDESHOW => photo.toggle_slideshow(now),
                    photo::ZOOM_IN => photo.zoom_by(photo::ZOOM_STEP, size),
                    photo::ZOOM_OUT => photo.zoom_by(1.0 / photo::ZOOM_STEP, size),
                    _ => photo.fit(),
                }
            }
            _ => return false,
        }
        true
    }

    /// When the slideshow shows its next picture.
    pub(super) fn photo_alarm(&self) -> Option<Instant> {
        match &self.screen {
            Screen::Photo(photo) => photo.slideshow,
            _ => None,
        }
    }

    /// The slideshow's time has come, if it has.
    pub(super) fn photo_wake(&mut self, now: Instant) -> bool {
        let Screen::Photo(photo) = &mut self.screen else { return false };
        let asked = photo.item.clone();
        let mut chance = [0; 8];
        if photo.order == Order::Shuffle && getrandom::fill(&mut chance).is_err() {
            photo.order = Order::Forward;
        }
        if !photo.slide(now, u64::from_le_bytes(chance)) {
            return false;
        }
        self.photo_tend(&asked);
        true
    }

    /// The picture, on black, with its bar.
    pub(super) fn photo_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let Screen::Photo(photo) = &self.screen else {
            return Scene::new("WittyMediaClient", viewport.size, &self.theme);
        };
        let (width, height) = photo.pixels(viewport);
        let url = photo.shown.as_ref().and_then(|shown| self.api.as_ref()?.photo_url(&shown.item, width, height));
        let mut scene = photo::scene(viewport, text, photo, &Look { theme: &self.theme, url: url.as_deref() });
        let admin = self.api.as_ref().is_some_and(Api::admin);
        if photo.options {
            for node in &mut scene.nodes {
                node.focus = None;
            }
            scene.id = NodeId::of("Photo/options");
            let order =
                |words: &str, part: &str, order| (words.to_owned(), format!("order/{part}"), photo.order == order);
            let mut lines = vec![
                Line::Chips {
                    label: "Each photo stays".into(),
                    options: photo::PACES
                        .map(|pace| (format!("{pace} s"), format!("pace/{pace}"), photo.pace.as_secs() == pace))
                        .into(),
                },
                Line::Chips {
                    label: "Order".into(),
                    options: vec![
                        order("Forward", "on", Order::Forward),
                        order("Backward", "back", Order::Backward),
                        order("Shuffle", "shuffle", Order::Shuffle),
                    ],
                },
                Line::row(
                    if photo.slideshow.is_some() { "Stop the slideshow" } else { "Start the slideshow" },
                    "start",
                ),
                Line::row("Share a link", "share/photo"),
            ];
            // Changing the file is an administrator's.
            if admin && photo.shown.is_some() {
                if !photo.is_video() {
                    lines.push(Line::row("Turn right", "turn"));
                }
                lines.push(Line::row("Delete photo", "delete"));
            }
            if admin && photo.deleting {
                lines = vec![
                    Line::Words("Delete this photo's file from the server? This can't be undone.".into()),
                    Line::row("Keep it", "keep"),
                    Line::row("Delete it", "gone"),
                ];
            }
            let size = crate::readers::letters(viewport);
            sheet::draw(&mut scene, viewport, before, text, &self.theme, size, "Options", &lines);
        }
        self.share_panel(&mut scene, viewport, before, text);
        if let Some((words, bad, _)) = &self.toast {
            screens::toast(&mut scene, viewport, &self.theme, words, *bad);
        }
        scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_names_the_photo_and_where_it_is_looked_at_from() {
        assert_eq!(route("/photo/12"), Some(("12".into(), Scope::Library)));
        assert_eq!(route("/photo/12?in=album"), Some(("12".into(), Scope::Album(None))));
        assert_eq!(route("/photo/12?in=album:7"), Some(("12".into(), Scope::Album(Some(7)))));
        assert_eq!(route("/photo/12?in=collection:3"), Some(("12".into(), Scope::Collection(3))));
        assert_eq!(route("/photo/12?in=library"), Some(("12".into(), Scope::Library)));
        for bad in ["/photo/", "/photo/1/2", "/photo/1?in=nowhere", "/photos/1", "/library/1"] {
            assert_eq!(route(bad), None, "{bad}");
        }
    }
}
