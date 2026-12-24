//! Hears from the system that this computer is on another network: Wi-Fi to cable, home to a café, a VPN on or off. It
//! costs nothing while nothing changes.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::time::Duration;

use if_watch::tokio::IfWatcher;
use if_watch::{IfEvent, IpNet};

use super::{Heard, Inbox};

/// A change comes as several addresses going and coming. This long after the last of them it is told of, once.
const QUIET: Duration = Duration::from_secs(2);

/// Listens for as long as the app runs.
pub(super) fn watch() {
    let listening = || {
        if let Err(error) = listen() {
            log::warn!("A change of network isn't heard here: {error}");
        }
    };
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        if let Err(error) = std::thread::Builder::new().name("network".into()).spawn(listening) {
            log::warn!("No thread to hear of another network: {error}");
        }
    });
}

fn listen() -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(async {
        let mut watcher = IfWatcher::new()?;
        let (mut networks, mut pending) = (Networks::default(), false);
        loop {
            let next = std::future::poll_fn(|cx| watcher.poll_if_event(cx));
            let event = if pending { tokio::time::timeout(QUIET, next).await.ok() } else { Some(next.await) };
            pending = event.is_some();
            match event {
                Some(event) => networks.heard(event?),
                None if networks.changed() => Inbox::shared().put(Heard::Network),
                None => {}
            }
        }
    })
}

/// The addresses this computer has, and the networks it was on when that was last looked at.
#[derive(Default)]
struct Networks {
    now: BTreeSet<IpNet>,
    left: BTreeSet<IpNet>,
    /// An address went and came back: maybe the same number on another network.
    back: bool,
    was: Option<BTreeSet<IpAddr>>,
}

impl Networks {
    fn heard(&mut self, event: IfEvent) {
        match event {
            IfEvent::Up(net) if network(&net).is_some() => {
                self.back |= self.left.remove(&net);
                self.now.insert(net);
            }
            IfEvent::Down(net) if self.now.remove(&net) => drop(self.left.insert(net)),
            _ => {}
        }
    }

    /// Whether this is another network than at the last look. Not for the first look, nor while there is none.
    fn changed(&mut self) -> bool {
        self.left.clear();
        let now: BTreeSet<IpAddr> = self.now.iter().filter_map(network).collect();
        let (none, back) = (now.is_empty(), std::mem::take(&mut self.back));
        let was = self.was.replace(now);
        !none && was.is_some_and(|was| back || Some(&was) != self.was.as_ref())
    }
}

/// What an address says of the network it is on. An IPv6 address of one's own changes from day to day on the same
/// network, so only the network's part of it counts. Addresses that lead nowhere say nothing.
fn network(net: &IpNet) -> Option<IpAddr> {
    match net {
        IpNet::V4(v4) => {
            let at = v4.addr();
            (!at.is_loopback() && !at.is_link_local() && !at.is_unspecified()).then_some(IpAddr::V4(at))
        }
        IpNet::V6(v6) => {
            let at = v6.addr();
            let part = u128::from(at) & (u128::MAX << 64);
            (!at.is_loopback() && !at.is_unicast_link_local()).then(|| IpAddr::V6(part.into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_network_is_told_from_the_same_one() {
        let net = |text: &str| -> IpNet { text.parse().unwrap() };
        let mut networks = Networks::default();
        networks.heard(IfEvent::Up(net("127.0.0.1/8")));
        networks.heard(IfEvent::Up(net("192.168.1.5/24")));
        networks.heard(IfEvent::Up(net("2001:db8::1/64")));
        assert!(!networks.changed(), "how it was at the start");
        // A new address of its own on the same network, and one that leads nowhere.
        networks.heard(IfEvent::Up(net("2001:db8::2/64")));
        networks.heard(IfEvent::Down(net("2001:db8::1/64")));
        networks.heard(IfEvent::Up(net("fe80::1/64")));
        assert!(!networks.changed());
        // The same number again, after it was gone.
        networks.heard(IfEvent::Down(net("192.168.1.5/24")));
        networks.heard(IfEvent::Up(net("192.168.1.5/24")));
        assert!(networks.changed() && !networks.changed());
        // Nothing while there is no network, and then the next one.
        networks.heard(IfEvent::Down(net("192.168.1.5/24")));
        networks.heard(IfEvent::Down(net("2001:db8::2/64")));
        assert!(!networks.changed());
        networks.heard(IfEvent::Up(net("10.0.0.7/24")));
        assert!(networks.changed());
    }
}
