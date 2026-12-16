// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

/// "Coming up next" over the live picture, by the same rules as the server's page (web/src/pages/tv/upNext.test.mjs).
final class UpNextTests: XCTestCase {
    private let plan = UpNextPlan(at: [1000, 2000], sec: 10)
    private let credits = UpNextPlan(at: [1000, 2000], sec: 10, credits: Span(start: 1500, end: 1600), squeeze: true)

    func testTheStripShowsForItsSecondsFromEachTimeByThePicture() {
        XCTAssertNil(UpNextRules.at(plan, 999))
        XCTAssertEqual(UpNextRules.at(plan, 1000), 1000)
        XCTAssertEqual(UpNextRules.at(plan, 1009.5), 1000)
        XCTAssertNil(UpNextRules.at(plan, 1010))
        XCTAssertEqual(UpNextRules.at(plan, 2005), 2000)
    }

    func testNoPlanNoPictureTimeOrNoLengthNoStrip() {
        XCTAssertNil(UpNextRules.at(nil, 1000))
        XCTAssertNil(UpNextRules.at(plan, nil))
        XCTAssertNil(UpNextRules.at(UpNextPlan(at: [1000], sec: 0), 1000))
    }

    func testALogoFirstThenAPosterThenTheTitle() {
        XCTAssertEqual(UpNextRules.art(UpNextPlan(at: [], sec: 10, logo: "/l", poster: "/p")), .init(kind: .logo, src: "/l"))
        XCTAssertEqual(UpNextRules.art(UpNextPlan(at: [], sec: 10, poster: "/p")), .init(kind: .poster, src: "/p"))
        XCTAssertEqual(UpNextRules.art(plan), .init(kind: .title, src: ""))
    }

    func testTheCreditsAreSqueezedWhileTheyPlayWhenTheChannelSaysSo() {
        XCTAssertFalse(UpNextRules.squeezing(credits, 1499))
        XCTAssertTrue(UpNextRules.squeezing(credits, 1500))
        XCTAssertTrue(UpNextRules.squeezing(credits, 1598))
        XCTAssertFalse(UpNextRules.squeezing(credits, 1599)) // back to full size just before the end
        XCTAssertFalse(UpNextRules.squeezing(UpNextPlan(at: [], sec: 10, credits: Span(start: 1500, end: 1600)), 1550))
        XCTAssertFalse(UpNextRules.squeezing(plan, 1550))
        XCTAssertFalse(UpNextRules.squeezing(credits, nil))
    }

    func testTheStripKeepsOutOfTheBannerTheMiniGuideAndTheSqueeze() {
        func over(_ t: Double, _ p: UpNextPlan? = nil, next: Bool = true, picture: Bool = true, banner: Bool = false, menu: Bool = false) -> UpNextRules.Overlay {
            UpNextRules.overlay(p ?? plan, t, hasNext: next, picture: picture, banner: banner, menu: menu)
        }
        XCTAssertEqual(over(1003), .strip(1000))
        XCTAssertEqual(over(1003, banner: true), .none)
        XCTAssertEqual(over(1003, menu: true), .none)
        XCTAssertEqual(over(1003, picture: false), .none)
        XCTAssertEqual(over(1003, next: false), .none)
        XCTAssertEqual(over(1100), .none)
        // Over the credits the squeeze wins, even over a strip's moment, and the banner doesn't stop it; the mini guide does.
        let both = UpNextPlan(at: [1503], sec: 10, credits: Span(start: 1500, end: 1600), squeeze: true)
        XCTAssertEqual(over(1505, both), .squeeze)
        XCTAssertEqual(over(1505, both, banner: true), .squeeze)
        XCTAssertEqual(over(1505, both, menu: true), .none)
        XCTAssertEqual(over(1505, both, next: false), .none)
        XCTAssertEqual(UpNextRules.overlay(nil, 1003, hasNext: true, picture: true, banner: false, menu: false), .none)
    }

    func testTheTuneAnswerCarriesIt() throws {
        let t = try JSONDecoder().decode(Tuned.self, from: Data("""
            {"url":"/x.m3u8","next":{"start":3000,"end":4000,"kind":"show","title":"Next one","role":"next"},
             "upNext":{"at":[2950],"sec":12,"poster":"/api/items/4/poster?v=1","credits":{"start":2900,"end":2990},"squeeze":true}}
            """.utf8))
        XCTAssertEqual(t.upNext, UpNextPlan(at: [2950], sec: 12, poster: "/api/items/4/poster?v=1", credits: Span(start: 2900, end: 2990), squeeze: true))
        // A server from before it: nothing over the picture.
        XCTAssertNil(try JSONDecoder().decode(Tuned.self, from: Data(#"{"url":"/x.m3u8"}"#.utf8)).upNext)
    }
}
