//! What the app asks the TV module, on the addresses the server gives a module: `/api/v2/modules/wittytv/…`. The
//! module's own words come back when it says no, with what can be watched instead, so these calls read the whole answer.

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use ureq::http::Request;
use witty_client_api::types::{CommandRequest, ScreenRequest};

use super::{Api, Bytes, Failed, Http, Transport, encode, params};
use crate::command::Answer;
use crate::livetv::watch::When;
use crate::livetv::{Allowed, Guide, MODULE, Recording, Refusal, Reminder, Timeline, Tuned};
use crate::router::Target;

/// A channel may have to open a tuner and make its first picture.
const TUNING: Duration = Duration::from_secs(45);
const ASKING: Duration = Duration::from_secs(20);
const UNREAD: &str = "The server's answer can't be read. The server or this app may need an update.";

/// A set of channels, as the picker has it.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Set {
    pub id: String,
    pub name: String,
}

impl Api {
    /// Status and body, whatever the status is.
    fn tv_call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        limit: Duration,
    ) -> Result<(u16, Bytes), String> {
        let mut request = Request::builder().method(method).uri(path).header("Accept", "application/json");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {}", token.expose()));
        }
        if body.is_some() {
            request = request.header("Content-Type", "application/json");
        }
        let body = body.map(|body| Bytes::from(body.to_string())).unwrap_or_default();
        let request = request.body(body).map_err(|error| error.to_string())?;
        let http = Http { agent: self.agent.clone(), server: self.server.clone(), limit: Some(limit) };
        let answer = pollster::block_on(http.send(request)).map_err(|error| {
            log::warn!("The TV module didn't answer: {error}");
            "The server can't be reached.".to_owned()
        })?;
        if answer.status() == 401 {
            self.ended.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        Ok((answer.status().as_u16(), answer.into_body()))
    }

    fn tv_path(rest: &str) -> String {
        format!("/api/v2/modules/{MODULE}/{rest}")
    }

    fn tv_read<T: DeserializeOwned>(&self, rest: &str) -> Result<T, String> {
        let (status, body) = self.tv_call("GET", &Self::tv_path(rest), None, ASKING)?;
        if !(200..300).contains(&status) {
            return Err(Refusal::of(status, &body, false).words().to_owned());
        }
        serde_json::from_slice(&body).map_err(|error| {
            log::warn!("{rest} can't be read: {error}");
            UNREAD.to_owned()
        })
    }

    /// Tunes to a channel: as it is now, or from a moment on. `viewer` is this player, which has to say when it leaves.
    pub fn tv_tune(&self, key: &str, when: When, viewer: &str, quality: &str) -> Result<Tuned, Refusal> {
        let (key, viewer, quality) = (encode(key), encode(viewer), encode(quality));
        let tail = format!("viewer={viewer}&quality={quality}&streamToken=1");
        let rest = match when {
            When::Now => format!("tv/{key}/tune?{tail}"),
            When::Past { from, to } if key.starts_with("tun-") => {
                let end = to.map(|to| format!("&end={to}")).unwrap_or_default();
                format!("tv/{key}/catchup?start={from}{end}&{tail}")
            }
            When::Past { from, .. } => format!("tv/{key}/startover?from={from}&{tail}"),
        };
        let (status, body) =
            self.tv_call("GET", &Self::tv_path(&rest), None, TUNING).map_err(Refusal::Unreachable)?;
        if !(200..300).contains(&status) {
            return Err(Refusal::of(status, &body, when.past()));
        }
        let mut tuned: Tuned = serde_json::from_slice(&body).map_err(|error| {
            log::warn!("A channel's answer that can't be read: {error}");
            Refusal::Unreachable(UNREAD.to_owned())
        })?;
        let from = if tuned.stream_url.is_empty() { &tuned.url } else { &tuned.stream_url };
        if from.is_empty() {
            return Err(Refusal::Unreachable("The server didn't say where the channel plays.".into()));
        }
        tuned.stream_url = self.at_this_address(from);
        Ok(tuned)
    }

    /// The server's own address for itself may be one this device can't reach: its files are asked for where the app
    /// reaches it, which is also the only place the sign-in's tickets are sent.
    fn at_this_address(&self, url: &str) -> String {
        let path = url.split_once("://").map_or(url, |(_, rest)| rest.find('/').map_or("/", |at| &rest[at..]));
        self.url(path)
    }

    /// This player has stopped watching, so what was opened for it can be let go of.
    pub fn tv_leave(&self, key: &str, when: When, viewer: &str, quality: &str) {
        let part = match when {
            When::Now => String::new(),
            When::Past { from, .. } if key.starts_with("tun-") => format!("&start={from}"),
            When::Past { .. } => "&shift=1".to_owned(),
        };
        let rest =
            format!("tv/{}/leave?viewer={}&quality={}{part}", encode(key), encode(viewer), encode(quality));
        if let Err(error) = self.tv_call("POST", &Self::tv_path(&rest), None, ASKING) {
            log::warn!("The server didn't hear that a channel was left: {error}");
        }
    }

    /// Changes the size of the picture while it plays. `false`: the channel has to be tuned to again for it.
    pub fn tv_quality(&self, key: &str, viewer: &str, from: &str, to: &str) -> bool {
        let rest =
            format!("tv/{}/quality?viewer={}&quality={}&to={}", encode(key), encode(viewer), encode(from), encode(to));
        self.tv_call("POST", &Self::tv_path(&rest), None, ASKING)
            .is_ok_and(|(status, _)| (200..300).contains(&status))
    }

    /// The channels of a set, with what is on each from one time to another. A set that has gone is every channel.
    pub fn tv_channels(&self, set: &str, from: i64, to: i64) -> Result<Guide, String> {
        let ask = |set: &str| self.tv_read::<Guide>(&format!("guide?from={from}&to={to}&set={}", encode(set)));
        ask(set).or_else(|error| if set.is_empty() { Err(error) } else { ask("") })
    }

    pub fn tv_sets(&self) -> Result<Vec<Set>, String> {
        let found: Value = self.tv_read("tv-sets")?;
        let list = found.as_array().or_else(|| found.get("sets").and_then(Value::as_array));
        let list = list.map(Vec::as_slice).unwrap_or_default();
        Ok(list
            .iter()
            .filter_map(|set| {
                let id = match set.get("id")? {
                    Value::String(id) => id.clone(),
                    Value::Number(id) => format!("set:{id}"),
                    _ => return None,
                };
                Some(Set { id, name: set.get("name").and_then(Value::as_str).unwrap_or_default().to_owned() })
            })
            .collect())
    }

    /// Where the programme that is on at a time begins and ends, and where its breaks are.
    pub fn tv_timeline(&self, key: &str, at: i64) -> Option<Timeline> {
        self.tv_read(&format!("tv/{}/timeline?at={at}", encode(key))).ok()
    }

    /// The recordings there are and that are to come.
    pub fn tv_recordings(&self) -> Result<Vec<Recording>, String> {
        self.tv_read("recordings")
    }

    pub fn tv_reminders(&self) -> Result<Vec<Reminder>, String> {
        self.tv_read("tv/reminders")
    }

    /// How far a title of the library was watched on a channel that counts it.
    pub fn tv_watched(&self, item: i64, position: f64, duration: f64, done: bool) {
        let body = json!({"item": item.to_string(), "position": position, "duration": duration, "done": done});
        if let Err(error) = self.tv_call("PUT", &Self::tv_path("tv/progress"), Some(&body), ASKING) {
            log::warn!("The server didn't hear how far a title was watched: {error}");
        }
    }

    /// What this profile may watch of live TV. Limits that can't be read allow nothing.
    pub fn tv_allowed(&self) -> Allowed {
        match self.limits() {
            Ok(limits) => Allowed::of(Some(&limits)),
            // The server has no limits at all, which it says by not having the call: it still says no by itself.
            Err(failed) => {
                log::warn!("What this profile may watch can't be read: {}", failed.words);
                Allowed::of(None)
            }
        }
    }

    /// A command of the module's, as a button of its pages sends it. What it says, and whether it went wrong.
    pub fn tv_command(&self, op: &str, item: &str, params: Value) -> (String, bool) {
        let request = CommandRequest {
            item: Some(item.to_owned()).filter(|item| !item.is_empty()),
            params: params.as_object().cloned().filter(|params| !params.is_empty()).map(Into::into),
            screen: MODULE.to_owned(),
            section: None,
        };
        match self.command(&format!("{MODULE}:{op}"), &request) {
            Ok(answer) => {
                let Answer { errors, message, tone, .. } = *answer;
                match errors.into_values().next() {
                    Some(wrong) => (wrong, true),
                    None => (message, matches!(tone.as_str(), "warning" | "error")),
                }
            }
            Err(refused) => (refused.words, true),
        }
    }

    fn no_page(words: &str, status: i32) -> Failed {
        Failed { words: words.to_owned(), status, code: String::new(), field: None, current: None }
    }

    /// A page whose route says more than the server's own pages are about, such as the time a guide starts at. The
    /// server's contract has no place for those yet: one that refuses them is asked for the page without.
    pub(super) fn screen_about(&self, target: &Target, body: &ScreenRequest) -> Option<Result<Bytes, Failed>> {
        let known = serde_json::to_value(params(&target.params)).ok()?;
        let more: Vec<_> = target.params.iter().filter(|(name, _)| known.get(name).is_none()).collect();
        if more.is_empty() {
            return None;
        }
        let mut body = serde_json::to_value(body).ok()?;
        let about = body.as_object_mut()?.entry("params").or_insert_with(|| json!({})).as_object_mut()?;
        for (name, value) in more {
            about.insert((*name).to_owned(), value.clone().into());
        }
        let path = format!("/api/v2/screens/{}", encode(&target.page));
        match self.tv_call("POST", &path, Some(&body), ASKING) {
            Ok((200..300, page)) => Some(Ok(page)),
            Ok((400 | 422, _)) => {
                log::warn!("The server has no place for all that {} is about", target.page);
                None
            }
            Ok((status, body)) => {
                Some(Err(Self::no_page(Refusal::of(status, &body, false).words(), i32::from(status))))
            }
            Err(error) => Some(Err(Self::no_page(&error, 0))),
        }
    }
}
