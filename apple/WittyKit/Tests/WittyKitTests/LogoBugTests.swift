// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

/// The channel logo over the picture, by the same rules as the server's page (web/src/pages/tv/logoBug.test.mjs).
final class LogoBugTests: XCTestCase {
    private let parts = [
        ScreenPart(start: 0, end: 600, screen: "programme"), ScreenPart(start: 600, end: 660, screen: "commercial"),
        ScreenPart(start: 660, end: 670, screen: "bumper"), ScreenPart(start: 670, end: 1200, screen: "programme"),
        ScreenPart(start: 1200, end: 1260, screen: "slate"),
    ]
    private let standard = LogoBug(on: true, over: ["programme"])
    private let always = LogoBug(on: true, always: true)
    private func filler(_ role: String) -> GuideProgramme { GuideProgramme(start: 0, end: 1, kind: "filler", title: "", role: role) }

    func testTheStretchAtAMomentEndsBelongingToTheNext() {
        XCTAssertEqual(LogoBugRules.screenAt(parts, 0), "programme")
        XCTAssertEqual(LogoBugRules.screenAt(parts, 599.9), "programme")
        XCTAssertEqual(LogoBugRules.screenAt(parts, 600), "commercial")
        XCTAssertEqual(LogoBugRules.screenAt(parts, 665), "bumper")
        XCTAssertEqual(LogoBugRules.screenAt(parts, 1259), "slate")
        XCTAssertNil(LogoBugRules.screenAt(parts, 1260))
        XCTAssertNil(LogoBugRules.screenAt(parts, nil))
        XCTAssertNil(LogoBugRules.screenAt(nil, 5))
    }

    func testByDefaultItShowsOverProgrammesAndLeavesForCommercialsAndBumpers() {
        XCTAssertTrue(LogoBugRules.shows(standard, parts, 100))
        XCTAssertFalse(LogoBugRules.shows(standard, parts, 610))
        XCTAssertFalse(LogoBugRules.shows(standard, parts, 665))
        XCTAssertTrue(LogoBugRules.shows(standard, parts, 700))
        XCTAssertFalse(LogoBugRules.shows(standard, parts, 1210))
    }

    func testOffOrNoBugShowsNothing() {
        XCTAssertFalse(LogoBugRules.shows(LogoBug(on: false, over: ["programme"]), parts, 100))
        XCTAssertFalse(LogoBugRules.shows(nil, parts, 100))
    }

    func testOutsideTheStretchesItGoesByWhatIsPlaying() {
        XCTAssertTrue(LogoBugRules.shows(standard, parts, 5000, fallback: GuideProgramme(start: 0, end: 1, kind: "show", title: "")))
        XCTAssertFalse(LogoBugRules.shows(standard, parts, 5000, fallback: filler("ad")))
        XCTAssertFalse(LogoBugRules.shows(standard, parts, 5000, fallback: nil))
        XCTAssertEqual(LogoBugRules.screenOf(filler("pad")), "commercial")
        XCTAssertEqual(LogoBugRules.screenOf(filler("pre")), "bumper")
        XCTAssertEqual(LogoBugRules.screenOf(filler("next")), "bumper")
        XCTAssertEqual(LogoBugRules.screenOf(GuideProgramme(start: 0, end: 1, kind: "slate", title: "")), "slate")
    }

    func testAlwaysIsUpOverEverythingButCommercialsAndBumpersEvenBeforeItKnows() {
        XCTAssertTrue(LogoBugRules.shows(always, parts, 100))
        XCTAssertFalse(LogoBugRules.shows(always, parts, 610))
        XCTAssertFalse(LogoBugRules.shows(always, parts, 665))
        XCTAssertTrue(LogoBugRules.shows(always, parts, 1210))
        XCTAssertTrue(LogoBugRules.shows(always, parts, 5000))
        XCTAssertFalse(LogoBugRules.shows(always, parts, 5000, fallback: filler("ad")))
        XCTAssertFalse(LogoBugRules.over(LogoBug(on: false, always: true), "programme"))
        XCTAssertFalse(LogoBugRules.over(standard, nil))
    }

    func testTheTuneAnswerCarriesIt() throws {
        let t = try JSONDecoder().decode(Tuned.self, from: Data("""
            {"url":"/x.m3u8","bug":{"on":true,"corner":"top-left","opacity":80,"size":10,"over":[],"always":true},
             "screens":[{"start":1,"end":2,"screen":"commercial"}],"playing":{"start":1,"end":2,"kind":"filler","title":"x","role":"ad"}}
            """.utf8))
        XCTAssertEqual(t.bug, LogoBug(on: true, corner: "top-left", opacity: 80, size: 10, always: true))
        XCTAssertEqual(t.screens, [ScreenPart(start: 1, end: 2, screen: "commercial")])
        XCTAssertEqual(t.playing?.role, "ad")
        XCTAssertNil(try JSONDecoder().decode(Tuned.self, from: Data(#"{"url":"/x.m3u8"}"#.utf8)).bug)
    }
}
