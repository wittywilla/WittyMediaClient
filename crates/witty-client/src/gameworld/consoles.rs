//! The world's consoles: each with its one plain state, and one console's own screen with its games and, where
//! something is lacking, what puts it right.

use serde_json::Value;
use witty_scene::{Fill, NodeId, Paint, Rect, Scene, TextStyle, Theme};
use witty_shell::Viewport;

use super::games::{count, four_across, grid, said};
use super::{ACCENT, Drawing, MUTED, RAISED, SMALL, TEXT, Top, WARN, World, hue, text_of};

/// What stands between a console and its games.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lack {
    #[default]
    Nothing,
    Core,
    Bios,
    Emulator,
    Gpu,
    Unplayable,
}

impl Lack {
    /// Empty when nothing is lacking.
    pub fn word(self) -> &'static str {
        match self {
            Self::Nothing => "",
            Self::Core => "One small download",
            Self::Bios => "Needs a file",
            Self::Emulator => "Needs setting up",
            Self::Gpu => "Needs a graphics card",
            Self::Unplayable => "Can't play here",
        }
    }

    /// As the module's pages tell it from what `/games/consoles` says of one.
    pub fn of(one: &Value) -> Self {
        let ready = one["ready"].as_bool() == Some(true);
        let installed = one["installed"].as_array().is_some_and(|cores| !cores.is_empty());
        let required = one["capabilities"]["media"]["bios"].as_str() == Some("required");
        match one["reason"].as_str() {
            _ if text_of(&one["biosMissing"]).is_some() || (!ready && required && installed) => Self::Bios,
            _ if ready => Self::Nothing,
            Some("gpu") => Self::Gpu,
            Some("emulator") => Self::Emulator,
            Some("unavailable") => Self::Unplayable,
            _ => Self::Core,
        }
    }
}

/// What a novice does about what a console lacks, on a game's page. `lacks` is [`Lack::word`].
pub(super) fn advice(lacks: &str, admin: bool) -> Option<&'static str> {
    let lack = [Lack::Core, Lack::Bios, Lack::Emulator, Lack::Gpu].into_iter().find(|lack| lack.word() == lacks)?;
    Some(match (lack, admin) {
        (Lack::Core, true) => "Press Set it up, then Get it.",
        (Lack::Core, false) => "Ask the person who looks after your server to get it.",
        (Lack::Bios, true) => {
            "It needs a file copied from a console you own. On your phone, open your server in the web browser, then WittyPlay’s settings."
        }
        (Lack::Emulator, true) => {
            "It needs an extra program, an emulator. On your phone, open your server in the web browser, then WittyPlay’s settings."
        }
        (Lack::Bios, false) => "The person who looks after your server has to add a file for this console.",
        (Lack::Emulator, false) => {
            "The person who looks after your server has to set up an extra program, an emulator."
        }
        _ => "The computer your server runs on needs a graphics card for this one. Nothing on this TV changes that.",
    })
}

/// A core the server can fetch for a console.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub license: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub short: String,
    pub games: u64,
    /// How its games come: `cart`, `pocket` or `disc`.
    pub media: String,
    pub launched: i64,
    pub lack: Lack,
    pub offer: Option<Offer>,
    pub bios_files: Vec<String>,
    pub message: String,
}

/// The core the module's pages would offer: the one it plays on, or else the balanced one, of those made for this server.
fn offer(one: &Value) -> Option<Offer> {
    let can: Vec<&Value> = one["cores"]
        .as_array()?
        .iter()
        .filter(|core| {
            let here = &one["coreSupport"][core["id"].as_str().unwrap_or_default()]["here"];
            here["build"].as_bool() != Some(false) && here["draws"].as_str() != Some("none")
        })
        .collect();
    let wanted = text_of(&one["playsOn"]).or_else(|| text_of(&one["defaultCore"]));
    let balanced = |core: &&&Value| {
        one["coreAbout"][core["id"].as_str().unwrap_or_default()]["strength"].as_str() == Some("balanced")
    };
    let core = can
        .iter()
        .find(|core| wanted.is_some() && text_of(&core["id"]) == wanted)
        .or_else(|| can.iter().find(balanced))
        .or_else(|| can.first())?;
    let id = text_of(&core["id"])?;
    Some(Offer {
        name: text_of(&core["name"]).unwrap_or_else(|| id.clone()),
        license: text_of(&core["license"]).unwrap_or_default(),
        id,
    })
}

fn machine(one: &Value) -> Option<Machine> {
    let id = text_of(&one["id"])?;
    let bios_files = match text_of(&one["biosMissing"]) {
        Some(file) => vec![file],
        None => one["bios"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|bios| bios["required"].as_bool() == Some(true))
            .filter_map(|bios| text_of(&bios["file"]))
            .collect(),
    };
    Some(Machine {
        name: text_of(&one["name"]).unwrap_or_else(|| id.clone()),
        short: text_of(&one["short"]).unwrap_or_else(|| id.to_uppercase()),
        games: one["totalGames"].as_u64().unwrap_or(0),
        media: text_of(&one["media"]).unwrap_or_else(|| "cart".to_owned()),
        launched: one["launched"].as_i64().unwrap_or(0),
        lack: Lack::of(one),
        offer: offer(one),
        bios_files,
        message: text_of(&one["message"]).unwrap_or_default(),
        id,
    })
}

/// Reads all of `/games/consoles`: those with games first, each part from the oldest to the newest.
pub fn read(answer: &Value) -> Vec<Machine> {
    let mut all: Vec<Machine> = answer.as_array().into_iter().flatten().filter_map(machine).collect();
    all.sort_by_key(|m| (m.games == 0, if m.launched > 0 { m.launched } else { i64::MAX }));
    all
}

/// What is said of a console that lacks something, and whether the one button here puts it right.
fn explain(machine: &Machine, admin: bool) -> (String, Option<&Offer>) {
    let other = "The person who looks after this server has to";
    let words = match machine.lack {
        Lack::Nothing => String::new(),
        Lack::Core if !admin => "Ask the person who looks after this server to get it.".to_owned(),
        Lack::Core => match &machine.offer {
            Some(offer) => {
                let license = if offer.license.is_empty() { String::new() } else { format!(", under the {} license", offer.license) };
                let words = format!(
                    "Its games need one small free program on your server before they play: {}{license}. Press Get it.",
                    offer.name
                );
                return (words, Some(offer));
            }
            None => "Nothing that plays it is made for this server's system.".into(),
        },
        Lack::Bios => {
            let files = if machine.bios_files.is_empty() { String::new() } else { format!(": {}", machine.bios_files.join(", ")) };
            if admin {
                format!("Its games need a file copied from a console you own{files}. This TV can't add it: on your phone, open your server in the web browser, then WittyPlay's settings.")
            } else {
                format!("Its games need a file from the console itself{files}. {other} add it.")
            }
        }
        Lack::Emulator if admin => "Its games need an extra program, an emulator. This TV can't set it up: on your phone, open your server in the web browser, then WittyPlay's settings.".into(),
        Lack::Emulator => format!("{other} set up an emulator for it first."),
        Lack::Gpu => "Its games need a graphics card, and the computer your server runs on has none it can use. Nothing on this TV changes that.".into(),
        Lack::Unplayable if !machine.message.is_empty() => machine.message.clone(),
        Lack::Unplayable => "It can't be played on this server.".into(),
    };
    (words, None)
}

fn tile(draw: &mut Drawing, machine: &Machine, rect: Rect) -> String {
    let size = draw.size;
    let key = format!("gameworld/machine/{}", machine.id);
    let color = hue(&machine.id);
    let fill = Paint::Box { fill: Fill::Vertical(color.with_opacity(0.55), RAISED), radius: size, border: None };
    let state = if machine.lack == Lack::Nothing { "Ready" } else { machine.lack.word() };
    let many = if machine.games == 0 { "No games yet".to_owned() } else { count(machine.games as usize, "game") };
    let said = format!("{}, {many}, {state}", machine.name);
    draw.press(&key, rect, Some(0), fill, "machines", format!("console/{}", machine.id), &said);
    draw.machine(
        &key,
        Rect::new(rect.x + 20.0, rect.y + 16.0, rect.w - 40.0, 210.0),
        Some(0),
        &machine.id,
        &machine.media,
    );
    let (x, across) = (rect.x + 28.0, rect.w - 40.0);
    let line = |y: f32, high: f32| Rect::new(x, rect.y + y, across, high);
    draw.words(&format!("{key}/short"), line(232.0, 58.0), Some(0), &machine.short, TextStyle::new(46.0, TEXT).bold());
    draw.words(&format!("{key}/games"), line(294.0, 46.0), Some(0), &many, TextStyle::new(SMALL, MUTED));
    let ink = if machine.lack == Lack::Nothing { ACCENT } else { WARN };
    draw.words(&format!("{key}/state"), line(346.0, 46.0), Some(0), state, TextStyle::new(SMALL, ink).bold());
    key
}

/// Draws all the consoles.
pub(super) fn scene(
    world: &mut World,
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &dyn Fn(&str, i32) -> Option<String>,
) -> Scene {
    let waiting = world.machines.is_none();
    let id = if waiting { "Games/consoles/waiting" } else { "Games/consoles" };
    let (mut draw, place) = super::page(viewport, theme, top, picture, "Consoles", id, &world.view);
    let view = place.view;
    let size = draw.size;
    draw.scroller(view, size * 3.0);
    let (left, room, mut y) = (place.left, place.room, 4.0);
    draw.words(
        "gameworld/head",
        Rect::new(left, y, room, 62.0),
        Some(0),
        "Consoles",
        TextStyle::new(46.0, TEXT).bold(),
    );
    y += 80.0;
    let mut first = None;
    match world.machines.as_deref() {
        None => {
            let words = world.machines_problem.as_deref().unwrap_or("Looking at your consoles…");
            y = said(&mut draw, left, room, y, words, world.machines_problem.is_some());
            if world.machines_problem.is_some() {
                first = Some("gameworld/again".to_owned());
            }
        }
        Some(machines) => {
            let (high, gap, columns) = (410.0, 36.0, 4);
            let wide = four_across(room, gap);
            let start = left;
            let mine = machines.iter().take_while(|m| m.games > 0).count();
            let (mine, rest) = machines.split_at(mine);
            // Those without games wait behind a button, unless there is nothing else.
            let shown = if world.show_rest || mine.is_empty() { rest } else { &[] };
            for (part, title) in [(mine, ""), (shown, "Also played here, when you have games for them")] {
                if part.is_empty() {
                    continue;
                }
                if !title.is_empty() {
                    let at = Rect::new(start, y + size * 0.6, room, size * 1.8);
                    draw.words("gameworld/more", at, Some(0), title, TextStyle::new(size * 1.4, TEXT).bold());
                    y += size * 3.2;
                }
                for (at, machine) in part.iter().enumerate() {
                    let rect = Rect::new(
                        start + (at % columns) as f32 * (wide + gap),
                        y + (at / columns) as f32 * (high + gap),
                        wide,
                        high,
                    );
                    let key = tile(&mut draw, machine, rect);
                    first.get_or_insert(key);
                }
                y += part.len().div_ceil(columns) as f32 * (high + gap);
            }
            if shown.is_empty() && !rest.is_empty() {
                let words = format!("Show {} without games", count(rest.len(), "console"));
                let at = Rect::new(left + room / 2.0 - size * 12.0, y + size * 0.4, size * 24.0, size * 2.6);
                draw.button("gameworld/rest", at, Some(0), &words, false, "rest", "rest".into());
                y = at.bottom() + size;
            }
        }
    }
    draw.scene.default_focus = Some(NodeId::of(&first.unwrap_or_else(|| "gameworld/tab/consoles".into())));
    draw.finish(y, view, &mut world.machines_offset);
    draw.scene
}

/// Draws one console: what it is, what it lacks, and its games.
pub(super) fn one(
    world: &mut World,
    console: &str,
    viewport: &Viewport,
    theme: &Theme,
    top: &Top,
    picture: &dyn Fn(&str, i32) -> Option<String>,
) -> Scene {
    let machine = world.machines.as_deref().and_then(|all| all.iter().find(|m| m.id == console)).cloned();
    let waiting = machine.is_none() || (machine.as_ref().is_some_and(|m| m.games > 0) && world.one.items.is_none());
    let id = format!("Games/console/{console}{}", if waiting { "/waiting" } else { "" });
    let title = machine.as_ref().map_or("Console", |m| m.name.as_str()).to_owned();
    let (mut draw, place) = super::page(viewport, theme, top, picture, &title, &id, &world.view);
    draw.media = world.machines.iter().flatten().map(|m| (m.id.clone(), m.media.clone())).collect();
    let view = place.view;
    let size = draw.size;
    let small = SMALL;
    draw.scroller(view, size * 3.5);
    let (left, room, mut y) = (place.left, place.room, 4.0);
    let Some(machine) = machine else {
        let problem = world.machines_problem.as_deref();
        let words = match (&world.machines, problem) {
            (Some(_), _) => "That console isn't here.",
            (None, Some(problem)) => problem,
            (None, None) => "Looking at your consoles…",
        };
        let end = said(&mut draw, left, room, y, words, problem.is_some());
        draw.scene.default_focus = Some(NodeId::of("gameworld/tab/consoles"));
        draw.finish(end, view, &mut world.one.offset);
        return draw.scene;
    };
    draw.words(
        "gameworld/head",
        Rect::new(left, y, size * 24.0, 62.0),
        Some(0),
        &machine.name,
        TextStyle::new(46.0, TEXT).bold(),
    );
    let many = if machine.games == 0 { "No games yet".to_owned() } else { count(machine.games as usize, "game") };
    let ready = machine.lack == Lack::Nothing;
    let line = if ready { format!("Ready · {many}") } else { many };
    let ink = if ready { ACCENT } else { MUTED };
    draw.words(
        "gameworld/line",
        Rect::new(left + machine.name.chars().count() as f32 * 46.0 * 0.58 + 40.0, y + 14.0, size * 16.0, 44.0),
        Some(0),
        &line,
        TextStyle::new(SMALL, ink),
    );
    y += 80.0;

    let mut first = None;
    if !ready {
        let installing = world.installing.as_deref() == Some(machine.id.as_str());
        let failed = world.failed.as_ref().filter(|(id, _)| *id == machine.id).map(|(_, words)| words.as_str());
        let (words, offer) = explain(&machine, top.admin);
        let button = offer.filter(|_| !installing);
        let high = size * if button.is_some() { 11.4 } else { 7.6 };
        let card = Rect::new(left, y, room.min(size * 60.0), high);
        draw.card("gameworld/fix", card, Some(0), Fill::Solid(RAISED), size);
        let (x, across) = (card.x + size, card.w - size * 2.0);
        let head = if failed.is_some() { "That didn't work" } else { machine.lack.word() };
        draw.words(
            "gameworld/lack",
            Rect::new(x, y + size * 0.7, across, size * 1.6),
            Some(0),
            head,
            TextStyle::new(size * 1.4, WARN).bold(),
        );
        let words = match offer {
            Some(offer) if installing => format!("Getting {}. This can take a few minutes.", offer.name),
            _ => failed.map_or(words, str::to_owned),
        };
        let at = Rect::new(x, y + size * 3.0, across, small * 4.2);
        draw.words("gameworld/why", at, Some(0), &words, TextStyle::new(small, TEXT).lines(3));
        if button.is_some() {
            let words = if failed.is_some() { "Try again" } else { "Get it" };
            let at = Rect::new(x, card.bottom() - size * 3.4, size * 12.0, size * 2.6);
            draw.button("gameworld/install", at, Some(0), words, true, "hero", format!("install/{}", machine.id));
            first = Some("gameworld/install".to_owned());
        }
        y = card.bottom() + size * 1.4;
    }
    if machine.games == 0 {
        let words = if top.admin {
            format!(
                "Put {} games of your own in your games folder. They are here after the next look through it. Add only games you own or that are free to share.",
                machine.short
            )
        } else {
            "Games are here once the person who looks after this server adds some.".to_owned()
        };
        y = said(&mut draw, left, room, y, &words, false);
    } else {
        let consoles = world.home.as_ref().map_or(&[][..], |home| &home.consoles);
        // Its own screen says what is lacking once, so no game is marked and there are no kinds to choose.
        let consoles: Vec<_> = consoles.iter().filter(|c| c.id != machine.id).cloned().collect();
        let (end, game) = grid(&mut draw, &world.one, (&consoles, &[]), (left, room, y), view);
        y = end;
        first = first.or(game).or_else(|| Some("gameworld/favorites".into()));
    }
    draw.scene.default_focus = Some(NodeId::of(&first.unwrap_or_else(|| "gameworld/tab/consoles".into())));
    draw.finish(y, view, &mut world.one.offset);
    draw.scene
}
