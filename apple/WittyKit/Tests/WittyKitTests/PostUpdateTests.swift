// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

// The server's answers as client issue #154 gives them (WittyMediaServer PR #849).
final class PostUpdateTests: XCTestCase {
    private let blocked = #"{"error":"post_update_required","code":"post_update_required","server":"Riverside Media","message":"Riverside Media was just updated. An admin needs to finish setting it up before you can use it.","finishAt":"http://192.168.1.20:9797/setup/update"}"#

    private func caps(_ json: String) throws -> Capabilities { try JSONDecoder().decode(Capabilities.self, from: Data(json.utf8)) }

    func testThe503SaysWhichServerAndWhere() throws {
        let wait = try XCTUnwrap(PostUpdate.from(status: 503, body: Data(blocked.utf8)))
        XCTAssertEqual(wait, PostUpdate(server: "Riverside Media", finishAt: "http://192.168.1.20:9797/setup/update"))
        XCTAssertEqual(wait.shownAddress, "192.168.1.20:9797/setup/update")
        XCTAssertNil(PostUpdate.from(status: 500, body: Data(blocked.utf8)))
        XCTAssertNil(PostUpdate.from(status: 503, body: Data(#"{"error":"setup_required"}"#.utf8)))
        XCTAssertNil(SetupRequired.from(status: 503, body: Data(blocked.utf8)), "not the first-run screen")
        let odd = try XCTUnwrap(PostUpdate.from(status: 503, body: Data(#"{"code":"post_update_required","finishAt":"javascript:alert(1)"}"#.utf8)))
        XCTAssertEqual(odd.finishAt, "", "only a web address goes in a QR code")
    }

    func testCapabilitiesSayItsWaiting() throws {
        let ok = #""server":"WittyMediaServer","apiVersions":[1],"apiRevision":20"#
        let waiting = try caps("{\(ok),\"setupState\":\"post-update\",\"setupRequired\":true,\"setupURL\":\"http://192.168.1.20:9797/setup\",\"serverName\":\"Riverside Media\"}")
        XCTAssertEqual(PostUpdate.from(waiting), PostUpdate(server: "Riverside Media", finishAt: "http://192.168.1.20:9797/setup/update"))
        XCTAssertFalse(PostUpdate.isOver(waiting))
        XCTAssertNil(WittyClient.judge(waiting, appVersion: "0.7.0"), "the app connects, and waits on its own page")
        let firstRun = try caps("{\(ok),\"setupState\":\"first-run\",\"setupRequired\":true}")
        XCTAssertEqual(WittyClient.judge(firstRun, appVersion: "0.7.0"), "not-set-up")
        XCTAssertNil(PostUpdate.from(firstRun))
        let done = try caps("{\(ok),\"setupState\":\"done\"}")
        XCTAssertTrue(PostUpdate.isOver(done))
        XCTAssertEqual(PostUpdate.from(try caps("{\(ok),\"setupState\":\"post-update\",\"setupURL\":\"http://nas:9797/\"}"))?.finishAt, "http://nas:9797/setup/update")
    }

    func testTheWords() {
        let wait = PostUpdate(server: "Riverside Media", finishAt: "https://media.example/setup/update")
        let english = wait.words { _ in nil }
        XCTAssertEqual(english.title, "Riverside Media was just updated")
        XCTAssertEqual(english.check, "Check again")
        XCTAssertEqual(english.other, "Choose another server")
        XCTAssertEqual(english.finishAtSpoken, "Finish setup at media.example/setup/update")
        // The shared strings win once they're there; a key that comes back as itself counts as missing.
        let shared = wait.words { $0 == "postUpdateTitle" ? "{name} wurde aktualisiert" : $0 }
        XCTAssertEqual(shared.title, "Riverside Media wurde aktualisiert")
        XCTAssertEqual(shared.check, "Check again")
        XCTAssertEqual(PostUpdate(server: "", finishAt: "").words { _ in nil }.title, "Your server was just updated")
    }
}
