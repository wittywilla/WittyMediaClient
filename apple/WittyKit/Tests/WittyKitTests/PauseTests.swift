// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

final class PauseTests: XCTestCase {
    func testWaitsAreHeldToADay() {
        XCTAssertEqual(Pause.nanoseconds(1.5), 1_500_000_000)
        XCTAssertEqual(Pause.nanoseconds(3), 3_000_000_000)
        XCTAssertEqual(Pause.nanoseconds(Int64(2)), 2_000_000_000)
        XCTAssertEqual(Pause.nanoseconds(-4.0), 0)
        XCTAssertEqual(Pause.nanoseconds(-4), 0)
        XCTAssertEqual(Pause.nanoseconds(Double.nan), 0)
        XCTAssertEqual(Pause.nanoseconds(Double.infinity), 0)
        // What used to stop the app: a server's milliseconds taken for seconds, or nonsense.
        XCTAssertEqual(Pause.nanoseconds(1.7e12), 86_400_000_000_000)
        XCTAssertEqual(Pause.nanoseconds(1e300), 86_400_000_000_000)
        XCTAssertEqual(Pause.nanoseconds(Int.max), 86_400_000_000_000)
        XCTAssertEqual(Pause.nanoseconds(Int64(1_700_000_000_000) + 2), 86_400_000_000_000)
        XCTAssertEqual(Pause.nanoseconds(5000, upTo: 3600), 3_600_000_000_000)
    }

    func testWholeNumbersNeverOverflow() {
        XCTAssertEqual(Pause.whole(12.9), 12)
        XCTAssertEqual(Pause.whole(-3.2), -3)
        XCTAssertEqual(Pause.whole(1e19), Int.max)
        XCTAssertEqual(Pause.whole(-1e300), Int.min)
        XCTAssertNil(Pause.whole(.nan))
        XCTAssertEqual(Pause.whole64(1e19), Int64.max)
        XCTAssertEqual(ListeningRules.clock(1e300), ListeningRules.clock(Double(Int.max)))
        XCTAssertEqual(ListeningRules.clock(.infinity), "0:00")
    }

    func testATitlesHugeNumberIsReadNotFatal() throws {
        struct Holder: Decodable {
            let value: Int64?
            enum CodingKeys: String, CodingKey { case value }
            init(from decoder: Decoder) throws {
                value = TitleDecoding.whole(try decoder.container(keyedBy: CodingKeys.self), .value)
            }
        }
        XCTAssertEqual(try JSONDecoder().decode(Holder.self, from: Data(#"{"value":1e19}"#.utf8)).value, Int64.max)
        XCTAssertEqual(try JSONDecoder().decode(Holder.self, from: Data(#"{"value":42.7}"#.utf8)).value, 42)
    }
}
