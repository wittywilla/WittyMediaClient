//! Searching the server, and what this account searched for lately.

use std::collections::HashMap;

use witty_client_api::types::{
    ForgetRecentSearchesQuery, GetPictureQuery, Item, LibraryKind, RememberedSearch, SearchItemsQuery,
};

use super::Api;
use crate::search::{Found, Group, Hit, PAGE, line};

/// What each library holds, by its id.
pub type Kinds = HashMap<String, LibraryKind>;

/// The largest picture a card asks for: a television's card in real pixels. It is made smaller as it is decoded.
const PICTURE: (i32, i32) = (400, 600);

impl Api {
    /// The titles these words find, a page at a time. `known` is what the libraries hold, as far as that was asked
    /// before; it comes back when a title of a library that isn't in it was found.
    pub fn search(&self, words: &str, cursor: Option<String>, known: &Kinds) -> Result<(Found, Option<Kinds>), String> {
        let query = SearchItemsQuery {
            q: words.to_owned(),
            library: None,
            kind: None,
            module: None,
            module_kind: None,
            limit: Some(PAGE),
            cursor,
        };
        let page = self.call(async |client| client.search_items(&query).await)?;
        let new = page.items.iter().any(|item| !known.contains_key(&item.library_id));
        let learnt = new.then(|| self.kinds(&page.items));
        let kinds = learnt.as_ref().unwrap_or(known);
        let hits = page.items.iter().map(|item| self.hit(item, kinds.get(&item.library_id).copied())).collect();
        Ok((Found { hits, total: usize::try_from(page.total).unwrap_or(0), next: page.next_cursor }, learnt))
    }

    /// The server's short legal notice of this kind, as every client shows it.
    pub fn legal_notice(&self, kind: &str) -> Result<String, String> {
        let all = self.call(async |client| client.get_legal_notices().await)?;
        let words = all.notices.into_iter().find(|notice| notice.kind == kind).map(|notice| notice.text);
        words.filter(|words| !words.is_empty()).ok_or_else(|| "The server has no such notice.".to_owned())
    }

    /// What each library holds. Titles are grouped by their own kind when that can't be had, and a library the server
    /// doesn't list is remembered as that, so it isn't asked about with every search.
    fn kinds(&self, items: &[Item]) -> Kinds {
        let mut kinds: Kinds = items.iter().map(|item| (item.library_id.clone(), LibraryKind::Unknown)).collect();
        match self.call(async |client| client.list_libraries().await) {
            Ok(list) => kinds.extend(list.libraries.into_iter().map(|library| (library.id, library.kind))),
            Err(problem) => log::warn!("What the libraries hold wasn't had: {problem}"),
        }
        kinds
    }

    fn hit(&self, item: &Item, library: Option<LibraryKind>) -> Hit {
        let group = Group::of(item.kind, library);
        let pictures = item.pictures.as_ref();
        let picture = pictures.and_then(|pictures| {
            let (first, second) = if group.wide() {
                (&pictures.thumbnail, &pictures.poster)
            } else {
                (&pictures.poster, &pictures.thumbnail)
            };
            first.as_deref().or(second.as_deref())
        });
        let query = GetPictureQuery { w: Some(PICTURE.0), h: Some(PICTURE.1), strict: None };
        let picture = picture.and_then(|id| self.call(async |client| client.get_picture_path(id, &query)).ok());
        Hit { id: item.id.clone(), title: item.title.clone(), line: line(item.kind, item.year), group, picture }
    }

    /// What this account searched for lately, the newest first.
    pub fn recent_searches(&self) -> Result<Vec<String>, String> {
        self.call(async |client| client.list_recent_searches().await).map(|list| list.recent)
    }

    /// Keeps a search among the recent ones.
    pub fn remember_search(&self, words: &str) -> Result<(), String> {
        let body = RememberedSearch { q: words.to_owned() };
        self.call(async |client| client.remember_search(&body).await)
    }

    /// Forgets one recent search, or all of them.
    pub fn forget_searches(&self, words: Option<&str>) -> Result<(), String> {
        let query = ForgetRecentSearchesQuery { q: words.map(str::to_owned) };
        self.call(async |client| client.forget_recent_searches(&query).await)
    }
}
