//! The game console beside the television (`consoles/`) as the hands, the menu and the app have it. Its game is the app's
//! own, shown on the set's glass and played with the controllers or a paired gamepad.

use glam::{Mat4, Quat, Vec2, Vec3};
use witty_client::GameNow;
use witty_shell::{Held as Pad, Input as ToGame};

use super::{Hold, Out, Stage};
use crate::consoles::media;
use crate::consoles::play::Target;
use crate::consoles::stand::{Came, Reach, Stand, State};
use crate::consoles::{Model, Play};
use crate::hands::{Edge, Input};
use crate::render::Painter;
use crate::sets;
use crate::sets::draw::Standing;
use crate::space::{Pose, Which};
use crate::tv;

/// Where the console's table stands: to the set's right by this share of the set's half width and a little more, and
/// forward of it, where it is near the person, under the line to the picture and clear of what stands beside the set.
const ACROSS: f32 = 0.55;
const BESIDE: f32 = 0.12;
const FORWARD: f32 = 0.72;
/// It is turned a little to the person.
const TURNED: f32 = -0.22;
/// The number the headset's two controllers have as one gamepad.
const PAD: usize = 0x5757;

#[derive(Default)]
pub(super) struct Corner {
    pub(super) stand: Stand,
    /// What the card has: the console, its games, the sets' count before them, and which clearing they are from.
    given: Option<(usize, Option<usize>, usize, u32)>,
    /// What each hand comes to, and how far off.
    aim: [Option<(Target, f32)>; 2],
    /// The game that was put in and started.
    running: Option<String>,
    /// What a paired gamepad holds, by the web's order.
    keys: [f32; 17],
    /// What was last sent to the game.
    sent: Option<Pad>,
}

impl Stage {
    fn console_wanted(&self) -> Option<Model> {
        let file = self.prefs.console.as_deref().filter(|_| self.telly.stood)?;
        Model::ALL.into_iter().find(|model| model.file() == file)
    }

    /// Where the console stands, seen from the room's own origin.
    fn console_spot(&self) -> Pose {
        let spot = self.prefs.tv.spot(self.behind);
        let floor = self.telly_floor(&spot);
        let beside = self.telly.set.half_wide() * self.prefs.tv.scale() * ACROSS + BESIDE;
        // The arcade cabinet is as high as the picture: it stands farther out and back, and looks in.
        let (out, forward, turned) = match self.console.stand.model() {
            Some(crate::consoles::Model::Cabinet) => (0.34, 0.42, -0.42),
            _ => (0.0, FORWARD, TURNED),
        };
        let place = Pose::new(Vec3::new(beside + out, 0.0, forward), Quat::from_rotation_y(turned));
        spot.pose(floor).then(&place)
    }

    /// A hand's ray and place as the console sees them.
    fn console_reach(&self, at: usize) -> Reach {
        let into = self.room_pose().then(&self.console_spot()).inverse();
        let hand = &self.hands[at];
        let grip = match &hand.held {
            Some(crate::render::Held::Controller { grip, .. }) => Some(*grip),
            // Between the thumb's tip and the first finger's, where a pinch takes.
            Some(crate::render::Held::Hand { joints }) => {
                let turn = hand.ray.map_or(Quat::IDENTITY, |ray| ray.turn);
                Some(Pose::new(joints[5].0.midpoint(joints[10].0), turn))
            }
            _ => None,
        };
        Reach { ray: hand.ray.map(|ray| into.then(&ray)), grip: grip.map(|grip| into.then(&grip)) }
    }

    /// A game was put in and its own screen is there.
    pub(super) fn console_runs(&self) -> bool {
        self.console.running.is_some()
    }

    /// A game plays on the app's own window, with no console: it was started there.
    pub(super) fn window_plays(&self) -> bool {
        !self.console_runs() && self.hosted.app().game_stage() == Some(GameNow::Playing)
    }

    /// Its picture is coming, and what the hands do is the game's.
    pub(super) fn console_plays(&self) -> bool {
        self.console_runs() && self.hosted.app().game_stage() == Some(GameNow::Playing)
    }

    /// What the glass says of the console.
    pub(super) fn console_words(&self) -> Option<String> {
        let stand = &self.console.stand;
        stand.model()?;
        if self.console_runs() {
            return match self.hosted.app().game_stage()? {
                GameNow::Coming(words) | GameNow::Stopped(words) => Some(words),
                GameNow::Playing => None,
            };
        }
        let aimed = self.console.aim.iter().flatten().find_map(|(target, _)| match target {
            Target::Game(k) => stand.play.as_ref().and_then(|play| {
                let id = &play.games.get(*k)?.id;
                stand.entries.iter().find(|entry| &entry.id == id).map(|entry| entry.title.clone())
            }),
            Target::Control(_) => None,
        });
        aimed.or_else(|| match stand.state {
            State::Failed => Some(stand.trouble.clone()),
            State::Asking => Some("Getting your games…".into()),
            State::Ready if stand.entries.is_empty() => Some("No games for this console".into()),
            State::Ready => Some("Put a game in the console".into()),
        })
    }

    pub(super) fn console_step(&mut self, dt: f32, out: &mut Out) {
        let wanted = self.console_wanted();
        if wanted != self.console.stand.model() {
            self.console_stop();
            let shelf = self.hosted.app().game_shelf();
            self.console.stand.choose(wanted, shelf);
            self.console.aim = [None; 2];
        }
        let came = self.console.stand.step(dt);
        self.console_came(came, out);
        if self.console.running.is_some() && !self.console.stand.is_demo() {
            if self.hosted.app().game_stage().is_none() {
                // Left in the window, or something else was put on.
                self.console.running = None;
                self.hosted.app_mut().game_eject();
                self.console.stand.ended();
            } else if !self.telly.set.is_on() {
                self.console_stop();
                self.console.stand.ended();
            }
        }
        // What the menu lists.
        let stand = &self.console.stand;
        let inside = stand.inside().and_then(|inside| stand.entries.iter().position(|entry| entry.id == inside.id));
        let titles: Vec<String> = stand.entries.iter().map(|entry| entry.title.clone()).collect();
        let note = match stand.state {
            State::Asking => "Getting your games…".to_owned(),
            State::Failed => stand.trouble.clone(),
            State::Ready => String::new(),
        };
        let listed = &mut self.menu.games;
        if (&listed.titles, listed.inside, &listed.note) != (&titles, inside, &note) {
            (listed.titles, listed.inside, listed.note) = (titles, inside, note);
            self.cards_new = true;
        }
    }

    fn console_came(&mut self, came: Came, out: &mut Out) {
        for (to, buzz) in out.buzz.iter_mut().zip(came.buzz) {
            *to = to.max(buzz);
        }
        if came.knock {
            self.hosted.app().play_short(sets::sound::RATE, tv::thump);
        }
        if came.stop {
            self.console_stop();
        }
        if let Some(game) = came.start {
            if !self.telly.set.is_on() {
                self.tv_deed(tv::Deed::Power);
            }
            let app = self.hosted.app_mut();
            if app.casting() {
                app.stop_casting();
            }
            app.game_insert(&game);
            self.hosted.refresh();
            self.console.running = Some(game);
        }
    }

    /// Stops the game, which keeps its place.
    fn console_stop(&mut self) {
        if self.console.running.take().is_some() {
            self.hosted.app_mut().game_eject();
            self.hosted.refresh();
        }
    }

    /// Leaves the game for another input of the set.
    pub(super) fn console_leave(&mut self) {
        self.console_stop();
        self.console.stand.ended();
    }

    /// Starts the game that is in the console again. Returns whether there is one.
    pub(super) fn console_resume(&mut self) -> bool {
        let Some(game) = self.console.stand.inside().map(|entry| entry.id.clone()) else { return false };
        self.console_came(Came { start: Some(game), ..Came::default() }, &mut Out::default());
        true
    }

    pub(crate) fn console_put(&mut self, game: usize) {
        self.console.stand.put(game);
    }

    /// Made-up games on the console's table, only for pictures drawn without a headset or a server.
    pub(crate) fn console_demo(&mut self, games: Vec<witty_client::ShelfGame>) {
        self.console.stand.demo(games);
    }

    /// The console is built, and where its table's middle is, as the person sits.
    pub(crate) fn console_place(&self) -> Option<Vec3> {
        self.console.stand.is_ready().then(|| self.room_pose().then(&self.console_spot()).at)
    }

    pub(super) fn console_take_out(&mut self) {
        self.console.stand.take_out();
    }

    pub(super) fn console_lost(&mut self, at: usize) {
        let mut came = Came::default();
        self.console.stand.release(at, &mut came);
        self.console.aim[at] = None;
        self.console_came(came, &mut Out::default());
    }

    /// What one hand does that is the console's or the game's. Returns whether nothing else is to have it.
    pub(super) fn console_hand(
        &mut self,
        at: usize,
        edges: (Option<Edge>, Option<Edge>),
        menu: bool,
        out: &mut Out,
    ) -> bool {
        self.console.aim[at] = None;
        if self.menu_open || self.hint || self.typing.is_some() {
            return false;
        }
        if self.console.stand.model().is_none() {
            return self.window_hand(at, menu, out);
        }
        let reach = self.console_reach(at);
        let mut came = Came::default();
        let (select, squeeze) = edges;
        if self.console.stand.holds(at) {
            let up = |edge: Option<Edge>| edge == Some(Edge::Up);
            if up(select) || up(squeeze) {
                self.console.stand.release(at, &mut came);
                self.hands[at].hold = None;
            } else {
                self.console.stand.held(at, &reach, &mut came);
            }
            self.console_came(came, out);
            return true;
        }
        if self.hands[at].hold.is_some() {
            return false;
        }
        // What is nearer of the app's is the hand's first.
        let panel = self.hands[at].on.map(|(_, met)| met.far);
        let aim = self.console.stand.aim(&reach).filter(|(_, far)| panel.is_none_or(|panel| *far < panel));
        if aim.is_some() {
            self.console.aim[at] = aim;
            (self.hands[at].on, self.telly.aim[at]) = (None, None);
        }
        // Playing: all but the menu's button belongs to the game, unless the hand is at something.
        let playing = self.console_plays() && aim.is_none() && panel.is_none() && self.telly.aim[at].is_none();
        if aim.is_none() && !playing {
            return false;
        }
        if menu {
            self.toggle_menu();
        }
        self.point(at, out);
        if aim.is_some()
            && (select == Some(Edge::Down) || squeeze == Some(Edge::Down))
            && self.console.stand.press(at, &reach, &mut came)
        {
            self.hands[at].hold = self.console.stand.holds(at).then_some(Hold::Done);
        }
        self.console_came(came, out);
        true
    }

    /// A hand while a game plays on the window: it is the game's unless it points at the row under the window, at the
    /// set or at the keyboard. Returns whether the game has it.
    fn window_hand(&mut self, at: usize, menu: bool, out: &mut Out) -> bool {
        let elsewhere = self.hands[at].on.is_some_and(|(which, _)| which != Which::App);
        if !self.window_plays() || elsewhere || self.telly.aim[at].is_some() || self.hands[at].hold.is_some() {
            return false;
        }
        if menu {
            self.toggle_menu();
        }
        self.point(at, out);
        true
    }

    /// The two controllers, and a paired gamepad, as the one controller the game has.
    pub(super) fn console_pads(&mut self, input: &Input) {
        let window = self.window_plays();
        if !self.console_plays() && !window {
            self.console.sent = None;
            self.console.keys = [0.0; 17];
            return;
        }
        let mut pad = Pad { id: PAD, name: "Controllers".into(), buttons: self.console.keys, ..Pad::default() };
        let free = |at: usize| {
            !self.menu_open
                && !self.hint
                && self.console.aim[at].is_none()
                && self.telly.aim[at].is_none()
                && self.hands[at].on.is_none_or(|(which, _)| window && which == Which::App)
                && self.hands[at].hold.is_none()
        };
        let mut press = |button: usize, by: f32| pad.buttons[button] = pad.buttons[button].max(by);
        let on = |is: bool| f32::from(u8::from(is));
        if let (Some(left), true) = (&input.hands[0], free(0)) {
            press(2, on(left.first));
            press(3, on(left.second));
            press(4, left.squeeze);
            press(6, left.select);
            press(8, on(left.stick_in));
            (pad.axes[0], pad.axes[1]) = (left.stick.x, -left.stick.y);
        }
        let mut press = |button: usize, by: f32| pad.buttons[button] = pad.buttons[button].max(by);
        if let (Some(right), true) = (&input.hands[1], free(1)) {
            press(0, on(right.first));
            press(1, on(right.second));
            press(5, right.squeeze);
            press(7, right.select);
            press(9, on(right.stick_in));
            (pad.axes[2], pad.axes[3]) = (right.stick.x, -right.stick.y);
        }
        if self.console.sent.as_ref() != Some(&pad) {
            self.console.sent = Some(pad.clone());
            self.hosted.play(ToGame::Pads(vec![pad]));
        }
    }

    /// A key of a gamepad that is paired with the headset. Returns whether the game has it.
    pub fn console_pad_key(&mut self, code: u32, down: bool) -> bool {
        if !self.console_plays() {
            return false;
        }
        // Android's key codes, in the web's order of buttons.
        const KEYS: [u32; 17] = [96, 97, 99, 100, 102, 103, 104, 105, 109, 108, 106, 107, 19, 20, 21, 22, 110];
        let Some(button) = KEYS.iter().position(|key| *key == code) else { return false };
        self.console.keys[button] = f32::from(u8::from(down));
        true
    }

    /// Hands the console and its games to the painter, after the set.
    pub(super) fn hand_over_console(&mut self, painter: &mut Painter, (device, queue): (&wgpu::Device, &wgpu::Queue)) {
        let made = self.console.stand.take_made();
        if self.console.stand.model().is_none() {
            if let Some((.., before, generation)) = self.console.given.take() {
                let sets = painter.sets(device, queue);
                if sets.generation() == generation {
                    sets.truncate(before);
                }
            }
            return;
        }
        let light = painter.is_light();
        if let Some(made) = made {
            let sets = painter.sets(device, queue);
            let before = match self.console.given.take() {
                Some((.., before, generation)) if sets.generation() == generation => {
                    sets.truncate(before);
                    before
                }
                _ => sets.count(),
            };
            let console = sets.put(device, queue, &made.console, light);
            let games = made.games.as_ref().map(|games| sets.put(device, queue, games, light));
            self.console.given = Some((console, games, before, sets.generation()));
        }
        let Some((console, games, _, generation)) = self.console.given else { return };
        if painter.sets(device, queue).generation() != generation {
            // Another television was stood there, and took the card's sets with it.
            self.console.given = None;
            self.console.stand.again();
            return;
        }
        let Some(play) = &self.console.stand.play else { return };
        if self.behind == crate::render::Behind::Dark {
            return;
        }
        let place = self.console_spot();
        let standing = standing(play, console, games, place.matrix());
        painter.stand_more(standing, place.at + Vec3::Y * 0.5);
    }
}

fn standing(play: &Play, console: usize, games: Option<usize>, place: Mat4) -> Vec<Standing> {
    let table = Standing {
        set: console,
        place,
        remote: false,
        level: 0,
        moved: play.moved(),
        picture: None,
        shine: Vec3::ZERO,
        on: 0.0,
        film: 0.0,
        snow: 0.0,
        bars: 0.0,
        open: 1.0,
        dot: 0.0,
        grey: 0.0,
        levels: Vec2::ZERO,
        channel: None,
        dip: None,
        shade: 1.0,
    };
    let rack = games.map(|set| {
        let poses: Vec<(Vec3, Quat)> = play.games.iter().map(|game| (game.pos, game.turn)).collect();
        Standing { set, moved: media::moved(&poses), shade: 0.0, ..table.clone() }
    });
    std::iter::once(table).chain(rack).collect()
}
