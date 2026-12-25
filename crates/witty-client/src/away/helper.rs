//! The connection helper in its other parts, on a thread of its own each: showing an invitation to its server until
//! somebody there has answered, showing a code on a television, and setting up a television from a phone beside it. It
//! is the server's own program, run inside the app, and says one line of JSON for each thing that happens. Those lines
//! hold secrets, so none of them is ever written to the log, and nothing here can be printed.

use std::pin::Pin;
use std::sync::mpsc::{Receiver, Sender, channel};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use witty_away::Key;

/// Apple asks an entitlement of a socket of one's own on the multicast group, and none for its own Bonjour.
const SYSTEM_NEARBY: bool = cfg!(target_vendor = "apple");
/// How much of the talk waits in memory. A longer line comes in pieces.
const ROOM: usize = 16 * 1024;
/// The longest line that is read: a file of 128 KiB in base64, and what is around it.
const LONGEST: u64 = 256 * 1024;

/// A server's answer to an invitation or a code.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    pub ok: bool,
    pub reason: String,
    pub error: String,
    /// While somebody still has to say yes: what this device shows them.
    pub number: String,
    /// Signs this device in, once.
    pub code: String,
    pub addrs: Vec<String>,
    /// Only with a code: the server that took it.
    pub server_id: String,
}

/// What a phone hands a television: a file (with its password where it has one), or an address at home with a code that works there once.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Gift {
    pub file: String,
    /// Typed on the phone, only ever with a file, and never shown.
    pub password: String,
    pub address: String,
    pub code: String,
    pub server: String,
}

/// What the helper says.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Heard {
    /// It runs, and takes what it is asked.
    Ready {},
    Enrol(Answer),
    Code {
        code: String,
        #[serde(default)]
        link: String,
    },
    Compare {
        picture: String,
        digits: String,
        #[serde(default)]
        name: String,
    },
    Offered(Gift),
    Taken {},
    /// Only with `systemNearby`: what the system is to announce for a television that shows a code.
    Announce {
        service: String,
        name: String,
        port: u16,
        txt: Vec<String>,
    },
    Stopped {},
    NearbyOff {},
    Joined(Answer),
    Handed {},
    Done {},
    Error {
        #[serde(default)]
        reason: String,
        #[serde(default)]
        message: String,
        #[serde(default)]
        fatal: bool,
    },
    /// The program ended. Said once, after everything else.
    #[serde(skip)]
    Over,
    #[serde(other)]
    Other,
}

type Talk = Pin<Box<dyn Future<Output = ()>>>;

/// The helper, for as long as this is held: letting go of it stops it.
pub struct Helper {
    heard: Receiver<Heard>,
    say: UnboundedSender<String>,
    /// Looks for televisions through the system, for as long as the helper is held.
    #[cfg(target_vendor = "apple")]
    _looking: Option<super::bonjour::Looking>,
}

impl Helper {
    /// Reaches a server that this device isn't on the list of, to show it an invitation: see [`Helper::enrol`].
    pub fn enter(key: &Key, server: &str, addrs: &[String], wake: impl Fn() + Send + 'static) -> Self {
        let hello = json!({"key": key.text, "server": server, "addrs": addrs});
        Self::run("witty-invited", &hello, wake, |input, output| {
            Box::pin(async move {
                let options = wms_connect::client::ClientOptions {
                    version: env!("CARGO_PKG_VERSION").into(),
                    ..Default::default()
                };
                drop(wms_connect::client::run(input, output, options).await);
            })
        })
    }

    /// Shows a code, for a phone nearby or to be typed at a server.
    pub fn join(key: &Key, name: &str, platform: &str, wake: impl Fn() + Send + 'static) -> Self {
        let hello = json!({"key": key.text, "name": name, "platform": platform, "systemNearby": SYSTEM_NEARBY});
        Self::run("witty-code", &hello, wake, |input, output| {
            Box::pin(async move { drop(wms_connect::joiner::run(input, output, Default::default()).await) })
        })
    }

    /// Looks for the television that shows a code, typed or read from its QR code.
    pub fn give(code: &super::giving::Code, wake: impl Fn() + Send + 'static) -> Self {
        let hello = match code {
            super::giving::Code::Typed(code) => json!({"code": code, "systemNearby": SYSTEM_NEARBY}),
            super::giving::Code::Scanned { link, .. } => json!({"link": link, "systemNearby": SYSTEM_NEARBY}),
        };
        let helper = Self::run("witty-give", &hello, wake, |input, output| {
            Box::pin(async move { drop(wms_connect::tv::give(input, output, Default::default()).await) })
        });
        // What was scanned says where the television is; only a typed code has to be looked for.
        #[cfg(target_vendor = "apple")]
        let helper = {
            let mut helper = helper;
            if matches!(code, super::giving::Code::Typed(_)) {
                let say = helper.say.clone();
                helper._looking = super::bonjour::Looking::start(move |txt| {
                    drop(say.send(json!({"type": "near", "txt": txt}).to_string()));
                });
            }
            helper
        };
        helper
    }

    fn run(
        name: &str,
        first: &Value,
        wake: impl Fn() + Send + 'static,
        program: impl FnOnce(BufReader<DuplexStream>, DuplexStream) -> Talk + Send + 'static,
    ) -> Self {
        let (tell, heard) = channel();
        let (say, said) = unbounded_channel();
        drop(say.send(first.to_string()));
        let started = std::thread::Builder::new().name(name.into()).spawn(move || {
            match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => {
                    runtime.block_on(async {
                        let (input, writer) = tokio::io::duplex(ROOM);
                        let (output, reader) = tokio::io::duplex(ROOM);
                        tokio::spawn(speak(said, writer));
                        tokio::join!(program(BufReader::new(input), output), listen(reader, &tell, &wake));
                    });
                    // A node that is closing may hold a task that never ends.
                    runtime.shutdown_background();
                }
                Err(error) => log::error!("The connection helper couldn't start: {error}"),
            }
            drop(tell.send(Heard::Over));
            wake();
        });
        if let Err(error) = started {
            log::error!("No thread for the connection helper: {error}");
        }
        Self {
            heard,
            say,
            #[cfg(target_vendor = "apple")]
            _looking: None,
        }
    }

    pub fn heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }

    /// Shows the server an invitation's secret. While somebody has to say yes it is shown again by itself.
    pub fn enrol(&self, secret: &str, name: &str, platform: &str) {
        self.tell(&json!({"type": "enrol", "secret": secret, "name": name, "platform": platform}));
    }

    /// The person's answer to what was offered to this television.
    pub fn answer(&self, ok: bool) {
        self.tell(&json!({"type": "answer", "ok": ok}));
    }

    /// Both screens show the same: hands this over.
    pub fn hand(&self, gift: &Gift) {
        self.tell(&if gift.file.is_empty() {
            json!({"type": "give", "address": gift.address, "code": gift.code, "server": gift.server})
        } else if gift.password.is_empty() {
            json!({"type": "give", "file": gift.file})
        } else {
            json!({"type": "give", "file": gift.file, "password": gift.password})
        });
    }

    /// They don't, or the person stopped.
    pub fn stop(&self) {
        self.tell(&json!({"type": "stop"}));
    }

    fn tell(&self, words: &Value) {
        drop(self.say.send(words.to_string()));
    }
}

/// Passes on what the app says. When the app lets go the input ends, and the program with it.
async fn speak(mut said: UnboundedReceiver<String>, mut writer: DuplexStream) {
    while let Some(mut line) = said.recv().await {
        line.push('\n');
        if writer.write_all(line.as_bytes()).await.is_err() {
            return;
        }
    }
}

/// Reads what the program says until it ends.
async fn listen(reader: DuplexStream, tell: &Sender<Heard>, wake: &(impl Fn() + Send)) {
    use tokio::io::AsyncReadExt;
    let mut reader = BufReader::new(reader);
    // Held until the program ends: the television is findable only while it shows a code.
    #[cfg(target_vendor = "apple")]
    let mut announced = None;
    loop {
        let mut line = Vec::new();
        match (&mut reader).take(LONGEST).read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        match serde_json::from_slice(&line) {
            #[cfg(target_vendor = "apple")]
            Ok(Heard::Announce { service, name, port, txt }) => {
                // The one before goes first, or the system would rename this one.
                drop(announced.take());
                announced = super::bonjour::Announced::new(&service, &name, port, &txt);
            }
            Ok(heard) => {
                if tell.send(heard).is_err() {
                    return;
                }
                wake();
            }
            // Not the words themselves, nor the reader's own, which quote them.
            Err(_) => log::warn!("The connection helper said something that can't be read"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Heard {
        serde_json::from_str(line).expect("a line")
    }

    #[test]
    fn what_the_helper_says_is_read() {
        let Heard::Enrol(answer) = read(r#"{"type":"enrol","ok":false,"reason":"waiting","number":"123456"}"#) else {
            panic!("not an answer")
        };
        assert_eq!((answer.ok, answer.number.as_str()), (false, "123456"));
        assert!(
            read(r#"{"type":"ready","id":"x","protocol":3,"version":"1","port":1,"secret":"s"}"#) == Heard::Ready {}
        );
        assert!(read(r#"{"type":"taken"}"#) == Heard::Taken {});
        assert!(read(r#"{"type":"nearbyOff"}"#) == Heard::NearbyOff {});
        assert!(read(r#"{"type":"something new","x":1}"#) == Heard::Other);
        let Heard::Offered(gift) = read(r#"{"type":"offered","file":"abc"}"#) else { panic!("not an offer") };
        assert_eq!((gift.file.as_str(), gift.address.as_str()), ("abc", ""));
    }

    /// The real program, which refuses this before it looks at any network.
    #[test]
    fn a_program_that_ends_says_so_last() {
        let helper = Helper::give(&super::super::giving::Code::Typed("?".into()), || {});
        let first = helper.heard.recv_timeout(std::time::Duration::from_secs(20)).expect("an answer");
        assert!(matches!(first, Heard::Error { reason, .. } if reason == "code"));
        assert!(helper.heard.recv_timeout(std::time::Duration::from_secs(20)).expect("its end") == Heard::Over);
    }
}
