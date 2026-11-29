// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.LiveAuto
import com.wittywilla.wittymediaclient.net.LiveAuto.Frag
import com.wittywilla.wittymediaclient.net.LiveAuto.LADDER
import com.wittywilla.wittymediaclient.net.LiveAuto.Limits
import com.wittywilla.wittymediaclient.net.LiveAuto.Look
import com.wittywilla.wittymediaclient.net.LiveAuto.PEER_START
import com.wittywilla.wittymediaclient.net.LiveAuto.UP_AFTER_SEC
import com.wittywilla.wittymediaclient.net.LiveAuto.autoStep
import com.wittywilla.wittymediaclient.net.LiveAuto.autoWhy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// Live TV's Auto quality (net/LiveAuto.kt), the same cases as the server's web/src/pages/tv/liveAuto.test.mjs: fed with
// fragments as a 5 Mbit/s peer-to-peer link gave them (2-second segments of 1.2 to 1.6 MB, each taking about 2.2 s).
class LiveAutoTest {
    private fun frag(mb: Double, sec: Double, loadMs: Long) = Frag((mb * 1024 * 1024).toLong(), sec, loadMs)
    private val last = LADDER.size - 1

    @Test fun aStepIsTheChoiceTheServerReads() {
        assertEquals("", LiveAuto.stepChoice(0))
        assertEquals("h720-b3000", LiveAuto.stepChoice(PEER_START))
        assertEquals("h360-b800", LiveAuto.stepChoice(99))
        assertEquals("", LiveAuto.stepChoice(-3))
    }

    @Test fun theLinkIsHowTheDeviceReachesTheServer() {
        assertEquals("home", LiveAuto.linkOf("http", away = false, local = true))
        assertEquals("away", LiveAuto.linkOf("https", away = true, local = false))
        assertEquals("away", LiveAuto.linkOf("proxy", away = true, local = false))
        assertEquals("p2p", LiveAuto.linkOf("p2p", away = true, local = false))
        assertEquals("relay", LiveAuto.linkOf("p2p-relay", away = true, local = false))
        // Peer to peer across the home network is the home's link, whatever the server counts it as for access.
        assertEquals("home", LiveAuto.linkOf("p2p", away = true, local = true))
        assertEquals("home", LiveAuto.linkOf("", away = false, local = false))
    }

    @Test fun peerToPeerFromAwayStartsLowerUnlessThisDeviceLearnedBetter() {
        assertEquals(0, LiveAuto.startStep(null, "home"))
        assertEquals(0, LiveAuto.startStep(null, "away"))
        assertEquals(PEER_START, LiveAuto.startStep(null, "p2p"))
        assertEquals(PEER_START, LiveAuto.startStep(null, "relay"))
        assertEquals(1, LiveAuto.startStep(1, "p2p"))
        assertEquals(PEER_START, LiveAuto.startStep(99, "p2p"))
    }

    @Test fun aStreamFasterThanTheLinkGoesStraightToTheStepTheLinkCarries() {
        val frags = listOf(frag(1.4, 2.0, 2300), frag(1.3, 2.0, 2250), frag(1.5, 2.0, 2500))
        val r = LiveAuto.rates(frags)
        assertTrue("$r", r.stream > 5e6 && r.link < 5e6)
        // 80% of about 5 Mbit/s carries 720p at 3 Mbit/s, not 1080p at 6: one change, not two.
        assertEquals(PEER_START, autoStep(0, Look(frags, 0, 10.0)))
        assertEquals("the link", autoWhy(0, PEER_START, Look(frags, 0, 10.0)))
        // A link that carries nothing on the ladder gets the bottom step, and stays there.
        val thin = listOf(frag(0.3, 2.0, 6000), frag(0.3, 2.0, 6000), frag(0.3, 2.0, 6000))
        assertEquals(last, autoStep(0, Look(thin, 3, 10.0)))
        assertEquals(last, autoStep(last, Look(thin, 5, 10.0)))
    }

    @Test fun aStreamWellWithinTheLinkIsKeptAndStallsStepDownOne() {
        val ok = listOf(frag(0.7, 2.0, 300), frag(0.7, 2.0, 320), frag(0.7, 2.0, 310))
        assertEquals(PEER_START, autoStep(PEER_START, Look(ok, 0, 10.0)))
        assertEquals(PEER_START + 1, autoStep(PEER_START, Look(ok, 2, 10.0)))
        assertEquals("stalls", autoWhy(PEER_START, PEER_START + 1, Look(ok, 2, 10.0)))
        assertEquals(0, autoStep(0, Look(listOf(frag(1.0, 2.0, 100)), 0, 0.0)))
    }

    @Test fun upOnlyWithPlentyOfRoomAfterAWhileToTheBestStepThereIsRoomFor() {
        val fast = listOf(frag(0.7, 2.0, 50), frag(0.7, 2.0, 50), frag(0.7, 2.0, 50))
        assertEquals(PEER_START, autoStep(PEER_START, Look(fast, 0, 10.0)))
        assertEquals(0, autoStep(PEER_START, Look(fast, 0, UP_AFTER_SEC)))
        assertEquals(PEER_START, autoStep(PEER_START, Look(fast, 1, UP_AFTER_SEC)))
        // About 19 Mbit/s: room for 1080p at 6 (15 needed), not for a channel as it comes (30 needed).
        val some = listOf(frag(0.7, 2.0, 300), frag(0.7, 2.0, 300), frag(0.7, 2.0, 300))
        assertEquals(1, autoStep(PEER_START, Look(some, 0, UP_AFTER_SEC)))
        assertEquals("room", autoWhy(PEER_START, 1, Look(some, 0, UP_AFTER_SEC)))
        // The owner's 5 Mbit/s never has the room: it stays where it plays.
        val owner = listOf(frag(0.7, 2.0, 1200), frag(0.7, 2.0, 1200), frag(0.7, 2.0, 1200))
        assertEquals(PEER_START, autoStep(PEER_START, Look(owner, 0, 600.0)))
    }

    @Test fun neverUpToAStepTheServersLimitWouldMakeTheSameStream() {
        val fast = listOf(frag(0.7, 2.0, 50), frag(0.7, 2.0, 50), frag(0.7, 2.0, 50))
        val look = Look(fast, 0, UP_AFTER_SEC)
        // Limited to 720p and 3 Mbit/s away from home: the step it's on is all there is.
        assertEquals(PEER_START, autoStep(PEER_START, look, Limits(720, 3000)))
        // Limited to 4 Mbit/s: no cap gets 4 rather than 3, and from there nothing is more.
        assertEquals(0, autoStep(PEER_START, look, Limits(0, 4000)))
        assertEquals(0, autoStep(0, look, Limits(0, 4000)))
        // A lower step than the limit still climbs to it.
        assertEquals(0, autoStep(last, look, Limits(720, 3000)))
        assertEquals(0, autoStep(3, look, Limits(720, 3000)))
    }

    @Test fun eachLinkKeepsItsOwnStep() {
        var kept: String? = null
        assertNull(LiveAuto.savedStep(kept, "p2p"))
        assertEquals("home", LiveAuto.lastLink(null))
        kept = LiveAuto.withStep(kept, "p2p", 3)
        kept = LiveAuto.withStep(kept, "home", 1)
        assertEquals(3, LiveAuto.savedStep(kept, "p2p"))
        assertEquals(1, LiveAuto.savedStep(kept, "home"))
        kept = LiveAuto.withStep(kept, "p2p", 2)
        assertEquals(2, LiveAuto.savedStep(kept, "p2p"))
        assertEquals(1, LiveAuto.savedStep(kept, "home"))
        assertEquals("h720-b3000", LiveAuto.stepChoice(LiveAuto.startStep(LiveAuto.savedStep(kept, "p2p"), "p2p")))
    }

    @Test fun whatWasKeptSpoiledIsReadAsNothing() {
        assertNull(LiveAuto.savedStep("2", "p2p"))
        val odd = """{"p2p":"x","home":9,"relay":1.5,"away":null}"""
        for (link in listOf("p2p", "home", "relay", "away")) assertNull(link, LiveAuto.savedStep(odd, link))
        assertNull(LiveAuto.savedStep("not json", "p2p"))
        assertEquals(2, LiveAuto.savedStep(LiveAuto.withStep("not json", "p2p", 2), "p2p"))
        assertEquals("home", LiveAuto.lastLink("somewhere"))
        assertEquals("relay", LiveAuto.lastLink("relay"))
    }
}
