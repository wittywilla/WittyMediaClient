// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.games.GameSave
import com.wittywilla.wittymediaclient.games.GamesApi
import com.wittywilla.wittymediaclient.games.MainTile
import com.wittywilla.wittymediaclient.games.MenuTiles
import com.wittywilla.wittymediaclient.games.QuitWords
import com.wittywilla.wittymediaclient.games.SaveNames
import com.wittywilla.wittymediaclient.net.Api
import com.wittywilla.wittymediaclient.net.json
import kotlinx.serialization.encodeToString
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Date
import java.util.Locale
import java.util.TimeZone

// WittyPlay's pause menu, as every platform draws it (the pause-menu contract of 2026-12-05): tiles of one height,
// Quit without saving, and named saves.
class GamePauseMenuTest {
    private val games = GamesApi(Api("http://server.test", "t"))
    private val now = 1_800_000_000_000L

    // Tiles: the subtitle line is always kept, so a tile without one is as tall as one with, its icon and title at
    // the same height; Resume says where it goes.
    @Test
    fun everyTileKeepsItsSubtitleLine() {
        assertEquals(" ", MenuTiles.subtitleLine(""))
        assertTrue(MenuTiles.subtitleLine("").isNotEmpty())
        assertEquals("Choose a slot", MenuTiles.subtitleLine("Choose a slot"))
        assertEquals("Back to the game", MenuTiles.RESUME_SUB)
        // The blank line isn't read out.
        assertEquals("More", MenuTiles.label("More", ""))
        assertEquals("Resume, Back to the game", MenuTiles.label("Resume", MenuTiles.RESUME_SUB))
    }

    // Quit without saving comes straight after Save and quit, and not for someone in another person's game.
    @Test
    fun quitWithoutSavingFollowsSaveAndQuit() {
        val mine = MenuTiles.main(joined = false, touchScreen = true)
        assertEquals(MainTile.QuitWithoutSaving, mine.last())
        assertEquals(mine.indexOf(MainTile.Quit) + 1, mine.indexOf(MainTile.QuitWithoutSaving))
        assertFalse(MainTile.QuitWithoutSaving in MenuTiles.main(joined = true, touchScreen = true))
        assertTrue(MainTile.Quit in MenuTiles.main(joined = true, touchScreen = false))
        assertFalse(MainTile.Touch in MenuTiles.main(joined = false, touchScreen = false))
    }

    @Test
    fun quitWithoutSavingSaysWhatIsLost() {
        assertEquals("Quit without saving", QuitWords.TILE)
        assertEquals("Unsaved progress is lost", QuitWords.TILE_SUB)
        assertEquals("Quit without saving?", QuitWords.TITLE)
        assertEquals("Everything since your last save is lost. The game's own saves are kept.", QuitWords.BODY)
        assertEquals("Quit without saving", QuitWords.CONFIRM)
        assertEquals("Cancel", QuitWords.CANCEL)
    }

    // Stopping without saving asks the server not to write the resume state; Save and quit is as before.
    @Test
    fun stopWithoutSavingSaysSo() {
        assertEquals("/modules/wittyplay/play/a%2Fb?save=false", games.stopPath("a/b", save = false))
        assertEquals("/modules/wittyplay/play/a%2Fb", games.stopPath("a/b"))
        assertEquals("/modules/wittyplay/play/s1", games.stopPath("s1", save = true))
    }

    // A named save sends its name, cleaned; a quick save sends none.
    @Test
    fun theSaveActionCarriesTheName() {
        assertEquals("""{"type":"save","slot":3,"name":"Before the boss"}""", json.encodeToString(SaveNames.saveAction(3, "  Before the\u0007 boss ")))
        assertEquals("""{"type":"save","slot":1}""", json.encodeToString(SaveNames.saveAction(1)))
        assertEquals("""{"type":"save","slot":1}""", json.encodeToString(SaveNames.saveAction(1, "   ")))
        assertEquals("Saved “Before the boss”", SaveNames.saved(3, "Before the boss"))
        assertEquals("Saved to slot 1", SaveNames.saved(1))
    }

    // Rename: PATCH the slot with {"name": ...}; an empty name clears it.
    @Test
    fun renameRequest() {
        assertEquals("/modules/wittyplay/games/7/saves/2", games.savePath(7, 2))
        assertEquals("""{"name":"Castle"}""", SaveNames.renameBody(" Castle\n"))
        assertEquals("""{"name":""}""", SaveNames.renameBody(""))
        assertEquals("""{"name":"Say \"hi\""}""", SaveNames.renameBody("Say \"hi\""))
    }

    // A save's title is its name, or its slot's own name without one.
    @Test
    fun titlesFallBackToTheSlot() {
        assertEquals("Slot 4", SaveNames.title(GameSave(slot = 4)))
        assertEquals("Slot 4", SaveNames.title(GameSave(slot = 4, name = "  ")))
        assertEquals("Automatic save", SaveNames.title(GameSave(slot = 0)))
        assertEquals("Before the boss", SaveNames.title(GameSave(slot = 4, name = "Before the boss")))
        assertEquals("Slot 9", SaveNames.title(9, listOf(GameSave(slot = 4, name = "x"))))
        assertEquals("x", SaveNames.title(4, listOf(GameSave(slot = 4, name = "x"))))
        val save = GameSave(slot = 2, updatedAt = now / 1000 - 300, name = "Castle")
        assertEquals("Replace “Castle”?", SaveNames.replaceTitle(save))
        assertEquals("Replace “Slot 2”?", SaveNames.replaceTitle(save.copy(name = "")))
        assertEquals("It was saved 5 minutes ago.", SaveNames.replaceBody(save, now))
        assertEquals("Castle, saved 5 minutes ago", SaveNames.slotLabel(2, save, now))
        assertEquals("Slot 3, empty", SaveNames.slotLabel(3, null, now))
    }

    // The server's list carries the name; an older answer without it reads as no name.
    @Test
    fun savesDecodeTheirNames() {
        val list = json.decodeFromString<List<GameSave>>("""[{"slot":1,"updatedAt":5,"size":9,"hasThumb":true,"name":"Boss"},{"slot":2,"updatedAt":6,"size":9,"hasThumb":false}]""")
        assertEquals("Boss", list[0].name)
        assertEquals("", list[1].name)
    }

    // Names: at most 80 characters, no control characters, trimmed; the field stops at 80.
    @Test
    fun namesAreAtMostEighty() {
        assertTrue(SaveNames.valid("a".repeat(80)))
        assertFalse(SaveNames.valid("a".repeat(81)))
        assertTrue(SaveNames.valid("  " + "a".repeat(80) + "  "))
        assertEquals(80, SaveNames.typed("a".repeat(120)).length)
        assertEquals("ab", SaveNames.clean("\ta\u0000b\r\n"))
    }

    // The Name field starts with the date and time now, in the device's own words (medium date, short time).
    @Test
    fun defaultNameIsTheDateAndTimeNow() {
        val utc = TimeZone.getTimeZone("UTC")
        val at = Date(0)
        val us = SaveNames.defaultName(at, Locale.US, utc)
        assertTrue(us, us.startsWith("Jan 1, 1970"))
        assertTrue(us, us.contains("12:00"))
        val uk = SaveNames.defaultName(at, Locale.UK, utc)
        assertTrue(uk, uk.contains("1 Jan 1970"))
        assertTrue(uk, uk.contains("00:00"))
        val nl = SaveNames.defaultName(at, Locale.forLanguageTag("nl-NL"), utc)
        assertTrue(nl, nl.contains("1970") && nl.contains("00:00"))
        for (name in listOf(us, uk, nl)) assertTrue(SaveNames.valid(name) && name == SaveNames.clean(name))
    }
}
