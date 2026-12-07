// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.games

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.text.DateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

// The game menu's rules, kept apart from Compose so they are tested on the JVM: the pause-menu contract every
// platform draws the same way (named saves, Quit without saving, tiles of one height).

// Save names: at most 80 characters, trimmed, no control characters (as the server keeps them). An empty one is a
// save without a name, which is shown as its slot's own name.
object SaveNames {
    const val MAX = 80

    // The Save page's Name field starts with the date and time now, in this device's own words: medium date, short time.
    fun defaultName(now: Date = Date(), locale: Locale = Locale.getDefault(), zone: TimeZone = TimeZone.getDefault()): String =
        DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT, locale).apply { timeZone = zone }.format(now).let(::clean)

    // What the server would keep: control characters out, trimmed. Longer than MAX is refused, not cut.
    fun clean(name: String): String = name.filterNot { it.isISOControl() }.trim()

    fun valid(name: String): Boolean = clean(name).length <= MAX

    // The field never holds more than MAX characters.
    fun typed(name: String): String = name.take(MAX)

    // A save's title in every list: its name, or "Slot N" (Automatic save, and so on) without one.
    fun title(save: GameSave): String = clean(save.name).ifEmpty { GameWords.slotName(save.slot) }

    fun title(slot: Int, saves: List<GameSave>): String = saves.firstOrNull { it.slot == slot }?.let(::title) ?: GameWords.slotName(slot)

    // POST /play/{sid}/action: a quick save sends no name; a named one sends it cleaned.
    fun saveAction(slot: Int, name: String? = null): GameAction =
        GameAction("save", slot = slot, name = name?.let(::clean)?.ifEmpty { null })

    // PATCH /games/{id}/saves/{slot}: an empty name clears it.
    fun renameBody(name: String): String = buildJsonObject { put("name", clean(name)) }.toString()

    // What's said once it's saved.
    fun saved(slot: Int, name: String? = null): String =
        name?.let(::clean)?.takeIf { it.isNotEmpty() }?.let { "Saved “$it”" } ?: "Saved to ${GameWords.slotName(slot).lowercase()}"

    fun replaceTitle(save: GameSave): String = "Replace “${title(save)}”?"

    fun replaceBody(save: GameSave, nowMillis: Long = System.currentTimeMillis()): String = "It was saved ${GameWords.ago(save.updatedAt, nowMillis)}."

    // A slot's words for a screen reader: its title, and when it was saved or that it's empty.
    fun slotLabel(slot: Int, save: GameSave?, nowMillis: Long = System.currentTimeMillis()): String =
        save?.let { "${title(it)}, saved ${GameWords.ago(it.updatedAt, nowMillis)}" } ?: "${GameWords.slotName(slot)}, empty"
}

// What the menu asks before doing something that can't be undone, or a name.
sealed interface MenuAsk {
    data object QuitWithoutSaving : MenuAsk
    data class Replace(val save: GameSave, val name: String) : MenuAsk
    data class Rename(val save: GameSave) : MenuAsk
}

// Quit without saving's words, the same on every platform.
object QuitWords {
    const val TILE = "Quit without saving"
    const val TILE_SUB = "Unsaved progress is lost"
    const val TITLE = "Quit without saving?"
    const val BODY = "Everything since your last save is lost. The game's own saves are kept."
    const val CONFIRM = "Quit without saving"
    const val CANCEL = "Cancel"
}

// The game menu's main page, in order. Someone who joined another person's game only leaves it.
enum class MainTile { Save, Load, QuickSave, QuickLoad, Speed, Controllers, Touch, More, Quit, QuitWithoutSaving }

object MenuTiles {
    const val RESUME_SUB = "Back to the game"

    fun main(joined: Boolean, touchScreen: Boolean): List<MainTile> = buildList {
        addAll(listOf(MainTile.Save, MainTile.Load, MainTile.QuickSave, MainTile.QuickLoad, MainTile.Speed, MainTile.Controllers))
        if (touchScreen) add(MainTile.Touch)
        add(MainTile.More)
        add(MainTile.Quit)
        if (!joined) add(MainTile.QuitWithoutSaving)
    }

    // Every tile keeps its subtitle line, blank when it has none, so tiles side by side have their icons and titles
    // at the same height and the same height overall.
    fun subtitleLine(sub: String): String = sub.ifEmpty { " " }

    // A tile's words for a screen reader.
    fun label(title: String, sub: String): String = if (sub.isBlank()) title else "$title, $sub"
}
