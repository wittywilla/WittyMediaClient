// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

/// The scrim behind words over a picture: the same stops as Android's ui/HeroScrim.kt.
final class HeroScrimTests: XCTestCase {
    private func pairs(_ stops: [HeroFade.Stop]) -> [[Double]] { stops.map { [($0.location * 100).rounded() / 100, ($0.alpha * 100).rounded() / 100] } }

    func testWordsAtTheFootSitOnTheThemesStrength() {
        XCTAssertEqual(pairs(HeroScrim.foot(strength: 0.72)), [[0.18, 0], [0.44, 0.72], [0.66, 0.94], [1, 1]])
        XCTAssertEqual(pairs(HeroScrim.foot(strength: 0.97)), [[0.18, 0], [0.44, 0.97], [0.66, 0.97], [1, 1]], "never weaker past the words")
        XCTAssertEqual(pairs(HeroScrim.foot(strength: 0.72, wordsFrom: 0.1)), [[0, 0], [0.1, 0.72], [0.32, 0.94], [1, 1]])
    }

    func testWordsAtTheSideKeepAStrongerShadeAsItWas() {
        XCTAssertEqual(pairs(HeroScrim.side(strength: 0.72)), [[0, 1], [0.35, 0.72], [0.75, 0]])
        XCTAssertEqual(pairs(HeroScrim.side(strength: 0.72, wordsTo: 0.45, clearAt: 1, least: 0.8, beyond: 0.1)), [[0, 1], [0.45, 0.8], [1, 0.1]])
    }

    func testAStrengthOutsideNoughtToOneIsTheStandardOne() {
        XCTAssertEqual(HeroScrim.strength(nil), 0.72)
        XCTAssertEqual(HeroScrim.strength(1.4), 0.72)
        XCTAssertEqual(HeroScrim.strength(-0.1), 0.72)
        XCTAssertEqual(HeroScrim.strength(.nan), 0.72)
        XCTAssertEqual(HeroScrim.strength(0.8), 0.8)
    }

    /// The audit's colours (WittyMediaServer #438) are read from a theme's tokens, with the web's fallbacks.
    func testTheAuditsColoursAreRead() throws {
        let json = ##"{"id":"aerosunset","scheme":"light","colors":{"bg":"#fff4e8","fg":"#3b1d0e","accent":"#e0612b","focus":"#a63b12","scrim":"#3b1d0e99","on-image":"#ffffff","border-strong":"#3b1d0e33","accent-hover":"#c55526","control-line":"#b97a55"}}"##
        let theme = ThemeTranslator.translate(try JSONDecoder().decode(ThemeTokens.self, from: Data(json.utf8)))
        XCTAssertEqual(theme.focus.hex, "#a63b12")
        XCTAssertEqual(theme.scrim.hex, "#3b1d0e99")
        XCTAssertEqual(theme.onImage.hex, "#ffffff")
        XCTAssertEqual(theme.borderStrong.hex, "#3b1d0e33")
        XCTAssertEqual(theme.accentHover.hex, "#c55526")
        XCTAssertEqual(theme.control.hex, "#b97a55")
        XCTAssertEqual(theme.heroScrim, 0.72)

        let bare = ThemeTranslator.translate(ThemeTokens(id: "bare", colors: ["bg": "#000000", "fg": "#ffffff", "accent": "#ff0000"]))
        XCTAssertEqual(bare.onImage, .white)
        XCTAssertEqual(bare.borderStrong.hex, "#ffffff33")
        XCTAssertEqual(bare.accentHover.hex, "#e00000")
        XCTAssertEqual(bare.scrim.hex, "#00000099")
    }
}
