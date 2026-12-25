//! The world's "All games": a grid of cartridges, a page at a time, and the dock that leads between the world's screens.

use serde_json::Value;
use witty_scene::{Access, Fill, NodeId, Paint, Rect, Rgba, Role, Scene, TextStyle, Theme};
use witty_shell::Viewport;

use super::consoles::Lack;
use super::{ACCENT, Drawing, Game, MUTED, RAISED, TEXT, Top, View, WARN, World, game};

/// As many as are asked for at a time.
const STEP: usize = 60;

/// What the call can put them in order by, and what each is called.
const ORDERS: [(&str, &str); 4] = [("title", "A to Z"), ("added", "Newest here"), ("played", "Most played"), ("rating", "Top rated")];

/// The games of one question: all of them, or one console's.
#[derive(Clone, Debug, Default)]
pub struct List {
    pub console: String,
    pub favorites: bool,
    /// One kind of game only, where not empty.
    pub genre: String,
    order: usize,
    /// `None` until the first of them arrived.
    pub items: Option<Vec<Game>>,
    pub total: usize,
    pub problem: Option<String>,
    pub offset: f32,
    /// The question that is under way: an answer to any other is out of date.
    asking: Option<String>,
}

impl List {
    pub fn of(console: &str) -> Self {
        Self { console: console.into(), ..Self::default() }
    }

    fn query(&self, offset: usize) -> String {
        let mut query = format!("sort={}&limit={STEP}&offset={offset}", ORDERS[self.order].0);
        if !self.console.is_empty() {
            query.push_str(&format!("&console={}", crate::api::encode(&self.console)));
        }
        if !self.genre.is_empty() {
            query.push_str(&format!("&genre={}", crate::api::encode(&self.genre)));
        }
        if self.favorites {
            query.push_str("&favourite=1");
        }
        query
    }

    fn ask(&mut self, offset: usize) -> String {
        let query = self.query(offset);
        self.asking = Some(query.clone());
        query
    }

    /// The question for the first page, where there is nothing yet and nothing is asked.
    pub fn start(&mut self) -> Option<String> {
        (self.items.is_none() && self.asking.is_none() && self.problem.is_none()).then(|| self.ask(0))
    }

    /// The question for the next page, where there is one and nothing is asked.
    pub fn more(&mut self) -> Option<String> {
        let have = self.items.as_ref()?.len();
        (self.asking.is_none() && have < self.total).then(|| self.ask(have))
    }

    /// Anew, as after the order or the favorites changed: what is shown stays until the answer comes.
    pub fn anew(&mut self) -> String {
        (self.offset, self.problem) = (0.0, None);
        self.ask(0)
    }

    /// What is shown is out of date: it is asked for anew when next shown.
    pub fn forget(&mut self) {
        (self.items, self.asking, self.offset) = (None, None, 0.0);
    }

    pub fn next_order(&mut self) -> String {
        self.order = (self.order + 1) % ORDERS.len();
        self.anew()
    }

    pub fn order_name(&self) -> &'static str {
        ORDERS[self.order].1
    }

    pub fn take(&mut self, query: &str, answer: Result<(Vec<Game>, usize), String>) {
        if self.asking.as_deref() != Some(query) {
            return;
        }
        self.asking = None;
        let first = query.split('&').any(|part| part == "offset=0");
        match answer {
            Ok((games, total)) => {
                // A page with nothing in it: there are no more, whatever was counted.
                let ended = games.is_empty();
                let items = self.items.get_or_insert_default();
                if first {
                    items.clear();
                }
                items.extend(games);
                self.total = if ended { items.len() } else { total };
            }
            // What is shown of the same question stays, and the next step along asks again.
            Err(words) if first => (self.items, self.problem) = (None, Some(words)),
            Err(_) => {}
        }
    }
}

/// Reads what `/games` answered.
pub fn read(answer: &Value) -> (Vec<Game>, usize) {
    let games: Vec<Game> = answer["items"].as_array().into_iter().flatten().filter_map(game).collect();
    let total = answer["total"].as_u64().map_or(games.len(), |total| total as usize);
    (games, total)
}

/// The dock at the foot of every screen of the world.
pub(super) fn dock(draw: &mut Drawing, width: f32, bottom: f32, view: &View) {
    let size = draw.size;
    let tabs = [("home", "Home"), ("consoles", "Consoles"), ("games", "All games")];
    let here = match view {
        View::Home => "home",
        View::Consoles | View::Console(_) => "consoles",
        View::Games => "games",
    };
    let (wide, gap, high) = (size * 9.0, size * 0.6, size * 2.6);
    let across = tabs.len() as f32 * (wide + gap) - gap;
    let mut x = (width - across) / 2.0;
    for (tab, words) in tabs {
        let at = Rect::new(x, bottom - high, wide, high);
        draw.button(&format!("gameworld/tab/{tab}"), at, None, words, tab == here, "dock", format!("tab/{tab}"));
        x += wide + gap;
    }
}

/// Words where the games would be, and a way on when they didn't arrive.
pub(super) fn said(draw: &mut Drawing, left: f32, room: f32, y: f32, words: &str, again: bool) -> f32 {
    let size = draw.size;
    let at = Rect::new(left, y + size * 2.0, room, size * 4.6);
    let style = TextStyle::new(super::SMALL, TEXT).centered().lines(3);
    draw.words("gameworld/words", at, Some(0), words, style);
    if again {
        let button = Rect::new(left + room / 2.0 - size * 5.0, at.bottom() + size, size * 10.0, size * 2.4);
        draw.button("gameworld/again", button, Some(0), "Try again", true, "hero", "again".into());
        return button.bottom();
    }
    at.bottom()
}

/// How large a tile is: four of them in a row nearly fill the width.
pub(super) fn four_across(room: f32, gap: f32) -> f32 {
    (room - gap * 3.0) / 4.0
}

/// A small quiet mark that one small download stands between a game and playing it.
fn mark(draw: &mut Drawing, key: &str, cover: Rect) {
    let round = draw.size * 2.2;
    let at = Rect::new(cover.x + draw.size * 0.6, cover.y + draw.size * 0.6, round, round);
    draw.card(&format!("{key}/mark"), at, Some(0), Fill::Solid(RAISED), round / 2.0);
    let style = TextStyle::new(super::SMALL, WARN).bold().centered();
    let words = Rect::new(at.x, at.y + draw.size * 0.2, round, draw.size * 1.7);
    draw.scene.push(&format!("{key}/arrow"), words, Some(0), Paint::Text { text: "↓".into(), style });
}

/// The letter a game stands under from A to Z: `#` for those that start with no letter.
fn initial(game: &Game) -> char {
    let name = game.sort_title.as_deref().unwrap_or(&game.title);
    let first = name.chars().find(|c| !c.is_whitespace()).filter(|c| c.is_alphabetic());
    first.and_then(|c| c.to_uppercase().next()).unwrap_or('#')
}

/// The choices of favorites, kind and order, and the grid under them from `y` on. `view` is the part of the screen
/// that scrolls. Returns where it all ends, and the key of the first game, if there is one.
pub(super) fn grid(
    draw: &mut Drawing,
    list: &List,
    (consoles, genres): (&[super::Console], &[String]),
    (left, room, mut y): (f32, f32, f32),
    view: Rect,
) -> (f32, Option<String>) {
    let size = draw.size;
    let scroller = Some(0);
    let small = super::SMALL;

    let high = 66.0;
    let mut x = left;
    let mut chip = |draw: &mut Drawing, key: &str, words: &str, chosen: bool, part: String| {
        let wide = words.chars().count() as f32 * super::SMALL * 0.6 + size * 2.4;
        if x + wide <= left + room {
            draw.button(key, Rect::new(x, y, wide, high), scroller, words, chosen, "tools", part);
            x += wide + size * 0.8;
        }
    };
    let order = format!("Order: {}", list.order_name());
    chip(draw, "gameworld/order", &order, false, "order".into());
    chip(draw, "gameworld/favorites", "Favorites", list.favorites, "favorites".into());
    // One kind to choose from is no choice.
    if genres.len() > 1 {
        for genre in genres {
            chip(draw, &format!("gameworld/genre/{genre}"), genre, list.genre == *genre, format!("genre/{genre}"));
        }
    }
    y += high + 20.0;

    let Some(items) = list.items.as_deref() else {
        let words = list.problem.as_deref().unwrap_or("Getting your games…");
        return (said(draw, left, room, y, words, list.problem.is_some()), None);
    };
    if items.is_empty() {
        let words = if list.favorites {
            "No favorites yet. Open a game and add it to your favorites, and it is here."
        } else {
            "No games here yet."
        };
        return (said(draw, left, room, y, words, false), None);
    }

    // Six across, no taller than the covers of Home, so that their names are seen under them.
    let tile = room * 0.132;
    let gap = (room - tile * 6.0) / 5.0;
    let high = tile * 1.4;
    let pitch = high + size * 0.4 + small * 4.2 + size * 1.6;
    let columns = 6;
    // From A to Z the games stand under their first letters, each letter starting a row of its own.
    let lettered = list.order == 0;
    let head = if lettered { size * 2.2 } else { 0.0 };
    let mut places = Vec::with_capacity(items.len());
    let mut heads = Vec::new();
    let (mut top, mut column, mut letter) = (y, 0, None);
    for game in items {
        let first = lettered.then(|| initial(game));
        if first != letter {
            if column > 0 {
                (top, column) = (top + pitch, 0);
            }
            if let Some(first) = first {
                heads.push((top, first));
                top += head;
            }
            letter = first;
        }
        places.push((top, column));
        column += 1;
        if column == columns {
            (top, column) = (top + pitch, 0);
        }
    }
    let end = if column > 0 { top + pitch } else { top };
    // Only the rows near what is seen are drawn: a library can hold thousands.
    let offset = list.offset.clamp(0.0, (end + size * 2.0 - view.h).max(0.0));
    let (from, to) = (offset - view.h, offset + view.h * 2.0);
    let mut left_out = false;
    for (at, (top, letter)) in heads.into_iter().enumerate() {
        if top + head < from || top > to {
            continue;
        }
        let style = TextStyle::new(size * 1.25, ACCENT).bold();
        let rect = Rect::new(left, top, room, size * 1.8);
        let paint = Paint::Text { text: letter.to_string(), style };
        draw.scene.push(&format!("gameworld/letter/{at}"), rect, scroller, paint).access =
            Some(Access::new(Role::Heading, letter.to_string()));
    }
    for (game, (top, column)) in items.iter().zip(places) {
        if top + pitch < from || top > to {
            left_out = true;
            continue;
        }
        let rect = Rect::new(left + column as f32 * (tile + gap), top, tile, high);
        let key = format!("gameworld/game/{}", game.id);
        let console = consoles.iter().find(|console| console.id == game.console);
        let name = console.map_or_else(|| game.console.to_uppercase(), |console| console.short.clone());
        let waits = console.is_some_and(|console| console.lacks == Lack::Core.word());
        let said = if waits { format!("{}, {}", game.title, Lack::Core.word()) } else { game.title.clone() };
        // Clear, and as round as the cartridge, so the focus ring follows it.
        let shape = Paint::Box { fill: Fill::Solid(Rgba::TRANSPARENT), radius: tile * 0.09, border: None };
        draw.press(&key, rect, scroller, shape, "grid", format!("open/{}", game.id), &said);
        draw.cartridge(&key, rect, scroller, game);
        if waits {
            mark(draw, &key, rect);
        }
        let lines = super::name_lines(&game.title, small, rect.w);
        let title = Rect::new(rect.x, rect.bottom() + size * 0.4, rect.w, small * 1.4 * lines as f32);
        draw.words(&format!("{key}/title"), title, scroller, &game.title, TextStyle::new(small, TEXT).bold().lines(lines));
        let under = Rect::new(rect.x, title.bottom(), rect.w, small * 1.4);
        draw.words(&format!("{key}/console"), under, scroller, &name, TextStyle::new(small, MUTED));
    }
    if left_out {
        draw.scene.scrollers[0].covers = (offset - view.h * 0.7, offset + view.h * 0.7);
    }
    (end, items.first().map(|game| format!("gameworld/game/{}", game.id)))
}

/// Draws "All games".
pub(super) fn scene(
    world: &mut World,
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &dyn Fn(&str, i32) -> Option<String>,
) -> Scene {
    // While the first of them are on their way it is another screen, so focus starts at the first game once they're in.
    let waiting = world.all.items.is_none();
    let id = if waiting { "Games/all/waiting" } else { "Games/all" };
    let (mut draw, place) = super::page(viewport, theme, top, picture, "All games", id, &world.view);
    draw.media = world.home.iter().flat_map(|home| home.consoles.iter().map(|c| (c.id.clone(), c.media.clone()))).collect();
    let view = place.view;
    draw.scroller(view, draw.size * 3.5);
    let size = draw.size;
    let (left, room, mut y) = (place.left, place.room, 4.0);
    draw.words("gameworld/head", Rect::new(left, y, size * 11.0, 62.0), Some(0), "All games", TextStyle::new(46.0, TEXT).bold());
    if !waiting && !world.all.favorites {
        let many = count(world.all.total, "game");
        draw.words("gameworld/many", Rect::new(left + size * 11.0, y + 14.0, size * 9.0, 44.0), Some(0), &many, TextStyle::new(super::SMALL, ACCENT));
    }
    let (consoles, genres) = world.home.as_ref().map_or((&[][..], &[][..]), |home| (&home.consoles, &home.genres));
    // One line for all the games that wait for a download, with one button.
    let waiting_for: Vec<_> = consoles.iter().filter(|console| console.lacks == Lack::Core.word()).collect();
    let waits: u64 = waiting_for.iter().map(|console| console.games).sum();
    if waits > 0 {
        let games = count(waits as usize, "game");
        let words = format!("{games} {} one small download.", if waits == 1 { "needs" } else { "need" });
        let at = Rect::new(left + room - size * 8.0, y, size * 8.0, 66.0);
        let line = Rect::new(at.x - size * 25.0, y + 14.0, size * 24.0, 44.0);
        let style = TextStyle { align: witty_scene::Align::Right, ..TextStyle::new(super::SMALL, WARN) };
        draw.words("gameworld/waits", line, Some(0), &words, style);
        let part = match waiting_for.as_slice() {
            [one] => format!("console/{}", one.id),
            _ => "tab/consoles".into(),
        };
        draw.button("gameworld/set-up", at, Some(0), "Set up", false, "banner", part);
    }
    y += 80.0;
    let (end, first) = grid(&mut draw, &world.all, (consoles, genres), (left, room, y), view);
    let start = first.unwrap_or_else(|| "gameworld/favorites".into());
    draw.scene.default_focus = Some(NodeId::of(&start));
    draw.finish(end, view, &mut world.all.offset);
    draw.scene
}

pub(super) fn count(many: usize, one: &str) -> String {
    if many == 1 { format!("1 {one}") } else { format!("{many} {one}s") }
}
