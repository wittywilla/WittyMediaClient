// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

// The channel's logo over the picture, the way a broadcaster's sits in a corner (a "bug"), as the server's page has it
// (web/src/pages/tv/logoBug.ts; docs/CLIENT-API.md, Logo over the picture) and the Android app's LogoBug.kt. The server
// says where it goes and which stretches of the schedule it shows over; the player follows the moment its own picture
// is at, so the logo leaves for the commercials even behind live or started over.

/// `tune`'s `bug`. corner: top-left, top-right, bottom-left or bottom-right; opacity in percent; size the logo's height
/// as a percent of the picture's. always: up whenever no commercial or bumper plays, and `over` isn't used.
public struct LogoBug: Decodable, Equatable {
    public let on: Bool
    public let corner: String
    public let opacity: Int
    public let size: Int
    public let over: [String]
    public let always: Bool

    public init(on: Bool, corner: String = "bottom-right", opacity: Int = 60, size: Int = 8, over: [String] = [], always: Bool = false) {
        self.on = on
        self.corner = corner
        self.opacity = opacity
        self.size = size
        self.over = over
        self.always = always
    }

    private enum CodingKeys: String, CodingKey { case on, corner, opacity, size, over, always }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        on = try c.decodeIfPresent(Bool.self, forKey: .on) ?? false
        corner = try c.decodeIfPresent(String.self, forKey: .corner) ?? "bottom-right"
        opacity = try c.decodeIfPresent(Int.self, forKey: .opacity) ?? 60
        size = try c.decodeIfPresent(Int.self, forKey: .size) ?? 8
        over = try c.decodeIfPresent([String].self, forKey: .over) ?? []
        always = try c.decodeIfPresent(Bool.self, forKey: .always) ?? false
    }
}

/// One stretch of the schedule, Unix seconds: `programme`, `commercial`, `bumper` or `slate`.
public struct ScreenPart: Decodable, Equatable {
    public let start: Int64
    public let end: Int64
    public let screen: String
    public init(start: Int64, end: Int64, screen: String) { self.start = start; self.end = end; self.screen = screen }
}

public enum LogoBugRules {
    /// The stretch of the schedule at moment t, or nil outside them all.
    public static func screenAt(_ parts: [ScreenPart]?, _ t: Double?) -> String? {
        guard let parts, let t else { return nil }
        return parts.first { t >= Double($0.start) && t < Double($0.end) }?.screen
    }

    /// What is on when the stretches don't reach t: what the tune answer says is playing.
    public static func screenOf(_ p: GuideProgramme?) -> String? {
        guard let kind = p?.kind, !kind.isEmpty else { return nil }
        if kind == "slate" { return "slate" }
        if kind != "filler" { return "programme" }
        return p?.role == "ad" || p?.role == "pad" ? "commercial" : "bumper"
    }

    /// Whether the logo shows over a stretch; nil is not knowing what's on, which only "always" shows over.
    public static func over(_ bug: LogoBug?, _ screen: String?) -> Bool {
        guard let bug, bug.on else { return false }
        if bug.always { return screen != "commercial" && screen != "bumper" }
        guard let screen else { return false }
        return bug.over.contains(screen)
    }

    /// Whether the logo shows at moment t.
    public static func shows(_ bug: LogoBug?, _ parts: [ScreenPart]?, _ t: Double?, fallback: GuideProgramme? = nil) -> Bool {
        over(bug, screenAt(parts, t) ?? screenOf(fallback))
    }
}
