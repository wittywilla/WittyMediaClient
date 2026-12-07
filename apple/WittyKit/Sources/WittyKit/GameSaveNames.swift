// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// Named saves in the game menu, as every client draws them (the pause-menu contract): a save's title is its name
/// or the slot's own; the Save screen's Name field starts as the date and time now; picking a slot that has a save
/// asks before replacing it. Names are cleaned the way WittyPlay cleans them, so what is sent is what is kept.
public enum GameSaveNames {
    /// WittyPlay refuses a longer name. Counted as the server counts, in Unicode code points.
    public static let maxLength = 80

    /// Trimmed, without control characters (a line break or tab included), and at most `maxLength` long,
    /// never cut through the middle of a character.
    public static func clean(_ raw: String) -> String {
        let kept = String(String.UnicodeScalarView(raw.unicodeScalars.filter { !CharacterSet.controlCharacters.contains($0) }))
        return limit(kept.trimmingCharacters(in: .whitespacesAndNewlines))
    }

    /// At most `maxLength` code points, whole characters only: what the Name field lets be typed.
    public static func limit(_ text: String) -> String {
        guard text.unicodeScalars.count > maxLength else { return text }
        var out = ""
        var count = 0
        for character in text {
            let n = character.unicodeScalars.count
            if count + n > maxLength { break }
            out.append(character)
            count += n
        }
        return out
    }

    /// What goes in a save action's `name`: the cleaned name, or nil (left out) when nothing is left of it.
    public static func sendable(_ raw: String?) -> String? {
        guard let raw else { return nil }
        let name = clean(raw)
        return name.isEmpty ? nil : name
    }

    /// A save's title: its name, or the slot's own ("Slot 3", "Automatic save") without one.
    public static func title(name: String?, slot: Int) -> String {
        sendable(name) ?? GameWords.slotName(slot)
    }

    /// The Name field's first words: the date and time now in the device's language (medium date, short time).
    public static func defaultName(now: Date = Date(), locale: Locale = .current, timeZone: TimeZone = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = timeZone
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        return limit(formatter.string(from: now))
    }

    /// Whether picking this slot on the Save screen asks first: only over a save, and only while the person's
    /// "ask before replacing" setting (`states.confirm`, on by default) is on.
    public static func asksBeforeReplacing(_ existing: GameSave?, confirms: Bool) -> Bool {
        existing != nil && confirms
    }

    /// "Replace “Before the boss”?", or "Replace “Slot 3”?".
    public static func replaceQuestion(_ save: GameSave) -> String {
        "Replace \u{201C}\(save.title)\u{201D}?"
    }

    /// "It was saved 5 minutes ago."
    public static func replaceDetail(_ save: GameSave, now: Date = Date()) -> String {
        "It was saved \(GameWords.ago(save.updatedAt, now: now))."
    }

    /// The JSON body of a rename, `PATCH /games/{id}/saves/{slot}`: the cleaned name; an empty one clears it.
    public static func renameBody(_ raw: String) -> Data {
        (try? JSONEncoder().encode(["name": clean(raw)])) ?? Data("{\"name\":\"\"}".utf8)
    }
}

/// Leaving a game from its menu: "Save and quit" keeps where the person is; "Quit without saving" does not, and always
/// asks first. Someone who joined another person's game only leaves it: neither is theirs to choose.
public enum GameQuitWords {
    public static let quitTitle = "Quit without saving"
    public static let quitSubtitle = "Unsaved progress is lost"
    public static let confirmTitle = "Quit without saving?"
    public static let confirmText = "Everything since your last save is lost. The game's own saves are kept."
    public static let resumeSubtitle = "Back to the game"

    /// Whether the menu offers Quit without saving.
    public static func offersQuitWithoutSaving(isSeat: Bool) -> Bool { !isSeat }
}

/// A game-menu tile: icon and title at the top, then one subtitle line that is always there, blank when the tile has
/// none, so every tile is the same height with its icon and title in the same place.
public enum GameMenuTile {
    /// The subtitle line's text: a space holds the line when there is nothing to say.
    public static func subtitleLine(_ subtitle: String) -> String { subtitle.isEmpty ? " " : subtitle }

    /// Whether the line is read out: the blank one is hidden from VoiceOver.
    public static func speaksSubtitle(_ subtitle: String) -> Bool { !subtitle.isEmpty }
}
