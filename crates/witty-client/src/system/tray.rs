//! The icon in the tray of Windows and in the menu bar of a Mac.

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::computer::mark;
use super::{Heard, Inbox, Now};

const SIDE: u32 = 32;

pub struct Tray {
    icon: TrayIcon,
    play: MenuItem,
    next: MenuItem,
    previous: MenuItem,
}

/// Hears what is chosen in the app's menus: the icon's, and a Mac's menu bar.
pub(super) fn listen() {
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|event: MenuEvent| {
        let heard = match event.id().as_ref() {
            "show" => Heard::Front,
            "play" => Heard::PlayPause,
            "next" => Heard::Next,
            "previous" => Heard::Previous,
            "quit" => Heard::Quit,
            "size" => Heard::Words(0),
            "larger" => Heard::Words(1),
            "smaller" => Heard::Words(-1),
            "full" => Heard::Full,
            "settings" => Heard::Go("native:settings"),
            "this-app" => Heard::Go("native:this-app"),
            "credits" => Heard::Go("native:credits"),
            "servers" => Heard::Servers,
            "away" => Heard::Go("/away"),
            "paste" => Heard::Paste,
            "help" => Heard::Go("native:help"),
            "keys" => Heard::Go("native:keys"),
            "copy-diagnostics" => Heard::Go("native:copy-diagnostics"),
            "open-logs" => Heard::Go("native:open-logs"),
            _ => return,
        };
        Inbox::shared().put(heard);
    })));
}

impl Tray {
    pub fn new() -> Result<Self, String> {
        let menu = Menu::new();
        let item = |id: &str, words: &str, on: bool| MenuItem::with_id(id, words, on, None);
        let (show, play, previous, next, quit) = (
            item("show", "Show WittyMediaClient", true),
            item("play", "Play", false),
            item("previous", "Previous", false),
            item("next", "Next", false),
            item("quit", "Quit", true),
        );
        let lines = [PredefinedMenuItem::separator(), PredefinedMenuItem::separator()];
        menu.append_items(&[&show, &lines[0], &play, &previous, &next, &lines[1], &quit])
            .map_err(|error| error.to_string())?;
        listen();
        TrayIconEvent::set_event_handler(Some(|event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                Inbox::shared().put(Heard::Front);
            }
        }));
        let picture = Icon::from_rgba(mark(SIDE), SIDE, SIDE).map_err(|error| error.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .with_tooltip("WittyMediaClient")
            .with_icon(picture)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self { icon, play, next, previous })
    }

    pub fn now(&mut self, now: Option<&Now>) {
        self.play.set_enabled(now.is_some());
        self.play.set_text(if now.is_some_and(|now| now.playing) { "Pause" } else { "Play" });
        self.previous.set_enabled(now.is_some_and(|now| now.previous));
        self.next.set_enabled(now.is_some_and(|now| now.next));
        let words = now.map_or_else(|| "WittyMediaClient".to_owned(), |now| now.title.clone());
        if let Err(error) = self.icon.set_tooltip(Some(words)) {
            log::debug!("The tray's words: {error}");
        }
    }
}
