//! Asking the games module for what the world's screens show, and having it put right what a console lacks.

use std::time::Duration;

use serde_json::Value;

use super::*;

/// An install downloads a core: the module gives it this long.
const INSTALL: Duration = Duration::from_secs(360);
const LOST: &str = "Your games didn't arrive. Trying again often helps.";
const UNREACHED: &str = "The server can't be reached right now. Look if it is on, and try again.";

fn get(api: &Api, what: &str) -> Result<Value, String> {
    let path = format!("/api/v2/modules/{MODULE}{what}");
    let answer = api.games_call(USUAL, "GET", &path, None);
    let bytes = answer.map_err(|refused: Refused| if refused.status == 0 { UNREACHED } else { LOST }.to_owned())?;
    serde_json::from_slice(&bytes).map_err(|_| LOST.to_owned())
}

fn home(api: &Api) -> Brought {
    Brought::Home((|| Ok(gameworld::read(&get(api, "/games/home")?, &get(api, "/games/consoles")?)))())
}

fn consoles(api: &Api) -> Brought {
    Brought::Consoles(get(api, "/games/consoles").map(|answer| gameworld::consoles::read(&answer)))
}

fn install(api: &Api, core: &str) -> Result<(), String> {
    let path = format!("/api/v2/modules/{MODULE}/gaming/cores/{}/install", crate::api::encode(core));
    api.games_call(INSTALL, "POST", &path, None).map(drop).map_err(|refused| match refused.status {
        0 => UNREACHED.to_owned(),
        _ if refused.words.contains("not the build") => {
            "What came from the download server is not the version this release was checked with, so it was not kept."
                .to_owned()
        }
        _ if !refused.words.is_empty() => refused.words,
        _ => "It could not be installed. Look if the server reaches the internet, and try again.".to_owned(),
    })
}

impl Client {
    fn gameworld_bring(&mut self, bring: impl FnOnce(&Api) -> Brought + Send + 'static) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || Done::GameWorld(Box::new(bring(&api))));
    }

    pub(super) fn gameworld_home(&mut self) {
        self.gameworld_bring(home);
    }

    fn gameworld_games(&mut self, of_console: bool, query: String) {
        self.gameworld_bring(move |api| {
            let answer = get(api, &format!("/games?{query}")).map(|answer| gameworld::games::read(&answer));
            Brought::Games { of_console, query, answer }
        });
    }

    /// Asks for what the screen that just came up needs.
    pub(super) fn gameworld_fetch(&mut self) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        let of_console = matches!(world.view, View::Console(_));
        let looks = of_console || world.view == View::Consoles;
        let first = world.list().and_then(|list| list.start());
        if looks {
            self.gameworld_bring(consoles);
        }
        if let Some(query) = first {
            self.gameworld_games(of_console, query);
        }
    }

    /// The next page, once the end of what is here comes near.
    pub(super) fn gameworld_further(&mut self) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        let of_console = matches!(world.view, View::Console(_));
        if let Some(query) = world.list().and_then(|list| list.more()) {
            self.gameworld_games(of_console, query);
        }
    }

    pub(super) fn gameworld_retry(&mut self) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        world.problem = None;
        match world.view {
            View::Home => {
                self.gameworld_home();
                return;
            }
            View::Consoles | View::Console(_) => world.machines_problem = None,
            View::Games => {}
        }
        if let Some(list) = world.list() {
            list.problem = None;
        }
        self.gameworld_fetch();
    }

    pub(super) fn gameworld_favorites(&mut self) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        let of_console = matches!(world.view, View::Console(_));
        let Some(list) = world.list() else { return };
        list.favorites = !list.favorites;
        let query = list.anew();
        self.gameworld_games(of_console, query);
    }

    /// One kind of game only, or all of them again.
    pub(super) fn gameworld_genre(&mut self, genre: &str) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        let of_console = matches!(world.view, View::Console(_));
        let Some(list) = world.list() else { return };
        list.genre = if list.genre == genre { String::new() } else { genre.to_owned() };
        let query = list.anew();
        self.gameworld_games(of_console, query);
    }

    pub(super) fn gameworld_order(&mut self) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        let of_console = matches!(world.view, View::Console(_));
        let Some(query) = world.list().map(|list| list.next_order()) else { return };
        self.gameworld_games(of_console, query);
    }

    pub(super) fn gameworld_install(&mut self, console: &str) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        if world.installing.is_some() {
            world.failed =
                Some((console.to_owned(), "Another core is being installed. Try again when it is done.".into()));
            return;
        }
        let machine = world.machines.as_deref().and_then(|all| all.iter().find(|m| m.id == console));
        let Some(core) = machine.and_then(|m| m.offer.as_ref()).map(|offer| offer.id.clone()) else { return };
        (world.installing, world.failed) = (Some(console.to_owned()), None);
        let console = console.to_owned();
        self.gameworld_bring(move |api| Brought::Installed { answer: install(api, &core), console });
    }

    /// An answer came: for the world on screen, or the one a game was started from.
    pub(in crate::app) fn gameworld_brought(&mut self, brought: Brought) {
        let installed = matches!(brought, Brought::Installed { answer: Ok(()), .. });
        let world = match &mut self.screen {
            Screen::GameWorld(world) => world,
            _ => match &mut self.gameworld_under {
                Some(world) => world,
                None => return,
            },
        };
        world.take(brought);
        if installed {
            self.gameworld_home();
            self.gameworld_bring(consoles);
        }
    }
}
