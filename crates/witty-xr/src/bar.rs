//! The row of buttons under the app's panel, for what belongs to the panel and not to the app.

use witty_paint::Text;
use witty_scene::{Access, Action, Rect, Rgba, Role, Scene, Theme};

use crate::plate::{Button, Ui, outline};

/// The picture's size in points.
pub const SIZE: (f32, f32) = (620.0, 84.0);
/// The same with the two that scroll, for whoever has only their eyes.
pub const WIDER: (f32, f32) = (788.0, 84.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Back,
    Keyboard,
    /// The handle: hold it to carry the panel.
    Handle,
    Recentre,
    Menu,
    /// Scrolls the panel.
    Up,
    Down,
}

const ALL: [(Did, &str, &str); 7] = [
    (Did::Up, "up", "Scroll up"),
    (Did::Back, "back", "Back"),
    (Did::Keyboard, "keyboard", "Keyboard"),
    (Did::Handle, "handle", "Hold to move the panel"),
    (Did::Recentre, "recentre", "Bring everything in front of me"),
    (Did::Menu, "menu", "Headset menu"),
    (Did::Down, "down", "Scroll down"),
];

const BACK: &str = "outline:M14.5 5L7.5 12L14.5 19L16.6 16.9L11.7 12L16.6 7.1Z";
const KEYS: &str = "outline:M3 6H21V18H3Z M5 8V16H19V8Z M6.5 9.5H8.5V11.5H6.5Z M10 9.5H12V11.5H10Z M13.5 9.5H15.5V11.5H13.5Z \
    M8 13H16V14.8H8Z";
const CENTRE: &str =
    "outline:M11 2H13V7H11Z M11 17H13V22H11Z M2 11H7V13H2Z M17 11H22V13H17Z M12 9.5L14.5 12L12 14.5L9.5 12Z";

const UP: &str = "outline:M12 5L21 14L18.8 16.2L12 9.4L5.2 16.2L3 14Z";
const DOWN: &str = "outline:M12 19L21 10L18.8 7.8L12 14.6L5.2 7.8L3 10Z";

/// With `scrolls` it has the two that scroll, at its ends.
pub fn scene(theme: &Theme, text: &mut Text, scrolls: bool) -> Scene {
    let size = if scrolls { WIDER } else { SIZE };
    let mut ui = Ui::new("Panel", size, theme);
    ui.scene.background = Rgba::TRANSPARENT;
    ui.boxed(
        "ground",
        Rect::new(0.0, 0.0, size.0, size.1),
        theme.card.with_opacity(0.94),
        size.1 / 2.0,
        Some((1.0, theme.border)),
    );
    let shown = ALL.into_iter().filter(|(what, ..)| scrolls || !matches!(what, Did::Up | Did::Down));
    let mut x = 32.0;
    for (what, name, spoken) in shown {
        let width = if what == Did::Handle { 220.0 } else { 68.0 };
        let rect = Rect::new(x, 8.0, width, 68.0);
        let action = Action::command("bar", name);
        if what == Did::Handle {
            let access = Access::new(Role::Button, spoken);
            ui.target(name, rect, 34.0, Rgba::TRANSPARENT, None, (action, access, Some("bar")));
            let line = Rect::new(x + 30.0, 38.0, width - 60.0, 8.0);
            ui.boxed("handle/line", line, theme.text_secondary, 4.0, None);
        } else {
            let icon = match what {
                Did::Back => BACK,
                Did::Keyboard => KEYS,
                Did::Recentre => CENTRE,
                Did::Up => UP,
                Did::Down => DOWN,
                _ => outline::HEADSET,
            };
            let button = Button { spoken, icon: Some(icon), radius: 34.0, ..Button::new("", action) };
            ui.button(text, name, rect, Some("bar"), button);
        }
        x += width + 16.0;
    }
    ui.scene
}

pub fn did(action: &Action) -> Option<Did> {
    let Action::Command { op, item, .. } = action else { return None };
    ALL.into_iter().find(|(_, name, _)| op == "bar" && name == item).map(|(what, ..)| what)
}
