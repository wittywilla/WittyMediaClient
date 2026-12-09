// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import XCTest
@testable import WittyKit

/// The legal notices spelled out or folded, kept in /me/ui as the website keeps it (web/src/ui/legalNotesPref.ts).
final class LegalNotesPrefTests: XCTestCase {
    private func object(_ data: Data) -> NSDictionary { (try? JSONSerialization.jsonObject(with: data)) as? NSDictionary ?? [:] }

    func testSpelledOutUnlessTheAccountSaysFalse() {
        XCTAssertTrue(LegalNotesPref.shown(Data("{}".utf8)))
        XCTAssertTrue(LegalNotesPref.shown(Data()))
        XCTAssertTrue(LegalNotesPref.shown(Data(#"{"legalNotes":true}"#.utf8)))
        XCTAssertTrue(LegalNotesPref.shown(Data(#"{"legalNotes":0}"#.utf8)))
        XCTAssertTrue(LegalNotesPref.shown(Data(#"{"legalNotes":"no"}"#.utf8)))
        XCTAssertFalse(LegalNotesPref.shown(Data(#"{"legalNotes":false,"home":{}}"#.utf8)))
    }

    func testFoldingWritesFalseAndSpellingOutRemovesTheKeyKeepingTheRest() {
        let folded = LegalNotesPref.withShown(Data(#"{"home":{"order":["a"]},"tvLook":{"theme":"x"}}"#.utf8), false)
        XCTAssertEqual(object(folded), ["home": ["order": ["a"]], "tvLook": ["theme": "x"], "legalNotes": false] as NSDictionary)
        XCTAssertFalse(LegalNotesPref.shown(folded))
        let open = LegalNotesPref.withShown(folded, true)
        XCTAssertEqual(object(open), ["home": ["order": ["a"]], "tvLook": ["theme": "x"]] as NSDictionary)
        XCTAssertEqual(object(LegalNotesPref.withShown(Data("not json".utf8), false)), ["legalNotes": false] as NSDictionary)
    }
}
