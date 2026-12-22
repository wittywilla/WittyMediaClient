//! The question for networks that keep multicast back but let broadcast through: a few bytes to everyone on UDP port 9797,
//! which each server answers straight back (the server's CLIENT-API.md, "Finding a server"). Apple's systems ask for
//! leave from Apple to send one, so there it isn't sent.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use serde::Deserialize;

use super::{Found, Rules, make};

pub const QUESTION: &[u8] = b"WMS-DISCOVER/1";
pub const EVERYONE: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, 9797));

#[derive(Deserialize)]
struct Answer {
    service: String,
    id: String,
    #[serde(default)]
    name: String,
    api: u32,
    port: u16,
    #[serde(default)]
    tls: bool,
}

/// The server that answered, at the address the answer came from: what it says of itself can't point somewhere else.
pub fn parse(packet: &[u8], from: SocketAddr, rules: Rules) -> Option<Found> {
    if packet.first() != Some(&b'{') {
        return None;
    }
    let SocketAddr::V4(from) = from else { return None };
    let answer: Answer = serde_json::from_slice(packet).ok()?;
    if answer.service != "wittymediaserver" || answer.api.to_string() != super::API {
        return None;
    }
    make(&answer.id, &answer.name, *from.ip(), answer.port.into(), answer.tls, rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(words: &str, from: [u8; 4]) -> Option<Found> {
        parse(words.as_bytes(), SocketAddr::from((from, 9797)), Rules::default())
    }

    #[test]
    fn an_answer_is_a_server_at_the_address_it_came_from() {
        let good = r#"{"service":"wittymediaserver","id":"0123456789abcdef","name":"Den","version":"0.10","api":2,"port":9797,"tls":false}"#;
        let found = heard(good, [192, 168, 1, 20]).unwrap();
        assert_eq!((found.name.as_str(), found.url.as_str()), ("Den", "http://192.168.1.20:9797"));
        assert_eq!(heard(good, [8, 8, 8, 8]), None, "not from home");
        assert_eq!(heard(&good.replace("wittymediaserver", "another"), [192, 168, 1, 20]), None);
        assert_eq!(heard(&good.replace("\"api\":2", "\"api\":1"), [192, 168, 1, 20]), None);
        assert_eq!(heard("WMS-DISCOVER/1", [192, 168, 1, 20]), None, "our own question isn't an answer");
        assert_eq!(heard("{", [192, 168, 1, 20]), None);
    }
}
