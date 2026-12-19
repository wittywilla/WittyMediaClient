//! What a typed address means. Every case in `shared/data/connection-cases.json` is a test here.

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
            Self::PublicHttp => "That server isn't on your home network, so its address has to start with https://.",
        })
    }
}

/// The address to use for what someone typed.
pub fn normalise(typed: &str) -> Result<String, Wrong> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(Wrong::Empty);
    }
    let bare_v6 = typed.parse::<Ipv6Addr>().is_ok();
    let (full, named_scheme) = match typed.split_once("://") {
        _ if bare_v6 => (format!("http://[{typed}]"), false),
        Some((scheme, _)) if ["http", "https"].iter().any(|ok| scheme.eq_ignore_ascii_case(ok)) => {
            (typed.to_owned(), true)
        }
        Some(_) => return Err(Wrong::Scheme),
        // `name:port` is an address; `javascript:` and the like aren't.
        None => match typed.split_once(':') {
            Some((_, port)) if !typed.starts_with('[') && !port.starts_with(|c: char| c.is_ascii_digit()) => {
                return Err(Wrong::Scheme);
            }
            _ => (format!("http://{typed}"), false),
        },
    };
    let mut url = Url::parse(&full).map_err(|_| Wrong::Invalid)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Wrong::Credentials);
    }
    let home = url.host().is_some_and(|host| is_home(&host));
    if url.scheme() == "http" && !home {
        return Err(Wrong::PublicHttp);
    }
    if !named_scheme && url.port().is_none() {
        url.set_port(Some(PORT)).map_err(|()| Wrong::Invalid)?;
    }
    Ok(url.origin().ascii_serialization())
}

fn is_home(host: &Host<&str>) -> bool {
    match host {
        Host::Ipv4(address) => is_home_ip(IpAddr::V4(*address)),
        Host::Ipv6(address) => is_home_ip(IpAddr::V6(*address)),
        Host::Domain(name) => !name.contains('.') || name.ends_with(".local"),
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
                Some("public-http") => Err(Wrong::PublicHttp),
                Some(other) => panic!("a new kind of error: {other}"),
            };
            assert_eq!(normalise(typed), expected, "{typed:?}");
        }
    }
}
