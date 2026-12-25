//! The icon in the tray of a Linux or BSD desktop, by the StatusNotifierItem its panels read.

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem};

use super::computer::mark;
use super::{Heard, Inbox, Now};

const SIDE: u32 = 32;

#[derive(Default)]
struct Shown {
    title: Option<String>,
    playing: bool,
    next: bool,
    previous: bool,
}

pub struct Tray(Handle<Shown>);

impl Tray {
    pub fn new() -> Result<Self, String> {
        // A Flatpak may not take the name of its own that an icon usually has.
        let sandbox = std::path::Path::new("/.flatpak-info").exists();
        Shown::default().disable_dbus_name(sandbox).spawn().map(Self).map_err(|error| error.to_string())
    }

    pub fn now(&mut self, now: Option<&Now>) {
        let shown = Shown {
            title: now.map(|now| now.title.clone()),
            playing: now.is_some_and(|now| now.playing),
            next: now.is_some_and(|now| now.next),
            previous: now.is_some_and(|now| now.previous),
        };
        self.0.update(|tray| *tray = shown);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.0.shutdown();
    }
}

fn item(words: &str, on: bool, says: fn() -> Heard) -> MenuItem<Shown> {
    StandardItem {
        label: words.into(),
        enabled: on,
        activate: Box::new(move |_| Inbox::shared().put(says())),
        ..StandardItem::default()
    }
    .into()
}

impl ksni::Tray for Shown {
    fn id(&self) -> String {
        "wittymediaclient".into()
    }

    fn title(&self) -> String {
        self.title.clone().unwrap_or_else(|| "WittyMediaClient".into())
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        // The panel wants the opacity first.
        let mut data = mark(SIDE);
        data.chunks_exact_mut(4).for_each(|dot| dot.rotate_right(1));
        vec![Icon { width: SIDE as i32, height: SIDE as i32, data }]
    }

    fn activate(&mut self, _: i32, _: i32) {
        Inbox::shared().put(Heard::Front);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            item("Show WittyMediaClient", true, || Heard::Front),
            MenuItem::Separator,
            item(if self.playing { "Pause" } else { "Play" }, self.title.is_some(), || Heard::PlayPause),
            item("Previous", self.previous, || Heard::Previous),
            item("Next", self.next, || Heard::Next),
            MenuItem::Separator,
            item("Quit", true, || Heard::Quit),
        ]
    }
}
