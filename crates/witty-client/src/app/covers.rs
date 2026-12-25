//! The album covers of a music library as a flow of covers: the one in the middle large, those beside it behind it. Left
//! and right go along them, a finger or the mouse pulls them, and OK opens the album in the middle. The server's page
//! says where it goes; an app without it would be sent a grid there.

use witty_client_api::types::{GetPictureQuery, ItemKind, ItemSort, ListItemsQuery};
use witty_scene::{Access, Align, Family, Fill, Focus, Node, Paint, Range, Rect, Rgba, Role, TextStyle, Theme, When};

use super::*;
use crate::api::encode;

/// What a page calls this view.
pub const VIEW: &str = "coverFlow";
/// The albums asked for at a time, and how near the last of them the next are asked for.
const PAGE: i32 = 100;
const NEAR: usize = 30;
/// How many covers are drawn to each side, at most.
const SIDE: usize = 7;
/// Pulled less than this, it was a press.
const PRESS: f32 = 8.0;
const COVER: &str = "covers/";
/// The button under the flow that plays the album in the middle.
pub(super) const PLAY_COVER: &str = "covers/play";

pub(super) struct Cover {
    id: String,
    title: String,
    year: Option<i32>,
    picture: Option<String>,
}

/// One library's covers, and where in them someone is.
#[derive(Default)]
pub(super) struct Covers {
    library: String,
    covers: Vec<Cover>,
    next: Option<String>,
    asked: bool,
    flying: bool,
    problem: Option<String>,
    /// Between two covers while they are pulled.
    at: f32,
    /// Where it was pressed, and where the covers were then.
    pulled: Option<(f32, f32)>,
    /// The node of the view in the page, and the size of the large cover.
    node: Option<NodeId>,
    side: f32,
}

impl Covers {
    fn now(&self) -> usize {
        (self.at.round().max(0.0) as usize).min(self.covers.len().saturating_sub(1))
    }

    fn go(&mut self, to: f32) {
        self.at = to.clamp(0.0, self.covers.len().saturating_sub(1) as f32);
    }

    fn wants_more(&self) -> bool {
        !self.flying
            && self.problem.is_none()
            && (!self.asked || self.next.is_some() && self.now() + NEAR >= self.covers.len())
    }

    fn route(&self) -> Option<String> {
        self.covers.get(self.now()).map(|cover| format!("/item/{}", encode(&cover.id)))
    }

    fn words(&self) -> String {
        let Some(cover) = self.covers.get(self.now()) else { return String::new() };
        match cover.year {
            Some(year) => format!("{}, {year}", cover.title),
            None => cover.title.clone(),
        }
    }

    /// Puts the covers where the page left room for them.
    fn draw(&mut self, scene: &mut Scene, theme: &Theme, viewport: &Viewport) {
        let Some(place) = scene.nodes.iter().position(|node| {
            matches!(&node.paint, Paint::View { slot } if witty_page::native_view(slot).is_some_and(|(name, _)| name == VIEW))
        }) else {
            self.node = None;
            return;
        };
        let letters = viewport.comfort.text_scale * if viewport.tv { 1.5 } else { 1.0 };
        let (body, small) = (18.0 * letters, 15.0 * letters);
        let (rect, scroller) = (scene.nodes[place].rect, scene.nodes[place].scroller);
        let button = body * 2.4;
        let words = body * 1.4 + small * 1.4 + body + button;
        let side = ((rect.h - words) * 0.85).min(rect.w * 0.6).clamp(80.0, 520.0);
        self.side = side;
        let (middle, top) = (rect.x + rect.w / 2.0, rect.y + ((rect.h - words - side) / 2.0).max(body * 0.5));
        let rtl = self.right_to_left(viewport);

        let mut added: Vec<Node> = Vec::new();
        let mut add = |key: String, rect: Rect, paint: Paint| {
            let id = NodeId::of(&key);
            added.push(Node {
                id,
                rect,
                scroller,
                paint,
                look: Default::default(),
                when: When::Always,
                focus: None,
                action: None,
                access: None,
            });
        };
        let line = |size: f32, weight: u16, color: Rgba| TextStyle {
            size,
            line: 0.0,
            weight,
            italic: false,
            family: Family::Body,
            color,
            align: Align::Center,
            max_lines: 1,
        };
        if self.covers.is_empty() {
            let said = match (&self.problem, self.flying || !self.asked) {
                (Some(problem), _) => problem.as_str(),
                (None, true) => "Loading…",
                (None, false) => "No albums here yet.",
            };
            let at = Rect::new(rect.x, rect.y + rect.h / 2.0 - body, rect.w, body * 1.4);
            add(format!("{COVER}words"), at, Paint::Text { text: said.to_owned(), style: line(body, 400, theme.text) });
            let node = &mut scene.nodes[place];
            node.paint = Paint::None;
            node.access = Some(Access::new(Role::Status, said));
            self.node = Some(node.id);
            scene.nodes.splice(place + 1..place + 1, added);
            return;
        }
        let now = self.now();
        let mut order: Vec<usize> = (now.saturating_sub(SIDE)..(now + SIDE + 1).min(self.covers.len())).collect();
        // The nearest is drawn last, over the others.
        order.sort_by(|a, b| (*b as f32 - self.at).abs().total_cmp(&(*a as f32 - self.at).abs()));
        for index in order {
            let off = index as f32 - self.at;
            let (near, far) = (off.abs().min(1.0), (off.abs() - 1.0).max(0.0));
            let size = side * (1.0 - 0.28 * near);
            let along = (near * 0.66 + far * 0.3) * side * off.signum() * if rtl { -1.0 } else { 1.0 };
            let at = Rect::new(middle + along - size / 2.0, top + (side - size) / 2.0, size, size);
            if at.right() < rect.x || at.x > rect.right() {
                continue;
            }
            let cover = &self.covers[index];
            let paint = match &cover.picture {
                Some(url) => Paint::Image { url: url.clone(), fill: true, radius: 6.0, placeholder: theme.card },
                None => Paint::Box { fill: Fill::Solid(theme.card), radius: 6.0, border: Some((1.0, theme.border)) },
            };
            add(format!("{COVER}{index}"), at, paint);
            if cover.picture.is_none() {
                let words = Rect::new(at.x + 8.0, at.y + size / 2.0 - small, size - 16.0, small * 1.4);
                add(
                    format!("{COVER}name/{index}"),
                    words,
                    Paint::Text { text: cover.title.clone(), style: line(small, 600, theme.text) },
                );
            }
            if near > 0.0 {
                let fill = Fill::Solid(Rgba([0, 0, 0, (110.0 * near) as u8]));
                add(format!("{COVER}shade/{index}"), at, Paint::Box { fill, radius: 6.0, border: None });
            }
        }
        for node in &mut added {
            node.action = Some(Action::App(PULL_COVERS));
        }
        let mut add = |key: &str, rect: Rect, paint: Paint| {
            let id = NodeId::of(&format!("{COVER}{key}"));
            added.push(Node {
                id,
                rect,
                scroller,
                paint,
                look: Default::default(),
                when: When::Always,
                focus: None,
                action: None,
                access: None,
            });
        };
        let cover = &self.covers[now];
        let below = top + side + body * 0.6;
        let text = Paint::Text { text: cover.title.clone(), style: line(body, 600, theme.text) };
        add("title", Rect::new(rect.x, below, rect.w, body * 1.4), text);
        if let Some(year) = cover.year {
            let text = Paint::Text { text: year.to_string(), style: line(small, 400, theme.text_secondary) };
            add("year", Rect::new(rect.x, below + body * 1.4, rect.w, small * 1.4), text);
        }
        let wide = (body * 12.0).min(rect.w);
        let at = Rect::new(middle - wide / 2.0, below + body * 1.4 + small * 1.4 + body * 0.4, wide, body * 2.2);
        let paint = Paint::Box { fill: Fill::Solid(theme.accent), radius: at.h / 2.0, border: None };
        let id = NodeId::of(PLAY_COVER);
        let access = Access::new(Role::Button, format!("Play this album: {}", cover.title));
        added.push(Node {
            id,
            rect: at,
            scroller,
            paint,
            look: Default::default(),
            when: When::Always,
            focus: Some(Focus { order: place as u32 + 1, group: None }),
            action: Some(Action::App(PLAY_COVER)),
            access: Some(access),
        });
        let label = Rect::new(at.x, at.y + (at.h - body * 1.4) / 2.0, at.w, body * 1.4);
        let text = Paint::Text { text: "Play this album".to_owned(), style: line(body, 600, theme.on_accent) };
        added.push(Node {
            id: NodeId::of(&format!("{PLAY_COVER}/label")),
            rect: label,
            scroller,
            paint: text,
            look: Default::default(),
            when: When::Always,
            focus: None,
            action: Some(Action::App(PLAY_COVER)),
            access: None,
        });
        let node = &mut scene.nodes[place];
        node.paint = Paint::None;
        // The ring goes around the cover in the middle.
        node.rect = Rect::new(middle - side / 2.0, top, side, side);
        node.focus.get_or_insert(Focus { order: place as u32, group: None });
        node.action = self.route().map(Action::Navigate);
        let mut access = Access::new(Role::Slider, "Album covers");
        access.value = Some(self.words());
        access.range = Some(Range { step: Some(1.0), ..Range::new(1.0, self.covers.len() as f64, now as f64 + 1.0) });
        node.access = Some(access);
        self.node = Some(node.id);
        scene.nodes.splice(place + 1..place + 1, added);
        ringed(scene, NodeId::of(PLAY_COVER), theme);
    }

    fn right_to_left(&self, viewport: &Viewport) -> bool {
        super::space(viewport, 0).right_to_left
    }
}

const PULL_COVERS: &str = "covers";

/// The covers are for this node.
fn is_cover(id: NodeId, covers: &Covers) -> bool {
    let now = covers.now();
    (now.saturating_sub(SIDE)..=now + SIDE)
        .any(|index| ["", "shade/", "name/"].iter().any(|part| id == NodeId::of(&format!("{COVER}{part}{index}"))))
}

impl Api {
    /// An album's tracks in the order of their numbers.
    fn album_tracks(&self, album: &str) -> Result<Vec<String>, String> {
        let query = ListItemsQuery { parent: Some(album.to_owned()), limit: Some(200), ..ListItemsQuery::default() };
        let mut tracks = self.call(async |client| client.list_items(&query).await)?.items;
        tracks.retain(|item| item.kind == ItemKind::Track);
        tracks.sort_by_key(|item| item.index.unwrap_or(i32::MAX));
        if tracks.is_empty() {
            return Err("This album has no songs to play.".to_owned());
        }
        Ok(tracks.into_iter().map(|item| item.id).collect())
    }

    fn covers(&self, library: &str, cursor: Option<String>) -> Result<(Vec<Cover>, Option<String>), String> {
        let query = ListItemsQuery {
            library: Some(library.to_owned()).filter(|library| !library.is_empty()),
            kind: Some(ItemKind::Album),
            sort: Some(ItemSort::Title),
            limit: Some(PAGE),
            cursor,
            ..ListItemsQuery::default()
        };
        let page = self.call(async |client| client.list_items(&query).await)?;
        let size = GetPictureQuery { w: Some(600), h: Some(600), strict: None };
        let covers = page.items.into_iter().map(|item| {
            let picture = item.pictures.and_then(|pictures| pictures.poster.or(pictures.thumbnail));
            let picture = picture.and_then(|id| self.call(async |client| client.get_picture_path(&id, &size)).ok());
            Cover { id: item.id, title: item.title, year: item.year, picture }
        });
        Ok((covers.collect(), page.next_cursor))
    }
}

/// Some covers came, for this library.
pub(super) type Came = (String, Result<(Vec<Cover>, Option<String>), String>);

impl Client {
    /// Draws the covers into a page that has room for them, and asks for those it needs.
    pub(super) fn draw_covers(&mut self, scene: &mut Scene, viewport: &Viewport) {
        let library = scene.nodes.iter().find_map(|node| match &node.paint {
            Paint::View { slot } => {
                witty_page::native_view(slot).filter(|(name, _)| *name == VIEW).map(|(_, of)| of.to_owned())
            }
            _ => None,
        });
        let covers = &mut self.paging.covers;
        let Some(library) = library else {
            covers.node = None;
            return;
        };
        if covers.library != library {
            *covers = Covers { library: library.clone(), ..Covers::default() };
        }
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        covers.draw(scene, &theme, viewport);
        if covers.wants_more()
            && let Some(api) = self.api.clone()
        {
            (covers.asked, covers.flying) = (true, true);
            let cursor = covers.next.clone();
            self.work.start(move || {
                let came = api.covers(&library, cursor);
                Done::Paged(Box::new(paging::Arrived::Covers((library, came))))
            });
        }
    }

    pub(super) fn covers_came(&mut self, (library, came): Came) {
        let covers = &mut self.paging.covers;
        if covers.library != library {
            return;
        }
        covers.flying = false;
        match came {
            Ok((more, next)) => {
                covers.covers.extend(more);
                covers.next = next;
            }
            Err(problem) => covers.problem = Some(problem),
        }
    }

    /// Whether left and right go along the covers at this node.
    pub(super) fn covers_keep(&self, from: NodeId, direction: Direction) -> bool {
        let covers = &self.paging.covers;
        let last = covers.covers.len().saturating_sub(1);
        covers.node == Some(from)
            && !self.page_asks()
            && match self.along(direction) {
                Some(true) => covers.now() < last,
                Some(false) => covers.now() > 0,
                None => false,
            }
    }

    /// Whether an arrow goes on along the covers, or back.
    fn along(&self, direction: Direction) -> Option<bool> {
        let rtl = self.viewport.as_ref().is_some_and(|viewport| self.paging.covers.right_to_left(viewport));
        match direction {
            Direction::Right => Some(!rtl),
            Direction::Left => Some(rtl),
            _ => None,
        }
    }

    pub(super) fn covers_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let Some(node) = self.paging.covers.node else { return false };
        let to = match event {
            Event::SetValue(id, to) if *id == node => *to as f32 - 1.0,
            Event::Left | Event::Right if self.paging.focused == Some(node) && !self.page_asks() => {
                let way = if *event == Event::Right { Direction::Right } else { Direction::Left };
                let step = if self.along(way) == Some(true) { 1.0 } else { -1.0 };
                self.paging.covers.now() as f32 + step
            }
            _ => return false,
        };
        self.paging.covers.go(to);
        ask.announce(self.paging.covers.words());
        ask.refresh();
        true
    }

    pub(super) fn covers_hold(&self, id: NodeId) -> bool {
        self.paging.covers.node.is_some()
            && matches!(self.screen, Screen::Page)
            && !self.page_asks()
            && is_cover(id, &self.paging.covers)
    }

    /// Plays the album in the middle, from its first song.
    pub(super) fn covers_play(&mut self) {
        let covers = &self.paging.covers;
        let Some(album) = covers.covers.get(covers.now()).map(|cover| cover.id.clone()) else { return };
        let Some(api) = self.api.clone() else { return };
        self.host.casting = false;
        self.work.start(move || {
            let tracks = api.album_tracks(&album);
            Done::Listening(Box::new(listening::Arrived::Songs(tracks, false, Then::Play { resume: false })))
        });
    }

    /// The covers follow the finger, and stop at the nearest. A press goes to the cover, or opens the one in the middle.
    pub(super) fn covers_pulled(&mut self, id: NodeId, x: f32, done: bool, ask: &mut Ask) -> bool {
        let (rtl, on_page) = (self.along(Direction::Right) == Some(false), matches!(self.screen, Screen::Page));
        let covers = &mut self.paging.covers;
        if !on_page || covers.pulled.is_none() && (covers.node.is_none() || !is_cover(id, covers)) {
            return false;
        }
        let (from, at) = *covers.pulled.get_or_insert((x, covers.at));
        let far = if rtl { from - x } else { x - from };
        covers.go(at - far / (covers.side * 0.45).max(1.0));
        if done {
            covers.pulled = None;
            let middle = at.round();
            covers.go(covers.at.round());
            if far.abs() < PRESS {
                let start = (middle as usize).saturating_sub(SIDE);
                let pressed = (start..=start + SIDE * 2 + 1).find(|index| {
                    ["", "shade/", "name/"].iter().any(|part| id == NodeId::of(&format!("{COVER}{part}{index}")))
                });
                match pressed {
                    Some(index) if index != middle as usize => covers.go(index as f32),
                    _ => {
                        if let Some(route) = covers.route() {
                            self.go(&route);
                        }
                    }
                }
            }
            ask.announce(self.paging.covers.words());
        }
        ask.refresh();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(count: usize) -> Covers {
        let covers =
            (0..count).map(|at| Cover { id: at.to_string(), title: format!("Album {at}"), year: None, picture: None });
        Covers { covers: covers.collect(), asked: true, ..Covers::default() }
    }

    #[test]
    fn the_covers_stop_at_their_ends_and_more_are_asked_for_near_the_last() {
        let mut covers = some(50);
        covers.next = Some("more".into());
        assert!(!covers.wants_more());
        covers.go(-3.0);
        assert_eq!(covers.now(), 0);
        covers.go(400.0);
        assert_eq!(covers.now(), 49);
        assert!(covers.wants_more());
        covers.flying = true;
        assert!(!covers.wants_more());
        assert!(!some(0).wants_more());
    }
}
