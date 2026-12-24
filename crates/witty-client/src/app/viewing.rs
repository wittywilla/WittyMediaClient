//! The video controls, in the client: what the settings sheet's More tab does, the keys of the player, skipping, the
//! content filters, the quality of the picture, and the small player in the corner. What each of them decides is in
//! `crate::video`, which looks at no clock and draws nothing; this is the part that puts it to the engine and the server.

use witty_shell::Key;

use super::*;
use crate::engine::{self, DiscKey, Features, Snapshot};
use crate::screens::Look;
use crate::video::pages::{self, Body, Ctx, Page as More, Pick as Chosen};
use crate::video::quality::Move;
use crate::video::shortcuts::{self, Command};
use crate::video::viewing as seen;
use crate::video::{self, Request};

/// What a playing asked for again is to come back as: its quality, and the corner it was in.
pub(super) struct Replay {
    pub(super) item: String,
    pub(super) want: Request,
    pub(super) corner: bool,
    /// What to say once it comes, when it was asked for by itself.
    pub(super) note: Option<String>,
}

/// What the engine says now: the place as this client last read it, with what is loaded and how often it waited.
pub(super) fn snapshot_of(film: &Film, player: Option<&dyn Engine>) -> Snapshot {
    let engine = player.map(Engine::snapshot).unwrap_or_default();
    Snapshot {
        position: film.status.position,
        duration: film.status.duration.or(film.duration),
        state: film.status.state,
        speed: film.speed,
        ..engine
    }
}

/// The lines of the More tab's page.
pub(super) fn more_rows(
    film: &Film,
    kept: &seen::Kept,
    player: Option<&dyn Engine>,
    sleep: video::sleep::Sleep,
) -> Vec<Row> {
    let features = player.map(Engine::features).unwrap_or_default();
    // Only the page that shows them asks the engine.
    let (snapshot, stats) = if film.view.page == pages::Page::Info {
        (snapshot_of(film, player), player.and_then(Engine::stats))
    } else {
        (snapshot_of(film, None), None)
    };
    let ctx = Ctx {
        kept,
        item: &film.item,
        session: &film.view,
        snapshot: &snapshot,
        features,
        stats: stats.as_ref(),
        sleep,
        now: Instant::now(),
    };
    let mut lines = pages::lines(film.view.page, &ctx);
    if film.view.page == pages::Page::Info {
        // What this is, under the way back: the title, and the show, episode or year under it.
        let named = pages::Line::title(&film.title, film.subtitle.as_deref());
        lines.insert(lines.len().min(1), named);
    }
    lines
        .into_iter()
        .map(|line| {
            let (look, chosen) = match line.kind {
                Body::Radio(on) => (Look::Radio, on),
                Body::Switch(on) => (Look::Switch, on),
                Body::Link => (Look::Link, false),
                Body::Text => (Look::Text, false),
                Body::Field => (Look::Field, false),
            };
            Row { label: line.label, chosen, works: line.kind != Body::Text, look, detail: line.detail, picture: line.picture }
        })
        .collect()
}

impl Client {
    /// What the engine can do beyond playing.
    pub(super) fn engine_features(&mut self) -> Features {
        self.player.as_ref().map(|player| player.features()).unwrap_or_default()
    }

    /// A line of the More tab was pressed.
    pub(super) fn choose_more(&mut self, at: usize, ask: &mut Ask) {
        let features = self.engine_features();
        let Some(film) = &mut self.film else { return };
        let snapshot = snapshot_of(film, None);
        let picked = {
            let ctx = Ctx {
                kept: &self.viewing,
                item: &film.item,
                session: &film.view,
                snapshot: &snapshot,
                features,
                stats: None,
                sleep: self.playing.sleep,
                now: Instant::now(),
            };
            pages::lines(film.view.page, &ctx).into_iter().nth(at)
        };
        let Some(pages::Line { label, pick: Some(pick), .. }) = picked else { return };
        let (scope, item) = (film.view.scope, film.item.clone());
        let (mut changed, mut seek, mut said) = (false, None, Some(label));
        match pick {
            Chosen::Open(page) => {
                film.view.page = page;
                film.view.find.clear();
                if let Some(sheet) = &mut film.sheet {
                    (sheet.scrolled, sheet.fresh) = (None, true);
                }
                said = Some(page.label().to_owned());
            }
            Chosen::Scope(scope) => film.view.scope = scope,
            Chosen::Change(change) => {
                self.viewing.change(scope, &item, change);
                changed = true;
            }
            Chosen::Skip(kind, skip) => {
                self.viewing.skips.set(kind, skip);
                changed = true;
            }
            Chosen::Filters(on) => {
                self.viewing.filters.on = on;
                said = Some(if on { "Filters on" } else { "Filters off" }.to_owned());
                changed = true;
            }
            Chosen::FilterFrom(from) => {
                self.viewing.filters.from = from;
                changed = true;
            }
            Chosen::FilterForce(force) => {
                self.viewing.filters.force = force;
                changed = true;
            }
            Chosen::FilterCategory(category) => {
                if !self.viewing.filters.except.remove(&category) {
                    self.viewing.filters.except.insert(category);
                }
                changed = true;
            }
            Chosen::AutoDrop(on) => {
                self.viewing.auto_drop = on;
                changed = true;
            }
            Chosen::CornerOnBack(on) => {
                self.viewing.corner_on_back = on;
                changed = true;
            }
            Chosen::Seek(to) => seek = Some(to),
            Chosen::Elsewhere => {
                film.sheet = None;
                let now = self.handed();
                return self.open_remote(now);
            }
            Chosen::Party => {
                film.sheet = None;
                return self.open_party();
            }
            Chosen::Do(command) => {
                self.player_command(command, ask);
                return;
            }
            Chosen::ForgetTitle => {
                self.viewing.forget(&item);
                changed = true;
            }
            other => return self.choose_playing(other, ask),
        }
        if changed {
            self.viewing_changed(ask);
        }
        if let Some(to) = seek {
            self.seek_seconds(to);
        }
        if let Some(words) = said {
            ask.announce(words);
        }
    }

    /// Something that is kept about how to watch changed: keep it, and put it to what plays.
    pub(super) fn viewing_changed(&mut self, ask: &mut Ask) {
        if let Some(folder) = &self.folder {
            seen::save(folder, &self.viewing);
        }
        self.apply_picture();
        if let Some(film) = &mut self.film {
            let picture = self.viewing.of(&film.item);
            film.view.stay = picture.stay();
            if let Some(wanted) = film.view.replay(picture, &self.viewing) {
                film.view.guard.choose(picture.quality, film.status.position);
                self.replay(wanted, ask);
            }
        }
        self.viewing_tick(Instant::now());
    }

    /// One of the equaliser's own buttons was pressed.
    pub(super) fn equalizer_action(&mut self, name: &str, ask: &mut Ask) {
        use screens::equalizer::Press;
        let Some(press) = screens::equalizer::pressed(name) else { return };
        let kept = &mut self.viewing.equalizer;
        let said = match press {
            Press::Back => return self.open_page(More::Menu),
            Press::Switch => {
                kept.on = !kept.on;
                if kept.on { "Equalizer on" } else { "Equalizer off" }.to_owned()
            }
            Press::Preset(at) => {
                kept.preset(at);
                kept.preset_name().to_owned()
            }
            Press::Band(at, by) => {
                kept.band(at, by);
                kept.band_words(at)
            }
            Press::Preamp(by) => {
                kept.turn(by);
                kept.preamp_words()
            }
        };
        if let Some(folder) = &self.folder {
            seen::save(folder, &self.viewing);
        }
        self.apply_equalizer();
        ask.announce(said);
    }

    /// Puts the kept equaliser on what plays, if it is a film.
    pub(super) fn apply_equalizer(&mut self) {
        let (Some(film), Some(player)) = (&self.film, &mut self.player) else { return };
        if !film.audio_only {
            player.set_equalizer(self.viewing.equalizer.wanted());
        }
    }

    /// Tells the engine how the picture and the subtitles are to look, when that isn't what it was last told.
    pub(super) fn apply_picture(&mut self) {
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        if film.audio_only {
            return;
        }
        let mine = self.viewing.of(&film.item);
        if let Some(sent) = film.view.picture_to_send(mine) {
            let engine = player.as_mut();
            engine.set_picture(engine::Picture { fit: sent.fit, zoom: sent.zoom, aspect: sent.aspect });
            engine.set_subtitle_look(sent.look);
            engine.set_three_d(sent.three_d);
        }
    }

    /// Asks the server for the title again, at the place it has got to: another quality, or one eye of a 3D picture.
    /// What plays goes on until the new playing comes.
    fn replay(&mut self, want: Request, ask: &mut Ask) {
        let (Some(film), Some(api)) = (&mut self.film, self.api.clone()) else { return };
        if film.audio_only || film.local.is_some() {
            return;
        }
        // What stopped has no place of its own any more: it goes on from where it was last seen.
        let place = if film.view.trouble.is_some() { film.view.place } else { film.status.position };
        let at = (place * 1000.0) as i64;
        if let Some(trouble) = &mut film.view.trouble {
            trouble.trying = true;
            film.sheet = None;
        }
        let item = film.item.clone();
        let named = Named { title: film.title.clone(), subtitle: film.subtitle.clone(), picture: film.picture.clone() };
        film.view.asked = want;
        self.replaying = Some(Replay { item: item.clone(), want, corner: film.view.corner, note: None });
        ask.announce("Asking the server again…");
        self.work.start(move || {
            let playback = api.play(&item, true, want, Some(at)).map(|playback| (playback, named));
            Done::Replayed(item, playback)
        });
    }

    /// Asks again by itself, and says why once the new playing comes.
    pub(super) fn replay_saying(&mut self, want: Request, words: String) {
        let mut quiet = Ask::default();
        self.replay(want, &mut quiet);
        if let Some(replay) = &mut self.replaying {
            replay.note = Some(words);
        }
    }

    /// Whether Escape is to shrink the film instead of closing it: a keyboard is in hand, and it isn't a television.
    pub(super) fn escapes_to_corner(&self) -> bool {
        let film = self.film.as_ref().is_some_and(|film| {
            !film.audio_only && film.view.over.is_none() && film.view.trouble.is_none() && !film.view.remote
        });
        film && !self.tv && self.television.hand == witty_shell::Hand::Keyboard
    }

    /// Near the end of a film with nothing after it, asks what else there is to watch, and says when to look if that is
    /// still to come.
    fn suggest(&mut self) -> Option<Duration> {
        let api = self.api.clone()?;
        let together = self.in_party();
        let film = self.film.as_mut()?;
        let all = film.status.duration.or(film.duration).filter(|all| *all > 120.0)?;
        if film.view.suggested || together || film.local.is_some() || film.next.is_some() || film.item.is_empty() {
            return None;
        }
        if self.queue.as_ref().is_some_and(|queue| queue::is_playing(queue, &film.item) && queue::steps(queue).next)
            || film.status.state != State::Playing
        {
            return None;
        }
        let left = all - film.status.position;
        if left > video::OFFER_BEFORE_END {
            return Some(Duration::from_secs_f64((left - video::OFFER_BEFORE_END) / film.speed.max(0.1) + 0.05));
        }
        film.view.suggested = true;
        let item = film.item.clone();
        self.work.start(move || {
            let after = api.after(&item);
            Done::Playing(playing::Got::Suggest(item, after))
        });
        None
    }

    /// The server answered the question asked again.
    pub(super) fn replayed(&mut self, item: String, result: Result<(Playback, Named), String>, ask: &mut Ask) {
        match result {
            Ok((playback, named)) => self.start(item, playback, named, false),
            Err(problem) => {
                self.replaying = None;
                if let Some(words) = self.api.as_ref().and_then(Api::episodes_used_up) {
                    self.stop_film();
                    return self.episodes_over(words);
                }
                if !self.not_replayed(&problem) {
                    ask.announce(problem);
                }
            }
        }
    }

    /// A new playing that was asked for again picks up where the one before it was: the size the guard is at, and the
    /// corner. Whether it stays in the corner.
    pub(super) fn resumed(&mut self) -> bool {
        let (Some(film), Some(replay)) = (&mut self.film, self.replaying.take()) else { return false };
        if replay.item != film.item {
            return false;
        }
        film.view.resume_at(replay.want, 0.0);
        film.view.corner = replay.corner;
        film.view.note = replay.note.map(|words| (words, Instant::now() + Duration::from_secs(8)));
        replay.corner
    }

    /// Looks at the film's place for what the title marks: the skip button, what the filters do, what plays next, and
    /// how the picture is doing. Sets when to look next.
    pub(super) fn viewing_tick(&mut self, now: Instant) {
        let features = self.engine_features();
        let together = self.in_party();
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        if film.audio_only {
            return;
        }
        let position = film.status.position;
        let playing = film.status.state == State::Playing;
        let looked = film.view.look(position, playing, &self.viewing, now);
        let mut wait = film.view.next_moment(position, film.speed, now, &self.viewing);
        // Where the credits begin, what plays next is offered, when the server says it goes on by itself.
        if let (Some(at), Up::Waiting, Some(next)) = (film.view.served.next_at, film.up, &film.next)
            && next.autoplay
            && playing
            && !together
        {
            if position >= at {
                let left = film.status.duration.or(film.duration).map_or(0.0, |all| (all - position).max(0.0));
                film.up = Up::Counting(now + Duration::from_secs_f64(left));
            } else {
                let soon = Duration::from_secs_f64(((at - position) / film.speed.max(0.1)).min(86_400.0) + 0.05);
                wait = Some(wait.map_or(soon, |wait| wait.min(soon)));
            }
        }
        let suggest = self.suggest();
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let wait = [wait, suggest].into_iter().flatten().min();
        film.view_at = wait.map(|wait| now + wait);
        let engine = player.as_mut();
        // In a watch party a scene is only skipped for everyone, but what a filter hides is hidden here all the same.
        if let Some(to) = if together { looked.filtered } else { looked.jump } {
            engine.seek(to);
            film.status.position = to;
            self.party.jumped(to);
        }
        if let Some(mute) = looked.mute {
            engine.mute(self.muted || film.hushed || mute);
        }
        // The picture kept stopping: a smaller one is asked for.
        if features.buffered && self.viewing.auto_drop && playing && engine.changed() {
            let stalls = engine.snapshot().stalls;
            if let Move::To(to) = film.view.guard.look(stalls, position) {
                let words = format!("The picture kept stopping. Now at {}.", to.words());
                let want = Request { quality: to, ..film.view.asked };
                self.replay_saying(want, words);
            }
        }
    }

    /// The skip button was pressed: it goes to the end of what is marked, and says how to undo that.
    fn skip_now(&mut self, ask: &mut Ask) {
        let Some(film) = &mut self.film else { return };
        let Some(prompt) = film.view.prompt.take() else { return };
        film.view.skipper.skipped(&prompt, film.status.position, Instant::now());
        ask.announce(film.view.skipper.undoing().map(|undo| undo.words.clone()).unwrap_or_default());
        self.seek_seconds(prompt.to);
        self.viewing_tick(Instant::now());
    }

    /// Goes back to where the film was before it skipped.
    fn undo_skip(&mut self) {
        let Some(from) = self.film.as_mut().and_then(|film| film.view.skipper.undo()) else { return };
        self.seek_seconds(from);
        self.viewing_tick(Instant::now());
    }

    /// Whether this was one of the video controls' own buttons, and done.
    pub(super) fn video_action(&mut self, name: &str, ask: &mut Ask) -> bool {
        match name {
            screens::SKIP => self.skip_now(ask),
            screens::SKIP_UNDO => self.undo_skip(),
            screens::MINI => self.keep_in_corner(),
            screens::REMOTE_OPEN => self.set_remote(true, ask),
            screens::REMOTE_CLOSE => self.set_remote(false, ask),
            _ => {
                let Some(key) = screens::remote_key(name) else { return false };
                if let Some(player) = &mut self.player {
                    player.disc_key(key);
                }
            }
        }
        true
    }

    fn set_remote(&mut self, on: bool, ask: &mut Ask) {
        if let Some(film) = &mut self.film {
            film.view.remote = on;
            film.show_controls();
        }
        ask.announce(if on { "Disc menu remote" } else { "Remote put away" });
    }

    /// Keeps the film playing in the corner of the page it came from.
    pub(super) fn keep_in_corner(&mut self) {
        let Some(film) = &mut self.film else { return };
        if film.audio_only {
            return;
        }
        film.sheet = None;
        film.view.corner = true;
        film.view.remote = false;
        self.save();
        self.show = None;
        self.settle();
    }

    /// Opens a page of the More tab, with the sheet if it is shut.
    pub(super) fn open_page(&mut self, page: More) {
        if self.film.as_ref().is_some_and(|film| film.sheet.is_none()) {
            self.open_sheet(Tab::More);
        }
        if let Some(film) = &mut self.film {
            if let Some(sheet) = &mut film.sheet {
                (sheet.tab, sheet.scrolled, sheet.fresh) = (Tab::More, None, true);
            }
            film.view.page = page;
        }
    }

    /// A key of the player. `true` when it was one.
    pub(super) fn player_key(&mut self, key: &Key, ctrl: bool, ask: &mut Ask) -> bool {
        if !matches!(self.screen, Screen::Player) || self.film.is_none() {
            return false;
        }
        // A remote's Menu: the sound, the subtitles and the rest, as a controller's opens them.
        if self.tv && matches!(key, Key::Named(witty_shell::NamedKey::ContextMenu)) {
            self.open_sheet(Tab::Audio);
            return true;
        }
        let Some(command) = shortcuts::command(key, ctrl) else { return false };
        self.player_command(command, ask)
    }

    /// The media keys work for music that plays in the bar, too.
    pub(super) fn bar_key(&mut self, key: &Key, ask: &mut Ask) -> bool {
        if !self.film.as_ref().is_some_and(|film| film.audio_only) {
            return false;
        }
        match shortcuts::command(key, false) {
            Some(command @ (Command::Back | Command::Forward | Command::Next | Command::Previous | Command::Stop))
                if matches!(key, Key::Named(_)) =>
            {
                self.player_command(command, ask)
            }
            _ => false,
        }
    }

    /// What a key of the player does. `false` when it has nothing to do here (the film is music, say).
    pub(super) fn player_command(&mut self, command: Command, ask: &mut Ask) -> bool {
        let Some(film) = &mut self.film else { return false };
        let (music, position) = (film.audio_only, film.status.position);
        let duration = film.status.duration.or(film.duration);
        let item = film.item.clone();
        film.show_controls();
        if self.own_command(command, ask) {
            return true;
        }
        match command {
            Command::PlayPause => self.play_pause(),
            Command::Back => self.key_step(false),
            Command::Forward => self.key_step(true),
            Command::Tenth(tenth) => {
                let Some(all) = duration else { return true };
                self.seek_seconds(all * f64::from(tenth) / 10.0);
            }
            Command::VolumeUp | Command::VolumeDown => {
                let Some(player) = &mut self.player else { return true };
                let engine = player.as_mut();
                let step = if command == Command::VolumeUp { 0.05 } else { -0.05 };
                let volume = (engine.volume() + step).clamp(0.0, 1.0);
                engine.set_volume(volume);
                ask.announce(format!("Volume {}%", (volume * 100.0).round()));
            }
            Command::Mute => {
                let Some(film) = &mut self.film else { return true };
                film.hushed = !film.hushed;
                let off = film.hushed;
                if let Some(player) = &mut self.player {
                    player.mute(self.muted || off || film.view.muted);
                }
                ask.announce(if off { "Sound off" } else { "Sound on" });
            }
            Command::Subtitles => self.next_track(Kind::Subtitles, ask),
            Command::Audio => self.next_track(Kind::Audio, ask),
            Command::Slower | Command::Faster => {
                let at =
                    SPEEDS.iter().position(|speed| (speed - self.film.as_ref().map_or(1.0, |f| f.speed)).abs() < 0.01);
                let at = at.unwrap_or(3);
                let most = self.film.as_ref().map_or(0, |film| speeds(film.fastest).count().saturating_sub(1));
                let to = if command == Command::Faster { (at + 1).min(most) } else { at.saturating_sub(1) };
                self.set_speed(SPEEDS[to], ask);
            }
            Command::Normal => self.set_speed(1.0, ask),
            Command::Skip => self.skip_now(ask),
            Command::Info => self.open_page(More::Info),
            Command::Sheet => self.open_page(More::Shortcuts),
            Command::Quality if music => return false,
            Command::Quality => self.open_page(More::Quality),
            Command::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                ask.fullscreen(self.fullscreen);
            }
            Command::Mini => self.keep_in_corner(),
            // The same two keys move a picture at a time while it stands still.
            Command::NextScene | Command::PreviousScene
                if !music && self.film.as_ref().is_some_and(|film| film.status.state == State::Paused) =>
            {
                self.step_frame(command == Command::NextScene);
            }
            Command::NextScene | Command::PreviousScene => {
                let Some(film) = &self.film else { return true };
                let scenes = &film.view.served.scenes;
                let target = if command == Command::NextScene {
                    scenes.iter().find(|scene| scene.start > position + 1.0).map(|scene| scene.start)
                } else {
                    let here = film.view.served.scene_at(position).and_then(|at| scenes.get(at));
                    match here {
                        // A few seconds in, back is to the start of this one; at its start, to the one before.
                        Some(scene) if position - scene.start > 3.0 => Some(scene.start),
                        _ => scenes.iter().rev().find(|scene| scene.start < position - 3.0).map(|scene| scene.start),
                    }
                };
                match target {
                    Some(to) => {
                        self.seek_seconds(to);
                        let words = self.film.as_ref().and_then(|film| film.view.scene_words(to)).unwrap_or_default();
                        ask.announce(words);
                    }
                    None if command == Command::PreviousScene => self.seek_seconds(0.0),
                    None => ask.announce("No scene after this one"),
                }
            }
            Command::Next => self.next_entry(),
            Command::Previous => self.previous(),
            Command::MinuteBack
            | Command::MinuteOn
            | Command::Start
            | Command::End
            | Command::Remote
            | Command::Scenes
            | Command::Stop
            | Command::Small
            | Command::Leaving
            | Command::Said
            | Command::Turn => return false,
            Command::Fit | Command::Zoom | Command::ThreeD if music => return false,
            Command::Fit => {
                let to = video::next_fit(self.viewing.of(&item).fit);
                self.change_picture(seen::Change::Fit(to), pages::fit_words(to).to_owned(), ask);
            }
            Command::Zoom => {
                let to = video::next_zoom(self.viewing.of(&item).zoom);
                self.change_picture(seen::Change::Zoom(to), format!("Zoom {to}%"), ask);
            }
            Command::ThreeD => {
                let Some(film) = &self.film else { return true };
                if film.view.served.stereo3d.is_none() {
                    ask.announce("This title isn't 3D");
                    return true;
                }
                let now = self.viewing.of(&item).three_d;
                let all = engine::ThreeD::ALL;
                let to = all[(all.iter().position(|mode| *mode == now).unwrap_or(0) + 1) % all.len()];
                self.change_picture(seen::Change::ThreeD(to), to.words().to_owned(), ask);
            }
        }
        true
    }

    /// A choice made with a key, for this title or for all, as the sheet's scope says.
    fn change_picture(&mut self, change: seen::Change, said: String, ask: &mut Ask) {
        let Some(film) = &self.film else { return };
        let (scope, item) = (film.view.scope, film.item.clone());
        self.viewing.change(scope, &item, change);
        self.viewing_changed(ask);
        ask.announce(said);
    }

    pub(super) fn set_speed(&mut self, speed: f64, ask: &mut Ask) {
        if self.party_takes(PartyCommand { rate: Some(speed.clamp(0.5, 2.0)), ..PartyCommand::new("rate") }) {
            return;
        }
        if self.hear_speed(speed, ask) {
            return;
        }
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return };
        let speed = speed.min(film.fastest);
        player.set_speed(speed);
        (film.speed, self.habits.speed) = (speed, speed);
        ask.announce(screens::speed_words(speed));
        self.keep_habits();
        self.tell_rate();
    }

    /// The next track of sound or subtitles. After the last of the subtitles they go off.
    fn next_track(&mut self, kind: Kind, ask: &mut Ask) {
        let list = if kind == Kind::Audio { self.audio_choices() } else { self.subtitle_choices() };
        let usable: Vec<&Choice> = list.iter().filter(|choice| choice.works()).collect();
        if usable.is_empty() {
            ask.announce(if kind == Kind::Audio { "No other sound" } else { "No subtitles" });
            return;
        }
        let next = match usable.iter().position(|choice| choice.chosen) {
            None => usable.first().copied(),
            Some(at) => usable.get(at + 1).copied().or_else(|| usable.first().copied().filter(|_| kind == Kind::Audio)),
        };
        self.pick_track(kind, next, false, ask);
    }
}

/// A film that is playing in the corner of a page, as a card with its own buttons.
pub(super) fn corner_card(film: &Film) -> screens::Mini<'_> {
    screens::Mini {
        title: if film.title.is_empty() { "Playing" } else { &film.title },
        subtitle: film.subtitle.as_deref().filter(|sub| !sub.is_empty()),
        paused: film.status.state == State::Paused,
    }
}

/// The key of a disc's menu that goes with the arrows, when the on-screen remote is up.
pub(super) const fn disc_key_of(event: &Event) -> Option<DiscKey> {
    match event {
        Event::Up => Some(DiscKey::Up),
        Event::Down => Some(DiscKey::Down),
        Event::Left => Some(DiscKey::Left),
        Event::Right => Some(DiscKey::Right),
        _ => None,
    }
}
