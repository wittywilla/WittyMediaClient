//! The television in the room (`tv/`) as the hands and the app have it. What its controls and its remote do goes to the
//! app's own live TV, the same as the cable box's keys: nothing of changing channels is done here.

use glam::{Vec2, Vec3};
use witty_client::Run;
use witty_shell::hosted::Held as Keys;
use witty_shell::{App as _, Key, NamedKey};

use super::{Hold, Stage};
use crate::around::Walls;
use crate::board::Kit;
use crate::cinema;
use crate::hands::Edge;
use crate::render::{Behind, Glow, Held, Painter};
use crate::rooms::Kind;
use crate::sets;
use crate::space::{Pose, WHOLE};
use crate::tv::{self, Aim, Came, Deed, Knob, Real, Tv};

/// What an empty set says.
const HOW: &str = "Pick something in the window, then press Cast to TV";
/// How long the grip of the hand that has the remote is held to put it down, in seconds: a controller's, and a bare hand's,
/// which is half closed as it rests.
const PUT_DOWN: (f32, f32) = (0.3, 0.8);
/// How far to the left the app's window stands while the set is out, in radians: the set stands to the right.
pub(super) const WINDOW_ASIDE: f32 = 0.6;

/// OpenXR's numbers of a hand's joints.
const THUMB_TIP: usize = 5;
const FINGER_FOOT: usize = 7;
const FINGER_TIP: usize = 10;

#[derive(Default)]
pub(super) struct Telly {
    pub(super) set: Tv,
    /// The light of its picture, as the flash guard lets it through.
    walls: Option<Walls>,
    /// What each hand points at on it.
    pub(super) aim: [Option<Aim>; 2],
    /// What the tone knob was last told, and of what that was playing.
    tone: (f32, Option<String>),
    /// The channel whose number was shown last.
    channel: Option<String>,
    /// It stood there in the last frame.
    pub(super) stood: bool,
    /// The real floor's height in the headset's own space.
    floor: Option<f32>,
    /// The hand that took the remote, when that isn't the one which usually has it.
    pub(super) holder: Option<usize>,
    /// For how long the hand with the remote has been closed at nothing.
    closed: Option<f32>,
    /// Two hands that pull it: how far apart they were, and how large it was.
    spread: Option<(f32, f32)>,
}

impl Stage {
    /// How high the floor of the real room is, in the headset's own space.
    pub fn set_floor(&mut self, height: f32) {
        self.telly.floor = height.is_finite().then_some(height);
    }

    /// How high something in the headset's own space is over the real floor.
    pub(super) fn over_floor(&self, height: f32) -> Option<f32> {
        self.telly.floor.map(|floor| height - floor)
    }

    /// Where the drawn room's origin is, as the person sits. The real room is measured from the seat itself.
    pub(super) fn room_pose(&self) -> Pose {
        if self.behind == Behind::Real { Pose::IDENTITY } else { cinema::room(&self.prefs) }
    }

    fn tv_room(&self) -> tv::Room {
        let head = self.base().point(self.head.at);
        let floor = self.telly.floor.map_or(0.0, |y| self.base().inverse().point(Vec3::new(head.x, y, head.z)).y);
        let own = |at: usize| self.hands[at].own.filter(|_| self.hands[at].held.is_some());
        let lies = |at: usize| match &self.hands[at].held {
            // Between the thumb and the first finger, and out before them.
            Some(Held::Hand { joints }) => {
                let ray = own(at)?;
                let grip = joints[THUMB_TIP].0.midpoint(joints[FINGER_FOOT].0);
                Some(Pose::new(grip + ray.ahead() * 0.045, ray.turn * tv::held_so()))
            }
            _ => own(at).map(|ray| tv::in_hand(&ray)),
        };
        let tip = |at: usize| match &self.hands[at].held {
            Some(Held::Hand { joints }) => Some(joints[FINGER_TIP].0),
            Some(Held::Controller { .. }) => own(at).map(|ray| ray.at),
            _ => None,
        };
        tv::Room {
            behind: self.behind,
            origin: self.room_pose(),
            floor,
            hands: [lies(0), lies(1)],
            tips: [tip(0), tip(1)],
            holder: self.remote_hand(),
        }
    }

    /// Which hand has the set's remote, when one does: the one that doesn't point, unless the other took it.
    fn remote_hand(&self) -> usize {
        self.telly.holder.unwrap_or(usize::from(self.prefs.left_handed))
    }

    /// The set is on, and nothing of the headset's own is in front: the controller's buttons are its cable box's.
    pub(super) fn tv_controls(&self) -> bool {
        let set = &self.telly.set;
        set.is_on() && set.is_here() && !self.menu_open && !self.hint && self.typing.is_none()
    }

    /// This hand's buttons are the cable box's: it points at the set. Everywhere else they stay the app's.
    pub(super) fn tv_cable(&self, at: usize) -> bool {
        self.tv_controls() && self.telly.aim[at].is_some()
    }

    /// X is the box's info key: the left hand points at the glass, with a channel on.
    pub(super) fn tv_info(&self) -> bool {
        self.tv_cable(0) && self.tv_channel() && self.telly.aim[0].is_some_and(|aim| aim.target.deed == Deed::Ok)
    }

    /// A film is what is cast.
    pub(super) fn tv_film(&self) -> bool {
        self.now.as_ref().is_some_and(|(_, now)| now.casting && now.film.is_some())
    }

    /// A channel is on, and not a film: only then the cable box has keys to press.
    pub(super) fn tv_channel(&self) -> bool {
        self.now.as_ref().is_some_and(|(_, now)| now.film.is_none() && now.channel.is_some())
    }

    pub(super) fn tv_step(&mut self, dt: f32) {
        let stands = self.tv_out();
        if stands != self.telly.stood {
            self.telly.stood = stands;
            self.hosted.app_mut().set_television(stands);
            // The window makes room for it, and takes its place again after.
            (self.spot.turn, self.changed) = (if stands { WINDOW_ASIDE } else { 0.0 }, true);
            self.tv_power(stands);
        }
        // Where nobody has put it yet, it comes to stand before the person: ahead of where the window was centred, so
        // that the two are beside each other wherever the head is turned.
        if stands && self.base.is_some() {
            let room = self.tv_room();
            let back = room.origin.inverse();
            let at = back.point(self.base().point(self.head.at));
            let ahead = back.turn * (self.base().turn * Vec3::NEG_Z);
            if self.prefs.tv.welcome(self.behind, at, (-ahead.x).atan2(-ahead.z)) {
                self.menu.prefs = self.prefs.clone();
            }
        }
        let casting = self.casting();
        let channel = self.now.as_ref().and_then(|(_, now)| now.channel.as_ref());
        let film = self.now.as_ref().and_then(|(_, now)| now.film.as_ref());
        let started = casting && self.cast_started();
        if stands && self.telly.set.is_on() && self.console_runs() {
            if let Some(words) = self.console_words() {
                self.telly.set.say(words);
            }
        } else if stands && self.telly.set.is_on() {
            match channel.filter(|_| casting && film.is_none()) {
                Some(channel) => {
                    if !channel.number.is_empty() && self.telly.channel.as_ref() != Some(&channel.key) {
                        self.telly.set.show_number(&channel.number);
                        self.telly.channel = Some(channel.key.clone());
                    }
                    if let Some(trouble) = channel.trouble {
                        self.telly.set.say(trouble.into());
                    } else if !channel.typed.is_empty() {
                        self.telly.set.say(channel.typed.clone());
                    }
                }
                None if casting && film.is_none() && !self.telly.set.has_stand_in() => {
                    if let Some(why) = self.hosted.app().live_missing() {
                        self.telly.set.say(why.into());
                    }
                }
                None if !casting && !self.telly.set.has_stand_in() => {
                    let words = self.console_words();
                    self.telly.set.hint(words.as_deref().unwrap_or(HOW));
                }
                None => {}
            }
        }
        // The tone knob works on what is cast, for as long as the set plays it.
        let tone = if casting && stands && self.telly.set.is_on() { self.telly.set.knob(Knob::Tone) } else { 0.0 };
        let heard = channel.map(|channel| channel.key.clone()).or_else(|| film.map(|film| film.title.clone()));
        if (tone != 0.0 || self.telly.tone.0 != 0.0) && (tone, &heard) != (self.telly.tone.0, &self.telly.tone.1) {
            self.telly.tone = (tone, heard);
            self.hosted.app_mut().cast_tone(tone);
        }
        let picture = started || self.console_plays() || self.telly.set.says() || self.telly.set.has_stand_in();
        // In the theatre it is put away, and is still the person's choice for the rooms that take one.
        let mut choice = tv::Choice { stands, ..self.prefs.tv.clone() };
        if self.console_runs() {
            // The console's cable, not the aerial.
            choice.reception = tv::Reception::Clean;
        }
        let number = casting.then(|| self.now.as_ref()?.1.channel.as_ref()?.number.parse::<f32>().ok()).flatten();
        let real = Real { loud: self.hosted.app().loudness() as f32, channel: number };
        self.telly.set.step(&choice, &real, picture, self.prefs.calm, dt);
        let room = self.tv_room();
        self.telly.set.follow(&choice, &room, dt);
        if self.telly.set.take_landed() {
            self.hosted.app().play_short(sets::sound::RATE, tv::knock);
        }
    }

    /// The hand that has the remote is closed at nothing, for a moment: that puts it down. `bare`: a hand with no controller.
    pub(super) fn tv_closed(&mut self, at: usize, edge: Option<Edge>, bare: bool, dt: f32, out: &mut super::Out) {
        if !self.holds_remote(at) {
            return;
        }
        let nothing = self.hands[at].hold.is_none() && self.hands[at].on.is_none() && self.telly.aim[at].is_none();
        match edge {
            Some(Edge::Down) if nothing && !self.menu_open && !self.hint => self.telly.closed = Some(0.0),
            Some(_) => self.telly.closed = None,
            None => {}
        }
        let Some(closed) = &mut self.telly.closed else { return };
        *closed += dt;
        if *closed < if bare { PUT_DOWN.1 } else { PUT_DOWN.0 } {
            return;
        }
        self.telly.closed = None;
        let room = self.tv_room();
        let Some(rest) = self.telly.set.put_down(&self.prefs.tv, &room) else { return };
        (self.prefs.tv.remote, self.prefs.tv.rest) = (false, Some(rest));
        out.buzz[at] = out.buzz[at].max(0.35);
        self.keep_tv();
    }

    /// A hand takes the remote: from where it lies, or out of the other one.
    fn tv_take(&mut self, at: usize) {
        self.telly.holder = Some(at);
        self.prefs.tv.remote = true;
        self.keep_tv();
    }

    fn keep_tv(&mut self) {
        self.prefs.save(self.folder.as_deref());
        self.menu.prefs = self.prefs.clone();
    }

    /// Fingertips and controllers' fronts on the keys: they press without a pinch, and let go as they leave.
    pub(super) fn tv_poke(&mut self, at: usize, out: &mut super::Out) {
        if self.menu_open || self.hint || !self.telly.stood {
            return;
        }
        let room = self.tv_room();
        if self.telly.set.is_unpoked(at, &self.prefs.tv, &room) {
            return self.tv_release(at, out);
        }
        if self.hands[at].hold.is_some() || self.console_plays() {
            return;
        }
        if let Some(aim) = self.telly.set.poke(at, &self.prefs.tv, &room) {
            self.telly.aim[at] = Some(aim);
            self.tv_press(at, false, out);
        }
    }

    pub(super) fn telly_floor(&self, spot: &tv::Spot) -> f32 {
        self.tv_room().floor_at(spot)
    }

    /// The set is wanted, and stands where one can: not in the theatre, nor while it still shows behind the person.
    fn tv_out(&self) -> bool {
        self.prefs.tv.stands && self.prefs.takes_tv() && self.behind != Behind::Room(Kind::Theatre)
    }

    /// The app has put something on the set.
    pub(super) fn casting(&self) -> bool {
        self.now.as_ref().is_some_and(|(_, now)| now.casting)
    }

    /// What is cast has a picture.
    fn cast_started(&self) -> bool {
        let Some((_, now)) = &self.now else { return false };
        match &now.film {
            Some(film) => film.run != Run::Loading,
            None => now.channel.as_ref().is_some_and(|channel| channel.started),
        }
    }

    /// WittyPlay's world on the app's window with made-up games, only for pictures drawn without a server.
    pub(crate) fn show_demo_world(&mut self, home: &str, consoles: &str) {
        self.hosted.app_mut().show_demo_world(home, consoles);
        self.hosted.refresh();
    }

    /// A frame and a channel's number on the set as though one played: only for pictures drawn without a headset.
    pub(crate) fn tv_stand_in(&mut self, wide: u32, high: u32, rgba: Vec<u8>, number: &str) {
        self.telly.set.stand_in(wide, high, rgba);
        self.telly.set.show_number(number);
    }

    /// A title page on the app's window, with something on the set if `cast` names it: only for pictures drawn without a
    /// headset or a server.
    pub(crate) fn show_demo_page(&mut self, document: &str, cast: Option<&str>) {
        self.hosted.app_mut().show_demo_page(document, cast);
        self.hosted.refresh();
    }

    fn tv_power(&mut self, on: bool) {
        self.telly.set.switch(on);
        let era = self.prefs.tv.era;
        let app = self.hosted.app_mut();
        // As loud as what plays, and not at all while that is muted.
        if on {
            app.play_short(sets::sound::RATE, move || sets::sound::on(era));
        } else {
            app.play_short(sets::sound::RATE, move || sets::sound::off(era));
            if app.casting() {
                app.stop_casting();
                self.hosted.refresh();
            }
            self.telly.channel = None;
        }
    }

    /// This hand is the one the set's remote is in.
    pub(super) fn holds_remote(&self, at: usize) -> bool {
        let tv = &self.prefs.tv;
        self.telly.stood && tv.remote && at == self.remote_hand() && self.telly.set.is_here()
    }

    /// What a hand means on the set or its remote, if nothing of the app is nearer.
    pub(super) fn tv_aim(&self, at: usize) -> Option<Aim> {
        if self.menu_open || self.hint {
            return None;
        }
        let hand = &self.hands[at];
        let ray = hand.ray?;
        let room = self.tv_room();
        let aim = self.telly.set.aim(at, &ray, &self.prefs.tv, &room, hand.on.map(|(_, met)| met.far));
        // While a game plays the hands are its controller: only the power switch is still the set's.
        aim.filter(|aim| !self.console_plays() || aim.target.deed == Deed::Power)
    }

    pub(super) fn tv_press(&mut self, at: usize, squeezed: bool, out: &mut super::Out) {
        let (Some(ray), Some(aim)) = (self.hands[at].ray, self.telly.aim[at]) else { return };
        let room = self.tv_room();
        let came = self.telly.set.press(at, &ray, &aim, squeezed, (&self.prefs.tv, &room));
        if self.telly.set.holds(at) {
            self.hands[at].hold = Some(Hold::Tv);
        }
        self.tv_came(at, came, out);
    }

    pub(super) fn tv_held(&mut self, at: usize, stick: Vec2, bare: bool, dt: f32, out: &mut super::Out) {
        let Some(ray) = self.hands[at].ray else { return };
        let room = self.tv_room();
        let came = self.telly.set.held(at, &ray, stick, bare, (&mut self.prefs.tv, &room), dt);
        self.tv_came(at, came, out);
    }

    pub(super) fn tv_release(&mut self, at: usize, out: &mut super::Out) {
        self.hands[at].hold = None;
        let came = self.telly.set.release(at);
        self.tv_came(at, came, out);
    }

    /// Two hands that both carry the set pull it larger or smaller.
    pub(super) fn tv_pull(&mut self) {
        let ends = [self.hands[0].own, self.hands[1].own];
        let (true, [Some(left), Some(right)]) = (self.telly.set.is_pulled(), ends) else {
            self.telly.spread = None;
            return;
        };
        let apart = left.at.distance(right.at).max(0.05);
        let (from, size) = *self.telly.spread.get_or_insert((apart, self.prefs.tv.size));
        self.prefs.tv.size = (size * apart / from).clamp(tv::SIZES.0, tv::SIZES.1);
    }

    fn tv_came(&mut self, at: usize, came: Came, out: &mut super::Out) {
        out.buzz[at] = out.buzz[at].max(came.buzz);
        if came.moved {
            self.keep_tv();
        }
        match came.deed {
            Some(Deed::Remote) => self.tv_take(at),
            Some(deed) => self.tv_deed(deed),
            None => {}
        }
    }

    /// The set has been made and handed to the painter.
    pub(crate) fn tv_ready(&self) -> bool {
        self.telly.set.is_here()
    }

    #[cfg(test)]
    pub(crate) fn tv_is_on(&self) -> bool {
        self.telly.set.is_on()
    }

    /// How far along the ray of the hand that has the remote the remote's own end is.
    pub(super) fn tv_ray_out(&self, ray: Option<Pose>) -> f32 {
        let end = self.telly.set.remote_end(&self.prefs.tv, &self.tv_room());
        ray.zip(end).map_or(0.0, |(ray, end)| (end - ray.at).dot(ray.ahead()).clamp(0.0, 0.4))
    }

    /// Where the remote is, as the person sits, and where on it a key is: only for pictures and tests without a headset.
    pub(crate) fn tv_remote(&self) -> Option<Pose> {
        self.telly.set.remote_pose(&self.prefs.tv, &self.tv_room())
    }

    /// Where the first control or key is that does this, as the person sits: only for pictures and tests.
    pub(crate) fn tv_find(&self, deed: Deed, remote: bool) -> Option<Vec3> {
        self.telly.set.find(deed, remote, &self.prefs.tv, &self.tv_room())
    }

    /// Turns a knob of the set or presses a key of its remote, only for pictures drawn without a headset.
    pub(crate) fn tv_work(&mut self, deed: Deed) {
        self.tv_deed(deed);
    }

    pub(super) fn tv_deed(&mut self, deed: Deed) {
        let on = self.telly.set.is_on();
        match deed {
            // It comes on quietly, and each press after is louder, until the last one turns it off.
            Deed::VolumeOn if !on => {
                self.tv_power(true);
                let loud = self.hosted.app().loudness();
                self.hosted.app_mut().turn_volume(0.34 - loud);
            }
            Deed::Input => self.tv_input(),
            Deed::Power => self.tv_power(!on),
            Deed::Body => self.hosted.app().play_short(sets::sound::RATE, tv::thump),
            // Worked inside the set itself.
            Deed::Colour | Deed::Flap | Deed::Rod(_) | Deed::Remote => {}
            Deed::Ok if !on => self.tv_power(true),
            _ if !on => {}
            Deed::VolumeOn => {
                let now = self.hosted.app().loudness();
                if now > 0.99 {
                    self.tv_power(false);
                } else {
                    let now = self.hosted.app_mut().turn_volume(0.34);
                    self.telly.set.say(format!("Volume {}%", (now * 100.0).round()));
                }
            }
            Deed::Knob(knob, by) => {
                let words = self.telly.set.turn_knob(knob, by);
                self.telly.set.say(words);
            }
            Deed::Channel(by) => self.hosted.app_mut().cast_channel(i64::from(by)),
            Deed::Volume(by) => {
                let now = self.hosted.app_mut().turn_volume(f64::from(by) * 0.05);
                self.telly.set.say(format!("Volume {}%", (now * 100.0).round()));
            }
            Deed::Mute => {
                let off = self.hosted.app_mut().cast_hush();
                self.telly.set.say(if off { "Mute" } else { "Sound on" }.into());
            }
            Deed::Last => self.hosted.app_mut().cast_channel(0),
            Deed::Digit(digit) => self.tv_box(Key::Char(digit)),
            Deed::Info => self.tv_box(Key::Char('i')),
            Deed::Guide => self.tv_box(Key::Char('g')),
            Deed::Recent => self.tv_box(Key::Char('h')),
            Deed::Options => self.tv_box(Key::Char('o')),
            // On a film, OK is its play and pause.
            Deed::Ok if self.tv_film() => {
                self.hosted.app_mut().cast_play_pause();
            }
            Deed::Ok => self.tv_box(Key::Named(NamedKey::Enter)),
            // And its wheel goes back and on in it.
            Deed::Move(way @ (witty_scene::Direction::Left | witty_scene::Direction::Right)) if self.tv_film() => {
                let on = way == witty_scene::Direction::Right;
                self.hosted.app_mut().cast_skip(if on { 30.0 } else { -10.0 });
                self.telly.set.say(if on { "30 seconds on" } else { "10 seconds back" }.into());
            }
            Deed::Move(way) => self.tv_box(Key::Named(match way {
                witty_scene::Direction::Up => NamedKey::ArrowUp,
                witty_scene::Direction::Down => NamedKey::ArrowDown,
                witty_scene::Direction::Left => NamedKey::ArrowLeft,
                witty_scene::Direction::Right => NamedKey::ArrowRight,
                witty_scene::Direction::Next | witty_scene::Direction::Previous => NamedKey::Tab,
            })),
            // Off what is on, a step at a time; never out of the app.
            Deed::Back if self.tv_channel() => self.back(),
            Deed::Back if self.casting() => self.hosted.app_mut().stop_casting(),
            Deed::Back => {}
        }
        // What the remote did shows on the window too.
        self.hosted.refresh();
    }

    /// Between the channels and the console's game, which keeps its place. The set has to be on.
    fn tv_input(&mut self) {
        if !self.telly.set.is_on() {
            self.tv_power(true);
        }
        let words = if self.console_runs() {
            self.console_leave();
            "Input: TV"
        } else if self.console_resume() {
            "Input: console"
        } else {
            "Input: TV. No game is in a console."
        };
        self.telly.set.say(words.into());
    }

    /// A key of the cable box, with the channel on the app's screen to take it. With no channel on there is no box: whatever
    /// the app's page has in focus, a field for an address too, never gets the key.
    pub(super) fn tv_box(&mut self, key: Key) {
        if !self.tv_channel() {
            return self.tv_begin();
        }
        self.hosted.app_mut().show_live();
        let typed = match key {
            Key::Char(letter) => Some(letter.to_string()),
            _ => None,
        };
        self.hosted.key(key, typed.as_deref(), false, Keys::default());
        self.hosted.let_go();
    }

    /// A key of the box while there is no channel: it puts live TV on, or the glass says why there is none.
    fn tv_begin(&mut self) {
        if self.tv_film() {
            return self.telly.set.say("That key is for channels".into());
        }
        match self.hosted.app().live_missing() {
            Some(why) => self.telly.set.say(why.into()),
            None => self.hosted.app_mut().cast_channel(1),
        }
    }

    /// Draws the picture for the glass, the light it throws, and the name of what a hand points at.
    pub(super) fn draw_tv(&mut self, kit: &mut Kit<'_>, dt: f32) -> Result<(), String> {
        if !self.telly.stood && self.telly.walls.is_none() {
            return Ok(());
        }
        let mut fresh = None;
        if self.telly.set.wants_picture() {
            // Only what was cast is the set's picture.
            let started = self.casting() && self.cast_started();
            let now = self.now.as_ref().map(|(_, now)| now).filter(|_| started);
            let captions = now.and_then(|now| match &now.film {
                Some(film) => Some(film.captions.clone()),
                None => now.channel.as_ref().map(|channel| channel.captions.clone()),
            });
            let captions = captions.unwrap_or_default();
            let video = if self.console_plays() {
                // All of the game, in its own shape.
                self.hosted.app().game_picture().map(|mut video| {
                    video.placement.fit = witty_paint::Fit::Contain;
                    video
                })
            } else {
                self.hosted.app_mut().sources().1.filter(|_| started)
            };
            fresh = self.telly.set.draw(kit, &mut self.text, video, &captions)?;
        }
        let lit = self.telly.set.is_lit();
        let walls = self.telly.walls.get_or_insert_with(|| Walls::new(kit.device));
        let picture = fresh.as_ref().map(|view| (view, WHOLE));
        walls.step(kit.device, kit.queue, kit.encoder, lit.then_some(picture), dt);
        if self.telly.stood {
            let room = self.tv_room();
            let main = self.leads;
            let aim = self.telly.aim[main].or(self.telly.aim[1 - main]);
            let rays = [self.hands[0].ray, self.hands[1].ray];
            let large = self.comfort.text_scale;
            self.telly.set.draw_tag(kit, &mut self.text, (aim.as_ref(), &rays), &self.prefs.tv, &room, large)?;
        }
        Ok(())
    }

    pub(super) fn tv_sent(&mut self) {
        self.telly.set.sent();
        if let Some(walls) = &mut self.telly.walls {
            walls.sent();
        }
    }

    /// The light the set's picture throws on the room, while no film does.
    pub(super) fn tv_glow(&self) -> Option<Glow> {
        let lit = self.telly.set.is_lit() && !self.cinema && self.prefs.glow;
        let walls = self.telly.walls.as_ref().filter(|_| lit)?;
        Some(walls.glow(self.telly.set.shown().on))
    }

    /// Hands the set to the painter: once a frame, before the room is drawn.
    pub fn hand_over(&mut self, painter: &mut Painter, device: &wgpu::Device, queue: &wgpu::Queue) {
        let room = self.tv_room();
        let average = self
            .telly
            .walls
            .as_ref()
            .map_or(Vec3::ZERO, |walls| walls.glow(1.0).parts.iter().flatten().copied().sum::<Vec3>() / 6.0);
        let head = (self.head.at, self.lamps, average);
        let choice = tv::Choice { stands: self.telly.stood, ..self.prefs.tv.clone() };
        self.telly.set.hand_over(painter, (device, queue), (&choice, &room), head);
        let lamp = self.telly.set.screen(&self.prefs.tv, &room).filter(|_| self.telly.set.is_lit() && self.prefs.glow);
        painter.throw(lamp);
        self.hand_over_console(painter, (device, queue));
    }

    /// How far along a hand's ray the set is, where it points at it.
    pub(super) fn tv_far(&self, at: usize) -> Option<f32> {
        self.telly.aim[at].map(|aim| aim.far)
    }
}
