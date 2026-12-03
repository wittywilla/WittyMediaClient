// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// Words over a picture, as the server draws them (its docs/UI-PLATFORMS.md; WittyMediaServer #444): a scrim in the
/// page's own colour, at least the theme's `heroScrim` where the words are, fading out past them. A light theme gets a
/// light scrim under dark words and a dark one under light words, so they read over any picture. The picture itself
/// still fades into the page at its foot (HeroFade), so it never stops on a line. The same stops as Android's
/// ui/HeroScrim.kt; every hero and title header draws its shade from here.
public enum HeroScrim {
    /// A theme that doesn't say: the shade the apps always had.
    public static let standard = 0.72

    /// The theme's strength, kept to 0...1; anything else is the standard one.
    public static func strength(_ value: Double?) -> Double {
        guard let value, value.isFinite, value >= 0, value <= 1 else { return standard }
        return value
    }

    /// Words at the foot, starting `wordsFrom` of the way down: clear at the top, the scrim from where the words
    /// begin, and the page itself at the bottom edge. Locations run top (0) to bottom (1).
    public static func foot(strength: Double, wordsFrom: Double = 0.44) -> [HeroFade.Stop] {
        let s = Self.strength(strength)
        return [
            HeroFade.Stop(location: max(wordsFrom - 0.26, 0), alpha: 0),
            HeroFade.Stop(location: wordsFrom, alpha: s),
            HeroFade.Stop(location: min(wordsFrom + 0.22, 0.99), alpha: max(s, 0.94)),
            HeroFade.Stop(location: 1, alpha: 1),
        ]
    }

    /// Words at the leading side, across `wordsTo` of the width: solid at the edge, the scrim across the words, clear
    /// (or `beyond`) past `clearAt`. `least` keeps a shade that was already stronger than the theme asks for as it was.
    public static func side(strength: Double, wordsTo: Double = 0.35, clearAt: Double = 0.75, least: Double = 0,
                            beyond: Double = 0) -> [HeroFade.Stop] {
        let s = Self.strength(strength)
        return [
            HeroFade.Stop(location: 0, alpha: 1),
            HeroFade.Stop(location: wordsTo, alpha: max(s, least)),
            HeroFade.Stop(location: clearAt, alpha: beyond),
        ]
    }
}
