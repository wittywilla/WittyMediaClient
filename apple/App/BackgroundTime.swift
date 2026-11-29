// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
#if canImport(UIKit)
import UIKit

/// A little time from the system to finish something as the app leaves the screen, such as sending the place in a
/// film: without it the app can be suspended before the request goes out. It ends when the work is done, or when the
/// system's time runs out.
@MainActor final class BackgroundTime {
    private var task = UIBackgroundTaskIdentifier.invalid

    init(_ name: String) {
        task = UIApplication.shared.beginBackgroundTask(withName: name) { [weak self] in
            MainActor.assumeIsolated { self?.end() }
        }
    }

    func end() {
        guard task != .invalid else { return }
        UIApplication.shared.endBackgroundTask(task)
        task = .invalid
    }
}
#endif
