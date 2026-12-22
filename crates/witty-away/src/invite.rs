//! An invite link: `wittymedia://p2p/<server>?s=<secret>&n=<name>&a=<address>...&h=<home>&c=<code>`. Nothing in it is
//! believed further than this: the server's id is what is dialled and proved, the addresses are places to try, and the
//! name is only shown.

use url::Url;

const MOST_ADDRS: usize = 12;

#[derive(Clone, PartialEq, Eq)]
pub struct Invite {
    pub server: String,
    pub secret: String,
    pub name: String,
    pub addrs: Vec<String>,
    /// The server's address at home and a code to sign in with there, when the link has both.
    pub home: Option<(String, String)>,
}

impl std::fmt::Debug for Invite {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Invite").field("server", &self.server).field("name", &self.name).finish_non_exhaustive()
    }
}

/// Whether the words are meant as an invite, a good one or not.
pub fn looks_like(words: &str) -> bool {
    words.trim_start().get(..16).is_some_and(|start| start.eq_ignore_ascii_case("wittymedia://p2p"))
}

/// Reads an invite link. `None` when it isn't one that can be used.
pub fn invite(words: &str) -> Option<Invite> {
    if words.len() > 8_192 || !looks_like(words) {
        return None;
    }
    let link = Url::parse(words.trim()).ok()?;
    if link.host_str() != Some("p2p") {
        return None;
    }
    let server = crate::server_id(link.path().trim_matches('/'))?;
    let first = |key: &str| link.query_pairs().find(|(name, _)| name == key).map(|(_, value)| value.into_owned());
    let secret = first("s").filter(|secret| {
        (16..=64).contains(&secret.len()) && secret.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })?;
    let addrs = link
        .query_pairs()
        .filter(|(name, value)| name == "a" && value.len() <= 400 && value.starts_with('/'))
        .map(|(_, value)| value.into_owned())
        .take(MOST_ADDRS)
        .collect();
    let home = first("h").and_then(|home| at_home(&home)).zip(first("c").filter(|code| code.len() <= 40));
    Some(Invite { server, secret, name: shown(&first("n").unwrap_or_default()), addrs, home })
}

/// A web address with a host and maybe a port, and nothing else.
fn at_home(text: &str) -> Option<String> {
    let url = Url::parse(text).ok().filter(|_| text.len() <= 200)?;
    let plain = matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.path() == "/";
    plain.then(|| url.as_str().trim_end_matches('/').to_owned())
}

/// A name from a link, without what is invisible or turns text around.
fn shown(name: &str) -> String {
    let hidden = |c: &char| {
        c.is_control()
            || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    };
    name.trim().chars().filter(|c| !hidden(c)).take(80).collect::<String>().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> String {
        crate::Key::new().unwrap().id
    }

    #[test]
    fn a_link_is_read_with_the_places_it_names() {
        let server = server();
        let link = format!(
            " wittymedia://p2p/{server}?s=abcdefghijklmnop&n=Home%20%E2%80%AE&a=%2Fip4%2F192.0.2.1%2Ftcp%2F24000&a=bad\
             &h=http%3A%2F%2F192.0.2.1%3A8000&c=ABC234"
        );
        let read = invite(&link).unwrap();
        assert_eq!((read.server.as_str(), read.name.as_str()), (server.as_str(), "Home"));
        assert_eq!(read.addrs, ["/ip4/192.0.2.1/tcp/24000"]);
        assert_eq!(read.home, Some(("http://192.0.2.1:8000".into(), "ABC234".into())));
        assert!(!format!("{read:?}").contains("abcdefghijklmnop"));
    }

    #[test]
    fn what_is_no_invite_is_refused() {
        let server = server();
        for bad in [
            "https://example.com".to_owned(),
            "wittymedia://p2p/nobody?s=abcdefghijklmnop".to_owned(),
            format!("wittymedia://p2p/{server}"),
            format!("wittymedia://p2p/{server}?s=short"),
            format!("wittymedia://p2p/{server}?s=abcdefghijklmnop!"),
        ] {
            assert_eq!(invite(&bad), None, "{bad}");
        }
    }
}
