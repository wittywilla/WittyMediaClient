//! The first page of the settings: the groups and rows of the settings menu every app shares, from the catalogue. A row
//! this app has a screen for opens it. Any other opens the server's own page, so nothing is written twice; on a
//! television, one that isn't offered there shows a code to scan instead.

use witty_client_api::types::{Account, FormFactor, ModuleEntryRun, ModuleMenu, ModuleMenuPlace, Role};
use witty_screens::{MenuRow, TvLevel, settings_menu, tv_level_of, tv_part_level};

use crate::diagnostics;
use crate::people::{self, avatar::Avatar};
use crate::settings::{Chip, Context, Field, Item, Page, Press, Tile, Tone};
use crate::settings_icons;

/// What the page knows besides [`Context`].
pub struct Home<'a> {
    pub account: Option<&'a Account>,
    pub admin: bool,
    pub looks_after: bool,
    pub features: &'a crate::features::Features,
    /// The installed modules.
    pub modules: &'a [ModuleHere],
    /// What this account may do.
    pub mine: &'a people::mine::Mine,
    /// What is typed in the search over the rows.
    pub find: &'a str,
    /// "Sign out" was pressed, and is asked about.
    pub leaving: bool,
}

/// An installed module, as the server tells of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModuleHere {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// Its views that are pages: name and title.
    pub views: Vec<(String, String)>,
    /// The menu entries it declares, as the server answered for this person.
    pub menus: Vec<ModuleMenu>,
    /// It has something for this person to set.
    pub sets: bool,
}

/// A module's own pages for this person, by name and address, and whether it has commands besides. Someone who is no
/// administrator has the account menu's, where they are not only an administrator's.
fn links(module: &ModuleHere, home: &Home<'_>) -> (Vec<(String, String)>, bool) {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut commands = false;
    for entry in &module.menus {
        let games = matches!(entry.id.as_str(), "games" | "controllers") && !home.mine.may("games");
        if entry.module != module.id || entry.menu == ModuleMenuPlace::Add || !theirs(entry, home) || games {
            continue;
        }
        commands |= entry.run.command.is_some();
        if let Some(to) = leads(&entry.module, &entry.run).filter(|to| !out.iter().any(|(_, there)| there == to)) {
            out.push((entry.label.clone(), to));
        }
    }
    // An administrator also has the pages no menu entry leads to.
    if is_admin(home) {
        for (view, title) in &module.views {
            let run = ModuleEntryRun { view: Some(view.clone()), page: None, command: None };
            if let Some(to) = leads(&module.id, &run).filter(|to| !out.iter().any(|(_, there)| there == to)) {
                out.push((title.clone(), to));
            }
        }
    }
    (out, commands)
}

/// Whether the server has to be asked if a module has something to set. It doesn't where the module has a row, and a
/// way to its choices, without that: for an administrator a page or a command, for others a command.
pub fn asks_sets(module: &ModuleHere, admin: bool) -> bool {
    let view = |name: &String| ModuleEntryRun { view: Some(name.clone()), page: None, command: None };
    let entry = module.menus.iter().any(|entry| {
        entry.module == module.id
            && entry.menu != ModuleMenuPlace::Add
            && !matches!(entry.id.as_str(), "games" | "controllers")
            && (admin || (!entry.admin && entry.menu != ModuleMenuPlace::Admin))
            && (entry.run.command.is_some() || (admin && leads(&entry.module, &entry.run).is_some()))
    });
    !entry && !(admin && module.views.iter().any(|(name, _)| leads(&module.id, &view(name)).is_some()))
}

/// The module's page on the server: its settings, permissions, version, updates and removal.
fn own_page(module: &ModuleHere) -> String {
    format!("/settings/modules/{}", crate::api::encode(&module.id))
}

fn route_tile(label: &str, value: &str, to: String) -> Item {
    Item::Tile(Tile {
        icon: settings_icons::named("Plug"),
        tint: "#7f46b8".into(),
        label: label.into(),
        value: value.into(),
        press: Some(Press::Route(to)),
        ..Tile::default()
    })
}

/// The rows of the Modules group after "All modules": one for each module with something for this person. While
/// searching, the pages that match are rows too.
fn modules(wanted: &str, home: &Home<'_>) -> Vec<Item> {
    let mut rows = Vec::new();
    for (at, module) in home.modules.iter().enumerate() {
        let (pages, commands) = links(module, home);
        if pages.is_empty() && !commands && !module.sets {
            continue;
        }
        // What the module is for stands under its name, as on the web.
        let press = match pages.is_empty() {
            true => Press::Route(own_page(module)),
            false => Press::Open(Page::Module(at)),
        };
        rows.push(Item::Tile(Tile {
            icon: settings_icons::named("Plug"),
            tint: "#7f46b8".into(),
            label: module.name.clone(),
            detail: module.summary.clone(),
            press: Some(press),
            ..Tile::default()
        }));
        if !wanted.is_empty() {
            let found = pages.into_iter().filter(|(label, _)| label.to_lowercase().contains(wanted));
            rows.extend(found.map(|(label, to)| route_tile(&label, &module.name, to)));
        }
    }
    rows
}

/// A module's own screen here: its pages, then what the server's page of it holds.
pub fn module_items(home: &Home<'_>, at: usize) -> Vec<Item> {
    let Some(module) = home.modules.get(at) else { return Vec::new() };
    let mut items = vec![Item::Heading(module.name.clone())];
    if !module.summary.is_empty() {
        items.push(Item::Text(module.summary.clone(), Tone::Quiet));
    }
    let (pages, commands) = links(module, home);
    items.extend(pages.into_iter().map(|(label, to)| route_tile(&label, "", to)));
    if is_admin(home) {
        items.push(route_tile("Settings, permissions and updates", "", own_page(module)));
    } else if module.sets || commands {
        items.push(route_tile("Your choices", "", own_page(module)));
    }
    items
}

fn is_admin(home: &Home<'_>) -> bool {
    home.admin && home.account.is_some_and(|account| matches!(account.role, Role::Admin))
}

/// Whether an entry is this person's to see. The server sends each only their own; an administrator's is still left out
/// unless the account is known to be one.
fn theirs(entry: &ModuleMenu, home: &Home<'_>) -> bool {
    is_admin(home) || (!entry.admin && entry.menu != ModuleMenuPlace::Admin)
}

/// Where an entry leads: a module's view, or its server-drawn page, whose name starts with the module's so that no
/// module can send someone to another's. Nothing for a command.
pub(crate) fn leads(module: &str, run: &ModuleEntryRun) -> Option<String> {
    let name = |name: &str| {
        (1..=64).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    };
    if !name(module) {
        return None;
    }
    if let Some(view) = &run.view {
        return name(view).then(|| format!("/views/{module}/{view}"));
    }
    let page = run.page.as_deref().filter(|page| name(page))?;
    let own = page.strip_prefix(module).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'));
    own.then(|| format!("/page/{page}"))
}

/// Whether every condition of a row holds. One this app doesn't know keeps the row out, as the menu has it.
fn holds(row: &MenuRow, home: &Home<'_>, cx: &Context<'_>) -> bool {
    let adult = home.admin || home.account.is_some_and(|account| matches!(account.role, Role::Adult | Role::Admin));
    // Two rows whose conditions don't say that they can be turned off.
    let off = matches!(row.id.as_str(), "away" | "editLayout") && !home.mine.may(&row.id);
    !off && home.features.has_row(&row.id) && row.when.iter().all(|when| match when.as_str() {
        "admin" => home.admin,
        "adult" | "twoStep" => adult,
        "tv" => cx.form == FormFactor::Tv,
        "notTv" => cx.form != FormFactor::Tv,
        "app" | "servers" | "looks" | "remote" | "parties" | "layoutEditor" | "fromAway" => true,
        // Not among what the server tells: its own page says so when it is opened.
        "notOff:activity" => true,
        "notOff:syncplay" => home.mine.may("watchParties"),
        other => other.strip_prefix("notOff:").is_some_and(|feature| home.mine.may(feature)),
    })
}

/// Whether a television can't change a row: a page the server keeps for a computer, or a part of one that is. The
/// app's own screens for other rows work with a remote.
fn elsewhere(row: &MenuRow) -> bool {
    match row.native.as_str() {
        "" => tv_level_of(&row.path) == TvLevel::DesktopOnly,
        "nameAndLogo" | "editLayout" => tv_part_level(&row.part) == TvLevel::DesktopOnly,
        _ => false,
    }
}

/// What such a row does: it opens the card that says where to change it.
fn card_press(row: &MenuRow) -> Press {
    match row.native.as_str() {
        "" => Press::Route(row.path.clone()),
        name => Press::Route(format!("native:{name}")),
    }
}

fn people_do(what: people::Do) -> Press {
    Press::People(what)
}

/// The app's own screen for a row, under the name it has there, and what it holds now.
fn own(row: &MenuRow, home: &Home<'_>, cx: &Context<'_>) -> Option<(&'static str, String, Press)> {
    let people = |page| Press::Open(Page::People(page));
    let two = match home.account {
        Some(account) if account.two_factor => "On",
        Some(_) => "Off",
        None => "",
    };
    Some(match row.id.as_str() {
        // The server's row, on the app's own page.
        "notifications" => ("Notifications", String::new(), Press::Open(Page::Notes)),
        "password" => ("Password", String::new(), Press::Open(Page::Password)),
        "twoStep" => ("Two-step sign-in", two.into(), Press::Open(Page::TwoFactor)),
        "devices" => ("Your devices", String::new(), people(people::Page::Devices)),
        "signInTv" => ("Connect a device", String::new(), Press::ApproveDevice),
        "profiles" if home.looks_after => ("People and parental limits", String::new(), people(people::Page::List)),
        "remoteControl" => {
            ("Remote control", String::new(), Press::Remote(crate::remote::pages::Do::Show))
        }
        "watchParty" => ("Watch party", String::new(), Press::Party(crate::party::pages::Do::Show)),
        "away" => ("Away from home", String::new(), Press::Away(crate::away::pages::Do::Show)),
        "names" => {
            let id = home.account?.id.clone();
            ("Name and username", String::new(), people_do(people::Do::Person(id)))
        }
        // The layout and the theme are on one page.
        "look" => ("Layout", String::new(), Press::Open(Page::Look)),
        "theme" => ("Theme", String::new(), Press::Open(Page::Look)),
        "playingHere" => {
            ("Playing on this device", crate::settings::playing_summary(cx.habits), Press::Open(Page::Playing))
        }
        "servers" => ("Servers on this device", server_mark(cx), Press::Servers),
        "network" => ("Network", String::new(), Press::Open(Page::Network)),
        "libraries" => ("Libraries", String::new(), Press::Open(Page::Libraries)),
        "nameAndLogo" => ("Name and logo", cx.server_name.into(), Press::Open(Page::Name)),
        "activity" => ("Activity", String::new(), Press::Open(Page::Activity)),
        "licences" => ("About and licenses", cx.version.into(), Press::Open(Page::About)),
        "appLog" => {
            let press = Press::Diagnostics(diagnostics::Do::Show(diagnostics::Page::Home));
            ("Help and diagnostics", String::new(), press)
        }
        _ => return None,
    })
}

/// The server in use, and how it is connected.
fn server_mark(cx: &Context<'_>) -> String {
    match cx.reach.words() {
        Some(words) => format!("{} · {words}", cx.server_name),
        None => cx.server_name.into(),
    }
}

/// Who one of the web's pages is for.
#[derive(Clone, Copy)]
enum For {
    All,
    NotGuests,
    Admin,
}

/// The pages the web app lists beside the menu's rows: group, address, name, shape and who has it.
const PAGES: [(&str, &str, &str, &str, For); 15] = [
    ("account", "security", "Sign-in and security", "Lock", For::All),
    ("household", "p2p", "Private connections", "Network", For::All),
    ("household", "relay", "Relay", "Server", For::Admin),
    ("yours", "language", "Language", "Globe", For::All),
    ("yours", "coming", "Coming up", "Calendar", For::All),
    ("yours", "wishes", "Wishes", "Star", For::NotGuests),
    ("yours", "autoskip", "Auto skip and content filters", "Skip", For::All),
    ("modules", "module-protection", "Module protection", "Shield", For::Admin),
    ("server", "lyrics", "Lyrics and karaoke", "Audio", For::Admin),
    ("server", "remote-control", "Remote control and watch parties", "Devices", For::Admin),
    ("server", "library-health", "Library health", "Activity", For::Admin),
    ("server", "missing", "Missing episodes", "Calendar", For::Admin),
    ("server", "room", "Make room", "Folder", For::Admin),
    ("server", "all-wishes", "Everyone's wishes", "Star", For::Admin),
    ("maintenance", "updates", "Updates", "Download", For::Admin),
];

/// The rows of a group that the menu has none for: the web's pages, then this app's own.
fn beside(group: &str, home: &Home<'_>, cx: &Context<'_>) -> Vec<Item> {
    let row = |(icon, tint): (&str, &str), label: &str, value: String, press: Press| {
        Item::Tile(Tile {
            icon: settings_icons::named(icon),
            tint: tint.into(),
            label: label.into(),
            value,
            press: Some(press),
            ..Tile::default()
        })
    };
    let guest = home.account.is_some_and(|account| matches!(account.role, Role::Guest));
    let mut rows: Vec<Item> = PAGES
        .iter()
        .filter(|(there, .., who)| {
            *there == group
                && match who {
                    For::All => true,
                    For::NotGuests => !guest,
                    For::Admin => home.admin,
                }
        })
        .map(|(_, slug, label, icon, _)| {
            // An administrator's page of signing in is the app's own.
            let press = match *slug {
                "security" if home.admin => Press::Open(Page::Household),
                _ => Press::Route(format!("/settings/{slug}")),
            };
            row((icon, ""), label, String::new(), press)
        })
        .collect();
    match group {
        "yours" => {
            let unread = if cx.unread > 0 { format!("{} unread", cx.unread) } else { String::new() };
            rows.push(row(("Sparkles", "#c9302f"), "New for you", unread, Press::Open(Page::Notes)));
        }
        "device" => {
            rows.push(row(("Devices", "#0a6fb8"), "This device", crate::settings::device_summary(cx), Press::Open(Page::Device)));
            if crate::keys_page::offered() {
                rows.push(row(("Keyboard", "#5d6474"), "Keyboard shortcuts", String::new(), Press::Open(Page::Keys)));
            }
        }
        // In builds that aren't finished.
        "help" if crate::built::VERSION.contains('-') => {
            rows.push(row(("Palette", "#5d6474"), "App screens", String::new(), Press::Open(Page::Gallery)));
        }
        _ => {}
    }
    rows
}

/// A row of the menu, with its shape and colour.
fn tile(row: &MenuRow, label: &str, value: String, press: Press) -> Item {
    let danger = row.tint == "danger";
    Item::Tile(Tile {
        icon: settings_icons::named(&row.icon.web),
        tint: if danger { String::new() } else { row.tint.clone() },
        label: label.into(),
        value,
        danger,
        press: Some(press),
        ..Tile::default()
    })
}

/// The card's second line: the name signed in with, where another is shown, and what the account is.
fn about(account: &Account) -> String {
    let role = match account.role {
        Role::Admin => "Administrator",
        Role::Adult => "Adult",
        Role::Kids => "Kids",
        Role::Guest => "Guest",
        _ => "",
    };
    let role = crate::words::tr(role);
    match people::avatar::called(account) == account.name {
        true => role,
        false => format!("@{} · {role}", account.name),
    }
}

pub fn items(home: &Home<'_>, cx: &Context<'_>) -> Vec<Item> {
    let mut items = Vec::new();
    // The person first, over every group, as the web has it.
    match home.account {
        Some(account) => items.push(Item::Header {
            avatar: Avatar::of(account),
            label: people::avatar::called(account).to_owned(),
            value: about(account),
        }),
        None => items.push(Item::Text(format!("Signed in as {}.", cx.who), Tone::Quiet)),
    }
    if home.leaving {
        items.push(Item::Text("Sign out of this device?".into(), Tone::Plain));
        items.push(Item::Chips(vec![
            Chip::new("Sign out", Press::SignOut).danger(),
            Chip::new("Stay signed in", Press::StaySignedIn),
        ]));
    } else {
        items.push(Item::Chips(vec![
            Chip::new("Switch profile", Press::People(people::Do::SwitchProfile)),
            Chip::new("Sign out", Press::SignOut),
        ]));
    }
    items.push(Item::Field { field: Field::Find, label: "Search settings".into(), value: home.find.into() });
    let wanted = home.find.trim().to_lowercase();
    for group in &settings_menu().groups {
        let mut rows = Vec::new();
        for row in group.rows.iter().filter(|row| holds(row, home, cx)) {
            let own = own(row, home, cx);
            if cx.form == FormFactor::Tv && !row.path.is_empty() && elsewhere(row) {
                let label = own.as_ref().map_or(row.title.as_str(), |(label, ..)| label);
                rows.push(tile(row, label, "On a computer".into(), card_press(row)));
            } else if let Some((label, value, press)) = own {
                rows.push(tile(row, label, value, press));
            } else if !row.path.is_empty() {
                let press = Press::Route(row.path.clone());
                rows.push(tile(row, &row.title, String::new(), press));
            }
        }
        // The pages the menu has no row for come after its rows.
        rows.append(&mut beside(&group.id, home, cx));
        if group.id == "modules" {
            rows.append(&mut modules(&wanted, home));
        }
        if !wanted.is_empty() && !group.title.to_lowercase().contains(&wanted) {
            rows.retain(|item| matches!(item, Item::Tile(tile) if tile.label.to_lowercase().contains(&wanted)));
        }
        if !rows.is_empty() {
            items.push(Item::Heading(group.title.clone()));
            items.append(&mut rows);
        }
    }
    if wanted.is_empty() {
        items.push(Item::Heading("Signing out".into()));
        items.push(Item::Chips(vec![
            Chip::new("Sign out everywhere", Press::Open(Page::Everywhere)).danger(),
            Chip::new("Choose another server", Press::ChooseServer),
        ]));
    } else if !items.iter().any(|item| matches!(item, Item::Tile(_))) {
        items.push(Item::Text("Nothing in Settings matches.".into(), Tone::Quiet));
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habits::Habits;
    use crate::prefs::Prefs;

    fn labels(admin: bool, role: &str) -> Vec<String> {
        tiles(admin, role, FormFactor::Desktop).into_iter().map(|tile| tile.label).collect()
    }

    fn tiles(admin: bool, role: &str, form: FormFactor) -> Vec<Tile> {
        tiles_with(admin, role, form, &[])
    }

    fn tiles_with(admin: bool, role: &str, form: FormFactor, modules: &[ModuleHere]) -> Vec<Tile> {
        of(admin, role, form, modules, |home, cx| items(home, cx))
            .into_iter()
            .filter_map(|item| match item {
                Item::Tile(tile) => Some(tile),
                _ => None,
            })
            .collect()
    }

    /// Runs `work` with what a person of this role has in front of them.
    fn of(
        admin: bool,
        role: &str,
        form: FormFactor,
        modules: &[ModuleHere],
        work: impl FnOnce(&Home<'_>, &Context<'_>) -> Vec<Item>,
    ) -> Vec<Item> {
        let account: Account = serde_json::from_value(serde_json::json!({
            "id": "1", "name": "sam", "role": role, "hasPassword": true, "twoFactor": false,
            "showUsername": false, "createdAt": "2030-01-01T00:00:00Z",
        }))
        .unwrap();
        let (prefs, habits) = (Prefs::default(), Habits::default());
        let cx = Context {
            prefs: &prefs,
            habits: &habits,
            viewing: &Default::default(),
            destinations: &[],
            who: "sam",
            server_name: "Home",
            address: "http://localhost",
            version: "1",
            look: "",
            form,
            arranged: None,
            shows: Default::default(),
            canvas: true,
            fingerprint: None,
            reach: crate::servers::Reach::Unknown,
            unread: 0,
        };
        let home = Home { account: Some(&account), admin, looks_after: role != "kids", features: &Default::default(), modules, mine: &people::mine::Mine::with_games(), find: "", leaving: false };
        work(&home, &cx)
    }

    fn entry(module: &str, id: &str, menu: &str, admin: bool, run: (&str, &str)) -> ModuleMenu {
        serde_json::from_value(serde_json::json!({
            "module": module, "id": id, "menu": menu, "label": format!("Made {id}"), "admin": admin,
            "run": { run.0: run.1 },
        }))
        .unwrap()
    }

    /// Modules with the entries that the menu's own rows once stood for, and some a person shouldn't get.
    fn here() -> Vec<ModuleHere> {
        let module = |id: &str, sets: bool, menus: Vec<ModuleMenu>| ModuleHere {
            id: id.into(),
            name: format!("Made {id}"),
            menus,
            sets,
            ..ModuleHere::default()
        };
        let admin = |id: &str, slot: &str| {
            module(id, false, vec![entry(id, slot, "admin", true, ("page", &format!("{id}-{slot}")))])
        };
        vec![
            admin("wittytuner", "channels"),
            admin("wittyplay", "gaming"),
            admin("wittycouch", "couch"),
            admin("wittyarcade", "games"),
            admin("wittypads", "controllers"),
            admin("wittyrigs", "wittyrigs"),
            module(
                "madeup",
                false,
                vec![
                    entry("madeup", "mine", "account", false, ("view", "home")),
                    entry("madeup", "other", "account", false, ("page", "another-page")),
                    entry("madeup", "plus", "add", false, ("page", "madeup-plus")),
                ],
            ),
            module("plain", true, Vec::new()),
            module("empty", false, Vec::new()),
        ]
    }

    /// Every address reached from the first page, straight or by way of a module's own screen.
    fn reached(admin: bool, role: &str) -> Vec<String> {
        let here = here();
        let mut out = Vec::new();
        for tile in tiles_with(admin, role, FormFactor::Desktop, &here) {
            match tile.press {
                Some(Press::Route(to)) => out.push(to),
                Some(Press::Open(Page::Module(at))) => {
                    for item in of(admin, role, FormFactor::Desktop, &here, |home, _| module_items(home, at)) {
                        if let Item::Tile(Tile { press: Some(Press::Route(to)), .. }) = item {
                            out.push(to);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn every_modules_pages_are_reached_from_the_modules_group() {
        let found = reached(true, "admin");
        for to in [
            // All modules, where the channels modules follow are chosen.
            "/settings/modules",
            "/page/wittytuner-channels",
            "/page/wittyplay-gaming",
            "/page/wittycouch-couch",
            "/page/wittyarcade-games",
            "/page/wittypads-controllers",
            "/page/wittyrigs-wittyrigs",
            "/views/madeup/home",
            "/settings/modules/wittytuner",
            "/settings/modules/plain",
        ] {
            assert_eq!(found.iter().filter(|there| *there == to).count(), 1, "{to}: {found:?}");
        }
        assert!(!found.iter().any(|to| to.contains("another") || to.contains("plus") || to.contains("empty")), "{found:?}");
    }

    #[test]
    fn only_an_administrator_gets_an_administrators_page() {
        for (admin, role) in [(false, "adult"), (false, "kids"), (false, "guest"), (false, "admin"), (true, "adult"), (true, "newkind")] {
            let found = reached(admin, role);
            let modules: Vec<&String> = found
                .iter()
                .filter(|to| to.starts_with("/page/") || to.starts_with("/views/") || to.starts_with("/settings/modules"))
                .filter(|to| *to != "/settings/modules")
                .collect();
            assert_eq!(modules, ["/views/madeup/home", "/settings/modules/plain"], "{admin} {role}");
            if !admin {
                assert!(!found.iter().any(|to| to == "/settings/modules"), "{role}: {found:?}");
            }
        }
    }

    #[test]
    fn a_module_with_a_row_anyway_is_not_asked_whether_it_has_something_to_set() {
        let asked = |admin| {
            here().iter().filter(|module| asks_sets(module, admin)).map(|module| module.id.clone()).collect::<Vec<_>>()
        };
        assert_eq!(asked(true), ["wittyarcade", "wittypads", "plain", "empty"]);
        assert_eq!(asked(false).len(), here().len());
    }

    #[test]
    fn a_television_says_which_rows_are_changed_on_a_computer() {
        let value = |form, label: &str| {
            tiles(true, "admin", form).into_iter().find(|tile| tile.label == label).map(|tile| tile.value)
        };
        for label in ["Libraries", "Backup", "Network", "Name and logo"] {
            assert_eq!(value(FormFactor::Tv, label).as_deref(), Some("On a computer"), "{label}");
            assert_ne!(value(FormFactor::Desktop, label).as_deref(), Some("On a computer"), "{label}");
        }
        assert_ne!(value(FormFactor::Tv, "Password").as_deref(), Some("On a computer"));
    }

    #[test]
    fn a_child_sees_nothing_that_is_an_adults_or_an_administrators() {
        let rows = labels(false, "kids");
        for hidden in ["Password", "Your devices", "Two-step sign-in", "People and parental limits", "Network", "All modules", "Reset", "Backup"] {
            assert!(!rows.iter().any(|row| row == hidden), "{hidden}");
        }
        for shown in ["Layout", "This device", "About and licenses"] {
            assert!(rows.iter().any(|row| row == shown), "{shown}");
        }
    }

    #[test]
    fn what_a_profile_may_not_do_or_is_not_known_to_has_no_row() {
        let rows = labels(false, "adult");
        for hidden in ["Remote control", "Watch party", "Away from home"] {
            assert!(!rows.iter().any(|row| row == hidden), "{hidden}");
        }
    }

    #[test]
    fn an_administrator_has_every_group_and_no_row_twice() {
        let mut rows = labels(true, "admin");
        for shown in ["Password", "People and parental limits", "Network", "All modules", "Libraries", "Backup", "Help"] {
            assert!(rows.iter().any(|row| row == shown), "{shown}");
        }
        let count = rows.len();
        rows.sort();
        rows.dedup();
        assert_eq!(rows.len(), count);
    }
}
