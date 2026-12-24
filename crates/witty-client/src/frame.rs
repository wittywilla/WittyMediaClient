//! What the app gives the frame around a page: the server's name as it draws it, and the time.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use witty_client_api::types::{NameColour, NameColourKind, NameMarkKind, NamePart as Part, ServerInfo};
use witty_scene::{Rgba, Wash};
use witty_screens::{NameColour as Colour, NamePart, ServerName};

/// The server's name in the parts the frame draws. WittyScreens draws a gradient letter by letter from
/// left to right: one that runs the other way is given turned round. It has no picture for the badge: it gets the name's first letter then.
pub fn server_name(info: &ServerInfo) -> ServerName {
    info.version.as_deref().map(version_tag).unwrap_or_default().clone_into(&mut TAG.lock().unwrap_or_else(PoisonError::into_inner));
    let colour = |colour: &NameColour| Colour {
        // What the frame doesn't know, it draws in the text colour.
        kind: match colour.kind {
            NameColourKind::Unknown => NameColourKind::Fg,
            kind => kind,
        }
        .as_str()
        .to_owned(),
        token: colour.token.clone().unwrap_or_default(),
        hex: colour.hex.clone().unwrap_or_default(),
        stops: stops(colour.kind, colour.stops.clone().unwrap_or_default(), colour.angle),
    };
    let part = |part: &Part| NamePart {
        text: part.text.clone(),
        accent: false,
        color: Some(colour(&part.color)),
        bold: part.bold.unwrap_or(false),
    };
    let mark = match info.mark.kind {
        NameMarkKind::Image => String::new(),
        _ => info.mark.shown.clone(),
    };
    ServerName { name: info.name.clone(), parts: info.name_parts.iter().map(part).collect(), mark }
}

/// The gradients that run at an angle WittyScreens can't draw letter by letter, by the colour that marks their text.
static WASHES: Mutex<Vec<Wash>> = Mutex::new(Vec::new());

/// The stops WittyScreens is given. One that runs across goes letter by letter, turned round when it runs to the left.
/// One at any other angle is given as one colour, its first nearly, and the finished scene fills that text with the
/// gradient (see [`washes`]).
fn stops(kind: NameColourKind, stops: Vec<String>, angle: Option<i32>) -> Vec<String> {
    let turned = angle.unwrap_or(90).rem_euclid(360);
    if kind != NameColourKind::Gradient || turned % 180 == 90 || stops.len() < 2 {
        return crate::brand::directed(stops, angle);
    }
    let colours: Vec<[u8; 3]> = stops.iter().filter_map(|stop| crate::brand::rgb(stop)).collect();
    if colours.len() < 2 {
        return stops;
    }
    // A few low bits say which gradient it is: no eye tells them from the first colour.
    let mut hash = DefaultHasher::new();
    (&colours, turned).hash(&mut hash);
    let bits = hash.finish();
    let marker: [u8; 3] = std::array::from_fn(|at| colours[0][at] ^ ((bits >> (at * 3)) as u8 & 7 | 1));
    let mut washes = WASHES.lock().unwrap_or_else(PoisonError::into_inner);
    if !washes.iter().any(|wash| wash.marker == marker) {
        // An editor tries many; the oldest are of no more use.
        if washes.len() >= 32 {
            washes.remove(0);
        }
        let stops = colours.iter().map(|[r, g, b]| Rgba([*r, *g, *b, 255])).collect();
        washes.push(Wash { marker, angle: turned as f32, stops });
    }
    let [r, g, b] = marker;
    vec![format!("#{r:02x}{g:02x}{b:02x}"); 2]
}

/// What a finished scene needs to draw the server's name as it was chosen.
pub fn washes() -> Vec<Wash> {
    WASHES.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The server's version and stage, as every page says it.
static TAG: Mutex<String> = Mutex::new(String::new());

/// "0.10.0-alpha.3" is "WittyMediaServer 0.10.0 ALPHA".
fn version_tag(version: &str) -> String {
    let (number, stage) = version.split_once('-').unwrap_or((version, ""));
    let stage = stage.split(['.', '+']).next().unwrap_or_default().to_uppercase();
    format!("WittyMediaServer {number} {stage}").trim_end().to_owned()
}

/// What the foot of a page says. Empty before a server has said its version.
pub fn tag() -> String {
    TAG.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The time as the frame writes it, and when it next changes.
pub fn clock() -> Option<(String, Instant)> {
    let (hour, minute, second) = witty_shell::local_time()?;
    // A moment past the minute, so the time has changed by then.
    let next = Instant::now() + Duration::from_secs(u64::from(60 - second.min(59))) + Duration::from_millis(100);
    Some((format!("{hour:02}:{minute:02}"), next))
}
