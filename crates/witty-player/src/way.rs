//! Where a server is really asked. A server is known by its address at home everywhere in the app. While it is reached
//! from away, a node in this app carries what is asked of that address: the node listens on this device only, and wants a
//! secret with each request. That is said here, once for each server, and every HTTP agent of the app goes by it
//! ([`ByWay`]), so nothing else has to know.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ureq::http::{HeaderValue, Request, Response, Uri};
use ureq::middleware::{Middleware, MiddlewareNext};
use ureq::{Body, Error, SendBody};

/// The header the node wants its secret in.
pub const SECRET: &str = "x-witty-connect";
/// How long a request waits for a connection that is being made.
const WAIT: Duration = Duration::from_secs(20);

#[derive(Clone)]
enum Way {
    /// It is being made: what is asked meanwhile waits for it.
    Opening,
    Open { port: u16, secret: String },
}

/// What each connection is taken to carry at first, in kilobits a second.
static CARRIES: Mutex<BTreeMap<String, i32>> = Mutex::new(BTreeMap::new());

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
pub fn carries(server: &str, kbps: i32) {
    CARRIES.lock().unwrap_or_else(PoisonError::into_inner).insert(origin(server), kbps);
}

/// How much to ask of this server at first, in kilobits a second, while it is reached from away.
pub fn most(server: &str) -> Option<i32> {
    let server = origin(server);
    let open = matches!(ways().get(&server), Some(Way::Open { .. }));
    open.then(|| CARRIES.lock().unwrap_or_else(PoisonError::into_inner).get(&server).copied())?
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
        if let Some((address, secret)) = through(&request.uri().to_string()) {
            *request.uri_mut() = address.parse::<Uri>().map_err(|error| Error::Other(Box::new(error)))?;
            let secret = HeaderValue::from_str(&secret).map_err(|error| Error::Other(Box::new(error)))?;
            request.headers_mut().insert(SECRET, secret);
        }
        next.handle(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
