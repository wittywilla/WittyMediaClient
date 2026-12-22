//! The photo viewer: one picture, drawn by the app, full screen on black.
//!
//! The picture fits the screen; it zooms and pans; Left and Right (keys, a remote's pad, a swipe) go to the photos
//! on either side of it in its library or album, which the server names (`GET /api/v2/items/{id}/neighbours`); the
//! info panel says what the server knows of it; and a slideshow goes on by itself on a due time (nothing runs while
//! it is off). The picture is asked of the server at the size of the screen, and decoded once at that size, as every
//! picture of the app is; zoomed in past what that holds, the next size up is asked for.
//!
//! This holds the state and draws the scene. What it asks of the server, and the keys, are `app/photos.rs`.

use std::time::{Duration, Instant};

use witty_client_api::types::Item;
use witty_scene::{Access, Action, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme};
use witty_shell::Viewport;

/// The most a picture is magnified.
pub const MOST_ZOOM: f32 = 8.0;
/// What one press of zoom does, as a multiple.
pub const ZOOM_STEP: f32 = 1.5;
/// How long a slideshow shows each picture.
pub const SLIDE: Duration = Duration::from_secs(5);
/// How far a key pans a zoomed picture, as a share of the screen.
pub const PAN_STEP: f32 = 0.2;
/// Past this zoom the picture of twice the size is the one drawn.
pub const SHARP_FROM: f32 = 1.5;

pub const BACK: &str = "photo/back";
pub const INFO: &str = "photo/info";
pub const SLIDESHOW: &str = "photo/slideshow";
pub const ZOOM_IN: &str = "photo/zoom-in";
pub const ZOOM_OUT: &str = "photo/zoom-out";
pub const FIT: &str = "photo/fit";
pub const PREVIOUS: &str = "photo/previous";
pub const NEXT: &str = "photo/next";
pub const PICTURE: &str = "photo/picture";

/// Where a photo is looked at from: which photos are its neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Library,
    Album,
}

impl Scope {
    pub fn word(self) -> &'static str {
        match self {
            Self::Library => "library",
            Self::Album => "album",
        }
    }

    pub fn of(word: &str) -> Option<Self> {
        match word {
            "library" => Some(Self::Library),
            "album" => Some(Self::Album),
            _ => None,
        }
    }
}

/// What the server said of a photo and the two beside it.
#[derive(Clone, Debug)]
pub struct Shown {
    pub item: Item,
    pub previous: Option<Item>,
    pub next: Option<Item>,
}

/// Which way a step goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Previous,
    Next,
}

#[derive(Clone, Debug)]
pub struct Photo {
    pub scope: Scope,
    /// The photo being opened or shown.
    pub item: String,
    pub shown: Option<Shown>,
    /// Steps pressed while the photo asked for wasn't there yet: forward, or back when negative.
    queued: i32,
    /// Why it couldn't be had, in words.
    pub problem: Option<String>,
    /// 1 is the picture fitted to the screen.
    pub zoom: f32,
    /// How far the picture's middle is from the screen's, in points.
    pub pan: (f32, f32),
    pub info: bool,
    /// When a slideshow shows the next picture; none when there is no slideshow.
    pub slideshow: Option<Instant>,
}

impl Photo {
    pub fn open(item: &str, scope: Scope) -> Self {
        Self {
            scope,
            item: item.to_owned(),
            shown: None,
            queued: 0,
            problem: None,
            zoom: 1.0,
            pan: (0.0, 0.0),
            info: false,
            slideshow: None,
        }
    }

    /// The server's answer for the photo asked for. Another that was asked for since is not this one's. `true` when
    /// steps pressed in the meantime go on from it: [`Photo::item`] is then the next one to ask for.
    pub fn arrived(&mut self, item: &str, result: Result<Shown, String>, now: Instant) -> bool {
        if item != self.item {
            return false;
        }
        match result {
            Ok(shown) => {
                self.shown = Some(shown);
                self.problem = None;
                if self.slideshow.is_some() {
                    self.slideshow = Some(now + SLIDE);
                }
            }
            Err(words) => {
                self.shown = None;
                self.queued = 0;
                self.problem = Some(words);
                // A slideshow that can't go on stops.
                self.slideshow = None;
            }
        }
        let way = match self.queued.signum() {
            1 => Way::Next,
            -1 => Way::Previous,
            _ => return false,
        };
        self.queued -= self.queued.signum();
        let went = self.step(way);
        if !went {
            self.queued = 0;
        }
        went
    }

    /// Whether the photo asked for hasn't come yet, so what is shown is another.
    fn waiting(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.item.id != self.item)
    }

    /// The neighbour a step goes to, if there is one.
    pub fn neighbour(&self, way: Way) -> Option<&Item> {
        let shown = self.shown.as_ref()?;
        match way {
            Way::Previous => shown.previous.as_ref(),
            Way::Next => shown.next.as_ref(),
        }
    }

    /// Goes to the photo beside this one: it is asked for, and the one on screen stays until it comes. The zoom starts
    /// again. `false` when there is none that way.
    pub fn step(&mut self, way: Way) -> bool {
        // The neighbours of a photo that hasn't come aren't known: the step is taken when it does.
        if self.waiting() {
            self.queued += if way == Way::Next { 1 } else { -1 };
            return true;
        }
        let Some(id) = self.neighbour(way).map(|item| item.id.clone()) else { return false };
        self.item = id;
        self.zoom = 1.0;
        self.pan = (0.0, 0.0);
        true
    }

    /// Zooms by a multiple, about the middle of the screen, and keeps the picture on it.
    pub fn zoom_by(&mut self, factor: f32, size: (f32, f32)) {
        self.zoom = (self.zoom * factor).clamp(1.0, MOST_ZOOM);
        self.pan_by(0.0, 0.0, size);
    }

    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.pan = (0.0, 0.0);
    }

    pub fn zoomed(&self) -> bool {
        self.zoom > 1.0
    }

    /// Moves the picture by points, as far as its edges allow.
    pub fn pan_by(&mut self, dx: f32, dy: f32, size: (f32, f32)) {
        let (reach_x, reach_y) = ((self.zoom - 1.0) * size.0 / 2.0, (self.zoom - 1.0) * size.1 / 2.0);
        self.pan = ((self.pan.0 + dx).clamp(-reach_x, reach_x), (self.pan.1 + dy).clamp(-reach_y, reach_y));
    }

    /// Starts the slideshow, or stops it.
    pub fn toggle_slideshow(&mut self, now: Instant) {
        self.slideshow = if self.slideshow.is_some() { None } else { Some(now + SLIDE) };
    }

    /// The slideshow's turn to show the next picture has come: whether it goes on. At the last one it stops.
    pub fn slide(&mut self, now: Instant) -> bool {
        if self.slideshow.is_none_or(|due| due > now) {
            return false;
        }
        // A slow picture is waited for.
        if self.waiting() {
            self.slideshow = Some(now + SLIDE);
            return false;
        }
        if self.step(Way::Next) {
            return true;
        }
        self.slideshow = None;
        false
    }

    /// The picture's name for the server: how many pixels wide and high to ask for, at the screen's size, or twice it
    /// once zoomed in. The server answers between 16 and 3840.
    pub fn pixels(&self, viewport: &Viewport) -> (i32, i32) {
        let sharp = if self.zoom > SHARP_FROM { 2.0 } else { 1.0 };
        let side = |points: f32| ((points * viewport.scale * sharp).ceil() as i32).clamp(16, 3840);
        (side(viewport.size.0), side(viewport.size.1))
    }

    /// What it says about the photo, line by line, for the info panel.
    pub fn facts(&self) -> Vec<(String, String)> {
        let Some(shown) = &self.shown else { return Vec::new() };
        let item = &shown.item;
        let mut facts = vec![("Name".to_owned(), item.title.clone())];
        if let Some(year) = item.year {
            facts.push(("Year".into(), year.to_string()));
        }
        facts.push(("Added".into(), item.added_at.get(..10).unwrap_or(&item.added_at).to_owned()));
        if let Some(genres) = item.genres.as_ref().filter(|genres| !genres.is_empty()) {
            facts.push(("Tagged".into(), genres.join(", ")));
        }
        if let Some(overview) = item.overview.as_ref().filter(|overview| !overview.is_empty()) {
            facts.push(("About".into(), overview.clone()));
        }
        facts
    }
}

/// How the picture sits on the screen: the box it is drawn whole inside, bigger than the screen when zoomed.
pub fn picture_box(size: (f32, f32), zoom: f32, pan: (f32, f32)) -> Rect {
    let (width, height) = (size.0 * zoom, size.1 * zoom);
    Rect::new((size.0 - width) / 2.0 + pan.0, (size.1 - height) / 2.0 + pan.1, width, height)
}

/// What the scene needs besides the photo.
pub struct Look<'a> {
    pub theme: &'a Theme,
    /// The address of the picture to draw, when the server has told its size.
    pub url: Option<&'a str>,
}

const BLACK: Rgba = Rgba([0, 0, 0, 255]);
const SHADE: Rgba = Rgba([0, 0, 0, 170]);
const WHITE: Rgba = Rgba([255, 255, 255, 255]);

/// One pill of the bar: a button with words.
fn pill(scene: &mut Scene, key: &str, words: &str, rect: Rect, order: u32, action: &'static str, size: f32) {
    let node = scene.push(
        key,
        rect,
        None,
        Paint::Box {
            fill: Fill::Solid(Rgba([255, 255, 255, 40])),
            radius: rect.h / 2.0,
            border: Some((1.0, Rgba([255, 255, 255, 120]))),
        },
    );
    node.focus = Some(Focus { order, group: Some("bar".into()) });
    node.action = Some(Action::App(action));
    node.access = Some(Access::new(Role::Button, words));
    let style = TextStyle::new(size, WHITE).bold().centered();
    let at = Rect::new(rect.x, rect.y + (rect.h - size * 1.3) / 2.0, rect.w, size * 1.3);
    scene.push(&format!("{key}/label"), at, None, Paint::Text { text: words.into(), style });
}

/// The whole screen.
pub fn scene(viewport: &Viewport, text: &mut dyn TextMeasure, photo: &Photo, look: &Look<'_>) -> Scene {
    let (width, height) = viewport.size;
    let theme = look.theme;
    let mut scene = Scene::new("Photo", viewport.size, theme);
    scene.push(
        "photo/ground",
        Rect::new(0.0, 0.0, width, height),
        None,
        Paint::Box { fill: Fill::Solid(BLACK), radius: 0.0, border: None },
    );
    let size = if viewport.tv { 26.0_f32 } else { 18.0 };
    let insets = viewport.insets;

    // The picture, in the screen less what the system covers at its edges when fitted.
    let ground = Rect::new(
        insets.left,
        insets.top,
        (width - insets.left - insets.right).max(1.0),
        (height - insets.top - insets.bottom).max(1.0),
    );
    let at = picture_box((ground.w, ground.h), photo.zoom, photo.pan).translated(ground.x, ground.y);
    let title = photo.shown.as_ref().map_or("", |shown| shown.item.title.as_str());
    let mut order = 0;
    // The bar is first in focus order, and the picture is where focus starts.
    let buttons: Vec<(&str, String, &'static str)> = {
        let mut buttons = vec![("back", "Back".to_owned(), BACK)];
        if photo.shown.is_some() {
            buttons.push(("info", if photo.info { "Hide info" } else { "Info" }.to_owned(), INFO));
            buttons.push((
                "slideshow",
                if photo.slideshow.is_some() { "Stop slideshow" } else { "Slideshow" }.to_owned(),
                SLIDESHOW,
            ));
            buttons.push(("zoom-out", "Zoom out".to_owned(), ZOOM_OUT));
            buttons.push(("zoom-in", "Zoom in".to_owned(), ZOOM_IN));
            if photo.zoomed() {
                buttons.push(("fit", "Fit".to_owned(), FIT));
            }
        }
        buttons
    };
    let picture_order = buttons.len() as u32 + 1;
    let node = scene.push(
        PICTURE,
        at,
        None,
        match look.url {
            Some(url) => Paint::Image { url: url.to_owned(), fill: false, radius: 0.0, placeholder: BLACK },
            None => Paint::None,
        },
    );
    node.focus = Some(Focus { order: picture_order, group: None });
    node.action = Some(Action::App(INFO));
    node.access = Some(Access::new(Role::Image, if title.is_empty() { "Photo" } else { title }));
    scene.default_focus = Some(NodeId::of(PICTURE));

    // The neighbours, as taps for a touch screen. Keys, a remote and a swipe do the same.
    if !viewport.tv {
        let round = size * 3.0;
        for (key, label, has, x) in [
            (PREVIOUS, "Previous photo", photo.neighbour(Way::Previous).is_some(), insets.left + 12.0),
            (NEXT, "Next photo", photo.neighbour(Way::Next).is_some(), width - insets.right - 12.0 - round),
        ] {
            if !has {
                continue;
            }
            let rect = Rect::new(x, (height - round) / 2.0, round, round);
            let node =
                scene.push(key, rect, None, Paint::Box { fill: Fill::Solid(SHADE), radius: round / 2.0, border: None });
            node.action = Some(Action::App(if key == PREVIOUS { PREVIOUS } else { NEXT }));
            node.access = Some(Access::new(Role::Button, label));
            let glyph = if key == PREVIOUS { "‹" } else { "›" };
            let style = TextStyle::new(size * 1.8, WHITE).centered();
            let at = Rect::new(rect.x, rect.y + (rect.h - size * 2.3) / 2.0, rect.w, size * 2.3);
            scene.push(&format!("{key}/glyph"), at, None, Paint::Text { text: glyph.into(), style });
        }
    }

    // The bar over the picture.
    let bar_h = insets.top + size * 3.4;
    scene.push(
        "photo/bar",
        Rect::new(0.0, 0.0, width, bar_h),
        None,
        Paint::Box { fill: Fill::Vertical(SHADE, Rgba([0, 0, 0, 0])), radius: 0.0, border: None },
    );
    let height_of = size * 2.4;
    let mut x = insets.left + 12.0;
    for (key, words, action) in &buttons {
        order += 1;
        let measured = text.measure(words, &TextStyle::new(size, WHITE).bold(), 10_000.0).width;
        let rect = Rect::new(x, insets.top + size * 0.6, measured + size * 2.0, height_of);
        pill(&mut scene, &format!("photo/{key}"), words, rect, order, action, size);
        x += rect.w + size * 0.5;
    }
    if !title.is_empty() {
        let style = TextStyle::new(size, WHITE).bold();
        let left = x + size * 0.5;
        let room = (width - left - insets.right - 12.0).max(1.0);
        let measured = text.measure(title, &style, room).height.max(size * 1.3);
        let at = Rect::new(left, insets.top + size * 0.6 + (height_of - measured) / 2.0, room, measured);
        scene.push("photo/title", at, None, Paint::Text { text: title.into(), style }).access =
            Some(Access::new(Role::Heading, title));
    }

    // A word where the picture isn't there.
    let words = match (&photo.problem, &photo.shown) {
        (Some(problem), _) => Some((problem.as_str(), Role::Alert, Rgba([255, 120, 120, 255]))),
        (None, None) => Some(("Opening…", Role::Status, WHITE)),
        _ => None,
    };
    if let Some((words, role, color)) = words {
        let style = TextStyle::new(size, color).centered().lines(4);
        let room = width.min(size * 40.0);
        let measured = text.measure(words, &style, room).height.max(size * 1.3);
        let at = Rect::new((width - room) / 2.0, (height - measured) / 2.0, room, measured);
        scene.push("photo/words", at, None, Paint::Text { text: words.into(), style }).access =
            Some(Access::new(role, words));
    }

    // What the server says of it.
    if photo.info && photo.shown.is_some() {
        let facts = photo.facts();
        let room = (width - insets.left - insets.right - size * 2.0).min(size * 44.0);
        let style_label = TextStyle::new(size * 0.85, Rgba([255, 255, 255, 170]));
        let style_value = TextStyle::new(size, WHITE).lines(4);
        let mut rows = Vec::new();
        let mut total = size;
        for (label, value) in &facts {
            let value_h = text.measure(value, &style_value, room).height.max(size * 1.3);
            rows.push((label.clone(), value.clone(), value_h));
            total += size * 1.1 + value_h + size * 0.4;
        }
        let top = (height - insets.bottom - total - size).max(bar_h);
        let panel = Rect::new((width - room) / 2.0 - size, top, room + size * 2.0, total + size * 0.5);
        scene.push(
            "photo/info-panel",
            panel,
            None,
            Paint::Box {
                fill: Fill::Solid(Rgba([0, 0, 0, 215])),
                radius: size * 0.8,
                border: Some((1.0, Rgba([255, 255, 255, 60]))),
            },
        );
        let mut y = panel.y + size;
        for (at, (label, value, value_h)) in rows.into_iter().enumerate() {
            let label_at = Rect::new((width - room) / 2.0, y, room, size * 1.1);
            scene.push(
                &format!("photo/info/{at}/label"),
                label_at,
                None,
                Paint::Text { text: label.clone(), style: style_label },
            );
            y += size * 1.1;
            let value_at = Rect::new((width - room) / 2.0, y, room, value_h);
            scene
                .push(
                    &format!("photo/info/{at}/value"),
                    value_at,
                    None,
                    Paint::Text { text: value.clone(), style: style_value },
                )
                .access = Some(Access::new(Role::Text, format!("{label}: {value}")));
            y += value_h + size * 0.4;
        }
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": id, "libraryId": "1", "kind": "photo", "title": format!("Photo {id}"),
            "addedAt": "2026-03-04T10:00:00Z", "pictures": {"poster": format!("pic-{id}")}
        }))
        .unwrap()
    }

    fn shown(id: &str, previous: Option<&str>, next: Option<&str>) -> Shown {
        Shown { item: item(id), previous: previous.map(item), next: next.map(item) }
    }

    fn photo() -> Photo {
        let mut photo = Photo::open("2", Scope::Library);
        photo.arrived("2", Ok(shown("2", Some("1"), Some("3"))), Instant::now());
        photo
    }

    #[test]
    fn stepping_goes_to_the_neighbour_the_server_named_and_stops_at_the_ends() {
        let mut photo = photo();
        assert!(photo.step(Way::Next));
        assert_eq!(photo.item, "3");
        // Until the next comes, the one on screen stays, and its neighbours are still the old ones.
        assert!(photo.shown.is_some());
        photo.arrived("3", Ok(shown("3", Some("2"), None)), Instant::now());
        assert!(!photo.step(Way::Next));
        assert!(photo.step(Way::Previous));
        assert_eq!(photo.item, "2");
    }

    #[test]
    fn an_answer_that_is_late_for_a_photo_already_left_is_ignored() {
        let mut photo = photo();
        photo.step(Way::Next);
        photo.arrived("1", Ok(shown("1", None, Some("2"))), Instant::now());
        assert_eq!(photo.shown.as_ref().unwrap().item.id, "2");
    }

    #[test]
    fn zoom_is_kept_inside_what_there_is_and_the_picture_inside_the_screen() {
        let mut photo = photo();
        let size = (1000.0, 600.0);
        photo.zoom_by(100.0, size);
        assert_eq!(photo.zoom, MOST_ZOOM);
        photo.pan_by(1e6, -1e6, size);
        assert_eq!(photo.pan, (3500.0, -2100.0));
        photo.zoom_by(0.0001, size);
        assert_eq!((photo.zoom, photo.pan), (1.0, (0.0, 0.0)));
        // Fitted, there is nowhere to pan to.
        photo.pan_by(50.0, 50.0, size);
        assert_eq!(photo.pan, (0.0, 0.0));
        let at = picture_box(size, 2.0, (10.0, -4.0));
        assert_eq!((at.x, at.y, at.w, at.h), (-490.0, -304.0, 2000.0, 1200.0));
    }

    #[test]
    fn a_slideshow_goes_on_when_due_and_stops_at_the_last_photo() {
        let mut photo = photo();
        let start = Instant::now();
        photo.toggle_slideshow(start);
        assert!(!photo.slide(start));
        assert!(photo.slide(start + SLIDE));
        assert_eq!(photo.item, "3");
        photo.arrived("3", Ok(shown("3", Some("2"), None)), start + SLIDE);
        assert_eq!(photo.slideshow, Some(start + SLIDE + SLIDE));
        assert!(!photo.slide(start + SLIDE + SLIDE));
        assert!(photo.slideshow.is_none());
    }

    #[test]
    fn the_size_asked_for_is_the_screens_and_twice_it_once_zoomed() {
        let viewport = Viewport {
            size: (800.0, 450.0),
            scale: 2.0,
            insets: witty_scene::Insets::default(),
            tv: false,
            comfort: witty_shell::Comfort::default(),
        };
        let mut photo = photo();
        assert_eq!(photo.pixels(&viewport), (1600, 900));
        photo.zoom = 2.0;
        assert_eq!(photo.pixels(&viewport), (3200, 1800));
        photo.zoom = 8.0;
        let big = Viewport { scale: 4.0, ..viewport };
        assert_eq!(photo.pixels(&big), (3840, 3600));
    }

    #[test]
    fn the_info_says_what_the_server_knows() {
        let facts = photo().facts();
        assert_eq!(facts[0], ("Name".to_owned(), "Photo 2".to_owned()));
        assert!(facts.contains(&("Added".to_owned(), "2026-03-04".to_owned())));
    }
}
