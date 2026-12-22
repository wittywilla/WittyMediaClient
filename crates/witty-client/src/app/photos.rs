//! What the app does for the photo viewer (`crate::photo`): opening a photo from a route, asking the server for it and
//! its neighbours, the keys and swipes, and the slideshow's due time.

use witty_shell::Key;

use super::*;
use crate::photo::{self, Look, Photo, Scope, Shown, Way};

/// A route that opens a photo: `/photo/<item>` or `/photo/<item>?in=album` (in the library when it doesn't say).
pub(super) fn route(to: &str) -> Option<(String, Scope)> {
    let rest = to.strip_prefix("/photo/")?;
    let (item, query) = rest.split_once('?').unwrap_or((rest, ""));
    if item.is_empty() || item.contains('/') {
        return None;
    }
    let scope = query.split('&').find_map(|pair| pair.strip_prefix("in=")).map_or(Some(Scope::Library), Scope::of)?;
    Some((item.to_owned(), scope))
}

impl Client {
    pub(super) fn photo_route(&mut self, to: &str) -> bool {
        let Some((item, scope)) = route(to) else { return false };
        if self.api.is_none() {
            return true;
        }
        self.screen = Screen::Photo(Box::new(Photo::open(&item, scope)));
        self.ask_photo(&item, scope);
        true
    }

    fn ask_photo(&mut self, item: &str, scope: Scope) {
        let Some(api) = self.api.clone() else { return };
        let item = item.to_owned();
        self.work.start(move || Done::Photo(item.clone(), api.photo(&item, scope).map(Box::new)));
    }

    /// The server said what a photo is, and what is beside it.
    pub(super) fn photo_arrived(&mut self, item: &str, result: Result<Box<Shown>, String>) {
        let Screen::Photo(photo) = &mut self.screen else { return };
        if photo.arrived(item, result.map(|shown| *shown), Instant::now()) {
            let (item, scope) = (photo.item.clone(), photo.scope);
            self.ask_photo(&item, scope);
        }
    }

    /// Goes to the photo beside this one.
    fn photo_step(&mut self, way: Way) -> bool {
        let Screen::Photo(photo) = &mut self.screen else { return false };
        let asked = photo.item.clone();
        if !photo.step(way) {
            return false;
        }
        if photo.item != asked {
            let (item, scope) = (photo.item.clone(), photo.scope);
            self.ask_photo(&item, scope);
        }
        true
    }

    /// The keys of the viewer. Left and Right go to the neighbours, or pan when the picture is zoomed in.
    pub(super) fn photo_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        let Screen::Photo(photo) = &mut self.screen else { return false };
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

    /// The buttons of the viewer.
    pub(super) fn photo_act(&mut self, name: &str) -> bool {
        let size = self.viewport.as_ref().map_or((1.0, 1.0), |viewport| viewport.size);
        let now = Instant::now();
        match name {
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
        if !photo.slide(now) {
            return false;
        }
        let (item, scope) = (photo.item.clone(), photo.scope);
        self.ask_photo(&item, scope);
        true
    }

    /// The picture, on black, with its bar.
    pub(super) fn photo_scene(&mut self, viewport: &Viewport, text: &mut dyn witty_scene::TextMeasure) -> Scene {
        let Screen::Photo(photo) = &self.screen else {
            return Scene::new("WittyMediaClient", viewport.size, &self.theme);
        };
        let (width, height) = photo.pixels(viewport);
        let url = photo.shown.as_ref().and_then(|shown| self.api.as_ref()?.photo_url(&shown.item, width, height));
        photo::scene(viewport, text, photo, &Look { theme: &self.theme, url: url.as_deref() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_names_the_photo_and_where_it_is_looked_at_from() {
        assert_eq!(route("/photo/12"), Some(("12".into(), Scope::Library)));
        assert_eq!(route("/photo/12?in=album"), Some(("12".into(), Scope::Album)));
        assert_eq!(route("/photo/12?in=library"), Some(("12".into(), Scope::Library)));
        for bad in ["/photo/", "/photo/1/2", "/photo/1?in=nowhere", "/photos/1", "/library/1"] {
            assert_eq!(route(bad), None, "{bad}");
        }
    }
}
