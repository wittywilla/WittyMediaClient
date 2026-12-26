//! The small cards in the room: a name over a seat, and how the controls work. Also what the headset's own screens
//! (these, the keyboard and the menu) are all drawn with, so that they look and behave alike.
//!
//! Everything on them is pointed at with a ray or walked with a thumbstick: a target is at least [`TARGET`] points high,
//! words are at least [`SMALL`], and each target has a hover look, a pressed look and a name for a screen reader.

use witty_paint::Text;
use witty_scene::{
    Access, Action, Fill, Focus, NodeId, Paint, Rect, Rgba, Role, Scene, TextMeasure, TextStyle, Theme, When,
};

/// The least anything to press is across, in points: 64 mm seen at a metre.
pub const TARGET: f32 = 77.0;
/// Between two things to press: 16 mm at a metre.
pub const APART: f32 = 20.0;
/// The smallest words. The three sizes are the ones a television's pages use, as these are read from as far.
pub const SMALL: f32 = 22.0;
/// What says more about something, and the words on a button.
pub const SECONDARY: f32 = 25.0;
/// What something is called, and what is read as a sentence before anything else is.
pub const BODY: f32 = 29.0;
/// Words that are to be read are at least this high to the eye, as a line, in degrees.
pub const READ: f32 = 1.2;
/// How much of the view a point of the menu and the cards takes, in degrees.
pub const DEGREES: f32 = 0.048;
/// The same for a name over a seat, however far that is, and the pixels its picture has to a point.
pub const NAME_DEGREES: f32 = 0.043;
pub const NAME_SCALE: f32 = 1.5;

/// The outlines of icons the app's catalogue doesn't have, on a grid of 24.
pub(crate) mod outline {
    pub const SHIFT: &str = "outline:M12 3L3 13H8V20H16V13H21Z M12 6L17 11.5H14.2V18.2H9.8V11.5H7Z";
    pub const SHIFT_ON: &str = "outline:M12 3L3 13H8V20H16V13H21Z";
    pub const CAPS: &str = "outline:M12 2L3 12H8V18H16V12H21Z M8 20H16V23H8Z";
    pub const ERASE: &str = "outline:M8 5H22V19H8L2 12Z \
        M13.6 12L11 14.6L12.4 16L15 13.4L17.6 16L19 14.6L16.4 12L19 9.4L17.6 8L15 10.6L12.4 8L11 9.4Z";
    pub const EYE: &str = "outline:M12 5C6.5 5 2.7 9.2 1.5 12C2.7 14.8 6.5 19 12 19C17.5 19 21.3 14.8 22.5 12\
        C21.3 9.2 17.5 5 12 5Z M12 7.5C14.5 7.5 16.5 9.5 16.5 12C16.5 14.5 14.5 16.5 12 16.5C9.5 16.5 7.5 14.5 7.5 12\
        C7.5 9.5 9.5 7.5 12 7.5Z M12 9.6C10.7 9.6 9.6 10.7 9.6 12C9.6 13.3 10.7 14.4 12 14.4C13.3 14.4 14.4 13.3 \
        14.4 12C14.4 10.7 13.3 9.6 12 9.6Z";
    /// A headset, seen from the front.
    pub const HEADSET: &str = "outline:M5 6H19C20.7 6 22 7.3 22 9V15C22 16.7 20.7 18 19 18H16C15.3 18 14.7 17.7 14.2 17.2\
        L13 15.9C12.4 15.3 11.6 15.3 11 15.9L9.8 17.2C9.3 17.7 8.7 18 8 18H5C3.3 18 2 16.7 2 15V9C2 7.3 3.3 6 5 6Z \
        M5.5 9.5V13H10V9.5Z M14 9.5V13H18.5V9.5Z";
    pub const LOWER: &str = "outline:M5 7L12 14L19 7L21.5 9.5L12 19L2.5 9.5Z";
}

/// What a button looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// On a card of its own.
    Plain,
    /// The one most likely pressed, and the one chosen of several.
    Main,
    /// What can't be taken back, or leaves.
    Danger,
}

pub(crate) struct Button<'a> {
    pub words: &'a str,
    /// What a screen reader calls it.
    pub spoken: &'a str,
    pub icon: Option<&'a str>,
    pub size: f32,
    pub look: Look,
    pub radius: f32,
    pub action: Action,
    pub role: Role,
    /// For one of several choices, or a tab, whether it is the one.
    pub on: Option<bool>,
    pub works: bool,
    /// Whether the ray and the thumbstick find it at all.
    pub live: bool,
}

impl<'a> Button<'a> {
    pub(crate) fn new(words: &'a str, action: Action) -> Self {
        Self {
            words,
            spoken: words,
            icon: None,
            size: SECONDARY,
            look: Look::Plain,
            radius: 14.0,
            action,
            role: Role::Button,
            on: None,
            works: true,
            live: true,
        }
    }
}

/// A scene being drawn.
pub(crate) struct Ui<'a> {
    pub scene: Scene,
    pub theme: &'a Theme,
    order: u32,
}

impl<'a> Ui<'a> {
    pub(crate) fn new(title: &str, size: (f32, f32), theme: &'a Theme) -> Self {
        Self { scene: Scene::new(title, size, theme), theme, order: 0 }
    }

    pub(crate) fn boxed(&mut self, key: &str, rect: Rect, fill: Rgba, radius: f32, border: Option<(f32, Rgba)>) {
        self.scene.push(key, rect, None, Paint::Box { fill: Fill::Solid(fill), radius, border });
    }

    /// Words that are read, in a box as high as the lines they may take.
    pub(crate) fn words(&mut self, key: &str, rect: Rect, words: &str, style: TextStyle, role: Role) {
        let paint = Paint::Text { text: words.to_owned(), style };
        self.scene.push(key, rect, None, paint).access = Some(Access::new(role, words));
    }

    /// Words from `y` down, as many lines as they need up to the style's. Returns how high they are.
    pub(crate) fn flow(
        &mut self,
        text: &mut Text,
        key: &str,
        (x, y, w): (f32, f32, f32),
        words: &str,
        style: TextStyle,
    ) -> f32 {
        let height = text.measure(words, &style, w).height;
        self.words(key, Rect::new(x, y, w, height), words, style, Role::Text);
        height
    }

    /// One line in the middle of a box's height.
    pub(crate) fn line(&mut self, key: &str, rect: Rect, words: &str, style: TextStyle) {
        self.words(key, middle(rect, style.size * 1.3), words, style, Role::Text);
    }

    pub(crate) fn icon(&mut self, key: &str, rect: Rect, name: &str, color: Rgba) {
        self.scene.push(key, rect, None, Paint::Icon { name: name.to_owned(), color });
    }

    /// The next stop of the thumbstick. A group is a row.
    pub(crate) fn focus(&mut self, group: Option<&str>) -> Focus {
        self.order += 1;
        Focus { order: self.order, group: group.map(str::to_owned) }
    }

    /// The light over what the ray is on, and the stronger one while it is pressed.
    pub(crate) fn touch(&mut self, key: &str, rect: Rect, radius: f32) {
        let id = NodeId::of(key);
        for (name, when, strength) in [("hover", When::Hovered(id), 0.09), ("pressed", When::Pressed(id), 0.2)] {
            let fill = Fill::Solid(self.theme.text.with_opacity(strength));
            let paint = Paint::Box { fill, radius, border: None };
            self.scene.push(&format!("{key}/{name}"), rect, None, paint).when = when;
        }
    }

    /// Makes the node `key` something to press, found by the thumbstick in the row `group`.
    pub(crate) fn target(
        &mut self,
        key: &str,
        rect: Rect,
        radius: f32,
        fill: Rgba,
        border: Option<(f32, Rgba)>,
        press: (Action, Access, Option<&str>),
    ) {
        let (action, access, group) = press;
        let works = !access.disabled;
        let focus = self.focus(group);
        let paint = Paint::Box { fill: Fill::Solid(fill), radius, border };
        let node = self.scene.push(key, rect, None, paint);
        // What doesn't work can still be come to, to hear why.
        node.focus = Some(focus);
        node.action = works.then_some(action);
        node.access = Some(access);
        if works {
            self.touch(key, rect, radius);
        }
    }

    pub(crate) fn button(&mut self, text: &mut Text, key: &str, rect: Rect, group: Option<&str>, button: Button<'_>) {
        let theme = self.theme;
        let (mut fill, mut ink, mut border) = match button.look {
            Look::Plain => (theme.card, theme.text, Some((1.0, theme.border))),
            Look::Main => (theme.accent, theme.on_accent, None),
            Look::Danger => (theme.card, theme.danger, Some((1.0, theme.danger.with_opacity(0.6)))),
        };
        if !button.works {
            (fill, ink, border) =
                (theme.card.with_opacity(0.5), theme.text_secondary.with_opacity(0.7), Some((1.0, theme.border)));
        }
        let mut access = Access::new(button.role, button.spoken).disabled(!button.works);
        if let Some(on) = button.on {
            access = match button.role {
                Role::Radio | Role::Switch => access.checked(on),
                _ => access.selected(on),
            };
        }
        if button.live {
            self.target(key, rect, button.radius, fill, border, (button.action, access, group));
        } else {
            self.boxed(key, rect, fill, button.radius, border);
        }
        let style = TextStyle::new(button.size, ink).bold().centered();
        let line = button.size * 1.3;
        let side = (button.size * 1.25).round();
        match (button.icon, button.words.is_empty()) {
            (Some(name), true) => {
                let side = (button.size * 1.4).round();
                let place = Rect::new(rect.x + (rect.w - side) / 2.0, rect.y + (rect.h - side) / 2.0, side, side);
                self.icon(&format!("{key}/icon"), place, name, ink);
            }
            (Some(name), false) => {
                let wide = text.measure(button.words, &style, 10_000.0).width.ceil() + 2.0;
                let x = rect.x + (rect.w - side - 10.0 - wide) / 2.0;
                self.icon(&format!("{key}/icon"), Rect::new(x, rect.y + (rect.h - side) / 2.0, side, side), name, ink);
                let place = Rect::new(x + side + 10.0, rect.y + (rect.h - line) / 2.0, wide, line);
                let paint = Paint::Text { text: button.words.to_owned(), style };
                self.scene.push(&format!("{key}/words"), place, None, paint);
            }
            (None, _) => {
                let place = middle(rect, line);
                let paint = Paint::Text { text: button.words.to_owned(), style };
                self.scene.push(&format!("{key}/words"), place, None, paint);
            }
        }
    }

    /// The pill of a switch, on or off, with its knob.
    pub(crate) fn pill(&mut self, key: &str, x: f32, mid: f32, on: bool, works: bool) {
        let theme = self.theme;
        let rect = Rect::new(x, mid - 18.0, 64.0, 36.0);
        let fill = if on { theme.accent } else { theme.text_secondary.with_opacity(0.35) };
        self.boxed(&format!("{key}/pill"), rect, if works { fill } else { theme.border }, 18.0, None);
        let knob = Rect::new(if on { x + 32.0 } else { x + 4.0 }, mid - 14.0, 28.0, 28.0);
        let white = Rgba([255, 255, 255, if works { 255 } else { 140 }]);
        self.boxed(&format!("{key}/knob"), knob, white, 14.0, None);
    }
}

/// A box of a given height in the middle of another's.
pub(crate) fn middle(rect: Rect, height: f32) -> Rect {
    Rect::new(rect.x, rect.y + (rect.h - height) / 2.0, rect.w, height)
}

/// The colours of the cards that lie over the room, whatever the theme.
pub(crate) fn over_the_room() -> Theme {
    Theme {
        background: Rgba::TRANSPARENT,
        card: Rgba([31, 35, 44, 255]),
        border: Rgba([255, 255, 255, 34]),
        text: Rgba([232, 234, 240, 255]),
        text_secondary: Rgba([169, 175, 189, 255]),
        accent: Rgba([99, 52, 255, 255]),
        on_accent: Rgba([255, 255, 255, 255]),
        danger: Rgba([255, 92, 108, 255]),
        focus: Rgba([146, 113, 255, 255]),
        button: 10.0,
    }
}

/// The name over somebody's seat: their colour, their name, and what they're doing when there is something to say.
/// The picture is as large as the plate, and see-through around it.
pub fn name_plate(name: &str, colour: [u8; 3], state: &str, text: &mut Text) -> Scene {
    let theme = over_the_room();
    let big = TextStyle::new(BODY, theme.text).bold();
    let small = TextStyle::new(SECONDARY, theme.text_secondary);
    let wide = text.measure(name, &big, 10_000.0).width.max(text.measure(state, &small, 10_000.0).width);
    let room = wide.ceil().clamp(60.0, 360.0) + 2.0;
    let high = if state.is_empty() { 64.0 } else { 94.0 };
    let size = (room + 78.0, high);
    let mut ui = Ui::new("Name", size, &theme);
    ui.scene.background = Rgba::TRANSPARENT;
    let ground = Rgba([15, 17, 21, 210]);
    ui.boxed("plate", Rect::new(0.0, 0.0, size.0, size.1), ground, 24.0, Some((1.0, theme.border)));
    let [r, g, b] = colour;
    ui.boxed("plate/colour", Rect::new(22.0, high / 2.0 - 12.0, 24.0, 24.0), Rgba([r, g, b, 255]), 12.0, None);
    let top = if state.is_empty() { (high - BODY * 1.3) / 2.0 } else { 12.0 };
    ui.words("plate/name", Rect::new(58.0, top, room, BODY * 1.3), name, big, Role::Heading);
    if !state.is_empty() {
        ui.words("plate/state", Rect::new(58.0, 50.0, room, SECONDARY * 1.3), state, small, Role::Text);
    }
    ui.scene
}

/// The name of what a hand points at in the room: large words on a dark plate.
pub fn label(words: &str, text: &mut Text) -> Scene {
    let theme = over_the_room();
    let style = TextStyle::new(BODY, theme.text).bold().centered();
    let wide = text.measure(words, &style, 10_000.0).width.ceil() + 4.0;
    let size = (wide + 48.0, 64.0);
    let mut ui = Ui::new("Name", size, &theme);
    ui.scene.background = Rgba::TRANSPARENT;
    let whole = Rect::new(0.0, 0.0, size.0, size.1);
    ui.boxed("plate", whole, Rgba([15, 17, 21, 230]), 22.0, Some((1.0, theme.border)));
    ui.line("plate/name", Rect::new(24.0, 0.0, wide, size.1), words, style);
    ui.scene
}

const HINT_WIDTH: f32 = 820.0;
/// The column of what to do, beside what it does.
const HINT_WHAT: f32 = 276.0;
const HINT_ROW: f32 = 92.0;
/// Between a card's edge and what is on it.
const HINT_EDGE: f32 = 40.0;
/// The card's words are what a person reads before they know how anything works here: two lines of them in a row leave
/// as much room over and under them as a line's half.
const HINT_TEXT: f32 = 26.0;

/// The rows of a card of controls, from `top` down. Each takes up to two lines.
fn explain(ui: &mut Ui<'_>, top: f32, rows: &[(&str, &str)]) {
    let theme = ui.theme;
    let mut y = top;
    let mut measure = Text::default();
    for (at, (what, does)) in rows.iter().enumerate() {
        if at > 0 {
            ui.boxed(
                &format!("hint/{at}/rule"),
                Rect::new(HINT_EDGE, y, HINT_WIDTH - HINT_EDGE * 2.0, 1.0),
                theme.border,
                0.0,
                None,
            );
        }
        let strong = TextStyle::new(HINT_TEXT, theme.text).bold().lines(2);
        ui.line(&format!("hint/{at}/what"), Rect::new(HINT_EDGE, y, HINT_WHAT - 16.0, HINT_ROW), what, strong);
        let style = TextStyle::new(HINT_TEXT, theme.text_secondary).lines(2);
        let room = HINT_WIDTH - HINT_EDGE * 2.0 - HINT_WHAT;
        // Set in the middle whether it takes one line or two.
        let lines = if measure.measure(does, &style, room).lines > 1 { 2.0 } else { 1.0 };
        let place = middle(Rect::new(HINT_EDGE + HINT_WHAT, y, room, HINT_ROW), lines * HINT_TEXT * 1.3);
        ui.words(&format!("hint/{at}/does"), place, does, style, Role::Text);
        y += HINT_ROW;
    }
}

/// A card that explains some controls: what to do, and what it does.
pub fn hint(rows: &[(&str, &str)]) -> Scene {
    let theme = over_the_room();
    let size = (HINT_WIDTH, rows.len() as f32 * HINT_ROW + 24.0);
    let mut ui = Ui::new("Controls", size, &theme);
    ui.scene.background = Rgba::TRANSPARENT;
    ui.boxed("hint", Rect::new(0.0, 0.0, size.0, size.1), Rgba([15, 17, 21, 235]), 28.0, Some((1.0, theme.border)));
    explain(&mut ui, 12.0, rows);
    ui.scene
}

/// What the card's button does: the person has read it.
pub const UNDERSTOOD: &str = "understood";

/// The card shown the first time, for controllers or for bare hands.
pub fn first_steps(hands: bool, left_handed: bool, theme: &Theme) -> Scene {
    let main = if left_handed { "left" } else { "right" };
    let point = if hands {
        format!("Aim your {main} hand. A line shows where you are pointing.")
    } else {
        format!("Aim the {main} controller. A line shows where you are pointing.")
    };
    let rows: [(&str, &str); 4] = if hands {
        [
            ("Point", &point),
            ("Pinch", "Touch thumb and first finger together to choose."),
            ("Pinch and move", "Scroll a list, or carry a panel to a new place."),
            ("Palm to face, pinch", "With your left hand: opens the headset menu."),
        ]
    } else {
        [
            ("Point", &point),
            ("Trigger", "Chooses what you are pointing at."),
            ("Thumbstick", "Moves between buttons, and scrolls."),
            ("Menu button", "Or hold a thumbstick in: opens the headset menu."),
        ]
    };
    let title = if hands { "Using your hands" } else { "Using your controllers" };
    let top = 112.0;
    let after = top + rows.len() as f32 * HINT_ROW + 20.0;
    // For whom aiming a hand is hard: said here, as this is the one card everybody reads.
    let other = "Rather look than aim? Turn on Look to point:\nheadset menu, Comfort, Hands and eyes.";
    let foot = after + SECONDARY * 2.6 + 28.0;
    let mut ui = Ui::new(title, (HINT_WIDTH, foot + TARGET + HINT_EDGE), theme);
    let style = TextStyle::new(36.0, theme.text).bold().centered();
    ui.words("hint/title", Rect::new(HINT_EDGE, 40.0, HINT_WIDTH - HINT_EDGE * 2.0, 46.8), title, style, Role::Heading);
    explain(&mut ui, top, &rows);
    let style = TextStyle::new(SECONDARY, theme.text_secondary).centered().lines(2);
    ui.words(
        "hint/other",
        Rect::new(HINT_EDGE, after, HINT_WIDTH - HINT_EDGE * 2.0, SECONDARY * 2.6),
        other,
        style,
        Role::Text,
    );
    let rect = Rect::new((HINT_WIDTH - 260.0) / 2.0, foot, 260.0, TARGET);
    let button =
        Button { look: Look::Main, radius: 38.0, ..Button::new("Got it", Action::command("hint", UNDERSTOOD)) };
    ui.button(&mut Text::default(), "hint/done", rect, None, button);
    let id = NodeId::of("hint/done");
    ui.scene.default_focus = Some(id);
    ui.scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard::{self, Keyboard, Purpose};
    use crate::menu::{self, Menu, Person, Tab};
    use crate::prefs::Prefs;

    fn readable(scene: &Scene, degrees: f32) {
        for node in &scene.nodes {
            if let Paint::Text { text, style } = &node.paint {
                let high = style.size * 1.3 * degrees;
                assert!(high >= READ, "{text:?} is {high} degrees high");
            }
        }
    }

    #[test]
    fn every_word_of_the_headset_s_own_screens_is_large_enough_to_read() {
        let (theme, mut text) = (over_the_room(), Text::default());
        for hands in [false, true] {
            readable(&first_steps(hands, false, &theme), DEGREES);
        }
        let mut menu = Menu::new(Prefs::default());
        (menu.rates, menu.real, menu.eyes) = (vec![72, 90, 120], true, true);
        for people in [Vec::new(), vec![Person { name: "Kim".into(), colour: [1, 2, 3], state: "Paused".into() }]] {
            menu.people = people;
            for tab in Tab::ALL {
                menu.tab = tab;
                readable(&menu.scene(&theme, &mut text), DEGREES * menu::LARGER);
            }
        }
        for purpose in [Purpose::Words, Purpose::Password, Purpose::Code, Purpose::Address] {
            let keyboard = Keyboard::new("en", purpose, "Name");
            readable(&keyboard.scene(&theme, &mut text), keyboard::DEGREES);
        }
        readable(&name_plate("Kim", [1, 2, 3], "Paused", &mut text), NAME_DEGREES);
    }

    /// A millimetre seen at a metre, in degrees.
    const DMM: f32 = 0.057_295_78;

    fn sized(scene: &Scene, degrees: f32) {
        for node in &scene.nodes {
            if let Paint::Text { text, style } = &node.paint {
                let size = style.size * degrees / DMM;
                assert!(size >= 16.0, "{text:?} is {size} mm at a meter");
            }
            if node.action.is_some() {
                let (wide, high) = (node.rect.w * degrees / DMM, node.rect.h * degrees / DMM);
                assert!(wide.min(high) >= 64.0, "{:?} is {wide} by {high}", node.access);
            }
        }
    }

    #[test]
    fn the_headset_s_own_screens_have_the_headset_s_sizes() {
        let (theme, mut text) = (over_the_room(), Text::default());
        for hands in [false, true] {
            sized(&first_steps(hands, false, &theme), DEGREES);
        }
        let mut menu = Menu::new(Prefs::default());
        (menu.rates, menu.real, menu.eyes) = (vec![72, 90, 120], true, true);
        for tab in Tab::ALL {
            menu.tab = tab;
            sized(&menu.scene(&theme, &mut text), DEGREES * menu::LARGER);
        }
        for purpose in [Purpose::Words, Purpose::Password, Purpose::Code, Purpose::Address] {
            sized(&Keyboard::new("en", purpose, "Name").scene(&theme, &mut text), keyboard::DEGREES);
        }
    }
}
