// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.tv

// What Play/Pause does on a live channel (WittyMediaClient#146). One press pauses or carries on from where it paused,
// however long ago that was; two presses close together go back to live, as the banner's "Play/Pause twice for live"
// says, when the picture is well behind it. From the start of a programme, it only pauses and plays.
object PlayPause {
    enum class Do { Pause, Resume, Live }

    // Two presses this close together are one "twice".
    const val TWICE_MS = 2000L
    // Behind live by more than this, twice goes live (the banner says so from here).
    const val BEHIND_SEC = 20.0

    fun press(playing: Boolean, fromStart: Boolean, behindSec: Double, lastPressMs: Long?, nowMs: Long): Do = when {
        !fromStart && behindSec > BEHIND_SEC && lastPressMs != null && nowMs - lastPressMs in 0..TWICE_MS -> Do.Live
        playing -> Do.Pause
        else -> Do.Resume
    }
}
