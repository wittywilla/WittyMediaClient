//! The server's libraries, for an administrator, and adding one: what to add, where it is on the server's computer,
//! looked through folder by folder, and a last look before it is made. The same three steps as the web app's.

use witty_client_api::types::{
    FolderListing, Library, LibraryGrouping, LibraryInput, LibraryKind, ListFolderQuery,
};

use crate::settings::{Chip, Field, Item, Press, Tile, Tone};
use crate::settings_icons;

/// The kinds offered at once; the rest are under "More kinds".
const COMMON: [LibraryKind; 7] = [
    LibraryKind::Movies,
    LibraryKind::Shows,
    LibraryKind::Music,
    LibraryKind::Photos,
    LibraryKind::Books,
    LibraryKind::Games,
    LibraryKind::Videos,
];
const REST: [LibraryKind; 9] = [
    LibraryKind::Anime,
    LibraryKind::Discs,
    LibraryKind::Commercials,
    LibraryKind::Musicvideos,
    LibraryKind::Audiobooks,
    LibraryKind::Podcasts,
    LibraryKind::Shorts,
    LibraryKind::Channels,
    LibraryKind::Radio,
];
/// The longest a library's name may be, as the server says.
pub const MOST_NAME: usize = 100;
/// The most folders one library takes.
const MOST_FOLDERS: usize = 100;

fn name_of(kind: LibraryKind) -> &'static str {
    match kind {
        LibraryKind::Movies => "Movies",
        LibraryKind::Shows => "TV shows",
        LibraryKind::Music => "Music",
        LibraryKind::Videos => "Home videos",
        LibraryKind::Anime => "Anime",
        LibraryKind::Discs => "Discs",
        LibraryKind::Commercials => "Commercials",
        LibraryKind::Musicvideos => "Music videos",
        LibraryKind::Audiobooks => "Audiobooks",
        LibraryKind::Podcasts => "Podcasts",
        LibraryKind::Books => "Books",
        LibraryKind::Photos => "Photos",
        LibraryKind::Shorts => "Vertical videos",
        LibraryKind::Channels => "Creator videos",
        LibraryKind::Radio => "Radio",
        LibraryKind::Games => "Games",
        LibraryKind::Unknown => "Something a module adds",
    }
}

fn line_of(kind: LibraryKind) -> &'static str {
    match kind {
        LibraryKind::Movies => "Movies you keep as files or disc images.",
        LibraryKind::Shows => "Series, in a folder for each season.",
        LibraryKind::Music => "Albums and songs.",
        LibraryKind::Photos => "Your pictures, on a timeline and in albums.",
        LibraryKind::Books => "Books and comics to read.",
        LibraryKind::Games => "Your own game files, by console.",
        LibraryKind::Videos => "Your own recordings. Nothing is looked up online.",
        LibraryKind::Anime => "Series with anime information.",
        LibraryKind::Discs => "Disc images with their menus, and audio CDs.",
        LibraryKind::Audiobooks => "Books to listen to, by chapter.",
        LibraryKind::Podcasts => "Feeds you follow. A folder holds downloads.",
        LibraryKind::Musicvideos => "Music videos and concerts, by artist.",
        LibraryKind::Commercials => "Your own adverts and bumpers for TV channels.",
        LibraryKind::Shorts => "A feed of short upright videos.",
        LibraryKind::Channels => "An archive of creators\u{2019} videos, by channel.",
        LibraryKind::Radio => "Internet radio stations. No folder is needed.",
        LibraryKind::Unknown => "Added by a module.",
    }
}

fn icon_of(kind: LibraryKind) -> String {
    settings_icons::named(match kind {
        LibraryKind::Music | LibraryKind::Audiobooks | LibraryKind::Radio | LibraryKind::Podcasts => "Audio",
        LibraryKind::Photos => "Image",
        LibraryKind::Books => "Book",
        LibraryKind::Games => "Gamepad",
        LibraryKind::Shows | LibraryKind::Anime => "Tv",
        LibraryKind::Channels | LibraryKind::Commercials => "Channels",
        LibraryKind::Movies | LibraryKind::Videos | LibraryKind::Shorts | LibraryKind::Musicvideos => "Play",
        LibraryKind::Discs | LibraryKind::Unknown => "Library",
    })
}

/// Kinds that can do without a folder of their own.
fn needs_no_folder(kind: LibraryKind) -> bool {
    matches!(kind, LibraryKind::Anime | LibraryKind::Podcasts | LibraryKind::Radio)
}

fn uses_nfo(kind: LibraryKind) -> bool {
    use LibraryKind::{Anime, Commercials, Discs, Movies, Shows, Videos};
    matches!(kind, Movies | Shows | Anime | Discs | Videos | Commercials)
}

/// The last part of a path, on either kind of computer.
fn last_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['/', '\\']);
    match trimmed.rsplit(['/', '\\']).next() {
        Some(last) if !last.is_empty() => last,
        _ => path,
    }
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// What a press asks of these pages.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Starts the three steps afresh.
    Add,
    More,
    Kind(LibraryKind),
    /// Looks into a folder; empty is where to start from.
    Open(String),
    /// Looks into what was typed.
    Typed,
    /// Chooses a folder, or takes it out again.
    Choose(String),
    Hidden,
    Continue,
    Watch,
    ReadOnly,
    Nfo,
    KeepOut,
    /// Which library the folders go into; `None` is a new one.
    Into(Option<String>),
    Make,
    /// The server's own page of the libraries, with scanning, editing and removing.
    Manage,
    /// The title page of the library just made.
    View,
    Done,
}

/// What is asked of the server.
#[derive(Clone, Debug)]
pub enum Ask {
    List,
    Folders { path: String, hidden: bool },
    Make(Box<Want>),
}

/// The library as it was filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub kind: LibraryKind,
    pub name: String,
    pub folders: Vec<String>,
    /// A library there is, which the folders go into.
    pub into: Option<String>,
    pub watch: bool,
    pub read_only: bool,
    pub nfo: bool,
    pub keep_out: bool,
}

#[derive(Debug)]
pub enum Told {
    List(Vec<Library>),
    Folders(Box<FolderListing>),
    /// The library, and what went wrong after it was made, if something did.
    Made(Box<Library>, Option<String>),
}

/// What follows a press or an answer.
pub enum Turn {
    None,
    Ask(Ask),
    /// The three steps open.
    Adding,
    Say(&'static str),
    Manage,
    View(String),
    /// Back to the list of libraries.
    Back,
}

#[derive(Default)]
pub struct Shelves {
    /// The libraries there are, once they came.
    libraries: Option<Vec<Library>>,
    /// The list was asked for and didn't come.
    failed: bool,
    step: u8,
    kind: Option<LibraryKind>,
    more: bool,
    folders: Vec<String>,
    listing: Option<FolderListing>,
    hidden: bool,
    path: String,
    typed_name: Option<String>,
    into: Option<String>,
    watch: bool,
    read_only: bool,
    nfo: bool,
    keep_out: bool,
    made: Option<(Library, Option<String>)>,
}

impl Shelves {
    fn start(&mut self) {
        *self = Self { libraries: self.libraries.take(), step: 1, watch: true, nfo: true, keep_out: true, ..Self::default() };
    }

    fn kind(&self) -> LibraryKind {
        self.kind.unwrap_or(LibraryKind::Movies)
    }

    fn same(&self) -> Vec<&Library> {
        self.libraries.iter().flatten().filter(|library| library.kind == self.kind()).collect()
    }

    fn name(&self) -> String {
        if let Some(typed) = &self.typed_name {
            return typed.clone();
        }
        match self.folders.as_slice() {
            [only] if !self.same().is_empty() => capital(last_name(only)),
            _ => crate::words::tr(name_of(self.kind())),
        }
    }

    /// What a line holds.
    pub fn text(&self, field: Field) -> String {
        match field {
            Field::LibraryPath => self.path.clone(),
            _ => self.name(),
        }
    }

    pub fn store(&mut self, field: Field, words: String) {
        match field {
            Field::LibraryPath => self.path = words,
            _ => self.typed_name = Some(words),
        }
    }

    /// Back a step. `false` when the steps are left.
    pub fn back(&mut self) -> bool {
        if self.made.is_some() || self.step <= 1 {
            return false;
        }
        self.step -= 1;
        true
    }

    fn folders_ask(&self, path: String) -> Turn {
        Turn::Ask(Ask::Folders { path, hidden: self.hidden })
    }

    fn here(&self) -> String {
        self.listing.as_ref().map(|listing| listing.path.clone()).unwrap_or_default()
    }

    pub fn press(&mut self, what: Do) -> Turn {
        match what {
            Do::Add => {
                self.start();
                return Turn::Adding;
            }
            Do::More => self.more = true,
            Do::Kind(kind) => {
                if self.kind != Some(kind) {
                    (self.into, self.typed_name) = (None, None);
                }
                self.kind = Some(kind);
                self.step = 2;
                return self.folders_ask(self.here());
            }
            Do::Open(path) => return self.folders_ask(path),
            Do::Typed => {
                let typed = self.path.trim().to_owned();
                if typed.is_empty() {
                    return Turn::Say("Type the path of a folder first.");
                }
                return self.folders_ask(typed);
            }
            Do::Choose(path) => match self.folders.iter().position(|folder| *folder == path) {
                Some(at) => drop(self.folders.remove(at)),
                None if self.folders.len() < MOST_FOLDERS => self.folders.push(path),
                None => return Turn::Say("A library takes no more folders than that."),
            },
            Do::Hidden => {
                self.hidden = !self.hidden;
                return self.folders_ask(self.here());
            }
            Do::Continue => {
                if self.folders.is_empty() && !needs_no_folder(self.kind()) {
                    return Turn::Say("Choose at least one folder.");
                }
                self.step = 3;
            }
            Do::Watch => self.watch = !self.watch,
            Do::ReadOnly => self.read_only = !self.read_only,
            Do::Nfo => self.nfo = !self.nfo,
            Do::KeepOut => self.keep_out = !self.keep_out,
            Do::Into(library) => self.into = library,
            Do::Make => {
                let name = self.name().trim().to_owned();
                if self.into.is_none() && name.is_empty() {
                    return Turn::Say("Type a name for this library.");
                }
                return Turn::Ask(Ask::Make(Box::new(Want {
                    kind: self.kind(),
                    name,
                    folders: self.folders.clone(),
                    into: self.into.clone(),
                    watch: self.watch,
                    read_only: self.read_only,
                    nfo: self.nfo,
                    keep_out: self.keep_out,
                })));
            }
            Do::Manage => return Turn::Manage,
            Do::View => {
                if let Some((library, _)) = &self.made {
                    return Turn::View(library.id.clone());
                }
            }
            Do::Done => return Turn::Back,
        }
        Turn::None
    }

    pub fn told(&mut self, told: Told) {
        match told {
            Told::List(libraries) => (self.libraries, self.failed) = (Some(libraries), false),
            Told::Folders(listing) => {
                self.path = listing.path.clone();
                self.listing = Some(*listing);
            }
            Told::Made(library, warning) => {
                // The list is asked for again when it is next shown.
                self.libraries = None;
                self.made = Some((*library, warning));
                self.step = 4;
            }
        }
    }

    /// The server didn't say which libraries there are: what went wrong is told above the page.
    pub fn list_failed(&mut self) {
        self.failed = true;
    }

    /// The page of the libraries there are.
    pub fn list(&self) -> Vec<Item> {
        let mut items = vec![Item::Chips(vec![Chip::new("Add a library", Press::Library(Do::Add)).main()])];
        match &self.libraries {
            None if self.failed => {}
            None => items.push(Item::Text("Getting the libraries\u{2026}".into(), Tone::Quiet)),
            Some(libraries) if libraries.is_empty() => {
                items.push(Item::Text("No libraries yet. Add the first one.".into(), Tone::Quiet));
            }
            Some(libraries) => {
                items.extend(libraries.iter().map(|library| {
                    Item::Tile(Tile {
                        icon: icon_of(library.kind),
                        label: library.name.clone(),
                        value: crate::words::tr(name_of(library.kind)),
                        detail: library.folders.as_deref().unwrap_or_default().join(", "),
                        press: Some(Press::Library(Do::Manage)),
                        ..Tile::default()
                    })
                }));
                items.push(Item::Chips(vec![Chip::new("Scan, edit and remove", Press::Library(Do::Manage))]));
            }
        }
        items
    }

    /// The step on the screen.
    pub fn adding(&self, idle: bool) -> Vec<Item> {
        match self.step {
            2 => self.where_page(idle),
            3 => self.check_page(idle),
            4 => self.made_page(),
            _ => self.kind_page(),
        }
    }

    fn step_line(&self, words: &str) -> Vec<Item> {
        let at = self.step.max(1);
        vec![Item::Text(format!("Step {at} of 3"), Tone::Quiet), Item::Heading(words.to_owned())]
    }

    fn kind_page(&self) -> Vec<Item> {
        let mut items = self.step_line("What do you want to add?");
        let rest: &[LibraryKind] = if self.more { &REST } else { &[] };
        items.extend(COMMON.iter().chain(rest).map(|&kind| {
            Item::Tile(Tile {
                icon: icon_of(kind),
                label: name_of(kind).into(),
                detail: line_of(kind).into(),
                press: Some(Press::Library(Do::Kind(kind))),
                ..Tile::default()
            })
        }));
        if !self.more {
            items.push(Item::Chips(vec![Chip::new("More kinds", Press::Library(Do::More))]));
        }
        items
    }

    fn where_page(&self, idle: bool) -> Vec<Item> {
        let kind = self.kind();
        let question = match kind {
            LibraryKind::Music => "Where is your music?".to_owned(),
            LibraryKind::Unknown => "Where is it?".to_owned(),
            _ => format!("Where are your {}?", name_of(kind).to_lowercase().replace("tv ", "TV ")),
        };
        let mut items = self.step_line(&question);
        items.push(Item::Text(
            "Choose one folder or several on the server. Your files stay where they are.".into(),
            Tone::Quiet,
        ));
        items.extend(self.folders.iter().map(|folder| {
            Item::Tile(Tile {
                icon: settings_icons::named("Folder"),
                label: folder.clone(),
                value: "Take out".into(),
                press: Some(Press::Library(Do::Choose(folder.clone()))),
                ..Tile::default()
            })
        }));

        let here = self.here();
        let mut chips = Vec::new();
        if !here.is_empty() {
            items.push(Item::Text(here.clone(), Tone::Plain));
            // The top of a disk is not a library.
            let top = self.listing.as_ref().is_some_and(|listing| listing.parent.is_none());
            if !self.folders.contains(&here) && !top {
                let words = if self.folders.is_empty() { "Choose" } else { "Also choose" };
                let chip = Chip::new(format!("{words} \u{201c}{}\u{201d}", last_name(&here)), Press::Library(Do::Choose(here.clone())));
                chips.push(if self.folders.is_empty() { chip.main() } else { chip });
            }
            let up = self.listing.as_ref().and_then(|listing| listing.parent.clone()).unwrap_or_default();
            chips.push(Chip::new("Up", Press::Library(Do::Open(up))).spoken("Up one folder"));
        }
        if !self.folders.is_empty() || needs_no_folder(kind) {
            let words = match self.folders.len() {
                0 => "Continue without a folder".to_owned(),
                1 => "Continue with 1 folder".to_owned(),
                many => format!("Continue with {many} folders"),
            };
            chips.push(Chip::new(words, Press::Library(Do::Continue)).main());
        }
        // Back, a step at a time, is the page's own Back.
        if !chips.is_empty() {
            items.push(Item::Chips(chips));
        }

        match &self.listing {
            None if !idle => items.push(Item::Text("Looking\u{2026}".into(), Tone::Quiet)),
            None => items.push(Item::Chips(vec![Chip::new("Show the server\u{2019}s folders", Press::Library(Do::Open(String::new())))])),
            Some(listing) => {
                let found: Vec<(&str, &str)> = if listing.path.is_empty() {
                    listing.places.iter().map(|place| (place.name.as_str(), place.path.as_str())).collect()
                } else {
                    listing.entries.iter().filter(|entry| entry.dir).map(|e| (e.name.as_str(), e.path.as_str())).collect()
                };
                if found.is_empty() {
                    items.push(Item::Text("No folders in here.".into(), Tone::Quiet));
                }
                items.extend(found.into_iter().map(|(name, path)| {
                    Item::Tile(Tile {
                        icon: settings_icons::named("Folder"),
                        label: name.to_owned(),
                        value: if self.folders.iter().any(|folder| folder == path) { "Chosen".into() } else { String::new() },
                        press: Some(Press::Library(Do::Open(path.to_owned()))),
                        ..Tile::default()
                    })
                }));
                if listing.more == Some(true) {
                    items.push(Item::Text("Only the first folders are listed.".into(), Tone::Quiet));
                }
            }
        }
        items.push(Item::Switch { label: "Show hidden folders".into(), on: self.hidden, press: Press::Library(Do::Hidden), works: true });
        items.push(Item::Field { field: Field::LibraryPath, label: "Path on the server".into(), value: self.path.clone() });
        items.push(Item::Chips(vec![Chip::new("Open this path", Press::Library(Do::Typed)).works(idle)]));
        items
    }

    fn check_page(&self, idle: bool) -> Vec<Item> {
        let kind = self.kind();
        let mut items = self.step_line("Check and add");
        items.extend(self.folders.iter().map(|folder| {
            Item::Tile(Tile { icon: settings_icons::named("Folder"), label: folder.clone(), ..Tile::default() })
        }));
        let same = self.same();
        let joined = same.iter().find(|library| Some(&library.id) == self.into.as_ref());
        if !same.is_empty() && !self.folders.is_empty() {
            let mut chips = vec![Chip::new("A new library", Press::Library(Do::Into(None))).chosen(joined.is_none())];
            chips.extend(same.iter().map(|library| {
                Chip::new(format!("Add to {}", library.name), Press::Library(Do::Into(Some(library.id.clone()))))
                    .chosen(self.into.as_ref() == Some(&library.id))
            }));
            items.push(Item::Choice { label: "Where the folders go".into(), chips });
        }
        if joined.is_none() {
            items.push(Item::Field { field: Field::LibraryName, label: "Name".into(), value: self.name() });
            let switch = |label: &str, on: bool, what: Do| Item::Switch {
                label: label.into(),
                on,
                press: Press::Library(what),
                works: true,
            };
            if !self.folders.is_empty() {
                items.push(switch("Watch for new files", self.watch, Do::Watch));
                items.push(switch("Read-only: nothing is written into these folders", self.read_only, Do::ReadOnly));
                if uses_nfo(kind) {
                    items.push(switch("Use .nfo files from other programs", self.nfo, Do::Nfo));
                }
            }
            if kind == LibraryKind::Commercials {
                items.push(switch("Keep out of the menus and Home", self.keep_out, Do::KeepOut));
            }
        }
        let words = joined.map_or_else(|| "Add library".to_owned(), |library| format!("Add to {}", library.name));
        items.push(Item::Chips(vec![Chip::new(words, Press::Library(Do::Make)).main().works(idle)]));
        items
    }

    fn made_page(&self) -> Vec<Item> {
        let Some((library, warning)) = &self.made else { return Vec::new() };
        let mut items = vec![Item::Heading(format!("{} is added", library.name))];
        let words = match (warning, library.folders.as_deref().is_some_and(|folders| !folders.is_empty())) {
            (Some(warning), _) => warning.clone(),
            (None, true) => "The server is reading its folders. What it finds appears in the library.".into(),
            (None, false) => "The library has been added.".into(),
        };
        items.push(Item::Text(words, if warning.is_some() { Tone::Plain } else { Tone::Quiet }));
        items.push(Item::Chips(vec![
            Chip::new("Open library", Press::Library(Do::View)).main(),
            Chip::new("Add another", Press::Library(Do::Add)),
            Chip::new("Done", Press::Library(Do::Done)),
        ]));
        items
    }
}

/// What the server is sent for a folder look.
pub fn query(path: &str, hidden: bool) -> ListFolderQuery {
    ListFolderQuery { path: (!path.is_empty()).then(|| path.to_owned()), hidden: hidden.then_some(true), discs: None }
}

/// What the server is sent to make a library.
pub fn input(want: &Want) -> LibraryInput {
    LibraryInput { name: want.name.clone(), kind: want.kind, folders: want.folders.clone() }
}

/// What the server is sent to put folders into a library there is.
pub fn joining(want: &Want, name: String) -> witty_client_api::types::LibraryFoldersInput {
    witty_client_api::types::LibraryFoldersInput {
        kind: want.kind,
        folders: want.folders.clone(),
        name: Some(name),
        grouping: Some(LibraryGrouping::Combine),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(path: &str, parent: Option<&str>, folders: &[&str]) -> Told {
        let entries: Vec<_> = folders
            .iter()
            .map(|name| serde_json::json!({"name": name, "path": format!("{path}/{name}"), "dir": true}))
            .collect();
        let mut body = serde_json::json!({"path": path, "sep": "/", "entries": entries, "places": []});
        if let Some(parent) = parent {
            body["parent"] = parent.into();
        }
        Told::Folders(Box::new(serde_json::from_value(body).expect("a listing")))
    }

    fn presses(items: &[Item]) -> Vec<Press> {
        crate::settings::acts_of(items)
            .into_iter()
            .filter_map(|act| match act {
                crate::settings::Act::Press(press) => Some(press),
                crate::settings::Act::Field(_) => None,
            })
            .collect()
    }

    fn has(shelves: &Shelves, what: Do) -> bool {
        presses(&shelves.adding(true)).contains(&Press::Library(what))
    }

    fn started(kind: LibraryKind) -> Shelves {
        let mut shelves = Shelves::default();
        assert!(matches!(shelves.press(Do::Add), Turn::Adding));
        shelves.told(Told::List(Vec::new()));
        assert!(matches!(shelves.press(Do::Kind(kind)), Turn::Ask(Ask::Folders { .. })));
        shelves
    }

    #[test]
    fn a_folder_is_looked_through_chosen_and_made_a_library() {
        let mut shelves = started(LibraryKind::Movies);
        shelves.told(listing("/srv/media", Some("/srv"), &["films", "clips"]));
        assert!(has(&shelves, Do::Open("/srv/media/films".into())) && has(&shelves, Do::Open("/srv".into())));
        assert!(!has(&shelves, Do::Continue), "nothing is chosen yet");
        assert!(matches!(shelves.press(Do::Continue), Turn::Say(_)));
        shelves.press(Do::Choose("/srv/media".into()));
        assert!(has(&shelves, Do::Continue));
        shelves.press(Do::Continue);
        let Turn::Ask(Ask::Make(want)) = shelves.press(Do::Make) else { panic!("nothing is made") };
        assert_eq!((want.name.as_str(), want.folders.as_slice()), ("Movies", ["/srv/media".to_owned()].as_slice()));
        assert!(want.watch && want.nfo && !want.read_only);
        assert!(shelves.back() && shelves.back() && !shelves.back());
    }

    #[test]
    fn the_top_of_a_disk_is_not_offered_and_a_radio_needs_no_folder() {
        let mut shelves = started(LibraryKind::Radio);
        shelves.told(listing("/", None, &["srv"]));
        assert!(!has(&shelves, Do::Choose("/".into())));
        assert!(has(&shelves, Do::Continue));
    }

    #[test]
    fn paths_of_either_kind_of_computer_have_a_last_name() {
        assert_eq!(last_name("/srv/media/"), "media");
        assert_eq!(last_name("D:\\Video\\Clips"), "Clips");
        assert_eq!(last_name("/"), "/");
    }
}
