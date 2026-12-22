//! Reaching the person's own server from away from home. The node that does it is `witty-away`; here is what the app and
//! the server say to each other about it, what is kept for each server, and what the screen holds.

pub mod pages;
pub mod wire;

use serde::{Deserialize, Serialize};
use witty_away::Path;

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
        assert_eq!(address, "http://p2p-erverfortestsonly.localhost");
        assert!(only_away(&address));
        assert!(!only_away("http://p2p-home.example"));
        assert_eq!(crate::address::normalise(&address).unwrap(), address);
    }
}
