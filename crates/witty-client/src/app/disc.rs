//! A disc in the app: opening one from its route, its screen and its small player over a page, and everything the
//! viewer does to it. The player itself is `crate::disc`.

use std::time::Instant;

use witty_scene::{NodeId, Scene};
use witty_shell::{Ask, Button, Event, Key, NamedKey, Viewport};

use super::{Client, Screen, TOAST};
use crate::disc::{self, Deck, Found, Hands};
use crate::engine::{Engine, State};
use crate::remote::wire::{Command as Asked, Status as Doing};
use crate::system::{Heard, Now};
use crate::{screens, video};

impl Client {
    /// What makes a player beside the main one, for the sounds of a disc: its menus' songs and clicks.
    pub fn set_player_maker(&mut self, maker: impl Fn() -> Result<Box<dyn Engine>, String> + 'static) {
        self.maker = Some(Box::new(maker));
    }

    /// Opens a disc. `false` when the route isn't about one.
    pub(super) fn disc_route(&mut self, to: &str) -> bool {
        let route = match disc::parse(to) {
            Found::Other => return false,
            Found::Wrong => {
                self.screen = Screen::Message(disc::WRONG.into());
                return true;
            }
            Found::Disc(route) => *route,
        };
        // The disc that plays in the corner comes back as it is.
        if let Some(deck) = self.disc.as_mut().filter(|deck| deck.is(&route)) {
            deck.corner = false;
            self.screen = Screen::Disc;
            return true;
        }
        if !self.disc_may_play(to, &route.item) {
            return true;
        }
        let Some(api) = self.api.clone() else { return true };
        self.stop_film();
        self.end_disc(false);
        let waker = self.waker.clone();
        let (mut hands, now) = (self.hands(), Instant::now());
        let deck = Deck::new(route, api, &waker, &mut hands, now);
        self.disc = Some(Box::new(deck));
        self.screen = Screen::Disc;
        self.waker.wake();
        true
    }

    fn hands(&mut self) -> Hands<'_> {
        Hands {
            player: self.player.as_deref_mut(),
            no_player: &self.no_player,
            maker: self.maker.as_ref(),
            discs: &mut self.viewing.discs,
            art: &mut self.artwork,
            folder: self.folder.as_deref(),
            muted: self.muted || self.disc_hushed,
        }
    }

    /// Does something with the disc, if there is one.
    pub(super) fn with_disc<T>(&mut self, work: impl FnOnce(&mut Deck, &mut Hands<'_>, Instant) -> T) -> Option<T> {
        let mut deck = self.disc.take()?;
        let out = work(&mut deck, &mut self.hands(), Instant::now());
        if std::mem::take(&mut deck.keep)
            && let Some(folder) = &self.folder
        {
            video::viewing::save(folder, &self.viewing);
        }
        self.disc = Some(deck);
        Some(out)
    }

    /// Stops the disc and lets it go. `wait`: the app is closing, so the server hears of it now or never.
    pub(super) fn end_disc(&mut self, wait: bool) {
        let Some(mut deck) = self.disc.take() else { return };
        deck.leave(self.player.as_deref_mut(), wait);
        (self.disc_hushed, self.disc_advancing) = (false, false);
        if matches!(self.screen, Screen::Disc) {
            self.settle();
        }
    }

    /// How the disc stands, while it has something on.
    pub(super) fn disc_state(&self) -> Option<State> {
        let status = self.player.as_ref().map(|player| player.status()).unwrap_or_default();
        match self.disc.as_ref()?.said(&status).status {
            Doing::Playing => Some(State::Playing),
            Doing::Buffering => Some(State::Loading),
            Doing::Paused => Some(State::Paused),
            Doing::Idle => None,
        }
    }

    /// The disc as the system's card says it, with whether it is on its own screen and what names it. A menu has no
    /// length, no place and no chapters either side.
    pub(super) fn disc_on_card(&self) -> Option<(Now, bool, String)> {
        let state = self.disc_state()?;
        let deck = self.disc.as_ref()?;
        let player = self.player.as_ref();
        let status = player.map(|player| player.status()).unwrap_or_default();
        let said = deck.said(&status);
        let film = said.duration_sec.is_some();
        let now = Now {
            title: deck.heading(),
            line: deck.line(),
            duration: said.duration_sec,
            position: said.position_sec.unwrap_or(0.0),
            speed: if film { player.map_or(1.0, |player| player.speed()) } else { 0.0 },
            playing: state == State::Playing,
            next: film,
            film: true,
            ..Now::default()
        };
        let name = if film { "disc" } else { "disc menu" };
        Some((now, matches!(self.screen, Screen::Disc), name.to_owned()))
    }

    /// What the system's own media controls asked for, when it is a disc that plays.
    pub(super) fn disc_heard(&mut self, heard: &Heard, ask: &mut Ask) -> bool {
        let Some(state) = self.disc_state() else { return false };
        let going = matches!(state, State::Playing | State::Loading);
        let (back, on) = self.hear_steps();
        let command = |kind: &str| Asked { kind: kind.to_owned(), ..Asked::default() };
        let by = |seconds: f64| Asked { by_sec: Some(seconds), ..command("seek") };
        let asked = match heard {
            Heard::PlayPause => command(if going { "pause" } else { "resume" }),
            Heard::Play if !going => command("resume"),
            Heard::Pause if going => command("pause"),
            Heard::Play | Heard::Pause => return true,
            Heard::Stop => {
                self.end_disc(false);
                return true;
            }
            Heard::Next => command("next"),
            Heard::Previous => command("previous"),
            Heard::Seek(to) => Asked { position_sec: Some(*to), ..command("seek") },
            Heard::Step(seconds) => by(*seconds),
            Heard::Back => by(-back),
            Heard::On => by(on),
            _ => return false,
        };
        if let Some(Err(words)) = self.with_disc(|deck, hands, now| deck.steer(&asked, hands, now)) {
            self.toast = Some((words, true, Instant::now() + TOAST));
        }
        self.disc_asked(ask);
        self.waker.wake();
        true
    }

    pub(super) fn disc_in_corner(&self) -> bool {
        self.disc.as_ref().is_some_and(|deck| deck.corner)
    }

    /// What the disc asked for while it worked: words to say, where focus goes, the full screen, and to be let go.
    pub(super) fn disc_asked(&mut self, ask: &mut Ask) {
        let Some(deck) = &mut self.disc else { return };
        let elsewhere = std::mem::take(&mut deck.elsewhere);
        let party = std::mem::take(&mut deck.party);
        let (said, focus) = deck.told();
        let (leaving, fullscreen) = (deck.leaving, std::mem::take(&mut deck.fullscreen));
        let (out, hush) = (std::mem::take(&mut deck.out), std::mem::take(&mut deck.hushes));
        if !deck.corner && !matches!(self.screen, Screen::Disc) {
            // Play in the corner was put back to the full player.
            self.screen = Screen::Disc;
        }
        if let Some(said) = said {
            ask.announce(said);
        }
        if let Some(focus) = focus {
            ask.focus(focus);
        }
        if fullscreen {
            self.fullscreen = !self.fullscreen;
            ask.fullscreen(self.fullscreen);
        }
        if hush {
            self.hush(!self.disc_hushed);
            ask.announce(if self.disc_hushed { "Sound off" } else { "Sound on" });
        }
        if leaving {
            self.end_disc(false);
        } else if out && matches!(self.screen, Screen::Disc) {
            self.disc_leave();
        } else if elsewhere {
            let now = self.handed();
            self.open_remote(now);
        } else if party {
            self.open_party();
        }
    }

    /// A button of the disc's was pressed. `false` when it's another's.
    pub(super) fn disc_act(&mut self, name: &str, ask: &mut Ask) -> bool {
        if self.disc.is_none() || !(matches!(self.screen, Screen::Disc) || name.starts_with("disc/")) {
            return false;
        }
        if name == disc::BACK {
            // The button leaves the disc; the Back key goes one step.
            if self.disc.as_ref().is_some_and(|deck| deck.covered()) {
                return self.back();
            }
            self.disc_leave();
            self.waker.wake();
            return true;
        }
        if self.with_disc(|deck, hands, now| deck.act(name, hands, now)) != Some(true) {
            return false;
        }
        self.disc_asked(ask);
        self.waker.wake();
        true
    }

    pub(super) fn disc_event(&mut self, event: &Event, ask: &mut Ask) -> bool {
        // A game controller's buttons are keys of the disc's remote.
        let key = match event {
            Event::Button(Button::Options | Button::Menu) => Some(NamedKey::ContextMenu),
            Event::Button(Button::LeftBumper) => Some(NamedKey::MediaRewind),
            Event::Button(Button::RightBumper) => Some(NamedKey::MediaFastForward),
            Event::Button(Button::LeftTrigger) => Some(NamedKey::PageUp),
            Event::Button(Button::RightTrigger) => Some(NamedKey::PageDown),
            _ => None,
        };
        let pressed = key.map(|key| Event::Key { key: Key::Named(key), ctrl: false, shift: false, alt: false });
        let event = pressed.as_ref().unwrap_or(event);
        let backspace = matches!(event, Event::Key { key: Key::Named(NamedKey::Backspace), ctrl: false, .. });
        if backspace && matches!(self.screen, Screen::Disc) {
            self.disc_back();
            self.disc_asked(ask);
            ask.refresh();
            return true;
        }
        let mine = matches!(self.screen, Screen::Disc) || matches!(event, Event::PlayPause) && self.disc_in_corner();
        if !mine || self.with_disc(|deck, hands, now| deck.event(event, hands, now)) != Some(true) {
            return false;
        }
        self.disc_asked(ask);
        self.waker.wake();
        ask.refresh();
        true
    }

    /// Back from the disc's screen: what is over the picture closes first. Then it plays on in the corner of the page,
    /// except on a television, where there's no pointer to reach it with, and when nothing plays.
    pub(super) fn disc_back(&mut self) {
        if self.with_disc(|deck, hands, now| deck.back(hands, now)) == Some(true) {
            return self.waker.wake();
        }
        self.disc_leave();
    }

    /// Out of the disc's screen, whatever is on it.
    fn disc_leave(&mut self) {
        let stays = !self.tv && !self.trail.is_empty();
        match &mut self.disc {
            Some(deck) if stays && deck.plays_on() => {
                deck.corner = true;
                self.settle();
            }
            _ => self.end_disc(false),
        }
    }

    /// The mouse moved: over a disc's own menu it brings what stands along the top.
    pub(super) fn disc_stirred(&mut self, ask: &mut Ask) {
        if self.with_disc(|deck, hands, now| deck.stirred(hands, now)) == Some(true) {
            ask.refresh();
        }
    }

    pub(super) fn disc_wake(&mut self, ask: &mut Ask) {
        let Some(changed) = self.with_disc(|deck, hands, now| deck.wake(hands, now)) else { return };
        let seen = matches!(self.screen, Screen::Disc) || self.disc_in_corner() && matches!(self.screen, Screen::Page);
        self.disc_asked(ask);
        if (changed && seen) || self.disc.is_none() {
            ask.refresh();
        }
    }

    pub(super) fn disc_scene(&mut self, viewport: &Viewport, before: Option<&Scene>) -> Scene {
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        let small = self.own.small;
        let drawn = self.with_disc(|deck, hands, now| {
            deck.small = small;
            let (scene, ahead) = deck.scene(viewport, &theme, before, hands, now);
            (scene, ahead)
        });
        let Some((mut scene, ahead)) = drawn else { return Scene::new("Disc player", viewport.size, &theme) };
        screens::heavy(&viewport.comfort, &mut scene);
        // What will be needed next is here by then.
        for layer in ahead {
            let side = |points: f32| (points * viewport.scale).ceil() as u32;
            self.fetch_picture(&layer.url, side(layer.rect.w), side(layer.rect.h));
        }
        scene
    }

    /// The small player over a page, whose buttons take the bar's place.
    pub(super) fn disc_mini(&mut self, scene: &mut Scene, viewport: &Viewport, lift: f32) {
        let theme = screens::comfortable(&viewport.comfort, &self.theme);
        self.bar_nodes =
            self.with_disc(|deck, hands, now| deck.mini(scene, viewport, &theme, lift, hands, now)).unwrap_or_default();
    }

    pub(super) fn disc_next(&self, scene: &Scene, from: NodeId, to: witty_scene::Direction) -> Option<NodeId> {
        self.disc.as_ref()?.next(scene, from, to)
    }

    pub(super) fn disc_focused(&mut self, id: NodeId) -> bool {
        self.with_disc(|deck, hands, now| deck.focused(id, hands, now)).unwrap_or(false)
    }

    pub(super) fn disc_pointed(&mut self, id: NodeId, at: (f32, f32), ask: &mut Ask) -> bool {
        if self.with_disc(|deck, hands, now| deck.pointed(id, at, hands, now)) != Some(true) {
            return false;
        }
        ask.refresh();
        self.waker.wake();
        true
    }
}
