//! The calls of the pages about people: profiles, their limits and time, and the devices signed in.

use std::time::Duration;

use witty_client_api::types::{
    Account, AccountInput, ExtraTime, ExtraTimeRequest, GetAccountHistoryQuery, GetActivityQuery, GetWatchHistoryQuery, Item,
    ItemKind, LeaveProfile, Limits, ListGenresQuery, NewAccount, PasswordReset, PictureChoice, ScreenTime,
    SearchItemsQuery, WatchHistoryEntry,
};

use super::{Api, Failed, SignIn};
use crate::people::history;
use crate::people::limits::Named;
use crate::people::mine::Mine;
use crate::people::{Ask, Choices, Parent, Told, report, switches, titles};

/// How long the server has to answer a call that the generated ones don't have yet.
const LIMIT: Duration = Duration::from_secs(20);
/// How many titles a search for one to name in limits shows.
const FOUND: i32 = 20;

impl Api {
    pub(super) fn people(&self, ask: &Ask) -> Result<Told, Failed> {
        match ask {
            Ask::List => {
                self.attempt(async |client| client.list_accounts().await).map(|list| Told::People(list.accounts))
            }
            Ask::Create(new, limits, shown) => self.create_profile(new, limits.as_deref(), shown.as_deref()),
            Ask::Ratings => {
                self.attempt(async |client| client.get_ratings().await).map(|guide| Told::Ratings(guide.systems))
            }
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
                    module: None,
                    module_kind: None,
                    limit: Some(FOUND),
                    cursor: None,
                };
                self.attempt(async |client| client.search_items(&query).await)
                    .map(|page| Told::Found(page.items.iter().filter_map(named_as).collect()))
            }
            Ask::Switches(id) => self.module_switches("GET", id, None),
            Ask::SetSwitches(id, sent) => {
                let mut answer = Err(said("There was nothing to save."));
                for some in sent.chunks(switches::MOST_AT_ONCE) {
                    let some: Vec<_> = some.iter().map(|(id, off)| serde_json::json!({"id": id, "off": off})).collect();
                    let body = serde_json::json!({ "switches": some });
                    answer = Ok(self.module_switches("PUT", id, Some(&body))?);
                }
                answer
            }
            Ask::Activity(id) => {
                let query = GetActivityQuery { days: Some(report::DAYS) };
                self.attempt(async |client| client.get_activity(id, &query).await)
                    .map(|activity| Told::Activity(Box::new(activity)))
            }
            Ask::ClearActivity(id) => self.attempt(async |client| client.clear_activity(id).await).map(|()| Told::Done),
            Ask::ScreenTime(id) => self
                .attempt(async |client| client.get_screen_time(id).await)
                .map(|time| Told::ScreenTime(Box::new(time))),
            Ask::Extra(id, minutes) => {
                let body = ExtraTime { minutes: *minutes };
                self.attempt(async |client| client.give_extra_time(id, &body).await)
                    .map(|time| Told::ScreenTime(Box::new(time)))
            }
            Ask::More { whose, minutes, parent } => self.more_time(whose, *minutes, parent),
            Ask::Request(minutes) => {
                let body = ExtraTime { minutes: *minutes };
                self.attempt(async |client| client.request_extra_time(&body).await).map(|asked| {
                    Told::Asked(crate::people::mine::Asked { minutes: asked.minutes, given: asked.given })
                })
            }
            Ask::TitleRequests => self.title_requests().map(Told::Titles),
            Ask::RequestTitle(words, item) => self.request_title(words, item.as_deref()).map(Told::TitleAsked),
            Ask::Mine => self.mine().map(Told::Mine),
            Ask::History(want) => self.history(want).map(Told::History),
            Ask::ClearHistory(None) => {
                self.attempt_within(LIMIT, async |client| client.clear_watch_history().await).map(|()| Told::Done)
            }
            Ask::ClearHistory(Some(id)) => {
                self.attempt_within(LIMIT, async |client| client.clear_account_history(id).await).map(|()| Told::Done)
            }
            Ask::LeaveByPin(pin) => {
                let body = LeaveProfile { parents_pin: pin.clone() };
                self.attempt_within(LIMIT, async |client| client.leave_kept_profile(&body).await).map(|()| Told::Done)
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

    /// What the modules may do for one account, read or saved.
    fn module_switches(&self, method: &str, id: &str, body: Option<&serde_json::Value>) -> Result<Told, Failed> {
        let path = format!("/api/v2/accounts/{id}/module-switches");
        let answer = self.within(LIMIT, method, &path, body).map_err(|mut failed| {
            if let Some(words) = switches::refusal(failed.status, &failed.code) {
                failed.words = words.to_owned();
            }
            failed
        })?;
        serde_json::from_slice::<switches::Answer>(&answer).map(|read| Told::Switches(Box::new(read))).map_err(|error| {
            log::warn!("The module switches can't be read: {error}");
            said(UNREAD)
        })
    }

    /// Some of what was watched: one's own, or that of a profile this person looks after.
    fn history(&self, want: &history::Want) -> Result<history::Part, Failed> {
        let (days, cursor, limit) = (Some(want.days), want.cursor.clone(), Some(50));
        let found = match &want.whose {
            None => {
                let query = GetWatchHistoryQuery { days, cursor, limit };
                self.attempt_within(LIMIT, async |client| client.get_watch_history(&query).await)?
            }
            Some(id) => {
                let query = GetAccountHistoryQuery { days, cursor, limit };
                self.attempt_within(LIMIT, async |client| client.get_account_history(id, &query).await)?
            }
        };
        let entry = |one: WatchHistoryEntry| history::Entry {
            day: one.day,
            item_id: one.item_id,
            title: one.title,
            show: one.show,
            seconds: one.seconds,
        };
        Ok(history::Part { entries: found.entries.into_iter().map(entry).collect(), next: found.next })
    }

    /// What this account may do. An answer that can't be read is none, so nothing is allowed by it.
    pub(super) fn mine(&self) -> Result<Mine, Failed> {
        // Read as it was sent: the pinned `MyFeatures` has no `tunerChannels` or `libraryChannels` yet.
        let answer = self.within(LIMIT, "GET", "/api/v2/me/limits", None)?;
        Mine::read(&answer).ok_or_else(|| said(UNREAD))
    }

    /// How an account's own time stands.
    pub fn screen_time(&self, id: &str) -> Result<ScreenTime, String> {
        self.call(async |client| client.get_screen_time(id).await)
    }

    /// A parent who is at this device gives its profile more time. With a name and password they are signed in beside
    /// it, for this one call, and signed out again: this device's own sign-in never changes, and nothing is kept.
    fn more_time(&self, whose: &str, minutes: i32, parent: &Parent) -> Result<Told, Failed> {
        let (name, password, code) = match parent {
            Parent::Account { name, password, code } => (name, password, code),
            Parent::Pin(pin) => {
                let body = extra(minutes, pin);
                return self
                    .attempt_within(LIMIT, async |client| client.ask_for_extra_time(&body).await)
                    .map(|time| Told::ScreenTime(Box::new(time)));
            }
        };
        let mut beside = self.beside();
        match beside.sign_in(name, Some(password.expose()), code.as_deref()).map_err(|words| said(&words))? {
            SignIn::Done => {}
            SignIn::CodeNeeded => return Ok(Told::CodeNeeded),
            SignIn::CodeWrong => return Err(said("That code isn't right. Try the next one.")),
        }
        let given = beside.people(&Ask::Extra(whose.to_owned(), minutes));
        if let Err(error) = beside.sign_out() {
            log::warn!("The server didn't hear that the parent is done: {error}");
        }
        given
    }

    /// Refused before any call unless this profile may ask for titles, as its limits say.
    fn may_ask_titles(&self) -> Result<(), Failed> {
        if self.mine()?.may_ask_for_titles() {
            Ok(())
        } else {
            Err(said("Titles can't be asked for on this profile."))
        }
    }

    /// What this profile has asked for, as the server keeps it. A state that can't be read is left out.
    fn title_requests(&self) -> Result<Vec<titles::Request>, Failed> {
        self.may_ask_titles()?;
        let answer = self.within(LIMIT, "GET", "/api/v2/me/title-requests", None)?;
        titles::read(&answer).ok_or_else(|| said(UNREAD))
    }

    /// Asks a parent for one title. Refused here, not sent, when the words don't fit or titles can't be asked for.
    fn request_title(&self, words: &str, item: Option<&str>) -> Result<titles::Request, Failed> {
        if !titles::words_fit(words) {
            return Err(said("Say the title in up to 200 letters."));
        }
        self.may_ask_titles()?;
        let body = titles::ask_body(words, item);
        let answer = self.within(LIMIT, "POST", "/api/v2/me/title-requests", Some(&body))?;
        serde_json::from_slice::<titles::Request>(&answer).map_err(|error| {
            log::warn!("The title request can't be read: {error}");
            said(UNREAD)
        })
    }

    /// Signs out every device of this account but this one. One that couldn't be is an error: "everywhere" is never said
    /// of less.
    pub(super) fn sign_out_others(&self) -> Result<(), Failed> {
        let sessions = self.attempt(async |client| client.list_sessions().await)?.sessions;
        let others = sessions.into_iter().filter(|session| !session.current).map(|session| session.id).collect();
        self.people(&Ask::SignOut(others)).map(drop)
    }

    fn change_profile(&self, id: &str, input: &AccountInput) -> Result<Told, Failed> {
        self.attempt(async |client| client.update_account(id, input).await).map(|one| Told::Person(Box::new(one)))
    }

    /// Adds a profile. One that has limits never stays without them: when they can't be put on it, it is taken away
    /// again, and when even that fails the words say that it is there and has none.
    fn create_profile(&self, new: &NewAccount, limits: Option<&Limits>, shown: Option<&str>) -> Result<Told, Failed> {
        let made = self.attempt(async |client| client.create_account(new).await)?;
        let Some(limits) = limits else { return Ok(self.named(made, shown)) };
        let Err(failed) = self.attempt(async |client| client.set_limits(&made.id, limits).await) else {
            return Ok(self.named(made, shown));
        };
        let words = match self.attempt(async |client| client.delete_account(&made.id).await) {
            Ok(()) => format!("The profile wasn't added, because its limits couldn't be set. {}", failed.words),
            Err(_) => format!(
                "{} was added WITHOUT limits, and couldn't be taken away again. Set its limits or delete it before \
                 anybody uses it.",
                made.name
            ),
        };
        Err(said(&words))
    }

    /// The new profile with the name it is shown by. The server takes that only on a profile that is there, and one
    /// that couldn't be given it is still added: the name can be set on its page.
    fn named(&self, made: Account, shown: Option<&str>) -> Told {
        let Some(shown) = shown else { return Told::Person(Box::new(made)) };
        let input = AccountInput {
            name: made.name.clone(),
            display_name: Some(shown.to_owned()),
            picture: made.picture.clone(),
            show_username: Some(made.show_username),
        };
        let changed = self.attempt(async |client| client.update_account(&made.id, &input).await);
        Told::Person(Box::new(changed.unwrap_or(made)))
    }

    /// What limits can name. The genres are by the names the server compares with.
    fn choices(&self, named: &[(Named, String)]) -> Result<Choices, Failed> {
        let libraries = self.attempt(async |client| client.list_libraries().await)?.libraries;
        let collections = self.attempt(async |client| client.list_collections().await)?.collections;
        let query = ListGenresQuery::default();
        let genres = self.attempt_within(LIMIT, async |client| client.list_genres(&query).await)?.genres;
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
            genres: genres.into_iter().map(|genre| genre.name).collect(),
            titles,
        })
    }
}

const UNREAD: &str = "The server's answer can't be read. The server or this app may need an update.";

/// What a parent's yes with the PIN is sent as.
fn extra(minutes: i32, pin: &witty_client_api::Secret) -> ExtraTimeRequest {
    let parents_pin = Some(pin.clone());
    ExtraTimeRequest { minutes: minutes.clamp(1, 240), parents_pin, name: None, password: None, code: None }
}

/// Something that went wrong, in words of the app's own.
fn said(words: &str) -> Failed {
    Failed { words: words.to_owned(), status: 0, code: String::new(), field: None, current: None }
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

#[cfg(test)]
mod tests {
    use witty_client_api::Secret;

    #[test]
    fn the_parents_pin_goes_under_its_own_name_with_minutes_the_server_takes() {
        let sent = |minutes| serde_json::to_value(super::extra(minutes, &Secret::new("2468"))).unwrap();
        assert_eq!(sent(30), serde_json::json!({"minutes": 30, "parentsPin": "2468"}));
        assert_eq!(sent(900)["minutes"], 240);
        assert_eq!(sent(0)["minutes"], 1);
    }
}
