// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

// The same cases as the website's liveAuto.test.mjs and stallGuard.test.mjs in WittyMediaServer.
final class LiveAutoTests: XCTestCase {
    private func look(stream: Double, link: Double, samples: Int = 4, stalls: Int = 0, since: Double = 10) -> LiveAuto.Look {
        LiveAuto.Look(streamBps: stream, linkBps: link, samples: samples, stalls: stalls, sinceChangeSec: since)
    }

    func testChoicesAreTheServersWords() {
        XCTAssertEqual(LiveAuto.choice(0), "")
        XCTAssertEqual(LiveAuto.choice(1), "h1080-b6000")
        XCTAssertEqual(LiveAuto.choice(2), "h720-b3000")
        XCTAssertEqual(LiveAuto.choice(4), "h360-b800")
        XCTAssertEqual(LiveAuto.choice(99), "h360-b800", "held to the ladder")
        XCTAssertEqual(LiveAuto.choice(-3), "")
        XCTAssertEqual(LiveAuto.words(2), "720p 3000 kbit/s")
        XCTAssertEqual(LiveAuto.words(0), "no cap")
    }

    func testWhereAChannelStarts() {
        XCTAssertEqual(LiveAuto.startStep(saved: nil, via: "https"), 0)
        XCTAssertEqual(LiveAuto.startStep(saved: nil, via: "p2p"), LiveAuto.peerStart)
        XCTAssertEqual(LiveAuto.startStep(saved: nil, via: "p2p-relay"), LiveAuto.peerStart)
        XCTAssertEqual(LiveAuto.startStep(saved: 3, via: "p2p"), 3, "what the device settled on wins")
        XCTAssertEqual(LiveAuto.startStep(saved: 9, via: "http"), 0, "a step off the ladder counts as none")
    }

    func testRatesFromPieces() {
        let r = LiveAuto.rates(bytes: [750_000, 750_000], durationSec: [2, 2], loadSec: [0.5, 0.5])
        XCTAssertEqual(r.stream, 3_000_000, accuracy: 1)
        XCTAssertEqual(r.link, 12_000_000, accuracy: 1)
        let none = LiveAuto.rates(bytes: [], durationSec: [], loadSec: [])
        XCTAssertEqual(none.stream, 0)
        XCTAssertEqual(none.link, 0)
    }

    func testTooFewSamplesKeepsTheStep() {
        XCTAssertEqual(LiveAuto.say(step: 0, look(stream: 9e6, link: 1e6, samples: 2, stalls: 5)), .keep)
    }

    func testDownWhenTheLinkCantCarryIt() {
        XCTAssertEqual(LiveAuto.say(step: 0, look(stream: 6.5e6, link: 7e6)), .down, "more than 80% of the link")
        XCTAssertEqual(LiveAuto.say(step: 1, look(stream: 3e6, link: 12e6, stalls: 2)), .down, "two stalls, whatever the arithmetic")
        XCTAssertEqual(LiveAuto.say(step: 0, look(stream: 3e6, link: 12e6, stalls: 1)), .keep)
        XCTAssertEqual(LiveAuto.say(step: 4, look(stream: 9e6, link: 1e6, stalls: 9)), .keep, "nowhere lower to go")
        XCTAssertEqual(LiveAuto.say(step: 0, look(stream: 6e6, link: 0)), .keep, "a link not known says nothing")
    }

    func testUpOnlyWithRoomAndTime() {
        // From 720p to 1080p at 6 Mbit/s needs 15 Mbit/s of link.
        XCTAssertEqual(LiveAuto.say(step: 2, look(stream: 2.9e6, link: 16e6, since: 91)), .up)
        XCTAssertEqual(LiveAuto.say(step: 2, look(stream: 2.9e6, link: 14e6, since: 91)), .keep, "not enough room")
        XCTAssertEqual(LiveAuto.say(step: 2, look(stream: 2.9e6, link: 16e6, since: 60)), .keep, "too soon")
        XCTAssertEqual(LiveAuto.say(step: 2, look(stream: 2.9e6, link: 16e6, stalls: 1, since: 91)), .keep, "a stall lately")
        // To no cap needs 12 Mbit/s × 2.5.
        XCTAssertEqual(LiveAuto.say(step: 1, look(stream: 5e6, link: 29e6, since: 91)), .keep)
        XCTAssertEqual(LiveAuto.say(step: 1, look(stream: 5e6, link: 31e6, since: 91)), .up)
        XCTAssertEqual(LiveAuto.say(step: 0, look(stream: 5e6, link: 99e6, since: 999)), .keep, "nothing higher")
        XCTAssertEqual(LiveAuto.next(2, .up), 1)
        XCTAssertEqual(LiveAuto.next(4, .down), 4)
        XCTAssertEqual(LiveAuto.next(3, .keep), 3)
    }

    func testTheStepIsKeptOnThisDevice() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "LiveAutoTests-\(UUID().uuidString)"))
        XCTAssertNil(LiveAuto.savedStep(defaults))
        XCTAssertEqual(LiveAuto.choice(defaults), "", "nothing learnt, at home")
        LiveAuto.note(via: "p2p", defaults)
        XCTAssertEqual(LiveAuto.choice(defaults), "h720-b3000", "away from home before anything is learnt")
        LiveAuto.save(step: 3, defaults)
        XCTAssertEqual(LiveAuto.savedStep(defaults), 3)
        XCTAssertEqual(LiveAuto.choice(defaults), "h540-b1500")
        defaults.set("a word", forKey: LiveAuto.stepKey)
        XCTAssertNil(LiveAuto.savedStep(defaults), "anything else saved under its name counts as none")
        defaults.set(12, forKey: LiveAuto.stepKey)
        XCTAssertNil(LiveAuto.savedStep(defaults))
        LiveAuto.note(via: nil, defaults)
        XCTAssertEqual(LiveAuto.lastVia(defaults), "p2p", "nothing said keeps what was")
    }

    func testAFirstTuneAwayFromHomeAsksAgainLower() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "LiveAutoTests-\(UUID().uuidString)"))
        XCTAssertFalse(LiveAuto.retuneLower(via: "https", asked: "", defaults), "at home it starts with no cap")
        XCTAssertTrue(LiveAuto.retuneLower(via: "p2p-relay", asked: "", defaults))
        XCTAssertEqual(LiveAuto.savedStep(defaults), LiveAuto.peerStart)
        XCTAssertFalse(LiveAuto.retuneLower(via: "p2p", asked: "", defaults), "once: a step is known now")
        let fresh = try XCTUnwrap(UserDefaults(suiteName: "LiveAutoTests-\(UUID().uuidString)"))
        XCTAssertFalse(LiveAuto.retuneLower(via: "p2p", asked: "h360-b800", fresh), "it was tuned with a step already")
    }
}

final class LiveTuneTests: XCTestCase {
    func testTheStepGoesWithTheTune() {
        XCTAssertEqual(WittyClient.tunePath("tuner-1", viewer: "v1", quality: ""), "/tv/tuner-1/tune?streamToken=1&viewer=v1")
        XCTAssertEqual(WittyClient.tunePath("tuner-1", viewer: "v1", quality: "h720-b3000"), "/tv/tuner-1/tune?streamToken=1&viewer=v1&quality=h720-b3000")
        XCTAssertEqual(TimeShiftRules.leaveQuery(key: "tuner-1", viewer: "v1", shift: false, quality: "h720-b3000"),
                       "/tv/tuner-1/leave?viewer=v1&quality=h720-b3000", "a stream of its own is left by naming it")
        XCTAssertEqual(TimeShiftRules.leaveQuery(key: "tuner-1", viewer: "v1", shift: false), "/tv/tuner-1/leave?viewer=v1")
    }

    func testATuneSaysHowTheServerIsReached() throws {
        let json = #"{"url":"/api/hls/live-x/index.m3u8","quality":{"via":"p2p-relay","away":true,"choice":"h720-b3000","presets":[]}}"#
        let tuned = try JSONDecoder().decode(Tuned.self, from: Data(json.utf8))
        XCTAssertEqual(tuned.quality?.via, "p2p-relay")
        XCTAssertEqual(tuned.quality?.away, true)
        XCTAssertEqual(tuned.quality?.choice, "h720-b3000")
        XCTAssertNil(try JSONDecoder().decode(Tuned.self, from: Data(#"{"url":"/x"}"#.utf8)).quality)
    }
}

final class StallGuardTests: XCTestCase {
    private func s(_ t: Double, _ frames: Int, paused: Bool = false, ready: Bool = true) -> StallGuard.Sample {
        StallGuard.Sample(t: t, frames: frames, paused: paused, ready: ready)
    }

    func testPicturesComingIsNothingToDo() {
        let r = StallGuard.step(s(0, 10), s(0.25, 16), StallGuard.State())
        XCTAssertEqual(r.step, .none)
        XCTAssertEqual(r.state, StallGuard.State())
    }

    func testAPictureStandingStillIsSilencedThenSought() {
        var st = StallGuard.State()
        var prev = s(0, 10)
        var steps: [StallGuard.Step] = []
        for i in 1...8 {
            let now = s(Double(i) * 0.25, 10)
            let r = StallGuard.step(prev, now, st)
            steps.append(r.step)
            st = r.state
            prev = now
        }
        // A second of clock with no picture: silenced; the next look seeks; then a second for the seek.
        XCTAssertEqual(steps, [.none, .none, .none, .silence, .seek, .none, .none, .none])
        XCTAssertEqual(st.fixes, 1)
        XCTAssertTrue(st.silenced)
        // The picture comes back: the sound with it.
        let back = StallGuard.step(prev, s(2.25, 11), st)
        XCTAssertEqual(back.step, .restore)
        XCTAssertFalse(back.state.silenced)
        XCTAssertEqual(back.state.fixes, 1, "the seeks used stay used")
    }

    func testOnlySoManySeeks() {
        var st = StallGuard.State(since: 0, fixes: StallGuard.maxFixes, silenced: true)
        let r = StallGuard.step(s(4, 10), s(5.5, 10), st)
        XCTAssertEqual(r.step, .none)
        st = r.state
        XCTAssertTrue(st.silenced, "still silent: the picture still stands")
    }

    func testPausedOrWaitingIsNoStall() {
        let st = StallGuard.State(since: 1, fixes: 0, silenced: false)
        XCTAssertEqual(StallGuard.step(s(1, 10), s(3, 10, paused: true), st).step, .none)
        XCTAssertNil(StallGuard.step(s(1, 10), s(3, 10, paused: true), st).state.since)
        XCTAssertEqual(StallGuard.step(s(1, 10), s(3, 10, ready: false), st).step, .none)
        XCTAssertEqual(StallGuard.step(s(3, 10), s(3, 10), st).step, .none, "the clock not moving")
        XCTAssertEqual(StallGuard.step(nil, s(3, 10), st).step, .none, "the first look")
    }
}
