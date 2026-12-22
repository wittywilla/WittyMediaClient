//! What the app gives the frame around a page: the server's name as it draws it, and the time.

use std::time::{Duration, Instant};

use witty_client_api::types::{NameColour, NameColourKind, NameMarkKind, NamePart as Part, ServerInfo};
use witty_screens::{NameColour as Colour, NamePart, ServerName};

/// The server's name in the parts the frame draws. WittyScreens draws a gradient letter by letter from
/// left to right: one that runs the other way is given turned round. It has no picture for the badge: it gets the name's first letter then.
pub fn server_name(info: &ServerInfo) -> ServerName {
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
        stops: crate::brand::directed(colour.stops.clone().unwrap_or_default(), colour.angle),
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

/// The time as the frame writes it, and when it next changes.
pub fn clock() -> Option<(String, Instant)> {
    let (hour, minute, second) = witty_shell::local_time()?;
    // A moment past the minute, so the time has changed by then.
    let next = Instant::now() + Duration::from_secs(u64::from(60 - second.min(59))) + Duration::from_millis(100);
    Some((format!("{hour:02}:{minute:02}"), next))
}
