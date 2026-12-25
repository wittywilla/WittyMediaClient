//! What a typed address means, and where plain HTTP may go. Every case in `shared/data/connection-cases.json` is a test
//! here, with one difference: a public name typed with no scheme is an `https` address, and not a mistake.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

const PORT: u16 = 9797;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Empty,
    Scheme,
    Credentials,
    Invalid,
    /// Plain HTTP to somewhere that isn't at home would send the sign-in in the open.
    PublicHttp,
}

impl std::fmt::Display for Wrong {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::Empty => "Type your server's address.",
            Self::Scheme => "The address has to start with http:// or https://, or with neither.",
            Self::Credentials => "Leave the name and password out of the address.",
            Self::Invalid => "That doesn't look like an address. Try something like 192.168.1.20.",
            Self::PublicHttp => {
                "That server isn't on your home network, so its address has to start with https://. With http:// anyone on the way could read your password."
            }
        })
    }
}

/// An address as a person reads it: without the scheme.
pub fn host_of(url: &str) -> String {
    url.split_once("://").map_or(url, |(_, rest)| rest).to_owned()
}

/// The address to use for what someone typed.
pub fn normalise(typed: &str) -> Result<String, Wrong> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(Wrong::Empty);
    }
    // The name the app itself gives a server it knows only from away (`away::address_of`), which never leaves the
    // device.
    let own = typed.strip_prefix("http://p2p-").and_then(|rest| rest.strip_suffix(".localhost"));
    if own.is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric())) {
        return Ok(typed.to_owned());
    }
    let bare_v6 = typed.parse::<Ipv6Addr>().is_ok();
    let (rest, scheme) = match typed.split_once("://") {
        _ if bare_v6 => (format!("[{typed}]"), None),
        Some((scheme, rest)) => {
            let known = ["http", "https"].into_iter().find(|known| scheme.eq_ignore_ascii_case(known));
            (rest.to_owned(), Some(known.ok_or(Wrong::Scheme)?))
        }
        // `name:port` is an address; `javascript:` and the like aren't.
        None => match typed.split_once(':') {
            Some((_, port))
                if !typed.starts_with('[')
                    && !port.starts_with(|c: char| c.is_ascii_digit())
                    && !port.contains('@') =>
            {
                return Err(Wrong::Scheme);
            }
            _ => (typed.to_owned(), None),
        },
    };
    let read = |scheme: &str| {
        let url = Url::parse(&format!("{scheme}://{rest}")).map_err(|_| Wrong::Invalid)?;
        if !url.username().is_empty() || url.password().is_some() {
            return Err(Wrong::Credentials);
        }
        Ok(url)
    };
    let refused = |url: &Url| url.host().is_none_or(|host| plain_http(&host, None) == Plain::Refused);
    let url = match scheme {
        Some(scheme) => {
            let url = read(scheme)?;
            if scheme == "http" && refused(&url) {
                return Err(Wrong::PublicHttp);
            }
            url
        }
        None => {
            let mut url = read("http")?;
            if refused(&url) {
                // Out on the internet, HTTPS is what there is, at its own port unless one was typed.
                url = read("https")?;
            } else if url.port().is_none() {
                url.set_port(Some(PORT)).map_err(|()| Wrong::Invalid)?;
            }
            url
        }
    };
    Ok(url.origin().ascii_serialization())
}

/// The same server over HTTPS. The usual port of a server at home speaks plain HTTP, so it isn't kept.
pub fn secured(server: &str) -> Option<String> {
    let mut url = Url::parse(server).ok()?;
    if url.port() == Some(PORT) {
        url.set_port(None).ok()?;
    }
    url.set_scheme("https").ok()?;
    Some(url.origin().ascii_serialization())
}

/// Whether plain HTTP, which anyone on the way can read, may go somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plain {
    Allowed,
    Refused,
    /// The name could be at home. Only the address it leads to says so.
    WhenFound,
}

/// The one rule about plain HTTP: it goes to private, loopback and link-local addresses, written as such or found under a
/// name that only a home network gives out (one with no dots, or one that ends in `.local`). `found` is an address that
/// the name led to, once it has been looked up. A name of the internet never gets plain HTTP, wherever it leads: the
/// next time it may lead somewhere else.
pub fn plain_http(host: &Host<&str>, found: Option<IpAddr>) -> Plain {
    let at = match host {
        Host::Ipv4(address) => Some(IpAddr::V4(*address)),
        Host::Ipv6(address) => Some(IpAddr::V6(*address)),
        Host::Domain(name) if name.contains('.') && !name.ends_with(".local") => return Plain::Refused,
        Host::Domain(_) => found,
    };
    match at {
        None => Plain::WhenFound,
        Some(at) if is_home_ip(at) => Plain::Allowed,
        Some(_) => Plain::Refused,
    }
}

/// Whether a server's address is one of a home network, as far as it is written so.
pub fn at_home(server: &str) -> bool {
    let Ok(url) = url::Url::parse(server) else { return false };
    match url.host() {
        Some(Host::Domain(name)) => !name.contains('.') || name.ends_with(".local"),
        Some(Host::Ipv4(address)) => is_home_ip(IpAddr::V4(address)),
        Some(Host::Ipv6(address)) => is_home_ip(IpAddr::V6(address)),
        None => false,
    }
}

fn is_home_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local() || is_shared(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_home_ip(IpAddr::V4(v4)),
            None => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
        },
    }
}

/// 100.64.0.0/10, which private networks between someone's own devices use.
fn is_shared(address: Ipv4Addr) -> bool {
    let [a, b, ..] = address.octets();
    a == 100 && (64..128).contains(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_cases() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../shared/data/connection-cases.json")).unwrap();
        for case in cases["cases"].as_array().unwrap() {
            let typed = case["input"].as_str().unwrap();
            let expected = match case["error"].as_str() {
                None => Ok(case["url"].as_str().unwrap().to_owned()),
                Some("empty") => Err(Wrong::Empty),
                Some("scheme") => Err(Wrong::Scheme),
                Some("credentials") => Err(Wrong::Credentials),
                Some("invalid") => Err(Wrong::Invalid),
                // Typed with no scheme, it is an address of the internet.
                Some("public-http") if !typed.contains("://") => {
                    let host = if typed.contains("::") { format!("[{typed}]") } else { typed.to_owned() };
                    Ok(Url::parse(&format!("https://{host}")).unwrap().origin().ascii_serialization())
                }
                Some("public-http") => Err(Wrong::PublicHttp),
                Some(other) => panic!("a new kind of error: {other}"),
            };
            assert_eq!(normalise(typed), expected, "{typed:?}");
        }
    }

    #[test]
    fn a_public_name_is_https_and_keeps_a_port_that_was_typed() {
        for (typed, url) in [
            ("media.example.com", "https://media.example.com"),
            ("media.example.com:8443", "https://media.example.com:8443"),
            ("media.example.com:80", "https://media.example.com:80"),
            ("media.example.com/watch", "https://media.example.com"),
            ("203.0.113.9", "https://203.0.113.9"),
            ("2001:db8::9", "https://[2001:db8::9]"),
        ] {
            assert_eq!(normalise(typed).as_deref(), Ok(url), "{typed}");
        }
        assert_eq!(normalise("http://media.example.com"), Err(Wrong::PublicHttp));
        assert_eq!(normalise("sam:made-up@media.example.com"), Err(Wrong::Credentials));
    }

    #[test]
    fn plain_http_only_goes_home() {
        use Plain::{Allowed, Refused, WhenFound};
        // The host, the address its name led to, and whether plain HTTP may go there.
        let cases = [
            ("192.168.1.20", None, Allowed),
            ("10.0.0.5", None, Allowed),
            ("172.31.255.1", None, Allowed),
            ("172.32.0.1", None, Refused),
            ("127.0.0.1", None, Allowed),
            ("169.254.10.10", None, Allowed),
            ("100.64.0.1", None, Allowed),
            ("100.128.0.1", None, Refused),
            ("203.0.113.9", None, Refused),
            ("0.0.0.0", None, Refused),
            ("[::1]", None, Allowed),
            ("[fd00::1]", None, Allowed),
            ("[fe80::1]", None, Allowed),
            ("[2001:db8::9]", None, Refused),
            // An IPv4 address written as an IPv6 one is what it stands for.
            ("[::ffff:192.168.1.20]", None, Allowed),
            ("[::ffff:203.0.113.9]", None, Refused),
            ("mediabox", None, WhenFound),
            ("mediabox", Some("192.168.1.20"), Allowed),
            ("mediabox", Some("::ffff:10.0.0.5"), Allowed),
            ("mediabox", Some("fe80::1"), Allowed),
            ("mediabox", Some("203.0.113.9"), Refused),
            ("mediabox", Some("2001:db8::9"), Refused),
            ("mediabox", Some("::ffff:203.0.113.9"), Refused),
            ("mediabox.local", None, WhenFound),
            ("mediabox.local", Some("192.168.1.20"), Allowed),
            ("mediabox.local", Some("203.0.113.9"), Refused),
            ("localhost", Some("127.0.0.1"), Allowed),
            // A name of the internet, even one that leads home today.
            ("media.example.com", None, Refused),
            ("media.example.com", Some("192.168.1.20"), Refused),
            ("mediabox.local.example.com", Some("192.168.1.20"), Refused),
        ];
        for (host, found, expected) in cases {
            let parsed = Host::parse(host).unwrap();
            let borrowed = match &parsed {
                Host::Domain(name) => Host::Domain(name.as_str()),
                Host::Ipv4(at) => Host::Ipv4(*at),
                Host::Ipv6(at) => Host::Ipv6(*at),
            };
            let found = found.map(|at: &str| at.parse().unwrap());
            assert_eq!(plain_http(&borrowed, found), expected, "{host} at {found:?}");
        }
    }

    #[test]
    fn the_secure_address_of_a_server_drops_the_home_port_and_keeps_another() {
        assert_eq!(secured("http://mediabox:9797").as_deref(), Some("https://mediabox"));
        assert_eq!(secured("http://mediabox:8080").as_deref(), Some("https://mediabox:8080"));
        assert_eq!(secured("http://mediabox").as_deref(), Some("https://mediabox"));
    }
}
