// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.tv.PlayPause
import com.wittywilla.wittymediaclient.tv.PlayPause.Do
import org.junit.Assert.assertEquals
import org.junit.Test

// Play/Pause on a live channel (tv/PlayPause.kt, WittyMediaClient#146).
class PlayPauseTest {
    @Test fun aLongPauseCarriesOnFromWhereItPaused() {
        // Paused at 0, a minute behind live by the time Play comes.
        assertEquals(Do.Pause, PlayPause.press(playing = true, fromStart = false, behindSec = 0.0, lastPressMs = null, nowMs = 0))
        assertEquals(Do.Resume, PlayPause.press(playing = false, fromStart = false, behindSec = 60.0, lastPressMs = 0, nowMs = 60_000))
    }

    @Test fun twiceCloseTogetherGoesLiveWhenWellBehind() {
        // Playing a minute behind: the first press pauses, the second within two seconds goes live.
        assertEquals(Do.Pause, PlayPause.press(true, false, 60.0, null, 10_000))
        assertEquals(Do.Live, PlayPause.press(false, false, 60.0, 10_000, 11_000))
        // Just resumed after a long pause, then again at once: live.
        assertEquals(Do.Live, PlayPause.press(true, false, 60.0, 60_000, 61_500))
        // Not far behind: twice is pause and play.
        assertEquals(Do.Resume, PlayPause.press(false, false, 5.0, 10_000, 10_500))
        // Too far apart: not twice.
        assertEquals(Do.Pause, PlayPause.press(true, false, 60.0, 10_000, 20_000))
    }

    @Test fun fromTheStartItOnlyPausesAndPlays() {
        assertEquals(Do.Resume, PlayPause.press(false, true, 600.0, 10_000, 10_500))
        assertEquals(Do.Pause, PlayPause.press(true, true, 600.0, 10_000, 10_500))
    }
}
