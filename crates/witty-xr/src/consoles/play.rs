//! What the hands do with a console and its games: pick one up, bring it to the slot, let go, shut the lid, switch on. All
//! places are the console's set's own (its origin on the floor under the table), so that whoever draws it only has to turn a
//! hand's place into them. Knows nothing of drawing, sound or the game itself: it says what happened, as [`Deed`]s.

use glam::{Quat, Vec3};

use super::{Button, Control, Dock, Door, Medium, Model, home, places};

/// How near the slot a game is let go and still goes in, in metres.
pub const SNAP: f32 = 0.075;
/// How near a hand must be to take a game, beyond its own size.
const REACH: f32 = 0.035;
/// Seconds for a lid or tray to move, a game to slide in, and one to find its way back to the rack.
const DOOR: f32 = 0.55;
const SLIDE: f32 = 0.35;
const BACK: f32 = 0.45;

/// Where one of the games is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    Rack,
    Held(usize),
    /// On its way into the console, from 0 to 1.
    Going(f32),
    In,
    /// On its way back to the rack, from where it was let go, 0 to 1.
    Back {
        from: Vec3,
        turn: Quat,
        t: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    /// The server's name for it.
    pub id: String,
    pub medium: Medium,
    pub at: Where,
    /// Where it is drawn.
    pub pos: Vec3,
    pub turn: Quat,
    /// Its row and column in the rack.
    place: (usize, usize),
    /// How it is held: from the hand to it.
    grip: (Vec3, Quat),
}

/// What happened, for the sounds, the buzz in the hand and the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Start this game, resuming it.
    Start(String),
    /// Stop it, and keep its place.
    Stop,
    Took(usize),
    /// The game is near the slot it fits: a buzz tells the hand.
    Near(usize),
    /// It doesn't go in here.
    Refused(usize),
    SlidIn,
    Seated,
    PulledOut,
    DoorMoves {
        open: bool,
    },
    DoorShut,
    Switched {
        on: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Game(usize),
    Control(Control),
}

pub struct Play {
    pub model: Model,
    pub games: Vec<Game>,
    /// How far the door is open, 0 to 1, and whether it is to be.
    pub door: f32,
    open: bool,
    pub power: bool,
    /// How far the open button is down, for a moment after a press.
    pub pressed: f32,
    /// What is running.
    running: Option<usize>,
    near: [bool; 2],
    /// What the console is doing by itself, for who asked with a button.
    auto: Auto,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Auto {
    #[default]
    Rest,
    /// Takes out what is in, if anything, and puts this one in.
    Put(usize),
    /// Takes out what is in.
    Take,
}

impl Play {
    /// A console with these games beside it, `id` and medium, as far as the rack holds them.
    pub fn new(model: Model, games: impl IntoIterator<Item = (String, Medium)>) -> Self {
        let games: Vec<_> = games.into_iter().filter(|(_, medium)| model.accepts(*medium)).collect();
        let media: Vec<Medium> = games.iter().map(|game| game.1).collect();
        let games = games
            .into_iter()
            .zip(places(&media))
            .filter_map(|((id, medium), place)| {
                let place = place?;
                let (pos, turn) = home(medium, place);
                Some(Game { id, medium, at: Where::Rack, pos, turn, place, grip: (Vec3::ZERO, Quat::IDENTITY) })
            })
            .collect();
        Self {
            model,
            games,
            door: 0.0,
            open: false,
            power: false,
            pressed: 0.0,
            running: None,
            near: [false; 2],
            auto: Auto::Rest,
        }
    }

    /// The game that is in the console, or going in.
    pub fn inside(&self) -> Option<usize> {
        self.games.iter().position(|game| matches!(game.at, Where::In | Where::Going(_)))
    }

    pub fn running(&self) -> Option<&str> {
        self.running.map(|k| self.games[k].id.as_str())
    }

    fn dock(&self, medium: Medium) -> Option<Dock> {
        self.model.about().docks.iter().copied().find(|dock| dock.medium == medium)
    }

    /// Where a dock is now: what lies in a tray goes where the tray goes.
    fn docked(&self, dock: &Dock) -> Vec3 {
        match self.model.about().door {
            Door::Tray { out } if dock.door => dock.at + out * eased(self.door),
            _ => dock.at,
        }
    }

    /// Whether the way into a dock is clear.
    fn reachable(&self, dock: &Dock) -> bool {
        !dock.door || self.door >= 0.95
    }

    fn button(&self, control: Control) -> Option<Button> {
        self.model.about().buttons.iter().copied().find(|button| button.control == control)
    }

    /// What a fingertip or a hand at `at` would touch or take.
    pub fn target(&self, at: Vec3) -> Option<Target> {
        let games = self.games.iter().enumerate().filter_map(|(k, game)| {
            let hidden = game.at == Where::In && self.dock(game.medium).is_some_and(|dock| !self.reachable(&dock));
            if hidden || matches!(game.at, Where::Held(_)) {
                return None;
            }
            // How far outside its box.
            let on = game.turn.inverse() * (at - game.pos);
            let out = (on.abs() - game.medium.size() / 2.0).max(Vec3::ZERO).length();
            (out <= REACH).then_some((out + on.length() * 0.01, Target::Game(k)))
        });
        let buttons = self.model.about().buttons.iter().filter_map(|button| {
            let far = (at.distance(button.at) - button.radius).max(0.0);
            (far <= 0.012).then_some((far, Target::Control(button.control)))
        });
        games.chain(buttons).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, target)| target)
    }

    /// Puts a game in and starts it with no hand: what a button does for who can't reach.
    pub fn insert(&mut self, k: usize) {
        if k < self.games.len() && !matches!(self.games[k].at, Where::Held(_)) {
            self.auto = Auto::Put(k);
        }
    }

    /// Takes out what is in, with no hand.
    pub fn eject(&mut self) {
        self.auto = Auto::Take;
    }

    /// Where a game starts on its way in, for a hand that carries it from afar.
    pub fn entry(&self, k: usize) -> Option<Vec3> {
        let dock = self.dock(self.games[k].medium)?;
        Some(self.docked(&dock) + dock.approach)
    }

    /// What a ray from `from` along `way` comes to first, and how far along it.
    pub fn aimed(&self, from: Vec3, way: Vec3) -> Option<(Target, f32)> {
        let games = self.games.iter().enumerate().map(|(k, game)| (Target::Game(k), game.pos));
        let buttons = self.model.about().buttons.iter().map(|button| (Target::Control(button.control), button.at));
        games
            .chain(buttons)
            .filter_map(|(target, middle)| {
                let far = (middle - from).dot(way);
                (far > 0.0 && self.target(from + way * far) == Some(target)).then_some((target, far))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// One frame of what was asked for with a button.
    fn by_itself(&mut self, deeds: &mut Vec<Deed>) {
        let wanted = match self.auto {
            Auto::Rest => return,
            Auto::Put(k) => Some(k),
            Auto::Take => None,
        };
        if let Some(inside) = self.inside() {
            // It is where it should be: shut the console on it and switch it on.
            if wanted == Some(inside) {
                if self.games[inside].at != Where::In {
                    return;
                }
                let lid = self.dock(self.games[inside].medium).is_some_and(|dock| dock.door);
                if lid && self.open {
                    self.open = false;
                    deeds.push(Deed::DoorMoves { open: false });
                }
                if !self.power {
                    self.power = true;
                    deeds.push(Deed::Switched { on: true });
                }
                self.auto = Auto::Rest;
                return;
            }
            self.stop(deeds);
            if !self.way_opens(inside, deeds) {
                return;
            }
            let game = &mut self.games[inside];
            game.at = Where::Back { from: game.pos, turn: game.turn, t: 0.0 };
            deeds.push(Deed::PulledOut);
            return;
        }
        let Some(k) = wanted else {
            // Out: the lid shuts and the power goes off.
            if self.open && matches!(self.model.about().door, Door::Lid { .. } | Door::Tray { .. }) {
                self.open = false;
                deeds.push(Deed::DoorMoves { open: false });
            }
            if self.power {
                self.power = false;
                deeds.push(Deed::Switched { on: false });
            }
            self.auto = Auto::Rest;
            return;
        };
        if self.games[k].at == Where::Rack && self.way_opens(k, deeds) {
            let Some(dock) = self.dock(self.games[k].medium) else { return };
            let entry = self.docked(&dock) + dock.approach;
            let game = &mut self.games[k];
            game.at = Where::Going(0.0);
            (game.pos, game.turn) = (entry, dock.turn);
            deeds.push(Deed::SlidIn);
        }
    }

    /// Opens what is in the way of a game's dock. `true` once it is open.
    fn way_opens(&mut self, k: usize, deeds: &mut Vec<Deed>) -> bool {
        let Some(dock) = self.dock(self.games[k].medium) else { return false };
        if dock.door && !self.open {
            self.pressed = 1.0;
            self.open = true;
            deeds.push(Deed::DoorMoves { open: true });
        }
        self.reachable(&dock)
    }

    /// A hand closes at `at`, turned `turn`: takes the game there.
    pub fn grab(&mut self, hand: usize, at: Vec3, turn: Quat) -> Vec<Deed> {
        let Some(Target::Game(k)) = self.target(at) else { return Vec::new() };
        self.auto = Auto::Rest;
        let mut deeds = vec![Deed::Took(hand)];
        if matches!(self.games[k].at, Where::In | Where::Going(_)) {
            self.stop(&mut deeds);
            deeds.push(Deed::PulledOut);
        }
        let game = &mut self.games[k];
        let back = turn.inverse();
        game.grip = (back * (game.pos - at), back * game.turn);
        game.at = Where::Held(hand);
        deeds
    }

    /// The hand is now here: what it holds comes with it, and turns itself to fit when it is near its slot.
    pub fn carry(&mut self, hand: usize, at: Vec3, turn: Quat) -> Vec<Deed> {
        let Some(k) = self.games.iter().position(|game| game.at == Where::Held(hand)) else { return Vec::new() };
        let free = self.inside().is_none();
        let dock = self.dock(self.games[k].medium).filter(|dock| free && self.reachable(dock));
        let game = &mut self.games[k];
        game.pos = at + turn * game.grip.0;
        game.turn = (turn * game.grip.1).normalize();
        let mut near = false;
        if let Some(dock) = dock {
            let entry = self.docked(&dock) + dock.approach;
            let game = &mut self.games[k];
            let far = game.pos.distance(entry).min(game.pos.distance(dock.at));
            if far < SNAP * 1.6 {
                let pull = crate::sets::skin::smooth(SNAP * 1.6, SNAP * 0.5, far);
                game.turn = game.turn.slerp(dock.turn, pull);
                game.pos = game.pos.lerp(entry, pull * 0.6);
                near = far < SNAP;
            }
        }
        let was = std::mem::replace(&mut self.near[hand.min(1)], near);
        if near && !was { vec![Deed::Near(hand)] } else { Vec::new() }
    }

    /// The hand opens: what it held goes into the console if it is at the slot, and back to the rack if not.
    pub fn release(&mut self, hand: usize) -> Vec<Deed> {
        let Some(k) = self.games.iter().position(|game| game.at == Where::Held(hand)) else { return Vec::new() };
        self.near[hand.min(1)] = false;
        let free = self.inside().is_none();
        let (pos, turn, medium) = (self.games[k].pos, self.games[k].turn, self.games[k].medium);
        let dock = self.dock(medium);
        let mut deeds = Vec::new();
        if let Some(dock) = dock {
            let to = self.docked(&dock);
            let there = pos.distance(to + dock.approach).min(pos.distance(to)) <= SNAP;
            if there && free && self.reachable(&dock) {
                let game = &mut self.games[k];
                game.at = Where::Going(0.0);
                (game.pos, game.turn) = (to + dock.approach, dock.turn);
                deeds.push(Deed::SlidIn);
                return deeds;
            }
            if there {
                deeds.push(Deed::Refused(hand));
            }
        }
        self.games[k].at = Where::Back { from: pos, turn, t: 0.0 };
        deeds
    }

    /// A button is pressed, or the tray or lid itself is pushed (as [`Control::Open`]).
    pub fn press(&mut self, control: Control) -> Vec<Deed> {
        let mut deeds = Vec::new();
        if self.button(control).is_none() {
            return deeds;
        }
        self.auto = Auto::Rest;
        match control {
            Control::Power => {
                self.power = !self.power;
                deeds.push(Deed::Switched { on: self.power });
                if self.power {
                    self.start(&mut deeds);
                } else {
                    self.stop(&mut deeds);
                }
            }
            Control::Open => {
                if matches!(self.model.about().door, Door::Lid { .. } | Door::Tray { .. }) {
                    self.pressed = 1.0;
                    self.open = !self.open;
                    deeds.push(Deed::DoorMoves { open: self.open });
                    if self.open
                        && self.inside().is_some_and(|k| self.dock(self.games[k].medium).is_some_and(|d| d.door))
                    {
                        self.stop(&mut deeds);
                    }
                }
            }
        }
        deeds
    }

    /// Runs what is in, if it is all the way in and the way to it is shut.
    fn start(&mut self, deeds: &mut Vec<Deed>) {
        let Some(k) = self.inside() else { return };
        let shut = self.dock(self.games[k].medium).is_some_and(|dock| !dock.door || (!self.open && self.door <= 0.0));
        if self.power && self.running.is_none() && self.games[k].at == Where::In && shut {
            self.running = Some(k);
            deeds.push(Deed::Start(self.games[k].id.clone()));
        }
    }

    fn stop(&mut self, deeds: &mut Vec<Deed>) {
        if self.running.take().is_some() {
            deeds.push(Deed::Stop);
        }
    }

    /// The game ended by itself (quit, or a fault): it stays in, switched off.
    pub fn ended(&mut self) {
        self.running = None;
        self.power = false;
    }

    /// `dt` seconds go by.
    pub fn tick(&mut self, dt: f32) -> Vec<Deed> {
        let mut deeds = Vec::new();
        self.pressed = (self.pressed - dt * 5.0).max(0.0);
        // A dust flap gives way to whatever is in, or about to be.
        if matches!(self.model.about().door, Door::Flap { .. }) {
            self.open = self.inside().is_some() || self.near.contains(&true);
        }
        let was = self.door;
        let to = f32::from(u8::from(self.open));
        self.door += (to - self.door).clamp(-dt / DOOR, dt / DOOR);
        if was > 0.0 && self.door <= 0.0 {
            self.door = 0.0;
            deeds.push(Deed::DoorShut);
        }
        self.by_itself(&mut deeds);
        for k in 0..self.games.len() {
            let dock = self.dock(self.games[k].medium);
            match self.games[k].at {
                Where::Rack => {
                    let game = &mut self.games[k];
                    (game.pos, game.turn) = home(game.medium, game.place);
                }
                Where::Held(_) => {}
                Where::Going(t) => {
                    let Some(dock) = dock else { continue };
                    let to = self.docked(&dock);
                    let t = (t + dt / SLIDE).min(1.0);
                    let game = &mut self.games[k];
                    (game.pos, game.turn) = ((to + dock.approach).lerp(to, eased(t)), dock.turn);
                    game.at = if t >= 1.0 { Where::In } else { Where::Going(t) };
                    if t >= 1.0 {
                        deeds.push(Deed::Seated);
                    }
                }
                Where::In => {
                    let Some(dock) = dock else { continue };
                    let to = self.docked(&dock);
                    self.games[k].pos = to;
                }
                Where::Back { from, turn, t } => {
                    let game = &mut self.games[k];
                    let t = (t + dt / BACK).min(1.0);
                    let (to, upright) = home(game.medium, game.place);
                    let way = eased(t);
                    // Over what is between, not through it.
                    game.pos = from.lerp(to, way) + Vec3::Y * 0.09 * (way * std::f32::consts::PI).sin();
                    game.turn = turn.slerp(upright, way);
                    game.at = if t >= 1.0 { Where::Rack } else { Where::Back { from, turn, t } };
                }
            }
        }
        self.start(&mut deeds);
        deeds
    }

    /// The parts of the console as they are now, for `Standing::moved`.
    pub fn moved(&self) -> Vec<glam::Mat4> {
        self.model.moved(eased(self.door), self.power, self.pressed)
    }
}

fn eased(t: f32) -> f32 {
    crate::sets::skin::smooth(0.0, 1.0, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console(model: Model, media: &[Medium]) -> Play {
        Play::new(model, media.iter().enumerate().map(|(k, m)| (format!("game{k}"), *m)))
    }

    fn pass(play: &mut Play, seconds: f32) -> Vec<Deed> {
        (0..(seconds * 60.0) as usize).flat_map(|_| play.tick(1.0 / 60.0)).collect()
    }

    /// Takes a game from where it is, brings it to where it goes in, and lets go.
    fn insert(play: &mut Play, k: usize) -> Vec<Deed> {
        let dock = play.dock(play.games[k].medium).expect("a dock");
        let from = play.games[k].pos;
        let turn = play.games[k].turn;
        let mut deeds = play.grab(0, from, turn);
        let to = play.docked(&dock) + dock.approach;
        deeds.extend(play.carry(0, to, turn));
        deeds.extend(play.release(0));
        deeds.extend(pass(play, 1.0));
        deeds
    }

    #[test]
    fn a_cartridge_goes_in_and_starts_with_the_power() {
        let mut play = console(Model::Orbit, &[Medium::Cartridge]);
        let deeds = insert(&mut play, 0);
        assert!(deeds.contains(&Deed::Near(0)) && deeds.contains(&Deed::Seated), "{deeds:?}");
        assert_eq!(play.running(), None);
        assert!(play.press(Control::Power).contains(&Deed::Start("game0".into())));
        assert!(play.press(Control::Power).contains(&Deed::Stop));
        assert_eq!(play.inside(), Some(0));
    }

    #[test]
    fn switched_on_first_it_starts_once_the_cartridge_is_home() {
        let mut play = console(Model::Orbit, &[Medium::Cartridge]);
        play.press(Control::Power);
        let deeds = insert(&mut play, 0);
        let seated = deeds.iter().position(|d| *d == Deed::Seated).expect("seated");
        let start = deeds.iter().position(|d| matches!(d, Deed::Start(_))).expect("started");
        assert!(start > seated);
        assert_eq!(deeds.iter().filter(|d| matches!(d, Deed::Start(_))).count(), 1);
    }

    #[test]
    fn pulling_the_cartridge_out_stops_the_game() {
        let mut play = console(Model::Orbit, &[Medium::Cartridge]);
        insert(&mut play, 0);
        play.press(Control::Power);
        let at = play.games[0].pos;
        let deeds = play.grab(1, at, Quat::IDENTITY);
        assert!(deeds.contains(&Deed::Stop) && deeds.contains(&Deed::PulledOut), "{deeds:?}");
        // Let go far away, it finds its way back.
        play.carry(1, Vec3::new(0.3, 1.2, 0.4), Quat::IDENTITY);
        play.release(1);
        pass(&mut play, 1.0);
        assert_eq!(play.games[0].at, Where::Rack);
        assert_eq!(play.games[0].pos, home(Medium::Cartridge, (0, 0)).0);
    }

    #[test]
    fn a_disc_needs_the_lid_open_and_runs_when_it_is_shut() {
        let mut play = console(Model::Porthole, &[Medium::Disc]);
        play.press(Control::Power);
        insert(&mut play, 0);
        assert_eq!(play.inside(), None, "through a shut lid");
        pass(&mut play, 1.0);
        play.press(Control::Open);
        pass(&mut play, 1.0);
        let deeds = insert(&mut play, 0);
        assert_eq!(play.inside(), Some(0));
        assert!(!deeds.iter().any(|d| matches!(d, Deed::Start(_))), "with the lid up");
        play.press(Control::Open);
        let deeds = pass(&mut play, 1.0);
        assert!(deeds.contains(&Deed::DoorShut) && deeds.contains(&Deed::Start("game0".into())), "{deeds:?}");
        assert!(play.press(Control::Open).contains(&Deed::Stop));
    }

    #[test]
    fn a_shut_lid_hides_the_disc_from_the_hand() {
        let mut play = console(Model::Porthole, &[Medium::Disc]);
        play.press(Control::Open);
        pass(&mut play, 1.0);
        insert(&mut play, 0);
        let at = play.games[0].pos;
        assert_eq!(play.target(at), Some(Target::Game(0)));
        play.press(Control::Open);
        pass(&mut play, 1.0);
        assert_ne!(play.target(at), Some(Target::Game(0)));
    }

    #[test]
    fn the_tray_carries_its_disc() {
        let mut play = console(Model::Today, &[Medium::Disc]);
        play.press(Control::Open);
        pass(&mut play, 1.0);
        insert(&mut play, 0);
        let out = play.games[0].pos;
        play.press(Control::Open);
        pass(&mut play, 1.0);
        assert!(out.z - play.games[0].pos.z > 0.1);
    }

    #[test]
    fn a_console_takes_one_game_and_only_its_own_kind() {
        let mut play = console(Model::Stepper, &[Medium::CartridgeWide, Medium::CartridgeNotched, Medium::Disc]);
        assert_eq!(play.games.len(), 2, "no discs beside it");
        insert(&mut play, 0);
        let deeds = insert(&mut play, 1);
        assert!(deeds.contains(&Deed::Refused(0)), "{deeds:?}");
        assert_eq!(play.inside(), Some(0));
        assert_eq!(play.games[1].at, Where::Rack);
    }

    #[test]
    fn every_console_runs_each_medium_it_takes() {
        for model in Model::ALL {
            for dock in model.about().docks {
                let mut play = console(model, &[dock.medium]);
                if dock.door {
                    play.press(Control::Open);
                    pass(&mut play, 1.0);
                }
                insert(&mut play, 0);
                let mut deeds = play.press(Control::Power);
                if dock.door {
                    deeds.extend(play.press(Control::Open));
                }
                deeds.extend(pass(&mut play, 1.0));
                assert!(deeds.contains(&Deed::Start("game0".into())), "{model:?} {:?}: {deeds:?}", dock.medium);
            }
        }
    }

    #[test]
    fn a_button_puts_a_game_in_takes_the_other_out_and_starts_it() {
        for model in Model::ALL {
            let medium = model.about().docks[0].medium;
            let mut play = console(model, &[medium, medium]);
            play.insert(0);
            let deeds = pass(&mut play, 4.0);
            assert!(deeds.contains(&Deed::Start("game0".into())), "{model:?}: {deeds:?}");
            play.insert(1);
            let deeds = pass(&mut play, 5.0);
            let stop = deeds.iter().position(|d| *d == Deed::Stop).expect("stopped");
            let start = deeds.iter().position(|d| *d == Deed::Start("game1".into())).expect("started");
            assert!(stop < start, "{model:?}: {deeds:?}");
            play.eject();
            let deeds = pass(&mut play, 4.0);
            assert!(deeds.contains(&Deed::Stop), "{model:?}: {deeds:?}");
            assert_eq!((play.inside(), play.power, play.running()), (None, false, None), "{model:?}");
            assert!(play.games.iter().all(|game| game.at == Where::Rack), "{model:?}");
        }
    }

    #[test]
    fn a_ray_finds_a_game_and_a_button_from_across_the_room() {
        let play = console(Model::Orbit, &[Medium::Cartridge]);
        let from = Vec3::new(0.0, 1.3, 1.8);
        let way = (play.games[0].pos - from).normalize();
        assert!(matches!(play.aimed(from, way), Some((Target::Game(0), _))));
        let at = play.model.about().buttons[0].at;
        assert!(matches!(play.aimed(from, (at - from).normalize()), Some((Target::Control(_), _))));
    }

    #[test]
    fn nothing_in_the_rack_is_in_a_buttons_way() {
        for model in Model::ALL {
            let media: Vec<Medium> = model.about().docks.iter().flat_map(|d| [d.medium; 3]).collect();
            let play = console(model, &media);
            for button in model.about().buttons {
                assert_eq!(play.target(button.at), Some(Target::Control(button.control)), "{model:?}");
            }
        }
    }
}
