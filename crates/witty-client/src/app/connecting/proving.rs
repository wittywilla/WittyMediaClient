//! Whether the server at the address of a kept sign-in is the one the sign-in was made for, found out before anything of
//! the sign-in is sent. Everything that sends a kept sign-in asks here first, and sends it only on [`Outcome::Fine`].

use witty_player::way;

use super::{Offered, Pin, Seen, Trouble, Trusted, Verdict};
use crate::api::Api;
use crate::keep;

/// What is said when it can't be told from away which server answers.
const COME_HOME: &str = "The server that answers isn't the one this device remembers, so nothing was sent to it. Open the app on your home network to check it.";

/// What looking at the server of a kept sign-in found.
pub(crate) enum Outcome {
    /// It proved it is the server the sign-in is for.
    Fine,
    /// It isn't known to be that server: a person looks at it first, and the sign-in isn't sent.
    Ask {
        seen: Seen,
        offered: Offered,
        /// What was remembered of the server that was here, when this one isn't it.
        was: Option<Pin>,
        /// It says it is the server the sign-in is for. Any other is never given the sign-in, whatever the person says.
        same: bool,
    },
    /// It didn't answer, in words.
    Silent(String),
    /// It isn't to be sent anything.
    Refused(String),
}

/// What to do about a server that proved it holds the key it shows.
#[derive(Debug, PartialEq, Eq)]
enum Judged {
    Fine,
    Ask { was: Option<Pin>, same: bool },
    Refuse,
}

/// `known` is the identity the sign-in's server is kept with, empty when there is none; `id` and `verdict` are of the one
/// that answers. A person can only be asked `at_home`, where they reach the server itself: what comes through a
/// connection from away isn't something to be asked about.
fn judge(known: &str, id: &str, verdict: Verdict, trusted: &Trusted, at_home: bool) -> Judged {
    let same = !known.is_empty() && known == id;
    match verdict {
        Verdict::Same if same => Judged::Fine,
        _ if !at_home => Judged::Refuse,
        Verdict::Changed { was } if same || known.is_empty() => Judged::Ask { was: Some(was), same },
        // Nothing to hold it against was kept.
        _ if same || known.is_empty() => Judged::Ask { was: None, same },
        _ => Judged::Ask { was: Some(trusted.pin(known).cloned().unwrap_or_default()), same },
    }
}

/// Looks at the server of a kept sign-in, with nothing of the sign-in sent, and says where it is now. `known` is the
/// identity it is kept with. A server that doesn't answer, or can't say who it is yet, isn't sent the sign-in either:
/// nobody knows who would read it.
pub(crate) fn verify(server: String, known: &str, trusted: &Trusted) -> (Api, Outcome) {
    let away = |server: &str| way::through(server).is_some();
    let (from, was_away) = (server.clone(), away(&server));
    let (api, seen) = Api::reach(server);
    let outcome = match seen {
        Ok(_) if !keep::may_carry(&from, api.server()) => Outcome::Refused(COME_HOME.into()),
        Ok(seen) => match api.challenge(&seen.id) {
            Ok(offered) => {
                let at_home = !was_away && !away(api.server());
                match judge(known, &seen.id, trusted.check(&seen.id, &offered), trusted, at_home) {
                    Judged::Fine => Outcome::Fine,
                    Judged::Ask { was, same } => Outcome::Ask { seen, offered, was, same },
                    Judged::Refuse => Outcome::Refused(COME_HOME.into()),
                }
            }
            Err(words) => Outcome::Refused(words),
        },
        Err(trouble @ (Trouble::Unreachable | Trouble::Offline)) => Outcome::Silent(trouble.words(api.server()).1),
        Err(trouble) => Outcome::Refused(trouble.words(api.server()).1),
    };
    (api, outcome)
}

#[cfg(test)]
mod tests {
    use witty_mock_server::{Challenge, Mock};

    use super::*;

    fn offered(key: &str) -> Offered {
        Offered { fingerprint: format!("print of {key}"), key: key.into() }
    }

    /// Two servers are remembered: "mine", which the sign-in is for, and "other".
    fn trusted() -> Trusted {
        let mut trusted = Trusted::default();
        trusted.trust("mine", "Den", &offered("one"));
        trusted.trust("other", "Attic", &offered("two"));
        trusted
    }

    fn judged(known: &str, id: &str, key: &str, at_home: bool) -> Judged {
        let trusted = trusted();
        judge(known, id, trusted.check(id, &offered(key)), &trusted, at_home)
    }

    #[test]
    fn only_the_server_the_sign_in_is_for_with_its_own_key_is_fine() {
        for at_home in [true, false] {
            assert_eq!(judged("mine", "mine", "one", at_home), Judged::Fine);
            for known in ["mine", "other", "gone", ""] {
                for id in ["mine", "other", "new", ""] {
                    for key in ["one", "two", "three"] {
                        let right = (known, id, key) == ("mine", "mine", "one")
                            || (known, id, key) == ("other", "other", "two");
                        assert_eq!(judged(known, id, key, at_home) == Judged::Fine, right, "{known} {id} {key}");
                    }
                }
            }
        }
    }

    #[test]
    fn another_server_at_the_address_is_asked_about_and_never_given_the_sign_in() {
        let was = trusted().pin("mine").cloned();
        // One never seen, and one that is trusted for itself.
        assert_eq!(judged("mine", "new", "three", true), Judged::Ask { was: was.clone(), same: false });
        assert_eq!(judged("mine", "other", "two", true), Judged::Ask { was, same: false });
        // What was here isn't remembered any more: it is another one all the same.
        assert_eq!(judged("gone", "new", "three", true), Judged::Ask { was: Some(Pin::default()), same: false });
    }

    #[test]
    fn a_changed_key_or_one_that_was_never_kept_is_asked_about() {
        assert_eq!(
            judged("mine", "mine", "three", true),
            Judged::Ask { was: trusted().pin("mine").cloned(), same: true }
        );
        assert_eq!(judged("new", "new", "three", true), Judged::Ask { was: None, same: true });
        // Which server the sign-in is for was never kept.
        assert_eq!(judged("", "mine", "one", true), Judged::Ask { was: None, same: false });
    }

    #[test]
    fn nobody_is_asked_about_a_server_from_away() {
        for (known, id, key) in
            [("mine", "mine", "three"), ("mine", "new", "three"), ("mine", "other", "two"), ("", "mine", "one")]
        {
            assert_eq!(judged(known, id, key, false), Judged::Refuse);
        }
    }

    #[test]
    fn a_server_is_asked_who_it_is_with_nothing_of_the_sign_in() {
        let mock = Mock::start("127.0.0.1:0", None).unwrap();
        mock.identity("AAAA-BBBB-CCCC-DDDD", 1, Challenge::Signs);
        let none = Trusted::default();
        let Outcome::Ask { seen, offered, was: None, same: false } = verify(mock.url(), "", &none).1 else {
            panic!("a server that was never kept is asked about")
        };
        let mut trusted = Trusted::default();
        trusted.trust(&seen.id, &seen.name, &offered);
        assert!(matches!(verify(mock.url(), &seen.id, &trusted).1, Outcome::Fine));
        // It is trusted, and not the one this address was kept for.
        assert!(matches!(verify(mock.url(), "mine", &trusted).1, Outcome::Ask { was: Some(_), same: false, .. }));
        mock.identity("EEEE-FFFF-0000-1111", 2, Challenge::Signs);
        assert!(matches!(verify(mock.url(), &seen.id, &trusted).1, Outcome::Ask { was: Some(_), same: true, .. }));
        mock.identity("AAAA-BBBB-CCCC-DDDD", 1, Challenge::Lies);
        assert!(matches!(verify(mock.url(), &seen.id, &trusted).1, Outcome::Refused(_)));
        assert!(
            mock.seen().iter().all(|asked| asked.ends_with("/api/v2/server") || asked.ends_with("/api/v2/identity"))
        );
    }
}
