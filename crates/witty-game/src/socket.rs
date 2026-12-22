//! The game over a WebSocket, for where WebRTC doesn't get through.

use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mio::{Events, Interest, Poll, Token};
use rustls::pki_types::ServerName;
use tungstenite::client::IntoClientRequest;
use tungstenite::handshake::HandshakeError;
use tungstenite::http::HeaderValue;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

use crate::stream::{Came, Line, Loss, Out, SOCKET};

/// A picture of the game is far smaller; this stops a broken server from filling the memory.
const LARGEST: usize = 32 * 1024 * 1024;

/// Where the game's socket is. The app looks the name up itself, by its rule about plain connections, so the address
/// that is connected to is the one that was allowed.
#[derive(Clone, Debug)]
pub struct Address {
    /// `ws://` or `wss://`, whole, with what signs it.
    pub url: String,
    pub host: String,
    pub at: Vec<SocketAddr>,
    /// A header the way there wants, such as the secret of the connection from away.
    pub header: Option<(&'static str, String)>,
}

enum Pipe {
    Plain(mio::net::TcpStream),
    Safe(Box<rustls::StreamOwned<rustls::ClientConnection, mio::net::TcpStream>>),
}

impl Pipe {
    fn socket(&mut self) -> &mut mio::net::TcpStream {
        match self {
            Self::Plain(socket) => socket,
            Self::Safe(stream) => &mut stream.sock,
        }
    }
}

impl Read for Pipe {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(socket) => socket.read(into),
            Self::Safe(stream) => stream.read(into),
        }
    }
}

impl Write for Pipe {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(socket) => socket.write(from),
            Self::Safe(stream) => stream.write(from),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(socket) => socket.flush(),
            Self::Safe(stream) => stream.flush(),
        }
    }
}

pub(crate) struct Socket(WebSocket<Pipe>);

fn unreachable(error: impl std::fmt::Display) -> Loss {
    Loss::Unreachable(error.to_string())
}

fn secure(host: &str, socket: mio::net::TcpStream) -> Result<Pipe, Loss> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(unreachable)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(unreachable)?;
    let session = rustls::ClientConnection::new(Arc::new(config), name).map_err(unreachable)?;
    Ok(Pipe::Safe(Box::new(rustls::StreamOwned::new(session, socket))))
}

impl Socket {
    /// Connects, within `until`. A redirect is not followed: the address was signed for this server.
    pub fn open(poll: &mut Poll, address: &Address, until: Instant, over: &dyn Fn() -> bool) -> Result<Self, Loss> {
        let mut problem = unreachable("no address");
        let mut found = None;
        for at in &address.at {
            let each = Duration::from_secs(4).min(until.saturating_duration_since(Instant::now()));
            if each.is_zero() || over() {
                break;
            }
            match std::net::TcpStream::connect_timeout(at, each) {
                Ok(stream) => {
                    found = Some(stream);
                    break;
                }
                Err(error) => problem = unreachable(error),
            }
        }
        let Some(stream) = found else { return Err(problem) };
        // What is pressed goes out at once, not when there is more to send with it.
        _ = stream.set_nodelay(true);
        stream.set_nonblocking(true).map_err(unreachable)?;
        let mut stream = mio::net::TcpStream::from_std(stream);
        poll.registry()
            .register(&mut stream, SOCKET, Interest::READABLE | Interest::WRITABLE)
            .map_err(unreachable)?;
        let pipe = if address.url.starts_with("wss://") { secure(&address.host, stream)? } else { Pipe::Plain(stream) };
        let config =
            WebSocketConfig::default().max_message_size(Some(LARGEST)).max_frame_size(Some(LARGEST)).write_buffer_size(0);
        let mut request = address.url.as_str().into_client_request().map_err(unreachable)?;
        if let Some((name, value)) = &address.header {
            let value = HeaderValue::from_str(value).map_err(unreachable)?;
            request.headers_mut().insert(*name, value);
        }
        let mut made = tungstenite::client::client_with_config(request, pipe, Some(config));
        let mut events = Events::with_capacity(8);
        loop {
            match made {
                Ok((socket, _)) => return Ok(Self(socket)),
                Err(HandshakeError::Failure(tungstenite::Error::Http(answer))) => {
                    return Err(match answer.status().as_u16() {
                        404 | 410 => Loss::Gone,
                        status => Loss::Refused(status, String::new()),
                    });
                }
                Err(HandshakeError::Failure(error)) => return Err(unreachable(error)),
                Err(HandshakeError::Interrupted(half)) => {
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() || over() {
                        return Err(unreachable("the server took too long"));
                    }
                    poll.poll(&mut events, Some(left.min(Duration::from_millis(250)))).ok();
                    made = half.handshake();
                }
            }
        }
    }

    fn write(&mut self, message: Message) -> Result<(), Loss> {
        match self.0.send(message) {
            Ok(()) => Ok(()),
            // It is kept, and goes when there's room.
            Err(tungstenite::Error::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(error) => Err(Loss::Broken(error.to_string())),
        }
    }
}

impl Line for Socket {
    fn ready(&mut self, _token: Token, _now: Instant, came: &mut Vec<Came>) -> Result<(), Loss> {
        loop {
            match self.0.read() {
                Ok(Message::Text(words)) => came.push(Came::Words(words.as_str().to_owned())),
                Ok(Message::Binary(data)) => came.push(binary(&data)),
                Ok(Message::Close(why)) => {
                    return Err(Loss::Broken(why.map(|why| why.reason.as_str().to_owned()).unwrap_or_default()));
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(Loss::Broken(error.to_string())),
            }
        }
        match self.0.flush() {
            Err(tungstenite::Error::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(error) => Err(Loss::Broken(error.to_string())),
            Ok(()) => Ok(()),
        }
    }

    fn send(&mut self, out: Out) -> Result<(), Loss> {
        match out {
            Out::Input(data) | Out::Reliable(data) | Out::Timing(data) => self.write(Message::binary(data)),
            Out::Words(words) => self.write(Message::text(words)),
            Out::Keyframe => self.write(Message::binary(crate::input::KEYFRAME.to_vec())),
        }
    }

    fn due(&mut self) -> Option<Instant> {
        None
    }

    fn close(&mut self) {
        _ = self.0.close(None);
        _ = self.0.flush();
        _ = self.0.get_mut().socket().shutdown(std::net::Shutdown::Both);
    }
}

/// What a message of bytes is, by its first.
fn binary(data: &[u8]) -> Came {
    let word = |at: usize| data.get(at..at + 4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]));
    match data.first() {
        Some(0x11) if data.len() > 10 => Came::Video {
            data: data[10..].to_vec(),
            key: data[1] & 1 == 1,
            time: word(6),
            whole: false,
        },
        Some(2) if data.len() > 1 => Came::Video { data: data[1..].to_vec(), key: true, time: None, whole: true },
        Some(0x12) if data.len() > 5 => Came::Opus(data[5..].to_vec()),
        Some(3) if data.len() > 5 => Came::Pcm(word(1).unwrap_or_default(), data[5..].to_vec()),
        Some(0xf0..) => Came::Timing(data.to_vec()),
        _ => Came::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_told_apart_by_their_first_byte() {
        let mut video = vec![0x11, 1];
        video.extend(7u32.to_le_bytes());
        video.extend(9u32.to_le_bytes());
        video.extend([0, 0, 1, 0x65]);
        let Came::Video { data, key, time, whole } = binary(&video) else { panic!("not a picture") };
        assert_eq!((data, key, time, whole), (vec![0, 0, 1, 0x65], true, Some(9), false));
        assert!(matches!(binary(&[2, 0xff, 0xd8]), Came::Video { key: true, whole: true, .. }));
        assert!(matches!(binary(&[3, 0x80, 0xbb, 0, 0, 1, 2]), Came::Pcm(48_000, _)));
        assert!(matches!(binary(&[0xf2, 0]), Came::Timing(_)));
        assert!(matches!(binary(&[]), Came::Nothing));
    }
}
