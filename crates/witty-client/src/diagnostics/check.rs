//! The connection check: the way from this device to the server, one step at a time, with what each step found, why one
//! failed and what to try next. It runs in the background and reports each step as it ends, and the result is words a person
//! can copy: no key or token is in them.
//!
//! The steps: find the server's address, reach it, make the secure connection (for an address that has one), ask what it is,
//! check the sign-in, and open the live updates.

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use url::Url;
use witty_client_api::Secret;

use super::{clock, facts, now_ms};
use crate::api::{Api, Stream};
use crate::app::{Outcome, verify};
use crate::connect::trust::Trusted;

const REACH: Duration = Duration::from_secs(6);
const LOOKUP: Duration = Duration::from_secs(8);

/// One step of the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Address,
    Reach,
    Secure,
    Server,
    SignIn,
    Live,
}

impl Id {
    pub const ALL: [Id; 6] = [Id::Address, Id::Reach, Id::Secure, Id::Server, Id::SignIn, Id::Live];

    pub fn words(self) -> &'static str {
        match self {
            Self::Address => "Find the server's address",
            Self::Reach => "Reach the server",
            Self::Secure => "Make the secure connection",
            Self::Server => "Ask what the server is",
            Self::SignIn => "Check the sign-in",
            Self::Live => "Open the live updates",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepState {
    Waiting,
    Now,
    Passed,
    Failed,
    Skipped,
}

impl StepState {
    pub fn words(&self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::Now => "Checking",
            Self::Passed => "Passed",
            Self::Failed => "Failed",
            Self::Skipped => "Skipped",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: Id,
    pub state: StepState,
    /// What was found, or why it was skipped.
    pub found: String,
    /// What went wrong, when it did, and the next thing to try.
    pub why: Option<(String, String)>,
    pub took_ms: Option<u64>,
}

impl Step {
    fn new(id: Id) -> Self {
        Self { id, state: StepState::Waiting, found: String::new(), why: None, took_ms: None }
    }
}

/// What the check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub server: String,
    pub when_ms: u64,
    pub steps: Vec<Step>,
    pub done: bool,
}

impl Report {
    fn new(server: &str) -> Self {
        Self {
            server: server.to_owned(),
            when_ms: now_ms(),
            steps: Id::ALL.iter().map(|id| Step::new(*id)).collect(),
            done: false,
        }
    }

    /// The step that failed, if one did.
    pub fn failed(&self) -> Option<&Step> {
        self.steps.iter().find(|step| step.state == StepState::Failed)
    }

    /// One sentence on how it went.
    pub fn verdict(&self) -> String {
        match self.failed() {
            Some(step) => format!("It stopped at: {}.", step.id.words().to_lowercase()),
            None if self.done => "Every step that could be checked passed.".to_owned(),
            None => "Checking…".to_owned(),
        }
    }

    /// The words to copy or share. No key, token or password is in them.
    pub fn text(&self) -> String {
        let mut lines = vec!["WittyMediaClient connection check".to_owned()];
        lines.extend(facts());
        lines.push(format!("Server: {}", self.server));
        lines.push(format!("When: {}", clock(self.when_ms)));
        lines.push(self.verdict());
        lines.push(String::new());
        for (number, step) in self.steps.iter().enumerate() {
            let took = step.took_ms.map(|ms| format!(" ({ms} ms)")).unwrap_or_default();
            let found = if step.found.is_empty() { String::new() } else { format!(": {}", step.found) };
            lines.push(format!("{}. {}: {}{took}{found}", number + 1, step.id.words(), step.state.words()));
            if let Some((reason, next)) = &step.why {
                lines.push(format!("   What went wrong: {reason}"));
                lines.push(format!("   What to try: {next}"));
            }
        }
        lines.push(String::new());
        lines.push("No keys, tokens or passwords are in this report.".to_owned());
        super::redact::redact(&lines.join("\n"))
    }
}

/// The sign-in this device has with the server that is checked, and what shows that it is that server.
pub struct SignIn {
    pub name: String,
    pub token: Secret,
    /// The identity the server is kept with.
    pub known: String,
    pub trusted: Trusted,
}

/// Starts the check in the background, for a screen to show as it goes: the report is kept up to date in what is returned, and
/// `ticks` goes up and the waker is woken at each change.
pub fn spawn(
    server: String,
    sign_in: Option<SignIn>,
    waker: witty_shell::Waker,
    ticks: Arc<std::sync::atomic::AtomicU32>,
) -> Arc<std::sync::Mutex<Report>> {
    let shared = Arc::new(std::sync::Mutex::new(Report::new(&server)));
    let held = shared.clone();
    std::thread::spawn(move || {
        connection_check(&server, sign_in.as_ref(), |report| {
            *held.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = report.clone();
            ticks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            waker.wake();
        });
    });
    shared
}

/// What a step ended as.
enum Ended {
    Passed(String),
    Skipped(String),
    Failed(String, String),
}

/// Runs the check against a server, calling `tick` with the report whenever a step starts or ends. `sign_in` is this
/// device's, when it has one: it is only sent once the server has proved it is the one it is for. Blocks until it is done: run it away from the window's thread.
pub fn connection_check(server: &str, sign_in: Option<&SignIn>, mut tick: impl FnMut(&Report)) -> Report {
    let mut report = Report::new(server);
    log::info!(target: "witty_client::connecting", "Connection check begins for {server}");
    let parsed =
        Url::parse(server).ok().filter(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some());
    let mut addresses: Vec<SocketAddr> = Vec::new();
    let mut reached: Option<SocketAddr> = None;
    let mut api = Api::new(server.to_owned());
    let mut proved = false;
    let mut stopped = false;
    for at in 0..report.steps.len() {
        let id = report.steps[at].id;
        if stopped {
            end(&mut report, at, Ended::Skipped("An earlier step failed.".into()), 0);
            continue;
        }
        report.steps[at].state = StepState::Now;
        tick(&report);
        let began = Instant::now();
        let ended = match id {
            Id::Address => match &parsed {
                None => Ended::Failed(
                    "That isn't an address this app can use.".into(),
                    "Give it as http:// or https:// followed by the server's name or number, and its port if it has one.".into(),
                ),
                Some(url) => lookup(url, &mut addresses),
            },
            Id::Reach => reach(&addresses, &mut reached),
            Id::Secure => match (&parsed, reached) {
                (Some(url), Some(address)) if url.scheme() == "https" => secure(url.host_str().unwrap_or_default(), address),
                _ => Ended::Skipped("This address doesn't use a secure connection, so nothing is encrypted on the way.".into()),
            },
            Id::Server => about(&api),
            Id::SignIn => match sign_in {
                None => Ended::Skipped("This device isn't signed in to this server.".into()),
                Some(sign_in) => {
                    let (at, outcome) = verify(server.to_owned(), &sign_in.known, &sign_in.trusted);
                    proved = matches!(outcome, Outcome::Fine);
                    if proved {
                        api = Api::resume(at.server().to_owned(), sign_in.name.clone(), sign_in.token.clone());
                        signed_in(&mut api)
                    } else {
                        Ended::Failed(
                            "The server there didn't prove it is the one this device signed in to, so the sign-in wasn't sent.".into(),
                            "Close the app and open it again at home: it shows the server's fingerprint to compare first.".into(),
                        )
                    }
                }
            },
            Id::Live => {
                if !proved {
                    Ended::Skipped("It needs a sign-in.".into())
                } else {
                    live(&api)
                }
            }
        };
        let took = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
        stopped = matches!(ended, Ended::Failed(..)) && !matches!(id, Id::SignIn | Id::Live);
        end(&mut report, at, ended, took);
        tick(&report);
    }
    report.done = true;
    log::info!(target: "witty_client::connecting", "Connection check ends: {}", report.verdict());
    tick(&report);
    report
}

fn end(report: &mut Report, at: usize, ended: Ended, took: u64) {
    let step = &mut report.steps[at];
    step.took_ms = Some(took);
    match ended {
        Ended::Passed(found) => {
            step.state = StepState::Passed;
            step.found = found;
        }
        Ended::Skipped(found) => {
            step.state = StepState::Skipped;
            step.found = found;
        }
        Ended::Failed(reason, next) => {
            step.state = StepState::Failed;
            step.why = Some((reason, next));
        }
    }
    let reason = step.why.as_ref().map_or("", |(reason, _)| reason.as_str());
    log::info!(target: "witty_client::connecting", "{}: {} {}{reason}", step.id.words(), step.state.words(), step.found);
}

fn lookup(url: &Url, found: &mut Vec<SocketAddr>) -> Ended {
    let host = url.host_str().unwrap_or_default().to_owned();
    let port = url.port_or_known_default().unwrap_or(80);
    // A lookup that never ends must not hold the check: it is let go of after a while.
    let (send, receive) = channel();
    let asked = host.clone();
    std::thread::spawn(move || {
        let _ = send.send(
            (asked.trim_start_matches('[').trim_end_matches(']'), port)
                .to_socket_addrs()
                .map(Iterator::collect::<Vec<_>>),
        );
    });
    match receive.recv_timeout(LOOKUP) {
        Ok(Ok(list)) if !list.is_empty() => {
            *found = list;
            let shown: Vec<String> = found.iter().take(3).map(|address| address.ip().to_string()).collect();
            Ended::Passed(format!("{host} is at {}", shown.join(", ")))
        }
        Ok(_) => Ended::Failed(
            format!("No address was found for {host}."),
            "Check the name for a typo, and that this device is on the network the server is on. A name that ends in .local may not be found away from home: try the number instead.".into(),
        ),
        Err(_) => Ended::Failed(
            format!("Looking up {host} took too long."),
            "Check that this device is online, then try again.".into(),
        ),
    }
}

fn reach(addresses: &[SocketAddr], reached: &mut Option<SocketAddr>) -> Ended {
    let mut last = None;
    for address in addresses {
        match TcpStream::connect_timeout(address, REACH) {
            Ok(_) => {
                *reached = Some(*address);
                return Ended::Passed(format!("Connected to {address}"));
            }
            Err(error) => last = Some(error),
        }
    }
    let Some(error) = last else {
        return Ended::Failed("There was no address to try.".into(), "Run the check again.".into());
    };
    match error.kind() {
        ErrorKind::ConnectionRefused => Ended::Failed(
            "The address answered, but nothing there takes connections on this port.".into(),
            "Check that the server is running and that the port in the address is the one it uses.".into(),
        ),
        ErrorKind::TimedOut | ErrorKind::WouldBlock => Ended::Failed(
            "Nothing answered in time.".into(),
            "Check that the server is on, that this device is on the same network or can reach it from away, and that no firewall is in the way.".into(),
        ),
        _ => Ended::Failed(
            format!("The connection couldn't be made: {error}."),
            "Check this device's network, then try again.".into(),
        ),
    }
}

fn secure(host: &str, address: SocketAddr) -> Ended {
    use rustls::pki_types::ServerName;
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    #[expect(deprecated, reason = "the replacement needs CMake for every target")]
    let provider = rustls::crypto::ring::default_provider();
    let Ok(builder) =
        rustls::ClientConfig::builder_with_provider(Arc::new(provider)).with_safe_default_protocol_versions()
    else {
        return Ended::Failed("This app can't make secure connections.".into(), "Update the app.".into());
    };
    let config = builder.with_root_certificates(roots).with_no_client_auth();
    let Ok(name) = ServerName::try_from(host.trim_start_matches('[').trim_end_matches(']').to_owned()) else {
        return Ended::Failed(
            "The server's name can't be used for a secure connection.".into(),
            "Check the address.".into(),
        );
    };
    let attempt = || -> std::io::Result<String> {
        let mut socket = TcpStream::connect_timeout(&address, REACH)?;
        socket.set_read_timeout(Some(LOOKUP))?;
        socket.set_write_timeout(Some(LOOKUP))?;
        let mut connection = rustls::ClientConnection::new(Arc::new(config), name).map_err(std::io::Error::other)?;
        while connection.is_handshaking() {
            connection.complete_io(&mut socket)?;
        }
        Ok(connection.protocol_version().map_or("secure".to_owned(), |version| format!("{version:?}")))
    };
    match attempt() {
        Ok(version) => Ended::Passed(format!("The server's certificate is trusted ({version})")),
        Err(error) => {
            let said = error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<rustls::Error>())
                .map(|inner| format!("{inner:?}"));
            let said = said.unwrap_or_default();
            let (reason, next) = if said.contains("Expired") {
                ("The server's certificate has run out.", "Renew the certificate on the server.")
            } else if said.contains("UnknownIssuer") {
                (
                    "The server's certificate isn't one this device trusts. It may be one the server made for itself.",
                    "Use a certificate from a known authority, or use the server's http address on a network you trust.",
                )
            } else if said.contains("NotValidForName") {
                (
                    "The server's certificate is for a different name than the one in the address.",
                    "Use the name the certificate was made for.",
                )
            } else if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) {
                (
                    "The server didn't finish the secure handshake in time.",
                    "Try again; if it keeps happening, check the server.",
                )
            } else {
                ("The secure connection couldn't be made.", "Check that this address is meant to be https.")
            };
            Ended::Failed(format!("{reason} ({error})"), next.into())
        }
    }
}

fn about(api: &Api) -> Ended {
    match api.server_info() {
        Ok(info) => Ended::Passed(format!("{} (WittyMediaServer)", info.name)),
        Err(words) => Ended::Failed(
            words,
            "Check that this is a WittyMediaServer address and that the server is up to date and set up.".into(),
        ),
    }
}

fn signed_in(api: &mut Api) -> Ended {
    match api.me() {
        Ok(()) => Ended::Passed(format!("Signed in as {}", api.name().unwrap_or("this account"))),
        Err(words) => Ended::Failed(
            words,
            "Sign in again. If that fails, ask whoever runs the server whether the account still exists.".into(),
        ),
    }
}

fn live(api: &Api) -> Ended {
    match api.events(None) {
        Stream::Open(_) => Ended::Passed("The server accepted the live connection".into()),
        Stream::SignedOut => Ended::Failed("The server says the sign-in is over.".into(), "Sign in again.".into()),
        Stream::Failed(why) => Ended::Failed(
            format!("The live connection failed: {why}."),
            "Pages still work, but they won't update by themselves. Check for a proxy that cuts long connections."
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_says_where_it_stopped_and_what_to_try() {
        let mut report = Report::new("http://made-up.example:1");
        end(&mut report, 0, Ended::Passed("made-up.example is at 10.0.0.2".into()), 4);
        end(&mut report, 1, Ended::Failed("Nothing answered in time.".into(), "Check the server.".into()), 6000);
        for at in 2..6 {
            end(&mut report, at, Ended::Skipped("An earlier step failed.".into()), 0);
        }
        report.done = true;
        let text = report.text();
        assert!(text.contains("It stopped at: reach the server."), "{text}");
        assert!(text.contains("2. Reach the server: Failed (6000 ms)"), "{text}");
        assert!(text.contains("What to try: Check the server."), "{text}");
        assert!(text.contains("5. Check the sign-in: Skipped"), "{text}");
        assert!(text.contains("No keys, tokens or passwords"), "{text}");
    }

    #[test]
    fn a_server_that_is_not_there_fails_at_reaching_it_and_the_rest_are_skipped() {
        // A port nothing listens on: bind to find a free one and let it go.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let report = connection_check(&format!("http://127.0.0.1:{port}"), None, |_| {});
        let states: Vec<_> = report.steps.iter().map(|step| step.state.clone()).collect();
        assert_eq!(states[0], StepState::Passed);
        assert_eq!(states[1], StepState::Failed, "{}", report.text());
        assert!(states[2..].iter().all(|state| *state == StepState::Skipped));
        assert!(report.done);
    }

    #[test]
    fn an_address_that_is_not_one_stops_at_the_first_step() {
        let report = connection_check("not an address", None, |_| {});
        assert_eq!(report.steps[0].state, StepState::Failed);
        assert!(report.failed().is_some_and(|step| step.why.is_some()));
    }
}
