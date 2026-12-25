//! The game over WebRTC: the least delay, since nothing waits for what was lost before it.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};

use mio::net::UdpSocket;
use mio::{Interest, Poll, Token};
use serde_json::Value;
use str0m::change::SdpAnswer;
use str0m::channel::{ChannelConfig, ChannelId, Reliability};
use str0m::format::Codec;
use str0m::media::{Direction, KeyframeRequestKind, MediaKind, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};

use crate::stream::{Came, Line, Loss, Out, SOCKET};

/// Sends the offer to the server (the module's `/play/{id}/stream`), and brings back what it says of the stream and its
/// answer.
pub type Exchange = Box<dyn FnOnce(String) -> Result<(Value, String), Loss> + Send>;

/// How long the way may be gone before the game is connected to again.
const GONE: Duration = Duration::from_secs(5);
/// The most of one datagram.
const DATAGRAM: usize = 2000;

pub(crate) struct Peer {
    rtc: Rtc,
    socket: UdpSocket,
    /// The address the socket is offered at, which is where what comes in was sent to.
    at: SocketAddr,
    video: Mid,
    /// `input`, `events` and `timing`, and whether each is open.
    channels: [(ChannelId, bool); 3],
    gone: Option<Instant>,
    due: Instant,
    /// Said before the channel for it was open.
    early: Vec<String>,
    /// What happened while something was sent, for the next look.
    kept: Vec<Came>,
}

fn failed(error: impl std::fmt::Display) -> Loss {
    Loss::Unreachable(error.to_string())
}

/// This device's own address on the way to the server. Nothing is sent to find it out.
fn own_address(server: SocketAddr) -> io::Result<IpAddr> {
    let any: IpAddr = if server.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let probe = std::net::UdpSocket::bind((any, 0))?;
    probe.connect(server)?;
    Ok(probe.local_addr()?.ip())
}

impl Peer {
    /// `pc` asks for the channels of a game on a PC: `control` for what mustn't be lost, and `input`.
    pub fn open(poll: &mut Poll, server: SocketAddr, exchange: Exchange, pc: bool) -> Result<(Self, Value), Loss> {
        let own = own_address(server).map_err(failed)?;
        let bound = std::net::UdpSocket::bind((own, 0)).map_err(failed)?;
        bound.set_nonblocking(true).map_err(failed)?;
        let mut socket = UdpSocket::from_std(bound);
        let at = socket.local_addr().map_err(failed)?;
        poll.registry().register(&mut socket, SOCKET, Interest::READABLE).map_err(failed)?;

        let mut rtc = Rtc::builder()
            .clear_codecs()
            .enable_opus(true, false)
            .enable_h264(true)
            .enable_vp8(true)
            .set_stats_interval(Some(Duration::from_secs(1)))
            // A picture that is late is no use: little is held back to put packets in order.
            .set_reordering_size_audio(4)
            .build(Instant::now());
        rtc.add_local_candidate(Candidate::host(at, "udp").map_err(failed)?);
        let mut changes = rtc.sdp_api();
        let video = changes.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
        changes.add_media(MediaKind::Audio, Direction::RecvOnly, None, None, None);
        // What is held now is said again soon, so what was lost isn't sent twice.
        let loose = |label: &str| ChannelConfig {
            label: label.into(),
            ordered: false,
            reliability: Reliability::MaxRetransmits { retransmits: 0 },
            ..ChannelConfig::default()
        };
        let input = changes.add_channel_with_config(loose("input"));
        let events = changes.add_channel(if pc { "control" } else { "events" }.into());
        let timing = if pc { events } else { changes.add_channel_with_config(loose("timing")) };
        let (offer, pending) = changes.apply().ok_or_else(|| failed("no offer"))?;
        let (stream, answer) = exchange(offer.to_sdp_string())?;
        let answer = SdpAnswer::from_sdp_string(&answer).map_err(failed)?;
        rtc.sdp_api().accept_answer(pending, answer).map_err(failed)?;
        let channels = [(input, false), (events, false), (timing, false)];
        let peer = Self {
            rtc,
            socket,
            at,
            video,
            channels,
            gone: None,
            due: Instant::now(),
            early: Vec::new(),
            kept: Vec::new(),
        };
        Ok((peer, stream))
    }

    /// Sends what waits, and takes what has happened.
    fn drain(&mut self, came: &mut Vec<Came>) -> Result<(), Loss> {
        loop {
            match self.rtc.poll_output() {
                Ok(Output::Timeout(due)) => {
                    self.due = due;
                    return Ok(());
                }
                // One that can't be sent is lost, as any datagram may be.
                Ok(Output::Transmit(out)) => _ = self.socket.send_to(&out.contents, out.destination),
                Ok(Output::Event(event)) => self.happened(event, came)?,
                Err(error) => return Err(Loss::Broken(error.to_string())),
            }
        }
    }

    fn happened(&mut self, event: Event, came: &mut Vec<Came>) -> Result<(), Loss> {
        match event {
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                self.gone.get_or_insert_with(|| Instant::now() + GONE);
            }
            Event::IceConnectionStateChange(_) => self.gone = None,
            Event::MediaData(media) => match media.params.spec().codec {
                Codec::Opus => came.push(Came::Opus(media.data.to_vec())),
                codec => {
                    let key = match codec {
                        Codec::Vp8 => media.data.first().is_some_and(|first| first & 1 == 0),
                        _ => crate::decode::is_whole(&media.data),
                    };
                    if !media.contiguous && !key {
                        came.push(Came::Hole);
                    }
                    let data = media.data.to_vec();
                    came.push(match codec {
                        Codec::Vp8 => Came::Vp8 { data, key },
                        _ => Came::Video { data, key, time: None, whole: false },
                    });
                }
            },
            Event::ChannelOpen(id, _) => {
                if let Some(channel) = self.channels.iter_mut().find(|(each, _)| *each == id) {
                    channel.1 = true;
                }
                if id == self.channels[1].0 {
                    for words in std::mem::take(&mut self.early) {
                        self.write(1, false, words.as_bytes());
                    }
                }
            }
            Event::ChannelData(data) if data.id == self.channels[1].0 => {
                came.push(Came::Words(String::from_utf8_lossy(&data.data).into_owned()));
            }
            Event::ChannelData(data) => came.push(Came::Timing(data.data)),
            Event::ChannelClose(id) if id == self.channels[1].0 => {
                return Err(Loss::Broken("the server closed the connection".into()));
            }
            Event::PeerStats(stats) => {
                if let Some(rtt) = stats.rtt {
                    came.push(Came::Rtt(rtt));
                }
                if let Some(lost) = stats.ingress_loss_fraction {
                    came.push(Came::Lost(lost));
                }
            }
            Event::MediaIngressStats(stats) if stats.mid == self.video => {
                came.push(Came::Jitter(Duration::from_secs_f64(f64::from(stats.jitter) / 90_000.0)));
            }
            _ => {}
        }
        Ok(())
    }

    fn write(&mut self, channel: usize, binary: bool, data: &[u8]) {
        let (id, open) = self.channels[channel];
        if let Some(mut channel) = self.rtc.channel(id).filter(|_| open) {
            _ = channel.write(binary, data);
        }
    }
}

impl Line for Peer {
    fn ready(&mut self, _token: Token, now: Instant, came: &mut Vec<Came>) -> Result<(), Loss> {
        came.append(&mut self.kept);
        let mut buffer = [0; DATAGRAM];
        loop {
            let (length, source) = match self.socket.recv_from(&mut buffer) {
                Ok(got) => got,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                // Windows says here that an earlier datagram found nobody.
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => continue,
                Err(error) => return Err(Loss::Broken(error.to_string())),
            };
            let Ok(contents) = buffer[..length].try_into() else { continue };
            let input = Input::Receive(now, Receive { proto: Protocol::Udp, source, destination: self.at, contents });
            if self.rtc.accepts(&input) {
                self.rtc.handle_input(input).map_err(|error| Loss::Broken(error.to_string()))?;
            }
            self.drain(came)?;
        }
        if self.due <= now {
            self.rtc.handle_input(Input::Timeout(now)).map_err(|error| Loss::Broken(error.to_string()))?;
        }
        self.drain(came)?;
        if self.gone.is_some_and(|gone| gone <= now) || !self.rtc.is_alive() {
            return Err(Loss::Broken("the connection was lost".into()));
        }
        Ok(())
    }

    fn send(&mut self, out: Out) -> Result<(), Loss> {
        match out {
            Out::Input(data) => self.write(0, true, &data),
            Out::Reliable(data) => self.write(1, true, &data),
            Out::Timing(data) => self.write(2, true, &data),
            Out::Words(words) if self.channels[1].1 => self.write(1, false, words.as_bytes()),
            Out::Words(words) => self.early.push(words),
            Out::Keyframe => {
                if let Some(mut writer) = self.rtc.writer(self.video) {
                    _ = writer.request_keyframe(None, KeyframeRequestKind::Pli);
                }
            }
        }
        // What was written goes now: input doesn't wait for the next packet to come.
        _ = self.rtc.handle_input(Input::Timeout(Instant::now()));
        let mut kept = std::mem::take(&mut self.kept);
        let done = self.drain(&mut kept);
        self.kept = kept;
        done
    }

    fn due(&mut self) -> Option<Instant> {
        if !self.kept.is_empty() {
            return Some(Instant::now());
        }
        Some(self.gone.map_or(self.due, |gone| gone.min(self.due)))
    }

    fn close(&mut self) {
        _ = self.rtc.close();
        _ = self.drain(&mut Vec::new());
    }
}
