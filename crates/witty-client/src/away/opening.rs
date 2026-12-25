//! A `.wittyrelay` file that somebody opened, or that a phone handed to this television: what it says, whether its server
//! is one this device knows, and the one way to its secret, which is the person's yes. The file is read by
//! `wittyrelay-file` and by nothing else. Its signature says that nobody changed it, never who made it, so nothing here
//! calls a server "verified".

use wittyrelay_file::{Bad, Contents, Kind};

/// The most of a name that is shown.
const LONGEST: usize = 60;

/// What is said of a file that is for a server.
pub const FOR_A_SERVER: &str =
    "This file is for a server, not for an app. Open it on your server, under Away from home, Add a relay.";

/// A name that came from somewhere else, as it can be shown: with nothing in it that turns the words around it.
pub fn shown(name: &str) -> String {
    let turns = |c: &char| matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let plain: String = name.chars().filter(|c| !turns(c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    plain.chars().take(LONGEST).collect()
}

/// A server this device has used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub name: String,
    /// Its ID for private connections, where this device ever learned it.
    pub id: Option<String>,
}

/// What this device knows of the server a file is from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It has been used here: the ID is the same.
    Known,
    New,
    /// Another server than one that is known here and is called almost the same.
    NotYours(String),
    /// A server that is known here is called the same, and whether it is this one can't be told.
    Unsure(String),
}

impl Standing {
    pub fn of(id: &str, name: &str, used: &[Used]) -> Self {
        if used.iter().any(|one| one.id.as_deref() == Some(id)) {
            return Self::Known;
        }
        let mut alike = used.iter().filter(|one| wittyrelay_file::look_alike(name, &one.name)).collect::<Vec<_>>();
        // One that is certainly another says more than one that may be.
        alike.sort_by_key(|one| one.id.is_none());
        match alike.first() {
            Some(one) if one.id.is_some() => Self::NotYours(shown(&one.name)),
            Some(one) => Self::Unsure(shown(&one.name)),
            None => Self::New,
        }
    }

    /// What is said of it before anybody says yes.
    pub fn warning(&self) -> Option<String> {
        match self {
            Self::Known => None,
            Self::New => Some("This is a new server for you.".into()),
            Self::NotYours(name) => {
                Some(format!("This is NOT your server {name}, though it is called almost the same."))
            }
            Self::Unsure(name) => Some(format!(
                "This is a new server for this device, as far as it can tell. It is called almost the same as your server \
                 {name}: ask whoever sent it whether it is the same one."
            )),
        }
    }

    /// It deserves a loud word, and not a quiet one.
    pub fn loud(&self) -> bool {
        matches!(self, Self::NotYours(_) | Self::Unsure(_))
    }
}

/// What is shown to the server once the person said yes. It can't be printed.
pub struct Pass {
    pub server: String,
    pub name: String,
    pub from: String,
    pub addrs: Vec<String>,
    pub secret: String,
}

/// An invitation that was read, and that nobody has said yes to. The server in it hasn't been contacted.
pub struct Offer {
    contents: Contents,
    pub standing: Standing,
}

impl Offer {
    /// `Err` is what is said, and the end of it: there is no "try anyway".
    pub fn new(contents: Contents, used: &[Used]) -> Result<Self, String> {
        if contents.kind != Kind::Invite {
            return Err(FOR_A_SERVER.into());
        }
        if contents.invite.is_none() || witty_away::server_id(&contents.server.id).is_none() {
            return Err(Bad::Damaged.to_string());
        }
        let standing = Standing::of(&contents.server.id, &contents.server.name, used);
        Ok(Self { contents, standing })
    }

    pub fn server(&self) -> String {
        let name = shown(&self.contents.server.name);
        if name.is_empty() { "a server without a name".into() } else { name }
    }

    pub fn from(&self) -> String {
        let from = shown(&self.contents.from);
        if from.is_empty() { "someone who gave no name".into() } else { from }
    }

    pub fn profile(&self) -> String {
        self.contents.invite.as_ref().map(|invite| shown(&invite.profile)).unwrap_or_default()
    }

    pub fn administrator(&self) -> bool {
        self.contents.invite.as_ref().is_some_and(|invite| invite.administrator)
    }

    /// When it runs out, in Unix seconds.
    pub fn until(&self) -> i64 {
        self.contents.invite.as_ref().map_or(0, |invite| invite.until)
    }

    /// The person said yes: from here on the server may be contacted.
    pub fn accept(self) -> Option<Pass> {
        let (server, name, from) = (self.contents.server.id.clone(), self.server(), self.from());
        let secret = self.contents.invite?.secret;
        Some(Pass { server, name, from, addrs: self.contents.addrs, secret })
    }
}

/// How asking a server to be let in stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The server is being reached.
    Reaching,
    /// Somebody there has to say yes. The six digits to tell them.
    Waiting(String),
    Failed {
        words: String,
        /// The same invitation may work in a moment: the server never saw it.
        again: bool,
    },
}

/// What the server's answer to an invitation comes to.
#[derive(Clone, PartialEq, Eq)]
pub enum Said {
    /// It let this device in: the code signs it in, once, and these are the ways to it.
    In {
        code: String,
        addrs: Vec<String>,
    },
    Entry(Entry),
}

pub fn answered(answer: super::helper::Answer) -> Said {
    let failed = |words: String, again| Said::Entry(Entry::Failed { words, again });
    if answer.ok {
        // A yes with no way to sign in is none.
        return if answer.code.is_empty() {
            failed(
                "The server let this device in and gave it no code to sign in with. Ask for a new one.".into(),
                false,
            )
        } else {
            Said::In { code: answer.code, addrs: answer.addrs }
        };
    }
    if answer.reason == "waiting" {
        let digits = answer.number.len() == 6 && answer.number.bytes().all(|b| b.is_ascii_digit());
        return if digits {
            Said::Entry(Entry::Waiting(answer.number))
        } else {
            failed("The server's answer can't be read. Ask for a new one.".into(), false)
        };
    }
    let words = sentence(&answer.error);
    let words = if words.is_empty() { super::refusal(&answer.reason) } else { words };
    let new = if words.to_lowercase().contains("ask for a new one") { "" } else { " Ask for a new one." };
    failed(format!("{words}{new}"), answer.reason == "unreachable")
}

/// Words of a server's or the helper's, as they can be shown.
pub fn sentence(words: &str) -> String {
    let plain: String = words.chars().map(|c| if c.is_control() { ' ' } else { c }).take(400).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
pub mod tests {
    use base64::Engine;
    use ed25519_dalek::{Signer, SigningKey};
    use wittyrelay_file::{Invitation, Server};

    use super::super::helper::Answer;
    use super::*;

    /// The ID of the server with this key: a libp2p ID of an Ed25519 key.
    pub fn id_of(key: &SigningKey) -> String {
        let mut bytes = vec![0x00, 0x24, 0x08, 0x01, 0x12, 0x20];
        bytes.extend(key.verifying_key().to_bytes());
        base58(&bytes)
    }

    fn base58(bytes: &[u8]) -> String {
        const LETTERS: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
        let mut digits: Vec<u32> = vec![0];
        for byte in bytes {
            let mut carry = u32::from(*byte);
            for digit in &mut digits {
                carry += *digit << 8;
                *digit = carry % 58;
                carry /= 58;
            }
            while carry > 0 {
                digits.push(carry % 58);
                carry /= 58;
            }
        }
        let zeros = bytes.iter().take_while(|byte| **byte == 0).count();
        let ones = std::iter::repeat_n('1', zeros);
        ones.chain(digits.iter().rev().map(|digit| char::from(LETTERS[*digit as usize]))).collect()
    }

    pub fn contents(key: &SigningKey) -> Contents {
        Contents {
            kind: Kind::Invite,
            server: Server { id: id_of(key), name: "Den".into(), ..Server::default() },
            addrs: vec!["/ip4/192.0.2.7/tcp/4001".into()],
            invite: Some(Invitation {
                secret: "made-up-secret-1234".into(),
                until: 2_000_000_000,
                uses: 1,
                asks: true,
                profile: "Kim".into(),
                administrator: false,
            }),
            relay: None,
            from: "Sam".into(),
            made: 1_900_000_000,
            protected: false,
            must: Vec::new(),
        }
    }

    pub fn file(key: &SigningKey, password: Option<&str>) -> Vec<u8> {
        contents(key).write(password, |words| key.sign(words).to_bytes()).expect("a file")
    }

    /// The offer of a file without a password.
    pub fn opened(file: &[u8], used: &[Used]) -> Result<Offer, String> {
        match wittyrelay_file::open(file) {
            Ok(wittyrelay_file::Opened::Open(contents)) => Offer::new(*contents, used),
            Ok(wittyrelay_file::Opened::Locked(_)) => Err("locked".into()),
            Err(bad) => Err(bad.to_string()),
        }
    }

    pub fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    #[test]
    fn a_file_says_whose_it_is_and_gives_its_secret_only_for_a_yes() {
        let offer = opened(&file(&key(1), None), &[]).ok().expect("an offer");
        assert_eq!((offer.server(), offer.from(), offer.profile()), ("Den".into(), "Sam".into(), "Kim".into()));
        assert_eq!(offer.standing, Standing::New);
        let pass = offer.accept().expect("a pass");
        assert_eq!((pass.server, pass.secret.as_str()), (id_of(&key(1)), "made-up-secret-1234"));
    }

    #[test]
    fn a_file_that_was_changed_or_is_locked_or_for_a_server_is_refused() {
        let good = file(&key(1), None);
        let mut changed = good.clone();
        let at = good.windows(3).position(|part| part == b"Den").expect("its name");
        changed[at] = b'P';
        assert_eq!(opened(&changed, &[]).err(), Some(Bad::Damaged.to_string()));
        assert!(opened(&file(&key(1), Some("six made up words go here")), &[]).is_err());
        assert!(opened(b"hello", &[]).is_err());
        let relay = Contents { kind: Kind::Relay, ..contents(&key(1)) };
        assert_eq!(Offer::new(relay, &[]).err().as_deref(), Some(FOR_A_SERVER));
        assert!(Offer::new(Contents { invite: None, ..contents(&key(1)) }, &[]).is_err());
        // What was typed on the way in base64 comes to the same bytes.
        let text = base64::engine::general_purpose::STANDARD.encode(&good);
        assert!(super::super::showing::bytes_of(&text).is_some_and(|bytes| bytes == good));
    }

    #[test]
    fn a_server_with_a_familiar_name_and_another_id_is_said_to_be_another() {
        let (mine, other) = (id_of(&key(1)), id_of(&key(2)));
        let used = |id: Option<&String>| vec![Used { name: "Den".into(), id: id.cloned() }];
        assert_eq!(Standing::of(&mine, "Den", &used(Some(&mine))), Standing::Known);
        assert_eq!(Standing::of(&other, "DEN", &used(Some(&mine))), Standing::NotYours("Den".into()));
        // A letter that only looks the same.
        assert_eq!(Standing::of(&other, "D\u{0435}n", &used(Some(&mine))), Standing::NotYours("Den".into()));
        assert_eq!(Standing::of(&other, "Den", &used(None)), Standing::Unsure("Den".into()));
        assert_eq!(Standing::of(&other, "Cabin", &used(Some(&mine))), Standing::New);
        for standing in [Standing::New, Standing::NotYours("Den".into()), Standing::Unsure("Den".into())] {
            assert!(!standing.warning().expect("a warning").to_lowercase().contains("verified"));
        }
    }

    #[test]
    fn only_a_whole_yes_lets_this_device_in() {
        let answer = |ok, reason: &str, number: &str, code: &str| Answer {
            ok,
            reason: reason.into(),
            number: number.into(),
            code: code.into(),
            ..Answer::default()
        };
        assert!(matches!(answered(answer(true, "", "", "abc")), Said::In { .. }));
        assert!(matches!(answered(answer(true, "", "", "")), Said::Entry(Entry::Failed { again: false, .. })));
        assert!(answered(answer(false, "waiting", "123456", "abc")) == Said::Entry(Entry::Waiting("123456".into())));
        for number in ["", "12345", "12a456", "1234567"] {
            assert!(matches!(answered(answer(false, "waiting", number, "")), Said::Entry(Entry::Failed { .. })));
        }
        for reason in ["used", "expired", "refused", "wrong", "turned-away", "something new"] {
            let said = answered(Answer { error: "No.".into(), ..answer(false, reason, "", "abc") });
            let Said::Entry(Entry::Failed { words, again }) = said else { panic!("{reason} let it in") };
            assert_eq!((words.as_str(), again), ("No. Ask for a new one.", false));
        }
        assert!(matches!(
            answered(answer(false, "unreachable", "", "")),
            Said::Entry(Entry::Failed { again: true, .. })
        ));
    }

    #[test]
    fn names_from_elsewhere_cannot_turn_the_words_around_them() {
        assert_eq!(shown("De\u{202e}n\n  is\u{200b} safe"), "Den is safe");
        assert_eq!(shown(&"x".repeat(500)).len(), LONGEST);
    }
}
