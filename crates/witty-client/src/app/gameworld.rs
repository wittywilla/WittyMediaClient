//! What the app does for WittyPlay's world on a television (`crate::gameworld`): the page the server gives a device with
//! no web view is where it takes over, so Back goes to the page before.

use std::time::Duration;

use super::*;
use crate::api::games::Refused;
use crate::gameworld::game::{self as page, Detail, Page};
use crate::gameworld::{self, Brought, MODULE, Top, View};
use crate::modview;

mod lists;

const USUAL: Duration = Duration::from_secs(20);

fn ask_game(api: &Api, id: &str, console: impl Fn(&str) -> Option<String>) -> Result<Box<Detail>, String> {
    let base = format!("/api/v2/modules/{MODULE}/games/{}", crate::api::encode(id));
    let get = |what: &str| -> Option<serde_json::Value> {
        let bytes = api.games_call(USUAL, "GET", &format!("{base}{what}"), None).ok()?;
        serde_json::from_slice(&bytes).ok()
    };
    let item = get("").ok_or("This game didn't arrive. Trying again often helps.")?;
    let beside = |what: &str| get(what).unwrap_or_default();
    let name = console(item["console"].as_str().unwrap_or_default());
    let detail = page::read(&item, &beside("/check"), &beside("/saves"), &beside("/metadata"), &beside("/meta"), name.as_deref());
    detail.map(Box::new).ok_or_else(|| "This game didn't arrive. Trying again often helps.".to_owned())
}

impl Client {
    /// The world is what the app shows: a headset's host lays its window out wider for it.
    pub fn in_game_world(&self) -> bool {
        matches!(self.screen, Screen::GameWorld(_))
    }

    /// Puts the world on the screen with what these answers of the module would say, only for pictures drawn without a
    /// server.
    pub fn show_demo_world(&mut self, home: &str, consoles: &str) {
        let read = |json: &str| serde_json::from_str(json).unwrap_or_default();
        let home = gameworld::read(&read(home), &read(consoles));
        self.api = None;
        self.server.name = "Home".into();
        self.trail.clear();
        self.screen = Screen::GameWorld(Box::new(gameworld::World { home: Some(home), ..Default::default() }));
        self.waker.wake();
    }

    /// The module's page for devices with no web view came: on a television, and in a headset's window, the world takes
    /// its place.
    pub(super) fn gameworld_page(&mut self, id: u64, page: &str) -> bool {
        let television = self.viewport.as_ref().is_some_and(|viewport| viewport.tv);
        let top = self.trail.last().is_some_and(|top| top.id == id);
        if !(television || crate::host::in_headset()) || !top || page != format!("{MODULE}-couch") || self.trail.len() < 2 {
            return false;
        }
        if !matches!(self.screen, Screen::Page | Screen::Loading) {
            return false;
        }
        self.leave_top();
        self.sharing = None;
        self.gameworld_under = None;
        self.screen = Screen::GameWorld(Box::default());
        self.gameworld_home();
        true
    }

    fn gameworld_ask_game(&mut self, id: String) {
        let Some(api) = self.api.clone() else { return };
        let Screen::GameWorld(world) = &self.screen else { return };
        let consoles: Vec<(String, String)> = world
            .home
            .iter()
            .flat_map(|home| home.consoles.iter().map(|c| (c.id.clone(), c.name.clone())))
            .collect();
        self.work.start(move || {
            let name = |id: &str| consoles.iter().find(|(own, _)| own == id).map(|(_, name)| name.clone());
            let got = ask_game(&api, &id, name);
            Done::GameWorld(Box::new(Brought::Game(id, got)))
        });
    }

    pub(super) fn gameworld_act(&mut self, part: &str, ask: &mut Ask) -> bool {
        let Screen::GameWorld(world) = &mut self.screen else { return false };
        ask.refresh();
        match part.split_once('/').unwrap_or((part, "")) {
            ("leave", _) => self.settle(),
            ("up", _) => _ = self.gameworld_back(),
            ("open", id) => {
                world.open = Some(Box::new(Page::of(id)));
                self.gameworld_ask_game(id.to_owned());
            }
            ("again", _) => match world.open.as_mut() {
                Some(open) => {
                    open.problem = None;
                    let id = open.id.clone();
                    self.gameworld_ask_game(id);
                }
                None => self.gameworld_retry(),
            },
            ("tab", tab) => {
                world.go(match tab {
                    "consoles" => View::Consoles,
                    "games" => View::Games,
                    _ => View::Home,
                });
                self.gameworld_fetch();
            }
            ("console", id) => {
                world.go(View::Console(id.to_owned()));
                self.gameworld_fetch();
            }
            ("favorites", _) => self.gameworld_favorites(),
            ("genre", genre) => self.gameworld_genre(genre),
            ("order", _) => self.gameworld_order(),
            ("rest", _) => world.show_rest = true,
            ("install", console) => self.gameworld_install(console),
            ("favorite", _) => self.gameworld_favorite(),
            ("play", item) => self.gameworld_play(item, true, None),
            ("fresh", item) => self.gameworld_play(item, false, None),
            ("save", slot) => {
                let item = world.open.as_ref().map(|open| open.id.clone());
                if let (Some(item), Ok(slot)) = (item, slot.parse()) {
                    self.gameworld_play(&item, false, Some(slot));
                }
            }
            _ => return false,
        }
        true
    }

    fn gameworld_favorite(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Screen::GameWorld(world) = &mut self.screen else { return };
        let Some(open) = &mut world.open else { return };
        let Some(detail) = &mut open.detail else { return };
        detail.favorite = !detail.favorite;
        let (id, favorite) = (open.id.clone(), detail.favorite);
        // A list of favorites is asked for again when it is next shown.
        for list in [&mut world.all, &mut world.one].into_iter().filter(|list| list.favorites) {
            list.forget();
        }
        self.work.start(move || {
            let path = format!("/api/v2/modules/{MODULE}/games/{}/meta", crate::api::encode(&id));
            let body = serde_json::json!({ "favourite": favorite });
            // Asked for again either way, so the page shows what the server kept.
            _ = api.games_call(USUAL, "PUT", &path, Some(&body));
            let got = ask_game(&api, &id, |_| None);
            Done::GameWorld(Box::new(Brought::Game(id, got)))
        });
    }

    fn gameworld_play(&mut self, item: &str, resume: bool, slot: Option<i64>) {
        let mut params = witty_webview::Params::new();
        params.insert("item".into(), modview::param(item));
        params.insert("resume".into(), resume.into());
        if let Some(slot) = slot {
            params.insert("slot".into(), slot.into());
        }
        // A game on the person's own PC is started and streamed by that way.
        let pc = match &self.screen {
            Screen::GameWorld(world) => world
                .open
                .as_ref()
                .and_then(|open| open.detail.as_ref())
                .filter(|detail| detail.pc && detail.game.id == item)
                .map(|detail| detail.game.title.clone()),
            _ => None,
        };
        // Leaving the game comes back here.
        let under = std::mem::replace(&mut self.screen, Screen::Loading);
        if let Screen::GameWorld(world) = under {
            self.gameworld_under = Some(world);
        }
        match pc {
            Some(name) => self.play_pc(item.to_owned(), name),
            None => self.play_game(&modview::Want::game(params)),
        }
    }

    pub(super) fn gameworld_scrolled(&mut self, scene: &Scene) -> bool {
        let (Screen::GameWorld(world), Some(list)) = (&mut self.screen, scene.scrollers.first()) else { return false };
        world.scrolled(list.offset);
        // Home's rows that go on to the side, by their names.
        let names = ["played", "consoles", "favorites", "new"];
        if world.view == View::Home && world.open.is_none() {
            world.across = names
            .iter()
            .filter_map(|name| {
                let id = NodeId::of(&format!("gameworld/across/{name}"));
                let row = scene.scrollers.iter().find(|row| row.id == id)?;
                Some(((*name).to_owned(), row.offset))
            })
            .collect();
        }
        if list.offset + list.viewport.h * 2.0 >= list.content {
            self.gameworld_further();
        }
        false
    }

    /// Back: one level up in the world, and from its Home out of it.
    pub(super) fn gameworld_back(&mut self) -> bool {
        let Screen::GameWorld(world) = &mut self.screen else { return false };
        if world.back() {
            self.gameworld_fetch();
        } else {
            self.settle();
        }
        true
    }

    /// The world the game was started from, where there was one.
    pub(super) fn gameworld_again(&mut self) -> bool {
        let Some(world) = self.gameworld_under.take() else { return false };
        self.screen = Screen::GameWorld(world);
        // What was just played is first now.
        let open = match &self.screen {
            Screen::GameWorld(world) => world.open.as_ref().map(|open| open.id.clone()),
            _ => None,
        };
        self.gameworld_home();
        if let Some(id) = open {
            self.gameworld_ask_game(id);
        }
        true
    }

    pub(super) fn gameworld_scene(&mut self, viewport: &Viewport) -> Scene {
        let theme = self.theme.clone();
        let api = self.api.clone();
        // A kept sign-in may not have said who it is yet: then the name it was made with.
        let person = api.as_ref().and_then(|api| api.name()).map_or_else(|| self.name.clone(), str::to_owned);
        let server = self.server.name.clone();
        let clock = crate::frame::clock().map(|(clock, _)| clock).unwrap_or_default();
        let Screen::GameWorld(world) = &mut self.screen else { return Scene::new("Games", viewport.size, &theme) };
        let picture = |id: &str, width: i32| api.as_ref()?.sized_picture(id, width);
        let admin = api.as_ref().is_some_and(Api::admin);
        let top = Top { person: &person, server: &server, clock: &clock, admin };
        // Its letters in a headset are a television's: the host gives the window a width to match.
        let viewport = Viewport { tv: viewport.tv || crate::host::in_headset(), ..viewport.clone() };
        gameworld::scene(world, &viewport, &theme, &top, &picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_a_television_the_games_page_the_server_gives_is_the_apps_own_world() {
        let mut client = Client::new(&Waker::new(|| {}), Err("no movie plays in this test".into()), None);
        client.viewport = Some(Viewport {
            size: (1920.0, 1080.0),
            scale: 1.0,
            insets: Default::default(),
            tv: true,
            comfort: witty_shell::Comfort::USUAL,
        });
        client.push("/");
        // Where the server's menu leads a device with no web view: WittyPlay's `navigation` and `worlds`.
        client.push("/page/wittyplay-couch");
        client.screen = Screen::Loading;
        let id = client.trail.last().unwrap().id;
        assert!(client.gameworld_page(id, "wittyplay-couch"));
        assert!(client.in_game_world());
    }
}
