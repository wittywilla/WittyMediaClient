//! What a television has over and in place of the pages: where to open one it doesn't offer, the note over one it only
//! shows, lists to choose from, a keyboard, and what the keys of the thing in someone's hand do.

use std::sync::OnceLock;

use witty_scene::{
    Access, Action, Align, Axis, EVERYTHING, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, Scroller, TextMeasure,
    TextStyle, Theme,
};
use witty_shell::{Hand, Pad, Viewport};

use super::reaching::{buttons, form, heading, paragraph};
use super::{base, least_letters, numbered};

/// Leaves TV mode, on a computer that is in it.
pub const LEAVE: &str = "tv/leave";
/// Goes back to the page before.
pub const BACK: &str = "tv/back";
/// Closes the list that is over the screen.
pub const CLOSE_LIST: &str = "tv/close";
/// The lines of the TV menu.
pub const CHANGE: &str = "tv/change-server";
pub const SERVERS: &str = "tv/manage-servers";
/// Stopping the connection from away from home, or connecting again.
pub const AWAY_TURN: &str = "tv/away-turn";
pub const QUIT: &str = "tv/quit";
pub const AWAY: &str = "tv/away";
/// A line of a list, by its number.
pub const PICK: &str = "tv/pick/";
/// A key of the keyboard, by its number, and those that aren't letters.
pub const KEY: &str = "tv/key/";
pub const SHIFT: &str = "tv/keys/shift";
pub const SYMBOLS: &str = "tv/keys/symbols";
pub const SPACE: &str = "tv/keys/space";
pub const ERASE: &str = "tv/keys/erase";
pub const SYSTEM: &str = "tv/keys/system";
pub const DONE: &str = "tv/keys/done";
/// The code's side, in points of a television 1080 high.
const CODE: f32 = 300.0;
/// The side of the code beside the note over a page.
const SMALL_CODE: f32 = 180.0;
/// The most lines of a list.
const MOST_LINES: usize = 200;
/// The most lines of what is set now.
const MOST_SET: usize = 10;
/// How many keys are in a row.
const KEYS_ACROSS: usize = 10;

const LETTERS: &str = "1234567890qwertyuiopasdfghjkl-zxcvbnm.@_";
const SIGNS: &str = "1234567890!\"#$%&'()*+,/:;<=>?[]\\^`{|}~\u{20ac}\u{a3}";

/// The letter of a key, by its number.
pub fn letter(at: usize, symbols: bool, shift: bool) -> Option<char> {
    let letter = if symbols { SIGNS } else { LETTERS }.chars().nth(at)?;
    Some(if shift { letter.to_ascii_uppercase() } else { letter })
}

fn key_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, KEY, LETTERS.len())
}

fn line_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    numbered(&NAMES, PICK, MOST_LINES)
}

/// Puts everything of a scene out of reach, under something that is over it: it is seen, and nothing more.
fn beneath(scene: &mut Scene, viewport: &Viewport) {
    for node in &mut scene.nodes {
        (node.focus, node.action, node.access) = (None, None, None);
    }
    scene.default_focus = None;
    let shade = Paint::Box { fill: Fill::Solid(Rgba([0, 0, 0, 150])), radius: 0.0, border: None };
    scene.push("tv/shade", Rect::new(0.0, 0.0, viewport.size.0, viewport.size.1), None, shade);
}

/// A button of something that is over a screen.
struct Press<'a> {
    key: &'static str,
    words: &'a str,
    spoken: &'a str,
    rect: Rect,
    scroller: Option<usize>,
    group: Option<&'a str>,
    /// Lit: the main one, or one that is on.
    lit: bool,
    /// The words start at the left, as in a list.
    list: bool,
}

fn press(scene: &mut Scene, theme: &Theme, size: f32, order: &mut u32, button: &Press<'_>) {
    *order += 1;
    let (fill, ink) = if button.lit { (theme.accent, theme.on_accent) } else { (theme.card, theme.text) };
    let paint = Paint::Box { fill: Fill::Solid(fill), radius: size * 0.5, border: Some((1.0, theme.border)) };
    let node = scene.push(button.key, button.rect, button.scroller, paint);
    node.focus = Some(Focus { order: *order, group: button.group.map(str::to_owned) });
    node.action = Some(Action::App(button.key));
    node.access = Some(Access::new(Role::Button, button.spoken));
    let mut style = TextStyle::new(size, ink).bold();
    if !button.list {
        style.align = Align::Center;
    }
    let Rect { x, y, w, h } = button.rect;
    let inside = Rect::new(x + size * 0.6, y + (h - size * 1.3) / 2.0, w - size * 1.2, size * 1.3);
    let paint = Paint::Text { text: button.words.to_owned(), style };
    scene.push(&format!("{}/words", button.key), inside, button.scroller, paint);
}

/// A list to choose from, over the screen, with its first line to start from.
pub fn list(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    title: &str,
    lines: &[String],
    before: Option<&Scene>,
) {
    let size = base(viewport);
    beneath(scene, viewport);
    // A page draws its own focus, and what lies over it has the app's.
    scene.ring = Some(theme.focus);
    let (row, gap) = (size * 2.7, size * 0.5);
    let width = (size * 24.0).min(viewport.size.0 - size * 2.0);
    let lines = &lines[..lines.len().min(MOST_LINES)];
    let content = lines.len() as f32 * (row + gap) + gap;
    // The title starts where the lines' words do, and a long one takes a second line.
    let style = TextStyle::new(size * 1.25, theme.text).bold().lines(2);
    let inset = size * 1.6;
    let high = text.measure(title, &style, width - inset * 2.0).height.max(size * 1.7);
    let head = high + size * 1.7;
    let room = viewport.size.1 - viewport.insets.top.max(size) - viewport.insets.bottom.max(size);
    let height = (head + content + size * 0.6).min(room);
    let x = (viewport.size.0 - width) / 2.0;
    let y = (viewport.size.1 - height) / 2.0;
    let card = Paint::Box { fill: Fill::Solid(theme.background), radius: size, border: Some((1.0, theme.border)) };
    let whole = Rect::new(x, y, width, height);
    let node = scene.push("tv/list", whole, None, card);
    node.access = Some(Access::new(Role::Group, title));
    let words = Rect::new(x + inset, y + size, width - inset * 2.0, high);
    scene.push("tv/list/title", words, None, Paint::Text { text: title.to_owned(), style }).access =
        Some(Access::new(Role::Heading, title));
    let id = NodeId::of("tv/lines");
    let view = Rect::new(x, y + head, width, height - head - size * 0.6);
    let was = before.and_then(|before| before.scrollers.iter().find(|scroller| scroller.id == id));
    let at = scene.scrollers.len();
    scene.scrollers.push(Scroller {
        id,
        parent: None,
        viewport: view,
        axis: Axis::Vertical,
        content,
        offset: was.map_or(0.0, |was| was.offset).clamp(0.0, (content - view.h).max(0.0)),
        margin: gap,
        reversed: false,
        covers: EVERYTHING,
    });
    let mut order = 0;
    for (index, (words, key)) in lines.iter().zip(line_names()).enumerate() {
        let rect = Rect::new(size, gap + index as f32 * (row + gap), width - size * 2.0, row);
        let line = Press { key, words, spoken: words, rect, scroller: Some(at), group: None, lit: false, list: true };
        press(scene, theme, size, &mut order, &line);
    }
    scene.default_focus = line_names().first().filter(|_| !lines.is_empty()).map(|name| NodeId::of(name));
}

/// The keyboard on the screen, as it stands.
pub struct Keys<'a> {
    /// What the field is called, and what it holds: dots for a secret one.
    pub label: &'a str,
    pub value: &'a str,
    pub symbols: bool,
    pub shift: bool,
    /// The system has a keyboard too, which may listen.
    pub system: bool,
    /// The buttons that do the same on the controller in hand.
    pub hint: Option<&'a str>,
}

/// One keyboard for every field of the app, reached with four arrows and OK.
pub fn keyboard(scene: &mut Scene, viewport: &Viewport, theme: &Theme, keys: &Keys<'_>) {
    beneath(scene, viewport);
    scene.ring = Some(theme.focus);
    let size = base(viewport);
    let side = viewport.insets.left.max(viewport.insets.right).max(size);
    let width = (viewport.size.0 - side * 2.0).min(size * 46.0);
    let gap = size * 0.4;
    let key_width = (width - size * 2.0 - gap * (KEYS_ACROSS - 1) as f32) / KEYS_ACROSS as f32;
    let key_height = size * 2.3;
    let letters = if keys.symbols { SIGNS } else { LETTERS }.chars().count();
    let rows = letters.div_ceil(KEYS_ACROSS) + 1;
    let hint = if keys.hint.is_some() { size * 1.8 } else { 0.0 };
    let height = size * 6.2 + rows as f32 * (key_height + gap) + size * 0.6 + hint;
    let x = (viewport.size.0 - width) / 2.0;
    let y = (viewport.size.1 - viewport.insets.bottom.max(size) - height).max(0.0);
    let card = Paint::Box { fill: Fill::Solid(theme.background), radius: size, border: Some((1.0, theme.border)) };
    scene.push("tv/keys", Rect::new(x, y, width, height), None, card).access =
        Some(Access::new(Role::Group, format!("Keyboard for {}", keys.label)));
    let inside = |y: f32, h: f32| Rect::new(x + size, y, width - size * 2.0, h);
    let style = TextStyle::new(size * 0.85, theme.text_secondary);
    let paint = Paint::Text { text: keys.label.to_owned(), style };
    scene.push("tv/keys/label", inside(y + size * 0.8, size * 1.3), None, paint);
    let field = inside(y + size * 2.3, size * 2.6);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.4, border: Some((2.0, theme.accent)) };
    scene.push("tv/keys/field", field, None, paint).access =
        Some(Access::new(Role::Text, keys.label).value(keys.value.to_owned()));
    // The end of it is what is being typed.
    let fits = ((field.w - size * 1.6) / (size * 0.62)).max(1.0) as usize;
    let long = keys.value.chars().count().saturating_sub(fits);
    let shown: String = keys.value.chars().skip(long).chain(['|']).collect();
    let line = Rect::new(field.x + size * 0.8, field.y + size * 0.65, field.w - size * 1.6, size * 1.3);
    scene.push("tv/keys/value", line, None, Paint::Text { text: shown, style: TextStyle::new(size, theme.text) });

    let mut order = 0;
    let top = y + size * 5.6;
    for (at, key) in key_names().iter().enumerate().take(letters) {
        let Some(letter) = letter(at, keys.symbols, keys.shift) else { continue };
        let (row, column) = (at / KEYS_ACROSS, at % KEYS_ACROSS);
        let left = x + size + column as f32 * (key_width + gap);
        let rect = Rect::new(left, top + row as f32 * (key_height + gap), key_width, key_height);
        let (words, group) = (letter.to_string(), format!("tv/keys/{row}"));
        let button = Press {
            key,
            words: &words,
            spoken: &words,
            rect,
            scroller: None,
            group: Some(&group),
            lit: false,
            list: false,
        };
        press(scene, theme, size, &mut order, &button);
    }
    let mut last = vec![
        (SHIFT, "Shift", keys.shift, 1.0),
        (SYMBOLS, if keys.symbols { "Letters" } else { "Symbols" }, false, 1.2),
        (SPACE, "Space", false, 1.8),
        (ERASE, "Delete", false, 1.1),
    ];
    if keys.system {
        last.push((SYSTEM, "Speak or type", false, 1.7));
    }
    last.push((DONE, "Done", true, 1.1));
    let parts: f32 = last.iter().map(|(.., part)| part).sum();
    let free = width - size * 2.0 - gap * (last.len() - 1) as f32;
    let (mut left, y) = (x + size, top + (rows - 1) as f32 * (key_height + gap));
    for (key, words, lit, part) in last {
        let rect = Rect::new(left, y, free * part / parts, key_height);
        left = rect.right() + gap;
        let group = Some("tv/keys/last");
        let button = Press { key, words, spoken: words, rect, scroller: None, group, lit, list: false };
        press(scene, theme, size, &mut order, &button);
    }
    if let Some(hint) = keys.hint {
        let style = TextStyle::new(size * 0.8, theme.text_secondary).centered();
        let words = inside(y + key_height + size * 0.5, size * 1.2);
        scene.push("tv/keys/hint", words, None, Paint::Text { text: hint.to_owned(), style });
    }
    // On the first letter.
    scene.default_focus = key_names().get(KEYS_ACROSS).map(|name| NodeId::of(name));
}

/// What the buttons of what is in hand do, in words. Nothing for a mouse or a finger.
pub const fn legend_of(hand: Hand) -> &'static [(&'static str, &'static str)] {
    match hand {
        Hand::Pointer => &[],
        // On Vega the keys that arrive are the remote's.
        Hand::Keyboard if cfg!(vega) => legend_of(Hand::Remote),
        Hand::Keyboard => &[("Enter", "Select"), ("Esc", "Back"), ("Hold Enter", "Options"), ("Ctrl K", "Search")],
        // Apple's remote has no key with OK on it.
        Hand::Remote if cfg!(target_os = "tvos") => &[("Click", "Select"), ("Back", "Back"), ("Hold", "Options")],
        Hand::Remote => &[("OK", "Select"), ("Back", "Back"), ("Hold OK", "Options")],
        Hand::Pad(Pad::Letters | Pad::Crossed) => &[("A", "Select"), ("B", "Back"), ("X", "Options"), ("Y", "Search")],
        Hand::Pad(Pad::Shapes) => {
            &[("Cross", "Select"), ("Circle", "Back"), ("Square", "Options"), ("Triangle", "Search")]
        }
    }
}

/// The buttons that do for the keyboard on the screen what its last row does.
pub const fn keyboard_hint(hand: Hand) -> Option<&'static str> {
    match hand {
        Hand::Pad(Pad::Letters) => Some("X deletes, Y is a space, the menu button is Done"),
        Hand::Pad(Pad::Crossed) => Some("Y deletes, X is a space, the menu button is Done"),
        Hand::Pad(Pad::Shapes) => Some("Square deletes, Triangle is a space, the menu button is Done"),
        _ => None,
    }
}

/// Across a room quiet text is made stronger, and what shades a picture under words is made deeper.
/// What has focus wears the ring it has on the server's pages: the colour of the words, not a thin line of the accent.
pub fn at_a_distance(scene: &mut Scene, theme: &Theme) {
    if scene.ring.is_some() {
        scene.ring = Some(theme.text);
    }
    let between = |from: Rgba, to: Rgba| {
        Rgba(std::array::from_fn(|at| ((u16::from(from.0[at]) + u16::from(to.0[at])) / 2) as u8))
    };
    let deeper = |colour: &mut Rgba| {
        if colour.0[3] > 0 && colour.0[3] < 245 {
            colour.0[3] = (u16::from(colour.0[3]) * 5 / 4).min(245) as u8;
        }
    };
    for node in &mut scene.nodes {
        match &mut node.paint {
            Paint::Text { style, .. } if style.color == theme.text_secondary => {
                style.color = between(theme.text_secondary, theme.text);
            }
            Paint::Box { fill: Fill::Vertical(a, b) | Fill::Horizontal(a, b), .. } if a.0[3] != b.0[3] => {
                deeper(a);
                deeper(b);
            }
            _ => {}
        }
    }
}

/// How much of the screen's foot the strip of keys takes, with the room a screen of the app has to leave for it.
pub fn legend_room(viewport: &Viewport, hand: Hand) -> f32 {
    if legend_of(hand).is_empty() {
        return 0.0;
    }
    let size = base(viewport) * 0.8;
    viewport.insets.bottom.max(size) + size * 2.2
}

/// The keys and what they do, in a strip at the foot of the screen. `plays` is that what has focus can be played
/// where it is, which a remote does with its Play/Pause.
pub fn legend(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    hand: Hand,
    plays: bool,
) {
    let mut keys = legend_of(hand).to_vec();
    if plays && hand == Hand::Remote {
        keys.push(("Play/Pause", "Play now"));
    }
    strip(scene, viewport, theme, text, hand, keys);
}

/// What a screen where the layout is arranged is doing, which says what its keys are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arranging {
    /// The sections of a page or the menu, with none picked up.
    Sections,
    /// One is picked up, and the arrows move it.
    Carrying,
    /// Where the parts around the pages are.
    Regions,
}

/// The keys of such a screen: select and back first, as the hand in use calls them.
fn arranging_keys(hand: Hand, what: Arranging) -> Vec<(&'static str, &'static str)> {
    let [(select, _), (back, _), ..] = legend_of(hand) else { return Vec::new() };
    let (does, undoes, arrows, moves) = match what {
        Arranging::Sections => ("Pick up or press", "Back", "Arrows", "Move around"),
        Arranging::Carrying => ("Drop", "Put back", "Up and down", "Move it"),
        Arranging::Regions => ("Change", "Back", "Arrows", "Move around"),
    };
    vec![(select, does), (back, undoes), (arrows, moves)]
}

/// The strip for a screen where the layout is arranged. It stays as long as the screen does.
pub fn arranging_legend(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    hand: Hand,
    what: Arranging,
) {
    strip(scene, viewport, theme, text, hand, arranging_keys(hand, what));
}

fn strip(
    scene: &mut Scene,
    viewport: &Viewport,
    theme: &Theme,
    text: &mut dyn TextMeasure,
    hand: Hand,
    mut keys: Vec<(&'static str, &'static str)>,
) {
    // The person turned the two round.
    if witty_shell::confirm_swapped() && matches!(hand, Hand::Pad(_)) && keys.len() > 1 {
        let first = keys[0].0;
        keys[0].0 = keys[1].0;
        keys[1].0 = first;
    }
    if keys.is_empty() {
        return;
    }
    let size = base(viewport) * 0.8;
    let words: Vec<String> = keys.iter().map(|(key, does)| format!("{key}  {does}")).collect();
    let words = words.join("      ");
    let style = TextStyle::new(size.max(least_letters(viewport)), theme.text);
    let width = text.measure(&words, &style, viewport.size.0).width + 2.0;
    let height = size * 2.2;
    let x = viewport.size.0 - viewport.insets.right.max(size) - width - size * 2.0;
    let y = viewport.size.1 - viewport.insets.bottom.max(size) - height;
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: height / 2.0, border: Some((1.0, theme.border)) };
    scene.push("tv/legend", Rect::new(x, y, width + size * 2.0, height), None, paint).access =
        Some(Access::new(Role::Text, words.clone()));
    let line = style.size * 1.3;
    let inside = Rect::new(x + size, y + (height - line) / 2.0, width, line);
    scene.push("tv/legend/words", inside, None, Paint::Text { text: words, style });
}

/// The note at the top of a page that is only shown.
pub struct Banner<'a> {
    pub title: &'a str,
    pub note: &'a str,
    pub address: &'a str,
    pub computer: bool,
    /// Where the page's own content would have started.
    pub top: f32,
}

/// How much room the note takes above a page.
pub fn banner_height(viewport: &Viewport) -> f32 {
    SMALL_CODE.max(base(viewport) * 7.4) + base(viewport) * 2.4
}

/// The note, which scrolls away with the page it is over.
pub fn banner(scene: &mut Scene, viewport: &Viewport, theme: &Theme, banner: &Banner<'_>) {
    let size = base(viewport);
    let scroller = (!scene.scrollers.is_empty()).then_some(0);
    let left = viewport.insets.left.max(size);
    let width = viewport.size.0 - left - viewport.insets.right.max(size);
    let whole = Rect::new(left, banner.top + size * 0.4, width, banner_height(viewport) - size * 1.2);
    let paint = Paint::Box { fill: Fill::Solid(theme.card), radius: size * 0.8, border: Some((1.0, theme.border)) };
    let title = format!("{}: shown only", banner.title);
    scene.push("tv/banner", whole, scroller, paint).access = Some(Access::new(Role::Group, title.clone()));
    let code = if banner.computer { 0.0 } else { SMALL_CODE.min(whole.h - size) };
    let words = whole.w - code - size * 3.0;
    let mut y = whole.y + size * 0.7;
    let mut lines = vec![
        ("title", title, TextStyle::new(size * 1.2, theme.text).bold(), Role::Heading),
        ("note", banner.note.to_owned(), TextStyle::new(size * 0.9, theme.text_secondary), Role::Text),
    ];
    if !banner.computer {
        lines.push(("address", banner.address.to_owned(), TextStyle::new(size, theme.text), Role::Text));
    }
    for (key, words_, style, role) in lines {
        let height = style.size * 1.45;
        let access = Access::new(role, words_.clone());
        let rect = Rect::new(whole.x + size, y, words, height);
        let paint = Paint::Text { text: words_, style };
        scene.push(&format!("tv/banner/{key}"), rect, scroller, paint).access = Some(access);
        y += height;
    }
    let mut order = 0;
    let mut x = whole.x + size;
    let y = whole.bottom() - size * 2.9;
    let all: &[(&'static str, &str)] =
        if banner.computer { &[(LEAVE, "Leave TV mode"), (BACK, "Back")] } else { &[(BACK, "Back")] };
    for &(key, words) in all {
        let rect = Rect::new(x, y, size * (words.chars().count() as f32 * 0.62 + 2.4), size * 2.3);
        x = rect.right() + size * 0.6;
        let (group, lit) = (Some("tv/banner"), false);
        press(scene, theme, size, &mut order, &Press { key, words, spoken: words, rect, scroller, group, lit, list: false });
    }
    if code > 0.0 {
        let rect = Rect::new(whole.right() - code - size * 0.5, whole.y + (whole.h - code) / 2.0, code, code);
        let node = scene.push("tv/banner/code", rect, scroller, Paint::Code { text: banner.address.to_owned() });
        node.access = Some(Access::new(Role::Image, format!("A QR code with this page's address, {}", banner.address)));
    }
    if scene.default_focus.is_none() {
        scene.default_focus = Some(NodeId::of(BACK));
    }
}

pub struct Card<'a> {
    /// The server's name.
    pub server: &'a str,
    pub title: &'a str,
    /// What is set there now, a line for each.
    pub set: &'a [String],
    /// The page's address on the server.
    pub address: &'a str,
    /// This is a computer in TV mode, which can leave it.
    pub computer: bool,
    /// Where to change it instead.
    pub note: &'a str,
}

pub fn card(viewport: &Viewport, theme: &Theme, text: &mut dyn TextMeasure, card: &Card<'_>) -> Scene {
    let mut form = form(viewport, theme, text, "OnAComputer", 28.0);
    let size = form.size;
    if !card.server.is_empty() {
        let style = TextStyle::new(size, theme.text_secondary).centered();
        form.line("server", card.server, style, Role::Text);
        form.y += size * 0.3;
    }
    heading(&mut form, theme, card.title);
    if card.computer {
        paragraph(&mut form, theme, "body", card.note);
        set_now(&mut form, theme, card.set);
        buttons(&mut form, theme, &[(LEAVE, "Leave TV mode", true, true), (BACK, "Back", false, true)]);
        form.scene.default_focus = Some(NodeId::of(LEAVE));
        return form.scene;
    }
    paragraph(&mut form, theme, "body", card.note);
    let side = CODE.min(form.width);
    let rect = Rect::new(form.x + (form.width - side) / 2.0, form.y, side, side);
    let node = form.scene.push("page-code", rect, None, Paint::Code { text: card.address.to_owned() });
    node.access = Some(Access::new(Role::Image, format!("A QR code with this page's address, {}", card.address)));
    form.y += side + size * 0.8;
    let style = TextStyle::new(size, theme.text).centered().lines(2);
    form.line("address", card.address, style, Role::Text);
    form.y += size * 0.6;
    set_now(&mut form, theme, card.set);
    paragraph(&mut form, theme, "applies", "What you change there applies on this TV too.");
    buttons(&mut form, theme, &[(BACK, "Back", true, true)]);
    form.scene.default_focus = Some(NodeId::of(BACK));
    form.scene
}

/// What the page says now, for reading.
fn set_now(form: &mut super::Form<'_>, theme: &Theme, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let size = form.size;
    let style = TextStyle::new(size * 0.85, theme.text_secondary).bold().centered();
    form.line("set-now", "Set now", style, Role::Heading);
    form.y += size * 0.2;
    for (at, line) in lines.iter().take(MOST_SET).enumerate() {
        let style = TextStyle::new(size, theme.text).centered().lines(2);
        form.line(&format!("set-now/{at}"), line, style, Role::Text);
    }
    form.y += size * 0.8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arranging_says_what_the_keys_in_hand_do() {
        let keys = arranging_keys(Hand::Remote, Arranging::Carrying);
        assert_eq!(keys, [("OK", "Drop"), ("Back", "Put back"), ("Up and down", "Move it")]);
        assert_eq!(arranging_keys(Hand::Pad(Pad::Shapes), Arranging::Regions)[0], ("Cross", "Change"));
        assert!(arranging_keys(Hand::Pointer, Arranging::Sections).is_empty());
    }
}
