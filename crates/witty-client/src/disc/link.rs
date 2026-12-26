//! The disc module's calls, over the client's own connection to the server.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::place::Save;
use super::plan::SUB_WINDOW;
use super::subs::Window;
use super::wire::{Act, Answer, Open, Poll, SubEvent};
use crate::api::{Api, Failed, OUT_OF_TIME, encode};

/// How long a disc may take to open: a slow drive spins up first.
pub const OPENING: Duration = Duration::from_secs(60);
/// The module holds a poll of a disc's programs until something changes, for less than this.
const POLLING: Duration = Duration::from_secs(45);
/// The module's code for a session that has ended.
const ENDED: &str = "DISC410";
pub const USUAL: Duration = Duration::from_secs(30);

pub const WRONG: &str = "This isn't a disc that can be played.";
const UNREACHABLE: &str =
    "The disc player's module can't be reached. It may not be installed or running on this server.";
const SILENT: &str = "The disc's module didn't answer. Try again in a moment.";
const PLAIN: &str = "The disc could not be played.";
const UNREADABLE: &str = "The disc module's answer can't be read. The module or this app may need an update.";

/// Why a disc didn't open, for the viewer. What the module itself says is shown as it says it; the rest is told apart: no
/// module there, and one that is silent.
fn refusal(status: i32, code: &str, words: &str) -> String {
    if code == OUT_OF_TIME {
        return SILENT.into();
    }
    let its_own = code.to_ascii_uppercase().starts_with("DISC");
    if status == 0 || (matches!(status, 404 | 502 | 503) && !its_own) {
        return UNREACHABLE.into();
    }
    if words.trim().is_empty() { PLAIN.into() } else { words.to_owned() }
}

/// A session of a disc: open, or on its way. Whoever leaves first closes it: a disc that opens after the viewer left is
/// closed as soon as it has.
#[derive(Clone, Default)]
pub struct Session(Arc<Mutex<(bool, Option<String>)>>);

impl Session {
    fn lock(&self) -> std::sync::MutexGuard<'_, (bool, Option<String>)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// It opened. `false` when nobody wants it any more.
    fn opened(&self, id: &str) -> bool {
        let mut held = self.lock();
        if !held.0 {
            held.1 = Some(id.to_owned());
        }
        !held.0
    }

    pub fn id(&self) -> Option<String> {
        self.lock().1.clone()
    }

    /// The viewer leaves. The session that is to be closed, if there is one already.
    pub fn leave(&self) -> Option<String> {
        let mut held = self.lock();
        held.0 = true;
        held.1.take()
    }
}

#[derive(Clone)]
pub struct Link {
    api: Api,
    base: String,
}

impl Link {
    /// `module` was held to what a module's name can be when the route was read.
    pub fn new(api: Api, module: &str) -> Self {
        Self { api, base: format!("/api/v2/modules/{module}") }
    }

    fn get<T: DeserializeOwned>(&self, path: &str, within: Duration) -> Result<T, String> {
        let answer = self.api.within(within, "GET", path, None).map_err(|failed| failed.words)?;
        serde_json::from_slice(&answer).map_err(unreadable)
    }

    fn post<T: serde::Serialize>(&self, path: &str, body: &T, within: Duration) -> Result<Answer, Failed> {
        let words = |words: String| Failed { words, status: 200, code: String::new(), field: None, current: None };
        let body = serde_json::to_value(body).map_err(|error| words(error.to_string()))?;
        let answer = self.api.within(within, "POST", path, Some(&body))?;
        serde_json::from_slice(&answer).map_err(|error| words(unreadable(error)))
    }

    pub fn open(&self, item: &str, how: &Open, session: &Session) -> Result<Answer, String> {
        let path = format!("{}/discs/{}/sessions", self.base, whole(item));
        let answer =
            self.post(&path, how, OPENING).map_err(|failed| refusal(failed.status, &failed.code, &failed.words))?;
        if !session.opened(&answer.session_id) {
            self.close(&answer.session_id, USUAL);
        }
        Ok(answer)
    }

    fn at(&self, sid: &str) -> String {
        format!("{}/sessions/{}", self.base, whole(sid))
    }

    pub fn act(&self, sid: &str, act: &Act) -> Result<Answer, String> {
        self.post(&format!("{}/action", self.at(sid)), act, USUAL).map_err(|failed| failed.words)
    }

    /// What the disc shows now, with its stream. `Err(Some(..))`: the session is over on the server.
    pub fn now(&self, sid: &str) -> Result<Answer, Option<String>> {
        let answer = self.api.within(USUAL, "GET", &self.at(sid), None).map_err(|failed| {
            log::warn!("No word of the disc's next clip: {}", failed.words);
            (failed.code == ENDED).then_some(failed.words)
        })?;
        serde_json::from_slice(&answer).map_err(|error| Some(unreadable(error)))
    }

    pub fn close(&self, sid: &str, within: Duration) {
        if let Err(failed) = self.api.within(within, "DELETE", &self.at(sid), None) {
            log::warn!("The disc wasn't closed on the server: {}", failed.words);
        }
    }

    pub fn subtitles(&self, sid: &str, window: Window) -> Result<Vec<SubEvent>, String> {
        let from = window.span().0;
        let (Window { ttn, stream, .. }, to) = (window, from + SUB_WINDOW);
        self.get(&format!("{}/subs?ttn={ttn}&stream={stream}&from={from}&to={to}", self.at(sid)), USUAL)
    }

    /// `Err(Some(..))`: the session is over on the server, in the module's words, so asking again is no use.
    pub fn poll(&self, sid: &str, since: i64) -> Result<Poll, Option<String>> {
        let path = format!("{}/bdj?since={since}", self.at(sid));
        let answer = self.api.within(POLLING, "GET", &path, None).map_err(|failed| {
            log::warn!("No word of the disc's programs: {}", failed.words);
            (failed.code == ENDED).then_some(failed.words)
        })?;
        serde_json::from_slice(&answer).map_err(|error| Some(unreadable(error)))
    }

    /// A picture of the menu, at the size it is seen: `overlay`, `highlight` or `effect`.
    pub fn art(&self, sid: &str, art: i64, what: &str, n: i64, frame: i64, (w, h): (u32, u32)) -> String {
        format!("{}/art/{art}/{what}/{n}?f={frame}&w={w}&h={h}", self.at(sid))
    }

    pub fn subpicture(&self, sid: &str, key: &str) -> String {
        format!("{}/subpic/{}", self.at(sid), whole(key))
    }

    pub fn sound(&self, sid: &str, id: i64) -> String {
        format!("{}/sound/{id}", self.at(sid))
    }

    pub fn java_frame(&self, sid: &str, change: i64) -> String {
        format!("{}/bdj/frame?c={change}", self.at(sid))
    }

    pub fn fetch(&self, path: &str) -> Result<Vec<u8>, String> {
        self.api.fetch(path)
    }

    /// A stream is played at the path the module names, from the server's root. It carries its own key.
    pub fn stream(&self, path: &str) -> String {
        self.api.url(path)
    }

    /// The titles the module ranked as a series' episodes, in viewing order. None when it can't say.
    pub fn episodes(&self, item: &str) -> Vec<i64> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Analysis {
            rank: Option<Rank>,
        }
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Rank {
            episodes: Vec<Episode>,
        }
        #[derive(Deserialize)]
        struct Episode {
            ttn: i64,
        }
        let path = format!("{}/discs/{}/analysis", self.base, whole(item));
        let said: Result<Analysis, String> = self.get(&path, USUAL);
        let said = said.map_err(|words| log::warn!("No word of the disc's episodes: {words}")).unwrap_or_default();
        said.rank.map(|rank| rank.episodes.into_iter().map(|episode| episode.ttn).collect()).unwrap_or_default()
    }

    /// Keeps where the viewer got to.
    pub fn keep(&self, item: &str, save: &Save, within: Duration) {
        let item = whole(item);
        let path = match save.episode {
            Some(ttn) => format!("/api/v2/items/{item}/disc-titles/{ttn}"),
            None => format!("/api/v2/items/{item}/progress"),
        };
        if let Err(failed) = self.api.within(within, "PUT", &path, Some(&save.body)) {
            log::warn!("The server didn't keep the place on the disc: {}", failed.words);
        }
    }

    pub fn name(&self, item: &str) -> Option<String> {
        self.api.title(item)
    }
}

fn unreadable(error: serde_json::Error) -> String {
    log::warn!("A disc module's answer that can't be read: {error}");
    UNREADABLE.to_owned()
}

/// One part of a path, so that a slash in it stays in it.
fn whole(word: &str) -> String {
    encode(word).replace('/', "%2F")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> Link {
        Link::new(Api::new("http://127.0.0.1:9".into()), "wittydvd")
    }

    #[test]
    fn a_missing_module_and_a_silent_one_are_told_apart_from_what_the_module_itself_says() {
        assert_eq!(refusal(0, "", "x"), UNREACHABLE);
        assert_eq!(refusal(404, "not_found", "No such page"), UNREACHABLE);
        assert_eq!(refusal(502, "", "x"), UNREACHABLE);
        assert_eq!(refusal(0, OUT_OF_TIME, "x"), SILENT);
        assert_eq!(refusal(404, "DISC404", "There is no disc in this drive."), "There is no disc in this drive.");
        assert_eq!(refusal(403, "DISC403", "This disc is copy-protected."), "This disc is copy-protected.");
        assert_eq!(refusal(403, "DISC403", " "), PLAIN);
    }

    #[test]
    fn pictures_and_sounds_are_asked_for_under_the_session_at_the_size_they_are_seen() {
        let link = link();
        let at = "/api/v2/modules/wittydvd/sessions/s1";
        assert_eq!(
            link.art("s1", 4, "highlight", 7, 3, (1280, 720)),
            format!("{at}/art/4/highlight/7?f=3&w=1280&h=720")
        );
        assert_eq!(link.sound("s1", 5), format!("{at}/sound/5"));
        assert_eq!(link.subpicture("s1", "k 1/2"), format!("{at}/subpic/k%201%2F2"));
        assert_eq!(link.java_frame("s1", 9), format!("{at}/bdj/frame?c=9"));
        assert_eq!(link.stream("/api/v2/x/index.m3u8"), "http://127.0.0.1:9/api/v2/x/index.m3u8");
    }

    #[test]
    fn a_disc_that_opens_after_the_viewer_left_is_nobodys() {
        let session = Session::default();
        assert!(session.opened("a"));
        assert_eq!((session.id(), session.leave(), session.leave()), (Some("a".into()), Some("a".into()), None));
        let gone = Session::default();
        assert_eq!(gone.leave(), None);
        assert!(!gone.opened("b") && gone.id().is_none());
    }
}
