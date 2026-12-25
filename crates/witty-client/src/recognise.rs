//! What was put in the one field a server is added by: an address, a code, a link, an invitation or its file. It only
//! reads, with the readers that each of those already has: nothing is connected to, signed in to or trusted here, and
//! whoever acts on it asks what was asked before.

use std::path::PathBuf;

use url::Url;

use crate::address::{self, Wrong};
use crate::connect::{pad, scan};
use crate::system::links;

/// The most that is read.
pub const LONGEST: usize = 8_192;

/// What the words are.
#[derive(Clone, Debug, PartialEq)]
pub enum Recognised {
    /// A server's address, as the app uses it.
    Address(String),
    /// An address that may not be used, and why.
    Refused(Wrong),
    /// The code a signed-in device shows.
    Code(scan::Link),
    /// A pairing link.
    Pairing(scan::Link),
    /// An invite link to a server that is reached from away.
    Invite(String),
    /// An invitation's file on this device.
    File(PathBuf),
}

impl Recognised {
    /// Whether there is something to do with it.
    pub fn acts(&self) -> bool {
        !matches!(self, Self::Refused(_))
    }

    /// What is said under the field.
    pub fn words(&self) -> String {
        match self {
            Self::Address(url) => format!("A server address: {}", address::host_of(url)),
            Self::Refused(why) => why.to_string(),
            Self::Code(_) => "A code from a signed-in device".into(),
            Self::Pairing(link) => match &link.server {
                Some(server) => format!("A pairing link for {}", address::host_of(server)),
                None => "A pairing link".into(),
            },
            Self::Invite(_) => "An invitation to a server".into(),
            Self::File(path) => {
                let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                format!("An invitation file: {name}")
            }
        }
    }
}

/// What the words are, or `None` when they are none of these.
pub fn recognise(typed: &str) -> Option<Recognised> {
    let text = typed.trim();
    if text.is_empty() || text.len() > LONGEST || text.chars().any(char::is_control) {
        return None;
    }
    if witty_away::looks_like(text) {
        return witty_away::invite(text).map(|_| Recognised::Invite(text.to_owned()));
    }
    let file = match Url::parse(text) {
        Ok(url) if url.scheme() == "file" => url.to_file_path().ok(),
        _ => Some(PathBuf::from(text)).filter(|path| path.is_absolute()),
    };
    if let Some(path) = file {
        return match links::file(path) {
            Some(links::Link::Invitation(path)) => Some(Recognised::File(path)),
            _ => None,
        };
    }
    if text.contains("://") {
        if let Some(link) = scan::parse(text) {
            return Some(Recognised::Pairing(link));
        }
    } else if let Some(link) = code(text) {
        return Some(Recognised::Code(link));
    } else if !plausible(text) {
        return None;
    }
    match address::normalise(text) {
        Ok(url) => Some(Recognised::Address(url)),
        Err(why @ (Wrong::PublicHttp | Wrong::Credentials)) => Some(Recognised::Refused(why)),
        Err(_) => None,
    }
}

/// A code as it is typed: as many letters as the boxes take, of those a code has. A name of a machine can be that too,
/// so it has to look like a code: in capitals, in two halves, or with several digits.
fn code(text: &str) -> Option<scan::Link> {
    let halves: Vec<usize> = text.split([' ', '-']).map(str::len).collect();
    let letters: String = text.chars().filter(|char| !matches!(char, ' ' | '-')).collect();
    let fits =
        letters.len() == pad::LENGTH && letters.chars().all(|char| pad::KEYS.contains(char.to_ascii_uppercase()));
    let looks = !letters.chars().any(|char| char.is_ascii_lowercase())
        || halves == [pad::LENGTH / 2; 2]
        || letters.chars().filter(char::is_ascii_digit).count() >= 3;
    if fits && looks { scan::parse(&letters) } else { None }
}

/// Whether words with no scheme could be an address at all: the reader of addresses takes a number on its own for one.
fn plausible(text: &str) -> bool {
    if text.contains([' ', '?', '#', '\\']) || text.starts_with('/') {
        return false;
    }
    let host = text.split('/').next().unwrap_or(text);
    let numbers = host.split(':').next().unwrap_or(host);
    host.chars().any(char::is_alphabetic) || numbers.split('.').filter(|part| !part.is_empty()).count() == 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_recognised_as_the_app_would_use_it() {
        for (typed, url) in [
            (" media.example ", "https://media.example"),
            ("192.168.1.20", "http://192.168.1.20:9797"),
            ("mediabox:8123", "http://mediabox:8123"),
            ("https://media.example/web", "https://media.example"),
        ] {
            assert_eq!(recognise(typed), Some(Recognised::Address(url.into())), "{typed}");
        }
        assert_eq!(recognise("http://media.example"), Some(Recognised::Refused(Wrong::PublicHttp)));
        assert!(!recognise("sam:pw@media.example").is_some_and(|read| read.acts()));
    }

    #[test]
    fn a_code_and_a_link_are_told_apart() {
        for typed in ["ABCDE-FGHJK", "abcde fghjk", "K7MP2QRS34"] {
            assert!(matches!(recognise(typed), Some(Recognised::Code(link)) if link.server.is_none()), "{typed}");
        }
        let link = "wms://pair?v=1&u=http%3A%2F%2F192.168.1.20%3A8123&c=K7MP2Q";
        assert!(matches!(recognise(link), Some(Recognised::Pairing(_))));
        let page = "https://media.example/pair?code=K7MP2Q";
        assert!(matches!(recognise(page), Some(Recognised::Pairing(_))));
    }

    #[cfg(unix)]
    #[test]
    fn only_an_invitation_is_a_file_to_add_with() {
        let path = format!("/made/up/den.{}", wittyrelay_file::ENDING);
        assert_eq!(recognise(&path), Some(Recognised::File(path.clone().into())));
        assert_eq!(recognise("/etc/passwd"), None);
        assert_eq!(recognise("/made/up/film.mkv"), None);
    }

    #[test]
    fn unknown_input_is_nothing() {
        for typed in [
            "",
            "   ",
            "hello world",
            "javascript:alert(1)",
            "ftp://media.example",
            "wms://pair?v=1",
            "wittymedia://p2p/nothing",
            "wittymedia://item/12",
            "123456",
            "@@@",
            "what?",
        ] {
            assert_eq!(recognise(typed), None, "{typed}");
        }
        assert_eq!(recognise(&"a".repeat(LONGEST + 1)), None);
    }
}
