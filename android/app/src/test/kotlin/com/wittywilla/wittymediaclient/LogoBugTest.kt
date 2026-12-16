// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.GuideProgramme
import com.wittywilla.wittymediaclient.net.LogoBug
import com.wittywilla.wittymediaclient.net.LogoBugRules
import com.wittywilla.wittymediaclient.net.ScreenPart
import com.wittywilla.wittymediaclient.net.Tuned
import com.wittywilla.wittymediaclient.net.json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// The channel logo over the picture, by the same rules as the server's page (web/src/pages/tv/logoBug.test.mjs).
class LogoBugTest {
    private val parts = listOf(
        ScreenPart(0, 600, "programme"), ScreenPart(600, 660, "commercial"), ScreenPart(660, 670, "bumper"),
        ScreenPart(670, 1200, "programme"), ScreenPart(1200, 1260, "slate"),
    )
    private val default = LogoBug(on = true, corner = "bottom-right", opacity = 60, size = 8, over = listOf("programme"))
    private val always = default.copy(over = emptyList(), always = true)
    private fun filler(role: String) = GuideProgramme(kind = "filler", role = role)

    @Test fun theStretchAtAMomentEndsBelongingToTheNext() {
        assertEquals("programme", LogoBugRules.screenAt(parts, 0.0))
        assertEquals("programme", LogoBugRules.screenAt(parts, 599.9))
        assertEquals("commercial", LogoBugRules.screenAt(parts, 600.0))
        assertEquals("bumper", LogoBugRules.screenAt(parts, 665.0))
        assertEquals("slate", LogoBugRules.screenAt(parts, 1259.0))
        assertNull(LogoBugRules.screenAt(parts, 1260.0))
        assertNull(LogoBugRules.screenAt(parts, null))
        assertNull(LogoBugRules.screenAt(null, 5.0))
    }

    @Test fun byDefaultItShowsOverProgrammesAndLeavesForCommercialsAndBumpers() {
        assertTrue(LogoBugRules.shows(default, parts, 100.0))
        assertFalse(LogoBugRules.shows(default, parts, 610.0))
        assertFalse(LogoBugRules.shows(default, parts, 665.0))
        assertTrue(LogoBugRules.shows(default, parts, 700.0))
        assertFalse(LogoBugRules.shows(default, parts, 1210.0))
    }

    @Test fun offOrNoBugShowsNothing() {
        assertFalse(LogoBugRules.shows(default.copy(on = false), parts, 100.0))
        assertFalse(LogoBugRules.shows(null, parts, 100.0))
    }

    @Test fun outsideTheStretchesItGoesByWhatIsPlaying() {
        assertTrue(LogoBugRules.shows(default, parts, 5000.0, GuideProgramme(kind = "show")))
        assertFalse(LogoBugRules.shows(default, parts, 5000.0, filler("ad")))
        assertFalse(LogoBugRules.shows(default, parts, 5000.0, null))
        assertEquals("commercial", LogoBugRules.screenOf(filler("pad")))
        assertEquals("bumper", LogoBugRules.screenOf(filler("pre")))
        assertEquals("bumper", LogoBugRules.screenOf(filler("next")))
        assertEquals("slate", LogoBugRules.screenOf(GuideProgramme(kind = "slate")))
    }

    @Test fun alwaysIsUpOverEverythingButCommercialsAndBumpersEvenBeforeItKnows() {
        assertTrue(LogoBugRules.shows(always, parts, 100.0))
        assertFalse(LogoBugRules.shows(always, parts, 610.0))
        assertFalse(LogoBugRules.shows(always, parts, 665.0))
        assertTrue(LogoBugRules.shows(always, parts, 1210.0))
        assertTrue(LogoBugRules.shows(always, parts, 5000.0))
        assertFalse(LogoBugRules.shows(always, parts, 5000.0, filler("ad")))
        assertFalse(LogoBugRules.over(always.copy(on = false), "programme"))
        assertFalse(LogoBugRules.over(default, null))
    }

    @Test fun theTuneAnswerCarriesIt() {
        val t = json.decodeFromString<Tuned>(
            """{"url":"/x.m3u8","bug":{"on":true,"corner":"top-left","opacity":80,"size":10,"over":[],"always":true},
               "screens":[{"start":1,"end":2,"screen":"commercial"}],"playing":{"start":1,"end":2,"kind":"filler","title":"x","role":"ad"}}""",
        )
        assertEquals(LogoBug(on = true, corner = "top-left", opacity = 80, size = 10, always = true), t.bug)
        assertEquals(listOf(ScreenPart(1, 2, "commercial")), t.screens)
        assertEquals("ad", t.playing?.role)
        assertNull(json.decodeFromString<Tuned>("""{"url":"/x.m3u8"}""").bug)
    }
}
