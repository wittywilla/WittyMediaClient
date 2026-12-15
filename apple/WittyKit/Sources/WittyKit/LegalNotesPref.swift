// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// Whether the short legal notices are spelled out, or folded to one small "Legal notice" button that opens them again,
/// as the server's page has it (web/src/ui/legalNotesPref.ts) and the Android app's LegalNotesPref.kt: a person's own
/// choice, spelled out by default, kept in /me/ui as "legalNotes" so it follows them to every app and device. Folded is
/// `false`; spelled out is no choice at all, so the key goes. Folded, the notices are a press away, and in Legal in full.
public enum LegalNotesPref {
    public static let key = "legalNotes"

    private static func whole(_ ui: Data) -> [String: Any] {
        (try? JSONSerialization.jsonObject(with: ui) as? [String: Any]) ?? [:]
    }

    /// Only a JSON true or false counts: JSONDecoder reads a Bool from those alone on every platform, where
    /// JSONSerialization's NSNumber would take 0 for false (and CFBoolean isn't there on Linux).
    private struct Stored: Decodable {
        let legalNotes: Bool?
        private enum Keys: String, CodingKey { case legalNotes }
        init(from decoder: Decoder) throws {
            legalNotes = try? decoder.container(keyedBy: Keys.self).decode(Bool.self, forKey: .legalNotes)
        }
    }

    /// Spelled out unless the account says false.
    public static func shown(_ ui: Data) -> Bool {
        (try? JSONDecoder().decode(Stored.self, from: ui))?.legalNotes ?? true
    }

    /// The whole of /me/ui with the choice made, everything else kept as it was.
    public static func withShown(_ ui: Data, _ on: Bool) -> Data {
        var all = whole(ui)
        if on { all.removeValue(forKey: key) } else { all[key] = false }
        return (try? JSONSerialization.data(withJSONObject: all, options: [.sortedKeys])) ?? Data("{}".utf8)
    }
}
