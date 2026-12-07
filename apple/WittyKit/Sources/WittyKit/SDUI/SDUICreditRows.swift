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
}
