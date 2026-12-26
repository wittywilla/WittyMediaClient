//! The row of buttons under the app's panel, for what belongs to the panel and not to the app.

use witty_paint::Text;
use witty_scene::{Access, Action, Rect, Rgba, Role, Scene, Theme};

use crate::plate::{Button, Ui, outline};

/// The picture's size in points.
pub const SIZE: (f32, f32) = (620.0, 84.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Back,
    Keyboard,
    /// The handle: hold it to carry the panel.
    Handle,
    Recentre,
    Menu,
}

const ALL: [(Did, &str, &str); 5] = [
    (Did::Back, "back", "Back"),
    (Did::Keyboard, "keyboard", "Keyboard"),
    (Did::Handle, "handle", "Hold to move the panel"),
    (Did::Recentre, "recentre", "Bring everything in front of me"),
    (Did::Menu, "menu", "Headset menu"),
];

const BACK: &str = "outline:M14.5 5L7.5 12L14.5 19L16.6 16.9L11.7 12L16.6 7.1Z";
const KEYS: &str = "outline:M3 6H21V18H3Z M5 8V16H19V8Z M6.5 9.5H8.5V11.5H6.5Z M10 9.5H12V11.5H10Z M13.5 9.5H15.5V11.5H13.5Z \
    M8 13H16V14.8H8Z";
const CENTRE: &str =
    "outline:M11 2H13V7H11Z M11 17H13V22H11Z M2 11H7V13H2Z M17 11H22V13H17Z M12 9.5L14.5 12L12 14.5L9.5 12Z";

pub fn scene(theme: &Theme, text: &mut Text) -> Scene {
    let mut ui = Ui::new("Panel", SIZE, theme);
    ui.scene.background = Rgba::TRANSPARENT;
    ui.boxed(
        "ground",
        Rect::new(0.0, 0.0, SIZE.0, SIZE.1),
        theme.card.with_opacity(0.94),
        SIZE.1 / 2.0,
        Some((1.0, theme.border)),
    );
    let widths = [68.0, 68.0, 220.0, 68.0, 68.0];
    let mut x = (SIZE.0 - widths.iter().sum::<f32>() - 4.0 * 16.0) / 2.0;
    for ((what, name, spoken), width) in ALL.into_iter().zip(widths) {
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
