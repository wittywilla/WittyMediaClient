// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

final class WhoIsWatchingTests: XCTestCase {
    func testFacesGetSmallerAboveFourPeople() {
        XCTAssertEqual(WhoIsWatching.tvFaceSize(people: 1), 200)
        XCTAssertEqual(WhoIsWatching.tvFaceSize(people: 4), 200)
        XCTAssertEqual(WhoIsWatching.tvFaceSize(people: 5), 150)
        XCTAssertEqual(WhoIsWatching.tvFaceSize(people: 8), 150)
    }

    func testFocusStartsOnTheLastChoiceOnThatServer() {
        XCTAssertEqual(WhoIsWatching.start([4, 9, 2], last: 2), 2)
        XCTAssertEqual(WhoIsWatching.start([4, 9, 2], last: 7), 0, "a profile that is gone")
        XCTAssertEqual(WhoIsWatching.start([4, 9, 2], last: nil), 0)
        XCTAssertEqual(WhoIsWatching.start([], last: 3), 0)
        XCTAssertEqual(WhoIsWatching.lastKey(serverId: "abc", base: "http://10.0.0.2:9797"), "last.abc")
        XCTAssertEqual(WhoIsWatching.lastKey(serverId: "", base: "http://10.0.0.2:9797"), "last.http://10.0.0.2:9797")
    }

    func testTheTitleHasATypographicApostrophe() {
        XCTAssertEqual(WhoIsWatching.title("Who's watching?"), "Who\u{2019}s watching?")
    }
}
