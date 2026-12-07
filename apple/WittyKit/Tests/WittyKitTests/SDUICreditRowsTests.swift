// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

/// A show's page drew its crew as chips of names while the cast was portraits; every part is now a row of the same
/// person cards, on a film's page and a show's alike.
final class SDUICreditRowsTests: XCTestCase {
    private let groups: [(id: String, label: String)] = [("cast", "Cast"), ("guests", "Guest stars"), ("directing", "Directing"), ("writing", "Writing")]

    func testEveryPartWithPeopleIsARowCrewIncludedInTheGroupsOrder() {
        let rows = SDUICreditRows.plan(groups: groups, cards: ["cast", "cast", "writing", "directing", "writing"], hasMore: false)
        XCTAssertEqual(rows.map(\.id), ["cast", "directing", "writing"])
        XCTAssertEqual(rows.map(\.label), ["Cast", "Directing", "Writing"])
        XCTAssertEqual(rows.map(\.heading), [true, true, true])
    }

    func testAShowsGuestStarsAndCrewAreRowsLikeAFilms() {
        let film = SDUICreditRows.plan(groups: groups, cards: ["cast", "directing"], hasMore: false)
        let show = SDUICreditRows.plan(groups: groups, cards: ["cast", "guests", "directing"], hasMore: false)
        XCTAssertEqual(film.first, show.first)
        XCTAssertEqual(film.last, show.last)
        XCTAssertEqual(show[1], SDUICreditRows.Row(id: "guests", label: "Guest stars", heading: true, showAll: false))
    }

    func testACastAloneNeedsNoHeadingOfItsOwn() {
        XCTAssertEqual(SDUICreditRows.plan(groups: groups, cards: ["cast"], hasMore: false),
                       [SDUICreditRows.Row(id: "cast", label: "Cast", heading: false, showAll: false)])
    }

    func testShowAllEndsTheFirstRowOnly() {
        XCTAssertEqual(SDUICreditRows.plan(groups: groups, cards: ["directing", "writing"], hasMore: true).map(\.showAll), [true, false])
    }

    func testAPartNoGroupNamesStillShowsAfterTheNamedOnesUnderItsOwnName() {
        let rows = SDUICreditRows.plan(groups: groups, cards: ["sound", "cast"], hasMore: false)
        XCTAssertEqual(rows.map(\.id), ["cast", "sound"])
        XCTAssertEqual(rows.map(\.label), ["Cast", "Sound"])
    }

    func testSmallPartsShareALineAndAWidePartHasItsOwn() {
        let parts: [(id: String, cards: Int)] = [("cast", 20), ("writing", 1), ("production", 6), ("editing", 1), ("sound", 1), ("art", 1), ("crew", 1)]
        // The web's own test has the same numbers and the same answer (web/src/sdui/model.test.mjs).
        XCTAssertEqual(SDUICreditRows.lines(parts: parts, width: 1350, card: 140, gap: 16, separator: 33),
                       [["cast"], ["writing", "production", "editing"], ["sound", "art", "crew"]])
        XCTAssertEqual(SDUICreditRows.lines(parts: Array(parts[1...3]), width: 300, card: 140, gap: 16, separator: 33), [["writing"], ["production"], ["editing"]])
        XCTAssertEqual(SDUICreditRows.lines(parts: Array(parts[1...2]), width: 0, card: 140, gap: 16, separator: 33), [["writing"], ["production"]])
        XCTAssertEqual(SDUICreditRows.lines(parts: [("a", 1), ("b", 0), ("c", 1)], width: 1000, card: 140, gap: 16, separator: 33), [["a", "c"]])
    }

    func testTheFindBoxMatchesNamesAndPartsAnyCaseOrAccentEveryWord() {
        XCTAssertTrue(SDUICreditRows.matches(name: "Noël Wells", part: "Ensign D'Vana Tendi", query: "noel"))
        XCTAssertTrue(SDUICreditRows.matches(name: "Noël Wells", part: "Ensign D'Vana Tendi", query: "TENDI"))
        XCTAssertTrue(SDUICreditRows.matches(name: "Aaron Baiers", part: "Producer", query: "producer aaron"))
        XCTAssertFalse(SDUICreditRows.matches(name: "Aaron Baiers", part: "Producer", query: "producer kim"))
        XCTAssertTrue(SDUICreditRows.matches(name: "Ann Kim", part: "Producer", query: "   "))
    }
}
