//! The first page of the settings: the groups and rows of the settings menu every app shares, from the catalogue. A row
//! this app has a screen for opens it. Any other opens the server's own page, so nothing is written twice; on a
//! television, one that isn't offered there shows a code to scan instead.

use witty_client_api::types::{Account, FormFactor, Role};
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
    /// What this account may do.
    pub mine: &'a people::mine::Mine,
    /// What is typed in the search over the rows.
    pub find: &'a str,
    /// "Sign out" was pressed, and is asked about.
    pub leaving: bool,
}

/// Whether every condition of a row holds. One this app doesn't know keeps the row out, as the menu has it.
fn holds(row: &MenuRow, home: &Home<'_>, cx: &Context<'_>) -> bool {
    let adult = home.admin || home.account.is_some_and(|account| matches!(account.role, Role::Adult | Role::Admin));
    let has = |start: &str| cx.destinations.iter().any(|(route, _)| route.starts_with(start));
    // Two rows whose conditions don't say that they can be turned off.
    let off = matches!(row.id.as_str(), "away" | "editLayout") && !home.mine.may(&row.id);
    !off && home.features.has_row(&row.id)
        && row.when.iter().all(|when| match when.as_str() {
            "admin" => home.admin,
            "adult" | "twoStep" => adult,
            "tv" => cx.form == FormFactor::Tv,
            "notTv" => cx.form != FormFactor::Tv,
            "app" | "servers" | "looks" | "remote" | "parties" | "layoutEditor" | "fromAway" => true,
            "moduleSettings" => adult,
            "games" => home.admin || has("/games"),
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
        "remoteControl" => ("Remote control", String::new(), Press::Remote(crate::remote::pages::Do::Show)),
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
            rows.push(row(
                ("Devices", "#0a6fb8"),
                "This device",
                crate::settings::device_summary(cx),
                Press::Open(Page::Device),
            ));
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
        let home = Home {
            account: Some(&account),
            admin,
            looks_after: role != "kids",
            features: &Default::default(),
            mine: &Default::default(),
            find: "",
            leaving: false,
        };
        items(&home, &cx)
            .into_iter()
            .filter_map(|item| match item {
                Item::Tile(tile) => Some(tile),
                _ => None,
            })
            .collect()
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
        for hidden in [
            "Password",
            "Your devices",
            "Two-step sign-in",
            "People and parental limits",
            "Network",
            "Module store",
            "Reset",
            "Backup",
        ] {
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
        for shown in
            ["Password", "People and parental limits", "Network", "Module store", "Libraries", "Backup", "Help"]
        {
            assert!(rows.iter().any(|row| row == shown), "{shown}");
        }
        let count = rows.len();
        rows.sort();
        rows.dedup();
        assert_eq!(rows.len(), count);
    }
}
