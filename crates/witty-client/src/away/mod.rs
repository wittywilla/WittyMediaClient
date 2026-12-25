//! Reaching the person's own server from away from home. The node that does it is `witty-away`; here is what the app and
//! the server say to each other about it, what is kept for each server, and what the screen holds.

#[cfg(target_vendor = "apple")]
mod bonjour;
pub mod giving;
pub mod helper;
pub mod invite_pages;
pub mod learn;
pub mod making;
pub mod opening;
pub mod pages;
pub mod pictures;
pub mod showing;
pub mod wire;

use serde::{Deserialize, Serialize};
use witty_away::{Limits, Path};
use witty_player::way::Fault;

/// What is kept for a server that can be reached from away. The device's key is in the secret store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Known {
    /// The id the server proves, which is what is dialled.
    pub server_id: String,
    /// Where it was found last.
    pub addrs: Vec<String>,
    /// The owner's relays.
    pub relays: Vec<String>,
    /// The port on this device that was used last.
    pub port: u16,
    /// Off, this device doesn't try: the person stopped it.
    pub on: bool,
}

/// The same, with what a relay allows after it, when the node said.
pub fn said(path: Path, limits: Option<Limits>) -> String {
    let words = words(path);
    let (Path::Relayed, Some(limits)) = (path, limits) else { return words.to_owned() };
    let rate = limits.kbps.map(|kbps| format!("{} Mbit/s", crate::music::number(f64::from(kbps) / 1000.0)));
    let tall = limits.height.map(|height| format!("{height}p"));
    let most: Vec<String> = [rate, tall].into_iter().flatten().collect();
    if most.is_empty() { words.to_owned() } else { format!("{words} (up to {})", most.join(", ")) }
}

/// Why a server didn't take an invitation or a code, in words, where it gave none of its own.
pub fn refusal(reason: &str) -> String {
    match reason {
        "wrong" => "The server doesn't know that invitation. Ask for a new one.",
        "used" => "That invitation was used already. Ask for a new one.",
        "expired" => "That invitation ran out. Ask for a new one.",
        "too-many-tries" => "There were too many tries. Wait a few minutes, then ask for a new one.",
        "off" => "Private connections are turned off on that server.",
        "unreachable" => "The server wasn't reached. Check that it is switched on, then try again.",
        _ => "The server didn't take it. Ask for a new one.",
    }
    .into()
}

/// The few words that stand at the top of every page while the server is reached from away.
pub const fn short(path: Path) -> &'static str {
    match path {
        Path::Local => "Away connection · same network",
        Path::Direct => "Away, direct",
        Path::Relayed => "Away, through a relay",
        Path::Offline => "Away · reconnecting",
        Path::Connecting => "Away · connecting",
    }
}

/// The same while the connection has an answer of its own for what is asked.
pub const fn short_fault(fault: Fault) -> Option<&'static str> {
    match fault {
        Fault::NotListed => Some("Away · needs a new invitation"),
        Fault::Starting => Some("Away · the server is starting"),
        // How the connection is says it already.
        Fault::Away => None,
    }
}

/// What is said when the way changes while the app is used.
pub const fn changed(relayed: bool) -> &'static str {
    if relayed {
        "Now connected through a relay. Movies may be smaller."
    } else {
        "Now connected directly to your server."
    }
}

/// How the address of a server that this device knows only from away begins. It is a name of its own for each server,
/// and leads nowhere without a connection.
const ONLY_AWAY: &str = "http://p2p-";

/// The address a server goes by in the app when nothing but its id is known.
pub fn address_of(server_id: &str) -> String {
    let id = server_id.to_ascii_lowercase();
    let from = id.len().saturating_sub(16);
    format!("{ONLY_AWAY}{}.localhost", id.get(from..).unwrap_or(&id))
}

/// Whether a server has no address at home that this device knows of.
pub fn only_away(address: &str) -> bool {
    address.starts_with(ONLY_AWAY) && address.ends_with(".localhost")
}

/// How the server is reached now, in words.
pub const fn words(path: Path) -> &'static str {
    match path {
        Path::Local => "Private connection · same network",
        Path::Direct => "Private connection · direct",
        Path::Relayed => "Private connection · through a relay, which may be slower",
        Path::Offline => "Private connection · reconnecting",
        Path::Connecting => "Private connection · connecting",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_known_only_from_away_has_an_address_of_its_own() {
        let address = address_of("12D3KooWMadeUpServerForTestsOnly");
        assert_eq!(address, "http://p2p-rverfortestsonly.localhost");
        assert!(only_away(&address));
        assert!(!only_away("http://p2p-home.example"));
        assert_eq!(crate::address::normalise(&address).unwrap(), address);
        let limits = Some(Limits { kbps: Some(4_000), height: Some(720) });
        assert!(said(Path::Relayed, limits).ends_with("(up to 4 Mbit/s, 720p)"));
        assert_eq!(said(Path::Direct, limits), words(Path::Direct));
        assert_eq!(said(Path::Relayed, Some(Limits::default())), words(Path::Relayed));
    }
}
