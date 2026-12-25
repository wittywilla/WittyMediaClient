//! A play action that is no title: a module's stream or queue of them, or a clip of the server's. The server says how it
//! is kept up (fresh addresses, what is on now), what comes after it and where to say how far it got.

use std::time::{Duration, Instant};

use serde::Deserialize;
use witty_client_api::types::{ModulePlay, ModulePlayProgress};
use witty_screens::PropsExt;

use super::*;
use crate::api::PlayAsk;

/// How often what is on is asked, when the stream says it changes.
const NOW_EVERY: Duration = Duration::from_secs(15);
/// How long before its addresses run out fresh ones are asked for.
const RENEW_BEFORE: u64 = 60;
/// How long after a failed request the next is made.
const AGAIN: Duration = Duration::from_secs(20);

/// What comes next or came before, as a module names it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct PlayRef {
    item: String,
    key: String,
}

/// A stream the server made, as the contract names it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Stream {
    url: String,
    kind: String,
    audio_only: bool,
    content_type: String,
    title: String,
    subtitle: String,
    picture: String,
    live: bool,
    duration: f64,
    at: f64,
    session: String,
    now_playing: String,
    ttl: u64,
    renew: String,
    muted: bool,
    next: Option<PlayRef>,
    previous: Option<PlayRef>,
}

/// What plays now of it all.
pub(super) struct Playing {
    list: Vec<Stream>,
    place: usize,
    /// The address the player was given, which says whether this is still what plays.
    opened: String,
    /// A fresh address that the player hasn't been given: it is taken up when the old one stops working.
    fresh: Option<String>,
    renew_at: Option<Instant>,
    now_at: Option<Instant>,
}

/// Something asked of the server came back.
pub(super) enum Came {
    /// A play action: a module's own thing, or what comes next or before.
    Opened(Result<Vec<u8>, String>),
    Renewed(String, Result<Vec<u8>, String>),
    Now(String, Result<Vec<u8>, String>),
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Shown {
    title: Option<String>,
    subtitle: Option<String>,
    picture: Option<String>,
}

/// An address of this server's, and nowhere else.
fn ours(path: &str) -> bool {
    path.starts_with("/api/v2/") && !path.contains("..")
}

/// The streams of a play action and which plays first. Empty when it has none that may be opened.
fn streams(action: &witty_screens::Action) -> (Vec<Stream>, usize) {
    let params = serde_json::to_value(&action.params).unwrap_or_default();
    let start = usize::try_from(action.params.int("start", 0)).unwrap_or(0);
    let queue: Vec<Stream> = action
        .params
        .array("queue")
        .iter()
        .filter(|one| one.is_object())
        .filter_map(|one| Stream::deserialize(one).ok())
        .filter(|one| ours(&one.url))
        .collect();
    if !queue.is_empty() {
        let start = start.min(queue.len() - 1);
        return (queue, start);
    }
    let mut one = Stream::deserialize(&params).unwrap_or_default();
    one.url.clone_from(&action.url);
    if ours(&one.url) { (vec![one], 0) } else { (Vec::new(), 0) }
}

impl Client {
    /// Whether a play action is one of these.
    pub(super) fn streams_play(action: &witty_screens::Action) -> bool {
        !action.url.is_empty()
            || !action.params.text("key").is_empty()
            || action.params.array("queue").iter().any(serde_json::Value::is_object)
    }

    /// Plays what a play action says.
    pub(super) fn stream_action(&mut self, action: &witty_screens::Action, ask: &mut Ask) {
        let (module, key) = (action.params.text("module"), action.params.text("key"));
        if action.url.is_empty() && !key.is_empty() {
            if self.live_play_key(module, key) {
                return;
            }
            let Some(api) = self.api.clone() else { return };
            let item = (!action.item.is_empty()).then(|| action.item.clone());
            let body = ModulePlay { module: module.to_owned(), item, key: Some(key.to_owned()), at: None };
            self.work.start(move || Done::Streamed(Came::Opened(api.module_play(&body).map(|bytes| bytes.to_vec()))));
            return;
        }
        let (list, place) = streams(action);
        if list.is_empty() {
            return self.say("This can't be played here.", true, ask);
        }
        self.open_stream(list, place, ask);
    }

    fn open_stream(&mut self, list: Vec<Stream>, place: usize, ask: &mut Ask) {
        if self.over_limit() {
            return;
        }
        let Some(api) = &self.api else { return };
        let one = &list[place];
        let sound = one.kind == "music" || one.audio_only;
        let at = if one.live { 0.0 } else { one.at.max(0.0) };
        let url = api.url(&one.url);
        let playback = serde_json::json!({
            "id": one.session, "kind": "clip", "hasVideo": !sound, "method": "direct", "segments": [], "reasons": [],
            "url": url, "mimeType": one.content_type, "positionMs": (at * 1000.0) as i64,
            "runtimeMs": (!one.live && one.duration > 0.0).then(|| (one.duration * 1000.0) as i64),
            "audioTracks": [], "subtitleTracks": [], "chapters": []
        });
        let named = Named {
            title: one.title.clone(),
            subtitle: Some(one.subtitle.clone()).filter(|each| !each.is_empty()),
            picture: Some(one.picture.clone()).filter(|each| ours(each)),
            series: None,
        };
        let Ok(playback) = serde_json::from_value::<Playback>(playback) else {
            log::error!("A stream can't be described");
            return self.say("This can't be played here.", true, ask);
        };
        let muted = one.muted;
        let now = Instant::now();
        let renew_at = (one.ttl > 0 && ours(&one.renew))
            .then(|| now + Duration::from_secs(one.ttl.saturating_sub(RENEW_BEFORE).max(RENEW_BEFORE)));
        let now_at = ours(&one.now_playing).then(|| now + NOW_EVERY);
        self.start(String::new(), playback, named, true);
        if let Some(player) = self.player.as_mut().filter(|_| muted) {
            player.mute(true);
        }
        self.streamed = self.film.as_ref().map(|_| Playing { list, place, opened: url, fresh: None, renew_at, now_at });
        // Until the player says where it is, a report says where it was asked to begin.
        if let Some(film) = &mut self.film {
            film.status.position = at;
        }
    }

    /// What plays, when it is one of these.
    pub(super) fn stream_now(&self) -> Option<&Playing> {
        let film = self.film.as_ref().filter(|film| film.item.is_empty())?;
        self.streamed.as_ref().filter(|playing| playing.opened == film.url)
    }

    fn stream_mut(&mut self) -> Option<&mut Playing> {
        self.stream_now()?;
        self.streamed.as_mut()
    }

    /// Whether there is something before and after what plays, for the player's two buttons.
    pub(super) fn stream_steps(&self) -> Option<crate::queue::Steps> {
        let playing = self.stream_now()?;
        let one = &playing.list[playing.place];
        let asks = !one.session.is_empty();
        let next = playing.place + 1 < playing.list.len() || (asks && one.next.as_ref().is_some_and(named));
        let previous = playing.place > 0 || (asks && one.previous.as_ref().is_some_and(named));
        (next || previous).then_some(crate::queue::Steps { previous, next })
    }

    /// Goes on, or back. `false` when what plays isn't one of these or there is nothing that way.
    pub(super) fn stream_step(&mut self, way: PlayAsk) -> bool {
        let Some(playing) = self.stream_now() else { return false };
        let one = &playing.list[playing.place];
        let place = match way {
            PlayAsk::Next => Some(playing.place + 1),
            PlayAsk::Previous => playing.place.checked_sub(1),
        };
        if let Some(place) = place.filter(|place| *place < playing.list.len()) {
            let list = playing.list.clone();
            self.save();
            let mut quiet = Ask::default();
            self.open_stream(list, place, &mut quiet);
            // The server is told where in the queue it is.
            self.save_stream(None);
            return true;
        }
        let what = if way == PlayAsk::Next { &one.next } else { &one.previous };
        let (session, there) = (one.session.clone(), what.as_ref().is_some_and(named));
        let Some(api) = self.api.clone().filter(|_| there && !session.is_empty()) else { return false };
        self.save();
        self.work.start(move || {
            let answer = api.play_path(&session, way).and_then(|path| api.play_ask(&path));
            Done::Streamed(Came::Opened(answer.map(|bytes| bytes.to_vec())))
        });
        true
    }

    /// What the server is to hear of how far it got.
    pub(super) fn stream_report(&self, watched: Option<bool>) -> Option<(String, ModulePlayProgress)> {
        let playing = self.stream_now()?;
        let session = playing.list[playing.place].session.clone();
        let status = &self.film.as_ref()?.status;
        let body = ModulePlayProgress {
            position: status.position.max(0.0),
            watched,
            paused: Some(status.state == State::Paused),
            place: (playing.list.len() > 1).then(|| i32::try_from(playing.place).unwrap_or(0)),
        };
        (!session.is_empty()).then_some((session, body))
    }

    /// Says how far it got. `true` when what plays is one of these, which has no other place to be kept.
    pub(super) fn save_stream(&mut self, watched: Option<bool>) -> bool {
        if self.stream_now().is_none() {
            return false;
        }
        if let (Some((session, body)), Some(api)) = (self.stream_report(watched), self.api.clone()) {
            self.work.start(move || {
                if let Err(error) = api.play_report(&session, &body) {
                    log::info!("The server didn't hear how far it is: {error}");
                }
                Done::Saved
            });
        }
        true
    }

    pub(super) fn streams_alarm(&self) -> Option<Instant> {
        let playing = self.stream_now()?;
        playing.renew_at.into_iter().chain(playing.now_at).min()
    }

    /// Asks for what is due, and takes up a fresh address when the old one has stopped working.
    pub(super) fn streams_tick(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Some(playing) = self.stream_mut() else { return };
        let now = Instant::now();
        let one = &playing.list[playing.place];
        let (renew, on, opened) = (one.renew.clone(), one.now_playing.clone(), playing.opened.clone());
        if playing.renew_at.is_some_and(|due| due <= now) {
            playing.renew_at = None;
            let (api, opened) = (api.clone(), opened.clone());
            self.work
                .start(move || Done::Streamed(Came::Renewed(opened, api.play_ask(&renew).map(|bytes| bytes.to_vec()))));
        }
        let Some(playing) = self.stream_mut() else { return };
        if playing.now_at.is_some_and(|due| due <= now) {
            playing.now_at = Some(now + NOW_EVERY);
            self.work.start(move || Done::Streamed(Came::Now(opened, api.fetch(&on))));
        }
    }

    /// Opens the fresh address where the old one got to.
    pub(super) fn take_fresh(&mut self) -> bool {
        let Some(playing) = self.stream_mut() else { return false };
        let Some(url) = playing.fresh.take() else { return false };
        playing.opened.clone_from(&url);
        let live = playing.list[playing.place].live;
        let (Some(film), Some(player)) = (&mut self.film, &mut self.player) else { return false };
        film.url.clone_from(&url);
        super::signs_in(player.as_mut(), self.api.as_ref());
        if let Err(problem) = player.open(&url, if live { 0.0 } else { film.status.position }) {
            log::warn!("The fresh address didn't open: {problem}");
            return false;
        }
        film.status = player.status();
        true
    }

    pub(super) fn streamed_came(&mut self, came: Came, ask: &mut Ask) {
        match came {
            Came::Opened(Ok(bytes)) => {
                // Nothing to answer: there is nothing more that way.
                if bytes.is_empty() {
                    if self.film.as_ref().is_some_and(|film| film.status.state == State::Ended) {
                        self.stop_film();
                    }
                    return;
                }
                let (list, place) = serde_json::from_slice::<witty_screens::Action>(&bytes)
                    .map(|action| streams(&action))
                    .unwrap_or_default();
                if list.is_empty() {
                    return self.say("This can't be played here.", true, ask);
                }
                self.open_stream(list, place, ask);
            }
            Came::Opened(Err(problem)) => self.say(problem, true, ask),
            Came::Renewed(opened, answer) => {
                let fresh = answer
                    .and_then(|bytes| serde_json::from_slice::<Stream>(&bytes).map_err(|error| error.to_string()));
                let Some(url) = self
                    .api
                    .as_ref()
                    .zip(fresh.as_ref().ok())
                    .filter(|(_, one)| ours(&one.url))
                    .map(|(api, one)| api.url(&one.url))
                else {
                    log::warn!("No fresh address for what plays: {:?}", fresh.err());
                    if let Some(playing) = self.stream_mut().filter(|playing| playing.opened == opened) {
                        playing.renew_at = Some(Instant::now() + AGAIN);
                    }
                    return;
                };
                let Some(playing) = self.stream_mut().filter(|playing| playing.opened == opened) else { return };
                let one = fresh.unwrap_or_default();
                playing.fresh = Some(url);
                playing.renew_at = (one.ttl > 0).then(|| {
                    Instant::now() + Duration::from_secs(one.ttl.saturating_sub(RENEW_BEFORE).max(RENEW_BEFORE))
                });
                let kept = &mut playing.list[playing.place];
                if ours(&one.renew) {
                    kept.renew = one.renew;
                }
                if ours(&one.now_playing) {
                    kept.now_playing = one.now_playing;
                }
            }
            Came::Now(opened, Ok(bytes)) => {
                if self.stream_now().is_none_or(|playing| playing.opened != opened) {
                    return;
                }
                let Ok(shown) = serde_json::from_slice::<Shown>(&bytes) else { return };
                let Some(film) = &mut self.film else { return };
                if let Some(title) = shown.title {
                    film.title = title;
                }
                if let Some(subtitle) = shown.subtitle {
                    film.subtitle = Some(subtitle).filter(|each| !each.is_empty());
                }
                if let Some(picture) = shown.picture.filter(|each| ours(each)) {
                    film.picture = Some(picture);
                }
                ask.refresh();
            }
            Came::Now(_, Err(problem)) => log::info!("What is on now wasn't had: {problem}"),
        }
        ask.refresh();
    }
}

fn named(what: &PlayRef) -> bool {
    !what.item.is_empty() || !what.key.is_empty()
}
