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
}
