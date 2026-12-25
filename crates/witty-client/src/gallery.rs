//! A photo library: its timeline by month, the person's favourites, albums, folders and places, on every device. A
//! module's own page of the same needs a web view, which a television hasn't got; this one looks the same everywhere.
//!
//! This holds the state and draws it. What is asked of the server is `app/gallery.rs`.

use std::collections::BTreeSet;

use witty_scene::{Access, Axis, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextStyle, Theme};
use witty_shell::Viewport;

use crate::readers::{does, sheet};
use crate::roll::{Album, Filter, Folder, Place, Roll, month_name};

/// The field an album's name is typed in.
pub const NAME: &str = "gallery/name";
const LIST: &str = "gallery/list";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Timeline,
    Favorites,
    Albums,
    Folders,
    Places,
}

impl Tab {
    pub const ALL: [(Self, &'static str, &'static str); 5] = [
        (Self::Timeline, "Timeline", "timeline"),
        (Self::Favorites, "Favorites", "favorites"),
        (Self::Albums, "Albums", "albums"),
        (Self::Folders, "Folders", "folders"),
        (Self::Places, "Places", "places"),
    ];
}

/// What is open at the side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// Which album the chosen photos go in.
    AddTo,
    /// An album's name, and who sees it.
    Album,
    /// Asks before an album is deleted.
    Delete,
}

#[derive(Clone, Debug, Default)]
pub struct Gallery {
    pub library: String,
    pub name: String,
    pub tab: Tab,
    /// The album or folder that is open.
    pub open: Option<Filter>,
    pub title: String,
    pub roll: Option<Roll>,
    /// The photos that were asked for, whose months are on their way or here.
    pub asked: Option<Filter>,
    pub asked_albums: bool,
    pub asked_folders: bool,
    pub asked_places: bool,
    pub albums: Option<Vec<Album>>,
    pub folders: Option<Vec<Folder>>,
    pub places: Option<Vec<Place>>,
    pub problem: Option<String>,
    /// The photos that are chosen, while some are being chosen.
    pub chosen: Option<BTreeSet<i64>>,
    pub panel: Option<Panel>,
    /// The album that is being made or changed.
    pub album: Album,
    /// The chosen photos go in the album once it is made.
    pub fill: bool,
    pub offset: f32,
    /// The months that are on the screen or near it.
    pub near: Vec<usize>,
    /// The photo that was opened last, which has focus when it is left.
    pub last: Option<i64>,
}

impl Gallery {
    pub fn open(library: &str, album: Option<i64>) -> Self {
        Self { library: library.to_owned(), open: album.map(Filter::Album), tab: Tab::Timeline, ..Self::default() }
    }

    /// Which photos the grid shows, when it shows photos and not albums or folders.
    pub fn filter(&self) -> Option<Filter> {
        match (&self.open, self.tab) {
            (Some(open), _) => Some(open.clone()),
            (None, Tab::Timeline) => Some(Filter::All),
            (None, Tab::Favorites) => Some(Filter::Favorites),
            _ => None,
        }
    }

    /// The album that is open, once the albums are here.
    pub fn here(&self) -> Option<&Album> {
        let Some(Filter::Album(id)) = self.open else { return None };
        self.albums.as_ref()?.iter().find(|album| album.id == id)
    }

    /// Closes what is open, the last opened first. `false` when nothing is.
    pub fn close_one(&mut self) -> bool {
        if self.panel.take().is_some() || self.chosen.take().is_some() {
            return true;
        }
        if self.open.take().is_some() {
            (self.roll, self.asked, self.offset) = (None, None, 0.0);
            return true;
        }
        false
    }

    pub fn choose(&mut self, id: i64) {
        if let Some(chosen) = &mut self.chosen
            && !chosen.remove(&id)
        {
            chosen.insert(id);
        }
    }
}

struct Grid {
    left: f32,
    across: usize,
    side: f32,
    gap: f32,
}

impl Grid {
    fn at(&self, number: usize) -> (f32, f32) {
        let (row, column) = (number / self.across, number % self.across);
        (self.left + column as f32 * (self.side + self.gap), row as f32 * (self.side + self.gap))
    }

    fn high(&self, count: usize) -> f32 {
        count.div_ceil(self.across) as f32 * (self.side + self.gap)
    }
}

/// Draws the library. `tile` gives the address of a photo's small picture at a width in pixels.
pub fn scene(
    gallery: &mut Gallery,
    viewport: &Viewport,
    before: Option<&Scene>,
    text: &mut witty_paint::Text,
    theme: &Theme,
    may: &dyn Fn(&Album) -> bool,
    tile: &dyn Fn(i64, i32) -> Option<String>,
) -> Scene {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let size = crate::readers::letters(viewport);
    let mut scene = Scene::new("Photos", viewport.size, theme);
    scene.id = NodeId::of(&format!("Photos/{:?}/{:?}", gallery.tab, gallery.open));
    let left = insets.left + size;
    let room = width - insets.left - insets.right - size * 2.0;

    // The buttons at the top.
    let mut buttons: Vec<(String, String, bool)> = vec![("Back".into(), "back".into(), false)];
    if let Some(chosen) = &gallery.chosen {
        buttons.push((format!("Add {} to an album", chosen.len()), "add-to".into(), false));
        buttons.push(("Share a link".into(), "share-these".into(), false));
        if gallery.here().is_some_and(may) {
            buttons.push(("Take out of this album".into(), "take-out".into(), false));
        }
        buttons.push(("Done".into(), "choose".into(), false));
    } else {
        if gallery.open.is_none() {
            for (tab, words, part) in Tab::ALL {
                buttons.push((words.into(), format!("tab/{part}"), gallery.tab == tab));
            }
        }
        if gallery.filter().is_some() {
            buttons.push(("Choose".into(), "choose".into(), false));
        }
        if gallery.tab == Tab::Albums && gallery.open.is_none() {
            buttons.push(("New album".into(), "album-new".into(), false));
        }
        if gallery.here().is_some() {
            buttons.push(("Share a link".into(), "share-these".into(), false));
        }
        if gallery.here().is_some_and(may) {
            buttons.push(("Edit album".into(), "album-edit".into(), false));
            buttons.push(("Delete album".into(), "album-delete".into(), false));
        }
    }
    let mut y = insets.top + size * 0.8;
    let title = match (&gallery.open, gallery.name.is_empty()) {
        (Some(_), _) if !gallery.title.is_empty() => gallery.title.clone(),
        (_, true) => "Photos".to_owned(),
        _ => gallery.name.clone(),
    };
    let style = TextStyle::new(size * 1.5, theme.text).bold();
    scene
        .push("gallery/title", Rect::new(left, y, room, size * 2.1), None, Paint::Text { text: title, style })
        .access = Some(Access::new(Role::Heading, title.clone()));
    y += size * 2.4;
    let mut x = left;
    for (order, (words, part, on)) in buttons.iter().enumerate() {
        let wide = words.chars().count() as f32 * size * 0.56 + size * 1.6;
        if x + wide > left + room && x > left {
            (x, y) = (left, y + size * 2.9);
        }
        let rect = Rect::new(x, y, wide, size * 2.5);
        let key = format!("gallery/{part}");
        sheet::button(&mut scene, theme, size, &key, words, rect, part, *on, (order as u32 + 1, "gallery-bar"));
        x += wide + size * 0.4;
    }
    scene.default_focus = Some(NodeId::of("gallery/back"));
    let top = y + size * 3.1;

    let view = Rect::new(0.0, top, width, (height - top).max(1.0));
    let least = if viewport.tv { size * 8.0 } else { size * 6.2 };
    let photos = gallery.filter().is_some();
    let least = if photos { least } else { least * 1.6 };
    let across = ((room / least) as usize).max(2);
    let gap = size * 0.3;
    let side = (room - gap * (across - 1) as f32) / across as f32;
    let grid = Grid { left, across, side, gap: if photos { gap } else { size * 0.8 } };
    let grid = Grid { side: (room - grid.gap * (across - 1) as f32) / across as f32, ..grid };
    let pixels = (grid.side * viewport.scale).ceil() as i32;

    scene.scrollers.push(Scroller {
        id: NodeId::of(LIST),
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: size * 2.0,
        reversed: false,
        covers: (0.0, 0.0),
    });
    let list = Some(0);
    let mut words = gallery.problem.clone();
    let content;
    if photos {
        let head = size * 2.6;
        let months = gallery.roll.as_ref().map(|roll| roll.months.clone()).unwrap_or_default();
        content = months.iter().map(|month| head + grid.high(month.count)).sum::<f32>() + size + insets.bottom;
        gallery.offset = gallery.offset.clamp(0.0, (content - view.h).max(0.0));
        let (from, to) = (gallery.offset - view.h, gallery.offset + view.h * 2.0);
        gallery.near.clear();
        if words.is_none() && gallery.roll.is_none() {
            words = Some("Loading…".into());
        } else if words.is_none() && months.is_empty() {
            words = Some("There are no photos here.".into());
        }
        let mut top = 0.0;
        let mut order = 100;
        for (at, month) in months.iter().enumerate() {
            let high = head + grid.high(month.count);
            if top + high >= from && top <= to {
                gallery.near.push(at);
                let name = month_name(month.ym);
                let style = TextStyle::new(size * 1.1, theme.text).bold();
                let rect = Rect::new(left, top + size * 0.7, room, size * 1.5);
                scene.push(&format!("gallery/month/{at}"), rect, list, Paint::Text { text: name, style }).access =
                    Some(Access::new(Role::Heading, name.clone()));
                let shots = gallery.roll.as_ref().and_then(|roll| roll.loaded.get(&at));
                for number in 0..shots.map_or(month.count, Vec::len) {
                    let (x, down) = grid.at(number);
                    let rect = Rect::new(x, top + head + down, grid.side, grid.side);
                    if rect.bottom() < from || rect.y > to {
                        continue;
                    }
                    let Some(shot) = shots.and_then(|shots| shots.get(number)) else {
                        let fill = Fill::Solid(theme.card);
                        let paint = Paint::Box { fill, radius: size * 0.3, border: None };
                        scene.push(&format!("gallery/room/{at}/{number}"), rect, list, paint);
                        continue;
                    };
                    let on = gallery.chosen.as_ref().map(|chosen| chosen.contains(&shot.id));
                    let clip = shot.kind == "video";
                    let mut said = format!("{} {}", if clip { "Video" } else { "Photo" }, shot.title);
                    if shot.favorite {
                        said.push_str(", favorite");
                    }
                    let url = tile(shot.id, pixels);
                    let key = format!("gallery/photo/{}", shot.id);
                    let place = (order + number as u32, "gallery-photos");
                    let part = format!("photo/{}", shot.id);
                    picture(&mut scene, theme, &key, rect, size * 0.3, url, &said, part, on, place, list);
                    if gallery.last == Some(shot.id) {
                        scene.default_focus = Some(NodeId::of(&key));
                    }
                    let mark = |scene: &mut Scene, glyph: &str, name: &str, x: f32, y: f32, back: Rgba| {
                        let high = size * 1.5;
                        let at = Rect::new(x, y, high, high);
                        let fill = Fill::Solid(back);
                        let key = format!("{key}/{name}");
                        scene.push(&key, at, list, Paint::Box { fill, radius: high / 2.0, border: None });
                        let style = TextStyle::new(size * 0.9, Rgba([255, 255, 255, 255])).centered();
                        let at = Rect::new(x, y + size * 0.15, high, size * 1.2);
                        scene.push(&format!("{key}/glyph"), at, list, Paint::Text { text: glyph.into(), style });
                    };
                    let shade = Rgba([0, 0, 0, 150]);
                    if clip {
                        mark(&mut scene, "▶", "clip", rect.x + size * 0.3, rect.bottom() - size * 1.8, shade);
                    }
                    if shot.favorite {
                        mark(&mut scene, "♥", "liked", rect.right() - size * 1.8, rect.bottom() - size * 1.8, shade);
                    }
                    if on == Some(true) {
                        mark(&mut scene, "✓", "on", rect.right() - size * 1.8, rect.y + size * 0.3, theme.accent);
                    }
                }
            }
            top += high;
            order += month.count as u32;
        }
    } else {
        // Albums, folders and places: a picture of each, with its name.
        let cards: Option<Vec<(String, String, String, i64)>> = match gallery.tab {
            Tab::Albums => gallery.albums.as_ref().map(|albums| {
                let note = |album: &Album| match album.shared {
                    true if !album.owner.is_empty() => format!("{} · shared by {}", many(album.count), album.owner),
                    _ => many(album.count),
                };
                let card =
                    |album: &Album| (format!("album/{}", album.id), album.name.clone(), note(album), album.cover_id);
                albums.iter().map(card).collect()
            }),
            Tab::Folders => gallery.folders.as_ref().map(|folders| {
                let name = |folder: &Folder| {
                    if folder.folder.is_empty() { "Top folder".into() } else { folder.folder.clone() }
                };
                let card = |(at, folder): (usize, &Folder)| {
                    (format!("folder/{at}"), name(folder), many(folder.count), folder.cover_id)
                };
                folders.iter().enumerate().map(card).collect()
            }),
            _ => gallery.places.as_ref().map(|places| {
                let card = |place: &Place| {
                    let degrees = |angle: f64, more: char, less: char| {
                        format!("{:.2}° {}", angle.abs(), if angle < 0.0 { less } else { more })
                    };
                    let name = format!("{}, {}", degrees(place.lat, 'N', 'S'), degrees(place.lon, 'E', 'W'));
                    (format!("photo/{}", place.cover_id), name, many(place.count), place.cover_id)
                };
                places.iter().map(card).collect()
            }),
        };
        if words.is_none() {
            words = match (&cards, gallery.tab) {
                (None, _) => Some("Loading…".into()),
                (Some(cards), Tab::Albums) if cards.is_empty() => Some("There are no albums yet.".into()),
                (Some(cards), Tab::Places) if cards.is_empty() => Some("No photo here says where it was taken.".into()),
                (Some(cards), _) if cards.is_empty() => Some("There are no folders here.".into()),
                _ => None,
            };
        }
        let cards = cards.unwrap_or_default();
        let each = grid.side * 0.75 + size * 3.6;
        content = cards.len().div_ceil(across) as f32 * each + size + insets.bottom;
        gallery.offset = gallery.offset.clamp(0.0, (content - view.h).max(0.0));
        let (from, to) = (gallery.offset - view.h, gallery.offset + view.h * 2.0);
        for (number, (part, name, note, cover)) in cards.into_iter().enumerate() {
            let x = grid.at(number).0;
            let y = (number / across) as f32 * each;
            if y + each < from || y > to {
                continue;
            }
            let rect = Rect::new(x, y, grid.side, grid.side * 0.75);
            let key = format!("gallery/{part}");
            let place = (number as u32 + 100, "gallery-cards");
            let url = (cover != 0).then(|| tile(cover, pixels)).flatten();
            let said = format!("{name}, {note}");
            picture(&mut scene, theme, &key, rect, size * 0.5, url, &said, part, None, place, list);
            let at = Rect::new(x, rect.bottom() + size * 0.3, grid.side, size * 1.35);
            let style = TextStyle::new(size, theme.text).bold();
            scene.push(&format!("{key}/name"), at, list, Paint::Text { text: name, style });
            let at = Rect::new(x, at.bottom(), grid.side, size * 1.2);
            let style = TextStyle::new(size * 0.85, theme.text_secondary);
            scene.push(&format!("{key}/count"), at, list, Paint::Text { text: note, style });
        }
    }
    if let Some(list) = scene.scrollers.first_mut() {
        list.content = content;
        list.offset = gallery.offset;
        list.covers = ((gallery.offset - view.h * 0.7).max(0.0), gallery.offset + view.h * 0.7);
    }
    if let Some(words) = words {
        let role = if gallery.problem.is_some() { Role::Alert } else { Role::Status };
        let style = TextStyle::new(size, theme.text_secondary).centered().lines(4);
        let at = Rect::new(left, top + size * 3.0, room, size * 6.0);
        scene.push("gallery/words", at, None, Paint::Text { text: words, style }).access =
            Some(Access::new(role, words.clone()));
    }

    if let Some(panel) = gallery.panel {
        // The panel takes the arrows: what is under it can be pressed away, and not reached.
        for node in &mut scene.nodes {
            node.focus = None;
        }
        scene.id = NodeId::of(&format!("Photos/{panel:?}"));
        let (title, lines) = panel_lines(gallery, panel, may);
        sheet::draw(&mut scene, viewport, before, text, theme, size, title, &lines);
    }
    scene
}

fn many(count: usize) -> String {
    if count == 1 { "1 item".into() } else { format!("{count} items") }
}

#[expect(clippy::too_many_arguments, reason = "what a tile is")]
fn picture(
    scene: &mut Scene,
    theme: &Theme,
    key: &str,
    rect: Rect,
    radius: f32,
    url: Option<String>,
    said: &str,
    part: String,
    on: Option<bool>,
    (order, group): (u32, &str),
    list: Option<usize>,
) {
    let paint = match url {
        Some(url) => Paint::Image { url, fill: true, radius, placeholder: theme.card },
        None => Paint::Box { fill: Fill::Solid(theme.card), radius, border: None },
    };
    let node = scene.push(key, rect, list, paint);
    node.focus = Some(Focus { order, group: Some(group.into()) });
    node.action = Some(does(part));
    node.access = Some(match on {
        Some(on) => Access::new(Role::Checkbox, said).checked(on),
        None => Access::new(Role::Button, said),
    });
}

fn panel_lines(gallery: &Gallery, panel: Panel, may: &dyn Fn(&Album) -> bool) -> (&'static str, Vec<sheet::Line>) {
    use sheet::Line;
    match panel {
        Panel::AddTo => {
            let mut lines = vec![Line::row("New album", "album-new")];
            let own = gallery.albums.iter().flatten().filter(|album| may(album));
            lines.extend(own.map(|album| Line::row(album.name.clone(), format!("add/{}", album.id))));
            ("Add to an album", lines)
        }
        Panel::Album => {
            let who = |words: &str, part: &str, on| (words.to_owned(), part.to_owned(), on);
            let lines = vec![
                Line::Field { id: NAME, label: "Name", value: gallery.album.name.clone(), part: "album-save" },
                Line::Chips {
                    label: "Who sees it".into(),
                    options: vec![
                        who("Only you", "album-shared/off", !gallery.album.shared),
                        who("Everyone with this library", "album-shared/on", gallery.album.shared),
                    ],
                },
                Line::row("Save", "album-save"),
            ];
            (if gallery.album.id == 0 { "New album" } else { "Edit album" }, lines)
        }
        Panel::Delete => {
            let words = format!(
                "Delete the album “{}”? Its photos stay in the library. The album can't be brought back.",
                gallery.album.name
            );
            (
                "Delete album",
                vec![Line::Words(words), Line::row("Keep it", "close"), Line::row("Delete it", "album-deleted")],
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roll::Month;

    fn drawn(gallery: &mut Gallery, own: bool) -> Scene {
        let viewport = Viewport {
            size: (1000.0, 700.0),
            scale: 1.0,
            insets: Default::default(),
            tv: false,
            comfort: Default::default(),
        };
        let mut text = witty_paint::Text::default();
        scene(gallery, &viewport, None, &mut text, &Theme::default(), &|_| own, &|id, _| Some(format!("/{id}")))
    }

    fn album() -> Gallery {
        let mut gallery = Gallery::open("4", Some(9));
        gallery.albums = Some(vec![Album { id: 9, name: "Made up".into(), ..Album::default() }]);
        gallery.roll = Some(Roll { months: vec![Month { ym: 202_401, count: 5000 }], ..Roll::default() });
        gallery
    }

    #[test]
    fn an_album_is_deleted_only_after_the_question_and_only_by_who_may() {
        let deletes = |scene: &Scene| scene.nodes.iter().any(|node| node.action == Some(does("album-deleted")));
        let asks = |scene: &Scene| scene.nodes.iter().any(|node| node.action == Some(does("album-delete")));
        let mut gallery = album();
        assert!(!asks(&drawn(&mut gallery, false)), "someone else's album has no such button");
        let scene = drawn(&mut gallery, true);
        assert!(asks(&scene) && !deletes(&scene));
        gallery.panel = Some(Panel::Delete);
        let scene = drawn(&mut gallery, true);
        assert!(deletes(&scene));
        let first = scene.default_focus.and_then(|id| scene.node(id)?.action.clone());
        assert_eq!(first, Some(does("close")), "keeping it is what OK does first");
    }

    #[test]
    fn only_what_is_near_the_screen_is_drawn() {
        let scene = drawn(&mut album(), true);
        assert!(scene.nodes.len() < 600);
        assert!(scene.scrollers[0].content > 20_000.0);
    }
}
