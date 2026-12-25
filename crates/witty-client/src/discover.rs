//! Finding servers on the local network: mDNS / DNS-SD for `_wittymedia._tcp` (the server's CLIENT-API.md, "Finding a
//! server"). Everything that arrives is untrusted: being announced opens nothing, and the app checks the server's
//! identity when it connects.
//!
//! Where the answers come from depends on the system (see `multicast` and `apple`). A small reader of our own, on a plain UDP socket and no other crate, so nothing is added to a weak machine and
//! nothing runs except while the screen that lists servers is open. The question goes to the multicast group from an
//! ordinary port, so servers answer that port directly (RFC 6762, 6.7): nothing joins a group, and no multicast lock
//! is needed to hear the answers.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(not(target_vendor = "apple"))]
use std::time::Duration;
use std::time::Instant;

use witty_shell::Waker;

#[cfg(target_vendor = "apple")]
pub(crate) mod apple;
#[cfg(not(target_vendor = "apple"))]
mod multicast;
#[cfg(not(target_vendor = "apple"))]
pub use multicast::announcement;
#[cfg(not(target_vendor = "apple"))]
mod question;

/// The multicast group and port of mDNS. Apple systems don't ask it themselves: the system does.
pub const GROUP: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353));

/// A server that has stopped answering leaves the list after this long (where the system doesn't say so itself).
/// Multicast is often dropped for a moment, and a row that blinks out takes the remote's focus with it.
#[cfg(not(target_vendor = "apple"))]
const FORGET_AFTER: Duration = Duration::from_secs(20);
const MOST: usize = 32;
const LONGEST_NAME: usize = 80;

/// A server that announced itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its stable identity: the same `id` getServer answers (letters, digits, `-` and `_`).
    pub id: String,
    pub name: String,
    pub url: String,
}

/// What an announcement may point at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rules {
    /// Asks nothing of the network, for tests.
    pub quiet: bool,
    /// Allows this machine's own address, which only tests have a use for.
    pub loopback: bool,
}

/// The client API major version this app speaks; a server announcing another (`api=` in its TXT record) is left out.
pub const API: &str = "2";

/// The `key=value` strings of a TXT record.
fn text(data: &[u8]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut at = 0;
    while let Some(&length) = data.get(at) {
        let Some(entry) = data.get(at + 1..at + 1 + length as usize) else { break };
        let entry = String::from_utf8_lossy(entry);
        if let Some((key, value)) = entry.split_once('=') {
            pairs.push((key.to_ascii_lowercase(), value.to_owned()));
        }
        at += 1 + length as usize;
    }
    pairs
}

/// A server as the screen may show it, or `None` if any part can't be used. An announcement can't point at this
/// machine itself, or at an address that isn't a home network's: that is a way to reach what only it can.
pub fn make(id: &str, name: &str, address: Ipv4Addr, port: usize, tls: bool, rules: Rules) -> Option<Found> {
    let identity = (1..=64).contains(&id.len())
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    let home = address.is_private() || address.is_link_local() || is_shared(address);
    if !identity || !(1..=65535).contains(&port) || address.is_unspecified() {
        return None;
    }
    if !(home && !address.is_loopback() || rules.loopback && address.is_loopback()) {
        return None;
    }
    let scheme = if tls { "https" } else { "http" };
    Some(Found { id: id.to_owned(), name: clean(name), url: format!("{scheme}://{address}:{port}") })
}

/// 100.64.0.0/10, which some home routers hand out.
fn is_shared(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    first == 100 && (64..128).contains(&second)
}

fn clean(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(LONGEST_NAME).collect();
    if name.is_empty() { "WittyMediaServer".to_owned() } else { name }
}

/// The servers heard, in the order they were first heard: a list that sorted itself as servers answered would move
/// another server under the remote's focus as OK was pressed. One that has gone quiet leaves after a while.
#[derive(Default)]
pub struct List {
    servers: Vec<(Found, Instant)>,
}

impl List {
    /// Notes that a server was heard. `true` when the list changed.
    pub fn heard(&mut self, server: Found, now: Instant) -> bool {
        if let Some((known, at)) = self.servers.iter_mut().find(|(known, _)| known.id == server.id) {
            *at = now;
            return std::mem::replace(known, server.clone()) != server;
        }
        if self.servers.len() >= MOST {
            self.servers.remove(0);
        }
        self.servers.push((server, now));
        true
    }

    /// Lets go of what hasn't answered for a while. `true` when that changed the list.
    #[cfg(not(target_vendor = "apple"))]
    pub fn forget_quiet(&mut self, now: Instant) -> bool {
        let before = self.servers.len();
        self.servers.retain(|(_, at)| now.saturating_duration_since(*at) < FORGET_AFTER);
        self.servers.len() != before
    }

    /// Lets go of a server the system says has gone. `true` when that changed the list.
    #[cfg(target_vendor = "apple")]
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.servers.len();
        self.servers.retain(|(server, _)| server.id != id);
        self.servers.len() != before
    }

    pub fn all(&self) -> Vec<Found> {
        self.servers.iter().map(|(server, _)| server.clone()).collect()
    }
}

/// Asks the network for servers while it lives, and stops when it is dropped.
pub struct Browser {
    found: Arc<Mutex<List>>,
    stop: Arc<AtomicBool>,
    /// The person hasn't let the app look at the local network.
    denied: Arc<AtomicBool>,
    /// Where the thread listens, so that dropping can wake it.
    own: Option<SocketAddr>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Browser {
    /// Starts asking `group` (the multicast group, or a test's own listener) and wakes the app when the list changes.
    pub fn start(group: SocketAddr, rules: Rules, waker: &Waker) -> Self {
        let found = Arc::new(Mutex::new(List::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let denied = Arc::new(AtomicBool::new(false));
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok();
        let own = socket.as_ref().and_then(|socket| socket.local_addr().ok()).map(|at| match at {
            SocketAddr::V4(at) => SocketAddr::from((Ipv4Addr::LOCALHOST, at.port())),
            other => other,
        });
        let thread = socket.filter(|_| !rules.quiet).map(|socket| {
            let (found, stop, waker) = (found.clone(), stop.clone(), waker.clone());
            #[cfg(target_vendor = "apple")]
            let denied = denied.clone();
            std::thread::spawn(move || {
                #[cfg(not(target_vendor = "apple"))]
                multicast::listen(&socket, group, rules, &found, &stop, &waker);
                // The system's own DNS-SD finds them; no group is asked.
                #[cfg(target_vendor = "apple")]
                apple::listen(&socket, rules, &found, (&stop, &denied), &waker);
                #[cfg(target_vendor = "apple")]
                let _ = group;
            })
        });
        Self { found, stop, denied, own, thread }
    }

    pub fn list(&self) -> Vec<Found> {
        self.found.lock().map(|list| list.all()).unwrap_or_default()
    }

    /// Whether the system keeps the app from looking, because the person hasn't let it.
    pub fn is_denied(&self) -> bool {
        self.denied.load(Ordering::Relaxed)
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // The thread is waiting for a packet: one to itself lets it see that it's done.
        if let (Some(own), Ok(socket)) = (self.own, UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))) {
            let _ = socket.send_to(&[], own);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_a_most() {
        let now = Instant::now();
        let mut list = List::default();
        // Rows stay where they are as others come, whatever they are called and however often each is heard.
        for (at, id) in ["b", "c", "a", "b", "a"].into_iter().enumerate() {
            list.heard(Found { id: id.into(), name: at.to_string(), url: String::new() }, now);
        }
        assert_eq!(list.all().iter().map(|server| server.id.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
        let mut list = List::default();
        for number in 0..MOST + 5 {
            let server = Found { id: number.to_string(), name: String::new(), url: String::new() };
            list.heard(server, now);
        }
        assert_eq!(list.all().len(), MOST);
        assert_eq!(list.all()[0].id, "5");
    }

    #[cfg(not(target_vendor = "apple"))]
    #[test]
    fn the_list_keeps_the_order_it_was_heard_in_and_forgets_the_quiet() {
        let server =
            |id: &str, name: &str| Found { id: id.into(), name: name.into(), url: "http://192.168.1.2:1".into() };
        let now = Instant::now();
        let mut list = List::default();
        assert!(list.heard(server("b", "B"), now));
        assert!(list.heard(server("a", "A"), now));
        assert!(!list.heard(server("b", "B"), now), "heard again, nothing new");
        assert!(list.heard(server("b", "Bee"), now), "a new name is news");
        assert_eq!(list.all().iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        // `a` is heard later and `b` stays quiet.
        let later = now + FORGET_AFTER;
        list.heard(server("a", "A"), later);
        assert!(list.forget_quiet(later));
        assert_eq!(list.all().len(), 1);
        assert!(!list.forget_quiet(later));
    }
}
