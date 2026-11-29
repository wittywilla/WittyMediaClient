// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.tv.LiveGuard
import com.wittywilla.wittymediaclient.tv.LiveGuard.Sample
import com.wittywilla.wittymediaclient.tv.LiveGuard.State
import com.wittywilla.wittymediaclient.tv.LiveGuard.Step
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

// The live picture's guard (tv/LiveGuard.kt), the same cases as the server's web/src/player/stallGuard.test.mjs.
class LiveGuardTest {
    private fun s(t: Double, frames: Long, paused: Boolean = false, ready: Boolean = true) = Sample(t, frames, paused, ready)

    // Runs looks through the guard and lists what it did.
    private fun run(looks: List<Sample>, start: State = State()): List<String> {
        var st = start
        var prev: Sample? = null
        val did = mutableListOf<String>()
        for (now in looks) {
            val (step, next) = LiveGuard.step(prev, now, st)
            st = next
            if (step != Step.None) did += "${now.t}:${step.name.lowercase()}"
            prev = now
        }
        return did
    }

    private fun steps(looks: List<Sample>, start: State = State()): List<Step> {
        var st = start
        var prev: Sample? = null
        return looks.map { now ->
            val (step, next) = LiveGuard.step(prev, now, st)
            st = next
            prev = now
            step
        }
    }

    @Test fun aPictureThatKeepsComingIsLeftAlone() {
        assertEquals(emptyList<String>(), run(listOf(s(0.0, 0), s(0.25, 6), s(0.5, 12), s(0.75, 18), s(1.0, 24))))
    }

    @Test fun theClockRunningOnWithNoNewPictureSilencesTheSoundThenSeeks() {
        val did = run((0..10).map { s(it * 0.25, 10) })
        assertEquals("1.0:silence", did[0])
        assertEquals("1.25:seek", did[1])
    }

    @Test fun theSoundComesBackWithTheNextPicture() {
        // The picture after the seek came 0.25 s on: not late, so the sound simply comes back.
        assertEquals(listOf("1.0:silence", "1.25:seek", "1.5:restore"), run(listOf(s(0.0, 10), s(0.5, 10), s(1.0, 10), s(1.25, 10), s(1.5, 11))))
    }

    @Test fun pausedWaitingOrAStillClockIsNoStall() {
        assertEquals(emptyList<String>(), run(listOf(s(0.0, 10), s(1.0, 10, paused = true), s(2.0, 10, paused = true), s(3.0, 10, paused = true))))
        assertEquals(emptyList<String>(), run(listOf(s(0.0, 10), s(1.0, 10, ready = false), s(2.0, 10, ready = false))))
        assertEquals(emptyList<String>(), run(List(5) { s(5.0, 10) }))
    }

    @Test fun aStreamThatStaysStuckGetsAFewSeeksNotEndlessOnes() {
        val looks = (0..80).map { s(it * 0.25, 10) }
        assertEquals(LiveGuard.MAX_FIXES, run(looks).count { it.endsWith("seek") })
    }

    @Test fun aPictureThatComesLateAtTuneInIsLinedUpOnce() {
        // The owner's tune-in: one frame stands still for 0.75 s while the clock (the sound) runs, then pictures come.
        assertTrue(0.75 >= LiveGuard.LATE_SEC)
        val late = listOf(s(0.0, 1), s(0.25, 1), s(0.5, 1), s(0.75, 1), s(1.0, 8), s(1.25, 14), s(1.5, 20))
        assertEquals(
            listOf(Step.None, Step.None, Step.None, Step.None, Step.Seek, Step.Restore, Step.None),
            steps(late, State(silenced = true)),
        )
        // Pictures from the start: nothing is done.
        assertEquals(listOf(Step.None, Step.None, Step.None), steps(listOf(s(0.0, 1), s(0.25, 7), s(0.5, 13))))
        // Once a stream: a slideshow's next still isn't chased.
        assertEquals(listOf(Step.None, Step.None, Step.None), steps(listOf(s(10.0, 50), s(10.5, 50), s(11.0, 51)), State(lined = true)))
    }
}
