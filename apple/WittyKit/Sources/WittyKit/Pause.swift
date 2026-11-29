// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// Waits and whole numbers made from numbers a server, the network or saved settings sent. `UInt64(x) * 1_000_000_000`
/// and `Int(x)` stop the app outright on a number too big for them (or not a number at all), so every such value
/// comes through here first.
public enum Pause {
    /// The longest any wait in the app is: a day. Anything longer is a number nobody meant.
    public static let longestSec = 86_400.0

    /// Seconds as `Task.sleep` takes them: never below 0 or above `upTo`, and 0 for something that isn't a number.
    public static func nanoseconds<T: BinaryFloatingPoint>(_ seconds: T, upTo: Double = longestSec) -> UInt64 {
        let s = Double(seconds)
        guard s.isFinite, s > 0 else { return 0 }
        return UInt64(min(s, max(0, upTo)) * 1_000_000_000)
    }

    public static func nanoseconds<T: BinaryInteger>(_ seconds: T, upTo: Double = longestSec) -> UInt64 {
        guard seconds > 0 else { return 0 }
        // Compared before it's made a Double, so a huge whole number can't come out as something else.
        let limit = UInt64(max(0, min(upTo, longestSec * 365)))
        let s = UInt64(clamping: seconds)
        return min(s, limit) * 1_000_000_000
    }

    /// A number as a whole one, held to what an `Int` can be; nil for something that isn't a number.
    public static func whole(_ number: Double) -> Int? {
        guard number.isFinite else { return nil }
        if number >= 9.2e18 { return Int.max }
        if number <= -9.2e18 { return Int.min }
        return Int(number)
    }

    public static func whole64(_ number: Double) -> Int64? {
        guard number.isFinite else { return nil }
        if number >= 9.2e18 { return Int64.max }
        if number <= -9.2e18 { return Int64.min }
        return Int64(number)
    }
}
