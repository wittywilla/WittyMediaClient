//! The game's menu: what each of its pages has, and what its tiles do. Drawn by `screens/games.rs`.

use serde_json::json;

use super::keys::{SELECT, START};
use super::link::Line;
use super::play::{Apart, Game, Page, Sure};

/// What a tile does.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Resume,
    Open(Page),
    QuickSave,
    QuickLoad,
    Hurry,
    Rewind,
    Screenshot,
    Press(u8),
    Touch,
    Arrange,
    Numbers,
    Mute,
    Louder(f64),
    Keep(&'static str, serde_json::Value),
    Line(Option<Line>),
    Disc(usize),
    /// The two screens change places, or are laid out this way.
    Screens(Option<String>),
    NewSave,
    SaveIn(i64),
    LoadNow(i64),
    Named,
    NextPlayer(usize),
    /// A port and what is to be in it.
    Plug(u8, u32),
    Code,
    Join,
    SaveCard,
    ChooseCard,
    Friend(usize),
    Free(usize),
    Leave(&'static str),
    Quit(bool),
    Yes,
    Back,
}

/// One tile of the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub words: String,
    pub detail: String,
    /// For something that is on or off, or one of several.
    pub on: Option<bool>,
    pub works: bool,
    /// A save's picture.
    pub picture: Option<String>,
    /// It loses something.
    pub danger: bool,
    pub does: Do,
}

/// A page of the menu, ready to be drawn.
pub struct Sheet {
    pub title: String,
    pub note: String,
    /// What is typed, on the page that names a save.
    pub field: Option<String>,
    pub tiles: Vec<Tile>,
    /// Where focus starts.
    pub first: usize,
}

fn tile(words: impl Into<String>, does: Do) -> Tile {
    Tile {
        words: words.into(),
        detail: String::new(),
        on: None,
        works: true,
        picture: None,
        danger: false,
        does,
    }
}

impl Tile {
    fn detail(self, detail: impl Into<String>) -> Self {
        Self { detail: detail.into(), ..self }
    }

    fn on(self, on: bool) -> Self {
        Self { on: Some(on), ..self }
    }

    fn danger(self) -> Self {
        Self { danger: true, ..self }
    }

    fn works(self, works: bool) -> Self {
        Self { works, ..self }
    }
}

/// How long ago, in words.
pub(crate) fn ago(at: i64, now: i64) -> String {
    // The module counts in milliseconds, or in seconds for what an older game was kept with.
    let at = if at > 100_000_000_000 { at / 1000 } else { at };
    let some = |count: i64, one: &str| format!("{count} {one}{} ago", if count == 1 { "" } else { "s" });
    match now - at {
        _ if at <= 0 => String::new(),
        ..60 => "Just now".into(),
        gone @ 60..3600 => some(gone / 60, "minute"),
        gone @ 3600..86_400 => some(gone / 3600, "hour"),
        gone => some(gone / 86_400, "day"),
    }
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

/// How full a controller is, said as low from a fifth down.
pub fn battery(full: Option<(u8, bool)>) -> String {
    match full {
        Some((full, true)) => format!("Battery {full}%, charging"),
        Some((full, false)) if full <= 20 => format!("Battery {full}%, low"),
        Some((full, false)) => format!("Battery {full}%"),
        None => String::new(),
    }
}

/// How to get back to the menu, by what the device is held with.
fn opens_again(device: &str) -> &'static str {
    match device {
        "tv" => "To open this menu again: hold Start, press Start with Select, or press Back on the remote.",
        "desktop" => "To open this menu again: hold Start on a controller, press Start with Select, or press Escape.",
        _ => "To open this menu again: tap Menu, hold Start on a controller, or press Start with Select.",
    }
}

impl Game {
    /// The page of the menu that is open.
    pub fn sheet(&self) -> Option<Sheet> {
        let page = self.menu.as_ref()?;
        let title = |title: &str, tiles: Vec<Tile>| Sheet {
            title: title.into(),
            note: String::new(),
            field: None,
            tiles,
            first: 0,
        };
        Some(match page {
            Page::Main => {
                let own = battery(self.power);
                let mut note =
                    if own.is_empty() { "Paused".to_owned() } else { format!("Paused · This device: {own}") };
                if self.menus == 1 {
                    note = format!("{note}\n{}", opens_again(self.device()));
                }
                Sheet { note, ..title(self.name(), self.main_tiles()) }
            }
            Page::Load => {
                let tiles: Vec<Tile> = self
                    .saves
                    .iter()
                    .map(|save| {
                        let does = if save.own() { Do::Open(Page::One(save.slot)) } else { self.load(save.slot) };
                        Tile { picture: self.thumb(save), ..tile(save.title(), does).detail(ago(save.updated_at, now())) }
                    })
                    .collect();
                let note = if tiles.is_empty() { "Nothing is saved yet." } else { "Choose a save." };
                Sheet { note: note.into(), ..with_back(title("Load state", tiles)) }
            }
            Page::Save => {
                let mut tiles = vec![tile("New save", Do::NewSave).detail("In the next free slot")];
                tiles.extend(self.saves.iter().filter(|save| save.own()).map(|save| Tile {
                    picture: self.thumb(save),
                    ..tile(save.title(), Do::SaveIn(save.slot)).detail(ago(save.updated_at, now()))
                }));
                Sheet { note: "Make a new save, or replace one.".into(), ..with_back(title("Save state", tiles)) }
            }
            Page::One(slot) => {
                let name = self.save(*slot).map(|save| save.title()).unwrap_or_default();
                let words = self.save(*slot).map(|save| save.name.clone()).unwrap_or_default();
                let tiles = vec![
                    tile("Play from here", self.load(*slot)),
                    tile("Save over it", Do::SaveIn(*slot)),
                    tile("Rename", Do::Open(Page::Name { slot: *slot, new: false, words })),
                    tile("Delete", Do::Open(Page::Sure(Sure::Delete(*slot)))).danger(),
                ];
                with_back(title(&name, tiles))
            }
            Page::Name { new, words, .. } => {
                let tiles = vec![tile("Save", Do::Named), tile("Cancel", Do::Back)];
                let note = if *new { "A name is optional." } else { "Without a name it is called by its slot." };
                Sheet { note: note.into(), field: Some(words.clone()), ..title("Name this save", tiles) }
            }
            Page::Discs => {
                let at = usize::try_from(self.session.disc).unwrap_or(0);
                let discs = self.session.discs().into_iter().enumerate();
                let tiles = discs.map(|(disc, name)| tile(name, Do::Disc(disc)).on(disc == at)).collect();
                Sheet { first: at, ..with_back(title("Change disc", tiles)) }
            }
            Page::Card => {
                let mut tiles = vec![tile("Save a copy to this device", Do::SaveCard)];
                if crate::picker::takes(&[".srm".to_owned()]) {
                    tiles.push(tile("Put a file in its place", Do::ChooseCard).detail("Closes and restarts the game"));
                }
                let note = "What the game itself saved to its cartridge or memory card.";
                Sheet { note: note.into(), ..with_back(title("The game’s own save", tiles)) }
            }
            Page::Code { words } => {
                let tiles = vec![tile("Join", Do::Join), tile("Cancel", Do::Back)];
                let note = "Your own game is saved and closed first.";
                Sheet { note: note.into(), field: Some(words.clone()), ..title("Join a game", tiles) }
            }
            Page::Connection => with_back(title("Connection", self.connection_tiles())),
            Page::Picture => with_back(title("Picture and sound", self.picture_tiles())),
            Page::Players => {
                let code = &self.table.code;
                let note = if self.apart.is_some() {
                    "Pick up another controller to play together here.".to_owned()
                } else if self.seat.is_some() {
                    "You play in someone else’s game.".to_owned()
                } else if code.is_empty() {
                    "Pick up another controller to play together here, or let others join from their own device.".into()
                } else {
                    format!("Others join with this code: {code}")
                };
                Sheet { note, ..with_back(title("Players", self.player_tiles())) }
            }
            Page::Kind(port) => {
                let one = self.session.devices.iter().find(|one| one.port == *port);
                let tiles = one.map_or_else(Vec::new, |one| {
                    let kinds = one.types.iter();
                    kinds.map(|kind| tile(kind.name.clone(), Do::Plug(*port, kind.id)).on(kind.id == one.current)).collect()
                });
                let first = one.and_then(|one| one.types.iter().position(|kind| kind.id == one.current)).unwrap_or(0);
                let note = "What this game’s emulator offers for this player.";
                let title = format!("Player {}: kind of controller", u16::from(*port) + 1);
                with_back(Sheet { title, note: note.into(), field: None, tiles, first })
            }
            Page::Sure(sure) => self.sure_sheet(*sure),
        })
    }

    fn name(&self) -> &str {
        if self.item.title.is_empty() { &self.session.title } else { &self.item.title }
    }

    fn load(&self, slot: i64) -> Do {
        if self.values.on("states.confirm", false) {
            Do::Open(Page::Sure(Sure::Load(slot)))
        } else {
            Do::LoadNow(slot)
        }
    }

    /// The menu of a PC's game or an emulator's: no console's saves or states.
    fn apart_tiles(&self) -> Vec<Tile> {
        let pc = matches!(self.apart, Some(Apart::Pc(_)));
        let mut tiles = vec![tile("Resume", Do::Resume)];
        tiles.push(tile("Press Back", Do::Press(SELECT)));
        tiles.push(tile("Press Start", Do::Press(START)));
        tiles.push(tile("Players", Do::Open(Page::Players)).detail("Controllers"));
        // A TV has nothing to touch.
        if self.device() != "tv" {
            let shown = self.touch_shown();
            tiles.push(tile(if shown { "Hide touch controls" } else { "Show touch controls" }, Do::Touch));
            tiles.push(tile("Arrange touch controls", Do::Arrange));
        }
        tiles.push(tile("Picture and sound", Do::Open(Page::Picture)));
        tiles.push(tile("Connection numbers", Do::Numbers).on(self.numbers));
        if pc {
            tiles.push(tile("Leave", Do::Quit(false)).detail("The game keeps running on the PC"));
            tiles.push(tile("End the game", Do::Open(Page::Sure(Sure::End))).detail("Closes it on the PC").danger());
        } else {
            tiles.push(tile("Stop the game", Do::Open(Page::Sure(Sure::End))).danger());
        }
        tiles
    }

    fn main_tiles(&self) -> Vec<Tile> {
        if self.apart.is_some() {
            return self.apart_tiles();
        }
        let own = self.seat.is_none();
        let mut tiles = vec![tile("Resume", Do::Resume)];
        if own {
            tiles.push(tile("Save state", Do::Open(Page::Save)));
            tiles.push(tile("Load state", Do::Open(Page::Load)).works(!self.saves.is_empty()));
            tiles.push(tile("Quick save", Do::QuickSave));
            tiles.push(tile("Quick load", Do::QuickLoad));
            tiles.push(tile("Rewind", Do::Rewind).detail("A few seconds back"));
        }
        if self.can_hurry() {
            let fast = self.speed > 1.0;
            tiles.push(tile(if fast { "Normal speed" } else { "Fast-forward" }, Do::Hurry));
        }
        let bits = |id: u8| self.controls.controls.iter().any(|control| control.id == id && !control.is_stick());
        for (id, words) in [(SELECT, "Press Select"), (START, "Press Start")] {
            if bits(id) {
                tiles.push(tile(words, Do::Press(id)));
            }
        }
        if own && !self.session.discs().is_empty() {
            tiles.push(tile("Change disc", Do::Open(Page::Discs)));
        }
        tiles.push(tile("Players", Do::Open(Page::Players)).detail("Controllers and friends"));
        if !self.controls.controls.is_empty() && self.device() != "tv" {
            let shown = self.touch_shown();
            tiles.push(tile(if shown { "Hide touch controls" } else { "Show touch controls" }, Do::Touch));
            tiles.push(tile("Arrange touch controls", Do::Arrange));
        }
        if let Some(screens) = self.session.screens.as_ref().filter(|_| own) {
            tiles.push(tile("Swap screens", Do::Screens(None)).on(screens.swapped));
            for layout in &screens.layouts {
                let words = match layout.as_str() {
                    "stacked" => "One screen above the other",
                    "side" => "Screens side by side",
                    "big" => "One screen large",
                    "single" => "One screen only",
                    _ => continue,
                };
                tiles.push(tile(words, Do::Screens(Some(layout.clone()))).on(*layout == screens.layout));
            }
        }
        tiles.push(tile("Picture and sound", Do::Open(Page::Picture)));
        tiles.push(tile("Connection", Do::Open(Page::Connection)));
        if own {
            tiles.push(tile("The game’s own save", Do::Open(Page::Card)).detail("Memory card or cartridge"));
        }
        if own {
            tiles.push(tile("Keep a picture", Do::Screenshot).detail("In Memories"));
            tiles.push(tile("Memories", Do::Leave("memories")).detail("Saves the game first"));
            tiles.push(tile("Start over", Do::Open(Page::Sure(Sure::Reset))).danger());
            tiles.push(tile("Save and quit", Do::Quit(true)));
            let quit = tile("Quit without saving", Do::Open(Page::Sure(Sure::QuitUnsaved)));
            tiles.push(quit.detail("Unsaved progress is lost").danger());
        } else {
            tiles.push(tile("Leave the game", Do::Quit(false)));
        }
        tiles
    }

    fn connection_tiles(&self) -> Vec<Tile> {
        let line = |words: &str, line: Option<Line>| tile(words, Do::Line(line)).on(self.chosen_line == line);
        let mut tiles = vec![
            line("Automatic", None).detail("Recommended"),
            line("WebRTC", Some(Line::Direct)).detail("Lowest latency"),
            line("WebSocket, H.264", Some(Line::Socket)),
            line("WebSocket, JPEG", Some(Line::Pictures)).detail("Most compatible"),
            tile("Connection numbers", Do::Numbers).detail("Shown while playing").on(self.numbers),
        ];
        let now = self.values.words("emulation.latency");
        for (words, key) in [("Fastest", "fastest"), ("Balanced", "balanced"), ("Steady", "steady")] {
            let on = now == key || now.is_empty() && key == "balanced";
            tiles.push(tile(words, Do::Keep("emulation.latency", json!(key))).detail("Pace of the picture").on(on));
        }
        tiles
    }

    fn picture_tiles(&self) -> Vec<Tile> {
        let mut tiles = Vec::new();
        let choice = |key: &'static str, words: &str, to: &str, detail: &str, usual: &str| {
            let now = self.values.words(key);
            let on = now == to || now.is_empty() && to == usual;
            tile(words, Do::Keep(key, json!(to))).detail(detail).on(on)
        };
        for (words, to) in
            [("As the game says", "original"), ("4:3", "4:3"), ("16:9", "16:9"), ("Pixels", "square"), ("Fill the screen", "stretch")]
        {
            tiles.push(choice("display.aspect", words, to, "Shape", "original"));
        }
        let whole = self.values.on("display.integer", false);
        tiles.push(tile("Whole steps", Do::Keep("display.integer", json!(!whole))).detail("Sharp, even pixels").on(whole));
        for (words, to) in [("Not turned", "0"), ("A quarter turn", "90"), ("Half a turn", "180"), ("Three quarters", "270")] {
            tiles.push(choice("display.rotate", words, to, "Turned", "0"));
        }
        let volume = format!("{:.0}%", self.values.number("audio.volume", 1.0) * 100.0);
        tiles.push(tile("Louder", Do::Louder(10.0)).detail(volume.clone()));
        tiles.push(tile("Quieter", Do::Louder(-10.0)).detail(volume));
        tiles.push(tile("Sound", Do::Mute).on(!self.muted));
        for (words, to) in [("Soonest", "lowest"), ("Balanced", "balanced"), ("Smoothest", "smooth")] {
            tiles.push(choice("audio.latency", words, to, "Sound delay", "balanced"));
        }
        tiles
    }

    fn player_tiles(&self) -> Vec<Tile> {
        let mut tiles = Vec::new();
        for (at, (name, port, full)) in self.hooked().into_iter().enumerate() {
            let name = if name.is_empty() { "A controller".to_owned() } else { name };
            let more = battery(full);
            let detail = if more.is_empty() { format!("Player {}", port + 1) } else { format!("Player {} · {more}", port + 1) };
            tiles.push(tile(name, Do::NextPlayer(at)).detail(detail).works(self.seat.is_none()));
        }
        let own = self.seat.is_none();
        if own && self.apart.is_none() {
            for one in self.session.devices.iter().filter(|one| one.types.len() > 1) {
                let words = format!("Player {} has plugged in", u16::from(one.port) + 1);
                tiles.push(tile(words, Do::Open(Page::Kind(one.port))).detail(one.plugged()));
            }
        }
        for (at, holder) in self.table.seats.iter().enumerate() {
            let what = if holder.seat > 0 { format!("Player {}", holder.seat) } else { "Watches".into() };
            let detail = if own { format!("{what} · take out of the game") } else { what };
            tiles.push(tile(holder.name.clone(), Do::Free(at)).detail(detail).works(own));
        }
        if self.apart.is_none() {
            let words = String::new();
            tiles.push(tile("Join with a code", Do::Open(Page::Code { words })).detail("Another person’s game"));
        }
        if own && self.apart.is_none() {
            tiles.push(tile("Let others join", Do::Code).detail("Makes a code"));
            for (at, friend) in self.friends.iter().enumerate().take(24) {
                let state = match friend.state.as_str() {
                    "playing" => "Playing",
                    "online" => "Online",
                    "away" => "Away",
                    _ => "Offline",
                };
                tiles.push(tile(format!("Invite {}", friend.name), Do::Friend(at)).detail(state));
            }
            tiles.push(tile("Together", Do::Leave("together")).detail("Saves the game first"));
        }
        tiles
    }

    fn sure_sheet(&self, sure: Sure) -> Sheet {
        let named = |slot: i64| self.save(slot).map(|save| save.title()).unwrap_or_else(|| format!("Slot {slot}"));
        let (title, note, yes) = match sure {
            Sure::QuitUnsaved => (
                "Quit without saving?".to_owned(),
                "Everything since your last save is lost. The game’s own saves are kept.",
                "Quit without saving",
            ),
            Sure::SaveFailed => (
                "The game couldn’t be saved".to_owned(),
                "It still runs. Quitting now loses everything since your last save.",
                "Quit without saving",
            ),
            Sure::Reset => (
                "Start the game over?".to_owned(),
                "A save is made first, so you can go back to where you are now.",
                "Start over",
            ),
            Sure::Replace(slot) => (format!("Replace “{}”?", named(slot)), "What was saved there is lost.", "Replace"),
            Sure::Load(slot) => (
                format!("Load “{}”?", named(slot)),
                "Where you are now is kept as “Before the last load”.",
                "Load",
            ),
            Sure::Card => (
                "Replace the game’s own save?".to_owned(),
                "What the game had saved is lost. The game closes, and starts from its title screen.",
                "Replace",
            ),
            Sure::End => (
                "Close the game?".to_owned(),
                "Whatever it hasn’t saved itself is lost.",
                "Close the game",
            ),
            Sure::Delete(slot) => (format!("Delete “{}”?", named(slot)), "It can’t be brought back.", "Delete"),
        };
        let no = if sure == Sure::SaveFailed { "Keep playing" } else { "Cancel" };
        let danger = !matches!(sure, Sure::Load(_));
        let does = if sure == Sure::SaveFailed { Do::Resume } else { Do::Back };
        let yes = Tile { danger, ..tile(yes, Do::Yes) };
        // Focus starts at no: nothing is lost unless it was meant.
        Sheet { title, note: note.into(), field: None, tiles: vec![yes, tile(no, does)], first: 1 }
    }

    /// Does what the tile in this place does.
    pub fn press_tile(&mut self, at: usize) {
        let Some(does) = self.tiles.get(at).cloned() else { return };
        match does {
            Do::Resume => self.close_menu(),
            Do::Open(page) => self.open_page(page),
            Do::QuickSave => {
                self.close_menu();
                self.quick_save();
            }
            Do::QuickLoad => {
                self.close_menu();
                self.quick_load();
            }
            Do::Hurry => {
                self.close_menu();
                self.fast_forward();
            }
            Do::Rewind => self.rewind(),
            Do::Screenshot => self.screenshot(),
            Do::Press(id) => self.tap(id),
            Do::Touch => {
                self.touch = Some(!self.touch_shown());
                self.close_menu();
            }
            Do::Arrange => self.edit(),
            Do::Numbers => self.show_numbers(),
            Do::Mute => self.mute(),
            Do::Louder(by) => self.louder(by),
            Do::Keep(key, to) => self.keep(key, to),
            Do::Line(line) => self.choose_line(line),
            Do::Disc(disc) => self.change_disc(disc),
            Do::Screens(layout) => self.screens(layout.as_deref()),
            Do::NewSave => self.new_save(),
            Do::SaveIn(slot) => self.save_in(slot),
            Do::LoadNow(slot) => self.load_now(slot),
            Do::Named => self.named(),
            Do::NextPlayer(at) => self.next_player(at),
            Do::Plug(port, kind) => {
                self.plug(port, kind);
                self.open_page(Page::Players);
            }
            Do::Code => self.make_code(),
            Do::Join => self.join_by_code(),
            Do::SaveCard => self.save_card(),
            Do::ChooseCard => self.choose_card(),
            Do::Friend(at) => self.ask_friend(at),
            Do::Free(at) => self.free_seat(at),
            Do::Leave(tab) => self.leave_to(tab),
            Do::Quit(save) => self.quit(save),
            Do::Yes => self.sure(),
            Do::Back => _ = self.back(),
        }
    }
}

fn with_back(mut sheet: Sheet) -> Sheet {
    sheet.tiles.push(tile("Back", Do::Back));
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_port_left_on_auto_is_plugged_in_for_a_new_player() {
        let port = |current: u32| -> super::super::wire::Port {
            serde_json::from_value(json!({"port": 2, "current": current, "types": [
                {"id": 1, "name": "Auto"}, {"id": 259, "name": "Power Pad"}, {"id": 513, "name": "Gamepad"},
            ]}))
            .unwrap()
        };
        assert_eq!(port(1).for_a_player(), Some(513));
        assert_eq!(port(259).for_a_player(), None);
        assert_eq!(port(513).for_a_player(), None);
        assert_eq!(port(513).plugged(), "Gamepad");
    }

    #[test]
    fn a_save_says_how_old_it_is() {
        assert_eq!(ago(1_000, 1_030), "Just now");
        assert_eq!(ago(1_000, 1_060), "1 minute ago");
        assert_eq!(ago(1_700_000_000_000, 1_700_007_200), "2 hours ago");
        assert_eq!(ago(0, 50), "");
    }

    #[test]
    fn a_low_battery_says_so() {
        assert_eq!(battery(Some((20, false))), "Battery 20%, low");
        assert_eq!(battery(Some((20, true))), "Battery 20%, charging");
        assert_eq!(battery(None), "");
    }
}
