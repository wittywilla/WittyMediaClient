//! What a host that shows the app in its own way (a headset) may know and ask of it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use witty_client_api::types::Stereo3d as Said;
use witty_scene::{Action, Fill, NodeId, Paint, Rgba, Scene, Theme};

use super::*;
use crate::engine::{Aspect, State as Going, ThreeD};
use crate::party::wire::Doing;
use crate::remote::wire::{Command as Asked, Status as Remote};

/// The 3D the server says a film is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stereo3d {
    Sbs,
    Tab,
    Mvc,
}

/// Whether it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Run {
    Playing,
    /// Also once it is over, or has failed.
    Paused,
    Loading,
}

/// Where the film is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// The full player.
    Player,
    /// Small, in the corner of a page.
    Corner,
    /// Another screen is up; it goes on in the bar, or under what is over the player.
    Away,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FilmNow {
    pub title: String,
    /// The file's name and its folder's, known only for a file of this device: the server says neither.
    pub file_name: Option<String>,
    pub folder: Option<String>,
    pub stereo3d: Option<Stereo3d>,
    /// What the person chose in the app's own 3D setting. Anything but `Stored` is applied to the picture the app gives.
    pub three_d: ThreeD,
    /// The frame's size in pixels, once it is known. Before the first picture it is the file's, as the server says it.
    pub frame: Option<(u32, u32)>,
    /// The width to the height it is shown in: what the person chose, or the file says, or the frame's own.
    pub aspect: Option<f32>,
    pub run: Run,
    /// In seconds.
    pub position: f64,
    pub duration: Option<f64>,
    pub controls_visible: bool,
    /// The subtitles' words on the picture now. Subtitles that are pictures aren't here.
    pub captions: Vec<String>,
    pub place: Place,
}

/// A line of a song's words.
#[derive(Clone, Debug, PartialEq)]
pub struct LyricNow {
    /// The second of the song it is sung at. `None` for words with no times.
    pub at: Option<f64>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MusicNow {
    pub title: String,
    pub artist: Option<String>,
    /// The cover's address.
    pub cover: Option<String>,
    pub playing: bool,
    pub position: f64,
    pub duration: Option<f64>,
    /// The words, when the app has them: it asks the server for them once the person looks at them.
    pub lyrics: Vec<LyricNow>,
    /// The line sung now.
    pub line: Option<usize>,
    pub visualizer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MemberNow {
    pub id: String,
    pub name: String,
    pub host: bool,
    pub you: bool,
    /// Their player is paused: the room is, and they follow it.
    pub paused: bool,
    /// Their player isn't where the room is: it loads, lags, or they are away or kept out.
    pub behind: bool,
}

/// The watch party this device sits in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PartyNow {
    pub name: String,
    pub paused: bool,
    pub members: Vec<MemberNow>,
}

/// The live channel that is on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChannelNow {
    pub key: String,
    /// As the server writes it, such as "5.1"; empty while it isn't known.
    pub number: String,
    pub name: String,
    pub programme: Option<String>,
    pub run: Run,
    /// Its picture has come.
    pub started: bool,
    /// It has the app's whole screen, rather than a corner of a page or the guide's box.
    pub full: bool,
    /// Something stands over the picture that is to be seen or answered: the controls, a panel, or why it can't be watched.
    pub open: bool,
    /// Why it can't be watched.
    pub trouble: Option<&'static str>,
    pub captions: Vec<String>,
    /// The digits of a channel's number typed so far.
    pub typed: String,
}

#[derive(Clone, Debug)]
pub struct Now {
    /// A title with a picture. Discs aren't told here.
    pub film: Option<FilmNow>,
    pub channel: Option<ChannelNow>,
    /// What is only heard.
    pub music: Option<MusicNow>,
    /// `Some` while this device is in a party.
    pub party: Option<PartyNow>,
    /// The film or channel is on the host's screen ([`Client::set_television`]).
    pub casting: bool,
    pub theme: Theme,
    pub signed_in: bool,
}

/// What the host has asked for.
#[derive(Default)]
pub(super) struct Host {
    pub(super) calm: bool,
    /// The host shows live channels on a screen of its own, whatever page the app is on.
    pub(super) television: bool,
    /// What plays is cast: it is on that screen, and the window is free for other things.
    pub(super) casting: bool,
    /// What the title page on screen would cast.
    pub(super) found: Option<Action>,
    /// What a picture drawn without a server says is cast.
    pub(super) demo: Option<String>,
    held: Held,
}

/// What the host's pause stopped, to go on with.
#[derive(Default)]
struct Held {
    /// The item of the film or song.
    film: Option<String>,
    disc: bool,
    live: bool,
    /// The party was left to go on without this player.
    party: bool,
}

/// The file name and folder name of an address of a file of this device.
fn file_names(address: &str) -> (Option<String>, Option<String>) {
    let path =
        url::Url::parse(address).ok().filter(|url| url.scheme() == "file").and_then(|url| url.to_file_path().ok());
    let Some(path) = path else { return (None, None) };
    let name = |path: Option<&Path>| Some(path?.file_name()?.to_string_lossy().into_owned());
    (name(Some(&path)), name(path.parent()))
}

/// "16:9" as a number.
fn ratio(words: &str) -> Option<f32> {
    let (wide, high) = words.split_once(':')?;
    let (wide, high) = (wide.trim().parse::<f32>().ok()?, high.trim().parse::<f32>().ok()?);
    (wide > 0.0 && high > 0.0).then(|| wide / high)
}

impl Client {
    /// What plays and how the app looks. It copies the words it tells, so a host asks again only when
    /// [`Client::now_changed`] says something else, and follows the place with [`Client::position_now`].
    pub fn now(&self) -> Now {
        Now {
            film: self.film_now(),
            channel: self.channel_now(),
            music: self.music_now(),
            party: self.party_now(),
            casting: self.host.casting,
            theme: self.theme.clone(),
            signed_in: self.api.is_some(),
        }
    }

    /// A number that differs when anything in [`Client::now`] does, but for the place in what plays. Cheap enough for
    /// every frame.
    pub fn now_changed(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        (self.api.is_some(), self.host.casting).hash(&mut hash);
        let theme = &self.theme;
        for Rgba(colour) in [
            theme.background,
            theme.card,
            theme.border,
            theme.text,
            theme.text_secondary,
            theme.accent,
            theme.on_accent,
            theme.danger,
            theme.focus,
        ] {
            colour.hash(&mut hash);
        }
        if let Some(film) = &self.film {
            (&film.item, &film.playback, &film.title, &film.subtitle, &film.picture).hash(&mut hash);
            (self.run_now(), film.status.duration.or(film.duration).map(f64::to_bits)).hash(&mut hash);
            if film.audio_only {
                let (lyrics, known, _) = self.listening.seen(&film.item);
                known.map(|known| (&known.cover, &known.artist)).hash(&mut hash);
                let line = lyrics
                    .filter(|lyrics| lyrics.synced)
                    .and_then(|lyrics| lyrics.line(lyrics.at(self.position_now().unwrap_or_default())));
                lyrics
                    .map(|lyrics| (lyrics.lines.as_ptr() as usize, lyrics.lines.len(), lyrics.offset_ms))
                    .hash(&mut hash);
                (line, self.visualizing()).hash(&mut hash);
            } else {
                let mine = self.viewing.of(&film.item);
                (mine.three_d.words(), mine.aspect.words(), self.frame_size()).hash(&mut hash);
                (film.visible() && !self.own.small, &film.captions, self.place_now()).hash(&mut hash);
            }
        }
        self.channel_now().hash(&mut hash);
        if let Some(room) = self.party.room() {
            (&room.name, room.state.paused).hash(&mut hash);
            for member in &room.members {
                (&member.id, &member.name, member.host, member.you, member.state as u8).hash(&mut hash);
            }
        }
        hash.finish()
    }

    /// Where the film or song that plays is, in seconds.
    pub fn position_now(&self) -> Option<f64> {
        let film = self.film.as_ref()?;
        let engine = self.player.as_ref().map(|player| player.status().position);
        Some(film.view.held.or(engine).unwrap_or(film.status.position))
    }

    fn run_now(&self) -> Run {
        match self.player.as_ref().map(|player| player.status().state) {
            Some(Going::Playing) => Run::Playing,
            Some(Going::Loading) => Run::Loading,
            _ => Run::Paused,
        }
    }

    fn place_now(&self) -> Place {
        match &self.screen {
            Screen::Player => Place::Player,
            Screen::Page if self.film.as_ref().is_some_and(|film| film.view.corner) => Place::Corner,
            _ => Place::Away,
        }
    }

    fn frame_size(&self) -> Option<(u32, u32)> {
        let decoded = self.player.as_ref().and_then(|player| player.stats());
        let decoded = decoded.map(|stats| (stats.width, stats.height)).filter(|(w, h)| *w > 0 && *h > 0);
        decoded.or_else(|| {
            let source = self.film.as_ref()?.view.served.source.as_ref()?;
            Some((u32::try_from(source.width?).ok()?, u32::try_from(source.height?).ok()?))
        })
    }

    fn film_now(&self) -> Option<FilmNow> {
        let film = self.film.as_ref().filter(|film| !film.audio_only)?;
        let mine = self.viewing.of(&film.item);
        let (file_name, folder) = file_names(&film.url);
        let frame = self.frame_size();
        let aspect = match mine.aspect {
            Aspect::Square => Some(4.0 / 3.0),
            Aspect::Wide => Some(16.0 / 9.0),
            Aspect::Cinema => Some(21.0 / 9.0),
            Aspect::Auto => film
                .view
                .served
                .aspect
                .as_deref()
                .and_then(ratio)
                .or_else(|| frame.filter(|(_, high)| *high > 0).map(|(wide, high)| wide as f32 / high as f32)),
        };
        Some(FilmNow {
            title: film.title.clone(),
            file_name,
            folder,
            stereo3d: film.view.served.stereo3d.and_then(|said| match said {
                Said::Sbs => Some(Stereo3d::Sbs),
                Said::Tab => Some(Stereo3d::Tab),
                Said::Mvc => Some(Stereo3d::Mvc),
                Said::Unknown => None,
            }),
            three_d: mine.three_d,
            frame,
            aspect,
            run: self.run_now(),
            position: self.position_now().unwrap_or_default(),
            duration: film.status.duration.or(film.duration),
            controls_visible: film.visible() && !self.own.small,
            captions: film.captions.clone(),
            place: self.place_now(),
        })
    }

    fn visualizing(&self) -> bool {
        matches!(self.screen, Screen::Player)
            && self.show.is_some()
            && self.film.as_ref().is_some_and(|film| !self.listening.seen(&film.item).2)
    }

    fn music_now(&self) -> Option<MusicNow> {
        let film = self.film.as_ref().filter(|film| film.audio_only)?;
        let (lyrics, known, _) = self.listening.seen(&film.item);
        let position = self.position_now().unwrap_or_default();
        let small = || film.picture.as_deref().and_then(|id| self.api.as_ref()?.picture_url(id));
        let artist = known.and_then(|known| known.artist.as_ref()).map(|(_, name)| name.clone());
        let lines = match lyrics {
            Some(lyrics) if !lyrics.lines.is_empty() => lyrics
                .lines
                .iter()
                .enumerate()
                .map(|(at, line)| LyricNow { at: lyrics.second(at).filter(|_| lyrics.synced), text: line.text.clone() })
                .collect(),
            Some(lyrics) => lyrics.plain.lines().map(|text| LyricNow { at: None, text: text.to_owned() }).collect(),
            None => Vec::new(),
        };
        Some(MusicNow {
            title: film.title.clone(),
            artist: artist.or_else(|| film.subtitle.clone().filter(|words| !words.is_empty())),
            cover: known.and_then(|known| known.cover.clone()).or_else(small),
            playing: self.run_now() == Run::Playing,
            position,
            duration: film.status.duration.or(film.duration),
            lyrics: lines,
            line: lyrics.filter(|lyrics| lyrics.synced).and_then(|lyrics| lyrics.line(lyrics.at(position))),
            visualizer: self.visualizing(),
        })
    }

    fn party_now(&self) -> Option<PartyNow> {
        let room = self.party.room()?;
        let members = room.members.iter().map(|member| MemberNow {
            id: member.id.clone(),
            name: member.name.clone(),
            host: member.host,
            you: member.you,
            paused: room.state.paused,
            behind: !matches!(member.state, Doing::Ready | Doing::Unknown),
        });
        Some(PartyNow { name: room.name.clone(), paused: room.state.paused, members: members.collect() })
    }

    /// Pauses the film, the song, the disc or the live channel, as when a headset comes off. A party goes on without
    /// this player. What is asked for before the headset is off may start after this, so a host may call it again.
    pub fn pause_for_host(&mut self) {
        if self.party.step_aside() {
            self.host.held.party = true;
        }
        let run = self.run_now();
        if let Some(disc) = &self.disc {
            let status = self.player.as_ref().map(|player| player.status()).unwrap_or_default();
            if matches!(disc.said(&status).status, Remote::Playing | Remote::Buffering) {
                let pause = Asked::new("pause");
                if self.with_disc(|deck, hands, now| deck.steer(&pause, hands, now)).is_some_and(|did| did.is_ok()) {
                    self.host.held.disc = true;
                }
            }
        } else if run != Run::Paused
            && let Some(player) = &mut self.player
        {
            if let Some(watch) = &mut self.live.watch {
                player.pause();
                (watch.status, watch.paused_at) = (player.status(), Some(Instant::now()));
                self.host.held.live = true;
            } else if let Some(film) = &mut self.film {
                player.pause();
                (film.status, film.next_tick) = (player.status(), Instant::now());
                self.host.held.film = Some(film.item.clone());
                self.save();
            }
        }
        self.waker.wake();
    }

    /// Goes on with what [`Client::pause_for_host`] stopped, and nothing else.
    pub fn resume_for_host(&mut self) {
        let held = std::mem::take(&mut self.host.held);
        if held.disc {
            let resume = Asked::new("resume");
            let _ = self.with_disc(|deck, hands, now| deck.steer(&resume, hands, now));
        }
        if let Some(player) = &mut self.player {
            if held.live
                && let Some(watch) = &mut self.live.watch
            {
                player.play();
                (watch.status, watch.paused_at) = (player.status(), None);
            }
            if let Some(film) = self.film.as_mut().filter(|film| held.film.as_ref() == Some(&film.item)) {
                player.play();
                (film.status, film.next_tick) = (player.status(), Instant::now());
            }
        }
        if held.party {
            self.party.come_back();
        }
        self.waker.wake();
    }

    pub(super) fn channel_now(&self) -> Option<ChannelNow> {
        let watch = self.live.watch.as_ref()?;
        let channel = self.live.channel(&watch.key);
        let (number, name) = channel
            .map(|one| (one.number.clone(), one.name.clone()))
            .or_else(|| watch.tuned.as_ref().map(|one| (one.number.clone(), one.name.clone())))
            .unwrap_or_default();
        let open = watch.panel.is_some()
            || watch.controls()
            || watch.refusal.is_some()
            || watch.break_now().is_some()
            || self.live.card.is_some();
        Some(ChannelNow {
            key: watch.key.clone(),
            number,
            name,
            programme: watch.programme(channel).map(|programme| programme.title.clone()),
            run: self.run_now(),
            started: watch.started && watch.refusal.is_none(),
            full: watch.place == crate::livetv::watch::Place::Full && matches!(self.screen, Screen::Live),
            open,
            trouble: watch.refusal.as_ref().map(crate::livetv::Refusal::heading),
            captions: watch.captions.clone(),
            typed: self.live.typed.clone(),
        })
    }

    /// Whether the host shows live channels on a screen of its own. They then go on while the app shows another page.
    pub fn set_television(&mut self, on: bool) {
        // Put away while something is cast: it goes on, on the window's own screen.
        if !on && std::mem::take(&mut self.host.casting) {
            self.cast_back();
        }
        self.host.television = on;
        self.waker.wake();
    }

    /// How this person asks to be shown things: the app's own settings over the usual ones. For what a host draws beside
    /// the app, so that it is as large, as plain and as still as the app.
    pub fn comfort(&self) -> witty_shell::Comfort {
        self.prefs.comfort(witty_shell::Comfort::USUAL)
    }

    pub fn casting(&self) -> bool {
        self.host.casting
    }

    /// Puts a page of one's own on the screen, only for pictures drawn without a headset or a server.
    pub fn show_demo_page(&mut self, document: &str, cast: Option<&str>) {
        (self.host.demo, self.host.casting) = (cast.map(str::to_owned), cast.is_some());
        match serde_json::from_str::<witty_screens::Document>(document) {
            Ok(document) => {
                self.api = None;
                self.trail.clear();
                self.push("/demo");
                self.arrived.push((self.next_id, Box::new(document)));
                (self.screen, self.opening) = (Screen::Loading, None);
                self.waker.wake();
            }
            Err(error) => log::error!("The demo page isn't one: {error}"),
        }
    }

    /// Ends casting, and what was cast with it. Where it got to is kept.
    pub fn stop_casting(&mut self) {
        self.host.casting = false;
        if self.film.as_ref().is_some_and(|film| !film.audio_only) {
            self.stop_film();
        }
        self.stop_live();
        self.waker.wake();
    }

    /// The set's remote goes so many channels up or down, or with 0 to the one before: that casts live TV.
    pub fn cast_channel(&mut self, by: i64) {
        if self.film.as_ref().is_some_and(|film| !film.audio_only) {
            self.stop_film();
        }
        self.host.casting = true;
        if by == 0 {
            self.last_live();
        } else {
            self.zap_live(by);
        }
        self.cast_settle();
    }

    pub fn cast_play_pause(&mut self) {
        if self.film.as_ref().is_some_and(|film| !film.audio_only) {
            self.play_pause();
        } else {
            self.live_pause_or_play();
        }
        self.waker.wake();
    }

    /// A film that is cast goes on or back by so many seconds.
    pub fn cast_skip(&mut self, by: f64) {
        if let Some(film) = self.film.as_ref().filter(|film| !film.audio_only) {
            self.seek_seconds(film.status.position + by);
            self.waker.wake();
        }
    }

    /// A set's tone knob, from -1 for more bass to 1 for more treble. At 0 the person's own equalizer is back.
    pub fn cast_tone(&mut self, tone: f32) {
        if tone == 0.0 {
            if self.film.as_ref().is_some_and(|film| !film.audio_only) {
                self.apply_equalizer();
            } else if let Some(player) = &mut self.player {
                player.set_equalizer(None);
            }
            return;
        }
        let by = tone.clamp(-1.0, 1.0) * 9.0;
        let mut equalizer = witty_player::Equalizer::default();
        // A tilt about the middle: what one end gains the other gives up.
        for (at, gain) in equalizer.gains.iter_mut().enumerate() {
            *gain = by * (at as f32 - 4.5) / 4.5;
        }
        if let Some(player) = &mut self.player {
            player.set_equalizer(Some(equalizer));
        }
    }

    /// Turns the sound of what is cast off or on again. Returns whether it is off.
    pub fn cast_hush(&mut self) -> bool {
        if self.film.is_none() {
            return self.hush_live();
        }
        self.muted = !self.muted;
        let quiet = self.muted || self.film.as_ref().is_some_and(|film| film.view.muted);
        if let Some(player) = &mut self.player {
            player.mute(quiet);
        }
        self.waker.wake();
        self.muted
    }

    /// How loud what plays is, from 0 to 1, as the person has it: 0 while it is muted.
    pub fn loudness(&self) -> f64 {
        if self.muted || self.live.hushed { 0.0 } else { self.player.as_ref().map_or(1.0, |player| player.volume()) }
    }

    /// Plays a short sound of the host's own (one channel, `rate` samples a second) over what plays, as loud as that is.
    /// Muted, it isn't played, and the host's sounds end when the sound is turned off.
    pub fn play_short(&self, rate: u32, samples: impl FnOnce() -> Vec<f32> + Send + 'static) {
        if let Some(sound) = self.listening.sound() {
            sound.short(rate, self.loudness(), samples);
        }
    }

    /// `true` has the visualizer's surroundings calm whatever else says; `false` leaves it to the person's own settings
    /// and the system's.
    pub fn set_calm(&mut self, calm: bool) {
        self.host.calm = calm;
        self.waker.wake();
    }

    /// Goes where a `wittymedia:` link says, as one the system hands over does: a page by its route, a title, or playing
    /// one. `false` for what isn't such a link.
    pub fn open_link(&mut self, text: &str) -> bool {
        let Some(link) = crate::system::links::read(text) else { return false };
        self.follow(link, &mut witty_shell::Ask::default());
        self.waker.wake();
        true
    }

    /// Chooses the visualizer behind the song in the full player, as its own panel does. `false` when there is no song
    /// on the player's screen, or the server has no visualizer.
    pub fn show_visualizer(&mut self) -> bool {
        let song = matches!(self.screen, Screen::Player) && self.film.as_ref().is_some_and(|film| film.audio_only);
        if !song || self.pack.is_none() {
            return false;
        }
        self.hear_visualizer();
        self.waker.wake();
        self.show.is_some()
    }
}

/// The nodes of a full-screen player that are the picture, or only a dark ground right behind it. A host that shows the
/// picture itself takes them out of the scene and keeps the controls and captions.
pub fn picture_nodes(scene: &Scene) -> Vec<NodeId> {
    let player = ["Player", "Disc", "Disc player"].iter().any(|name| scene.id == NodeId::of(name));
    if !player {
        return Vec::new();
    }
    let (width, height) = scene.size;
    let covers =
        |node: &witty_scene::Node| node.scroller.is_none() && node.rect.w >= width - 1.0 && node.rect.h >= height - 1.0;
    let Some(at) = scene.nodes.iter().position(|node| node.paint == Paint::Video && covers(node)) else {
        return Vec::new();
    };
    let dark = |Rgba([r, g, b, a]): Rgba| a == 255 && r.max(g).max(b) < 40;
    let ground = scene.nodes[..at].iter().rev().take_while(|node| {
        covers(node) && matches!(&node.paint, Paint::Box { fill: Fill::Solid(colour), .. } if dark(*colour))
    });
    ground.chain([&scene.nodes[at]]).map(|node| node.id).collect()
}
