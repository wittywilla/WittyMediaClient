//! Stops plain HTTP from leaving home. Every connection of the app looks its server's name up here, so the rule
//! (`address::plain_http`) is asked at the moment of connecting, about the very address that is connected to: a name that
//! leads home while a server is being checked, and out to the internet when the password is sent, gets nothing.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;

use ureq::Error;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;
use url::Host;

use crate::address::{Plain, plain_http};

/// The name leads out of the home network, and the address says plain HTTP.
#[derive(Debug)]
pub struct Abroad;

impl std::fmt::Display for Abroad {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("the name leads out of the home network, where nothing is sent over plain HTTP")
    }
}

impl std::error::Error for Abroad {}

/// Looks names up, and leaves out the addresses that plain HTTP may not go to.
#[derive(Debug, Default)]
pub struct AtHome(DefaultResolver);

impl Resolver for AtHome {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, Error> {
        let found = match pretended(uri) {
            Some(at) => {
                let mut found = self.empty();
                found.push(at);
                found
            }
            None => self.0.resolve(uri, config, timeout)?,
        };
        if uri.scheme_str() != Some("http") {
            return Ok(found);
        }
        let host = uri.host().and_then(|host| Host::parse(host).ok()).ok_or(Error::HostNotFound)?;
        let host = match &host {
            Host::Domain(name) => Host::Domain(name.as_str()),
            Host::Ipv4(at) => Host::Ipv4(*at),
            Host::Ipv6(at) => Host::Ipv6(*at),
        };
        // A server at home often has an address of the internet as well: the one at home is used.
        let mut home = self.empty();
        for at in found.iter().filter(|at| plain_http(&host, Some(at.ip())) == Plain::Allowed) {
            home.push(*at);
        }
        if home.is_empty() { Err(Error::Other(Box::new(Abroad))) } else { Ok(home) }
    }
}

/// Names a test has made up, and where each leads.
static PRETENDED: Mutex<Option<HashMap<String, IpAddr>>> = Mutex::new(None);

/// Makes a name lead to an address, for tests: no made-up name is looked up on the network.
pub fn pretend(name: &str, at: IpAddr) {
    let mut held = PRETENDED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    held.get_or_insert_default().insert(name.to_owned(), at);
}

fn pretended(uri: &Uri) -> Option<SocketAddr> {
    let held = PRETENDED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let at = *held.as_ref()?.get(uri.host()?)?;
    let usual = if uri.scheme_str() == Some("https") { 443 } else { 80 };
    Some(SocketAddr::new(at, uri.port_u16().unwrap_or(usual)))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn asks(url: &str) -> Error {
        let config =
            ureq::Agent::config_builder().proxy(None).timeout_global(Some(Duration::from_millis(300))).build();
        let agent = ureq::Agent::with_parts(
            config,
            ureq::unversioned::transport::DefaultConnector::default(),
            AtHome::default(),
        );
        agent.get(url).call().map(|answer| answer.status()).expect_err("nothing answers there")
    }

    #[test]
    fn plain_http_is_refused_where_a_home_name_leads_out() {
        crate::api::Api::new("http://127.0.0.1:1".into());
        pretend("made-up-guard-far", "203.0.113.9".parse().unwrap());
        pretend("made-up-guard-near", "127.0.0.1".parse().unwrap());
        let abroad = |error: &Error| matches!(error, Error::Other(why) if why.is::<Abroad>());
        assert!(abroad(&asks("http://made-up-guard-far:9/")));
        assert!(abroad(&asks("http://203.0.113.9:9/")));
        // At home it is tried, and nothing listens there. HTTPS may go anywhere.
        assert!(!abroad(&asks("http://made-up-guard-near:9/")));
        assert!(!abroad(&asks("https://made-up-guard-far:9/")));
    }
}
