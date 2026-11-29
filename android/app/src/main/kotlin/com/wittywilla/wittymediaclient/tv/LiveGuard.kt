// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.tv

// A live picture that stands still while its sound plays on, the same rules as the server's
// web/src/player/stallGuard.ts: a video decoder that couldn't start, or fell behind, at a tune-in or a programme join.
// The player's clock goes on with the sound, so the picture, when it comes, is late. A seek to where the clock is
// starts both decoders again together, from the keyframe before. The sound is silenced while the picture stands
// still, so nobody hears a programme they can't see.
//
// And at a tune-in: a picture that came well after its sound set off stays that far behind for the whole programme
// on a device whose decoder doesn't drop pictures to catch up (a phone's or a TV's hardware decoder). One seek when
// it comes lines them up; a stream gets one, so a slideshow's next still isn't chased.
object LiveGuard {
    // The clock running this long with no new picture, while playing, is a stall (a frame is 17 to 42 ms).
    const val STALL_SEC = 1.0
    // A stream gets this many seeks to put it right; after that, it is left as it is.
    const val MAX_FIXES = 3
    // A picture that came this long after its sound's clock set off came late.
    const val LATE_SEC = 0.3
    // How often the player is looked at, and how long a new stream's sound waits for its first picture at most.
    const val LOOK_EVERY_MS = 250L
    const val HOLD_SOUND_MS = 4000L

    // One look: the clock (seconds), the pictures shown so far, whether it is paused (or seeking, or not shown), and
    // whether it has anything to play.
    data class Sample(val t: Double, val frames: Long, val paused: Boolean = false, val ready: Boolean = true)

    data class State(val since: Double? = null, val fixes: Int = 0, val silenced: Boolean = false, val lined: Boolean = false)

    enum class Step { None, Silence, Seek, Restore }

    // What to do now, and the state to keep.
    fun step(prev: Sample?, now: Sample, st: State): Pair<Step, State> {
        // A new picture: whatever stood still is over.
        if (prev != null && now.frames > prev.frames) {
            // It came late, with the clock already on its way, and no seek has started the two together since: that
            // seek now. The sound, if it was silenced, comes back with the picture after it.
            if (st.since != null && !st.lined && !now.paused && now.t - st.since >= LATE_SEC) {
                return Step.Seek to State(null, st.fixes, st.silenced, lined = true)
            }
            return (if (st.silenced) Step.Restore else Step.None) to State(null, st.fixes, false, st.lined)
        }
        // Paused, waiting for data, or the clock not moving: nothing playing to stand still.
        if (prev == null || now.paused || !now.ready || now.t <= prev.t) return Step.None to st.copy(since = null)
        val since = st.since ?: prev.t
        if (now.t - since < STALL_SEC) return Step.None to st.copy(since = since)
        if (!st.silenced) return Step.Silence to st.copy(since = since, silenced = true)
        if (st.fixes >= MAX_FIXES) return Step.None to st.copy(since = since)
        // Seek, and give the seek a moment of its own before looking again. The picture that comes after it may be
        // lined up again, as the web's guard does.
        return Step.Seek to State(now.t, st.fixes + 1, true)
    }
}
