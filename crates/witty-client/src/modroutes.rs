//! The modules' routes in this app, as the joined server lists them for this person and this kind of device. None of
//! them is written here: a route the server doesn't list is not opened. The app's router reads them beside its own,
//! and where the app has to know what a page of a module is for, it asks by a [`Role`] of its own.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::keep;

const FILE: &str = "module-routes.json";

/// The parameters a page can be about. Others a route names are left out.
const PARAMS: [&str; 15] = [
    "item",
    "show",
    "library",
    "collection",
    "person",
    "album",
    "artist",
    "name",
    "q",
    "of",
    "tab",
    "query",
    "key",
    "from",
    "to",
];

/// What the app itself needs a page of a module to be for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The module's front page: the one named as the module is.
    Home,
    /// Plays one of the module's streams, which the app does itself: it takes `key`, `from` and `to`.
    Player,
    /// These two can't be told from a route's shape, so the route has to say: `"role": "recordings"` in its `params`.
    Recordings,
    Search,
}

impl Role {
    fn word(self) -> &'static str {
        match self {
            Role::Home => "home",
            Role::Player => "player",
            Role::Recordings => "recordings",
            Role::Search => "search",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    pub pattern: String,
    pub page: String,
    pub params: BTreeMap<String, String>,
}

impl Route {
    fn is(&self, module: &str, role: Role) -> bool {
        if let Some(said) = self.params.get("role") {
            return *said == role.word();
        }
        match role {
            Role::Home => self.page == module,
            Role::Player => {
                self.pattern.contains("{key}")
                    && ["key", "from", "to"].iter().all(|name| self.params.contains_key(*name))
            }
            Role::Recordings | Role::Search => false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Module {
    pub id: String,
    pub routes: Vec<Route>,
}

/// What the server answered, and the tag it gave the answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Routes {
    pub etag: String,
    pub modules: Vec<Module>,
}

/// A route of a module's that an address is, and what the address says.
pub struct Found<'a> {
    pub module: &'a str,
    pub route: &'a Route,
    /// What the address says, by the names of the route's parameters.
    pub params: Vec<(&'static str, String)>,
}

impl Found<'_> {
    pub fn is(&self, role: Role) -> bool {
        self.route.is(self.module, role)
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(own, _)| *own == name).map(|(_, value)| value.as_str())
    }
}

type Pairs<'a> = Vec<(&'a str, &'a str)>;

fn pairs(query: &str) -> Pairs<'_> {
    query.split('&').filter_map(|pair| pair.split_once('=')).collect()
}

fn braced(part: &str) -> Option<&str> {
    part.strip_prefix('{').and_then(|name| name.strip_suffix('}'))
}

/// What a pattern's `{names}` are in an address, and how many of its parts are written out. `None`: not this one.
fn fits<'a>(pattern: &'a str, path: &[&'a str], query: &[(&'a str, &'a str)]) -> Option<(Pairs<'a>, usize)> {
    let (pattern, asked) = pattern.split_once('?').unwrap_or((pattern, ""));
    let pattern: Vec<&str> = pattern.split('/').collect();
    if pattern.len() != path.len() {
        return None;
    }
    let (mut found, mut written) = (Vec::new(), 0);
    for (want, got) in pattern.iter().zip(path) {
        match braced(want) {
            Some(_) if got.is_empty() => return None,
            Some(name) => found.push((name, *got)),
            None if want == got => written += 1,
            None => return None,
        }
    }
    for (name, want) in pairs(asked) {
        let (_, got) = query.iter().find(|(key, _)| *key == name)?;
        match braced(want) {
            Some(name) => found.push((name, *got)),
            None if want == *got => written += 1,
            None => return None,
        }
    }
    Some((found, written))
}

impl Routes {
    /// The route of a module's that an address is. Of several, the one with the most written out.
    pub fn find(&self, address: &str) -> Option<Found<'_>> {
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        let path: Vec<&str> = path.split('/').collect();
        let query = pairs(query);
        let mut best: Option<(usize, Found<'_>)> = None;
        for module in &self.modules {
            for route in &module.routes {
                let Some((captured, written)) = fits(&route.pattern, &path, &query) else { continue };
                if best.as_ref().is_some_and(|(most, _)| *most >= written) {
                    continue;
                }
                let from = |list: &[(&str, &str)], name: &str| {
                    list.iter().find(|(key, _)| *key == name).map(|(_, value)| crate::router::decode(value))
                };
                let params = route
                    .params
                    .iter()
                    .filter_map(|(name, value)| {
                        let name = *PARAMS.iter().find(|known| **known == name.as_str())?;
                        let value = match (braced(value), value.strip_prefix('?')) {
                            (Some(part), _) => from(&captured, part)?,
                            (None, Some(asked)) => from(&query, asked)?,
                            (None, None) => value.clone(),
                        };
                        Some((name, value))
                    })
                    .collect();
                best = Some((written, Found { module: &module.id, route, params }));
            }
        }
        best.map(|(_, found)| found)
    }

    fn of(&self, module: &str, role: Role) -> Option<&Route> {
        let module = self.modules.iter().find(|one| one.id == module)?;
        module.routes.iter().find(|route| route.is(&module.id, role))
    }

    /// The address of a module's page of this role, when it needs nothing filled in.
    pub fn address(&self, module: &str, role: Role) -> Option<String> {
        let pattern = &self.of(module, role)?.pattern;
        (!pattern.contains('{')).then(|| pattern.clone())
    }

    /// Where a module's notice leads when it names a page the app has none of, `/modules/{id}/…`: the module's
    /// recordings for one about a recording, else its front page. `None`: the app has neither.
    pub fn stand_in(&self, route: &str) -> Option<String> {
        let path = route.split(['?', '#']).next()?.strip_prefix("/modules/")?;
        let (module, page) = path.split_once('/').unwrap_or((path, ""));
        let recordings = page.starts_with("recording").then(|| self.address(module, Role::Recordings)).flatten();
        recordings.or_else(|| self.address(module, Role::Home))
    }

    /// The address that plays a stream of a module's.
    pub fn player(&self, module: &str, key: &str) -> Option<String> {
        let pattern = &self.of(module, Role::Player)?.pattern;
        Some(pattern.replace("{key}", &crate::api::encode(key)))
    }

    /// What an address plays, when it is a module's player: the stream, and from when to when.
    pub fn watch(&self, module: &str, address: &str) -> Option<(String, Option<i64>, Option<i64>)> {
        let found = self.find(address).filter(|found| found.module == module && found.is(Role::Player))?;
        let time = |name: &str| found.param(name).and_then(|value| value.parse::<i64>().ok()).filter(|time| *time > 0);
        let key = found.param("key").filter(|key| !key.is_empty() && !key.contains('/'))?;
        Some((key.to_owned(), time("from"), time("to")))
    }
}

/// The file of a server's routes.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    account: String,
    routes: Routes,
}

/// What was kept for this person on this server, so that a restart finds its routes before the server answers.
pub fn load(folder: &Path, server: &str, account: &str) -> Routes {
    std::fs::read(keep::server_folder(folder, server).join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
        .filter(|saved| saved.account == account)
        .map(|saved| saved.routes)
        .unwrap_or_default()
}

pub fn save(folder: &Path, server: &str, account: &str, routes: &Routes) {
    let saved = Saved { account: account.to_owned(), routes: routes.clone() };
    let at = keep::server_folder(folder, server);
    let (file, half) = (at.join(FILE), at.join(format!("{FILE}.new")));
    let done = serde_json::to_vec(&saved).map_err(std::io::Error::other).and_then(|bytes| {
        std::fs::create_dir_all(&at)?;
        std::fs::write(&half, bytes)?;
        std::fs::rename(&half, &file)
    });
    if let Err(error) = done {
        log::info!("The modules' routes weren't kept: {error}");
    }
}

/// Removes what is kept, of every server.
pub fn forget(folder: &Path) {
    let Ok(servers) = std::fs::read_dir(folder.join("servers")) else { return };
    for server in servers.flatten() {
        if let Err(error) = std::fs::remove_file(server.path().join(FILE))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("The modules' routes weren't deleted: {error}");
        }
    }
}

/// Made-up routes for tests: a module with a front page, a player, a search, and one more of another module.
#[cfg(test)]
pub fn sample() -> Routes {
    let route = |pattern: &str, page: &str, params: &[(&str, &str)]| Route {
        pattern: pattern.to_owned(),
        page: page.to_owned(),
        params: params.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect(),
    };
    let tv = crate::livetv::MODULE;
    Routes {
        etag: "\"1\"".into(),
        modules: vec![
            Module {
                id: tv.to_owned(),
                routes: vec![
                    route("/sample/live", tv, &[("item", "?find")]),
                    route(
                        "/sample/live/tune/{key}",
                        "sample-tune",
                        &[("key", "{key}"), ("from", "?from"), ("to", "?to")],
                    ),
                    route("/sample/live/find", "sample-find", &[("item", "?q"), ("role", "search")]),
                ],
            },
            Module {
                id: "madeup".into(),
                routes: vec![
                    route("/sample/show/{item}", "sample-show", &[("item", "{item}"), ("name", "?name")]),
                    route("/sample/show/new", "sample-new", &[]),
                ],
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_the_server_does_not_list_is_nothing() {
        let routes = sample();
        assert!(routes.find("/sample/nowhere").is_none());
        assert!(routes.find("/sample/show/").is_none());
        assert!(Routes::default().find("/sample/live").is_none());
        assert_eq!(Routes::default().watch(crate::livetv::MODULE, "/sample/live/tune/a-1"), None);
        // What is written out wins over a part that takes anything.
        assert_eq!(routes.find("/sample/show/new").unwrap().route.page, "sample-new");
    }

    #[test]
    fn the_player_and_the_front_page_are_known_by_what_they_are() {
        let (routes, tv) = (sample(), crate::livetv::MODULE);
        assert_eq!(routes.address(tv, Role::Home).as_deref(), Some("/sample/live"));
        assert_eq!(routes.address(tv, Role::Search).as_deref(), Some("/sample/live/find"));
        assert_eq!(routes.address(tv, Role::Recordings), None);
        assert_eq!(routes.player(tv, "lib-4").as_deref(), Some("/sample/live/tune/lib-4"));
        assert_eq!(routes.watch(tv, "/sample/live/tune/lib-4"), Some(("lib-4".into(), None, None)));
        assert_eq!(
            routes.watch(tv, "/sample/live/tune/tun-4?from=10&to=20"),
            Some(("tun-4".into(), Some(10), Some(20)))
        );
        assert_eq!(routes.watch(tv, "/sample/live/tune/a/b"), None);
        assert_eq!(routes.watch(tv, "/sample/live"), None);
    }

    #[test]
    fn a_modules_notice_leads_to_a_page_the_app_has() {
        let (mut routes, tv) = (sample(), crate::livetv::MODULE);
        let notice = format!("/modules/{tv}/recordings/4?server=a");
        assert_eq!(routes.stand_in(&notice).as_deref(), Some("/sample/live"));
        routes.modules[0].routes.push(Route {
            pattern: "/sample/live/kept".into(),
            page: "sample-kept".into(),
            params: [("role".into(), "recordings".into())].into(),
        });
        assert_eq!(routes.stand_in(&notice).as_deref(), Some("/sample/live/kept"));
        assert_eq!(routes.stand_in(&format!("/modules/{tv}/")).as_deref(), Some("/sample/live"));
        assert_eq!(routes.stand_in("/modules/nobody/x"), None);
        assert_eq!(routes.stand_in("/item/3"), None);
    }

    #[test]
    fn what_is_kept_is_one_persons_and_goes_with_them() {
        let folder = std::env::temp_dir().join(format!("witty-routes-{}", std::process::id()));
        save(&folder, "http://one.test", "a", &sample());
        assert_eq!(load(&folder, "http://one.test", "a"), sample());
        assert_eq!(load(&folder, "http://one.test", "b"), Routes::default());
        forget(&folder);
        assert_eq!(load(&folder, "http://one.test", "a"), Routes::default());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
