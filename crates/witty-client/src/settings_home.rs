//! The first page of the settings: the groups and rows of the settings menu every app shares, from the catalogue. A row
//! this app has a screen for opens it. Any other opens the server's own page, so nothing is written twice; on a
//! television, one that isn't offered there shows a code to scan instead.

use witty_client_api::types::{Account, FormFactor, Role};
use witty_screens::{MenuRow, settings_menu};

use crate::diagnostics;
use crate::people::{self, avatar::Avatar};
use crate::settings::{Chip, Context, Item, Page, Press, Tile, Tone};
use crate::settings_icons;

/// What the page knows besides [`Context`].
pub struct Home<'a> {
    pub account: Option<&'a Account>,
    pub admin: bool,
    pub looks_after: bool,
    pub features: &'a crate::features::Features,
    /// What this account may do.
    pub mine: &'a people::mine::Mine,
}

/// Whether every condition of a row holds. One this app doesn't know keeps the row out, as the menu has it.
fn holds(row: &MenuRow, home: &Home<'_>, cx: &Context<'_>) -> bool {
    let adult = home.admin || home.account.is_some_and(|account| matches!(account.role, Role::Adult | Role::Admin));
    let has = |start: &str| cx.destinations.iter().any(|(route, _)| route.starts_with(start));
    // Two rows whose conditions don't say that they can be turned off.
    let off = matches!(row.id.as_str(), "away" | "editLayout") && !home.mine.may(&row.id);
    !off && home.features.has_row(&row.id) && row.when.iter().all(|when| match when.as_str() {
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
        "signInTv" => ("Sign in another device", String::new(), Press::ApproveDevice),
        "profiles" if home.looks_after => ("Profiles", "And parental limits".into(), people(people::Page::List)),
        "remoteControl" => {
            ("Playing on other devices", String::new(), Press::Remote(crate::remote::pages::Do::Show))
        }
        "watchParty" => ("Watch party", String::new(), Press::Party(crate::party::pages::Do::Show)),
        "away" => ("Away from home", String::new(), Press::Away(crate::away::pages::Do::Show)),
        // The layout and its colours are on one page.
        "look" => ("Look and theme", String::new(), Press::Open(Page::Look)),
        "playingHere" => {
            ("While watching", crate::settings::playing_summary(cx.habits), Press::Open(Page::Playing))
        }
        "servers" => ("Servers on this device", server_mark(cx), Press::Servers),
        "network" => ("Network", String::new(), Press::Open(Page::Network)),
        "nameAndLogo" => ("Server name and badge", cx.server_name.into(), Press::Open(Page::Name)),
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

/// The rows this app has beside the menu's, at the start of a group.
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
    match group {
        // The card across the top says who it is; without an account there is only this.
        "account" if home.account.is_none() => vec![Item::Text(format!("Signed in as {}.", cx.who), Tone::Quiet)],
        "yours" => vec![
            row(("Sparkles", "#c9302f"), "New for you", if cx.unread > 0 { format!("{} unread", cx.unread) } else { String::new() }, Press::Open(Page::Notes)),
        ],
        "device" => {
            let mut rows = vec![row(("Devices", "#0a6fb8"), "This device", crate::settings::device_summary(cx), Press::Open(Page::Device))];
            if crate::keys_page::offered() {
                rows.push(row(("Keyboard", "#5d6474"), "Keyboard shortcuts", String::new(), Press::Open(Page::Keys)));
            }
            rows
        }
        // In builds that aren't finished.
        "help" if crate::built::VERSION.contains('-') => {
            vec![row(("Palette", "#5d6474"), "App screens", String::new(), Press::Open(Page::Gallery))]
        }
        "server" if home.admin => vec![row(("Users", "#b8500d"), "Signing in and kids", String::new(), Press::Open(Page::Household))],
        _ => Vec::new(),
    }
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

pub fn items(home: &Home<'_>, cx: &Context<'_>) -> Vec<Item> {
    let mut items = Vec::new();
    // The person first, over every group.
    if let Some(account) = home.account {
        items.push(Item::Person {
            avatar: Avatar::of(account),
            label: people::avatar::called(account).to_owned(),
            value: "Your profile".into(),
            press: Press::People(people::Do::Person(account.id.clone())),
        });
    }
    for group in &settings_menu().groups {
        let mut rows = beside(&group.id, home, cx);
        for row in group.rows.iter().filter(|row| holds(row, home, cx)) {
            // The account's names are on its profile, and the theme is on the page of the look.
            if matches!(row.id.as_str(), "names" | "theme") {
                continue;
            }
            if let Some((label, value, press)) = own(row, home, cx) {
                rows.push(tile(row, label, value, press));
            } else if !row.path.is_empty() {
                let press = Press::Route(row.path.clone());
                rows.push(tile(row, &row.title, String::new(), press));
            }
        }
        if !rows.is_empty() {
            items.push(Item::Heading(group.title.clone()));
            items.append(&mut rows);
        }
    }
    items.push(Item::Heading("Signing out".into()));
    items.push(Item::Chips(vec![
        Chip::new("Sign out", Press::SignOut).danger(),
        Chip::new("Sign out everywhere", Press::Open(Page::Everywhere)).danger(),
        Chip::new("Switch profile", Press::People(people::Do::SwitchProfile)),
        Chip::new("Choose another server", Press::ChooseServer),
    ]));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habits::Habits;
    use crate::prefs::Prefs;

    fn labels(admin: bool, role: &str) -> Vec<String> {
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
            form: FormFactor::Desktop,
            arranged: None,
            shows: Default::default(),
            fingerprint: None,
            reach: crate::servers::Reach::Unknown,
            unread: 0,
        };
        let home = Home { account: Some(&account), admin, looks_after: role != "kids", features: &Default::default(), mine: &Default::default() };
        items(&home, &cx)
            .into_iter()
            .filter_map(|item| match item {
                Item::Tile(tile) => Some(tile.label),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_child_sees_nothing_that_is_an_adults_or_an_administrators() {
        let rows = labels(false, "kids");
        for hidden in ["Password", "Two-step sign-in", "Profiles", "Network", "Module store", "Reset", "Backup"] {
            assert!(!rows.iter().any(|row| row == hidden), "{hidden}");
        }
        for shown in ["Your devices", "Look and theme", "This device", "About and licenses"] {
            assert!(rows.iter().any(|row| row == shown), "{shown}");
        }
    }

    #[test]
    fn what_a_profile_may_not_do_or_is_not_known_to_has_no_row() {
        let rows = labels(false, "adult");
        for hidden in ["Playing on other devices", "Watch party", "Away from home"] {
            assert!(!rows.iter().any(|row| row == hidden), "{hidden}");
        }
    }

    #[test]
    fn an_administrator_has_every_group_and_no_row_twice() {
        let mut rows = labels(true, "admin");
        for shown in ["Password", "Profiles", "Network", "Module store", "Libraries", "Backup", "Help"] {
            assert!(rows.iter().any(|row| row == shown), "{shown}");
        }
        let count = rows.len();
        rows.sort();
        rows.dedup();
        assert_eq!(rows.len(), count);
    }
}
