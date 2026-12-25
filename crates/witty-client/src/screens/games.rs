//! The game's own screen: the picture, the pad that is drawn for fingers, the menu over it, and what is said while it
//! starts or when it doesn't.

use std::sync::OnceLock;

use super::*;
use crate::games::menu::Sheet;
use crate::games::play::{Editing, Game, Stage};
use crate::games::wire::{Control, Layout, Values};
use crate::games::{keys, touch};

pub const MENU: &str = "game/menu";
/// Puts the touch controls away; the menu brings them back.
pub const HIDE_TOUCH: &str = "game/hide-touch";
/// OK on a TV's remote while a game plays.
pub const OK: &str = "game/ok";
pub const AGAIN: &str = "game/again";
pub const DEFAULTS: &str = "game/defaults";
pub const LEAVE: &str = "game/leave";
pub const SETTINGS_OF: &str = "game/settings";
/// Where a save's name is typed.
pub const NAME: &str = "game/name";
/// The tiles of the menu, by their place.
pub const TILE: &str = "game/tile/";
const MOST_TILES: usize = 160;
/// A button of the drawn pad, by its bit.
pub const PRESS: &str = "game/press/";
/// The buttons for moving the drawn pad, by their place in [`EDITS`].
pub const EDIT: &str = "game/edit/";
pub const EDITS: [&str; 14] = [
    "Next button", "Left", "Up", "Down", "Right", "Smaller", "Larger", "Fainter", "Clearer", "Hide", "Reset", "Cancel", "Done",
    "Face together",
];
/// The choices of a PC's plan, by their place.
pub const WAY: &str = "game/way/";
const MOST_WAYS: usize = 10;

fn way_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, WAY, MOST_WAYS)
}

fn tile_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, TILE, MOST_TILES)
}

fn press_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PRESS, 16)
}

fn edit_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, EDIT, EDITS.len())
}

/// The part of the frame that is shown: what the person cut off its edges is left out.
pub fn shown_part(values: &Values) -> [f32; 4] {
    let cut = |key: &str| (values.number(key, 0.0) as f32 / 100.0).clamp(0.0, 0.4);
    let (x, y) = (cut("display.cropX"), cut("display.cropY"));
    [x, y, 1.0 - x * 2.0, 1.0 - y * 2.0]
}

/// Where the picture goes in the room there is. `frame` is its size in pixels, already turned; `aspect` is what the game
/// says of its shape, before turning.
fn picture_rect(room: Rect, frame: (u32, u32), aspect: f32, turned: bool, values: &Values, scale: f32) -> Rect {
    let [_, _, part_w, part_h] = shown_part(values);
    let (wide, high) = (frame.0.max(1) as f32 * part_w, frame.1.max(1) as f32 * part_h);
    let square = wide / high;
    let shape = match values.words("display.aspect") {
        "4:3" => 4.0 / 3.0,
        "16:9" => 16.0 / 9.0,
        "square" => square,
        "stretch" => room.w / room.h.max(1.0),
        "custom" => values.number("display.aspectCustom", 1.33) as f32,
        _ if aspect > 0.0 => (if turned { 1.0 / aspect } else { aspect }) * part_w / part_h,
        _ => square,
    };
    let shape = if shape.is_finite() && shape > 0.05 { shape } else { square };
    let mut height = room.h.min(room.w / shape);
    if values.on("display.integer", false) && values.words("display.aspect") != "stretch" {
        // Every line of the game is as many lines of the screen, if there is room for one at all.
        let times = (height * scale / high).floor();
        if times >= 1.0 {
            height = times * high / scale;
        }
    }
    let width = height * shape;
    Rect::new(room.x + (room.w - width) / 2.0, room.y + (room.h - height) / 2.0, width, height)
}

/// What fills the screen round the game, when the person's settings ask for something, and the share of the room the
/// picture gives up to it.
fn surround(values: &Values) -> Option<(Rgba, f32)> {
    let colour = match values.words("display.bezel") {
        // What the server's settings start at.
        "color" => Rgba::parse(values.words("display.bezelColor")).or_else(|| Rgba::parse("#14161e"))?,
        "image" => Rgba([0, 0, 0, 255]),
        _ => return None,
    };
    let inset = (values.number("display.bezelInset", 0.0) as f32 / 100.0).clamp(0.0, 0.45);
    Some((colour, inset))
}

/// The screen effects the person's settings ask for, for a picture of `out` pixels; `None` when they ask for none.
/// `time` moves the flicker, which is left out for whoever wants less motion.
fn effects(values: &Values, out: [u32; 2], time: f32, still: bool) -> Option<witty_paint::Effects> {
    let get = |key: &str, off: f32| values.number(key, f64::from(off)) as f32;
    let cut = |key: &str| (get(key, 0.0) / 100.0).clamp(0.0, 0.4);
    let sample = match values.words("display.scaling") {
        "pixel" => 0,
        "sharp" => 1,
        _ => 2,
    };
    let part = |key: &str| get(key, 0.0).clamp(0.0, 1.0);
    let flicker = if still { 0.0 } else { part("display.flicker") };
    let effects = witty_paint::Effects {
        out,
        crop: [cut("display.cropX"), cut("display.cropY")],
        sample,
        curve: part("display.curve"),
        glow: part("display.glow"),
        scanlines: part("display.scanlines"),
        grid: part("display.lcdGrid"),
        mask: part("display.mask"),
        vignette: part("display.vignette"),
        contrast: get("display.contrast", 1.0),
        brightness: get("display.brightness", 1.0) * (1.0 - flicker * (0.5 + (time / 70.0).sin() / 2.0) * 0.03),
        saturation: get("display.saturation", 1.0),
        gamma: get("display.gamma", 1.0).max(0.1),
    };
    let e = effects;
    let plain = [e.curve, e.glow, e.scanlines, e.grid, e.mask, e.vignette, flicker] == [0.0; 7]
        && [e.contrast, e.brightness, e.saturation, e.gamma] == [1.0; 4]
        && sample == 2;
    (!plain).then_some(effects)
}

/// The whole screen of a game.
pub fn game(
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    game: &mut Game,
    before: Option<&Scene>,
) -> Scene {
    let size = base(viewport);
    let mut scene = Scene::new("Game", viewport.size, theme);
    scene.background = Rgba([0, 0, 0, 255]);
    let inset = viewport.insets;
    let whole = Rect::new(
        inset.left,
        inset.top,
        viewport.size.0 - inset.left - inset.right,
        viewport.size.1 - inset.top - inset.bottom,
    );
    let drawn_pad = game.touch_shown() || game.editing.is_some();
    // Held upright, the pad has the lower half to itself.
    let upright = drawn_pad && whole.h > whole.w;
    let room = if upright { Rect::new(whole.x, whole.y, whole.w, whole.h * 0.52) } else { whole };
    let frame = game.picture.as_ref().map(|picture| (picture.width, picture.height));
    // Only round a picture: what is said before and after a game stays on black, where it can be read.
    let around = surround(&game.values).filter(|_| frame.is_some());
    let room = match around {
        Some((_, inset)) => {
            let (wide, high) = (room.w * (1.0 - inset), room.h * (1.0 - inset));
            Rect::new(room.x + (room.w - wide) / 2.0, room.y + (room.h - high) / 2.0, wide, high)
        }
        None => room,
    };
    let picture = match frame {
        Some(frame) => {
            let turned = game.turns() % 2 == 1;
            picture_rect(room, frame, game.session.aspect, turned, &game.values, viewport.scale)
        }
        None => room,
    };
    let pixels = |points: f32| (points * viewport.scale) as u32;
    game.placed(whole, picture, (pixels(viewport.size.0), pixels(viewport.size.1)));
    let out = [pixels(picture.w), pixels(picture.h)];
    game.effects = effects(&game.values, out, game.age(), viewport.comfort.reduce_motion);
    if let Some((colour, _)) = around {
        scene.background = colour;
        if let Some(url) = game.bezel_picture() {
            let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
            let paint = Paint::Image { url, fill: true, radius: 0.0, placeholder: colour };
            scene.push("game/bezel", everything, None, paint);
        }
    }
    if let Some(url) = game.background().filter(|_| drawn_pad) {
        let everything = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
        let cover = game.controls.background.fit != "contain";
        let paint = Paint::Image { url, fill: cover, radius: 0.0, placeholder: scene.background };
        scene.push("game/background", everything, None, paint);
        let dim = game.controls.background.dim;
        let dim = if dim > 1.0 { dim / 100.0 } else { dim }.clamp(0.0, 1.0);
        let shade = Paint::Box { fill: Fill::Solid(black((dim * 255.0) as u8)), radius: 0.0, border: None };
        scene.push("game/background/dim", everything, None, shade);
    }
    if frame.is_some() {
        scene.push("game/picture", picture, None, Paint::Video).access =
            Some(Access::new(Role::Image, game.item.title.clone()));
    }

    match game.stage.clone() {
        Stage::Choose(plan) => {
            let choices = game.choices();
            let mut buttons: Vec<(&'static str, &str)> =
                way_names().iter().zip(&choices).map(|(name, (_, words))| (*name, words.as_str())).collect();
            buttons.push((LEAVE, "Back"));
            let mut words = vec![plan.message.clone()];
            if game.setup_shown {
                words.extend(numbered_steps(&plan.setup));
            } else if !game.how.is_empty() {
                words.extend(numbered_steps(&game.how));
            } else {
                words.extend(plan.methods.iter().map(|method| method.note.clone()));
            }
            words.retain(|each| !each.is_empty());
            words.dedup();
            told(&mut scene, viewport, theme, text, &game.item.title, &words.join("\n"), None, &buttons);
        }
        Stage::Coming(step) => {
            let buttons = [(LEAVE, "Cancel")];
            told(&mut scene, viewport, theme, text, &game.item.title, &step.words, step.share, &buttons);
        }
        Stage::Leaving(words) => told(&mut scene, viewport, theme, text, &game.item.title, words, None, &[]),
        Stage::Trouble(problem) => {
            let mut buttons = Vec::new();
            if problem.retry {
                buttons.push((AGAIN, "Try again"));
            }
            if problem.defaults {
                buttons.push((DEFAULTS, "Start with default settings"));
            }
            if problem.settings {
                let words = if problem.page.is_some() { "Install a core" } else { "Open settings" };
                buttons.push((SETTINGS_OF, words));
            }
            buttons.push((LEAVE, "Back"));
            told(&mut scene, viewport, theme, text, &problem.title, &problem.body, None, &buttons);
        }
        Stage::Over(words) => {
            let buttons = [(AGAIN, "Play again"), (LEAVE, "Back")];
            let buttons = if game.seat.is_some() || game.apart.is_some() { &buttons[1..] } else { &buttons[..] };
            let how = numbered_steps(&game.how).collect::<Vec<_>>().join("\n");
            told(&mut scene, viewport, theme, text, &words, &how, None, buttons);
        }
        Stage::Again => told(&mut scene, viewport, theme, text, "Reconnecting…", "The game waits for you.", None, &[(LEAVE, "Leave the game")]),
        Stage::Playing => {
            if let Some(editing) = game.editing.clone() {
                pad(&mut scene, theme, size, game, &editing.layout, Some(&editing));
                game.edit_bar = edit_bar(&mut scene, theme, size, whole, &editing);
            } else if let Some(sheet) = game.sheet() {
                game.tiles = sheet.tiles.iter().take(MOST_TILES).map(|tile| tile.does.clone()).collect();
                let fresh = std::mem::take(&mut game.turned);
                menu(&mut scene, viewport, theme, text, &sheet, before.filter(|_| !fresh));
            } else {
                if drawn_pad {
                    let layout = game.layout.clone();
                    pad(&mut scene, theme, size, game, &layout, None);
                }
                batteries(&mut scene, size, whole, game);
                if viewport.tv {
                    // Something for OK to press, out of sight: without it OK opens the menu, and the game never gets it.
                    let node = scene.push(OK, Rect::new(-64.0, -64.0, 1.0, 1.0), None, Paint::None);
                    node.focus = Some(Focus { order: 1, group: None });
                    node.action = Some(Action::App(OK));
                    node.access = Some(Access::new(Role::Button, "OK, to the game"));
                    scene.default_focus = Some(NodeId::of(OK));
                } else {
                    let rect = Rect::new(whole.x + whole.w / 2.0 - size * 2.5, whole.y + size * 0.4, size * 5.0, size * 2.4);
                    let button = Pill {
                        off: false,
                        key: MENU,
                        words: "Menu",
                        spoken: "Game menu",
                        rect,
                        action: Action::App(MENU),
                        fill: black(110),
                        color: WHITE.with_opacity(0.8),
                        focus: None,
                    };
                    pill(&mut scene, size * 0.85, button);
                    if drawn_pad {
                        let button = Pill {
                            off: false,
                            key: HIDE_TOUCH,
                            words: "Hide",
                            spoken: "Hide touch controls",
                            rect: Rect::new(rect.x + rect.w + size * 0.5, rect.y, size * 4.0, rect.h),
                            action: Action::App(HIDE_TOUCH),
                            fill: black(110),
                            color: WHITE.with_opacity(0.8),
                            focus: None,
                        };
                        pill(&mut scene, size * 0.85, button);
                    }
                }
            }
        }
    }
    if game.numbers && game.stage == Stage::Playing && game.menu.is_none() {
        numbers(&mut scene, size, whole, &game.numbers());
    }
    if let Some((words, bad, _)) = &game.note {
        toast(&mut scene, viewport, theme, words, *bad);
    }
    scene
}

fn numbered_steps(steps: &[String]) -> impl Iterator<Item = String> + '_ {
    steps.iter().enumerate().map(|(at, step)| format!("{}. {step}", at + 1))
}

/// A chip's words and what is read out: who it is, and how full.
fn battery_chip(player: Option<u8>, full: u8, charging: bool) -> (String, String) {
    let (short, long) = match player {
        Some(port) => (format!("P{}", port + 1), format!("Player {}", port + 1)),
        None => ("Device".to_owned(), "This device".to_owned()),
    };
    let bolt = if charging { "⚡ " } else { "" };
    let more = if charging { ", charging" } else { "" };
    (format!("{short} {bolt}{full}%"), format!("{long}: battery {full}%{more}"))
}

/// How full each player's controller and this device are, always in sight in the top right corner while a game plays.
fn batteries(scene: &mut Scene, size: f32, whole: Rect, game: &Game) {
    let pads = game.hooked().into_iter().filter_map(|(_, port, full)| Some((Some(port), full?)));
    let chips: Vec<_> = pads.chain(game.power.map(|full| (None, full))).collect();
    let (wide, high, gap) = (size * 5.6, size * 1.6, size * 0.3);
    // Right to left, so this device's own is in the corner.
    for (at, (player, (full, charging))) in chips.into_iter().rev().enumerate() {
        let (words, said) = battery_chip(player, full, charging);
        let x = whole.right() - size * 0.4 - (at as f32 + 1.0) * wide - at as f32 * gap;
        let rect = Rect::new(x, whole.y + size * 0.4, wide, high);
        let key = format!("game/battery/{at}");
        let fill = Paint::Box { fill: Fill::Solid(black(110)), radius: high / 2.0, border: None };
        scene.push(&key, rect, None, fill).access = Some(Access::new(Role::Text, said));
        let low = full <= 20 && !charging;
        let color = if low { Rgba([0xff, 0xcf, 0x70, 255]) } else { WHITE.with_opacity(0.8) };
        let style = TextStyle::new(size * 0.75, color).centered();
        let inside = Rect::new(rect.x, rect.y + (high - size) / 2.0, wide, size);
        scene.push(&format!("{key}/words"), inside, None, Paint::Text { text: words, style });
    }
}

/// A few words in the middle, with how far it is and what can be done.
#[expect(clippy::too_many_arguments, reason = "one small screen, all of whose words differ")]
fn told(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    title: &str,
    body: &str,
    share: Option<f32>,
    buttons: &[(&'static str, &str)],
) {
    let size = base(viewport);
    let whole = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    let dim = Paint::Box { fill: Fill::Solid(black(170)), radius: 0.0, border: None };
    scene.push("game/dim", whole, None, dim);
    let (x, width) = column(viewport, size * 32.0);
    let mut lines = Vec::new();
    let mut tall = 0.0;
    for (key, words, style, role) in [
        ("game/title", title, TextStyle::new(size * 1.4, WHITE).bold().centered().lines(3), Role::Heading),
        ("game/words", body, TextStyle::new(size, WHITE.with_opacity(0.85)).centered().lines(8), Role::Status),
    ] {
        if words.is_empty() {
            continue;
        }
        let height = text.measure(words, &style, width).height;
        lines.push((key, words, style, role, tall, height));
        tall += height + size * 0.7;
    }
    if share.is_some() {
        tall += size * 1.6;
    }
    let (button_h, gap) = (size * 2.8, size * 0.6);
    let all = tall + buttons.len() as f32 * (button_h + gap);
    let top = ((viewport.size.1 - all) / 2.0).max(viewport.insets.top + size);
    for (key, words, style, role, at, height) in lines {
        let paint = Paint::Text { text: words.into(), style };
        scene.push(key, Rect::new(x, top + at, width, height), None, paint).access = Some(Access::new(role, words));
    }
    if let Some(share) = share {
        let track = Rect::new(x + width * 0.15, top + tall - size * 1.4, width * 0.7, size * 0.5);
        let line = |color| Paint::Box { fill: Fill::Solid(color), radius: size * 0.25, border: None };
        scene.push("game/track", track, None, line(WHITE.with_opacity(0.25))).access = Some(
            Access::new(Role::Progress, "How far it is").range(Range::percent(f64::from(share.clamp(0.0, 1.0)) * 100.0)),
        );
        let done = Rect::new(track.x, track.y, track.w * share.clamp(0.0, 1.0), track.h);
        scene.push("game/done", done, None, line(theme.accent));
    }
    let wide = width.min(size * 18.0);
    for (at, (key, words)) in buttons.iter().enumerate() {
        let y = top + tall + at as f32 * (button_h + gap);
        let main = at == 0 && buttons.len() > 1;
        let (fill, color) = if main { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
        let button = Pill {
            off: false,
            key,
            words,
            spoken: words,
            rect: Rect::new(x + (width - wide) / 2.0, y, wide, button_h),
            action: Action::App(key),
            fill,
            color,
            focus: Some(Focus { order: at as u32 + 1, group: None }),
        };
        pill(scene, size, button);
    }
    scene.default_focus = buttons.first().map(|(key, _)| NodeId::of(key));
}

/// The menu: a page's tiles, all as large as each other, in as many columns as there is room for.
fn menu(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    sheet: &Sheet,
    before: Option<&Scene>,
) {
    let size = base(viewport);
    let whole = Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1);
    let dim = Paint::Box { fill: Fill::Solid(black(190)), radius: 0.0, border: None };
    scene.push("game/dim", whole, None, dim);
    let (x, width) = column(viewport, size * 56.0);
    let mut y = viewport.insets.top + size * 1.5;
    let style = TextStyle::new(size * 1.5, WHITE).bold().lines(2);
    let height = text.measure(&sheet.title, &style, width).height;
    scene.push("game/heading", Rect::new(x, y, width, height), None, Paint::Text { text: sheet.title.clone(), style })
        .access = Some(Access::new(Role::Heading, sheet.title.clone()));
    y += height + size * 0.3;
    if !sheet.note.is_empty() {
        let style = TextStyle::new(size, WHITE.with_opacity(0.8)).lines(3);
        let height = text.measure(&sheet.note, &style, width).height;
        scene.push("game/note", Rect::new(x, y, width, height), None, Paint::Text { text: sheet.note.clone(), style })
            .access = Some(Access::new(Role::Text, sheet.note.clone()));
        y += height;
    }
    y += size;
    let mut order = 1;
    if let Some(words) = &sheet.field {
        let field = Typed {
            key: NAME,
            label: if sheet.title == "Join a game" { "Code of the game" } else { "Name of the save" },
            shown: words,
            spoken: words.clone(),
            rect: Rect::new(x, y, width.min(size * 30.0), size * 3.0),
            focus: Focus { order, group: None },
            scroller: None,
        };
        typed(scene, theme, size, field);
        order += 1;
        y += size * 4.0;
    }

    let gap = size * 0.7;
    let columns = (((width + gap) / (size * 12.5 + gap)).floor() as usize).clamp(1, 4);
    let pictures = sheet.tiles.iter().any(|tile| tile.picture.is_some());
    let each = (width - gap * (columns - 1) as f32) / columns as f32;
    let words_h = size * 4.4;
    let picture_h = if pictures { each * 0.6 } else { 0.0 };
    let tall = words_h + picture_h;
    let rows = sheet.tiles.len().div_ceil(columns);
    let list = Rect::new(x, y, width, viewport.size.1 - viewport.insets.bottom - size - y);
    let content = (rows as f32 * (tall + gap) - gap).max(0.0);
    let offset = before.and_then(|scene| scene.scrollers.first()).map_or(0.0, |list| list.offset);
    scene.scrollers.push(Scroller {
        id: NodeId::of("game/list"),
        parent: None,
        viewport: list,
        axis: Axis::Vertical,
        content,
        offset: offset.clamp(0.0, (content - list.h).max(0.0)),
        margin: size,
        reversed: false,
        covers: EVERYTHING,
    });
    let scroller = Some(scene.scrollers.len() - 1);
    for (at, tile) in sheet.tiles.iter().take(MOST_TILES).enumerate() {
        let key = tile_names()[at];
        let (column, row) = (at % columns, at / columns);
        let rect = Rect::new(column as f32 * (each + gap), row as f32 * (tall + gap), each, tall);
        let on = tile.on == Some(true);
        let (fill, ink) = match (on, tile.danger, tile.works) {
            (_, _, false) => (theme.card.with_opacity(0.5), theme.text_secondary),
            (true, ..) => (theme.accent, theme.on_accent),
            (false, true, _) => (theme.card, theme.danger),
            _ => (theme.card, theme.text),
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.8, border: Some((1.0, theme.border)) };
        let node = scene.push(key, rect, scroller, paint);
        node.focus = Some(Focus { order: order + at as u32, group: Some(format!("game/row/{row}")) });
        node.action = tile.works.then_some(Action::App(key));
        let mut access = match tile.on {
            Some(on) => Access::new(Role::Switch, tile.words.clone()).checked(on),
            None => Access::new(Role::Button, tile.words.clone()),
        };
        if !tile.detail.is_empty() {
            access = access.value(tile.detail.clone());
        }
        node.access = Some(access.disabled(!tile.works).at(at + 1, sheet.tiles.len()));
        if let Some(url) = &tile.picture {
            let inside = Rect::new(rect.x + size * 0.5, rect.y + size * 0.5, rect.w - size, picture_h - size * 0.5);
            let paint = Paint::Image { url: url.clone(), fill: false, radius: size * 0.4, placeholder: theme.background };
            scene.push(&format!("{key}/picture"), inside, scroller, paint);
        }
        let (label_h, detail_h) = (size * 1.35, size * 1.15);
        let both = if tile.detail.is_empty() { label_h } else { label_h + size * 0.2 + detail_h };
        let top = rect.y + picture_h + (words_h - both) / 2.0;
        let style = TextStyle::new(size, ink).bold().centered();
        let inside = Rect::new(rect.x + size * 0.5, top, rect.w - size, label_h);
        scene.push(&format!("{key}/label"), inside, scroller, Paint::Text { text: tile.words.clone(), style });
        if !tile.detail.is_empty() {
            let color = if on || !tile.works { ink } else { theme.text_secondary };
            let style = TextStyle::new(size * 0.82, color).centered();
            let inside = Rect::new(rect.x + size * 0.5, top + label_h + size * 0.2, rect.w - size, detail_h);
            scene.push(&format!("{key}/detail"), inside, scroller, Paint::Text { text: tile.detail.clone(), style });
        }
    }
    let first = tile_names().get(sheet.first).copied().unwrap_or(tile_names()[0]);
    scene.default_focus = Some(NodeId::of(if sheet.field.is_some() { NAME } else { first }));
}

/// The console's pad, drawn over the picture or under it.
fn pad(scene: &mut Scene, theme: &Theme, size: f32, game: &Game, layout: &Layout, editing: Option<&Editing>) {
    let pressed = if editing.is_some() { 0 } else { game.pressed() };
    for control in &game.controls.controls {
        let Some(at) = layout.get(&control.key).filter(|at| editing.is_some() || !at.hidden) else { continue };
        let rect = touch::place(control, at, game.area);
        let opacity = if at.hidden { 0.15 } else { at.opacity.clamp(0.1, 1.0) };
        let chosen = editing.is_some_and(|editing| editing.chosen.as_ref() == Some(&control.key));
        let edge = if chosen { (3.0, theme.accent) } else { (1.5, WHITE.with_opacity(opacity * 0.7)) };
        let key = format!("game/pad/{}", control.key);
        if control.kind == "dpad" && !control.is_stick() {
            arms(scene, theme, &key, rect, opacity, edge, pressed);
            continue;
        }
        let on = !control.is_stick() && control.id < 16 && pressed >> control.id & 1 == 1;
        let look = (control.kind == "face").then(|| face_look(&game.item.console, &control.label)).flatten();
        let fill = match look {
            _ if on => theme.accent.with_opacity(0.8),
            Some(Face { fill: Some(fill), .. }) => fill.with_opacity(opacity * 0.7),
            _ => black(150).with_opacity(opacity * 0.6),
        };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: rect.h / 2.0, border: Some(edge) };
        let node = scene.push(&key, rect, None, paint);
        let label = spoken(control);
        if control.is_stick() {
            node.access = Some(Access::new(Role::Image, label));
            let knob = rect.w * 0.45;
            let inside = Rect::new(rect.x + (rect.w - knob) / 2.0, rect.y + (rect.h - knob) / 2.0, knob, knob);
            let fill = Fill::Solid(WHITE.with_opacity(opacity * 0.5));
            scene.push(&format!("{key}/knob"), inside, None, Paint::Box { fill, radius: knob / 2.0, border: None });
            continue;
        }
        node.access = Some(Access::new(Role::Button, label));
        if editing.is_none() {
            node.action = press_names().get(usize::from(control.id)).map(|name| Action::App(name));
        }
        let words = look.and_then(|look| look.mark).unwrap_or(control.label.as_str());
        let ink = look.and_then(|look| look.ink).unwrap_or(WHITE);
        let letters = words.chars().count().max(1) as f32;
        let high = (rect.h * 0.5).min(rect.w * 1.3 / letters).clamp(size * 0.5, size * 2.0);
        let style = TextStyle::new(high, ink.with_opacity(opacity)).bold().centered();
        let inside = Rect::new(rect.x, rect.y + (rect.h - high * 1.25) / 2.0, rect.w, high * 1.25);
        scene.push(&format!("{key}/label"), inside, None, Paint::Text { text: words.to_owned(), style });
    }
}

/// How a face button differs from the plain one.
#[derive(Clone, Copy, Default)]
struct Face {
    fill: Option<Rgba>,
    ink: Option<Rgba>,
    /// Drawn in the label's place; a screen reader still says the label.
    mark: Option<&'static str>,
}

/// The colours that help tell a console's buttons apart. Shapes are coloured marks on the usual button, the camera
/// buttons are yellow arrows, and lettered buttons are tinted by console and letter.
fn face_look(console: &str, label: &str) -> Option<Face> {
    const RED: Rgba = Rgba([190, 60, 70, 255]);
    const GREEN: Rgba = Rgba([40, 140, 90, 255]);
    const BLUE: Rgba = Rgba([60, 100, 190, 255]);
    const YELLOW: Rgba = Rgba([200, 160, 30, 255]);
    const PURPLE: Rgba = Rgba([120, 90, 180, 255]);
    let fill = |fill| Some(Face { fill: Some(fill), ..Face::default() });
    let ink = |ink| Some(Face { ink: Some(ink), ..Face::default() });
    let camera = |mark| Some(Face { fill: Some(YELLOW), mark: Some(mark), ..Face::default() });
    match (console, label) {
        (_, "\u{25a1}") => ink(Rgba([230, 150, 200, 255])),
        (_, "\u{25b3}") => ink(Rgba([120, 220, 180, 255])),
        (_, "\u{2715}") => ink(Rgba([140, 180, 250, 255])),
        (_, "\u{25cb}") => ink(Rgba([250, 140, 130, 255])),
        (_, "C up") => camera("\u{25b2}"),
        (_, "C down") => camera("\u{25bc}"),
        (_, "C left") => camera("\u{25c0}"),
        (_, "C right") => camera("\u{25b6}"),
        ("n64", "A") => fill(BLUE),
        ("n64", "B") | ("gc", "A") => fill(GREEN),
        ("gc", "B") | ("nes", "A" | "B") => fill(RED),
        ("gb" | "gba", "A" | "B") => fill(PURPLE),
        ("snes", "A" | "B") => fill(PURPLE),
        ("snes", "X" | "Y") => fill(Rgba([150, 130, 200, 255])),
        _ => None,
    }
}

fn spoken(control: &Control) -> String {
    if control.label.is_empty() { control.key.clone() } else { control.label.clone() }
}

/// A D-pad: four arms around a middle, each its own button for who can't see it.
fn arms(scene: &mut Scene, theme: &Theme, key: &str, rect: Rect, opacity: f32, edge: (f32, Rgba), pressed: u16) {
    let third = rect.w / 3.0;
    for (name, sign, id, column, row) in [
        ("Up", "▲", keys::UP, 1.0, 0.0),
        ("Left", "◀", keys::LEFT, 0.0, 1.0),
        ("Right", "▶", keys::RIGHT, 2.0, 1.0),
        ("Down", "▼", keys::DOWN, 1.0, 2.0),
    ] {
        let arm = Rect::new(rect.x + column * third, rect.y + row * third, third, third);
        let on = pressed >> id & 1 == 1;
        let fill = if on { theme.accent.with_opacity(0.8) } else { black(150).with_opacity(opacity * 0.6) };
        let paint = Paint::Box { fill: Fill::Solid(fill), radius: third * 0.22, border: Some(edge) };
        let node = scene.push(&format!("{key}/{name}"), arm, None, paint);
        node.access = Some(Access::new(Role::Button, name));
        node.action = press_names().get(usize::from(id)).map(|name| Action::App(name));
        let high = third * 0.45;
        let style = TextStyle::new(high, WHITE.with_opacity(opacity)).centered();
        let inside = Rect::new(arm.x, arm.y + (third - high * 1.25) / 2.0, third, high * 1.25);
        scene.push(&format!("{key}/{name}/label"), inside, None, Paint::Text { text: sign.into(), style });
    }
}

/// The buttons for moving the pad, in the middle of the screen, where pads have the least. Fingers drag the pad's parts
/// themselves; these do the same for keys, a remote and a screen reader.
fn edit_bar(scene: &mut Scene, theme: &Theme, size: f32, whole: Rect, editing: &Editing) -> Rect {
    let columns = 4;
    let (tall, gap) = (size * 2.3, size * 0.4);
    let rows = EDITS.len().div_ceil(columns);
    let width = (size * 30.0).min(whole.w - size * 2.0);
    let height = rows as f32 * (tall + gap) + size * 3.0;
    let card = Rect::new(whole.x + (whole.w - width) / 2.0, whole.y + size, width, height);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size, border: Some((1.0, theme.border)) };
    scene.push("game/edit", card, None, paint).access = Some(Access::new(Role::Group, "Arrange touch controls"));
    let chosen = editing.chosen.as_ref();
    let hidden = chosen.and_then(|key| editing.layout.get(key)).is_some_and(|at| at.hidden);
    let words = match chosen {
        Some(key) if hidden => format!("{key} is hidden."),
        Some(key) => format!("{key} is chosen."),
        None => "Drag a button, or choose one.".into(),
    };
    let style = TextStyle::new(size * 0.95, theme.text).bold().centered();
    let line = Rect::new(card.x + size, card.y + size * 0.7, card.w - size * 2.0, size * 1.3);
    let access = Access::new(Role::Status, words.as_str());
    scene.push("game/edit/words", line, None, Paint::Text { text: words, style }).access = Some(access);
    for (at, label) in EDITS.iter().enumerate() {
        let (column, row) = (at % columns, at / columns);
        let each = (card.w - size * 1.4 - gap * (columns - 1) as f32) / columns as f32;
        let x = card.x + size * 0.7 + column as f32 * (each + gap);
        let y = card.y + size * 2.5 + row as f32 * (tall + gap);
        let label = if *label == "Hide" && hidden { "Show" } else { label };
        let button = Chip {
            key: edit_names()[at],
            words: label,
            spoken: label.to_owned(),
            rect: Rect::new(x, y, each, tall),
            works: chosen.is_some() || at == 0 || at >= 10,
            chosen: None,
            group: None,
            focus: Focus { order: at as u32 + 1, group: Some(format!("game/edit/row/{row}")) },
            scroller: None,
            plain: (theme.background, theme.text),
        };
        chip(scene, theme, size * 0.85, button);
    }
    scene.default_focus = Some(NodeId::of(edit_names()[0]));
    card
}

/// What the connection does, in a corner.
fn numbers(scene: &mut Scene, size: f32, whole: Rect, lines: &[String]) {
    let small = size * 0.75;
    let width = (small * 34.0).min(whole.w - size);
    let card = Rect::new(whole.x + size * 0.5, whole.y + size * 0.5, width, lines.len() as f32 * small * 1.4 + small);
    let paint = Paint::Box { fill: Fill::Solid(black(170)), radius: small * 0.6, border: None };
    scene.push("game/numbers", card, None, paint).access = Some(Access::new(Role::Group, "Connection numbers"));
    for (at, line) in lines.iter().enumerate() {
        let rect = Rect::new(card.x + small, card.y + small * 0.5 + at as f32 * small * 1.4, card.w - small * 2.0, small * 1.4);
        let style = TextStyle::new(small, WHITE);
        scene.push(&format!("game/numbers/{at}"), rect, None, Paint::Text { text: line.clone(), style }).access =
            Some(Access::new(Role::Text, line.clone()));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn camera_buttons_are_arrows_and_an_unknown_button_stays_plain() {
        assert_eq!(face_look("n64", "C left").and_then(|look| look.mark), Some("\u{25c0}"));
        assert!(face_look("md", "A").is_none());
    }

    fn values(all: serde_json::Value) -> Values {
        Values(all.as_object().cloned().unwrap_or_default())
    }

    const ROOM: Rect = Rect { x: 0.0, y: 0.0, w: 1600.0, h: 900.0 };

    #[test]
    fn a_surround_is_only_what_the_settings_ask_for() {
        assert_eq!(surround(&values(json!({}))), None);
        assert_eq!(surround(&values(json!({"display.bezel": "none", "display.bezelInset": 10}))), None);
        let asked = values(json!({"display.bezel": "color", "display.bezelColor": "#102030", "display.bezelInset": 20}));
        assert_eq!(surround(&asked), Some((Rgba([16, 32, 48, 255]), 0.2)));
        let most = values(json!({"display.bezel": "image", "display.bezelInset": 90}));
        assert_eq!(surround(&most), Some((Rgba([0, 0, 0, 255]), 0.45)));
    }

    #[test]
    fn the_picture_has_the_shape_the_game_says_and_fits() {
        let at = picture_rect(ROOM, (256, 224), 4.0 / 3.0, false, &values(json!({})), 1.0);
        assert_eq!((at.w.round(), at.h.round(), at.x.round()), (1200.0, 900.0, 200.0));
        // On its side the shape is too.
        let at = picture_rect(ROOM, (224, 256), 4.0 / 3.0, true, &values(json!({})), 1.0);
        assert_eq!((at.w.round(), at.h.round()), (675.0, 900.0));
    }

    #[test]
    fn whole_steps_and_the_whole_screen() {
        let at = picture_rect(ROOM, (256, 224), 0.0, false, &values(json!({"display.integer": true})), 1.0);
        assert_eq!((at.w.round(), at.h.round()), (1024.0, 896.0));
        let at = picture_rect(ROOM, (256, 224), 1.3, false, &values(json!({"display.aspect": "stretch"})), 1.0);
        assert_eq!((at.w, at.h), (1600.0, 900.0));
    }
}
