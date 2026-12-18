//! Finding servers on the local network: mDNS / DNS-SD for `_wittymedia._tcp` (the server's CLIENT-API.md, "Finding a
//! server"). Everything that arrives is untrusted: being announced opens nothing, and the app checks the server's
//! identity when it connects.
//!
//! A small reader of our own, on a plain UDP socket and no other crate, so nothing is added to a weak machine and
//! nothing runs except while the screen that lists servers is open. The question goes to the multicast group from an
//! ordinary port, so servers answer that port directly (RFC 6762, 6.7): nothing joins a group, and no multicast lock
//! is needed to hear the answers.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use witty_shell::Waker;

const SERVICE: &str = "_wittymedia._tcp.local";
/// The multicast group and port of mDNS.
pub const GROUP: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353));
/// How often the question is asked again while the screen is open.
const ASK_EVERY: Duration = Duration::from_secs(5);
/// A server that has stopped answering leaves the list after this long. Multicast is often dropped for a moment, and a
/// row that blinks out takes the remote's focus with it.
const FORGET_AFTER: Duration = Duration::from_secs(20);
const MOST: usize = 32;
const LONGEST_NAME: usize = 80;

/// A server that announced itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its stable identity: 32 hexadecimal digits.
    pub id: String,
    pub name: String,
    pub url: String,
}

/// What an announcement may point at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rules {
    /// Allows this machine's own address, which only tests have a use for.
    pub loopback: bool,
}

/// The question: who has `_wittymedia._tcp`?
pub fn question() -> Vec<u8> {
    ask(&[(SERVICE.to_owned(), 12)])
}

/// A question for each of these names and kinds of record (12 is a pointer, 33 a service, 16 text, 1 an address). The
/// top bit of the class asks to be answered at this port, not to everyone.
fn ask(wanted: &[(String, u16)]) -> Vec<u8> {
    let mut packet = vec![0, 0, 0, 0, 0, wanted.len() as u8, 0, 0, 0, 0, 0, 0];
    for (name, kind) in wanted {
        for label in name.split('.') {
            packet.push(label.len().min(63) as u8);
            packet.extend(&label.as_bytes()[..label.len().min(63)]);
        }
        packet.push(0);
        packet.extend(kind.to_be_bytes());
        packet.extend([0x80, 1]);
    }
    packet
}

/// What a packet names without saying: an instance with no service or text yet, a host with no address. Some servers
/// answer the first question with only the pointer, and the rest is for asking.
fn missing(packet: &[u8]) -> Vec<(String, u16)> {
    let records = records(packet);
    let mut wanted = Vec::new();
    for pointer in records.iter().filter(|record| record.kind == 12 && record.name == SERVICE) {
        let Some((instance, _)) = name_at(packet, pointer.at) else { continue };
        for kind in [33_u16, 16] {
            if !records.iter().any(|record| record.kind == usize::from(kind) && record.name == instance) {
                wanted.push((instance.clone(), kind));
            }
        }
    }
    for srv in records.iter().filter(|record| record.kind == 33) {
        let Some((host, _)) = name_at(packet, srv.at + 6) else { continue };
        if !records.iter().any(|record| record.kind == 1 && record.name == host) {
            wanted.push((host, 1));
        }
    }
    wanted.truncate(16);
    wanted
}

/// A name in the packet, read through its compression pointers. `None` for anything that isn't well formed.
fn name_at(packet: &[u8], mut at: usize) -> Option<(String, usize)> {
    let mut name = String::new();
    let mut after = None;
    for _ in 0..32 {
        let length = *packet.get(at)? as usize;
        match length {
            0 => return Some((name, after.unwrap_or(at + 1))),
            length if length & 0xc0 == 0xc0 => {
                let low = *packet.get(at + 1)? as usize;
                after.get_or_insert(at + 2);
                at = (length & 0x3f) << 8 | low;
            }
            length if length > 63 => return None,
            length => {
                let label = packet.get(at + 1..at + 1 + length)?;
                if !name.is_empty() {
                    name.push('.');
                }
                name.push_str(&String::from_utf8_lossy(label));
                at += 1 + length;
            }
        }
    }
    None
}

fn number(packet: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*packet.get(at)?, *packet.get(at + 1)?]) as usize)
}

/// One record: its name, type and data.
struct Record<'a> {
    name: String,
    kind: usize,
    data: &'a [u8],
    at: usize,
}

fn records(packet: &[u8]) -> Vec<Record<'_>> {
    let mut found = Vec::new();
    let (Some(questions), Some(answers), Some(more), Some(extra)) =
        (number(packet, 4), number(packet, 6), number(packet, 8), number(packet, 10))
    else {
        return found;
    };
    let mut at = 12;
    for _ in 0..questions {
        let Some((_, next)) = name_at(packet, at) else { return found };
        at = next + 4;
    }
    for _ in 0..(answers + more + extra).min(256) {
        let Some((name, next)) = name_at(packet, at) else { return found };
        let (Some(kind), Some(length)) = (number(packet, next), number(packet, next + 8)) else { return found };
        let Some(data) = packet.get(next + 10..next + 10 + length) else { return found };
        found.push(Record { name, kind, data, at: next + 10 });
        at = next + 10 + length;
    }
    found
}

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

/// The servers announced in a packet: an instance of the service with its text, its port and a host that has an address.
pub fn parse(packet: &[u8], rules: Rules) -> Vec<Found> {
    let records = records(packet);
    let mut found = Vec::new();
    for srv in records.iter().filter(|record| record.kind == 33 && record.name.ends_with(&format!(".{SERVICE}"))) {
        let (Some(port), Some((host, _))) = (number(srv.data, 4), name_at(packet, srv.at + 6)) else { continue };
        let Some(pairs) =
            records.iter().find(|record| record.kind == 16 && record.name == srv.name).map(|r| text(r.data))
        else {
            continue;
        };
        let value = |key: &str| pairs.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
        let address = records.iter().find_map(|record| match (record.kind, record.data) {
            (1, [a, b, c, d]) if record.name == host => Some(Ipv4Addr::new(*a, *b, *c, *d)),
            _ => None,
        });
        let (Some(id), Some(address)) = (value("id"), address) else { continue };
        if let Some(server) =
            make(id, value("name").unwrap_or_default(), address, port, value("tls") == Some("1"), rules)
        {
            found.push(server);
        }
    }
    found
}

/// A server as the screen may show it, or `None` if any part can't be used. An announcement can't point at this
/// machine itself, or at an address that isn't a home network's: that is a way to reach what only it can.
pub fn make(id: &str, name: &str, address: Ipv4Addr, port: usize, tls: bool, rules: Rules) -> Option<Found> {
    let identity = id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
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
    pub fn forget_quiet(&mut self, now: Instant) -> bool {
        let before = self.servers.len();
        self.servers.retain(|(_, at)| now.saturating_duration_since(*at) < FORGET_AFTER);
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
    /// Where the thread listens, so that dropping can wake it.
    own: Option<SocketAddr>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Browser {
    /// Starts asking `group` (the multicast group, or a test's own listener) and wakes the app when the list changes.
    pub fn start(group: SocketAddr, rules: Rules, waker: &Waker) -> Self {
        let found = Arc::new(Mutex::new(List::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok();
        let own = socket.as_ref().and_then(|socket| socket.local_addr().ok()).map(|at| match at {
            SocketAddr::V4(at) => SocketAddr::from((Ipv4Addr::LOCALHOST, at.port())),
            other => other,
        });
        let thread = socket.map(|socket| {
            let (found, stop, waker) = (found.clone(), stop.clone(), waker.clone());
            std::thread::spawn(move || listen(&socket, group, rules, &found, &stop, &waker))
        });
        Self { found, stop, own, thread }
    }

    pub fn list(&self) -> Vec<Found> {
        self.found.lock().map(|list| list.all()).unwrap_or_default()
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

fn listen(socket: &UdpSocket, group: SocketAddr, rules: Rules, found: &Mutex<List>, stop: &AtomicBool, waker: &Waker) {
    let mut packet = [0_u8; 4096];
    let mut asked = None::<Instant>;
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        let mut changed = false;
        if asked.is_none_or(|at| now.duration_since(at) >= ASK_EVERY) {
            asked = Some(now);
            if let Err(error) = socket.send_to(&question(), group) {
                log::debug!("The question for servers wasn't sent: {error}");
            }
        }
        // Waits for an answer, and for no longer than until the question is due again.
        let wait = ASK_EVERY.saturating_sub(now.duration_since(asked.unwrap_or(now))).max(Duration::from_millis(50));
        let _ = socket.set_read_timeout(Some(wait));
        if let Ok((length, _)) = socket.recv_from(&mut packet) {
            if let Ok(mut list) = found.lock() {
                for server in parse(&packet[..length], rules) {
                    changed |= list.heard(server, Instant::now());
                }
            }
            let wanted = missing(&packet[..length]);
            if !wanted.is_empty() {
                let _ = socket.send_to(&ask(&wanted), group);
            }
        }
        if let Ok(mut list) = found.lock() {
            changed |= list.forget_quiet(Instant::now());
        }
        if changed && !stop.load(Ordering::Relaxed) {
            waker.wake();
        }
    }
}

/// An announcement as a server sends it, for tests that need a server to be found: the instance, its text, its port and
/// host, and the host's address.
#[doc(hidden)]
pub fn announcement(instance: &str, text: &[&str], port: u16, host: &str, address: [u8; 4]) -> Vec<u8> {
    answer(instance, text, port, host, address, true)
}

fn answer(instance: &str, text: &[&str], port: u16, host: &str, address: [u8; 4], whole: bool) -> Vec<u8> {
    fn name(out: &mut Vec<u8>, name: &str) {
        for label in name.split('.') {
            out.push(label.len() as u8);
            out.extend(label.as_bytes());
        }
        out.push(0);
    }
    fn record(out: &mut Vec<u8>, owner: &str, kind: u16, data: &[u8]) {
        name(out, owner);
        out.extend(kind.to_be_bytes());
        out.extend([0, 1, 0, 0, 0, 120]);
        out.extend((data.len() as u16).to_be_bytes());
        out.extend(data);
    }
    let mut packet = vec![0, 0, 0x84, 0, 0, 0, 0, if whole { 4 } else { 1 }, 0, 0, 0, 0];
    let full = format!("{instance}.{SERVICE}");
    let mut pointer = Vec::new();
    name(&mut pointer, &full);
    record(&mut packet, SERVICE, 12, &pointer);
    if !whole {
        return packet;
    }
    let mut data = Vec::new();
    for entry in text {
        data.push(entry.len() as u8);
        data.extend(entry.as_bytes());
    }
    record(&mut packet, &full, 16, &data);
    let mut srv = vec![0, 0, 0, 0];
    srv.extend(port.to_be_bytes());
    name(&mut srv, host);
    record(&mut packet, &full, 33, &srv);
    record(&mut packet, host, 1, &address);
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn home(text: &[&str], address: [u8; 4]) -> Vec<Found> {
        parse(&announcement("Test (0123)", text, 8080, "wms-01234567.local", address), Rules::default())
    }

    #[test]
    fn an_announced_server_is_read_from_its_records() {
        let id = format!("id={ID}");
        let found = home(&[&id, "name=Living room", "v=0.10", "api=2", "tls=0"], [192, 168, 1, 20]);
        assert_eq!(
            found,
            [Found { id: ID.into(), name: "Living room".into(), url: "http://192.168.1.20:8080".into() }]
        );
        let found = home(&[&id, "name=Safe", "tls=1"], [10, 0, 0, 2]);
        assert_eq!(found[0].url, "https://10.0.0.2:8080");
    }

    #[test]
    fn what_cannot_be_used_is_left_out() {
        let id = format!("id={ID}");
        // Not a home address, this machine, nothing there, no identity, or no text.
        for address in [[8, 8, 8, 8], [127, 0, 0, 1], [0, 0, 0, 0]] {
            assert!(home(&[&id, "name=X"], address).is_empty(), "{address:?}");
        }
        assert!(home(&["id=short", "name=X"], [192, 168, 1, 2]).is_empty());
        assert!(home(&[], [192, 168, 1, 2]).is_empty());
        // Only a test may point at this machine.
        let packet = announcement("T (0123)", &[&id], 9, "h.local", [127, 0, 0, 1]);
        assert_eq!(parse(&packet, Rules { loopback: true }).len(), 1);
    }

    #[test]
    fn a_name_is_cleaned_and_a_missing_one_is_the_products() {
        let id = format!("id={ID}");
        assert_eq!(home(&[&id, "name=  Den\u{7}  "], [192, 168, 1, 2])[0].name, "Den");
        assert_eq!(home(&[&id], [192, 168, 1, 2])[0].name, "WittyMediaServer");
        let long = format!("name={}", "x".repeat(200));
        assert_eq!(home(&[&id, &long], [192, 168, 1, 2])[0].name.len(), LONGEST_NAME);
    }

    #[test]
    fn broken_packets_are_read_as_nothing() {
        let good = announcement("T (0123)", &[&format!("id={ID}")], 80, "h.local", [192, 168, 1, 2]);
        for end in 0..good.len() {
            let _ = parse(&good[..end], Rules::default());
        }
        // A pointer that points at itself ends, and so does a header that promises more than there is.
        let mut looped = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xc0, 12];
        looped.extend([0; 10]);
        assert!(parse(&looped, Rules::default()).is_empty());
        assert!(parse(&[0xff; 64], Rules::default()).is_empty());
    }

    #[test]
    fn what_a_bare_pointer_leaves_out_is_asked_for() {
        let bare = answer("Den (0123)", &[], 0, "", [0; 4], false);
        assert!(parse(&bare, Rules::default()).is_empty());
        let wanted = missing(&bare);
        assert_eq!(
            wanted,
            [
                ("Den (0123)._wittymedia._tcp.local".to_owned(), 33),
                ("Den (0123)._wittymedia._tcp.local".to_owned(), 16)
            ]
        );
        // A whole announcement leaves nothing to ask for.
        let id = format!("id={ID}");
        assert!(missing(&announcement("Den (0123)", &[&id], 80, "h.local", [192, 168, 1, 2])).is_empty());
        assert!(!ask(&wanted).is_empty());
    }

    #[test]
    fn the_question_is_for_the_service() {
        let asked = question();
        assert_eq!(&asked[..12], [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert!(asked.windows(11).any(|part| part == b"_wittymedia"));
    }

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

    #[test]
    fn the_list_has_a_most() {
        let now = Instant::now();
        let mut list = List::default();
        for number in 0..MOST + 5 {
            let server = Found { id: number.to_string(), name: String::new(), url: String::new() };
            list.heard(server, now);
        }
        assert_eq!(list.all().len(), MOST);
        assert_eq!(list.all()[0].id, "5");
    }
}
