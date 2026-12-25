//! WittyPlay's own world on a television, which has no web view for the module's pages: the same calls, the same colors,
//! and by remote or controller. This holds what it shows and draws it; `app/gameworld.rs` asks and acts.

use serde_json::Value;
use witty_scene::{Access, Axis, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextStyle, Theme};
use witty_shell::Viewport;

use crate::readers::does;

mod art;
pub mod game;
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
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    /// What was played last, newest first.
    pub played: Vec<Game>,
    pub new: Vec<Game>,
    pub favorites: Vec<Game>,
    pub consoles: Vec<Console>,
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
        picture: ["poster", "thumbnail", "backdrop"].iter().find_map(|role| text_of(&pictures[*role])),
        played: item["lastPlayed"].as_i64(),
        saved: false,
    })
}

fn games(list: &Value) -> Vec<Game> {
    list.as_array().map(|list| list.iter().filter_map(game).collect()).unwrap_or_default()
}

fn console(one: &Value) -> Option<Console> {
    let id = text_of(&one["id"])?;
    let ready = one["ready"].as_bool() == Some(true);
    let bios = text_of(&one["biosMissing"]).is_some();
    let lacks = match one["reason"].as_str() {
        _ if bios => "Needs a file",
        _ if ready => "",
        Some("gpu") => "Needs a graphics card",
        Some("emulator") => "Needs an emulator",
        Some("unavailable") => "Can't play here",
        _ => "One small download",
    };
    Some(Console {
        name: text_of(&one["name"]).unwrap_or_else(|| id.clone()),
        short: text_of(&one["short"]).unwrap_or_else(|| id.to_uppercase()),
        games: one["totalGames"].as_u64().unwrap_or(0),
        lacks,
        media: text_of(&one["media"]).unwrap_or_else(|| "cart".to_owned()),
        id,
    })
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
    Home { played, new: games(&home["recent"]), favorites: games(&home["favourites"]), consoles }
}

/// What the screen stands on.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub home: Option<Home>,
    pub problem: Option<String>,
    pub offset: f32,
    /// How far each row is moved along, by its name.
    pub across: Vec<(String, f32)>,
    /// The game whose page is open over Home.
    pub open: Option<Box<game::Page>>,
}

/// What the top of the screen says.
pub struct Top<'a> {
    pub person: &'a str,
    pub server: &'a str,
    pub clock: &'a str,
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

    fn button(&mut self, key: &str, rect: Rect, list: Option<usize>, words: &str, main: bool, group: &str, part: String) {
        let (fill, ink) = if main { (ACCENT, ON_ACCENT) } else { (RAISED, TEXT) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: (!main).then_some((1.0, LINE)) };
        self.press(key, rect, list, paint, group, part, words);
        let style = TextStyle::new(self.size, ink).bold().centered();
        let at = Rect::new(rect.x, rect.y + (rect.h - self.size * 1.3) / 2.0, rect.w, self.size * 1.3);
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

/// Draws the world's Home. `picture` gives the address of a game's picture at a width in pixels.
pub fn scene(
    world: &mut World,
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &dyn Fn(&str, i32) -> Option<String>,
) -> Scene {
    let (width, height) = viewport.size;
    let insets = viewport.insets;
    let size = crate::readers::letters(viewport);
    // The world's focus ring is white, to be seen across a room on its colors.
    let theme = &Theme { focus: TEXT, ..theme.clone() };
    let mut scene = Scene::new("Games", viewport.size, theme);
    scene.id = NodeId::of("Games");
    let media = world.home.iter().flat_map(|home| home.consoles.iter().map(|c| (c.id.clone(), c.media.clone()))).collect();
    let mut draw = Drawing { scene, size, order: 0, picture, scale: viewport.scale, media };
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
    let round = size * 2.2;
    let initial: String = top.person.chars().take(1).flat_map(char::to_uppercase).collect();
    draw.card("gameworld/face", Rect::new(left, y, round, round), None, Fill::Solid(ACCENT), round / 2.0);
    let style = TextStyle::new(size * 1.1, ON_ACCENT).bold().centered();
    draw.scene.push("gameworld/initial", Rect::new(left, y + size * 0.4, round, size * 1.5), None, Paint::Text { text: initial, style });
    let beside = left + round + size * 0.6;
    draw.words("gameworld/person", Rect::new(beside, y, room * 0.3, size * 1.3), None, top.person, TextStyle::new(size, TEXT).bold());
    draw.words("gameworld/world", Rect::new(beside, y + size * 1.25, room * 0.3, size * 1.2), None, "WittyPlay", TextStyle::new(SMALL, MUTED));
    let back = format!("Back to {}", top.server);
    let wide = (back.chars().count() as f32 * size * 0.56 + size * 2.0).min(room * 0.4);
    let back_at = Rect::new(left + room - wide, y, wide, round);
    draw.button("gameworld/back", back_at, None, &back, false, "top", "leave".into());
    let style = TextStyle { align: witty_scene::Align::Right, ..TextStyle::new(size, TEXT) };
    let at = Rect::new(back_at.x - size * 9.0, y + size * 0.45, size * 8.0, size * 1.3);
    draw.words("gameworld/clock", at, None, top.clock, style);

    let top_edge = y + round + 44.0;
    if let Some(page) = &mut world.open {
        draw.scene.id = NodeId::of(&format!("Games/{}", page.id));
        game::draw(&mut draw, page, viewport, left, room, top_edge);
        return draw.scene;
    }
    let view = Rect::new(0.0, top_edge, width, height - top_edge);
    draw.scene.scrollers.push(Scroller {
        id: NodeId::of(LIST),
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: size * 3.0,
        reversed: false,
        covers: (0.0, height * 4.0),
    });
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
        return draw.scene;
    }
    let home = world.home.as_ref().expect("said above");
    let console_name =
        |id: &str| home.consoles.iter().find(|c| c.id == id).map_or_else(|| id.to_uppercase(), |c| c.name.clone());

    // The one to go on with: what was played last, or else one to begin with.
    let first = home.played.first().or_else(|| home.new.first());
    if let Some(game) = first {
        let cover = Rect::new(left + 34.0, y + 30.0, 270.0, 378.0);
        let card = Rect::new(left, y, room, cover.h + 60.0);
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
        draw.words("gameworld/eyebrow", Rect::new(x, cover.y + 16.0, across, 46.0), list, eyebrow, TextStyle::new(SMALL, ACCENT).bold());
        draw.words("gameworld/title", Rect::new(x, cover.y + 74.0, across, 96.0), list, &game.title, TextStyle::new(72.0, TEXT).bold());
        let line = console_name(&game.console);
        draw.words("gameworld/line", Rect::new(x, cover.y + 182.0, across, 46.0), list, &line, TextStyle::new(SMALL, MUTED));
        let words = if game.saved { "Continue" } else { "Play" };
        let at = Rect::new(x, cover.y + 270.0, 290.0, 86.0);
        draw.button("gameworld/continue", at, list, words, true, "hero", format!("play/{}", game.id));
        let more = Rect::new(at.right() + 30.0, at.y, 250.0, at.h);
        draw.button("gameworld/details", more, list, "Details", false, "hero", format!("open/{}", game.id));
        let media = home.consoles.iter().find(|c| c.id == game.console).map_or("cart", |c| c.media.as_str());
        draw.machine("gameworld/hero-machine", machine, list, &game.console, media);
        y = card.bottom() + 40.0;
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
        let tile = ((room - gap * 5.0) / 6.0).min(viewport.size.height * 320.0 / 1080.0 / 1.4);
        let high = tile * 1.4;
        // Room above for a cover that lifts when it has the focus.
        let strip = Rect::new(0.0, *y + 66.0, width, high + 140.0);
        let content = left * 2.0 + games.len() as f32 * (tile + gap) - gap;
        let row = Some(draw.row(name, strip, content, across));
        for (at, game) in games.iter().enumerate() {
            let rect = Rect::new(left + at as f32 * (tile + gap), 16.0, tile, high);
            let key = format!("gameworld/{name}/{at}");
            draw.press(&key, rect, row, Paint::None, name, format!("open/{}", game.id), &game.title);
            draw.cartridge(&key, rect, row, game);
            let below = Rect::new(rect.x, rect.bottom() + 14.0, rect.w, 46.0);
            draw.words(&format!("{key}/title"), below, row, &game.title, TextStyle::new(SMALL, TEXT).bold());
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
            draw.card(&key, rect, row, Fill::Vertical(color.with_opacity(0.55), RAISED), 30.0);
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

    let content = y + height * 0.05;
    if let Some(list) = draw.scene.scrollers.first_mut() {
        world.offset = world.offset.clamp(0.0, (content - view.h).max(0.0));
        list.content = content;
        list.offset = world.offset;
    }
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
}
