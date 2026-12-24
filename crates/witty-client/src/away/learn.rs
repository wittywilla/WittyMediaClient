//! Which server this device dials from away. The id that is dialled is all that says who answers there, so a new one is
//! taken in only one case: from the server itself, asked at its own address and not through any private connection, after
//! it proved the key this device remembers for it, and with this person signed in. Whatever else says there is a new id
//! changes nothing: then the device has to come home, or be invited again.

use super::Known;
use super::wire::Info;
use crate::connect::trust::{Offered, Trusted, Verdict};

/// What comes of the server's word on where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Learned {
    Nothing,
    /// The same server: where it is now.
    Keep(Known),
    /// The server's private connection was set up anew, and this is the new one.
    Renewed(Known),
    /// It was set up anew, and this device knows the server only by an invitation.
    InviteAgain,
    /// It was set up anew, and this device learns the new one at home.
    ComeHome,
}

/// Whether a server that was asked at its own address is the one this device knows by it: `known` is the identity it is
/// kept with, `seen` the one it says now, and `offered` the key it just proved.
pub fn is_the_one(known: &str, seen: &str, trusted: &Trusted, offered: &Offered) -> bool {
    !known.is_empty() && known == seen && trusted.check(seen, offered) == Verdict::Same
}

/// `proved`: the word came from the server at its own address, which [`is_the_one`] had just said yes to. `only_away`:
/// this device knows no address of it at home.
pub fn learn(known: &Known, info: &Info, proved: bool, only_away: bool) -> Learned {
    if !info.enabled || !known.on {
        return Learned::Nothing;
    }
    let Some(id) = info.server_id.as_deref().and_then(witty_away::server_id) else { return Learned::Nothing };
    let mut next = known.clone();
    next.relays = info.static_relays.clone().unwrap_or_default();
    if let Some(addrs) = info.addrs.as_ref().filter(|addrs| !addrs.is_empty()) {
        next.addrs.clone_from(addrs);
    }
    if known.server_id == id {
        return Learned::Keep(next);
    }
    if proved && !only_away {
        next.server_id = id;
        // Where the one before was found says nothing of this one.
        next.addrs = info.addrs.clone().unwrap_or_default();
        return if known.server_id.is_empty() { Learned::Keep(next) } else { Learned::Renewed(next) };
    }
    match (known.server_id.is_empty(), only_away) {
        (true, _) => Learned::Nothing,
        (false, true) => Learned::InviteAgain,
        (false, false) => Learned::ComeHome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up server's id.
    fn id() -> String {
        witty_away::Key::new().unwrap().id
    }

    fn known(id: &str) -> Known {
        Known { server_id: id.into(), addrs: vec!["/old".into()], on: true, port: 4711, ..Known::default() }
    }

    fn info(id: &str) -> Info {
        serde_json::from_value(serde_json::json!({"enabled": true, "serverId": id, "addrs": ["/new"]})).unwrap()
    }

    #[test]
    fn a_new_id_is_taken_only_from_the_proved_server_at_home() {
        let (old, new) = (id(), id());
        let learned = learn(&known(&old), &info(&new), true, false);
        let Learned::Renewed(next) = learned else { panic!("{learned:?}") };
        assert_eq!((next.server_id, next.addrs, next.port), (new.clone(), vec!["/new".to_owned()], 4711));
        // The same word that came any other way changes nothing.
        assert_eq!(learn(&known(&old), &info(&new), false, false), Learned::ComeHome);
        assert_eq!(learn(&known(&old), &info(&new), false, true), Learned::InviteAgain);
        // One that has no address at home can't have been asked there.
        assert_eq!(learn(&known(&old), &info(&new), true, true), Learned::InviteAgain);
    }

    #[test]
    fn a_first_id_wants_the_same_proof() {
        let new = id();
        assert_eq!(learn(&known(""), &info(&new), false, false), Learned::Nothing);
        assert!(matches!(learn(&known(""), &info(&new), true, false), Learned::Keep(next) if next.server_id == new));
    }

    #[test]
    fn the_same_id_only_brings_where_it_is_and_nonsense_brings_nothing() {
        let old = id();
        let kept = learn(&known(&old), &info(&old), false, false);
        assert!(matches!(kept, Learned::Keep(next) if next.server_id == old && next.addrs == ["/new"]));
        assert_eq!(learn(&known(&old), &info("nonsense"), true, false), Learned::Nothing);
        let stopped = Known { on: false, ..known(&old) };
        assert_eq!(learn(&stopped, &info(&id()), true, false), Learned::Nothing);
    }

    #[test]
    fn only_the_server_that_was_there_with_its_own_key_is_the_one() {
        let key = |key: &str| Offered { fingerprint: "AAAA".into(), key: key.into() };
        let mut trusted = Trusted::default();
        trusted.trust("den", "Den", &key("k1"));
        trusted.trust("cabin", "Cabin", &key("k2"));
        assert!(is_the_one("den", "den", &trusted, &key("k1")));
        assert!(!is_the_one("den", "den", &trusted, &key("k2")), "another key");
        // Another server this device trusts too, at the same address on another network.
        assert!(!is_the_one("den", "cabin", &trusted, &key("k2")));
        assert!(!is_the_one("", "den", &trusted, &key("k1")), "nobody knows which it should be");
        assert!(!is_the_one("shed", "shed", &trusted, &key("k3")), "never trusted");
    }
}
