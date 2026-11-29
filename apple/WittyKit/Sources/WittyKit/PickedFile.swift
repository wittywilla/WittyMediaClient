// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// A file the person picked (a logo, a theme): its size is looked at before any of it is read, so a 200 MB picture is
/// refused at once instead of being read into memory and decoded first.
public enum PickedFile {
    /// What the server reads of a theme ZIP (WittyMediaServer `api_themes.go`); a bigger one can't be imported.
    public static let maxThemeBytes = 26 << 20

    public enum Problem: Error, Equatable {
        case unreadable
        case tooBig(limit: Int)
    }

    /// The file's size on disk, or nil if it can't be told.
    public static func size(_ url: URL) -> Int? {
        ((try? FileManager.default.attributesOfItem(atPath: url.path))?[.size] as? NSNumber)?.intValue
    }

    /// The file's bytes, if it is no bigger than `limit`. Where the size can't be told first, at most one byte more than
    /// the limit is read, so it still can't fill the memory.
    public static func read(_ url: URL, upTo limit: Int) throws -> Data {
        if let size = size(url), size > limit { throw Problem.tooBig(limit: limit) }
        guard let handle = try? FileHandle(forReadingFrom: url) else { throw Problem.unreadable }
        defer { try? handle.close() }
        let data = handle.readData(ofLength: limit + 1)
        guard data.count <= limit else { throw Problem.tooBig(limit: limit) }
        return data
    }
}
