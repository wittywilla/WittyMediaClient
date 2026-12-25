//! One connection to one game, on a thread of its own.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use mio::{Events, Poll, Token, Waker};
use serde_json::{Value, json};

use crate::decode::{Coded, Decoder, Kind, Picture, Seen};
use crate::input::{self, PORTS, Pad, Pointer};
use crate::rtc::{Exchange, Peer};
use crate::socket::{Address, Socket};
use crate::sound::Sound;

/// Told when there is something new to look at.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

pub(crate) const SOCKET: Token = Token(0);
const APP: Token = Token(1);

/// The module forgets what is held when it isn't said again for longer than this.
const BEAT: Duration = Duration::from_millis(250);
/// A finger is said again this often, because a message may be lost.
const FINGER: Duration = Duration::from_millis(50);
/// How often a lifted finger is said again.
const LIFTED: u8 = 4;
const PING: Duration = Duration::from_secs(1);
const REPORT: Duration = Duration::from_millis(500);
/// A whole picture isn't asked for more often than this.
const ASK_AGAIN: Duration = Duration::from_millis(400);

/// How the game comes.
pub enum Way {
    /// WebRTC, with a server that is reached at this address.
    Rtc { server: SocketAddr, exchange: Exchange },
    /// A WebSocket. `hello` is what this device can show and hear.
    Socket { address: Address, hello: Value },
    /// A game on someone's own PC, over WebRTC: the module relays the PC's stream, and takes the PC's own messages
    /// ([`crate::input::pc`]) on its data channels.
    Pc { server: SocketAddr, exchange: Exchange },
}

/// Why a connection isn't there, or is no more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loss {
    /// It couldn't be made.
    Unreachable(String),
    /// The server said no, with its status and code.
    Refused(u16, String),
    /// The game isn't running any more.
    Gone,
    /// It broke while the game ran.
    Broken(String),
}

/// Something the app should know.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// Connected: what the module says of the stream.
    Open(Value),
    /// An event of the game: rumble, a message, its end, a new shape, and the like.
    Event(Value),
    Lost(Loss),
}

/// How the connection does, once a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Pictures shown each second.
    pub fps: f32,
    pub kbps: f32,
    /// There and back, in milliseconds.
    pub rtt_ms: Option<f32>,
    pub jitter_ms: Option<f32>,
    /// The share of packets lost, 0 to 1.
    pub lost: Option<f32>,
    /// Pictures left out here, since the start.
    pub dropped: u64,
    pub decode_ms: f32,
    /// From the last byte of a picture to the picture.
    pub delay_ms: f32,
    /// How long sound waits before it is heard.
    pub sound_ms: f32,
}

pub(crate) enum Came {
    /// H.264, or with `whole` a JPEG. `time` is the module's clock, 90 a millisecond.
    Video {
        data: Vec<u8>,
        key: bool,
        time: Option<u32>,
        whole: bool,
    },
    Vp8 {
        data: Vec<u8>,
        key: bool,
    },
    /// Part of the picture was lost.
    Hole,
    Opus(Vec<u8>),
    Pcm(u32, Vec<u8>),
    Timing(Vec<u8>),
    Words(String),
    Rtt(Duration),
    Jitter(Duration),
    Lost(f32),
    Nothing,
}

pub(crate) enum Out {
    Input(Vec<u8>),
    /// Something that mustn't be lost: a key or a mouse button, to a PC.
    Reliable(Vec<u8>),
    Timing(Vec<u8>),
    Words(String),
    Keyframe,
}

/// A connection of either kind. It never blocks: `ready` takes what is there.
pub(crate) trait Line {
    fn ready(&mut self, token: Token, now: Instant, came: &mut Vec<Came>) -> Result<(), Loss>;
    fn send(&mut self, out: Out) -> Result<(), Loss>;
    /// When it wants `ready` called although nothing came.
    fn due(&mut self) -> Option<Instant>;
    fn close(&mut self);
}

enum Said {
    Pad(u8, Pad),
    /// The port isn't played from here any more.
    Leave(u8),
    Pointer(Pointer),
    Motion(u8, [f32; 3], [f32; 3]),
    Words(Value),
    Pace(u8),
    /// A key of a PC's keyboard: its virtual code, down or up, and the modifiers held.
    Key(u16, bool, u8),
}

struct Shared {
    over: AtomicBool,
    seen: Arc<Seen>,
    told: Mutex<Vec<Told>>,
    stats: Mutex<Stats>,
    volume: AtomicU32,
    waker: Mutex<Option<Waker>>,
}

/// A connection to a game. Dropping it closes the connection; the game itself runs on until the module ends it.
pub struct Stream {
    shared: Arc<Shared>,
    said: Sender<Said>,
}

/// How a stream starts.
pub struct Start {
    pub way: Way,
    /// How long connecting may take.
    pub within: Duration,
    /// How long sound is held on purpose.
    pub hold_ms: u32,
    /// 0 as fast as pictures come, 1 balanced, 2 steady.
    pub pace: u8,
    pub volume: f32,
    /// Plays its sound into nothing.
    pub quiet: bool,
}

impl Stream {
    /// Starts connecting. `wake` is called from other threads when there is a picture or something [`Stream::told`].
    pub fn open(start: Start, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            over: AtomicBool::new(false),
            seen: Arc::default(),
            told: Mutex::default(),
            stats: Mutex::default(),
            volume: AtomicU32::new(start.volume.to_bits()),
            waker: Mutex::new(None),
        });
        let (said, says) = channel();
        let (its, wake): (_, Wake) = (shared.clone(), Arc::new(wake));
        let run = move || {
            let loss = play(start, &its, &says, &wake);
            if let Err(loss) = loss
                && !its.over.load(Ordering::Acquire)
            {
                its.tell(Told::Lost(loss));
                wake();
            }
        };
        if let Err(error) = std::thread::Builder::new().name("game-stream".into()).spawn(run) {
            shared.tell(Told::Lost(Loss::Unreachable(error.to_string())));
        }
        Self { shared, said }
    }

    fn say(&self, said: Said) {
        _ = self.said.send(said);
        self.shared.poke();
    }

    /// What this player holds now. It is said again until the next.
    pub fn pad(&self, port: u8, pad: Pad) {
        if usize::from(port) < PORTS {
            self.say(Said::Pad(port, pad));
        }
    }

    /// Nobody here plays on this port any more.
    pub fn leave(&self, port: u8) {
        self.say(Said::Leave(port));
    }

    pub fn pointer(&self, pointer: Pointer) {
        self.say(Said::Pointer(pointer));
    }

    /// How a player's controller is moved: g, and degrees a second.
    pub fn motion(&self, port: u8, accel: [f32; 3], gyro: [f32; 3]) {
        self.say(Said::Motion(port, accel, gyro));
    }

    /// Something for the module, as JSON.
    pub fn words(&self, words: Value) {
        self.say(Said::Words(words));
    }

    /// A key, to a game on a PC. `code` is the browser's name of the physical key.
    pub fn key(&self, code: &str, down: bool, mods: u8) -> bool {
        let Some((key, extended)) = input::pc::virtual_key(code) else { return false };
        self.say(Said::Key(key, down, mods | if extended { 0x10 } else { 0 }));
        true
    }

    pub fn pace(&self, mode: u8) {
        self.say(Said::Pace(mode));
    }

    /// 0 is silent, 1 as loud as it is.
    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.store(volume.to_bits(), Ordering::Release);
        self.shared.poke();
    }

    /// Turns the pictures from now on, by quarters with the clock.
    pub fn turn(&self, quarters: u8) {
        self.shared.seen.turns.store(quarters % 4, Ordering::Relaxed);
    }

    /// What happened since this was last asked.
    pub fn told(&self) -> Vec<Told> {
        std::mem::take(&mut *self.shared.told.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The newest picture, if there has been one.
    pub fn picture(&self) -> Option<Arc<Picture>> {
        self.shared.seen.newest()
    }

    pub fn stats(&self) -> Stats {
        *self.shared.stats.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.shared.over.store(true, Ordering::Release);
        self.shared.poke();
    }
}

impl Shared {
    fn poke(&self) {
        if let Some(waker) = &*self.waker.lock().unwrap_or_else(PoisonError::into_inner) {
            _ = waker.wake();
        }
    }

    fn tell(&self, told: Told) {
        self.told.lock().unwrap_or_else(PoisonError::into_inner).push(told);
    }
}

fn play(start: Start, shared: &Shared, says: &Receiver<Said>, wake: &Wake) -> Result<(), Loss> {
    let failed = |error: std::io::Error| Loss::Unreachable(error.to_string());
    let mut poll = Poll::new().map_err(failed)?;
    let waker = Waker::new(poll.registry(), APP).map_err(failed)?;
    *shared.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    let over = || shared.over.load(Ordering::Acquire);
    let until = Instant::now() + start.within;
    let pc = matches!(start.way, Way::Pc { .. });
    let mut line: Box<dyn Line> = match start.way {
        Way::Rtc { server, exchange } | Way::Pc { server, exchange } => {
            let (peer, stream) = Peer::open(&mut poll, server, exchange, pc)?;
            shared.tell(Told::Open(stream));
            wake();
            Box::new(peer)
        }
        Way::Socket { address, hello } => {
            let mut socket = Socket::open(&mut poll, &address, until, &over)?;
            socket.send(Out::Words(hello.to_string()))?;
            Box::new(socket)
        }
    };
    if over() {
        line.close();
        return Ok(());
    }
    let decoder = Decoder::new(shared.seen.clone(), wake.clone()).map_err(failed)?;
    let mut game = Game {
        decoder,
        sound: Sound::new(start.quiet, start.hold_ms),
        volume: f32::NAN,
        held: [None; PORTS],
        finger: None,
        beat: Instant::now() + BEAT,
        finger_due: None,
        ping: Instant::now() + PING,
        report: Instant::now() + REPORT,
        second: Instant::now() + Duration::from_secs(1),
        asked: None,
        started: Instant::now(),
        bytes: 0,
        shown: 0,
        stats: Stats::default(),
        late: Late::default(),
        pc,
        mouse_down: false,
    };
    if !pc {
        line.send(Out::Timing(input::pace(start.pace)))?;
    }
    let done = game.run(&mut poll, &mut *line, shared, says, wake);
    line.close();
    done
}

struct Game {
    decoder: Decoder,
    sound: Sound,
    volume: f32,
    held: [Option<Pad>; PORTS],
    /// The finger, and how often it is still to be said that it lifted.
    finger: Option<(Pointer, u8)>,
    beat: Instant,
    finger_due: Option<Instant>,
    ping: Instant,
    report: Instant,
    second: Instant,
    asked: Option<Instant>,
    started: Instant,
    bytes: u64,
    shown: u64,
    stats: Stats,
    late: Late,
    /// The other end is a PC, which has messages of its own.
    pc: bool,
    mouse_down: bool,
}

impl Game {
    fn pad_message(&self, port: u8, pad: Pad) -> Vec<u8> {
        if !self.pc {
            return pad.message(port);
        }
        let held = self.held.iter().take(input::pc::PADS).enumerate();
        let mask = held.fold(0, |mask, (at, pad)| mask | u16::from(pad.is_some()) << at);
        input::pc::pad(port, mask, pad)
    }

    fn run(
        &mut self,
        poll: &mut Poll,
        line: &mut dyn Line,
        shared: &Shared,
        says: &Receiver<Said>,
        wake: &Wake,
    ) -> Result<(), Loss> {
        let mut events = Events::with_capacity(64);
        let mut came = Vec::new();
        loop {
            let now = Instant::now();
            let due = [Some(self.beat), self.finger_due, Some(self.ping), Some(self.report), Some(self.second)];
            let due = due.into_iter().flatten().chain(line.due()).min().unwrap_or(now + BEAT);
            // Rounded up, or a wait shorter than the system's clock would spin.
            let wait = due.saturating_duration_since(now);
            match poll.poll(&mut events, Some(wait)) {
                Err(error) if error.kind() != std::io::ErrorKind::Interrupted => {
                    return Err(Loss::Broken(error.to_string()));
                }
                _ => {}
            }
            if shared.over.load(Ordering::Acquire) {
                return Ok(());
            }
            let volume = f32::from_bits(shared.volume.load(Ordering::Acquire));
            if volume.to_bits() != self.volume.to_bits() {
                self.volume = volume;
                self.sound.set_volume(volume);
            }
            while let Ok(said) = says.try_recv() {
                self.say(said, line)?;
            }
            let ready = line.ready(SOCKET, Instant::now(), &mut came);
            // What came before it broke is still said: the game's own last word is among it.
            for came in came.drain(..) {
                self.take(came, line, shared, wake)?;
            }
            ready?;
            self.beat(line, shared, wake)?;
        }
    }

    fn say(&mut self, said: Said, line: &mut dyn Line) -> Result<(), Loss> {
        match said {
            Said::Pad(port, pad) => {
                if self.pc && usize::from(port) >= input::pc::PADS {
                    return Ok(());
                }
                self.held[usize::from(port)] = Some(pad);
                line.send(Out::Input(self.pad_message(port, pad)))
            }
            Said::Leave(port) => match self.held.get_mut(usize::from(port)).and_then(Option::take) {
                Some(_) => line.send(Out::Input(self.pad_message(port, Pad::default()))),
                None => Ok(()),
            },
            Said::Key(key, down, mods) if self.pc => line.send(Out::Reliable(input::pc::key(key, down, mods))),
            Said::Pointer(pointer) if self.pc => {
                // The finger is the PC's mouse.
                line.send(Out::Input(input::pc::position(pointer)))?;
                if pointer.pressed != self.mouse_down {
                    self.mouse_down = pointer.pressed;
                    line.send(Out::Reliable(input::pc::button(pointer.pressed)))?;
                }
                Ok(())
            }
            Said::Motion(..) | Said::Words(_) | Said::Pace(_) if self.pc => Ok(()),
            Said::Key(..) => Ok(()),
            Said::Pointer(pointer) => {
                self.finger = Some((pointer, LIFTED));
                self.finger_due = Some(Instant::now() + FINGER);
                line.send(Out::Input(pointer.message()))
            }
            Said::Motion(port, accel, gyro) => line.send(Out::Input(input::motion(port, accel, gyro))),
            Said::Words(words) => line.send(Out::Words(words.to_string())),
            Said::Pace(mode) => line.send(Out::Timing(input::pace(mode))),
        }
    }

    fn take(&mut self, came: Came, line: &mut dyn Line, shared: &Shared, wake: &Wake) -> Result<(), Loss> {
        let now = Instant::now();
        let coded = match came {
            Came::Video { data, key, time, whole } => {
                if let Some(time) = time {
                    self.late.note(time, self.started.elapsed().as_secs_f64() * 1000.0);
                }
                Coded { kind: if whole { Kind::Jpeg } else { Kind::H264 }, data, key, came: now }
            }
            Came::Vp8 { data, key } => Coded { kind: Kind::Vp8, data, key, came: now },
            Came::Hole => {
                self.decoder.broken();
                return self.ask_whole(line);
            }
            Came::Opus(data) => {
                self.bytes += data.len() as u64;
                self.sound.opus(&data);
                return Ok(());
            }
            Came::Pcm(rate, data) => {
                self.bytes += data.len() as u64;
                self.sound.pcm(rate, &data);
                return Ok(());
            }
            Came::Timing(data) => {
                if let Some(sent) = input::pong(&data) {
                    let took = self.started.elapsed().as_secs_f64() * 1000.0 - sent;
                    self.stats.rtt_ms = Some(took.max(0.0) as f32);
                }
                return Ok(());
            }
            Came::Rtt(rtt) => {
                self.stats.rtt_ms = Some(rtt.as_secs_f32() * 1000.0);
                return Ok(());
            }
            Came::Jitter(jitter) => {
                self.stats.jitter_ms = Some(jitter.as_secs_f32() * 1000.0);
                return Ok(());
            }
            Came::Lost(lost) => {
                self.stats.lost = Some(lost);
                return Ok(());
            }
            Came::Words(words) => {
                let Ok(value) = serde_json::from_str::<Value>(&words) else { return Ok(()) };
                // The first word on a WebSocket is what the stream is, or why there is none.
                shared.tell(match value.get("type").and_then(Value::as_str) {
                    Some("stream") => Told::Open(value),
                    _ => Told::Event(value),
                });
                wake();
                return Ok(());
            }
            Came::Nothing => return Ok(()),
        };
        self.bytes += coded.data.len() as u64;
        if self.decoder.take(coded) { Ok(()) } else { self.ask_whole(line) }
    }

    fn ask_whole(&mut self, line: &mut dyn Line) -> Result<(), Loss> {
        let now = Instant::now();
        if self.asked.is_some_and(|asked| now < asked + ASK_AGAIN) {
            return Ok(());
        }
        self.asked = Some(now);
        line.send(Out::Keyframe)
    }

    /// What is done by the clock.
    fn beat(&mut self, line: &mut dyn Line, shared: &Shared, wake: &Wake) -> Result<(), Loss> {
        let now = Instant::now();
        if self.beat <= now {
            self.beat = now + BEAT;
            for (port, pad) in self.held.iter().enumerate() {
                if let Some(pad) = pad {
                    line.send(Out::Input(self.pad_message(port as u8, *pad)))?;
                }
            }
        }
        if self.finger_due.is_some_and(|due| due <= now)
            && let Some((finger, left)) = &mut self.finger
        {
            line.send(Out::Input(finger.message()))?;
            if !finger.pressed {
                *left -= 1;
            }
            let more = finger.pressed || *left > 0;
            self.finger_due = more.then(|| now + FINGER);
            if !more {
                self.finger = None;
            }
        }
        if self.ping <= now {
            self.ping = now + PING;
            // A PC has no clock of ours to send back.
            if !self.pc {
                line.send(Out::Timing(input::ping(self.started.elapsed().as_secs_f64() * 1000.0)))?;
            }
        }
        if self.report <= now {
            self.report = now + REPORT;
            if let Some(late) = self.late.take().filter(|_| !self.pc) {
                line.send(Out::Words(json!({"type": "report", "delayMs": late.round()}).to_string()))?;
            }
        }
        if self.second <= now {
            let passed = (now - (self.second - Duration::from_secs(1))).as_secs_f32().max(0.001);
            self.second = now + Duration::from_secs(1);
            let seen = &shared.seen;
            let shown = seen.shown.load(Ordering::Relaxed);
            let ms = |us: u64| us as f32 / 1000.0;
            self.stats.fps = (shown - self.shown) as f32 / passed;
            self.stats.kbps = self.bytes as f32 * 8.0 / 1000.0 / passed;
            self.stats.dropped = seen.dropped.load(Ordering::Relaxed);
            self.stats.decode_ms = ms(seen.decode_us.load(Ordering::Relaxed));
            self.stats.delay_ms = ms(seen.delay_us.load(Ordering::Relaxed));
            self.stats.sound_ms = self.sound.waiting_ms() as f32;
            (self.shown, self.bytes) = (shown, 0);
            *shared.stats.lock().unwrap_or_else(PoisonError::into_inner) = self.stats;
            wake();
        }
        Ok(())
    }
}

/// How late pictures come, against the earliest that one has come: what waits on the way grows when the network can't
/// carry the game, and the module then sends less.
#[derive(Default)]
struct Late {
    /// The least of (when it came - when it was made), and the same of this second.
    least: Option<f64>,
    worst: Option<f64>,
    last: Option<(u32, f64)>,
}

impl Late {
    fn note(&mut self, time: u32, came_ms: f64) {
        // The module's clock goes round after 13 hours; the steps between pictures don't care.
        let made = match self.last {
            Some((before, at)) => at + f64::from(time.wrapping_sub(before) as i32) / 90.0,
            None => f64::from(time) / 90.0,
        };
        self.last = Some((time, made));
        let way = came_ms - made;
        // The two clocks drift apart a little: the least creeps up, so it doesn't look late for ever.
        let least = self.least.map_or(way, |least| (least + 0.002).min(way));
        self.least = Some(least);
        self.worst = Some(self.worst.unwrap_or(0.0).max(way - least));
    }

    fn take(&mut self) -> Option<f64> {
        self.worst.take().filter(|late| *late >= 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_waited_is_late_by_how_long() {
        let mut late = Late::default();
        late.note(0, 100.0);
        late.note(90 * 16, 116.0);
        assert_eq!(late.take(), None);
        late.note(90 * 32, 172.0);
        assert!(late.take().is_some_and(|late| (late - 40.0).abs() < 0.1));
        assert_eq!(late.take(), None);
    }
}
