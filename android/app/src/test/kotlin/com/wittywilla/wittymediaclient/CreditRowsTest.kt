// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.CreditRows
import org.junit.Assert.assertEquals
import org.junit.Test

// A show's page drew its crew as chips of names while the cast was portraits; every part is now a row of the same
// person cards, on a film's page and a show's alike.
class CreditRowsTest {
    private val groups = listOf("cast" to "Cast", "guests" to "Guest stars", "directing" to "Directing", "writing" to "Writing")

    @Test fun `every part with people is a row of cards, crew included, in the groups' order`() {
        val rows = CreditRows.plan(groups, listOf("cast", "cast", "writing", "directing", "writing"), hasMore = false)
        assertEquals(listOf("cast", "directing", "writing"), rows.map { it.id })
        assertEquals(listOf("Cast", "Directing", "Writing"), rows.map { it.label })
        assertEquals(listOf(true, true, true), rows.map { it.heading })
    }

    @Test fun `a show's guest stars and crew are rows like a film's`() {
        val film = CreditRows.plan(groups, listOf("cast", "directing"), hasMore = false)
        val show = CreditRows.plan(groups, listOf("cast", "guests", "directing"), hasMore = false)
        assertEquals(film.first(), show.first())
        assertEquals(film.last(), show.last())
        assertEquals(CreditRows.Row("guests", "Guest stars", heading = true, showAll = false), show[1])
    }

    @Test fun `a cast alone needs no heading of its own`() {
        assertEquals(listOf(CreditRows.Row("cast", "Cast", heading = false, showAll = false)), CreditRows.plan(groups, listOf("cast"), hasMore = false))
    }

    @Test fun `Show all ends the first row only`() {
        assertEquals(listOf(true, false), CreditRows.plan(groups, listOf("directing", "writing"), hasMore = true).map { it.showAll })
    }

    @Test fun `a part no group names still shows, after the named ones, under its own name`() {
        assertEquals(listOf("cast" to "Cast", "sound" to "Sound"), CreditRows.plan(groups, listOf("sound", "cast"), hasMore = false).map { it.id to it.label })
    }

    @Test fun `small parts share a line and a wide part has its own`() {
        val parts = listOf("cast" to 20, "writing" to 1, "production" to 6, "editing" to 1, "sound" to 1, "art" to 1, "crew" to 1)
        // The web's own test has the same numbers and the same answer (web/src/sdui/model.test.mjs).
        assertEquals(listOf(listOf("cast"), listOf("writing", "production", "editing"), listOf("sound", "art", "crew")), CreditRows.lines(parts, 1350f, 140f, 16f, 33f))
        assertEquals(listOf(listOf("writing"), listOf("production"), listOf("editing")), CreditRows.lines(parts.subList(1, 4), 300f, 140f, 16f, 33f))
        assertEquals(listOf(listOf("writing"), listOf("production")), CreditRows.lines(parts.subList(1, 3), 0f, 140f, 16f, 33f))
        assertEquals(listOf(listOf("a", "c")), CreditRows.lines(listOf("a" to 1, "b" to 0, "c" to 1), 1000f, 140f, 16f, 33f))
    }

    @Test fun `the find box matches names and parts, any case or accent, every word`() {
        assertEquals(true, CreditRows.matches("Noël Wells", "Ensign D'Vana Tendi", "noel"))
        assertEquals(true, CreditRows.matches("Noël Wells", "Ensign D'Vana Tendi", "TENDI"))
        assertEquals(true, CreditRows.matches("Aaron Baiers", "Producer", "producer aaron"))
        assertEquals(false, CreditRows.matches("Aaron Baiers", "Producer", "producer kim"))
        assertEquals(true, CreditRows.matches("Ann Kim", "Producer", "   "))
    }
}
