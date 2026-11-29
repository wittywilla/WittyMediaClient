// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

// Live TV's Auto quality and its tune-in fix, as the website's web/src/pages/tv/liveAuto.ts and
// web/src/player/stallGuard.ts in WittyMediaServer: the same numbers and the same rules, so a channel
// behaves alike on Apple TV and in a browser. No player here: apple/App/LiveTv.swift feeds them what
// its player saw.

/// A channel at a rate the link carries. A live stream can't be made ahead and stored, so a stream faster than
/// the link stalls every few seconds: a home server's upload, reached away from home, carries 5 to 20 Mbit/s.
/// When the viewer hasn't chosen a quality, the channel starts on a step of `ladder` (lower away from home),
/// steps down when the stream needs more than the link gives or keeps stalling, and up again, a step at a time,
/// once the link has had plenty of room for a while. The step is kept on this device, so the next channel starts
/// where the last one settled.
public enum LiveAuto {
    public struct Step: Equatable, Sendable {
        public let height: Int
        public let kbps: Int
    }

    /// 0 is no cap: the profile's own.
    public static let ladder: [Step] = [
        Step(height: 0, kbps: 0), Step(height: 1080, kbps: 6000), Step(height: 720, kbps: 3000),
        Step(height: 540, kbps: 1500), Step(height: 360, kbps: 800),
    ]
    /// Where a device reached peer to peer starts before it has learned anything: 720p at 3 Mbit/s.
    public static let peerStart = 2
    /// The stream may use this much of what the link gives; the rest is room for a burst.
    public static let share = 0.8
    /// Stalls in a window that mean the step is too high, whatever the arithmetic says.
    public static let stalls = 2
    /// Up a step only with this much room for the next one, and never sooner than `upAfterSec`.
    public static let upRoom = 2.5
    public static let upAfterSec = 90.0
    /// How often the player looks, and how far back stalls count.
    public static let lookEverySec = 3.0
    public static let stallWindowSec = 30.0

    /// What a player saw since the step last changed: the stream's own rate and what the link gave while loading it,
    /// in bits a second (0 when not known), how many pieces of the stream that is from, the stalls in the window,
    /// and how long since the step changed.
    public struct Look: Equatable, Sendable {
        public var streamBps: Double
        public var linkBps: Double
        public var samples: Int
        public var stalls: Int
        public var sinceChangeSec: Double

        public init(streamBps: Double, linkBps: Double, samples: Int, stalls: Int, sinceChangeSec: Double) {
            self.streamBps = streamBps
            self.linkBps = linkBps
            self.samples = samples
            self.stalls = stalls
            self.sinceChangeSec = sinceChangeSec
        }
    }

    public enum Say: Equatable, Sendable { case down, up, keep }

    static func clamp(_ step: Int) -> Int { max(0, min(ladder.count - 1, step)) }

    /// The choice the server reads for a step (`?quality=` or X-WMS-Quality): `h<height>-b<kbps>`, "" for no cap.
    public static func choice(_ step: Int) -> String {
        let s = ladder[clamp(step)]
        return s.kbps > 0 ? "h\(s.height)-b\(s.kbps)" : ""
    }

    /// The step a channel starts on: the one this device settled on, or by how it reaches the server.
    public static func startStep(saved: Int?, via: String) -> Int {
        if let saved, saved >= 0, saved < ladder.count { return saved }
        return via.hasPrefix("p2p") ? peerStart : 0
    }

    /// The rates from pieces of the stream: their sizes, their length in time, and how long each took to come.
    public static func rates(bytes: [Int], durationSec: [Double], loadSec: [Double]) -> (stream: Double, link: Double) {
        let bits = Double(bytes.reduce(0, +)) * 8
        let sec = durationSec.reduce(0, +), load = loadSec.reduce(0, +)
        return (sec > 0 ? bits / sec : 0, load > 0 ? bits / load : 0)
    }

    /// What to do now: a step down (a higher number), up, or nothing.
    public static func say(step: Int, _ look: Look) -> Say {
        if look.samples < 3 { return .keep }
        let last = ladder.count - 1
        if step < last, look.stalls >= stalls || (look.linkBps > 0 && look.streamBps > share * look.linkBps) { return .down }
        if step > 0, step <= last, look.stalls == 0, look.sinceChangeSec >= upAfterSec {
            let next = ladder[step - 1]
            // Up to no cap only with a great deal of room: a 1080p channel at the profile's own rate.
            let need = Double(next.kbps > 0 ? next.kbps : 12000) * 1000 * upRoom
            if look.linkBps >= need { return .up }
        }
        return .keep
    }

    /// The step after `say`.
    public static func next(_ step: Int, _ say: Say) -> Int {
        switch say {
        case .down: return clamp(step + 1)
        case .up: return clamp(step - 1)
        case .keep: return step
        }
    }

    /// What a player's report says of a step: "720p 3000 kbit/s", or "no cap".
    public static func words(_ step: Int) -> String {
        let s = ladder[clamp(step)]
        return s.height > 0 ? "\(s.height)p \(s.kbps) kbit/s" : "no cap"
    }

    // MARK: Kept on this device

    public static let stepKey = "wms.tv.auto"
    public static let viaKey = "wms.tv.via"

    /// The step this device settled on, if any: anything else saved under its name counts as none.
    public static func savedStep(_ defaults: UserDefaults) -> Int? {
        guard let raw = defaults.object(forKey: stepKey), !(raw is String),
              let v = (raw as? Int) ?? (raw as? NSNumber)?.intValue, v >= 0, v < ladder.count else { return nil }
        return v
    }

    public static func save(step: Int, _ defaults: UserDefaults) { defaults.set(clamp(step), forKey: stepKey) }

    /// How this device last reached the server (the tune answer's `quality.via`).
    public static func lastVia(_ defaults: UserDefaults) -> String { defaults.string(forKey: viaKey) ?? "" }

    public static func note(via: String?, _ defaults: UserDefaults) {
        if let via, !via.isEmpty { defaults.set(String(via.prefix(32)), forKey: viaKey) }
    }

    /// What live TV asks for now, when the viewer hasn't chosen a quality.
    public static func choice(_ defaults: UserDefaults) -> String {
        choice(startStep(saved: savedStep(defaults), via: lastVia(defaults)))
    }

    /// A first tune on a device that has learned nothing: the server said it is reached peer to peer, so it is
    /// asked again once, at the lower step. True when that is so (the step is then saved).
    public static func retuneLower(via: String, asked: String, _ defaults: UserDefaults) -> Bool {
        guard savedStep(defaults) == nil, asked.isEmpty else { return false }
        let start = startStep(saved: nil, via: via)
        guard start != 0 else { return false }
        save(step: start, defaults)
        return true
    }
}

/// A live picture that stands still while its sound plays on: a video decoder that couldn't start, or fell
/// behind, at a tune-in or a programme join. The clock goes on with the sound, so the picture, when it comes, is
/// late. A seek to where the clock is starts both again together; the sound is silenced while the picture stands
/// still, so nobody hears a programme they can't see.
public enum StallGuard {
    /// The clock running this long with no new picture, while playing, is a stall.
    public static let stallSec = 1.0
    /// A stream gets this many seeks to put it right; after that it is left as it is.
    public static let maxFixes = 3
    /// How often a player looks.
    public static let lookEverySec = 0.25

    public struct Sample: Equatable, Sendable {
        /// The player's clock, in seconds.
        public var t: Double
        /// Pictures shown so far (any count that goes up with each new one).
        public var frames: Int
        public var paused: Bool
        /// Whether it has something to play.
        public var ready: Bool

        public init(t: Double, frames: Int, paused: Bool, ready: Bool) {
            self.t = t
            self.frames = frames
            self.paused = paused
            self.ready = ready
        }
    }

    public struct State: Equatable, Sendable {
        public var since: Double?
        public var fixes: Int
        public var silenced: Bool

        public init(since: Double? = nil, fixes: Int = 0, silenced: Bool = false) {
            self.since = since
            self.fixes = fixes
            self.silenced = silenced
        }
    }

    public enum Step: Equatable, Sendable { case none, silence, seek, restore }

    /// One look: the sample now and the one before. It says what to do, and the state to keep.
    public static func step(_ prev: Sample?, _ now: Sample, _ st: State) -> (step: Step, state: State) {
        // A new picture: whatever stood still is over.
        if let prev, now.frames > prev.frames {
            return (st.silenced ? .restore : .none, State(since: nil, fixes: st.fixes, silenced: false))
        }
        // Paused, waiting for data, or the clock not moving: nothing playing to stand still.
        guard let prev, !now.paused, now.ready, now.t > prev.t else {
            return (.none, State(since: nil, fixes: st.fixes, silenced: st.silenced))
        }
        let since = st.since ?? prev.t
        if now.t - since < stallSec { return (.none, State(since: since, fixes: st.fixes, silenced: st.silenced)) }
        if !st.silenced { return (.silence, State(since: since, fixes: st.fixes, silenced: true)) }
        if st.fixes >= maxFixes { return (.none, State(since: since, fixes: st.fixes, silenced: true)) }
        // Seek, and give the seek a moment of its own before looking again.
        return (.seek, State(since: now.t, fixes: st.fixes + 1, silenced: true))
    }
}
