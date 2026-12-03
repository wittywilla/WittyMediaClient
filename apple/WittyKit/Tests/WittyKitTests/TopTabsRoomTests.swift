// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

/// WittyMediaClient #153: overlay top tabs leave room for a page without a picture at its top.
final class TopTabsRoomTests: XCTestCase {
    func testAPageThatOpensWithAPictureRunsUnderTheTabs() {
        XCTAssertTrue(TopTabsRoom.runsUnder(first: "Hero"))
        XCTAssertTrue(TopTabsRoom.runsUnder(first: "DetailHeader", layout: "backdrop", hasPicture: true))
        XCTAssertTrue(TopTabsRoom.runsUnder(first: "DetailHeader", layout: "poster", hasPicture: true))
    }

    func testEveryOtherPageStartsBelowThem() {
        XCTAssertFalse(TopTabsRoom.runsUnder(first: nil))
        XCTAssertFalse(TopTabsRoom.runsUnder(first: "Shelf"))
        XCTAssertFalse(TopTabsRoom.runsUnder(first: "Grid"))
        XCTAssertFalse(TopTabsRoom.runsUnder(first: "DetailHeader", layout: "compact", hasPicture: true))
        XCTAssertFalse(TopTabsRoom.runsUnder(first: "DetailHeader", layout: "backdrop", hasPicture: false))
    }
}
