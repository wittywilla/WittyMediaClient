// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

// Whether the short legal notices are spelled out, or folded to one small "Legal notice" button that opens them again,
// as the server's page has it (web/src/ui/legalNotesPref.ts): a person's own choice, spelled out by default, kept in
// /me/ui as "legalNotes" so it follows them to every app and device. Folded is `false`; spelled out is no choice at
// all, so the key goes. Changed from a notice itself (Hide, or the folded button) and under Theme. Folded, the notices
// are still a press away, and in Legal in full.
object LegalNotesPref {
    const val KEY = "legalNotes"

    private fun ui(text: String): JsonObject = runCatching { json.parseToJsonElement(text) as? JsonObject }.getOrNull() ?: JsonObject(emptyMap())

    // Spelled out unless the account says false.
    fun shown(ui: String): Boolean = (ui(ui)[KEY] as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull != false

    // The whole of /me/ui with the choice made, everything else kept as it was.
    fun withShown(ui: String, on: Boolean): String {
        val whole = ui(ui)
        return JsonObject(if (on) whole - KEY else whole + (KEY to JsonPrimitive(false))).toString()
    }
}
