//! Where a server is really asked. A server is known by its address at home everywhere in the app. While it is reached
//! from away, a node in this app carries what is asked of that address: the node listens on this device only, and wants a
//! secret with each request. That is said here, once for each server, and every HTTP agent of the app goes by it
//! ([`ByWay`]), so nothing else has to know.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ureq::http::{HeaderMap, HeaderValue, Request, Response, Uri};
use ureq::middleware::{Middleware, MiddlewareNext};
use ureq::{Body, Error, SendBody};

/// The header the node wants its secret in.
pub const SECRET: &str = "x-witty-connect";
/// The header the node puts on an answer of its own, when the server gave none. That it is there is what counts: its value
/// says why, and an older node only says `1`.
const FAULT: &str = "x-witty-connect-error";
/// How long a request waits for a connection that is being made.
const WAIT: Duration = Duration::from_secs(20);
/// How long the node is given to say why. It waits for a way through before it does.
const ASKED: Duration = Duration::from_secs(45);

/// Why the node answered instead of the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The server doesn't have this device on its list any more.
    NotListed,
    /// The server is there, and still starting.
    Starting,
    /// There is no way to the server just now. The node keeps trying.
    Away,
}

impl Fault {
    const ALL: [Self; 3] = [Self::NotListed, Self::Starting, Self::Away];

    fn of(headers: &HeaderMap) -> Option<Self> {
        Some(match headers.get(FAULT)?.as_bytes() {
            b"device_not_listed" => Self::NotListed,
            b"server_starting" => Self::Starting,
            _ => Self::Away,
        })
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::NotListed => "This device needs a new invitation",
            Self::Starting => "The server is starting",
            Self::Away => "Can't reach your server right now",
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::NotListed => {
                "This device was taken off the server's list, so it can't connect from away. Ask for a new invitation, or connect it again at home."
            }
            Self::Starting => "The server is starting. This usually takes a minute or two, and the app keeps trying.",
            Self::Away => "Your server can't be reached from here right now. The app keeps trying.",
        }
    }

    /// The fault a request ended with, if that is why it did.
    pub fn in_error(error: &Error) -> Option<Self> {
        if let Error::Other(why) = error { why.downcast_ref::<Self>().copied() } else { None }
    }

    /// The fault that words made from such an error tell of.
    pub fn in_words(words: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fault| words.contains(fault.words()))
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.words())
    }
}

impl std::error::Error for Fault {}

/// What a connection carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carries {
    /// In kilobits a second, at first.
    pub kbps: i32,
    /// The tallest picture a relay allows, in lines.
    pub height: Option<u32>,
}

#[derive(Clone)]
enum Way {
    /// It is being made: what is asked meanwhile waits for it.
    Opening,
    Open {
        port: u16,
        secret: String,
    },
}

static CARRIES: Mutex<BTreeMap<String, Carries>> = Mutex::new(BTreeMap::new());

/// Why each server's last answer through its node was the node's own.
static FAULTS: Mutex<BTreeMap<String, Fault>> = Mutex::new(BTreeMap::new());

static WAYS: Mutex<BTreeMap<String, Way>> = Mutex::new(BTreeMap::new());
static CHANGED: Condvar = Condvar::new();

thread_local! {
    static STRAIGHT: Cell<bool> = const { Cell::new(false) };
}

fn ways() -> MutexGuard<'static, BTreeMap<String, Way>> {
    WAYS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The part of an address that names a server.
fn origin(address: &str) -> String {
    let end = address.find("://").map_or(0, |at| at + 3);
    let rest = address[end..].find(['/', '?', '#']).map_or(address.len(), |at| at + end);
    address[..rest].to_ascii_lowercase()
}

fn set(server: &str, way: Option<Way>) {
    let mut ways = ways();
    match way {
        Some(way) => drop(ways.insert(origin(server), way)),
        None => drop(ways.remove(&origin(server))),
    }
    CHANGED.notify_all();
}

/// A connection to this server is being made: what is asked of it waits a little.
pub fn opening(server: &str) {
    set(server, Some(Way::Opening));
}

/// What is asked of this server goes to `port` on this device from now on, with `secret`.
pub fn open(server: &str, port: u16, secret: &str) {
    set(server, Some(Way::Open { port, secret: secret.to_owned() }));
}

/// This server is asked where it is again.
pub fn close(server: &str) {
    set(server, None);
}

/// The same, unless another connection to it was made meanwhile.
pub fn close_port(server: &str, was: u16) {
    if matches!(ways().get(&origin(server)), Some(Way::Open { port, .. }) if *port == was) {
        close(server);
    }
}

/// Says how much the connection to this server is taken to carry.
pub fn carries(server: &str, carries: Carries) {
    CARRIES.lock().unwrap_or_else(PoisonError::into_inner).insert(origin(server), carries);
}

fn carried(server: &str) -> Option<Carries> {
    let server = origin(server);
    let open = matches!(ways().get(&server), Some(Way::Open { .. }));
    open.then(|| CARRIES.lock().unwrap_or_else(PoisonError::into_inner).get(&server).copied())?
}

/// How much to ask of this server at first, in kilobits a second, while it is reached from away.
pub fn most(server: &str) -> Option<i32> {
    carried(server).map(|carries| carries.kbps)
}

/// The tallest picture to ask of this server, in lines, while a relay that allows no taller one is in between.
pub fn tallest(server: &str) -> Option<u32> {
    carried(server)?.height
}

/// Why the last thing asked of this server got no answer from it, while it is reached from away.
pub fn fault(server: &str) -> Option<Fault> {
    let server = origin(server);
    let open = matches!(ways().get(&server), Some(Way::Open { .. }));
    open.then(|| FAULTS.lock().unwrap_or_else(PoisonError::into_inner).get(&server).copied())?
}

/// Asks the node itself, before anything goes by it, why the server isn't reached. `None` when it says nothing of that.
pub fn ask_why(port: u16, secret: &str) -> Option<Fault> {
    let config = ureq::Agent::config_builder().proxy(None).http_status_as_error(false);
    let agent = ureq::Agent::from(config.timeout_global(Some(ASKED)).build());
    let asked = agent.get(format!("http://127.0.0.1:{port}/api/v2/server")).header(SECRET, secret).call();
    Fault::of(asked.ok()?.headers())
}

/// Does something with every server asked where it is itself, such as finding out whether this device is home again.
pub fn straight<A>(work: impl FnOnce() -> A) -> A {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            STRAIGHT.set(self.0);
        }
    }
    let _back = Back(STRAIGHT.replace(true));
    work()
}

/// The port and the secret for this server, once its connection is there.
fn way_of(server: &str) -> Option<(u16, String)> {
    if STRAIGHT.get() {
        return None;
    }
    let until = Instant::now() + WAIT;
    let mut ways = ways();
    loop {
        match ways.get(server)? {
            Way::Open { port, secret } => return Some((*port, secret.clone())),
            Way::Opening => {
                let left = until.checked_duration_since(Instant::now())?;
                ways = CHANGED.wait_timeout(ways, left).unwrap_or_else(PoisonError::into_inner).0;
            }
        }
    }
}

/// The address that is really asked for this one, and the secret that goes with it. For what isn't asked by an agent of
/// the app, such as a page in a web view.
pub fn through(address: &str) -> Option<(String, String)> {
    let server = origin(address);
    let (port, secret) = way_of(&server)?;
    Some((format!("http://127.0.0.1:{port}{}", &address[server.len()..]), secret))
}

/// Sends what is asked of a server that is reached from away to the node on this device.
#[derive(Clone, Copy, Debug, Default)]
pub struct ByWay;

impl Middleware for ByWay {
    fn handle(&self, mut request: Request<SendBody>, next: MiddlewareNext) -> Result<Response<Body>, Error> {
        let asked = request.uri().to_string();
        let Some((address, secret)) = through(&asked) else { return next.handle(request) };
        {
            *request.uri_mut() = address.parse::<Uri>().map_err(|error| Error::Other(Box::new(error)))?;
            let secret = HeaderValue::from_str(&secret).map_err(|error| Error::Other(Box::new(error)))?;
            request.headers_mut().insert(SECRET, secret);
        }
        let answer = next.handle(request)?;
        // Only here, on an answer that came by the node, does the header mean anything.
        let fault = Fault::of(answer.headers());
        let mut faults = FAULTS.lock().unwrap_or_else(PoisonError::into_inner);
        match fault {
            Some(fault) => {
                faults.insert(origin(&asked), fault);
                Err(Error::Other(Box::new(fault)))
            }
            None => {
                faults.remove(&origin(&asked));
                Ok(answer)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nodes_own_answers_are_told_by_the_header_being_there() {
        let said = |value: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(FAULT, HeaderValue::from_static(value));
            Fault::of(&headers)
        };
        assert_eq!(Fault::of(&HeaderMap::new()), None);
        assert_eq!(said("device_not_listed"), Some(Fault::NotListed));
        assert_eq!(said("server_starting"), Some(Fault::Starting));
        for other in ["server_away", "1", "something_new", ""] {
            assert_eq!(said(other), Some(Fault::Away), "{other}");
        }
        for fault in Fault::ALL {
            let error = Error::Other(Box::new(fault));
            assert_eq!(Fault::in_error(&error), Some(fault));
            assert_eq!(Fault::in_words(&format!("The movie stopped coming: {error}")), Some(fault));
        }
        assert_eq!(Fault::in_words("The server answered 502 for the movie."), None);
    }

    #[test]
    fn only_the_server_that_is_away_is_asked_elsewhere() {
        open("https://Home.example:8443", 4711, "s3cret");
        let asked = |address: &str| through(address);
        assert_eq!(
            asked("https://home.example:8443/api/v2/me?x=1"),
            Some(("http://127.0.0.1:4711/api/v2/me?x=1".into(), "s3cret".into()))
        );
        assert_eq!(asked("https://home.example/api/v2/me"), None);
        assert_eq!(asked("https://home.example:8443.elsewhere.example/"), None);
        assert_eq!(straight(|| asked("https://home.example:8443/")), None);
        close("https://home.example:8443");
        assert_eq!(asked("https://home.example:8443/"), None);
    }
}
