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
pub fn read(
    game: &Value,
    check: &Value,
    saves: &Value,
    metadata: &Value,
    meta: &Value,
    console_name: Option<&str>,
) -> Option<Detail> {
    let item = super::game(game)?;
    let mut list: Vec<(i64, Save)> = saves
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|one| {
                    let slot = one["slot"].as_i64()?;
                    let name = text_of(&one["name"]).unwrap_or_else(|| {
                        if slot == 0 { "Where you left".to_owned() } else { format!("Save {slot}") }
                    });
                    let thumb = one["hasThumb"].as_bool() == Some(true);
                    Some((one["updatedAt"].as_i64().unwrap_or(0), Save { slot, name, thumb }))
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
        game: item,
    })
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
    let cover = Rect::new(left + size * 1.4, y + size * 1.4, size * 10.0, size * 14.0);
    let x = cover.right() + size * 2.0;
    let across = left + room - x - size;
    let mut line = vec![detail.console_name.clone()];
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
    draw.words("gameworld/title", Rect::new(x, cover.y, across, size * 2.8), list, &detail.game.title, title);
    draw.words(
        "gameworld/line",
        Rect::new(x, cover.y + size * 3.0, across, size * 1.4),
        list,
        &line.join(" · "),
        TextStyle::new(super::SMALL, MUTED),
    );
    // What is missing is said before Play.
    let lacks = consoles.iter().find(|c| c.id == detail.game.console).map_or("", |c| c.lacks);
    let advice = detail.missing.as_ref().and_then(|_| super::consoles::advice(lacks, admin));
    let (said, ink) = match (&detail.missing, &detail.notice) {
        (Some(_), _) if advice.is_some() => (format!("{lacks}. {}", advice.unwrap_or_default()), WARN),
        (Some(missing), _) => (format!("It can’t be played yet. {missing}"), WARN),
        (None, Some(notice)) => (notice.clone(), MUTED),
        (None, None) if detail.pc => {
            ("Runs on your PC and is sent to this TV. Use a game controller.".to_owned(), MUTED)
        }
        (None, None) => (
            "Runs on your server and is sent to this TV. Use a game controller: a remote has only arrows and OK."
                .to_owned(),
            MUTED,
        ),
    };
    let style = TextStyle::new(super::SMALL, ink).lines(2);
    draw.words("gameworld/state", Rect::new(x, cover.y + size * 4.8, across, size * 2.8), list, &said, style);

    let id = &detail.game.id;
    let row = cover.y + size * 8.2;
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
    draw.words(
        "gameworld/saves",
        Rect::new(left, y, room, size * 1.8),
        list,
        "Your saves",
        TextStyle::new(size * 1.25, TEXT).bold(),
    );
    y += size * 2.3;
    if detail.saves.is_empty() {
        let words = "Your place is kept when you leave the game. It shows here, and you can go on from it.";
        draw.words(
            "gameworld/no-saves",
            Rect::new(left, y, room, size * 2.8),
            list,
            words,
            TextStyle::new(super::SMALL, MUTED).lines(2),
        );
        y += size * 3.0;
    } else {
        let (wide, tall, gap) = (460.0, 320.0, 36.0);
        for (place, save) in detail.saves.iter().take(12).enumerate() {
            let rect = Rect::new(left + place as f32 * (wide + gap), y, wide, tall);
            let key = format!("gameworld/save/{place}");
            let paint = Paint::Box { fill: Fill::Solid(RAISED), radius: size * 0.6, border: Some((1.0, LINE)) };
            if detail.missing.is_none() {
                draw.press(&key, rect, list, paint, "saves", format!("save/{}", save.slot), &save.name);
            } else {
                draw.scene.push(&key, rect, list, paint);
            }
            if save.thumb {
                let url = format!("/api/v2/modules/{}/games/{id}/saves/{}/thumb", crate::games::pc::MODULE, save.slot);
                let paint = Paint::Image { url, fill: true, radius: size * 0.6, placeholder: RAISED };
                draw.scene.push(&format!("{key}/picture"), rect, list, paint);
            }
            let below = Rect::new(rect.x, rect.bottom() + size * 0.4, rect.w, size * 1.3);
            draw.words(&format!("{key}/name"), below, list, &save.name, TextStyle::new(super::SMALL, ACCENT).bold());
        }
        y += tall + size * 2.4;
    }
    let content = y + height * 0.05;
    if let Some(list) = draw.scene.scrollers.first_mut() {
        page.offset = page.offset.clamp(0.0, (content - view.h).max(0.0));
        list.content = content;
        list.offset = page.offset;
    }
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
}
