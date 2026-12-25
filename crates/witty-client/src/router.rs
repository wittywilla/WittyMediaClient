//! Which page a route in the app is, and what to tell the server about it: WittyScreens' "Routes" table. Routes that
//! open a screen the app draws itself aren't here, so they find no page. The modules' routes aren't here either: the
//! server lists them ([`crate::modroutes`]).

use crate::livetv;
use crate::modroutes::{Role, Routes};

/// A page to ask the server for.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    pub page: String,
    /// What the page is about: `("item", "104")`.
    pub params: Vec<(&'static str, String)>,
    /// The rest of its address, for the page to read: its tab, what it is sorted and filtered by.
    pub query: Vec<(String, String)>,
}

/// A route, the page it shows, and the parameters. `{name}` is from the route, `?name` from its query.
pub type Row = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

const ROUTES: &[Row] = &[
    ("/", "home", &[]),
    ("/libraries", "libraries", &[]),
    ("/library/{library}", "library", &[("library", "{library}")]),
    ("/item/{item}", "detail", &[("item", "{item}")]),
    ("/show/{show}", "detail", &[("show", "{show}")]),
    ("/album/{library}", "detail", &[("album", "?album"), ("artist", "?artist"), ("library", "{library}")]),
    ("/artist/{library}", "detail", &[("artist", "?name"), ("library", "{library}")]),
    ("/collections/{collection}", "detail", &[("collection", "{collection}")]),
    ("/person/{person}", "detail", &[("person", "{person}")]),
    ("/collections", "collections", &[]),
    ("/search", "search", &[("q", "?q")]),
    ("/music", "music", &[]),
    ("/photos", "photos", &[]),
    ("/books", "books", &[]),
    ("/games", "games", &[]),
    ("/studio/{name}", "studio", &[("name", "{name}")]),
    ("/network/{name}", "network", &[("name", "{name}")]),
    ("/category/{name}", "category", &[("name", "{name}")]),
    ("/versions/{item}", "versions", &[("item", "{item}")]),
    ("/save-to/{item}", "save-to", &[("item", "{item}")]),
    ("/devices", "devices", &[]),
    ("/creators", "creators", &[]),
    ("/creator/{item}", "creator", &[("item", "{item}")]),
    ("/comments/{item}", "comments", &[("item", "{item}")]),
    ("/markers/{item}", "markers", &[("item", "{item}")]),
    ("/canvas/{item}", "canvas", &[("item", "{item}")]),
    ("/smart-list", "smart-list", &[]),
    ("/manage/libraries", "manage-libraries", &[]),
    ("/manage/library/{item}", "manage-library", &[("item", "{item}")]),
    ("/manage/matches", "fix-matches", &[]),
    ("/manage/match/{item}", "match", &[("item", "{item}")]),
    ("/year", "year", &[]),
    ("/activity", "activity", &[]),
    ("/notifications", "notifications", &[]),
    // The legal words are a page of the server's, drawn like any other.
    ("/legal", "you/legal", &[]),
    ("/page/{id}", "{id}", &[("item", "?item"), ("name", "?name"), ("of", "?of"), ("tab", "?tab")]),
];

/// The page a route shows, or `None` for a route this app can't open as a page. The app's own routes first, then the
/// modules' as the server lists them.
pub fn resolve(modules: &Routes, route: &str) -> Option<Target> {
    let (path, query) = route.split_once('?').unwrap_or((route, ""));
    let path: Vec<&str> = path.split('/').collect();
    let query: Vec<(&str, &str)> = query.split('&').filter_map(|pair| pair.split_once('=')).collect();
    // What the address says beside the parameters is the page's own to read.
    let rest = |own: &dyn Fn(&str) -> bool| -> Vec<(String, String)> {
        query
            .iter()
            .filter(|(name, value)| !value.is_empty() && !own(name))
            .map(|(name, value)| (decode(name), decode(value)))
            .collect()
    };
    let own = ROUTES.iter().find_map(|(pattern, page, params)| {
        let pattern: Vec<&str> = pattern.split('/').collect();
        if pattern.len() != path.len() {
            return None;
        }
        let mut found: Vec<(&str, &str)> = Vec::new();
        for (want, got) in pattern.iter().zip(&path) {
            match want.strip_prefix('{').and_then(|name| name.strip_suffix('}')) {
                Some(_) if got.is_empty() => return None,
                Some(name) => found.push((name, got)),
                None if want == got => {}
                None => return None,
            }
        }
        let from =
            |name: &str| found.iter().chain(&query).find(|(key, _)| *key == name).map(|(_, value)| decode(value));
        let page = match page.strip_prefix('{').and_then(|name| name.strip_suffix('}')) {
            Some(name) => from(name)?,
            None => (*page).to_owned(),
        };
        let query = rest(&|name| params.iter().any(|(own, _)| *own == name));
        let params = params
            .iter()
            .filter_map(|(name, value)| {
                let from_where = value.trim_start_matches(['{', '?']).trim_end_matches('}');
                Some((*name, from(from_where)?))
            })
            .collect();
        Some(Target { page, params, query })
    });
    own.or_else(|| {
        // Live TV's player is a screen of the app's own.
        let found = modules.find(route).filter(|found| !(found.module == livetv::MODULE && found.is(Role::Player)))?;
        let query = rest(&|name| found.route.params.contains_key(name));
        Some(Target { page: found.route.page.clone(), params: found.params, query })
    })
}

/// A route with these values of its query changed. An empty one is taken away.
pub fn with_query(route: &str, changes: &[(String, String)]) -> String {
    let (path, query) = route.split_once('?').unwrap_or((route, ""));
    let mut pairs: Vec<(String, String)> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (decode(name), decode(value)))
        .filter(|(name, _)| !changes.iter().any(|(changed, _)| changed == name))
        .collect();
    pairs.extend(changes.iter().filter(|(_, value)| !value.is_empty()).cloned());
    let query: Vec<String> = pairs
        .iter()
        .map(|(name, value)| format!("{}={}", crate::api::encode(name), crate::api::encode(value)))
        .collect();
    if query.is_empty() { path.to_owned() } else { format!("{path}?{}", query.join("&")) }
}

/// Reads `%20` and the like. What can't be read is left as it came.
pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes.get(at + 1..at + 3).and_then(|pair| std::str::from_utf8(pair).ok());
        match (bytes[at], hex.and_then(|hex| u8::from_str_radix(hex, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modroutes::sample;

    fn resolve(route: &str) -> Option<Target> {
        super::resolve(&sample(), route)
    }

    #[test]
    fn a_route_is_a_page_and_what_it_is_about() {
        let target = resolve("/item/104").unwrap();
        assert_eq!((target.page.as_str(), target.params), ("detail", vec![("item", "104".to_owned())]));
        assert_eq!(resolve("/").unwrap().page, "home");
        assert_eq!(resolve("/page/mine").unwrap().page, "mine");
    }

    #[test]
    fn the_query_counts_too() {
        let target = resolve("/album/3?album=Made%20Up&artist=Nobody").unwrap();
        assert_eq!(
            target.params,
            [("album", "Made Up".to_owned()), ("artist", "Nobody".to_owned()), ("library", "3".to_owned())]
        );
        // A page of a module's is about something too: one console, or one saved moment of a game.
        let console = resolve("/page/wittyplay-console?item=made-up&name=Made+Up").unwrap();
        assert_eq!(console.page, "wittyplay-console");
        assert_eq!(console.params, [("item", "made-up".to_owned()), ("name", "Made Up".to_owned())]);
        // The books of one author, in the library they were looked at in.
        let author = resolve("/page/wittyebook-author?item=made-up&name=Nobody&of=3").unwrap();
        assert_eq!(author.params[2], ("of", "3".to_owned()));
        let show = resolve("/sample/show/12?name=Made%20Up").unwrap();
        assert_eq!(show.page, "sample-show");
        assert_eq!(show.params, [("item", "12".to_owned()), ("name", "Made Up".to_owned())]);
        // A parameter that isn't there is left out.
        assert_eq!(resolve("/search").unwrap().params, []);
    }

    #[test]
    fn a_filter_is_part_of_the_address_until_it_is_taken_away() {
        let route =
            with_query("/library/3", &[("genre".into(), "Made up & more".into()), ("sort".into(), "year".into())]);
        assert_eq!(resolve(&route).unwrap().query[0], ("genre".to_owned(), "Made up & more".to_owned()));
        assert_eq!(
            with_query(&route, &[("genre".into(), String::new()), ("sort".into(), String::new())]),
            "/library/3"
        );
    }

    #[test]
    fn screens_the_app_draws_have_no_page() {
        for route in ["/sample/live/tune/lib-4", "/settings", "/watch/9", "/game/7", "/nowhere", "/item/", "/item/1/2"]
        {
            assert_eq!(resolve(route), None, "{route}");
        }
    }
}
