//! Reaching the person's own server from away from home, with no port opened on the router.
//!
//! The server's own peer to peer node runs here in the app, on one thread that sleeps until something happens. It gives
//! an address on this device, and everything else in the app talks to that address as it would to the server at home. A
//! request there needs a secret that is new each time and that only this app has.

mod invite;
mod lines;

use std::sync::mpsc::{Receiver, channel};

use serde::Deserialize;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

pub use invite::{Invite, invite, looks_like};
pub use wms_connect::client::LOCAL_SECRET_HEADER as SECRET_HEADER;

/// How much of the talk with the node waits in memory.
const ROOM: usize = 16 * 1024;

/// This device's key: what it is kept as, and the id others know it by.
#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    pub text: String,
    pub id: String,
}

impl Key {
    pub fn new() -> Result<Self, String> {
        let seed = wms_p2p::Seed::generate().map_err(|error| error.to_string())?;
        Ok(Self { text: seed.text(), id: seed.id() })
    }

    /// The key that was kept, or `None` when it can't be one.
    pub fn read(text: &str) -> Option<Self> {
        let seed = wms_p2p::Seed::parse(text).ok()?;
        Some(Self { text: seed.text(), id: seed.id() })
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Key({})", self.id)
    }
}

/// A server's id as it can be dialled, or `None`.
pub fn server_id(text: &str) -> Option<String> {
    wms_p2p::identity::check_id(text).ok()
}

/// Where a server is, for the node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    pub server: String,
    /// Where it was found before, or came with an invite.
    pub addrs: Vec<String>,
    /// The owner's relays.
    pub relays: Vec<String>,
    /// The port on this device to use again when it is free.
    pub port: u16,
}

/// How the server is reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Path {
    /// On the same network.
    Local,
    Direct,
    Relayed,
    Offline,
    #[default]
    #[serde(other)]
    Connecting,
}

impl Path {
    pub fn through(self) -> bool {
        matches!(self, Self::Local | Self::Direct | Self::Relayed)
    }
}

/// The most a connection through a relay carries. Nothing that isn't said is limited here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Limits {
    pub kbps: Option<u32>,
    /// The tallest picture, in lines.
    pub height: Option<u32>,
}

/// The server's answer to an invite or a code.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Enrolled {
    pub ok: bool,
    pub reason: String,
    pub error: String,
    /// Signs this device in, once, within a few minutes.
    pub code: String,
    pub server_name: String,
    pub addrs: Vec<String>,
    /// Only with a code: the server that took it.
    pub server_id: String,
}

impl std::fmt::Debug for Enrolled {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Enrolled").field("ok", &self.ok).field("reason", &self.reason).finish_non_exhaustive()
    }
}

/// What the node says.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Heard {
    /// The port on this device that carries requests to the server, and what each of them must have in the header
    /// [`SECRET_HEADER`].
    Ready {
        port: u16,
        secret: String,
    },
    State {
        path: Path,
        #[serde(default)]
        error: String,
        /// Why it is this way, for the person: in particular why it may be slow.
        #[serde(default)]
        reason: String,
        /// What a relay allows, when the node knows and says.
        #[serde(default, rename = "relayLimits")]
        limits: Option<Limits>,
    },
    /// Where the server can be found, to keep for the next time.
    Addrs {
        addrs: Vec<String>,
    },
    Enrol(Enrolled),
    /// The code to type at the server, and for how many seconds it works.
    Code {
        code: String,
        #[serde(rename = "expiresInSecs")]
        expires_in_secs: u64,
    },
    /// A server took the code, or refused it.
    Joined(Enrolled),
    Error {
        message: String,
        #[serde(default)]
        fatal: bool,
    },
    #[serde(other)]
    Other,
}

/// The node, for as long as this is held.
pub struct Node {
    heard: Receiver<Heard>,
    say: UnboundedSender<String>,
}

impl Node {
    /// Keeps a connection to the server. `wake` is called whenever there is something to hear.
    pub fn start(key: &Key, route: &Route, wake: impl Fn() + Send + 'static) -> Self {
        let hello = serde_json::json!({
            "key": key.text, "server": route.server, "addrs": route.addrs, "relays": route.relays, "port": route.port,
        });
        Self::run("witty-away", hello.to_string(), wake, |input, output| {
            Box::pin(async move {
                let options = wms_connect::client::ClientOptions {
                    version: env!("CARGO_PKG_VERSION").into(),
                    ..Default::default()
                };
                let _ = wms_connect::client::run(input, output, options).await;
            })
        })
    }

    /// Shows a code for someone to type at their server, and waits for that server.
    pub fn show_code(key: &Key, name: &str, platform: &str, wake: impl Fn() + Send + 'static) -> Self {
        let request = serde_json::json!({"key": key.text, "name": name, "platform": platform});
        Self::run("witty-away-code", request.to_string(), wake, |input, output| {
            Box::pin(async move {
                let _ = wms_connect::joiner::run(input, output, Default::default()).await;
            })
        })
    }

    fn run(
        name: &str,
        first: String,
        wake: impl Fn() + Send + 'static,
        node: impl FnOnce(Input, lines::Lines) -> std::pin::Pin<Box<dyn Future<Output = ()>>> + Send + 'static,
    ) -> Self {
        let (tell, heard) = channel();
        let (say, said) = unbounded_channel();
        let _ = say.send(first);
        let started = std::thread::Builder::new().name(name.into()).spawn(move || {
            let output = lines::Lines::new(tell, wake);
            // One thread: it waits for the network nearly all of the time.
            match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => {
                    runtime.block_on(async {
                        let (input, writer) = tokio::io::duplex(ROOM);
                        tokio::spawn(speak(said, writer));
                        node(BufReader::new(input), output).await;
                    });
                    // A node that is closing may hold a task that never ends.
                    runtime.shutdown_background();
                }
                Err(error) => output.failed(&format!("The connection couldn't start: {error}")),
            }
        });
        if let Err(error) = started {
            log::error!("No thread for the connection from away: {error}");
        }
        Self { heard, say }
    }

    pub fn heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }

    /// Shows the server an invite's secret. It answers with [`Heard::Enrol`].
    pub fn enrol(&self, secret: &str, name: &str, platform: &str) {
        self.tell(&serde_json::json!({"type": "enrol", "secret": secret, "name": name, "platform": platform}));
    }

    /// The device is on another network, or woke up: what was open is opened anew.
    pub fn network_changed(&self) {
        self.tell(&serde_json::json!({"type": "networkChanged"}));
    }

    fn tell(&self, words: &serde_json::Value) {
        let _ = self.say.send(words.to_string());
    }
}

type Input = BufReader<tokio::io::DuplexStream>;

/// Passes on what the app says. When the app lets go, the input ends, and the node with it.
async fn speak(mut said: UnboundedReceiver<String>, mut writer: tokio::io::DuplexStream) {
    while let Some(mut line) = said.recv().await {
        line.push('\n');
        if writer.write_all(line.as_bytes()).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_node_says_is_read() {
        let read = |line: &str| serde_json::from_str::<Heard>(line).unwrap();
        assert_eq!(
            read(r#"{"type":"ready","id":"x","protocol":2,"version":"1","port":4000,"secret":"s"}"#),
            Heard::Ready { port: 4000, secret: "s".into() }
        );
        assert_eq!(
            read(r#"{"type":"state","path":"relayed"}"#),
            Heard::State { path: Path::Relayed, error: String::new(), reason: String::new(), limits: None }
        );
        let Heard::Enrol(answer) =
            read(r#"{"type":"enrol","ok":false,"reason":"expired","addrs":[],"relayReady":false}"#)
        else {
            panic!("not an answer")
        };
        assert_eq!((answer.ok, answer.reason.as_str()), (false, "expired"));
        assert_eq!(read(r#"{"type":"new"}"#), Heard::Other);
    }

    #[test]
    fn a_key_is_read_back_and_never_printed() {
        let key = Key::new().unwrap();
        assert_eq!(Key::read(&key.text).unwrap(), key);
        assert_eq!(Key::read("nonsense"), None);
        assert!(!format!("{key:?}").contains(&key.text));
    }
}
