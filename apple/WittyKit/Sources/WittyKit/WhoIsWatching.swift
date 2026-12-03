// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// Who's watching? on a TV, as Android TV draws it (ui/ConnectScreens.kt, WhoStep; ui/SignInKit.kt, TvWhoPage): one
/// centred column whose faces get smaller above four people, and whose focus starts on the profile last chosen on
/// that server.
public enum WhoIsWatching {
    /// A face's size on a TV: smaller with more than four people, so two centred rows and the buttons under them fit.
    public static func tvFaceSize(people: Int) -> Double { people > 4 ? 150 : 200 }

    /// Where the last choice on a server is kept on this device: by the server's id, else its address (Android's key).
    public static func lastKey(serverId: String, base: String) -> String { "last." + (serverId.isEmpty ? base : serverId) }

    /// The face that takes focus first: the one last chosen there, else the first.
    public static func start(_ ids: [Int64], last: Int64?) -> Int {
        guard let last, let at = ids.firstIndex(of: last) else { return 0 }
        return at
    }

    /// The title as a TV shows it, with a typographic apostrophe.
    public static func title(_ words: String) -> String { words.replacingOccurrences(of: "'", with: "\u{2019}") }
}
