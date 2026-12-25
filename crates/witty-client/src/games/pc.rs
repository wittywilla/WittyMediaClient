//! A game on someone's own PC, which the PCs' module (WittyRigs) reaches: what works on this device, starting it on the
//! PC, and the stream the module relays from the PC, played on the app's own game screen.

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use witty_client_api::types::LimitFeature;
use witty_game::{Loss, Way};

use super::link::{self, Step, may_play};
use super::wire::{Binding, Control, Controls, Defaults, Layout, Layouts, Placement, Session, Shape};
use super::words::Problem;
use crate::api::games::Refused;
use crate::api::{Api, encode};

/// The module that has the PCs.
pub const MODULE: &str = "wittyrigs";

const USUAL: Duration = Duration::from_secs(20);
/// A PC that sleeps is woken and waited for: two minutes, and the game's own start.
const STARTING: Duration = Duration::from_secs(180);
const ASK: Duration = Duration::from_millis(1500);

/// The item and name of a route that plays a PC's game: the module's play page, or its view.
pub fn route(to: &str) -> Option<(String, String)> {
    let (path, query) = to.split_once('?')?;
    if path != format!("/page/{MODULE}-play") && path != format!("/views/{MODULE}/play") {
        return None;
    }
    let value = |key: &str| {
        let pair = query.split('&').filter_map(|pair| pair.split_once('=')).find(|(name, _)| *name == key);
        pair.map(|(_, value)| crate::modview::decode(value)).unwrap_or_default()
    };
    let item = value("item");
    let good = !item.is_empty() && item.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    good.then(|| (item, value("name")))
}

/// One way to play, as the module offers it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Method {
    /// `client` (on this device), `command`, `intent` or `steps`.
    pub kind: String,
    pub label: String,
    pub note: String,
    pub args: Vec<String>,
    pub package: String,
    pub activity: String,
    pub extras: std::collections::BTreeMap<String, String>,
    pub steps: Vec<String>,
}

/// Where the other app is had.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Install {
    pub name: String,
    pub url: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: String,
    pub title: String,
}

/// The PC a game is on.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rig {
    pub id: i64,
    pub name: String,
    /// It sleeps, and the server knows how to wake it.
    pub can_wake: bool,
}

/// What a device can do about a game.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub rig: Rig,
    pub game: Named,
    pub away: bool,
    pub ready: bool,
    pub message: String,
    pub methods: Vec<Method>,
    pub install: Option<Install>,
    pub setup: Vec<String>,
}

/// Does `then` only when the profile is known to be allowed to play: not knowing is no.
pub fn gated<T>(
    off: Result<Option<&[LimitFeature]>, &str>,
    then: impl FnOnce() -> Result<T, Problem>,
) -> Result<T, Problem> {
    may_play(off)?;
    then()
}

/// What this device calls itself to the module.
pub fn device(tv: bool) -> (&'static str, &'static str) {
    match std::env::consts::OS {
        "windows" => ("desktop", "windows"),
        "macos" => ("desktop", "mac"),
        "android" => ("android", if tv { "androidtv" } else { "android" }),
        "ios" => ("apple", "ios"),
        "tvos" => ("apple", "tvos"),
        _ => ("desktop", "linux"),
    }
}

/// The module's calls for one game.
#[derive(Clone)]
pub struct Pc {
    api: Api,
    pub item: String,
}

impl Pc {
    pub fn new(api: Api, item: String) -> Self {
        Self { api, item }
    }

    fn ask<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        limit: Duration,
    ) -> Result<T, Refused> {
        let path = format!("/api/v2/modules/{MODULE}{path}");
        let bytes = self.api.games_call(limit, method, &path, body)?;
        let bytes = if bytes.is_empty() { bytes::Bytes::from_static(b"null") } else { bytes };
        serde_json::from_slice(&bytes).map_err(|error| {
            log::warn!("The PCs' module's answer to {method} {path}: {error}");
            let words = "The answer about this PC can’t be read. The module or this app may need an update.";
            Refused { status: 200, words: words.into(), body: Value::Null }
        })
    }

    fn may<T>(&self, then: impl FnOnce() -> Result<T, Problem>) -> Result<T, Problem> {
        match self.api.limits() {
            Ok(limits) => gated(Ok(limits.off.as_deref()), then),
            Err(failed) => gated(Err(&failed.words), then),
        }
    }

    fn problem(refused: &Refused) -> Problem {
        let words = if refused.words.is_empty() { "The server didn’t say why." } else { &refused.words };
        if refused.status == 403 {
            return Problem::new("This profile can’t play games right now", words);
        }
        Problem::new("This PC’s game can’t be played now", words).again()
    }

    /// What works on this device. Nothing is started.
    pub fn plan(&self, tv: bool) -> Result<Plan, Problem> {
        let (client, os) = device(tv);
        self.may(|| {
            let path = format!("/games/{}/play", encode(&self.item));
            self.ask("POST", &path, Some(&json!({"client": client, "os": os})), USUAL).map_err(|no| Self::problem(&no))
        })
    }

    /// A long call, with what the PC is at meanwhile. `step` answers whether anyone still waits; when nobody does, the
    /// start is given up, and what still comes of it is marked unwanted.
    fn waited(&self, path: String, body: Value, step: &dyn Fn(Step) -> bool) -> Result<(Value, bool), Refused> {
        let (say, hear) = channel();
        let pc = self.clone();
        std::thread::spawn(move || _ = say.send(pc.ask::<Value>("POST", &path, Some(&body), STARTING)));
        let mut wanted = true;
        loop {
            match hear.recv_timeout(ASK) {
                Ok(answer) => return answer.map(|answer| (answer, wanted)),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(Refused { status: 0, words: "Starting failed.".into(), body: Value::Null });
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            let progress: Value = self.ask("GET", "/start", None, USUAL).unwrap_or_default();
            let words = match progress.get("phase").and_then(Value::as_str) {
                Some("waking") => "Waking the PC…",
                _ => "Starting the game on the PC…",
            };
            if wanted && !step(Step::new(words)) {
                wanted = false;
                _ = self.ask::<Value>("DELETE", "/start", None, USUAL);
            }
        }
    }

    /// Sends a sleeping PC the wake-up signal, and says what the module says of it.
    pub fn wake(&self, rig: i64) -> Result<String, Problem> {
        self.may(|| {
            let path = format!("/rigs/{rig}/wake");
            let done: Value = self.ask("POST", &path, None, USUAL).map_err(|no| Self::problem(&no))?;
            let note = done.get("note").and_then(Value::as_str).unwrap_or_default();
            Ok(if note.is_empty() { "A wake-up signal was sent.".into() } else { note.to_owned() })
        })
    }

    /// Starts the game on the PC, to be picked up there or in another app: what is said of it, and the steps to take.
    pub fn start(&self, step: &dyn Fn(Step) -> bool) -> Result<(String, Vec<String>), Problem> {
        self.may(|| {
            let path = format!("/games/{}/start", encode(&self.item));
            let (done, _) = self.waited(path, json!({}), step).map_err(|no| Self::problem(&no))?;
            let note = done.get("note").and_then(Value::as_str).unwrap_or_default();
            let note = if note.is_empty() { "The game is starting on the PC.".into() } else { note.to_owned() };
            let steps = done.get("steps").and_then(Value::as_array).into_iter().flatten();
            Ok((note, steps.filter_map(Value::as_str).map(str::to_owned).collect()))
        })
    }

    /// Starts the game and a stream of it, at the size of this screen.
    pub fn stream(&self, screen: (u32, u32), step: &dyn Fn(Step) -> bool) -> Result<Session, Problem> {
        self.may(|| {
            let height = screen.1.clamp(720, 1080);
            let width = (u64::from(height) * u64::from(screen.0.max(1)) / u64::from(screen.1.max(1))) as u32;
            let body = json!({"width": width.clamp(960, 3840) & !1, "height": height & !1, "fps": 60});
            let path = format!("/games/{}/stream", encode(&self.item));
            let (answer, wanted) = self.waited(path, body, step).map_err(|no| Self::problem(&no))?;
            let session: Session = serde_json::from_value(answer)
                .map_err(|_| Problem::new("This PC’s game can’t be played now", "The answer can’t be read.").again())?;
            // Whoever left while it started doesn't leave a stream running.
            if !wanted || !step(Step::new("Connecting to this device…")) {
                _ = self.end(&session.id, false);
                return Err(Problem::new("Canceled", ""));
            }
            Ok(session)
        })
    }

    pub fn way(&self, sid: &str) -> Result<Way, Loss> {
        let (_, at) = link::found(self.api.server())?;
        let server = *at.first().ok_or_else(|| Loss::Unreachable("The server has no address.".into()))?;
        let (pc, path) = (self.clone(), format!("/sessions/{}/webrtc", encode(sid)));
        let exchange = move |offer: String| {
            let answer: Value = pc.ask("POST", &path, Some(&json!({"sdp": offer})), USUAL).map_err(link::lost)?;
            let sdp = answer.get("sdp").and_then(Value::as_str).unwrap_or_default().to_owned();
            Ok((Value::Null, sdp))
        };
        Ok(Way::Pc { server, exchange: Box::new(exchange) })
    }

    /// Ends the stream. `quit` closes the game on the PC too.
    pub fn end(&self, sid: &str, quit: bool) -> Result<(), Refused> {
        let how = if quit { "?quit=1" } else { "" };
        self.ask::<Value>("DELETE", &format!("/sessions/{}{how}", encode(sid)), None, USUAL).map(drop)
    }
}

/// Why the PC's stream ended, by the PC's own code.
pub fn ended(code: i64) -> String {
    match code {
        0 => "The game was closed on the PC.".into(),
        -100 => "No picture arrived from the PC. A firewall on it or its network may be in the way.".into(),
        -101 => "The PC stopped sending its picture.".into(),
        -102 => "The PC ended the stream straight away. Check that its screen is on and its encoder works.".into(),
        -103 => "The PC can’t send what is on its screen, as it is protected.".into(),
        other => format!("The stream ended ({other})."),
    }
}

/// A PC's controller as the drawn pad and the controllers see it: the bits of our pad, in a standard layout.
pub fn controls() -> Controls {
    let control = |key: &str, id: u8, label: &str, kind: &str| Control {
        key: key.into(),
        id,
        label: label.into(),
        kind: kind.into(),
        stick: false,
    };
    let list = vec![
        control("dpad", 4, "", "dpad"),
        control("stick", 16, "Stick", "stick"),
        control("a", 0, "A", "face"),
        control("b", 8, "B", "face"),
        control("x", 1, "X", "face"),
        control("y", 9, "Y", "face"),
        control("lb", 10, "LB", "shoulder"),
        control("rb", 11, "RB", "shoulder"),
        control("lt", 12, "LT", "shoulder"),
        control("rt", 13, "RT", "shoulder"),
        control("back", 2, "Back", "meta"),
        control("start", 3, "Start", "meta"),
    ];
    // Each of our bits, and the button of a controller in standard order that presses it.
    let buttons = [(0, 0), (8, 1), (1, 2), (9, 3), (10, 4), (11, 5), (12, 6), (13, 7), (2, 8), (3, 9), (14, 10), (15, 11)]
        .into_iter()
        .chain([(4, 12), (5, 13), (6, 14), (7, 15)])
        .map(|(id, b): (u8, u8)| (id.to_string(), Some(Binding { b: Some(b), ..Binding::default() })));
    let sticks = (0u8..8).map(|half| {
        let d = if half % 2 == 0 { -1 } else { 1 };
        ((16 + half).to_string(), Some(Binding { a: Some(half / 2), d, b: None }))
    });
    let at = |key: &str, x, y, size| (key.to_owned(), Placement { x, y, size, opacity: 0.8, hidden: false });
    let landscape: Layout = [
        at("stick", 0.12, 0.5, 0.26),
        at("dpad", 0.2, 0.8, 0.28),
        at("a", 0.87, 0.82, 0.13),
        at("b", 0.94, 0.68, 0.13),
        at("x", 0.8, 0.68, 0.13),
        at("y", 0.87, 0.54, 0.13),
        at("lb", 0.08, 0.2, 0.15),
        at("lt", 0.08, 0.07, 0.15),
        at("rb", 0.92, 0.2, 0.15),
        at("rt", 0.92, 0.07, 0.15),
        at("back", 0.4, 0.93, 0.13),
        at("start", 0.6, 0.93, 0.13),
    ]
    .into();
    let portrait: Layout = [
        at("stick", 0.22, 0.66, 0.26),
        at("dpad", 0.25, 0.83, 0.3),
        at("a", 0.77, 0.8, 0.15),
        at("b", 0.89, 0.73, 0.15),
        at("x", 0.65, 0.73, 0.15),
        at("y", 0.77, 0.66, 0.15),
        at("lb", 0.11, 0.56, 0.17),
        at("lt", 0.3, 0.56, 0.17),
        at("rb", 0.89, 0.56, 0.17),
        at("rt", 0.7, 0.56, 0.17),
        at("back", 0.4, 0.94, 0.15),
        at("start", 0.6, 0.94, 0.15),
    ]
    .into();
    Controls {
        controls: list,
        // A finger on the picture is the PC's mouse.
        pad: Shape { pointer: true, aim: false },
        defaults: Defaults {
            gamepad: buttons.chain(sticks).collect(),
            touch: Layouts { landscape: Some(landscape), portrait: Some(portrait) },
            ..Defaults::default()
        },
        ..Controls::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_asked_of_a_pc_for_a_profile_that_may_not_play_or_is_not_known_to() {
        for off in [Ok(Some(&[LimitFeature::Games][..])), Err("The server didn't answer.")] {
            let asked = std::cell::Cell::new(false);
            let answer = gated(off, || {
                asked.set(true);
                Ok(())
            });
            assert!(answer.is_err() && !asked.get());
        }
        assert!(gated(Ok(None), || Ok(())).is_ok());
    }

    #[test]
    fn a_play_page_names_its_game() {
        assert_eq!(route("/page/wittyrigs-play?item=7&name=A%20b"), Some(("7".into(), "A b".into())));
        assert_eq!(route("/page/wittyrigs-play?item=../x"), None);
        assert_eq!(route("/page/other-play?item=7"), None);
    }
}
