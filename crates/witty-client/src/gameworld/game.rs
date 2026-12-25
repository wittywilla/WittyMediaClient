//! One game's page in the world: play it or go on from a save, and what is missing said before Play.
//!
//! Every game runs on the server, which sends this device its picture and sound: a television runs none itself.

use serde_json::Value;
use witty_scene::{Access, Axis, Fill, NodeId, Paint, Rect, Role, Scroller, TextStyle};
use witty_shell::Viewport;

use super::{ACCENT, Drawing, Game, LINE, MUTED, RAISED, TEXT, WARN, hue, text_of};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    pub slot: i64,
    pub name: String,
    pub thumb: bool,
    /// When it was made.
    pub at: i64,
}

/// A file from a console itself that its games need, or that is here already.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bios {
    pub file: String,
    pub about: String,
    pub found: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub game: Game,
    pub console_name: String,
    pub about: String,
    pub players: u64,
    pub favorite: bool,
    /// It is a game on the person's own PC.
    pub pc: bool,
    /// Why it can't be played, where it can't.
    pub missing: Option<String>,
    /// A caveat the server has about playing it.
    pub notice: Option<String>,
    /// Newest first.
    pub saves: Vec<Save>,
    /// How long it has been played, in seconds.
    pub played: i64,
    /// The core that plays it on the server, and its license.
    pub core: Option<(String, String)>,
    pub graphics_card: bool,
    /// Where the console lacks a file: those needed and found, and the folder they go in.
    pub bios: Vec<Bios>,
    pub bios_folder: String,
    /// Who to thank for what is known of it, a line each.
    pub credits: Vec<String>,
}

/// What the page stands on while it is open.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub id: String,
    pub detail: Option<Detail>,
    pub problem: Option<String>,
    pub offset: f32,
}

impl Page {
    pub fn of(id: &str) -> Self {
        Self { id: id.to_owned(), ..Self::default() }
    }
}

/// Reads what `/games/{id}` and the calls beside it answered. Anything but the game itself may be `null`.
pub fn read(game: &Value, check: &Value, saves: &Value, metadata: &Value, meta: &Value, console_name: Option<&str>) -> Option<Detail> {
    let item = super::game(game)?;
    let mut list: Vec<(i64, Save)> = saves
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|one| {
                    let slot = one["slot"].as_i64()?;
                    let name = text_of(&one["name"])
                        .unwrap_or_else(|| if slot == 0 { "Where you left".to_owned() } else { format!("Save {slot}") });
                    let thumb = one["hasThumb"].as_bool() == Some(true);
                    let at = one["updatedAt"].as_i64().unwrap_or(0);
                    Some((at, Save { slot, name, thumb, at }))
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let missing = (check["ready"].as_bool() == Some(false))
        .then(|| text_of(&check["message"]).unwrap_or_else(|| "The server did not say what is missing.".to_owned()));
    Some(Detail {
        console_name: console_name.map_or_else(|| item.console.to_uppercase(), str::to_owned),
        about: text_of(&game["overview"]).unwrap_or_default(),
        players: metadata["players"].as_u64().unwrap_or(0),
        favorite: meta["favourite"].as_bool().or_else(|| game["favourite"].as_bool()).unwrap_or(false),
        pc: game["pc"].is_object(),
        missing,
        notice: text_of(&check["notice"]),
        saves: list.into_iter().map(|(_, save)| save).collect(),
        played: meta["seconds"].as_i64().unwrap_or(0),
        core: text_of(&check["core"]["name"]).map(|name| (name, text_of(&check["core"]["license"]).unwrap_or_default())),
        graphics_card: check["needsGpu"].as_bool() == Some(true),
        bios: if check["reason"] == "bios" { bios(&check["bios"]) } else { Vec::new() },
        bios_folder: text_of(&check["biosFolder"]).unwrap_or_else(|| "BIOS".to_owned()),
        credits: credits(&metadata["credits"]),
        game: item,
    })
}

fn bios(all: &Value) -> Vec<Bios> {
    let shown = |one: &&Value| one["required"].as_bool() == Some(true) || one["found"].as_bool() == Some(true);
    all.as_array()
        .into_iter()
        .flatten()
        .filter(shown)
        .filter_map(|one| {
            let found = one["found"].as_bool() == Some(true);
            Some(Bios { file: text_of(&one["file"])?, about: text_of(&one["for"]).unwrap_or_default(), found })
        })
        .collect()
}

fn credits(all: &Value) -> Vec<String> {
    let line = |one: &Value| {
        let first = text_of(&one["text"]).or_else(|| text_of(&one["name"]));
        let parts: Vec<String> = [first, text_of(&one["site"]), text_of(&one["license"])].into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    };
    all.as_array().into_iter().flatten().filter_map(line).collect()
}

fn era_name(era: &str) -> Option<&'static str> {
    Some(match era {
        "first" => "The first consoles",
        "8-bit" => "8-bit",
        "16-bit" => "16-bit",
        "early-3d" => "Early 3D",
        "disc" => "Disc era",
        "pocket" => "Pocket",
        _ => return None,
    })
}

/// A time played as people say it.
fn played_words(seconds: i64) -> String {
    let (hours, minutes) = (seconds / 3600, (seconds % 3600 + 30) / 60);
    if hours > 0 { format!("{hours} h {minutes} min played") } else { format!("{} min played", minutes.max(1)) }
}

/// Draws the page under the top bar, from `top` down. `left` and `room` are the column it stands in.
pub(super) fn draw(
    draw: &mut Drawing,
    page: &mut Page,
    (consoles, admin): (&[super::Console], bool),
    viewport: &Viewport,
    (left, room): (f32, f32),
    view: Rect,
) {
    let size = draw.size;
    let (width, height) = viewport.size;
    let Some(detail) = &page.detail else {
        let words = page.problem.clone().unwrap_or_else(|| "Opening the game…".to_owned());
        let role = if page.problem.is_some() { Role::Alert } else { Role::Status };
        let style = TextStyle::new(size * 1.1, TEXT).centered().lines(3);
        let at = Rect::new(left, height * 0.42, room, size * 5.0);
        draw.scene.push("gameworld/words", at, None, Paint::Text { text: words.clone(), style }).access =
            Some(Access::new(role, &words));
        let at = Rect::new(width / 2.0 - size * 5.0, at.bottom() + size, size * 10.0, size * 2.4);
        let (words, part) = if page.problem.is_some() { ("Try again", "again") } else { ("Back", "up") };
        draw.button("gameworld/page-back", at, None, words, true, "hero", part.into());
        return;
    };
    draw.scene.scrollers.push(Scroller {
        id: NodeId::of("gameworld/page"),
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content: 0.0,
        offset: 0.0,
        margin: size * 3.0,
        reversed: false,
        covers: (0.0, height * 4.0),
    });
    let list = Some(0);
    // Places inside the scrolling part are counted from its own top.
    let y = 4.0;
    let cover = Rect::new(left + size * 1.4, y + size * 1.4, size * 10.0, size * 15.0);
    let x = cover.right() + size * 2.0;
    let across = left + room - x - size;
    let console = consoles.iter().find(|c| c.id == detail.game.console);
    let mut eyebrow = vec![detail.console_name.as_str()];
    eyebrow.extend(console.and_then(|c| era_name(&c.era)));
    let mut line = Vec::new();
    line.extend(detail.game.year.map(|year| year.to_string()));
    match detail.players {
        0 => {}
        1 => line.push("1 player".to_owned()),
        many => line.push(format!("1 to {many} players")),
    }
    let card = Rect::new(left, y, room, cover.h + size * 2.8);
    let fill = Fill::Horizontal(hue(&detail.game.console).with_opacity(0.45), RAISED.with_opacity(0.6));
    draw.card("gameworld/detail", card, list, fill, size * 1.2);
    draw.cartridge("gameworld/detail", cover, list, &detail.game);
    let title = TextStyle::new(size * 2.0, TEXT).bold();
    let style = TextStyle::new(super::SMALL, ACCENT).bold();
    draw.words("gameworld/console-of", Rect::new(x, cover.y, across, size * 1.4), list, &eyebrow.join(" · "), style);
    draw.words("gameworld/title", Rect::new(x, cover.y + size * 1.5, across, size * 2.8), list, &detail.game.title, title);
    draw.words("gameworld/line", Rect::new(x, cover.y + size * 4.4, across, size * 1.4), list, &line.join(" · "), TextStyle::new(super::SMALL, MUTED));
    // What is missing is said before Play.
    let lacks = console.map_or("", |c| c.lacks);
    let advice = detail.missing.as_ref().and_then(|_| super::consoles::advice(lacks, admin));
    let (said, ink) = match (&detail.missing, &detail.notice) {
        (Some(_), _) if advice.is_some() => (format!("{lacks}. {}", advice.unwrap_or_default()), WARN),
        (Some(missing), _) => (format!("It can’t be played yet. {missing}"), WARN),
        (None, Some(notice)) => (notice.clone(), MUTED),
        (None, None) if detail.pc => ("Runs on your PC and is sent to this TV. Use a game controller.".to_owned(), MUTED),
        (None, None) => {
            ("Runs on your server and is sent to this TV. Use a game controller: a remote has only arrows and OK.".to_owned(), MUTED)
        }
    };
    let style = TextStyle::new(super::SMALL, ink).lines(2);
    draw.words("gameworld/state", Rect::new(x, cover.y + size * 6.0, across, size * 2.8), list, &said, style);

    let id = &detail.game.id;
    let row = cover.y + size * 9.3;
    let high = size * 2.4;
    let mut at = x;
    let mut button = |draw: &mut Drawing, key: &str, words: &str, main: bool, part: String| {
        let wide = words.chars().count() as f32 * super::SMALL * 0.6 + size * 2.4;
        draw.button(key, Rect::new(at, row, wide, high), list, words, main, "hero", part);
        at += wide + size;
    };
    if detail.missing.is_none() {
        let going_on = !detail.saves.is_empty();
        button(draw, "gameworld/play", if going_on { "Continue" } else { "Play" }, true, format!("play/{id}"));
        if going_on {
            button(draw, "gameworld/fresh", "From the start", false, format!("fresh/{id}"));
        }
    }
    let set_up = detail.missing.is_some() && admin && lacks == super::consoles::Lack::Core.word();
    if set_up {
        button(draw, "gameworld/set-it-up", "Set it up", true, format!("console/{}", detail.game.console));
    }
    let heart = if detail.favorite { "Take out of favorites" } else { "Add to favorites" };
    button(draw, "gameworld/heart", heart, detail.missing.is_some() && !set_up, "favorite".to_owned());
    let style = TextStyle::new(super::SMALL, TEXT).lines(3);
    draw.words("gameworld/about", Rect::new(x, row + high + size, across, size * 4.2), list, &detail.about, style);

    let mut y = card.bottom() + size * 1.4;
    if !detail.bios.is_empty() && detail.missing.is_some() {
        y = files(draw, detail, (left, room, y));
    }
    // The place the game keeps by itself has a card of its own.
    let left_off = detail.saves.iter().find(|save| save.slot == 0).filter(|_| detail.missing.is_none());
    if let Some(save) = left_off {
        y = where_left(draw, detail, save, (left, room, y));
    }
    let saves: Vec<&Save> = detail.saves.iter().filter(|save| left_off.is_none() || save.slot != 0).collect();
    if left_off.is_none() || !saves.is_empty() {
        draw.words("gameworld/saves", Rect::new(left, y, room, size * 1.8), list, "Your saves", TextStyle::new(size * 1.25, TEXT).bold());
        y += size * 2.3;
    }
    if detail.saves.is_empty() {
        let words = "Your place is kept when you leave the game. It shows here, and you can go on from it.";
        draw.words("gameworld/no-saves", Rect::new(left, y, room, size * 2.8), list, words, TextStyle::new(super::SMALL, MUTED).lines(2));
        y += size * 3.0;
    } else if !saves.is_empty() {
        let (wide, tall, gap) = (460.0, 320.0, 36.0);
        for (place, save) in saves.into_iter().take(12).enumerate() {
            let rect = Rect::new(left + place as f32 * (wide + gap), y, wide, tall);
            let key = format!("gameworld/save/{place}");
            let paint = Paint::Box { fill: Fill::Solid(RAISED), radius: size * 0.6, border: Some((1.0, LINE)) };
            if detail.missing.is_none() {
                draw.press(&key, rect, list, paint, "saves", format!("save/{}", save.slot), &save.name);
            } else {
                draw.scene.push(&key, rect, list, paint);
            }
            if save.thumb {
                let url = format!("/api/v2/modules/{}/games/{id}/saves/{}/thumb", super::MODULE, save.slot);
                let paint = Paint::Image { url, fill: true, radius: size * 0.6, placeholder: RAISED };
                draw.scene.push(&format!("{key}/picture"), rect, list, paint);
            }
            let below = Rect::new(rect.x, rect.bottom() + size * 0.4, rect.w, size * 1.3);
            draw.words(&format!("{key}/name"), below, list, &save.name, TextStyle::new(super::SMALL, ACCENT).bold());
        }
        y += tall + size * 2.4;
    }
    if !detail.pc {
        y = how_to_play(draw, detail, console, (left, room, y));
    }
    if !detail.credits.is_empty() {
        let line = size * 1.3;
        let card = Rect::new(left, y, room, detail.credits.len() as f32 * line + size * 1.2);
        draw.stop("gameworld/credits", card, list, Fill::Solid(RAISED.with_opacity(0.6)), size, &detail.credits.join(". "));
        for (at, credit) in detail.credits.iter().enumerate() {
            let rect = Rect::new(left + size, y + size * 0.6 + at as f32 * line, room - size * 2.0, line);
            let style = TextStyle::new(super::SMALL, MUTED);
            draw.words(&format!("gameworld/credit/{at}"), rect, list, credit, style);
        }
        y = card.bottom() + size;
    }
    let content = y + height * 0.05;
    if let Some(list) = draw.scene.scrollers.first_mut() {
        page.offset = page.offset.clamp(0.0, (content - view.h).max(0.0));
        list.content = content;
        list.offset = page.offset;
    }
}

/// The files a console lacks and has, the folder they go in, and another look. Returns where it ends.
fn files(draw: &mut Drawing, detail: &Detail, (left, room, y): (f32, f32, f32)) -> f32 {
    let size = draw.size;
    let list = Some(0);
    let line = size * 1.5;
    let shown = detail.bios.len().min(8);
    let card = Rect::new(left, y, room, shown as f32 * line + size * 10.0);
    draw.card("gameworld/files", card, list, Fill::Solid(RAISED), size);
    let (x, across) = (left + size, room - size * 2.0);
    let style = TextStyle::new(size * 1.25, WARN).bold();
    draw.words("gameworld/files-head", Rect::new(x, y + size * 0.7, across, size * 1.8), list, "Files it needs", style);
    let folder = format!("From a console you own. Put each in a folder named {} inside your {} games folder.", detail.bios_folder, detail.console_name);
    let at = Rect::new(x, y + size * 2.8, across, size * 2.8);
    draw.words("gameworld/folder", at, list, &folder, TextStyle::new(super::SMALL, TEXT).lines(2));
    let mut y = at.bottom() + size * 0.4;
    for (at, bios) in detail.bios.iter().take(shown).enumerate() {
        let (mark, state, ink) = if bios.found { ("✓", "found", ACCENT) } else { ("○", "needed", WARN) };
        let about = if bios.about.is_empty() { String::new() } else { format!(" · {}", bios.about) };
        let words = format!("{mark} {} · {state}{about}", bios.file);
        draw.words(&format!("gameworld/file/{at}"), Rect::new(x, y, across, line), list, &words, TextStyle::new(super::SMALL, ink));
        y += line;
    }
    let button = Rect::new(x, y + size * 0.6, size * 10.0, size * 2.4);
    draw.button("gameworld/look-again", button, list, "Try again", false, "hero", "again".into());
    card.bottom() + size * 1.4
}

/// The place the game was left at: its picture, when, and how long it has been played.
fn where_left(draw: &mut Drawing, detail: &Detail, save: &Save, (left, room, y): (f32, f32, f32)) -> f32 {
    let size = draw.size;
    let list = Some(0);
    let card = Rect::new(left, y, room.min(size * 44.0), size * 8.4);
    let paint = Paint::Box { fill: Fill::Solid(RAISED), radius: size, border: Some((1.0, LINE)) };
    let ago = crate::games::menu::ago(save.at, crate::games::menu::now());
    let played = (detail.played > 60).then(|| played_words(detail.played));
    let said: Vec<&str> = ["Where you left off", &ago].into_iter().chain(played.as_deref()).filter(|words| !words.is_empty()).collect();
    draw.press("gameworld/left-off", card, list, paint, "saves", format!("save/{}", save.slot), &said.join(", "));
    let picture = Rect::new(card.x + size * 0.7, card.y + size * 0.7, size * 9.3, size * 7.0);
    draw.scene.push("gameworld/left-off/ground", picture, list, Paint::Box { fill: Fill::Solid(LINE), radius: size * 0.5, border: None });
    if save.thumb {
        let url = format!("/api/v2/modules/{}/games/{}/saves/{}/thumb", super::MODULE, detail.game.id, save.slot);
        let paint = Paint::Image { url, fill: true, radius: size * 0.5, placeholder: RAISED };
        draw.scene.push("gameworld/left-off/picture", picture, list, paint);
    }
    let x = picture.right() + size;
    let across = card.right() - x - size;
    let mut y_at = card.y + size * 1.4;
    for (at, words) in said.iter().enumerate() {
        let style = if at == 0 { TextStyle::new(super::SMALL, TEXT).bold() } else { TextStyle::new(super::SMALL, MUTED) };
        let paint = Paint::Text { text: (*words).to_owned(), style };
        draw.scene.push(&format!("gameworld/left-off/{at}"), Rect::new(x, y_at, across, size * 1.6), list, paint);
        y_at += size * 1.9;
    }
    card.bottom() + size * 1.4
}

/// Whether it is ready, what plays it, what to hold and how many can. Returns where it ends.
fn how_to_play(draw: &mut Drawing, detail: &Detail, console: Option<&super::Console>, (left, room, y): (f32, f32, f32)) -> f32 {
    let size = draw.size;
    let list = Some(0);
    let mut lines: Vec<(String, super::Rgba)> = Vec::new();
    match &detail.missing {
        None => lines.push(("✓ Ready on your server. It runs there and is sent to this TV.".into(), TEXT)),
        Some(missing) => lines.push((format!("○ It can’t be played yet. {missing}"), WARN)),
    }
    if let Some((name, license)) = &detail.core {
        let license = if license.is_empty() { "not known" } else { license };
        lines.push((format!("✓ {name}: the core that plays it, on the server. License: {license}."), TEXT));
    }
    if detail.graphics_card {
        lines.push(("✓ Uses the server’s graphics card.".into(), TEXT));
    }
    let chips = console.map_or(&[][..], |c| &c.pad);
    let mut note = "Use a game controller: a remote has only arrows and OK. Hold Start, or press Back on the remote, for the game menu.".to_owned();
    if console.is_some_and(|c| c.pointer) {
        note.push_str(" Its touch screen can’t be reached from a TV.");
    }
    lines.push((note, MUTED));
    match detail.players {
        0 => {}
        1 => lines.push(("Multiplayer: this game is for one player.".into(), MUTED.with_opacity(0.6))),
        many => lines.push((format!("Multiplayer: up to {many} players. Others join from the game menu."), TEXT)),
    }

    let top = y;
    let (x, across) = (left + size, room - size * 2.0);
    // Chips go on to the next line where one is full.
    let mut places = Vec::new();
    let (mut at_x, mut chip_rows) = (0.0, 0);
    for label in chips {
        let wide = label.chars().count() as f32 * super::SMALL * 0.6 + size * 1.6;
        if chip_rows == 0 || at_x + wide > across {
            (at_x, chip_rows) = (0.0, chip_rows + 1);
        }
        places.push((at_x, chip_rows - 1, wide));
        at_x += wide + size * 0.5;
    }
    let (line, chip) = (size * 2.8, size * 2.2);
    let high = size * 3.4 + lines.len() as f32 * line + chip_rows as f32 * chip;
    let said: Vec<&str> = lines.iter().map(|(words, _)| words.as_str()).collect();
    let said = format!("How you play it. {} Controls: {}", said.join(" "), chips.join(", "));
    let card = Rect::new(left, top, room, high);
    draw.stop("gameworld/how", card, list, Fill::Solid(RAISED), size, &said);
    let style = TextStyle::new(size * 1.25, TEXT).bold();
    draw.words("gameworld/how-head", Rect::new(x, top + size * 0.7, across, size * 1.8), list, "How you play it", style);
    let mut y = top + size * 3.0;
    for (at, (words, ink)) in lines.iter().enumerate() {
        let style = TextStyle::new(super::SMALL, *ink).lines(2);
        draw.words(&format!("gameworld/how/{at}"), Rect::new(x, y, across, line), list, words, style);
        y += line;
    }
    for (at, (label, (at_x, row, wide))) in chips.iter().zip(places).enumerate() {
        let rect = Rect::new(x + at_x, y + row as f32 * chip, wide, chip - size * 0.4);
        let paint = Paint::Box { fill: Fill::Solid(LINE), radius: rect.h / 2.0, border: None };
        draw.scene.push(&format!("gameworld/control/{at}"), rect, list, paint);
        let style = TextStyle::new(super::SMALL, TEXT).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (rect.h - super::SMALL * 1.3) / 2.0, rect.w, super::SMALL * 1.3);
        draw.scene.push(&format!("gameworld/control/{at}/words"), inside, list, Paint::Text { text: label.clone(), style });
    }
    card.bottom() + size * 1.4
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_games_page_says_what_is_missing_and_lists_saves_newest_first() {
        let game = json!({ "id": 7, "title": "Harbor Run", "console": "gba" });
        let check = json!({ "ready": false, "message": "This console needs a core." });
        let saves = json!([{ "slot": 1, "updatedAt": 5 }, { "slot": 0, "updatedAt": 9, "hasThumb": true }]);
        let detail = read(&game, &check, &saves, &Value::Null, &Value::Null, Some("Handheld")).expect("a game");
        assert_eq!(detail.missing.as_deref(), Some("This console needs a core."));
        let slots: Vec<_> = detail.saves.iter().map(|save| (save.slot, save.name.as_str())).collect();
        assert_eq!(slots, [(0, "Where you left"), (1, "Save 1")]);
        assert_eq!(detail.console_name, "Handheld");
    }

    #[test]
    fn a_games_page_takes_the_files_core_time_and_credits() {
        let game = json!({ "id": 7, "title": "Harbor Run", "console": "gba" });
        let check = json!({ "ready": false, "reason": "bios", "biosFolder": "BIOS", "core": { "name": "Core", "license": "GPL-2.0" },
            "bios": [{ "file": "boot.bin", "required": true, "found": false }, { "file": "extra.bin", "required": false, "found": false }] });
        let metadata = json!({ "credits": [{ "name": "A source", "text": "", "site": "example.org", "license": "CC0" }] });
        let detail = read(&game, &check, &Value::Null, &metadata, &json!({ "seconds": 7500 }), None).expect("a game");
        assert_eq!(detail.bios, [Bios { file: "boot.bin".into(), about: String::new(), found: false }]);
        assert_eq!(detail.core, Some(("Core".into(), "GPL-2.0".into())));
        assert_eq!(detail.credits, ["A source · example.org · CC0"]);
        assert_eq!(played_words(detail.played), "2 h 5 min played");
    }
}
