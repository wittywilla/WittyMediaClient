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
}
