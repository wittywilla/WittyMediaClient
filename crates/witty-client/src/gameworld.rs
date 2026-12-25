//! WittyPlay's own world on a television, which has no web view for the module's pages: the same calls, the same colors,
//! and by remote or controller. This holds what it shows and draws it; `app/gameworld.rs` asks and acts.

use serde_json::Value;
use witty_scene::{Access, Axis, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextStyle, Theme};
use witty_shell::Viewport;

use crate::readers::does;

mod art;
pub mod consoles;
pub mod game;
pub mod games;
mod svg;

const LIST: &str = "gameworld/list";

/// The "Glow" look of the module's own list of themes.
const SURFACE: Rgba = rgb(0x14, 0x12, 0x3f);
const RAISED: Rgba = rgb(0x21, 0x1f, 0x55);
const TEXT: Rgba = rgb(0xf6, 0xf5, 0xff);
const MUTED: Rgba = rgb(0xc5, 0xc2, 0xea);
const ACCENT: Rgba = rgb(0x4b, 0xe3, 0xc1);
const ON_ACCENT: Rgba = rgb(0x06, 0x28, 0x1f);
const LINE: Rgba = Rgba([255, 255, 255, 38]);
const WARN: Rgba = rgb(0xff, 0xcf, 0x70);
const GLOWS: [Rgba; 3] = [rgb(0x8a, 0x2f, 0x74), rgb(0x1f, 0x6f, 0x8f), rgb(0x4a, 0x3b, 0xc4)];

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba([r, g, b, 255])
}

/// A console's own color, as the module's pages have it.
fn hue(id: &str) -> Rgba {
    let known: u32 = match id {
        "nes" => 0xe8584f,
        "snes" => 0x8f7cf2,
        "gb" => 0x8fbd4a,
        "gba" => 0x6f6cec,
        "md" => 0x3591e6,
        "sms" => 0xee6a3e,
        "gg" => 0x25aebd,
        "ps1" => 0x8b98b4,
        "pce" => 0xee8f33,
        "a2600" => 0xbd7e42,
        "a7800" => 0xc65f43,
        "lynx" => 0xdda32c,
        "ws" => 0x38b69d,
        "ngp" => 0x4f8ce9,
        "vb" => 0xd6456a,
        "n64" => 0x41ae61,
        "nds" => 0x5fb4e4,
        "3ds" => 0xe4648f,
        "ps2" => 0x5069d9,
        "psp" => 0x64829a,
        "dc" => 0xef8146,
        "gc" => 0x7b5ecc,
        "wii" => 0x4ab7d9,
        // One an administrator added: a color made from its name.
        _ => {
            let n = id.bytes().fold(7u32, |n, c| n.wrapping_mul(31).wrapping_add(c.into()));
            [0x4f8ce9, 0x41ae61, 0xef8146, 0x8f7cf2, 0xd6456a, 0x38b69d][n as usize % 6]
        }
    };
    rgb((known >> 16) as u8, (known >> 8) as u8, known as u8)
}

/// The module the world is of. A person's own PCs are another's ([`crate::games::pc::MODULE`]).
pub const MODULE: &str = "wittyplay";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub console: String,
    pub year: Option<i64>,
    /// Its picture's id on the server.
    pub picture: Option<String>,
    /// When it was last played, in seconds, and whether there is a place to go on from.
    pub played: Option<i64>,
    pub saved: bool,
    /// What the server puts it in order by under "A to Z", where that isn't its title.
    pub sort_title: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Console {
    pub id: String,
    pub name: String,
    pub short: String,
    pub games: u64,
    /// How its games come: `cart`, `pocket` or `disc`.
    pub media: String,
    /// Empty when it is ready.
    pub lacks: &'static str,
    /// The time of consoles it is of, as the module names it.
    pub era: String,
    /// What its pad has, by the names on it.
    pub pad: Vec<String>,
    /// It has a touch screen.
    pub pointer: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    /// What was played last, newest first.
    pub played: Vec<Game>,
    pub new: Vec<Game>,
    pub favorites: Vec<Game>,
    pub consoles: Vec<Console>,
    /// The kinds of game there are enough of to choose by.
    pub genres: Vec<String>,
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(words) if !words.is_empty() => Some(words.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn game(item: &Value) -> Option<Game> {
    let pictures = &item["pictures"];
    Some(Game {
        id: text_of(&item["id"])?,
        title: text_of(&item["title"])?,
        console: text_of(&item["console"]).unwrap_or_default(),
        year: item["year"].as_i64(),
        // The module says `poster` and `backdrop`, each a path; the server's own items have `pictures`.
        picture: ["poster", "thumbnail", "backdrop"].iter().find_map(|role| text_of(&item[*role]).or_else(|| text_of(&pictures[*role]))),
        played: item["lastPlayed"].as_i64(),
        saved: false,
        sort_title: text_of(&item["sortTitle"]),
    })
}

fn games(list: &Value) -> Vec<Game> {
    list.as_array().map(|list| list.iter().filter_map(game).collect()).unwrap_or_default()
}

fn console(one: &Value) -> Option<Console> {
    let id = text_of(&one["id"])?;
    Some(Console {
        name: text_of(&one["name"]).unwrap_or_else(|| id.clone()),
        short: text_of(&one["short"]).unwrap_or_else(|| id.to_uppercase()),
        games: one["totalGames"].as_u64().unwrap_or(0),
        lacks: consoles::Lack::of(one).word(),
        media: text_of(&one["media"]).unwrap_or_else(|| "cart".to_owned()),
        era: text_of(&one["era"]).unwrap_or_default(),
        pad: pad(&one["pad"]),
        pointer: one["pad"]["pointer"].as_bool() == Some(true),
        id,
    })
}

/// The D-pad and stick, then the pad's buttons as they are labeled.
fn pad(pad: &Value) -> Vec<String> {
    if !pad.is_object() {
        return Vec::new();
    }
    let mut all = vec!["D-pad".to_owned()];
    if pad["sticks"].as_bool() == Some(true) {
        all.push("Stick".to_owned());
    }
    for part in ["face", "shoulder", "meta"] {
        all.extend(pad[part].as_array().into_iter().flatten().filter_map(|button| text_of(&button["label"])));
    }
    all
}

/// Reads what `/games/home` and `/games/consoles` answered.
pub fn read(home: &Value, consoles: &Value) -> Home {
    let played = home["continue"].as_array().map_or_else(Vec::new, |list| {
        list.iter()
            .filter_map(|one| {
                let mut game = game(&one["item"])?;
                game.played = one["lastPlayed"].as_i64();
                game.saved = one["save"].is_object();
                Some(game)
            })
            .collect()
    });
    let mut consoles: Vec<Console> =
        consoles.as_array().map(|list| list.iter().filter_map(console).filter(|c| c.games > 0).collect()).unwrap_or_default();
    // Those ready to play first, and of them those with the most.
    consoles.sort_by_key(|c| (!c.lacks.is_empty(), u64::MAX - c.games));
    let genres = home["shelves"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|shelf| shelf["kind"] == "genre")
        .filter_map(|shelf| text_of(&shelf["name"]))
        .collect();
    Home { played, new: games(&home["recent"]), favorites: games(&home["favourites"]), consoles, genres }
}

/// Which of the world's screens is up.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum View {
    #[default]
    Home,
    Consoles,
    Games,
    Console(String),
}

/// What the screen stands on.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub home: Option<Home>,
    pub problem: Option<String>,
    pub offset: f32,
    /// How far each row of Home is moved along, by its name.
    pub across: Vec<(String, f32)>,
    /// The game whose page is open over Home.
    pub open: Option<Box<game::Page>>,
    pub view: View,
    /// The console on screen was opened from Home, so Back goes there.
    pub from_home: bool,
    pub all: games::List,
    /// The games of the console on screen.
    pub one: games::List,
    pub machines: Option<Vec<consoles::Machine>>,
    pub machines_problem: Option<String>,
    pub machines_offset: f32,
    /// The console a core is being installed for, and the one where that didn't work, with why.
    pub installing: Option<String>,
    pub failed: Option<(String, String)>,
    /// The consoles without games are shown too.
    pub show_rest: bool,
}

/// What an answer of the server brought.
#[derive(Debug)]
pub enum Brought {
    Home(Result<Home, String>),
    Games { of_console: bool, query: String, answer: Result<(Vec<Game>, usize), String> },
    Consoles(Result<Vec<consoles::Machine>, String>),
    Installed { console: String, answer: Result<(), String> },
    Game(String, Result<Box<game::Detail>, String>),
}

impl World {
    pub fn go(&mut self, view: View) {
        self.open = None;
        if let View::Console(id) = &view {
            self.from_home = self.view == View::Home;
            if self.one.console != *id {
                self.one = games::List::of(id);
            }
        }
        self.view = view;
    }

    /// One level up. `false` on Home, which has none: the world is left.
    pub fn back(&mut self) -> bool {
        if self.open.take().is_some() {
            return true;
        }
        self.view = match self.view {
            View::Home => return false,
            View::Console(_) if !self.from_home => View::Consoles,
            _ => View::Home,
        };
        true
    }

    /// The list of games on screen, where one is.
    pub fn list(&mut self) -> Option<&mut games::List> {
        if self.open.is_some() {
            return None;
        }
        match self.view {
            View::Games => Some(&mut self.all),
            View::Console(_) => Some(&mut self.one),
            View::Home | View::Consoles => None,
        }
    }

    pub fn scrolled(&mut self, offset: f32) {
        if let Some(open) = &mut self.open {
            open.offset = offset;
            return;
        }
        match self.view {
            View::Home => self.offset = offset,
            View::Consoles => self.machines_offset = offset,
            View::Games => self.all.offset = offset,
            View::Console(_) => self.one.offset = offset,
        }
    }

    pub fn take(&mut self, brought: Brought) {
        match brought {
            Brought::Home(Ok(home)) => (self.home, self.problem) = (Some(home), None),
            // What is shown already stays.
            Brought::Home(Err(words)) if self.home.is_none() => self.problem = Some(words),
            Brought::Home(Err(_)) => {}
            Brought::Games { of_console, query, answer } => {
                if of_console { &mut self.one } else { &mut self.all }.take(&query, answer);
            }
            Brought::Consoles(Ok(all)) => (self.machines, self.machines_problem) = (Some(all), None),
            Brought::Consoles(Err(words)) if self.machines.is_none() => self.machines_problem = Some(words),
            Brought::Consoles(Err(_)) => {}
            Brought::Game(id, got) => {
                let Some(open) = self.open.as_mut().filter(|open| open.id == id) else { return };
                match got {
                    Ok(detail) => (open.detail, open.problem) = (Some(*detail), None),
                    Err(words) if open.detail.is_none() => open.problem = Some(words),
                    Err(_) => {}
                }
            }
            Brought::Installed { console, answer } => {
                self.installing = None;
                self.failed = answer.err().map(|words| (console, words));
            }
        }
    }
}

/// What the top of the screen says.
pub struct Top<'a> {
    pub person: &'a str,
    pub server: &'a str,
    pub clock: &'a str,
    /// Looks after the server, so may put right what a console lacks.
    pub admin: bool,
}

struct Drawing<'a> {
    scene: Scene,
    size: f32,
    order: u32,
    picture: &'a dyn Fn(&str, i32) -> Option<String>,
    scale: f32,
    /// How each console's games come, by its id.
    media: Vec<(String, String)>,
}

impl Drawing<'_> {
    fn words(&mut self, key: &str, rect: Rect, list: Option<usize>, words: &str, style: TextStyle) {
        let paint = Paint::Text { text: words.to_owned(), style };
        self.scene.push(key, rect, list, paint).access = Some(Access::new(Role::Text, words));
    }

    fn card(&mut self, key: &str, rect: Rect, list: Option<usize>, fill: Fill, radius: f32) {
        self.scene.push(key, rect, list, Paint::Box { fill, radius, border: Some((1.0, LINE)) });
    }

    fn press(&mut self, key: &str, rect: Rect, list: Option<usize>, paint: Paint, group: &str, part: String, said: &str) {
        self.order += 1;
        let order = self.order;
        let node = self.scene.push(key, rect, list, paint);
        node.focus = Some(Focus { order, group: Some(group.into()) });
        node.action = Some(does(part));
        node.access = Some(Access::new(Role::Button, said));
        // Where the remote starts: the first thing to do in the page, not the way out of it.
        if group == "hero" && self.scene.default_focus.is_none() {
            self.scene.default_focus = Some(NodeId::of(key));
        }
    }

    /// Words with nothing to press that a remote can still go to, so the page moves along to them.
    fn stop(&mut self, key: &str, rect: Rect, list: Option<usize>, fill: Fill, radius: f32, said: &str) {
        self.order += 1;
        let order = self.order;
        let node = self.scene.push(key, rect, list, Paint::Box { fill, radius, border: Some((1.0, LINE)) });
        node.focus = Some(Focus { order, group: Some("about".into()) });
        node.access = Some(Access::new(Role::Text, said));
    }

    fn button(&mut self, key: &str, rect: Rect, list: Option<usize>, words: &str, main: bool, group: &str, part: String) {
        let (fill, ink) = if main { (ACCENT, ON_ACCENT) } else { (RAISED, TEXT) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: (!main).then_some((1.0, LINE)) };
        self.press(key, rect, list, paint, group, part, words);
        let style = TextStyle::new(SMALL, ink).bold().centered();
        let at = Rect::new(rect.x, rect.y + (rect.h - SMALL * 1.3) / 2.0, rect.w, SMALL * 1.3);
        self.scene.push(&format!("{key}/words"), at, list, Paint::Text { text: words.into(), style });
    }
}

/// The smallest words: 28 on a screen 1080 high.
const SMALL: f32 = 34.0;

impl Drawing<'_> {
    /// A row that goes on to the side, inside the page: its place in the scrollers.
    fn row(&mut self, name: &str, at: Rect, content: f32, across: &[(String, f32)]) -> usize {
        let offset = across.iter().find(|(own, _)| own == name).map_or(0.0, |(_, offset)| *offset);
        self.scene.scrollers.push(Scroller {
            id: NodeId::of(&format!("gameworld/across/{name}")),
            parent: Some(0),
            viewport: at,
            axis: Axis::Horizontal,
            content,
            offset: offset.clamp(0.0, (content - at.w).max(0.0)),
            margin: at.w * 0.05,
            reversed: false,
            covers: (0.0, content.max(at.w)),
        });
        self.scene.scrollers.len() - 1
    }
}

impl Drawing<'_> {
    /// The part under the top and over the dock, which goes up and down.
    fn scroller(&mut self, view: Rect, margin: f32) {
        self.scene.scrollers.push(Scroller {
            id: NodeId::of(LIST),
            parent: None,
            viewport: view,
            axis: Axis::Vertical,
            content: 0.0,
            offset: 0.0,
            margin,
            reversed: false,
            covers: witty_scene::EVERYTHING,
        });
    }

    /// Says how far what scrolls goes, down to `end`, and holds `offset` within it.
    fn finish(&mut self, end: f32, view: Rect, offset: &mut f32) {
        let content = end + self.size * 2.0;
        if let Some(list) = self.scene.scrollers.first_mut() {
            *offset = offset.clamp(0.0, (content - view.h).max(0.0));
            (list.content, list.offset) = (content, *offset);
        }
    }
}

/// Where a screen of the world has its own things: across, and the part that goes up and down.
struct Place {
    left: f32,
    room: f32,
    view: Rect,
}

/// What every screen of the world has: its ground, who is there and the way out at the top, and the dock at the foot.
fn page<'a>(
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &'a dyn Fn(&str, i32) -> Option<String>,
    title: &str,
    id: &str,
    view: &View,
) -> (Drawing<'a>, Place) {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let size = crate::readers::letters(viewport);
    // The world's focus ring is white, to be seen across a room on its colors.
    let theme = &Theme { focus: TEXT, ..theme.clone() };
    let mut scene = Scene::new(title, viewport.size, theme);
    scene.id = NodeId::of(id);
    let mut draw = Drawing { scene, size, order: 0, picture, scale: viewport.scale, media: Vec::new() };
    let whole = Rect::new(0.0, 0.0, width, height);
    draw.scene.push("gameworld/ground", whole, None, Paint::Box { fill: Fill::Solid(SURFACE), radius: 0.0, border: None });
    for (at, (x, y, w)) in [(-0.2, -0.25, 0.7), (0.55, 0.35, 0.75), (0.2, -0.3, 0.65)].into_iter().enumerate() {
        let glow = Rect::new(width * x, height * y, width * w, width * w * 0.7);
        let paint = Paint::Box { fill: Fill::Glow(GLOWS[at]), radius: 0.0, border: None };
        draw.scene.push(&format!("gameworld/glow{at}"), glow, None, paint);
    }
    // Held to a width that reads well, in the middle of a wide screen.
    let edge = insets.left.max(insets.right).max(width * 0.05);
    let room = (width - edge * 2.0).min(height * 16.0 / 9.0);
    let left = (width - room) / 2.0;

    let y = insets.top.max(height * 0.05);
    let round = 88.0;
    let initial: String = top.person.chars().take(1).flat_map(char::to_uppercase).collect();
    draw.card("gameworld/face", Rect::new(left, y, round, round), None, Fill::Solid(ACCENT), round / 2.0);
    let style = TextStyle::new(SMALL, ON_ACCENT).bold().centered();
    draw.scene.push("gameworld/initial", Rect::new(left, y + 22.0, round, 44.0), None, Paint::Text { text: initial, style });
    let beside = left + round + size * 0.6;
    draw.words("gameworld/person", Rect::new(beside, y, room * 0.3, 44.0), None, top.person, TextStyle::new(SMALL, TEXT).bold());
    draw.words("gameworld/world", Rect::new(beside, y + 44.0, room * 0.3, 44.0), None, "WittyPlay", TextStyle::new(SMALL, MUTED));
    let back = format!("Back to {}", top.server);
    let wide = (back.chars().count() as f32 * SMALL * 0.58 + SMALL * 2.0).min(room * 0.4);
    let back_at = Rect::new(left + room - wide, y + 8.0, wide, 72.0);
    draw.button("gameworld/back", back_at, None, &back, false, "top", "leave".into());
    let style = TextStyle { align: witty_scene::Align::Right, ..TextStyle::new(SMALL, TEXT) };
    let at = Rect::new(back_at.x - size * 9.0, y + 22.0, size * 8.0, 44.0);
    draw.words("gameworld/clock", at, None, top.clock, style);

    let foot = height - insets.bottom.max(height * 0.05);
    games::dock(&mut draw, width, foot, view);
    let top_edge = y + round + 20.0;
    let view = Rect::new(0.0, top_edge, width, foot - size * 2.6 - 12.0 - top_edge);
    (draw, Place { left, room, view })
}

/// How many lines a game's name gets under its cover: a long one has two, and is cut after those.
fn name_lines(name: &str, size: f32, width: f32) -> usize {
    if name.chars().count() as f32 * size * 0.55 > width { 2 } else { 1 }
}

/// Draws the world's screen. `picture` gives the address of a game's picture at a width in pixels.
pub fn scene(
    world: &mut World,
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &dyn Fn(&str, i32) -> Option<String>,
) -> Scene {
    if let Some(open) = &mut world.open {
        let id = format!("Games/{}{}", open.id, if open.detail.is_none() { "/waiting" } else { "" });
        let (mut draw, place) = page(viewport, theme, top, picture, "Game", &id, &world.view);
        draw.media = world.home.iter().flat_map(|home| home.consoles.iter().map(|c| (c.id.clone(), c.media.clone()))).collect();
        let consoles = world.home.as_ref().map_or(&[][..], |home| &home.consoles);
        game::draw(&mut draw, open, (consoles, top.admin), viewport, (place.left, place.room), place.view);
        return draw.scene;
    }
    match world.view.clone() {
        View::Home => home_scene(world, viewport, theme, top, picture),
        View::Games => games::scene(world, viewport, theme, top, picture),
        View::Consoles => consoles::scene(world, viewport, theme, top, picture),
        View::Console(id) => consoles::one(world, &id, viewport, theme, top, picture),
    }
}

fn home_scene(
    world: &mut World,
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &dyn Fn(&str, i32) -> Option<String>,
) -> Scene {
    let waiting = world.home.is_none();
    let id = if waiting { "Games/waiting" } else { "Games" };
    let (mut draw, place) = page(viewport, theme, top, picture, "Games", id, &world.view);
    draw.media = world.home.iter().flat_map(|home| home.consoles.iter().map(|c| (c.id.clone(), c.media.clone()))).collect();
    let (width, height) = viewport.size;
    let (size, left, room, view) = (draw.size, place.left, place.room, place.view);
    draw.scroller(view, size * 3.0);
    // Inside the scrolling part, places are counted from its own top.
    let list = Some(0);
    let mut y = 4.0;

    let words = match (&world.home, &world.problem) {
        (_, Some(problem)) => Some((problem.clone(), Role::Alert)),
        (None, None) => Some(("Getting your games…".to_owned(), Role::Status)),
        (Some(home), None) if home.played.is_empty() && home.new.is_empty() => Some((
            "No games here yet. They appear here by themselves once a games library has some.".to_owned(),
            Role::Status,
        )),
        _ => None,
    };
    if let Some((words, role)) = words {
        let style = TextStyle::new(size * 1.1, TEXT).centered().lines(3);
        let at = Rect::new(left, height * 0.42, room, size * 5.0);
        draw.scene.push("gameworld/words", at, None, Paint::Text { text: words.clone(), style }).access =
            Some(Access::new(role, &words));
        if world.problem.is_some() {
            let at = Rect::new(width / 2.0 - size * 5.0, at.bottom() + size, size * 10.0, size * 2.4);
            draw.button("gameworld/again", at, None, "Try again", true, "hero", "again".into());
        }
        draw.scene.default_focus.get_or_insert(NodeId::of("gameworld/tab/home"));
        return draw.scene;
    }
    let home = world.home.as_ref().expect("said above");
    let console_name =
        |id: &str| home.consoles.iter().find(|c| c.id == id).map_or_else(|| id.to_uppercase(), |c| c.name.clone());

    // The one to go on with: what was played last, or else one to begin with.
    let first = home.played.first().or_else(|| home.new.first());
    if let Some(game) = first {
        let cover = Rect::new(left + 34.0, y + 24.0, 230.0, 322.0);
        let card = Rect::new(left, y, room, cover.h + 48.0);
        draw.card("gameworld/hero", card, list, Fill::Horizontal(RAISED, RAISED.with_opacity(0.6)), 36.0);
        draw.cartridge("gameworld/hero", cover, list, game);
        let x = cover.right() + 54.0;
        let machine = Rect::new(card.right() - 520.0, card.y + 30.0, 480.0, card.h - 60.0);
        let across = machine.x - x - 30.0;
        let eyebrow = if game.saved {
            "Go on where you stopped"
        } else if game.played.is_some() {
            "Play again"
        } else {
            "Ready to play"
        };
        draw.words("gameworld/eyebrow", Rect::new(x, cover.y + 4.0, across, 46.0), list, eyebrow, TextStyle::new(SMALL, ACCENT).bold());
        draw.words("gameworld/title", Rect::new(x, cover.y + 52.0, across, 96.0), list, &game.title, TextStyle::new(72.0, TEXT).bold());
        let line = console_name(&game.console);
        draw.words("gameworld/line", Rect::new(x, cover.y + 152.0, across, 46.0), list, &line, TextStyle::new(SMALL, MUTED));
        let words = if game.saved { "Continue" } else { "Play" };
        let at = Rect::new(x, cover.y + 220.0, 290.0, 86.0);
        draw.button("gameworld/continue", at, list, words, true, "hero", format!("play/{}", game.id));
        let more = Rect::new(at.right() + 30.0, at.y, 250.0, at.h);
        draw.button("gameworld/details", more, list, "Details", false, "hero", format!("open/{}", game.id));
        let media = home.consoles.iter().find(|c| c.id == game.console).map_or("cart", |c| c.media.as_str());
        draw.machine("gameworld/hero-machine", machine, list, &game.console, media);
        y = card.bottom() + 28.0;
    }

    let gap = 36.0;
    let played: Vec<&Game> = home.played.iter().skip(1).take(12).collect();
    let new: Vec<&Game> = home.new.iter().take(16).collect();
    let favorites: Vec<&Game> = home.favorites.iter().take(16).collect();
    let across = &world.across;
    // Six covers, or four consoles, fill the width.
    let games_row = |draw: &mut Drawing, y: &mut f32, name: &str, title: &str, games: &[&Game]| {
        if games.is_empty() {
            return;
        }
        draw.words(&format!("gameworld/{name}"), Rect::new(left, *y, room, 60.0), list, title, TextStyle::new(46.0, TEXT).bold());
        // Six across, but never so tall that a row's names run into the bottom margin.
        let tile = ((room - gap * 5.0) / 6.0).min(viewport.size.1 * 300.0 / 1080.0 / 1.4);
        let high = tile * 1.4;
        // Room above for a cover that lifts when it has the focus.
        let strip = Rect::new(0.0, *y + 66.0, width, high + 186.0);
        let content = left * 2.0 + games.len() as f32 * (tile + gap) - gap;
        let row = Some(draw.row(name, strip, content, across));
        for (at, game) in games.iter().enumerate() {
            let rect = Rect::new(left + at as f32 * (tile + gap), 16.0, tile, high);
            let key = format!("gameworld/{name}/{at}");
            draw.press(&key, rect, row, Paint::None, name, format!("open/{}", game.id), &game.title);
            draw.cartridge(&key, rect, row, game);
            let lines = name_lines(&game.title, SMALL, rect.w);
            let below = Rect::new(rect.x, rect.bottom() + 14.0, rect.w, 46.0 * lines as f32);
            draw.words(&format!("{key}/title"), below, row, &game.title, TextStyle::new(SMALL, TEXT).bold().lines(lines));
            let under = Rect::new(rect.x, below.bottom(), rect.w, 46.0);
            draw.words(&format!("{key}/console"), under, row, &console_name(&game.console), TextStyle::new(SMALL, MUTED));
        }
        *y = strip.bottom() + 24.0;
    };
    games_row(&mut draw, &mut y, "played", "Recently played", &played);
    if !home.consoles.is_empty() {
        draw.words("gameworld/consoles", Rect::new(left, y, room, 60.0), list, "Your consoles", TextStyle::new(46.0, TEXT).bold());
        let tile = (room - gap * 3.0) / 4.0;
        let high = 410.0;
        let strip = Rect::new(0.0, y + 66.0, width, high + 30.0);
        let content = left * 2.0 + home.consoles.len() as f32 * (tile + gap) - gap;
        let row = Some(draw.row("consoles", strip, content, across));
        for (at, console) in home.consoles.iter().enumerate() {
            let rect = Rect::new(left + at as f32 * (tile + gap), 16.0, tile, high);
            let color = hue(&console.id);
            let key = format!("gameworld/console/{at}");
            let fill = Paint::Box { fill: Fill::Vertical(color.with_opacity(0.55), RAISED), radius: 30.0, border: None };
            let said = format!("{}, {}", console.name, if console.lacks.is_empty() { "Ready" } else { console.lacks });
            draw.press(&key, rect, row, fill, "consoles", format!("console/{}", console.id), &said);
            draw.machine(&key, Rect::new(rect.x + 20.0, rect.y + 16.0, rect.w - 40.0, 210.0), row, &console.id, &console.media);
            let (x, across) = (rect.x + 28.0, rect.w - 56.0);
            draw.words(&format!("{key}/short"), Rect::new(x, rect.y + 232.0, across, 58.0), row, &console.short, TextStyle::new(46.0, TEXT).bold());
            let many = if console.games == 1 { "1 game".to_owned() } else { format!("{} games", console.games) };
            draw.words(&format!("{key}/games"), Rect::new(x, rect.y + 294.0, across, 46.0), row, &many, TextStyle::new(SMALL, MUTED));
            let (state, ink) = if console.lacks.is_empty() { ("Ready", ACCENT) } else { (console.lacks, WARN) };
            draw.words(&format!("{key}/state"), Rect::new(x, rect.y + 346.0, across, 46.0), row, state, TextStyle::new(SMALL, ink).bold());
        }
        y = strip.bottom() + 24.0;
    }
    games_row(&mut draw, &mut y, "favorites", "Your favorites", &favorites);
    games_row(&mut draw, &mut y, "new", "New here", &new);

    draw.scene.default_focus.get_or_insert(NodeId::of("gameworld/tab/home"));
    draw.finish(y, view, &mut world.offset);
    draw.scene
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn home_is_read_as_the_module_says_it() {
        let home = json!({
            "continue": [{ "item": { "id": 7, "title": "Harbor Run", "console": "gba" }, "lastPlayed": 100, "save": { "slot": 0 } }],
            "recent": [{ "id": "8", "title": "Attic Blocks", "console": "nes", "pictures": { "poster": "8-poster" } }],
            "favourites": [], "shelves": []
        });
        let consoles = json!([
            { "id": "n64", "short": "N64", "name": "Sixty-four", "ready": false, "totalGames": 9 },
            { "id": "gba", "short": "GBA", "name": "Handheld", "ready": true, "totalGames": 2 },
            { "id": "nes", "ready": true, "totalGames": 0 }
        ]);
        let home = read(&home, &consoles);
        assert_eq!((home.played[0].id.as_str(), home.played[0].saved), ("7", true));
        assert_eq!(home.new[0].picture.as_deref(), Some("8-poster"));
        let consoles: Vec<_> = home.consoles.iter().map(|c| (c.id.as_str(), c.lacks)).collect();
        assert_eq!(consoles, [("gba", ""), ("n64", "One small download")], "ready ones first, empty ones left out");
    }

    #[test]
    fn a_covers_path_is_taken_as_the_module_gives_it() {
        let item = json!({ "id": 1, "title": "Moth Racer", "poster": "/api/v2/pictures/13" });
        assert_eq!(game(&item).and_then(|game| game.picture).as_deref(), Some("/api/v2/pictures/13"));
    }

    #[test]
    fn what_a_console_lacks_is_told_as_the_pages_tell_it() {
        let lack = |one| consoles::Lack::of(&one);
        assert_eq!(lack(json!({ "ready": true })), consoles::Lack::Nothing);
        assert_eq!(lack(json!({ "ready": true, "biosMissing": "boot.bin" })), consoles::Lack::Bios);
        let wants = json!({ "ready": false, "installed": [{}], "capabilities": { "media": { "bios": "required" } } });
        assert_eq!(lack(wants), consoles::Lack::Bios);
        assert_eq!(lack(json!({ "ready": false, "reason": "gpu" })), consoles::Lack::Gpu);
        assert_eq!(lack(json!({ "ready": false, "reason": "core" })), consoles::Lack::Core);
    }

    fn made_up() -> World {
        let home = json!({ "continue": [], "recent": [{ "id": 1, "title": "Harbor Run", "console": "gba" }], "favourites": [] });
        let all = json!([
            { "id": "n64", "short": "N64", "name": "Sixty-four", "ready": false, "reason": "core", "totalGames": 4, "launched": 1996,
              "cores": [{ "id": "fast", "name": "Fast", "license": "GPL-2.0" }, { "id": "even", "name": "Even", "license": "GPL-3.0" }],
              "coreAbout": { "even": { "strength": "balanced" } } },
            { "id": "gba", "short": "GBA", "name": "Handheld", "ready": true, "totalGames": 200, "launched": 2001 },
            { "id": "lynx", "short": "LYNX", "name": "Lynx", "ready": false, "reason": "core", "launched": 1989 }
        ]);
        World { home: Some(read(&home, &all)), machines: Some(consoles::read(&all)), ..World::default() }
    }

    fn draw(world: &mut World, admin: bool) -> Scene {
        let viewport = Viewport { size: (2304.0, 1296.0), scale: 1.0, insets: Default::default(), tv: true, comfort: Default::default() };
        let top = Top { person: "Robin", server: "Harbor House", clock: "04:58", admin };
        scene(world, &viewport, &Theme::default(), &top, &|_, _| None)
    }

    fn there(scene: &Scene, key: &str) -> bool {
        scene.node(NodeId::of(key)).is_some_and(|node| node.focus.is_some())
    }

    /// Every stop a remote's arrows lead to from where the screen starts.
    fn reached(mut scene: Scene) -> Vec<NodeId> {
        use witty_scene::Direction::{Down, Left, Right, Up};
        let start = scene.default_focus.expect("a screen starts somewhere");
        let (mut found, mut at) = (vec![start], 0);
        while at < found.len() {
            for way in [Up, Down, Left, Right] {
                scene.reveal(found[at]);
                if let Some(next) = witty_scene::step(&scene, Some(found[at]), way)
                    && !found.contains(&next)
                {
                    found.push(next);
                }
            }
            at += 1;
        }
        found
    }

    #[test]
    fn games_come_a_page_at_a_time_and_old_answers_are_left() {
        let mut list = games::List::default();
        let first = list.start().expect("asked");
        assert_eq!((first.as_str(), list.start()), ("sort=title&limit=60&offset=0", None));
        let games = |from: u32, n: u32| (from..from + n).map(|id| Game { id: id.to_string(), ..Game::default() }).collect();
        list.take(&first, Ok((games(0, 60), 70)));
        let second = list.more().expect("more to have");
        assert_eq!(second, "sort=title&limit=60&offset=60");
        list.take(&second, Ok((games(60, 10), 70)));
        assert_eq!((list.items.as_ref().map(Vec::len), list.more()), (Some(70), None));
        let newest = list.next_order();
        list.take(&second, Ok((games(0, 1), 1)));
        assert_eq!(list.total, 70, "an answer to what is no longer asked");
        list.take(&newest, Err("No".into()));
        assert_eq!((list.items.is_none(), list.problem.as_deref()), (true, Some("No")));
    }

    #[test]
    fn back_goes_one_level_up_and_from_home_out() {
        let mut world = made_up();
        world.go(View::Console("gba".into()));
        assert!(world.back());
        assert_eq!(world.view, View::Home, "opened from Home");
        world.go(View::Consoles);
        world.go(View::Console("gba".into()));
        assert!(world.back() && world.view == View::Consoles);
        assert!(world.back() && world.view == View::Home);
        assert!(!world.back());
    }

    #[test]
    fn a_remote_reaches_everything_on_every_screen() {
        let mut world = made_up();
        let home = draw(&mut world, true);
        assert!(there(&home, "gameworld/console/0") && there(&home, "gameworld/tab/games"));
        world.go(View::Consoles);
        let consoles = reached(draw(&mut world, true));
        assert!(consoles.contains(&NodeId::of("gameworld/rest")));
        world.show_rest = true;
        let consoles = reached(draw(&mut world, true));
        for key in ["machine/n64", "machine/gba", "machine/lynx", "tab/home", "back"] {
            assert!(consoles.contains(&NodeId::of(&format!("gameworld/{key}"))), "{key}");
        }
        world.go(View::Games);
        let asked = world.all.start().expect("asked");
        let games = json!({ "items": (1..=8).map(|id| json!({ "id": id, "title": "A game", "console": "gba" })).collect::<Vec<_>>(), "total": 8 });
        world.all.take(&asked, Ok(games::read(&games)));
        let all = reached(draw(&mut world, true));
        for key in ["game/1", "game/8", "favorites", "order", "set-up", "tab/consoles", "back"] {
            assert!(all.contains(&NodeId::of(&format!("gameworld/{key}"))), "{key}");
        }
    }

    #[test]
    fn one_button_installs_a_core_and_only_for_who_may() {
        let mut world = made_up();
        world.go(View::Console("n64".into()));
        let scene = draw(&mut world, true);
        assert!(there(&scene, "gameworld/install"));
        assert_eq!(scene.default_focus, Some(NodeId::of("gameworld/install")));
        let offer = world.machines.as_ref().and_then(|all| all.iter().find(|m| m.id == "n64")?.offer.clone());
        assert_eq!(offer.map(|offer| offer.id).as_deref(), Some("even"), "the balanced one");
        assert!(!there(&draw(&mut world, false), "gameworld/install"));
        world.installing = Some("n64".into());
        assert!(!there(&draw(&mut world, true), "gameworld/install"), "nothing to press while it installs");
        world.take(Brought::Installed { console: "n64".into(), answer: Err("No room".into()) });
        assert!(there(&draw(&mut world, true), "gameworld/install"));
    }

    #[test]
    fn the_lists_keep_clear_of_the_edges() {
        let mut world = made_up();
        for view in [View::Consoles, View::Games, View::Console("n64".into())] {
            world.go(view);
            for node in draw(&mut world, true).nodes {
                if node.focus.is_some() && node.scroller.is_none() {
                    let rect = node.rect;
                    assert!(rect.x >= 115.0 && rect.right() <= 2304.0 - 115.0, "{rect:?}");
                    assert!(rect.y >= 64.0 && rect.bottom() <= 1296.0 - 64.0, "{rect:?}");
                }
            }
        }
    }

    #[test]
    fn no_letters_are_small_on_the_lists() {
        let mut world = made_up();
        for view in [View::Consoles, View::Games, View::Console("n64".into())] {
            world.go(view);
            for node in draw(&mut world, true).nodes {
                if let Paint::Text { style, text } = &node.paint {
                    assert!(style.size >= 34.0, "{text}: {}", style.size);
                }
            }
        }
    }

    #[test]
    fn a_games_page_tells_a_novice_what_to_do() {
        let mut world = made_up();
        let game = json!({ "id": 1, "title": "Harbor Run", "console": "n64" });
        let check = json!({ "ready": false, "message": "core missing" });
        let none = Value::Null;
        let mut open = game::Page::of("1");
        open.detail = game::read(&game, &check, &none, &none, &none, None);
        world.open = Some(Box::new(open));
        let said = |scene: &Scene| match scene.node(NodeId::of("gameworld/state")).map(|node| &node.paint) {
            Some(Paint::Text { text, .. }) => text.to_string(),
            _ => String::new(),
        };
        let scene = draw(&mut world, true);
        assert_eq!(said(&scene), "One small download. Press Set it up, then Get it.");
        assert!(there(&scene, "gameworld/set-it-up") && !there(&scene, "gameworld/play"));
        let scene = draw(&mut world, false);
        assert!(said(&scene).contains("Ask the person") && !there(&scene, "gameworld/set-it-up"));
        assert!(consoles::advice("Needs a file", true).is_some_and(|words| words.contains("phone")));
        assert_eq!(consoles::advice("", true), None);
    }
}
