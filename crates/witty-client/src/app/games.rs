//! A game in the app: opening one from its route, its screen, and everything the player does to it. The game itself is
//! `crate::games`.

use super::*;
use crate::games::play::{Change, Game, Next, Stage};
use crate::games::wire::Want as WantGame;
use crate::screens::games as drawn;

/// How a game that a host put in stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameNow {
    /// Being started, with what happens now.
    Coming(String),
    Playing,
    /// It couldn't go on, or is over, with a word about why.
    Stopped(String),
}

/// For a host that shows games on a screen of its own, as the headset's consoles do on the television.
impl Client {
    pub fn game_shelf(&self) -> Option<crate::games::shelf::Shelf> {
        self.api.clone().map(crate::games::shelf::Shelf::new)
    }

    /// Plays a game on the app's own screen, from where it was left, also where a web view could show the module's.
    pub fn game_insert(&mut self, item: &str) {
        let Some(api) = self.api.clone() else { return };
        self.clear_for_game();
        let want = WantGame { item: item.to_owned(), resume: true, ..WantGame::default() };
        let device = self.game_device();
        self.show_game(Game::open(api, want, device, &self.waker, self.muted));
    }

    /// `None` once no game is on the screen any more.
    pub fn game_stage(&self) -> Option<GameNow> {
        let game = self.game.as_ref().filter(|_| matches!(self.screen, Screen::Game))?;
        Some(match &game.stage {
            Stage::Coming(step) => GameNow::Coming(step.words.clone()),
            Stage::Playing | Stage::Again => GameNow::Playing,
            Stage::Trouble(problem) => GameNow::Stopped(problem.title.clone()),
            Stage::Leaving(words) => GameNow::Stopped((*words).to_owned()),
            Stage::Over(words) => GameNow::Stopped(words.clone()),
            Stage::Choose(_) => GameNow::Stopped("Choose how to play it in the window.".into()),
        })
    }

    pub fn game_picture(&self) -> Option<Video<'_>> {
        self.game.as_deref().filter(|_| matches!(self.screen, Screen::Game)).and_then(Self::game_video)
    }

    /// Stops the game and keeps where it is, as leaving it does.
    pub fn game_eject(&mut self) {
        self.end_game();
    }
}

impl Client {
    /// Plays a game on the app's own screen: where no web view can show the module's.
    pub(super) fn play_game(&mut self, want: &crate::modview::Want) {
        let Some(api) = self.api.clone() else { return };
        let Some(want) = WantGame::read(&want.params) else {
            self.screen = Screen::Message("This link doesn’t say which game to play.".into());
            return;
        };
        self.clear_for_game();
        let device = self.game_device();
        self.show_game(Game::open(api, want, device, &self.waker, self.muted));
    }

    /// Plays a game from someone's own PC: always on the app's own screen, which shows what can be done about it here.
    pub(super) fn play_pc(&mut self, item: String, name: String) {
        let Some(api) = self.api.clone() else { return };
        self.clear_for_game();
        let device = self.game_device();
        let web = self.can_show_views() && self.prefs.own_games != Some(true);
        self.show_game(Game::open_pc(api, item, name, device, &self.waker, self.muted, web));
    }

    fn clear_for_game(&mut self) {
        // Music waits in its bar for the game to be over; a film is left.
        if self.film.as_ref().is_some_and(|film| film.audio_only) {
            if let Some(player) = &mut self.player {
                player.pause();
            }
            self.save();
        } else {
            self.stop_film();
        }
        self.end_disc(false);
        self.end_game();
    }

    fn game_device(&self) -> &'static str {
        match self.viewport.as_ref().map(form_for) {
            Some(FormFactor::Tv) => "tv",
            Some(FormFactor::Phone) => "phone",
            Some(FormFactor::Desktop) => "desktop",
            _ => "tablet",
        }
    }

    fn show_game(&mut self, game: Game) {
        self.game = Some(Box::new(game));
        self.screen = Screen::Game;
        self.waker.wake();
    }

    /// Lets go of the game. One that still runs is saved and ended, or its seat given up.
    pub(super) fn end_game(&mut self) {
        let Some(mut game) = self.game.take() else { return };
        game.abandon();
        if matches!(self.screen, Screen::Game) {
            self.settle();
        }
    }

    pub(super) fn game_scene(&mut self, viewport: &Viewport, before: Option<&Scene>, text: &mut Text) -> Scene {
        let Some(game) = &mut self.game else { return Scene::new("Game", viewport.size, &self.theme) };
        let before = before.filter(|before| before.id == NodeId::of("Game"));
        screens::own(&viewport.comfort, &self.theme, text, |theme, text| {
            drawn::game(viewport, theme, text, game, before)
        })
    }

    /// The game's picture, for where the scene has its video.
    pub(super) fn game_video(game: &Game) -> Option<Video<'_>> {
        let picture = game.picture.as_deref()?;
        let pixels = if picture.rgba {
            witty_paint::Pixels::Rgba(&picture.bytes)
        } else {
            let (y, uv) = picture.planes();
            let stride = picture.width.div_ceil(2) as usize * 2;
            witty_paint::Pixels::Nv12(witty_paint::Planes {
                y,
                y_stride: picture.width as usize,
                uv,
                uv_stride: stride,
            })
        };
        Some(Video {
            width: picture.width,
            height: picture.height,
            pixels,
            // A game's picture carries no mark: the usual one for its height.
            matrix: witty_paint::Matrix::usual_for(picture.height),
            hdr: None,
            full_range: picture.full_range,
            serial: picture.serial,
            // The scene's place for it has the right shape already.
            placement: witty_paint::Placement {
                // With effects the shader cuts the edges off itself.
                source: match game.effects {
                    Some(_) => [0.0, 0.0, 1.0, 1.0],
                    None => drawn::shown_part(&game.values),
                },
                effects: game.effects,
                fit: witty_paint::Fit::Stretch,
                ..witty_paint::Placement::default()
            },
            subtitles: &[],
        })
    }

    /// The game on screen, for the system's card about what plays.
    pub(super) fn game_playing(&self) -> Option<crate::system::Now> {
        let game =
            self.game.as_ref().filter(|game| matches!(self.screen, Screen::Game) && game.stage == Stage::Playing)?;
        let title = if game.item.title.is_empty() { &game.session.title } else { &game.item.title };
        Some(crate::system::Now {
            title: if title.is_empty() { "Game".into() } else { title.clone() },
            line: game.item.console_name.clone(),
            playing: game.menu.is_none(),
            game: true,
            ..Default::default()
        })
    }

    /// What the system's media buttons and calls ask of a game: its menu holds it, closing it goes on.
    pub(super) fn game_heard(&mut self, heard: &crate::system::Heard, ask: &mut Ask) -> bool {
        use crate::system::Heard;
        if !matches!(self.screen, Screen::Game) {
            return false;
        }
        let Some(game) = &mut self.game else { return false };
        match heard {
            Heard::PlayPause if game.menu.is_some() => game.close_menu(),
            Heard::PlayPause | Heard::Pause | Heard::Interrupted(true) => game.open_menu(),
            Heard::Play => game.close_menu(),
            _ => return false,
        }
        self.game_asked(ask);
        true
    }

    pub(super) fn game_plays(&self) -> bool {
        matches!(self.screen, Screen::Game) && self.game.as_ref().is_some_and(|game| game.takes_hands())
    }

    pub(super) fn game_wants_pads(&self) -> Option<witty_shell::GamePads> {
        let game = self.game.as_ref().filter(|_| matches!(self.screen, Screen::Game))?;
        Some(game.wants_pads())
    }

    pub(super) fn game_hand(&mut self, input: witty_shell::Input, ask: &mut Ask) -> bool {
        let Some(game) = self.game.as_mut().filter(|_| matches!(self.screen, Screen::Game)) else { return false };
        // The drawn pad lights up under a finger, and the menu may have opened.
        let look = |game: &Game| (game.pressed(), game.menu.is_some());
        let before = look(game);
        let used = game.input(input);
        let after = look(game);
        if after != before {
            // A drawn button that went down is felt, where the device can.
            if after.0 & !before.0 != 0 {
                ask.haptic();
            }
            ask.refresh();
        }
        self.game_asked(ask);
        used
    }

    pub(super) fn game_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if !name.starts_with("game/") || !matches!(self.screen, Screen::Game) {
            return false;
        }
        let Some(game) = &mut self.game else { return false };
        match name {
            drawn::MENU => game.open_menu(),
            drawn::HIDE_TOUCH => game.hide_touch(),
            drawn::OK => game.ok(),
            drawn::AGAIN => game.retry(false),
            drawn::DEFAULTS => game.retry(true),
            drawn::NAME => {}
            drawn::LEAVE => self.end_game(),
            drawn::SETTINGS_OF => {
                let page = match &game.stage {
                    Stage::Trouble(problem) => problem.page.clone(),
                    _ => None,
                };
                self.end_game();
                self.go(page.as_deref().unwrap_or("/settings"));
                ask.refresh();
                return true;
            }
            _ => {
                if let Some(at) = screens::numbered_by(name, drawn::TILE) {
                    game.press_tile(at);
                } else if let Some(at) = screens::numbered_by(name, drawn::WAY) {
                    game.choose(at);
                } else if let Some(id) = screens::numbered_by(name, drawn::PRESS) {
                    game.tap(id as u8);
                } else if let Some(at) = screens::numbered_by(name, drawn::EDIT) {
                    match drawn::EDITS.get(at).copied() {
                        Some("Next button") => game.edit_next(),
                        Some("Left") => game.edit_by(Change::Move(-1.0, 0.0)),
                        Some("Right") => game.edit_by(Change::Move(1.0, 0.0)),
                        Some("Up") => game.edit_by(Change::Move(0.0, -1.0)),
                        Some("Down") => game.edit_by(Change::Move(0.0, 1.0)),
                        Some("Smaller") => game.edit_by(Change::Size(1.0 / 1.1)),
                        Some("Larger") => game.edit_by(Change::Size(1.1)),
                        Some("Fainter") => game.edit_by(Change::Opacity(-0.1)),
                        Some("Clearer") => game.edit_by(Change::Opacity(0.1)),
                        Some("Hide") => game.edit_by(Change::Hide),
                        Some("Reset") => game.edit_done(true),
                        Some("Done") => game.edit_done(false),
                        Some("Face together") => game.edit_by(Change::Together),
                        _ => _ = game.back(),
                    }
                } else {
                    return false;
                }
            }
        }
        self.game_asked(ask);
        ask.refresh();
        true
    }

    /// `false` leaves the event to the rest of the app, which goes back.
    pub(super) fn game_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        let Some(game) = &mut self.game else { return false };
        match event {
            Event::Hidden | Event::Shown => {
                game.away(*event == Event::Hidden);
                return false;
            }
            _ if !matches!(self.screen, Screen::Game) => return false,
            Event::Type(node, words) if *node == NodeId::of(drawn::NAME) => game.type_name(Some(words)),
            Event::Erase(node) if *node == NodeId::of(drawn::NAME) => game.type_name(None),
            Event::PlayPause if game.menu.is_some() => game.close_menu(),
            Event::PlayPause => game.open_menu(),
            _ => return false,
        }
        self.game_asked(ask);
        ask.refresh();
        true
    }

    /// Back from the game's screen: through its menu, and out only when nothing runs.
    pub(super) fn game_back(&mut self) {
        if !self.game.as_mut().is_some_and(|game| game.back()) {
            self.end_game();
        }
        self.waker.wake();
    }

    pub(super) fn game_wake(&mut self, ask: &mut Ask) {
        let Some(game) = &mut self.game else { return };
        let (changed, _) = game.wake();
        if game.take_fresh() {
            ask.redraw();
        }
        if changed {
            ask.refresh();
        }
        self.game_asked(ask);
    }

    /// What the game asked for while it worked.
    fn game_asked(&mut self, ask: &mut Ask) {
        let Some(game) = &mut self.game else { return };
        for rumble in game.take_rumbles() {
            ask.rumble(rumble);
        }
        if let Some(sense) = game.take_sense() {
            // Linux has no call for a controller's lamp among those for controllers.
            #[cfg(all(target_os = "linux", not(vega)))]
            if let Some(level) = sense.light {
                crate::system::lamps::light(level);
            }
            ask.sense(sense);
        }
        if game.turned && game.menu.is_none() {
            game.turned = false;
            ask.refresh();
        }
        let (mut to, mut leaves) = (None, false);
        let (mut view, mut links) = (None, Vec::new());
        for next in game.take_next() {
            match next {
                Next::Module(to) => view = Some(to),
                Next::Link(url) => links.push(url),
                Next::Keep(name, file) => {
                    let saved = crate::modview::save_folder(self.folder.as_deref())
                        .ok_or_else(|| "There is no folder on this device to save it in.".to_owned())
                        .and_then(|folder| {
                            crate::modview::save_file(&folder, &name, &file)
                                .map_err(|error| format!("The file couldn't be saved: {error}"))
                        });
                    let bad = saved.is_err();
                    let words = saved.map_or_else(|words| words, |place| format!("Saved as {}.", place.display()));
                    ask.announce(words.clone());
                    self.toast = Some((words, bad, Instant::now() + TOAST));
                }
                Next::Say(words, _) => ask.announce(words),
                Next::Leave(page) => (to, leaves) = (page, true),
            }
        }
        for url in links {
            ask.open_link(&url);
        }
        if let Some(want) = view.as_deref().and_then(crate::modview::route) {
            self.end_game();
            self.open_module(want);
            ask.refresh();
        }
        if leaves {
            // It is ended already: nothing is left to say to the module.
            self.game = None;
            if matches!(self.screen, Screen::Game) {
                self.settle();
            }
            // The page it was opened from shows the new save.
            if let Some(top) = self.trail.last_mut() {
                top.changed = top.changed.wrapping_add(1);
            }
            if let Some(to) = to {
                self.go(&to);
            }
            ask.refresh();
        }
    }
}
