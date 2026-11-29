// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import Foundation

/// What a tap on the picture does on a phone or tablet, as in streaming apps: one tap shows the controls, or hides them
/// when they're showing; a quick second tap on the left or right third goes back or on 10 seconds. Pausing is the
/// play button's job, never the picture's. With a panel open, a tap closes it.
public enum PlayerTap {
    public enum Action: Equatable, Sendable {
        case show, hide, closePanel
        case seek(Double)
    }

    public static let seekSec = 10.0
    /// Two taps this close together are a double tap.
    public static let doubleWithinSec = 0.3

    /// `x` is where the tap was across the picture, which is `width` wide; `double` is a second tap straight after one.
    public static func action(double: Bool, x: Double, width: Double, controlsShown: Bool, panelOpen: Bool) -> Action {
        if panelOpen { return .closePanel }
        if double, width > 0 {
            if x < width / 3 { return .seek(-seekSec) }
            if x > width * 2 / 3 { return .seek(seekSec) }
            // A double tap in the middle is two taps: shown, then hidden. It leaves them showing.
            return .show
        }
        return controlsShown ? .hide : .show
    }
}

/// After a phone call or an alarm: whether the video plays on. Only if it was playing when the call came, the system
/// says it may, and the app is on screen (or the video is floating in picture in picture). Never sound behind the lock
/// screen, and never a film the person had paused.
public enum InterruptionRule {
    public static func resumes(playingAtBegin: Bool, shouldResume: Bool, onScreen: Bool, pictureInPicture: Bool) -> Bool {
        playingAtBegin && shouldResume && (onScreen || pictureInPicture)
    }
}
