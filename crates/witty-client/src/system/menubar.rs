//! The menu bar of a Mac. Its Edit menu takes no keys: the fields are drawn by the app and do them themselves.

use tray_icon::menu::accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers};
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

const NAME: &str = "WittyMediaClient";

pub struct Bar {
    // The menus live as long as this does.
    _menu: Menu,
}

impl Bar {
    pub fn new() -> Result<Self, String> {
        let key = |code: Code| Some(Accelerator::new(CMD_OR_CTRL, code));
        let item = |id: &str, words: &str, key: Option<Accelerator>| MenuItem::with_id(id, words, true, key);
        let line = PredefinedMenuItem::separator;
        let app = Submenu::with_items(
            NAME,
            true,
            &[
                &item("credits", "About WittyMediaClient", None),
                &line(),
                &item("settings", "Settings…", key(Code::Comma)),
                &item("this-app", "This app…", None),
                &line(),
                &PredefinedMenuItem::services(None),
                &line(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &line(),
                // The system's own would end the app without its place being kept.
                &item("quit", "Quit WittyMediaClient", key(Code::KeyQ)),
            ],
        );
        // No key equivalent: the fields are the app's own and take their keys themselves, Command and V among them.
        let edit = Submenu::with_items("Edit", true, &[&item("paste", "Paste", None)]);
        let full = Accelerator::new(Modifiers::META | Modifiers::CONTROL, Code::KeyF);
        let view = Submenu::with_items(
            "View",
            true,
            &[
                &item("size", "Actual Size", key(Code::Digit0)),
                &item("larger", "Zoom In", key(Code::Equal)),
                &item("smaller", "Zoom Out", key(Code::Minus)),
                &line(),
                &item("full", "Full Screen", Some(full)),
            ],
        );
        let server = Submenu::with_items(
            "Server",
            true,
            &[&item("servers", "Change or Manage Servers…", None), &item("away", "Away from Home…", None)],
        );
        let window = Submenu::with_items(
            "Window",
            true,
            &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::maximize(None)],
        );
        let help = Submenu::with_items(
            "Help",
            true,
            &[
                &item("help", "Help and Diagnostics", None),
                &item("keys", "Keyboard Shortcuts", None),
                &line(),
                &item("copy-diagnostics", "Copy Diagnostic Information", None),
                &item("open-logs", "Open Logs Folder", None),
            ],
        );
        let made = |menu: Result<Submenu, _>| menu.map_err(|error: tray_icon::menu::Error| error.to_string());
        let edit = made(edit)?;
        let (app, view, server, window, help) = (made(app)?, made(view)?, made(server)?, made(window)?, made(help)?);
        let menu =
            Menu::with_items(&[&app, &edit, &view, &server, &window, &help]).map_err(|error| error.to_string())?;
        super::tray::listen();
        menu.init_for_nsapp();
        window.set_as_windows_menu_for_nsapp();
        help.set_as_help_menu_for_nsapp();
        Ok(Self { _menu: menu })
    }
}
