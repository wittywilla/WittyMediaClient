// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.Span
import com.wittywilla.wittymediaclient.net.Tuned
import com.wittywilla.wittymediaclient.net.UpNextPlan
import com.wittywilla.wittymediaclient.net.UpNextRules
import com.wittywilla.wittymediaclient.net.UpNextRules.ArtKind
import com.wittywilla.wittymediaclient.net.UpNextRules.Overlay
import com.wittywilla.wittymediaclient.net.json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// "Coming up next" over the live picture, by the same rules as the server's page (web/src/pages/tv/upNext.test.mjs).
class UpNextTest {
    private val plan = UpNextPlan(at = listOf(1000, 2000), sec = 10)
    private val credits = plan.copy(credits = Span(1500, 1600), squeeze = true)

    @Test fun theStripShowsForItsSecondsFromEachTimeByThePicture() {
        assertNull(UpNextRules.at(plan, 999.0))
        assertEquals(1000L, UpNextRules.at(plan, 1000.0))
        assertEquals(1000L, UpNextRules.at(plan, 1009.5))
        assertNull(UpNextRules.at(plan, 1010.0))
        assertEquals(2000L, UpNextRules.at(plan, 2005.0))
    }

    @Test fun noPlanNoPictureTimeOrNoLengthNoStrip() {
        assertNull(UpNextRules.at(null, 1000.0))
        assertNull(UpNextRules.at(plan, null))
        assertNull(UpNextRules.at(UpNextPlan(at = listOf(1000), sec = 0), 1000.0))
    }

    @Test fun aLogoFirstThenAPosterThenTheTitle() {
        assertEquals(UpNextRules.Art(ArtKind.Logo, "/l"), UpNextRules.art(plan.copy(logo = "/l", poster = "/p")))
        assertEquals(UpNextRules.Art(ArtKind.Poster, "/p"), UpNextRules.art(plan.copy(poster = "/p")))
        assertEquals(UpNextRules.Art(ArtKind.Title, ""), UpNextRules.art(plan))
    }

    @Test fun theCreditsAreSqueezedWhileTheyPlayWhenTheChannelSaysSo() {
        assertFalse(UpNextRules.squeezing(credits, 1499.0))
        assertTrue(UpNextRules.squeezing(credits, 1500.0))
        assertTrue(UpNextRules.squeezing(credits, 1598.0))
        assertFalse(UpNextRules.squeezing(credits, 1599.0)) // back to full size just before the end
        assertFalse(UpNextRules.squeezing(credits.copy(squeeze = false), 1550.0))
        assertFalse(UpNextRules.squeezing(plan, 1550.0))
        assertFalse(UpNextRules.squeezing(credits, null))
    }

    @Test fun theStripKeepsOutOfTheBannerTheMiniGuideAndTheSqueeze() {
        fun over(t: Double, p: UpNextPlan = plan, next: Boolean = true, picture: Boolean = true, banner: Boolean = false, menu: Boolean = false) =
            UpNextRules.overlay(p, t, next, picture, banner, menu)
        assertEquals(Overlay.Strip(1000), over(1003.0))
        assertEquals(Overlay.None, over(1003.0, banner = true))
        assertEquals(Overlay.None, over(1003.0, menu = true))
        assertEquals(Overlay.None, over(1003.0, picture = false))
        assertEquals(Overlay.None, over(1003.0, next = false))
        assertEquals(Overlay.None, over(1100.0))
        // Over the credits the squeeze wins, even over a strip's moment, and the banner doesn't stop it; the mini guide does.
        val both = credits.copy(at = listOf(1503))
        assertEquals(Overlay.Squeeze, over(1505.0, both))
        assertEquals(Overlay.Squeeze, over(1505.0, both, banner = true))
        assertEquals(Overlay.None, over(1505.0, both, menu = true))
        assertEquals(Overlay.None, over(1505.0, both, next = false))
        assertEquals(Overlay.None, UpNextRules.overlay(null, 1003.0, true, true, false, false))
    }

    @Test fun theTuneAnswerCarriesIt() {
        val t = json.decodeFromString<Tuned>(
            """{"url":"/x.m3u8","next":{"start":3000,"end":4000,"kind":"show","title":"Next one","role":"next"},
               "upNext":{"at":[2950],"sec":12,"poster":"/api/items/4/poster?v=1","credits":{"start":2900,"end":2990},"squeeze":true}}""",
        )
        assertEquals(UpNextPlan(at = listOf(2950), sec = 12, poster = "/api/items/4/poster?v=1", credits = Span(2900, 2990), squeeze = true), t.upNext)
        // A server from before it: nothing over the picture.
        assertNull(json.decodeFromString<Tuned>("""{"url":"/x.m3u8"}""").upNext)
    }
}
