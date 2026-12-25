//! What a server at an address turned out to be, and when it wasn't one this app can use yet: why, in words a screen can
//! say. Everything here is decided from what came back, so each case is a test and none needs a network.

use rustls::CertificateError;
use serde_json::Value;
use url::Url;
use witty_player::way::Fault;

use super::guard::Abroad;
use crate::address;

/// The major version of the client API this app speaks: the `2` in `/api/v2/…`.
pub const API_MAJOR: u32 = 2;
const PRODUCT: &str = "WittyMediaServer";

/// What a server says it is. The first thing an app asks, with no sign-in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Stays the same for as long as the server keeps its data.
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    /// The short form of its key, such as `ABCD-EF01-2345`, for people to compare by eye. Every server shows one.
    pub fingerprint: String,
    /// The version of the contract it speaks.
    pub api: String,
    /// Which version of its logo the server has, if it has one: it changes when the logo does.
    pub logo: Option<String>,
    /// Its name in the colours its owner gave it, and its mark.
    pub look: Option<witty_screens::ServerName>,
}

/// What is wrong with a server's certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certificate {
    /// Made by nobody this device knows: a server's own, or one for the home network.
    Unknown,
    Expired,
    /// Its time hasn't come: usually this device's clock is wrong.
    NotYet,
    /// It is for another name than the one in the address.
    WrongName,
    /// The secure connection couldn't be made at all: something that isn't a secure server is there.
    Handshake,
}

/// Why a server can't be used yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// This device has no way to the network.
    Offline,
    /// Nothing answered there, or not in time.
    Unreachable,
    Certificate(Certificate),
    /// A name of the home network leads out of it, and the address says plain HTTP.
    PublicPlain,
    /// The server says it is at this address, the same place over HTTPS. It is followed there, and never shown.
    Moved(String),
    /// Something there sends the app on to another place, which it doesn't follow.
    Elsewhere(String),
    /// Something answered, and it isn't a WittyMediaServer.
    NotAServer,
    /// A WittyMediaServer that speaks an older contract than this app does.
    ServerTooOld,
    /// A WittyMediaServer that speaks a newer contract than this app does.
    AppTooOld,
    /// Nobody has made the first account: it's finished in a browser.
    SetupNeeded {
        name: String,
    },
    /// The server is up, and starting or updating: it will be a moment.
    Updating,
    /// The server updated, and an administrator has to finish what the update asks before anyone signs in.
    UpdateWaiting,
    /// It is reached from away, and the private connection says why nothing came.
    Away(Fault),
    /// Anything else, in the words the server gave.
    Said(String),
}

impl Trouble {
    /// A title and the explanation under it, for the address `server`.
    pub fn words(&self, server: &str) -> (&'static str, String) {
        match self {
            Self::Offline => (
                "This device is offline",
                "There's no network connection to reach your server with. Connect to Wi-Fi or a network cable, then try again."
                    .to_owned(),
            ),
            Self::Unreachable => (
                "Can't reach the server",
                format!(
                    "No {PRODUCT} answered at {server}. Check the address, and that the server is on and on the same network."
                ),
            ),
            Self::Certificate(kind) => ("The secure connection isn't safe", certificate_words(*kind, server)),
            Self::PublicPlain => (
                "That address isn't safe to use",
                format!(
                    "{server} leads out of your home network, and with http:// anyone on the way could read your password. Nothing was sent to it. Use https:// instead."
                ),
            ),
            Self::Moved(to) | Self::Elsewhere(to) => (
                "The server is somewhere else",
                format!(
                    "What answers at {server} sends this app on to {to}. Nothing was sent there. If that is your server, change the address to it."
                ),
            ),
            Self::NotAServer => (
                "That isn't a WittyMediaServer",
                format!("Something answered at {server}, but it isn't a {PRODUCT}. Check the address."),
            ),
            Self::ServerTooOld => (
                "This server is too old",
                format!(
                    "The server at {server} is older than this app can talk to. Update the server, then try again."
                ),
            ),
            Self::AppTooOld => (
                "This app is too old",
                format!(
                    "The server at {server} needs a newer version of this app. Update the app from where you got it."
                ),
            ),
            Self::SetupNeeded { name } => {
                let which = if name.is_empty() { "This server".to_owned() } else { name.clone() };
                (
                    "Set this server up first",
                    format!(
                        "{which} isn't set up yet. On the computer it runs on, open {server} in a browser (or scan the code) and make the first account. Then come back here."
                    ),
                )
            }
            Self::Updating => (
                "The server is updating",
                "The server is starting up or installing an update. This usually takes a minute or two. This screen asks again by itself."
                    .to_owned(),
            ),
            Self::UpdateWaiting => (
                "The server was updated",
                "An administrator has to finish setting up the update before anyone can sign in. Ask them to open the server in a browser."
                    .to_owned(),
            ),
            Self::Away(fault) => (fault.title(), fault.words().to_owned()),
            Self::Said(words) => ("The server isn't ready", words.clone()),
        }
    }

    /// Whether asking again by itself may help: the server may only be on its way.
    pub fn is_temporary(&self) -> bool {
        matches!(
            self,
            Self::Offline
                | Self::Unreachable
                | Self::Updating
                | Self::UpdateWaiting
                | Self::SetupNeeded { .. }
                | Self::Away(Fault::Starting | Fault::Away)
        )
    }
}

fn certificate_words(kind: Certificate, server: &str) -> String {
    let what = match kind {
        Certificate::Unknown => {
            "Its certificate was made by someone this device doesn't know. That is what a look-alike server does, and also a home server that made its own."
        }
        Certificate::Expired => {
            "Its certificate has run out. The server's owner has to renew it, unless this device's date is wrong."
        }
        Certificate::NotYet => "Its certificate isn't valid yet. Check that this device's date and time are right.",
        Certificate::WrongName => "Its certificate is for another name than the one in the address.",
        Certificate::Handshake => {
            "A secure connection couldn't be made: whatever is there doesn't speak HTTPS, or its secure setup is broken."
        }
    };
    format!(
        "That server's security certificate can't be trusted, so nothing was sent to it. {what} Use the address the owner of {server} gave you, or ask them to fix it."
    )
}

/// A certificate's problem, from what the secure connection said.
pub fn certificate(error: &CertificateError) -> Certificate {
    match error {
        CertificateError::Expired | CertificateError::ExpiredContext { .. } => Certificate::Expired,
        CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => Certificate::NotYet,
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => Certificate::WrongName,
        CertificateError::UnknownIssuer | CertificateError::BadSignature | CertificateError::Revoked => {
            Certificate::Unknown
        }
        _ => Certificate::Unknown,
    }
}

/// Why nothing came back at all, from the connection's own error.
pub fn unanswered(error: &ureq::Error) -> Trouble {
    if matches!(error, ureq::Error::Other(why) if why.is::<Abroad>()) {
        return Trouble::PublicPlain;
    }
    if let Some(fault) = Fault::in_error(error) {
        return Trouble::Away(fault);
    }
    if let Some(found) = secure_cause(error) {
        return match found {
            rustls::Error::InvalidCertificate(why) => Trouble::Certificate(certificate(why)),
            _ => Trouble::Certificate(Certificate::Handshake),
        };
    }
    match error {
        ureq::Error::Tls(_) | ureq::Error::Pem(_) => Trouble::Certificate(Certificate::Handshake),
        ureq::Error::Io(io) => match io.kind() {
            std::io::ErrorKind::NetworkUnreachable | std::io::ErrorKind::NetworkDown => Trouble::Offline,
            _ => Trouble::Unreachable,
        },
        _ => Trouble::Unreachable,
    }
}

/// Why a call to a server that was reached before got no answer, in words.
pub fn silent(error: &ureq::Error, server: &str) -> String {
    match unanswered(error) {
        trouble @ (Trouble::PublicPlain | Trouble::Certificate(_) | Trouble::Away(_)) => trouble.words(server).1,
        _ => "The server didn't answer. Check that it's on and that you're on the same network.".to_owned(),
    }
}

/// Where an answer sends the app on to. Only from plain HTTP to HTTPS at the same host, which can't be a way to
/// somewhere else, is followed; any other place is named, for a person to decide. `None` when it is no redirect, or
/// leads nowhere an address could be made of.
pub fn sent_on(from: &str, status: u16, location: &str) -> Option<Trouble> {
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let from = Url::parse(from).ok()?;
    let to = from.join(location).ok()?;
    let there = address::normalise(&to.origin().ascii_serialization()).ok()?;
    if from.host() != to.host() {
        return Some(Trouble::Elsewhere(there));
    }
    (from.scheme() == "http" && to.scheme() == "https").then_some(Trouble::Moved(there))
}

/// The secure connection's own error, wherever it is in what went wrong.
fn secure_cause(error: &ureq::Error) -> Option<&rustls::Error> {
    match error {
        ureq::Error::Rustls(found) => return Some(found),
        ureq::Error::Io(io) => {
            if let Some(inner) = io.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>()) {
                return Some(inner);
            }
        }
        _ => {}
    }
    let mut at: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(error) = at {
        if let Some(found) = error.downcast_ref::<rustls::Error>() {
            return Some(found);
        }
        if let Some(io) = error.downcast_ref::<std::io::Error>()
            && let Some(inner) = io.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>())
        {
            return Some(inner);
        }
        at = error.source();
    }
    None
}

/// What the server at an address answered to `GET /api/v2/server`: what it is, or why it can't be used.
pub fn judge(status: u16, body: &[u8]) -> Result<Seen, Trouble> {
    let said: Option<Value> = serde_json::from_slice(body).ok();
    let text = |value: &Value, key: &str| value[key].as_str().map(str::to_owned);
    match (status, &said) {
        (200, Some(info)) if info["product"] == PRODUCT => {
            let seen = Seen {
                id: text(info, "id").unwrap_or_default(),
                name: text(info, "name").unwrap_or_default(),
                version: text(info, "version").filter(|version| !version.is_empty()),
                fingerprint: text(info, "fingerprint").unwrap_or_default(),
                api: text(info, "api").unwrap_or_default(),
                logo: text(info, "logo")
                    .filter(|logo| !logo.is_empty())
                    .or_else(|| (info["mark"]["kind"] == "image").then(String::new)),
                look: serde_json::from_value::<witty_client_api::types::ServerInfo>(info.clone())
                    .ok()
                    .map(|info| crate::frame::server_name(&info)),
            };
            if seen.fingerprint.is_empty() {
                return Err(Trouble::NotAServer);
            }
            match major(&seen.api) {
                Some(major) if major < API_MAJOR => return Err(Trouble::ServerTooOld),
                Some(major) if major > API_MAJOR => return Err(Trouble::AppTooOld),
                Some(_) => {}
                None => return Err(Trouble::NotAServer),
            }
            // The server says the oldest app it still works with.
            let oldest = info["oldestApp"].as_str().and_then(release);
            if oldest.is_some_and(|oldest| release(env!("CARGO_PKG_VERSION")).is_some_and(|app| app < oldest)) {
                return Err(Trouble::AppTooOld);
            }
            if info["setupRequired"] == true {
                return Err(Trouble::SetupNeeded { name: seen.name });
            }
            Ok(seen)
        }
        (503, problem) => {
            let code = problem.as_ref().and_then(|problem| problem["code"].as_str()).unwrap_or_default();
            Err(match code {
                "update_pending" | "finish_update" | "update_needs_admin" => Trouble::UpdateWaiting,
                _ => Trouble::Updating,
            })
        }
        (502 | 504, _) => Err(Trouble::Updating),
        _ => Err(Trouble::NotAServer),
    }
}

fn major(api: &str) -> Option<u32> {
    api.split('.').next()?.trim().parse().ok()
}

/// A version in the order releases come out: an alpha before the beta of the same number, and both before the
/// release itself. `None` for what isn't a version.
fn release(version: &str) -> Option<([u32; 3], u8)> {
    let version = version.trim().split('+').next()?;
    let (numbers, early) = version.split_once('-').map_or((version, None), |(numbers, early)| (numbers, Some(early)));
    let mut parts = numbers.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    let stage = match early {
        None => 2,
        Some(early) if early.starts_with("beta") => 1,
        Some(_) => 0,
    };
    Some((numbers, stage))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(api: &str, setup: bool) -> Vec<u8> {
        serde_json::json!({"product": "WittyMediaServer", "name": "Den", "id": "abc", "api": api,
            "version": "0.10.0", "fingerprint": "ABCD-EF01-2345", "setupRequired": setup})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn a_server_that_is_ready_says_what_it_is() {
        let seen = judge(200, &info("2.0.0", false)).unwrap();
        assert_eq!(
            (seen.id.as_str(), seen.name.as_str(), Some(seen.fingerprint.as_str())),
            ("abc", "Den", Some("ABCD-EF01-2345"))
        );
        assert_eq!(seen.version.as_deref(), Some("0.10.0"));
    }

    #[test]
    fn old_and_new_servers_are_told_apart_by_the_contracts_major_version() {
        assert_eq!(judge(200, &info("1.4.0", false)), Err(Trouble::ServerTooOld));
        assert_eq!(judge(200, &info("3.0.0", false)), Err(Trouble::AppTooOld));
        assert_eq!(judge(200, &info("2.7.1", false)).map(|seen| seen.api), Ok("2.7.1".to_owned()));
        assert_eq!(judge(200, &info("", false)), Err(Trouble::NotAServer));
    }

    #[test]
    fn a_server_that_no_longer_works_with_this_app_says_so() {
        let asking = |oldest: &str| {
            let mut said: Value = serde_json::from_slice(&info("2.0.0", false)).unwrap();
            said["oldestApp"] = oldest.into();
            judge(200, said.to_string().as_bytes()).map(|_| ())
        };
        assert_eq!(asking("99.0.0"), Err(Trouble::AppTooOld));
        assert_eq!(asking(env!("CARGO_PKG_VERSION")), Ok(()));
        assert_eq!(asking("0.1.0"), Ok(()));
        assert_eq!(asking("soon"), Ok(()));
        assert!(release("0.10.0-alpha") < release("0.10.0-beta.2"));
        assert!(release("0.10.0-beta") < release("0.10.0"));
        assert!(release("0.9.5") < release("0.10.0-alpha"));
    }

    #[test]
    fn a_server_with_no_account_yet_needs_setting_up() {
        assert_eq!(judge(200, &info("2.0.0", true)), Err(Trouble::SetupNeeded { name: "Den".into() }));
    }

    #[test]
    fn something_else_is_not_a_server() {
        assert_eq!(judge(200, b"<html>"), Err(Trouble::NotAServer));
        assert_eq!(judge(200, br#"{"product":"Other"}"#), Err(Trouble::NotAServer));
        assert_eq!(judge(404, b""), Err(Trouble::NotAServer));
    }

    #[test]
    fn a_server_that_is_updating_says_so_and_one_waiting_for_an_administrator_says_that() {
        assert_eq!(judge(503, br#"{"code":"update_pending"}"#), Err(Trouble::UpdateWaiting));
        assert_eq!(judge(503, b""), Err(Trouble::Updating));
        assert_eq!(judge(502, b""), Err(Trouble::Updating));
    }

    #[test]
    fn a_certificate_that_is_wrong_is_said_in_its_own_words() {
        assert_eq!(certificate(&CertificateError::Expired), Certificate::Expired);
        assert_eq!(certificate(&CertificateError::UnknownIssuer), Certificate::Unknown);
        assert_eq!(certificate(&CertificateError::NotValidForName), Certificate::WrongName);
        assert_eq!(certificate(&CertificateError::NotValidYet), Certificate::NotYet);
        let error = ureq::Error::Rustls(rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer));
        assert_eq!(unanswered(&error), Trouble::Certificate(Certificate::Unknown));
        let wrapped =
            ureq::Error::Io(std::io::Error::other(rustls::Error::InvalidCertificate(CertificateError::Expired)));
        assert_eq!(unanswered(&wrapped), Trouble::Certificate(Certificate::Expired));
        let broken = ureq::Error::Rustls(rustls::Error::General("no".into()));
        assert_eq!(unanswered(&broken), Trouble::Certificate(Certificate::Handshake));
    }

    #[test]
    fn every_problem_with_a_certificate_says_that_nothing_was_sent() {
        for kind in [
            Certificate::Unknown,
            Certificate::Expired,
            Certificate::NotYet,
            Certificate::WrongName,
            Certificate::Handshake,
        ] {
            let (_, body) = Trouble::Certificate(kind).words("https://made-up");
            let first = "That server's security certificate can't be trusted, so nothing was sent to it. ";
            assert!(body.starts_with(first), "{body}");
            assert!(!Trouble::Certificate(kind).is_temporary(), "it isn't asked again by itself");
        }
    }

    #[test]
    fn a_redirect_is_followed_only_to_https_at_the_same_host() {
        let to = |from: &str, status, location: &str| sent_on(from, status, location);
        let plain = "http://mediabox:9797/api/v2/server";
        let moved = |to: &str| Some(Trouble::Moved(to.to_owned()));
        let elsewhere = |to: &str| Some(Trouble::Elsewhere(to.to_owned()));
        assert_eq!(to(plain, 301, "https://mediabox/api/v2/server"), moved("https://mediabox"));
        assert_eq!(to(plain, 308, "https://mediabox:8443/"), moved("https://mediabox:8443"));
        assert_eq!(to(plain, 302, "https://other.example.com/"), elsewhere("https://other.example.com"));
        assert_eq!(to("https://mediabox/", 302, "https://other/"), elsewhere("https://other"));
        // Never from HTTPS to plain HTTP, nor round in a circle, nor to what is no address.
        assert_eq!(to("https://mediabox/", 302, "http://mediabox/"), None);
        assert_eq!(to(plain, 302, "/login"), None);
        assert_eq!(to(plain, 302, "ftp://mediabox/"), None);
        assert_eq!(to(plain, 302, "https://sam:made-up@mediabox/"), moved("https://mediabox"));
        assert_eq!(to(plain, 200, "https://mediabox/"), None);
    }

    #[test]
    fn a_home_name_that_leads_out_is_told_apart_and_offers_https() {
        let error = ureq::Error::Other(Box::new(Abroad));
        assert_eq!(unanswered(&error), Trouble::PublicPlain);
        let words = silent(&error, "http://mediabox:9797");
        assert!(words.contains("Nothing was sent") && words.contains("https://"), "{words}");
    }

    #[test]
    fn no_network_is_offline_and_a_refusal_is_unreachable() {
        let io = |kind| ureq::Error::Io(std::io::Error::from(kind));
        assert_eq!(unanswered(&io(std::io::ErrorKind::NetworkUnreachable)), Trouble::Offline);
        assert_eq!(unanswered(&io(std::io::ErrorKind::ConnectionRefused)), Trouble::Unreachable);
        assert_eq!(unanswered(&ureq::Error::HostNotFound), Trouble::Unreachable);
    }

    #[test]
    fn every_trouble_has_words_that_name_the_address_and_a_way_on() {
        let all = [
            Trouble::Offline,
            Trouble::Unreachable,
            Trouble::Certificate(Certificate::Unknown),
            Trouble::PublicPlain,
            Trouble::Elsewhere("https://made-up-too".into()),
            Trouble::NotAServer,
            Trouble::ServerTooOld,
            Trouble::AppTooOld,
            Trouble::SetupNeeded { name: String::new() },
            Trouble::Updating,
            Trouble::UpdateWaiting,
            Trouble::Said("Made up.".into()),
        ];
        for trouble in all {
            let (title, body) = trouble.words("http://made-up:1");
            assert!(!title.is_empty() && !body.is_empty(), "{trouble:?}");
        }
        assert!(Trouble::Unreachable.words("http://made-up:1").1.contains("Check the address"));
    }
}
