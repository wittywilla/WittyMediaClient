//! The calls of the pages about people: profiles, their limits and time, and the devices signed in.

use std::collections::BTreeSet;

use witty_client_api::types::{
    AccountInput, ExtraTime, Item, ItemKind, Limits, ListItemsQuery, NewAccount, PasswordReset, PictureChoice,
    SearchItemsQuery,
};

use super::{Api, Failed};
use crate::people::limits::Named;
use crate::people::{Ask, Choices, Told};

/// How many titles of a library are looked at for the genres there are, and how many of each page.
const LOOKED_AT: usize = 1000;
const PAGE: i32 = 200;
/// How many titles a search for one to name in limits shows.
const FOUND: i32 = 20;

impl Api {
    pub(super) fn people(&self, ask: &Ask) -> Result<Told, Failed> {
        match ask {
            Ask::List => {
                self.attempt(async |client| client.list_accounts().await).map(|list| Told::People(list.accounts))
            }
            Ask::Create(new, limits) => self.create_profile(new, limits.as_deref()),
            Ask::Change(id, input) => self.change_profile(id, input),
            Ask::MyPicture(picture) => {
                let body = PictureChoice { picture: picture.clone() };
                self.attempt(async |client| client.set_my_picture(&body).await).map(|me| Told::Person(Box::new(me)))
            }
            Ask::SetPassword(id, password) => {
                let body = PasswordReset { password: password.clone() };
                self.attempt(async |client| client.reset_password(id, &body).await).map(|()| Told::Done)
            }
            Ask::NoPassword(id) => {
                self.attempt(async |client| client.remove_password(id).await).map(|()| Told::Done)
            }
            Ask::ResetTwoStep(id) => {
                self.attempt(async |client| client.reset_two_factor(id).await).map(|()| Told::Done)
            }
            Ask::Delete(id) => self.attempt(async |client| client.delete_account(id).await).map(|()| Told::Done),
            Ask::Limits(id) => {
                self.attempt(async |client| client.get_limits(id).await).map(|limits| Told::Limits(Box::new(limits)))
            }
            Ask::SetLimits(id, limits) => self
                .attempt(async |client| client.set_limits(id, limits).await)
                .map(|limits| Told::Limits(Box::new(limits))),
            Ask::Choices(named) => self.choices(named).map(|choices| Told::Choices(Box::new(choices))),
            Ask::Find(words) => {
                let query = SearchItemsQuery {
                    q: words.clone(),
                    library: None,
                    kind: None,
                    limit: Some(FOUND),
                    cursor: None,
                };
                self.attempt(async |client| client.search_items(&query).await)
                    .map(|page| Told::Found(page.items.iter().filter_map(named_as).collect()))
            }
            Ask::ScreenTime(id) => self
                .attempt(async |client| client.get_screen_time(id).await)
                .map(|time| Told::ScreenTime(Box::new(time))),
            Ask::Extra(id, minutes) => {
                let body = ExtraTime { minutes: *minutes };
                self.attempt(async |client| client.give_extra_time(id, &body).await)
                    .map(|time| Told::ScreenTime(Box::new(time)))
            }
            Ask::Sessions => {
                self.attempt(async |client| client.list_sessions().await).map(|list| Told::Sessions(list.sessions))
            }
            Ask::SignOut(ids) => {
                for id in ids {
                    match self.attempt(async |client| client.delete_session(id).await) {
                        // Gone already is signed out too.
                        Err(failed) if failed.status == 404 => {}
                        other => other?,
                    }
                }
                self.people(&Ask::Sessions)
            }
        }
    }

    fn change_profile(&self, id: &str, input: &AccountInput) -> Result<Told, Failed> {
        self.attempt(async |client| client.update_account(id, input).await).map(|one| Told::Person(Box::new(one)))
    }

    /// Adds a profile. One that has limits never stays without them: when they can't be put on it, it is taken away
    /// again, and when even that fails the words say that it is there and has none.
    fn create_profile(&self, new: &NewAccount, limits: Option<&Limits>) -> Result<Told, Failed> {
        let made = self.attempt(async |client| client.create_account(new).await)?;
        let Some(limits) = limits else { return Ok(Told::Person(Box::new(made))) };
        let Err(failed) = self.attempt(async |client| client.set_limits(&made.id, limits).await) else {
            return Ok(Told::Person(Box::new(made)));
        };
        let words = match self.attempt(async |client| client.delete_account(&made.id).await) {
            Ok(()) => format!("The profile wasn't added, because its limits couldn't be set. {}", failed.words),
            Err(_) => format!(
                "{} was added WITHOUT limits, and couldn't be taken away again. Set its limits or delete it before \
                 anybody uses it.",
                made.name
            ),
        };
        Err(Failed { words, status: 0, code: String::new(), field: None, current: None })
    }

    /// What limits can name. The server has no list of genres, so they are those of the first titles of each library.
    fn choices(&self, named: &[(Named, String)]) -> Result<Choices, Failed> {
        let libraries = self.attempt(async |client| client.list_libraries().await)?.libraries;
        let collections = self.attempt(async |client| client.list_collections().await)?.collections;
        let mut genres = BTreeSet::new();
        for library in &libraries {
            let (mut seen, mut cursor) = (0, None);
            loop {
                let query = ListItemsQuery {
                    library: Some(library.id.clone()),
                    limit: Some(PAGE),
                    cursor: cursor.take(),
                    ..ListItemsQuery::default()
                };
                let Ok(page) = self.attempt(async |client| client.list_items(&query).await) else { break };
                seen += page.items.len();
                genres.extend(page.items.into_iter().filter_map(|item| item.genres).flatten());
                cursor = page.next_cursor;
                if cursor.is_none() || seen >= LOOKED_AT {
                    break;
                }
            }
        }
        // A title that isn't there any more keeps its place in the limits, and the page says so.
        let titles = named
            .iter()
            .filter_map(|(what, id)| {
                let item = self.attempt(async |client| client.get_item(id).await).ok()?;
                Some((*what, id.clone(), called(&item)))
            })
            .collect();
        Ok(Choices {
            libraries: libraries.into_iter().map(|library| (library.id, library.name)).collect(),
            collections: collections.into_iter().map(|collection| (collection.id, collection.name)).collect(),
            genres: genres.into_iter().collect(),
            titles,
        })
    }
}

fn called(item: &Item) -> String {
    match item.year {
        Some(year) => format!("{} ({year})", item.title),
        None => item.title.clone(),
    }
}

/// A title as limits name it: a show by its own list, and everything that stands by itself by the other.
fn named_as(item: &Item) -> Option<(Named, String, String)> {
    let named = match item.kind {
        ItemKind::Show => Named::Show,
        ItemKind::Season | ItemKind::Episode | ItemKind::Extra | ItemKind::Track | ItemKind::Unknown => return None,
        _ => Named::Title,
    };
    Some((named, item.id.clone(), called(item)))
}
