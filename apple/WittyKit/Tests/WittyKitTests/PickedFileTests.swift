// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

final class PickedFileTests: XCTestCase {
    private func file(_ bytes: Int) throws -> URL {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("picked-\(UUID().uuidString).bin")
        try Data(repeating: 7, count: bytes).write(to: url)
        addTeardownBlock { try? FileManager.default.removeItem(at: url) }
        return url
    }

    func testASmallFileIsRead() throws {
        let url = try file(100)
        XCTAssertEqual(PickedFile.size(url), 100)
        XCTAssertEqual(try PickedFile.read(url, upTo: 100).count, 100)
    }

    func testABigFileIsRefusedBeforeItIsRead() throws {
        let url = try file(101)
        XCTAssertThrowsError(try PickedFile.read(url, upTo: 100)) { XCTAssertEqual($0 as? PickedFile.Problem, .tooBig(limit: 100)) }
    }

    func testAMissingFileIsUnreadable() {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("picked-none-\(UUID().uuidString)")
        XCTAssertNil(PickedFile.size(url))
        XCTAssertThrowsError(try PickedFile.read(url, upTo: 100)) { XCTAssertEqual($0 as? PickedFile.Problem, .unreadable) }
    }

    func testTheThemeLimitIsTheServers() {
        XCTAssertEqual(PickedFile.maxThemeBytes, 26 * 1024 * 1024)
    }
}
