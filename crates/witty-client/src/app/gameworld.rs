//! What the app does for WittyPlay's world on a television (`crate::gameworld`): the page the server gives a device with
//! no web view is where it takes over, so Back goes to the page before.

use std::time::Duration;

use super::*;
use crate::api::games::Refused;
use crate::gameworld::{self, Home, Top, World};
use crate::games::pc::MODULE;
use crate::modview;

const USUAL: Duration = Duration::from_secs(20);

fn ask(api: &Api) -> Result<Home, String> {
    let base = format!("/api/v2/modules/{MODULE}/games");
    let get = |what: &str| -> Result<serde_json::Value, String> {
        let answer = api.games_call(USUAL, "GET", &format!("{base}/{what}"), None);
        let bytes = answer.map_err(|refused: Refused| match refused.status {
            0 => "The server can't be reached right now. Look if it is on, and try again.".to_owned(),
            _ => "Your games didn't arrive. Trying again often helps.".to_owned(),
        })?;
        serde_json::from_slice(&bytes).map_err(|_| "Your games didn't arrive. Trying again often helps.".to_owned())
    };
    Ok(gameworld::read(&get("home")?, &get("consoles")?))
}

impl Client {
    /// The module's page for devices with no web view came: on a television the world takes its place.
    pub(super) fn gameworld_page(&mut self, id: u64, page: &str) -> bool {
        let television = self.viewport.as_ref().is_some_and(|viewport| viewport.tv);
        let top = self.trail.last().is_some_and(|top| top.id == id);
        if !television || !top || page != format!("{MODULE}-couch") || self.trail.len() < 2 {
            return false;
        }
        if !matches!(self.screen, Screen::Page | Screen::Loading) {
            return false;
        }
        self.leave_top();
        self.sharing = None;
        self.gameworld_under = None;
        self.screen = Screen::GameWorld(Box::default());
        self.gameworld_ask();
        true
    }

    fn gameworld_ask(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.work.start(move || Done::GameWorld(Box::new(ask(&api))));
    }

    pub(super) fn gameworld_brought(&mut self, brought: Result<Home, String>) {
        let Screen::GameWorld(world) = &mut self.screen else { return };
        match brought {
            Ok(home) => (world.home, world.problem) = (Some(home), None),
            // What is shown already stays.
            Err(words) if world.home.is_none() => world.problem = Some(words),
            Err(_) => {}
        }
    }

    pub(super) fn gameworld_scrolled(&mut self, scene: &Scene) -> bool {
        if let (Screen::GameWorld(world), Some(list)) = (&mut self.screen, scene.scrollers.first()) {
            world.offset = list.offset;
        }
        false
    }

    pub(super) fn gameworld_act(&mut self, part: &str, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::GameWorld(_)) {
            return false;
        }
        ask.refresh();
        match part.split_once('/').unwrap_or((part, "")) {
            ("leave", _) => self.settle(),
            ("again", _) => {
                self.screen = Screen::GameWorld(Box::default());
                self.gameworld_ask();
            }
            ("play", item) => {
                let mut params = witty_webview::Params::new();
                params.insert("item".into(), modview::param(item));
                params.insert("resume".into(), true.into());
                // Leaving the game comes back here.
                let under = std::mem::replace(&mut self.screen, Screen::Loading);
                if let Screen::GameWorld(world) = under {
                    self.gameworld_under = Some(world);
                }
                self.play_game(&modview::Want::game(params));
            }
            _ => return false,
        }
        true
    }

    /// The world the game was started from, where there was one.
    pub(super) fn gameworld_again(&mut self) -> bool {
        let Some(world) = self.gameworld_under.take() else { return false };
        self.screen = Screen::GameWorld(world);
        // What was just played is first now.
        self.gameworld_ask();
        true
    }

    pub(super) fn gameworld_scene(&mut self, viewport: &Viewport) -> Scene {
        let theme = self.theme.clone();
        let api = self.api.clone();
        let person = api.as_ref().and_then(|api| api.name()).unwrap_or_default().to_owned();
        let server = self.server.name.clone();
        let clock = crate::frame::clock().map(|(clock, _)| clock).unwrap_or_default();
        let Screen::GameWorld(world) = &mut self.screen else { return Scene::new("Games", viewport.size, &theme) };
        let picture = |id: &str, width: i32| api.as_ref()?.sized_picture(id, width);
        let top = Top { person: &person, server: &server, clock: &clock };
        gameworld::scene(world, viewport, &theme, &top, &picture)
    }
}
