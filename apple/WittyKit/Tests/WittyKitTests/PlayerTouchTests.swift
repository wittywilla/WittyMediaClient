// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

final class PlayerTouchTests: XCTestCase {
    func testATapShowsOrHidesTheControlsAndNeverPauses() {
        XCTAssertEqual(PlayerTap.action(double: false, x: 200, width: 400, controlsShown: false, panelOpen: false), .show)
        XCTAssertEqual(PlayerTap.action(double: false, x: 200, width: 400, controlsShown: true, panelOpen: false), .hide)
        XCTAssertEqual(PlayerTap.action(double: false, x: 10, width: 400, controlsShown: false, panelOpen: false), .show, "a single tap at the side too")
    }

    func testADoubleTapAtASideSeeks() {
        XCTAssertEqual(PlayerTap.action(double: true, x: 50, width: 900, controlsShown: true, panelOpen: false), .seek(-10))
        XCTAssertEqual(PlayerTap.action(double: true, x: 850, width: 900, controlsShown: false, panelOpen: false), .seek(10))
        XCTAssertEqual(PlayerTap.action(double: true, x: 450, width: 900, controlsShown: false, panelOpen: false), .show)
        XCTAssertEqual(PlayerTap.action(double: true, x: 450, width: 0, controlsShown: true, panelOpen: false), .hide, "no size yet: a plain tap, no seek")
    }

    func testAPanelClosesFirst() {
        XCTAssertEqual(PlayerTap.action(double: true, x: 850, width: 900, controlsShown: true, panelOpen: true), .closePanel)
        XCTAssertEqual(PlayerTap.action(double: false, x: 450, width: 900, controlsShown: true, panelOpen: true), .closePanel)
    }

    func testAfterACall() {
        XCTAssertTrue(InterruptionRule.resumes(playingAtBegin: true, shouldResume: true, onScreen: true, pictureInPicture: false))
        XCTAssertFalse(InterruptionRule.resumes(playingAtBegin: false, shouldResume: true, onScreen: true, pictureInPicture: false), "it was paused")
        XCTAssertFalse(InterruptionRule.resumes(playingAtBegin: true, shouldResume: false, onScreen: true, pictureInPicture: false))
        XCTAssertFalse(InterruptionRule.resumes(playingAtBegin: true, shouldResume: true, onScreen: false, pictureInPicture: false), "no sound behind the lock screen")
        XCTAssertTrue(InterruptionRule.resumes(playingAtBegin: true, shouldResume: true, onScreen: false, pictureInPicture: true))
    }
}
