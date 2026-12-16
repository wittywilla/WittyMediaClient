// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// The rows a Credits section is drawn as (the server's docs/SDUI.md, Cast and crew), the same on every client: one
/// row of person cards for each part that has people (the cast, the guest stars, then each crew department), in the
/// order the section's groups give, a part no group names after them. Every row has a heading but a cast with nothing
/// else under "Cast and crew"; the first row ends with Show all when the server has more.
public enum SDUICreditRows {
    public struct Row: Equatable, Identifiable, Sendable {
        public let id: String
        public let label: String
        public let heading: Bool
        public let showAll: Bool

        public init(id: String, label: String, heading: Bool, showAll: Bool) {
            self.id = id
            self.label = label
            self.heading = heading
            self.showAll = showAll
        }
    }

    /// `groups` are the section's props.groups as (id, label); `cards` each person card's group, in order.
    public static func plan(groups: [(id: String, label: String)], cards: [String], hasMore: Bool) -> [Row] {
        let having = Set(cards)
        var seen = Set<String>()
        let order = (groups.map(\.id) + cards).filter { having.contains($0) && seen.insert($0).inserted }
        return order.enumerated().map { i, id in
            let named = groups.first { $0.id == id }?.label ?? ""
            let label = named.isEmpty ? id.prefix(1).uppercased() + id.dropFirst() : named
            return Row(id: id, label: label, heading: id != "cast" || order.count > 1, showAll: hasMore && i == 0)
        }
    }

    /// A Credits section with more people than this has a box to find someone in it.
    public static let findFrom = 24

    /// Which parts share a line, the same rule on every client: parts in order; a part joins the line it follows when
    /// its cards fit beside what is already there, `separator` points between them; otherwise it starts the next line.
    /// A part wider than the line is a line of its own and scrolls sideways. `cards` counts each part's cards (Show all
    /// included); `width` is the room for a line, `card` a card's width and `gap` the space between cards. No width
    /// yet: a line for each part.
    public static func lines(parts: [(id: String, cards: Int)], width: Double, card: Double, gap: Double, separator: Double) -> [[String]] {
        var lines: [[String]] = []
        var used = 0.0
        for part in parts where part.cards > 0 {
            let own = min(width, Double(part.cards) * card + Double(part.cards - 1) * gap)
            if !lines.isEmpty, used > 0, width > 0, used + separator + own <= width {
                lines[lines.count - 1].append(part.id)
                used += separator + own
            } else {
                lines.append([part.id])
                used = own
            }
        }
        return lines
    }

    /// Whether a person is found by what was typed in the find box: their name or their part or job holds every word
    /// typed, in any order, any case, accents ignored ("Noël" is found by "noel").
    public static func matches(name: String, part: String, query: String) -> Bool {
        let fold: (String) -> String = { $0.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: nil) }
        let words = fold(query).split(whereSeparator: \.isWhitespace)
        if words.isEmpty { return true }
        let hay = fold(name + " " + part)
        return words.allSatisfy { hay.contains($0) }
    }
}
