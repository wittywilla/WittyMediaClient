//! The console that stands by the television: what is asked of the server for it, what it is built from, and what the
//! hands and the menu's buttons do with it. All places are the console's own (`play.rs`); whoever stands it in a room
//! turns the hands' places into them.

use std::thread::JoinHandle;

use glam::Quat;
use image::RgbaImage;
use witty_client::{Shelf, ShelfGame};

use super::play::{Deed, Play, Target, Where};
use super::{Art, Label, Medium, Model, media};
use crate::sets::Set;
use crate::space::Pose;

/// A carried game follows a ray that passes this near the slot, so that pointing at the slot puts it there.
const TOWARD: f32 = 0.11;
/// As many as the rack holds.
const RACKED: usize = 6;

/// One of the person's games that this console takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub medium: Medium,
    /// The path of its cover in the module's list.
    pub poster: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// The server is being asked for the games.
    #[default]
    Asking,
    Ready,
    /// The games couldn't be had.
    Failed,
}

/// The console and its games' rack, made and ready for the card.
pub struct Made {
    pub console: Set,
    pub games: Option<Set>,
}

type Pictures = [Option<RgbaImage>; 5];

/// Where a hand is, in the console's space.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reach {
    /// What it points with.
    pub ray: Option<Pose>,
    /// Where the hand itself is.
    pub grip: Option<Pose>,
}

/// What a hand has hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    /// The game is in the hand.
    Near,
    /// The game is out along the hand's ray, this far.
    Far(f32),
}

/// What a frame or a hand brought about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Came {
    /// Start this game.
    pub start: Option<String>,
    /// Stop the game, keeping its place.
    pub stop: bool,
    pub buzz: [f32; 2],
    /// Something closed or clicked home.
    pub knock: bool,
}

#[derive(Default)]
pub struct Stand {
    model: Option<Model>,
    all: Vec<ShelfGame>,
    pub entries: Vec<Entry>,
    pub state: State,
    pub trouble: String,
    shelf: Option<Shelf>,
    asking: Option<JoinHandle<Result<Vec<ShelfGame>, String>>>,
    building: Option<JoinHandle<Option<Built>>>,
    /// Made and not yet on the card.
    made: Option<Made>,
    pub play: Option<Play>,
    /// The title of each game in `play`, in its order.
    racked: Vec<Entry>,
    /// Asked for with a button while it wasn't in the rack.
    wanted: Option<String>,
    grips: [Option<Grip>; 2],
    /// Made-up games, for pictures drawn without a server.
    demo: bool,
}

/// The games a console takes, the one asked for first.
fn takes(all: &[ShelfGame], model: Model, first: Option<&str>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = all
        .iter()
        .map(|game| Entry {
            id: game.id.clone(),
            title: game.title.clone(),
            medium: Medium::from_word(&game.form),
            poster: game.poster.clone(),
        })
        .filter(|entry| model.accepts(entry.medium))
        .collect();
    if let Some(at) = first.and_then(|first| entries.iter().position(|entry| entry.id == first)) {
        let entry = entries.remove(at);
        entries.insert(0, entry);
    }
    entries
}

/// What the building thread hands back.
type Built = (Model, Made, Vec<Entry>);

const ROLES: [&str; 5] = ["media", "boxfront", "boxback", "boxspine", "logo"];

/// A picture that is far too large for a label isn't opened.
fn picture(bytes: Vec<u8>) -> Option<image::RgbaImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(4096), Some(4096));
    reader.limits(limits);
    Some(reader.decode().ok()?.thumbnail(512, 512).to_rgba8())
}

/// Away from the frame: the console, and the rack with the person's own pictures on it where there are any.
fn build(model: Model, shown: Vec<Entry>, shelf: Option<Shelf>) -> Option<Built> {
    let pictures: Vec<Pictures> = shown
        .iter()
        .map(|entry| {
            let mut own = ROLES.map(|role| picture(shelf.as_ref()?.art(&entry.id, role)?));
            // With none of the person's own, the cover in the library goes on the front.
            if own.iter().all(Option::is_none) {
                own[1] = shelf.as_ref().and_then(|shelf| picture(shelf.poster(&entry.poster)?));
            }
            own
        })
        .collect();
    let games: Vec<(Medium, Label<'_>)> = shown
        .iter()
        .zip(&pictures)
        .map(|(entry, [media, front, back, spine, logo])| {
            let art = Art {
                media: media.as_ref(),
                front: front.as_ref(),
                back: back.as_ref(),
                spine: spine.as_ref(),
                logo: logo.as_ref(),
            };
            (entry.medium, Label { title: &entry.title, console: "", art })
        })
        .collect();
    let console = model.load()?;
    let games = if games.is_empty() { None } else { media::rack(&games, model == Model::Today) };
    Some((model, Made { console, games }, shown))
}

impl Stand {
    pub fn model(&self) -> Option<Model> {
        self.model
    }

    /// Which console stands there from now on. Its games are asked for once it does.
    pub fn choose(&mut self, model: Option<Model>, shelf: Option<Shelf>) {
        if model == self.model {
            return;
        }
        let kept = std::mem::take(self);
        (self.model, self.demo) = (model, kept.demo);
        if model.is_none() {
            return;
        }
        if self.demo {
            (self.all, self.state) = (kept.all, State::Ready);
            self.list(None);
            return;
        }
        self.shelf = shelf;
        match self.shelf.clone() {
            Some(shelf) => self.asking = Some(std::thread::spawn(move || shelf.games())),
            None => (self.state, self.trouble) = (State::Failed, "Not connected to a server.".into()),
        }
    }

    /// Stands these games there instead of a server's: only for pictures drawn without one.
    pub(crate) fn demo(&mut self, games: Vec<ShelfGame>) {
        *self = Self { all: games, demo: true, ..Self::default() };
    }

    pub(crate) fn is_demo(&self) -> bool {
        self.demo
    }

    /// Everything asked for is there.
    pub(crate) fn is_ready(&self) -> bool {
        self.building.is_none() && self.play.is_some()
    }

    fn list(&mut self, first: Option<&str>) {
        let Some(model) = self.model else { return };
        self.entries = takes(&self.all, model, None);
        let shown: Vec<Entry> = takes(&self.all, model, first).into_iter().take(RACKED).collect();
        let shelf = self.shelf.clone();
        self.building = Some(std::thread::spawn(move || build(model, shown, shelf)));
    }

    /// Builds what stands there again, after the card's memory was let go of.
    pub fn again(&mut self) {
        if self.model.is_some() && self.state == State::Ready && self.building.is_none() {
            let first = self.racked.first().map(|entry| entry.id.clone());
            self.list(first.as_deref());
        }
    }

    /// The game that is in the console or on its way in.
    pub fn inside(&self) -> Option<&Entry> {
        let play = self.play.as_ref()?;
        self.racked.iter().find(|entry| play.inside().is_some_and(|k| play.games[k].id == entry.id))
    }

    /// Puts the `at`th of [`Stand::entries`] in, with no hand.
    pub fn put(&mut self, at: usize) {
        let Some(id) = self.entries.get(at).map(|entry| entry.id.clone()) else { return };
        let k = self.play.as_ref().and_then(|play| play.games.iter().position(|game| game.id == id));
        match (k, &mut self.play) {
            (Some(k), Some(play)) => play.insert(k),
            // It comes to the rack first. What runs is stopped by the frame that takes the old rack away.
            _ => {
                self.wanted = Some(id.clone());
                if self.building.is_none() {
                    self.list(Some(&id));
                }
            }
        }
    }

    pub fn take_out(&mut self) {
        self.wanted = None;
        if let Some(play) = &mut self.play {
            play.eject();
        }
    }

    /// The game ended by itself, or was left in the window.
    pub fn ended(&mut self) {
        if let Some(play) = &mut self.play {
            play.ended();
        }
    }

    /// Takes what was made, for the card.
    pub fn take_made(&mut self) -> Option<Made> {
        self.made.take()
    }

    /// `dt` seconds go by.
    pub fn step(&mut self, dt: f32) -> Came {
        let mut came = Came::default();
        if self.asking.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(done) = self.asking.take()
        {
            match done.join().unwrap_or_else(|_| Err("The list of games couldn't be read.".into())) {
                Ok(games) => {
                    (self.all, self.state) = (games, State::Ready);
                    self.list(None);
                }
                Err(why) => (self.state, self.trouble) = (State::Failed, why),
            }
        }
        if self.building.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(done) = self.building.take()
        {
            match done.join() {
                Ok(Some((model, made, shown))) => {
                    came.stop = self.play.as_ref().is_some_and(|play| play.running().is_some());
                    let games = shown.iter().map(|entry| (entry.id.clone(), entry.medium));
                    self.play = Some(Play::new(model, games));
                    (self.racked, self.made, self.grips) = (shown, Some(made), [None; 2]);
                    if let Some(id) = self.wanted.take() {
                        match (self.racked.iter().any(|entry| entry.id == id), &mut self.play) {
                            (true, Some(play)) => {
                                if let Some(k) = play.games.iter().position(|game| game.id == id) {
                                    play.insert(k);
                                }
                            }
                            // Another was asked for while this one was built.
                            _ => {
                                self.wanted = Some(id.clone());
                                self.list(Some(&id));
                            }
                        }
                    }
                }
                _ => (self.state, self.trouble) = (State::Failed, "The console couldn't be made.".into()),
            }
        }
        if let Some(play) = &mut self.play {
            let deeds = play.tick(dt);
            tell(deeds, &mut came);
        }
        came
    }

    /// The game a hand holds.
    fn held_by(&self, hand: usize) -> Option<usize> {
        self.play.as_ref()?.games.iter().position(|game| game.at == Where::Held(hand))
    }

    pub fn holds(&self, hand: usize) -> bool {
        self.grips[hand].is_some()
    }

    /// What a hand comes to: what it touches, or else what its ray points at, and how far that is.
    pub fn aim(&self, reach: &Reach) -> Option<(Target, f32)> {
        let play = self.play.as_ref()?;
        if let Some(grip) = reach.grip
            && let Some(target) = play.target(grip.at)
        {
            return Some((target, 0.0));
        }
        let ray = reach.ray?;
        play.aimed(ray.at, ray.ahead())
    }

    /// A hand closes on what it comes to. Returns whether that was anything here.
    pub fn press(&mut self, hand: usize, reach: &Reach, came: &mut Came) -> bool {
        let Some((target, far)) = self.aim(reach) else { return false };
        let Some(play) = &mut self.play else { return false };
        came.buzz[hand] = 0.45;
        match target {
            Target::Control(control) => tell(play.press(control), came),
            Target::Game(_) => {
                let (at, turn, grip) = match (far > 0.0, reach.grip, reach.ray) {
                    (true, _, Some(ray)) => (ray.at + ray.ahead() * far, Quat::IDENTITY, Grip::Far(far)),
                    (false, Some(grip), _) => (grip.at, grip.turn, Grip::Near),
                    _ => return false,
                };
                tell(play.grab(hand, at, turn), came);
                if self.held_by(hand).is_some() {
                    self.grips[hand] = Some(grip);
                }
            }
        }
        true
    }

    /// A frame later, still held.
    pub fn held(&mut self, hand: usize, reach: &Reach, came: &mut Came) {
        let Some(k) = self.held_by(hand) else {
            self.grips[hand] = None;
            return;
        };
        let Some(play) = &mut self.play else { return };
        let (at, turn) = match (self.grips[hand], reach.grip, reach.ray) {
            (Some(Grip::Near), Some(grip), _) => (grip.at, grip.turn),
            (Some(Grip::Far(far)), _, Some(ray)) => {
                let toward = play.entry(k).map(|entry| (entry, (entry - ray.at).dot(ray.ahead())));
                let near = toward.filter(|(entry, along)| entry.distance(ray.at + ray.ahead() * *along) < TOWARD);
                (ray.at + ray.ahead() * near.map_or(far, |(_, along)| along), Quat::IDENTITY)
            }
            _ => return,
        };
        tell(play.carry(hand, at, turn), came);
    }

    pub fn release(&mut self, hand: usize, came: &mut Came) {
        if self.grips[hand].take().is_some()
            && let Some(play) = &mut self.play
        {
            tell(play.release(hand), came);
        }
    }
}

fn tell(deeds: Vec<Deed>, came: &mut Came) {
    for deed in deeds {
        match deed {
            Deed::Start(id) => came.start = Some(id),
            Deed::Stop => came.stop = true,
            Deed::Near(hand) | Deed::Took(hand) => came.buzz[hand.min(1)] = came.buzz[hand.min(1)].max(0.25),
            Deed::Refused(hand) => came.buzz[hand.min(1)] = 0.7,
            Deed::Seated | Deed::DoorShut | Deed::Switched { .. } => came.knock = true,
            Deed::SlidIn | Deed::PulledOut | Deed::DoorMoves { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn games() -> Vec<ShelfGame> {
        let game = |id: usize, form: &str| ShelfGame {
            id: id.to_string(),
            title: format!("Made Up {id}"),
            form: form.into(),
            ..Default::default()
        };
        let mut games: Vec<ShelfGame> = (0..8).map(|id| game(id, "cartridge")).collect();
        games.push(game(8, "disc"));
        games
    }

    /// Until what is being built is there, however long that takes, and a few seconds of the room's time after.
    fn wait(stand: &mut Stand) -> Vec<Came> {
        let mut all = Vec::new();
        while stand.building.is_some() {
            all.push(stand.step(1.0 / 60.0));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        all.extend((0..600).map(|_| stand.step(1.0 / 60.0)));
        all
    }

    #[test]
    fn a_game_that_isnt_racked_comes_to_the_rack_and_starts() {
        let mut stand = Stand::default();
        stand.demo(games());
        stand.choose(Some(Model::Orbit), None);
        assert_eq!(stand.entries.len(), 8, "only what it takes");
        wait(&mut stand);
        assert_eq!(stand.play.as_ref().map(|play| play.games.len()), Some(6));
        stand.put(7);
        let came = wait(&mut stand);
        assert!(came.iter().any(|came| came.start.as_deref() == Some("7")));
        assert_eq!(stand.inside().map(|entry| entry.id.as_str()), Some("7"));
        stand.take_out();
        assert!(wait(&mut stand).iter().any(|came| came.stop));
        assert!(stand.inside().is_none());
    }
}
