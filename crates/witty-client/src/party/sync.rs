//! Keeping a player in step with a watch party: where the room is now by the server's clock, and what the player does
//! about being somewhere else. Nothing here plays, waits or asks the server.

use super::wire::{Limits, Pong, State};

/// How near a paused player is to the room's place before it is left alone. Not every film can be moved to a frame.
const HELD: f64 = 0.08;
/// How often a paused player is moved closer before it is taken as near enough.
const TRIES: u8 = 2;
/// This close to its end, a title has ended.
const END: f64 = 0.25;
/// How long a title's end is waited out before the next one is asked for, in seconds.
const NEXT_AFTER: f64 = 2.0;
/// The longest a jump is taken to cost, in seconds.
const COST: f64 = 5.0;
/// How long a player is given to begin a jump before it is asked where it is, in milliseconds.
const BEGINS: f64 = 150.0;
/// How many pings the clock is worked out from.
const PINGS: usize = 12;

/// How far the server's clock is ahead of this device's, from its answers to pings.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// How far ahead, and how long the ping took there and back, in milliseconds. The newest last.
    pings: Vec<(f64, f64)>,
}

impl Clock {
    /// Takes in an answer that came at `now`. One that came before it was asked for (a clock was set) says nothing.
    pub fn heard(&mut self, pong: Pong, now: f64) {
        let ahead = f64::midpoint(pong.t1 - pong.t0, pong.t2 - now);
        let trip = (now - pong.t0) - (pong.t2 - pong.t1);
        if trip < 0.0 || !trip.is_finite() || !ahead.is_finite() {
            return;
        }
        if self.pings.len() == PINGS {
            self.pings.remove(0);
        }
        self.pings.push((ahead, trip));
    }

    /// The quickest ping: it was held up least, so its two halves are the most alike.
    fn best(&self) -> Option<(f64, f64)> {
        self.pings.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The server's clock when this device's says `now`. Before any answer, they are taken to agree.
    pub fn server(&self, now: f64) -> f64 {
        now + self.best().map_or(0.0, |(ahead, _)| ahead)
    }

    /// How long the last ping took, which the server sets the start of a title by.
    pub fn trip(&self) -> Option<f64> {
        self.pings.last().map(|(_, trip)| *trip)
    }

    /// The device slept or its clock was set: what was worked out is no use.
    pub fn forget(&mut self) {
        self.pings.clear();
    }
}

/// Whether the room is meant to be moving at this time of the server's clock.
pub fn moving(state: &State, server: f64) -> bool {
    !state.paused && !state.waiting && server >= state.at_ms
}

/// Where in the title the room is, in seconds.
pub fn place(state: &State, server: f64) -> f64 {
    if moving(state, server) {
        state.position_sec + (server - state.at_ms) / 1000.0 * state.rate
    } else {
        state.position_sec
    }
}

/// How this device's player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mine {
    pub at: f64,
    pub duration: Option<f64>,
    pub playing: bool,
    /// It loads, or is still moving to where it was last sent.
    pub busy: bool,
    pub speed: f64,
}

/// What the player does next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Stay,
    Pause,
    Play,
    Speed(f64),
    Seek(f64),
    /// The title is over here and in the room: the next one is due.
    Next,
}

/// One title's keeping in step.
#[derive(Clone, Debug, Default)]
pub struct Keeper {
    /// The room's change that was last acted on.
    rev: i64,
    tries: u8,
    nudging: bool,
    /// When the player was last sent somewhere, by this device's clock in milliseconds.
    sent: Option<f64>,
    /// How long a jump takes here, in seconds.
    cost: f64,
    /// The command the next title was asked for at.
    asked: Option<i64>,
}

impl Keeper {
    /// What to do now. `now` is this device's clock and `server` the server's, both in milliseconds.
    pub fn next(&mut self, state: &State, mine: Mine, limits: &Limits, now: f64, server: f64) -> Move {
        if state.rev != self.rev {
            (self.rev, self.tries) = (state.rev, 0);
        }
        if mine.busy || self.sent.is_some_and(|sent| now - sent < BEGINS) {
            return Move::Stay;
        }
        if let Some(sent) = self.sent.take() {
            self.cost = ((now - sent) / 1000.0).clamp(0.0, COST);
        }
        if !moving(state, server) {
            return self.hold(state, mine, now);
        }
        let want = place(state, server);
        if let Some(duration) = mine.duration.filter(|duration| want >= duration - END) {
            return self.over(state, mine, want - duration);
        }
        let behind = want - mine.at;
        if behind.abs() >= limits.drift_seek_sec {
            self.nudging = false;
            return self.seek(want + self.cost * state.rate, mine, now);
        }
        if !mine.playing {
            return Move::Play;
        }
        let near = if self.nudging { limits.drift_settled_sec } else { limits.drift_still_sec };
        self.nudging = behind.abs() >= near;
        let nudge = if self.nudging { limits.drift_rate.copysign(behind) } else { 0.0 };
        let speed = state.rate * (1.0 + nudge);
        if (speed - mine.speed).abs() > 0.001 { Move::Speed(speed) } else { Move::Stay }
    }

    /// Whether the player is where it was last sent, as far as is known.
    pub fn settled(&self) -> bool {
        self.sent.is_none()
    }

    /// The room stands still, or is about to start: stop, and stand where it stands.
    fn hold(&mut self, state: &State, mine: Mine, now: f64) -> Move {
        self.nudging = false;
        if mine.playing {
            return Move::Pause;
        }
        if (mine.at - state.position_sec).abs() <= HELD || self.tries >= TRIES {
            return Move::Stay;
        }
        self.tries += 1;
        self.seek(state.position_sec, mine, now)
    }

    fn over(&mut self, state: &State, mine: Mine, past: f64) -> Move {
        if past < NEXT_AFTER {
            // The last quarter of a second is played out.
            return Move::Stay;
        }
        if self.asked.replace(state.seq) != Some(state.seq) {
            Move::Next
        } else if mine.playing {
            Move::Pause
        } else {
            Move::Stay
        }
    }

    fn seek(&mut self, to: f64, mine: Mine, now: f64) -> Move {
        self.sent = Some(now);
        let last = mine.duration.map_or(f64::INFINITY, |duration| (duration - END).max(0.0));
        Move::Seek(to.clamp(0.0, last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(position: f64, at: f64) -> State {
        State { rev: 1, seq: 1, position_sec: position, at_ms: at, paused: false, ..State::default() }
    }

    fn mine(at: f64, playing: bool) -> Mine {
        Mine { at, duration: Some(100.0), playing, busy: false, speed: 1.0 }
    }

    fn next(keeper: &mut Keeper, state: &State, mine: Mine, now: f64) -> Move {
        keeper.next(state, mine, &Limits::default(), now, now)
    }

    #[test]
    fn the_clock_is_told_by_the_quickest_ping() {
        let mut clock = Clock::default();
        assert_eq!((clock.server(5.0), clock.trip()), (5.0, None));
        // The server is 1000 ahead. The first ping took 10 there and 90 back, the second 20 each way.
        clock.heard(Pong { t0: 0.0, t1: 1010.0, t2: 1010.0 }, 100.0);
        assert_eq!(clock.server(100.0), 1060.0);
        clock.heard(Pong { t0: 200.0, t1: 1220.0, t2: 1225.0 }, 245.0);
        assert_eq!((clock.server(300.0), clock.trip()), (1300.0, Some(40.0)));
        // It came back before it left: this device's clock was set.
        clock.heard(Pong { t0: 900.0, t1: 1900.0, t2: 1900.0 }, 300.0);
        assert_eq!(clock.server(300.0), 1300.0);
        clock.forget();
        assert_eq!(clock.server(300.0), 300.0);
    }

    #[test]
    fn a_room_moves_from_its_start_and_stands_while_it_waits() {
        let mut state = room(10.0, 1000.0);
        assert_eq!((place(&state, 500.0), moving(&state, 500.0)), (10.0, false));
        assert_eq!(place(&state, 3000.0), 12.0);
        state.rate = 2.0;
        assert_eq!(place(&state, 3000.0), 14.0);
        state.waiting = true;
        assert_eq!(place(&state, 3000.0), 10.0);
    }

    #[test]
    fn a_player_waits_at_the_rooms_place_and_starts_with_it() {
        let (state, mut keeper) = (room(10.0, 1000.0), Keeper::default());
        assert_eq!(next(&mut keeper, &state, mine(3.0, true), 0.0), Move::Pause);
        assert_eq!(next(&mut keeper, &state, mine(3.0, false), 10.0), Move::Seek(10.0));
        assert_eq!(next(&mut keeper, &state, Mine { busy: true, ..mine(3.0, false) }, 20.0), Move::Stay);
        assert_eq!(next(&mut keeper, &state, mine(10.0, false), 200.0), Move::Stay);
        assert_eq!(next(&mut keeper, &state, mine(10.0, false), 1000.0), Move::Play);
        assert_eq!(next(&mut keeper, &state, mine(10.05, true), 1050.0), Move::Stay);
    }

    #[test]
    fn a_film_that_can_only_be_moved_roughly_is_near_enough_after_two_tries() {
        let (mut state, mut keeper) = (State { paused: true, ..room(10.0, 0.0) }, Keeper::default());
        for now in [0.0, 200.0] {
            assert_eq!(next(&mut keeper, &state, mine(9.0, false), now), Move::Seek(10.0));
            assert!(!keeper.settled());
        }
        assert_eq!(next(&mut keeper, &state, mine(9.0, false), 300.0), Move::Stay, "it has hardly begun");
        assert_eq!(next(&mut keeper, &state, mine(9.0, false), 400.0), Move::Stay);
        assert!(keeper.settled());
        state.rev += 1;
        assert_eq!(next(&mut keeper, &state, mine(9.0, false), 600.0), Move::Seek(10.0), "the room changed");
    }

    #[test]
    fn a_little_drift_is_nudged_away_until_it_is_settled() {
        let (state, mut keeper) = (room(0.0, 0.0), Keeper::default());
        assert_eq!(next(&mut keeper, &state, mine(9.9, true), 10_000.0), Move::Stay, "close enough");
        assert_eq!(next(&mut keeper, &state, mine(9.5, true), 10_000.0), Move::Speed(1.03));
        let nudged = Mine { speed: 1.03, ..mine(10.92, true) };
        assert_eq!(next(&mut keeper, &state, nudged, 11_000.0), Move::Stay, "close, but not settled");
        let settled = Mine { speed: 1.03, ..mine(12.0, true) };
        assert_eq!(next(&mut keeper, &state, settled, 12_000.0), Move::Speed(1.0));
        assert_eq!(next(&mut keeper, &state, mine(13.5, true), 13_000.0), Move::Speed(0.97), "ahead");
    }

    #[test]
    fn a_jump_makes_up_for_the_time_jumps_take_here() {
        let (state, mut keeper) = (room(0.0, 0.0), Keeper::default());
        assert_eq!(next(&mut keeper, &state, mine(0.0, true), 20_000.0), Move::Seek(20.0));
        // It took two seconds, and was still too far behind.
        assert_eq!(next(&mut keeper, &state, mine(18.0, true), 22_000.0), Move::Seek(24.0));
    }

    #[test]
    fn the_next_title_is_asked_for_once_when_this_one_is_over() {
        let (state, mut keeper) = (room(90.0, 0.0), Keeper::default());
        assert_eq!(next(&mut keeper, &state, mine(99.9, true), 10_000.0), Move::Stay);
        assert_eq!(next(&mut keeper, &state, mine(100.0, false), 12_100.0), Move::Next);
        assert_eq!(next(&mut keeper, &state, mine(100.0, false), 12_200.0), Move::Stay);
    }
}
