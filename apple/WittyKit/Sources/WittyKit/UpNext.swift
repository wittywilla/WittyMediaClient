// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

// "Coming up next" on a library channel, as the server's page has it (web/src/pages/tv/upNext.ts) and the Android app's
// UpNext.kt: the server says when the "Up next" strip shows over the programme on now, and for how long, and when its
// end credits play; the player shows the strip while the picture is at one of those moments of the schedule, and over
// the credits, where the channel squeezes them, shrinks the picture into a box with the next programme around it.
// Times are the schedule's, in Unix seconds, from the stream's program date-times.

/// What `tune` and `startover` carry as `upNext`.
public struct UpNextPlan: Decodable, Equatable {
    public let at: [Int64]
    public let sec: Int64
    /// The next programme's clear logo and its poster, where the library has them.
    public let logo: String?
    public let poster: String?
    /// When the programme's end credits play, where they are known; squeeze: shrink the picture into a box over them.
    public let credits: Span?
    public let squeeze: Bool

    public init(at: [Int64], sec: Int64, logo: String? = nil, poster: String? = nil, credits: Span? = nil, squeeze: Bool = false) {
        self.at = at
        self.sec = sec
        self.logo = logo
        self.poster = poster
        self.credits = credits
        self.squeeze = squeeze
    }

    private enum CodingKeys: String, CodingKey { case at, sec, logo, poster, credits, squeeze }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        at = try c.decodeIfPresent([Int64].self, forKey: .at) ?? []
        sec = try c.decodeIfPresent(Int64.self, forKey: .sec) ?? 0
        logo = try c.decodeIfPresent(String.self, forKey: .logo)
        poster = try c.decodeIfPresent(String.self, forKey: .poster)
        credits = try c.decodeIfPresent(Span.self, forKey: .credits)
        squeeze = try c.decodeIfPresent(Bool.self, forKey: .squeeze) ?? false
    }
}

public enum UpNextRules {
    /// The squeeze ends a moment before the credits do, so the picture is back to full size for what follows.
    public static let squeezeReturn = 1.5

    /// The moment the strip went up, if the picture at t is within one of its showings.
    public static func at(_ plan: UpNextPlan?, _ t: Double?) -> Int64? {
        guard let plan, let t, plan.sec > 0 else { return nil }
        return plan.at.first { t >= Double($0) && t < Double($0 + plan.sec) }
    }

    public enum ArtKind: Equatable { case logo, poster, title }

    public struct Art: Equatable {
        public let kind: ArtKind
        public let src: String
        public init(kind: ArtKind, src: String) { self.kind = kind; self.src = src }
    }

    /// The art the strip shows: the next programme's clear logo, else its poster, else its title in words.
    public static func art(_ plan: UpNextPlan) -> Art {
        if let logo = plan.logo, !logo.isEmpty { return Art(kind: .logo, src: logo) }
        if let poster = plan.poster, !poster.isEmpty { return Art(kind: .poster, src: poster) }
        return Art(kind: .title, src: "")
    }

    /// Whether the picture at t is in the programme's end credits and the channel squeezes them into a box.
    public static func squeezing(_ plan: UpNextPlan?, _ t: Double?) -> Bool {
        guard let plan, plan.squeeze, let c = plan.credits, let t else { return false }
        return t >= Double(c.start) && t < Double(c.end) - squeezeReturn
    }

    public enum Overlay: Equatable {
        case none
        /// The strip, by the moment it went up, so each showing comes in afresh.
        case strip(Int64)
        case squeeze
    }

    /// What goes over the picture now, as TvPlayer.tsx decides it: only over a picture that plays, never over the mini
    /// guide, and the strip never over the channel's own banner or the Dock, nor while the credits are squeezed. Both
    /// need a next programme to name.
    public static func overlay(_ plan: UpNextPlan?, _ t: Double?, hasNext: Bool, picture: Bool, banner: Bool, menu: Bool) -> Overlay {
        guard picture, !menu, hasNext, let plan else { return .none }
        if squeezing(plan, t) { return .squeeze }
        if banner { return .none }
        return at(plan, t).map { .strip($0) } ?? .none
    }
}
