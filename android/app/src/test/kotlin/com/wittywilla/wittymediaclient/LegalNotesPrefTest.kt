// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.LegalNotesPref
import com.wittywilla.wittymediaclient.net.json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// The legal notices spelled out or folded, kept in /me/ui as the website keeps it (web/src/ui/legalNotesPref.ts).
class LegalNotesPrefTest {
    private fun obj(text: String): JsonObject = json.parseToJsonElement(text).jsonObject

    @Test fun spelledOutUnlessTheAccountSaysFalse() {
        assertTrue(LegalNotesPref.shown("{}"))
        assertTrue(LegalNotesPref.shown(""))
        assertTrue(LegalNotesPref.shown("""{"legalNotes":true}"""))
        assertTrue(LegalNotesPref.shown("""{"legalNotes":"no"}"""))
        assertTrue(LegalNotesPref.shown("""{"legalNotes":"false"}"""))
        assertFalse(LegalNotesPref.shown("""{"legalNotes":false,"home":{}}"""))
    }

    @Test fun foldingWritesFalseAndSpellingOutRemovesTheKeyKeepingTheRest() {
        val folded = LegalNotesPref.withShown("""{"home":{"order":["a"]},"tvLook":{"theme":"x"}}""", false)
        assertEquals(obj("""{"home":{"order":["a"]},"tvLook":{"theme":"x"},"legalNotes":false}"""), obj(folded))
        val open = LegalNotesPref.withShown(folded, true)
        assertEquals(obj("""{"home":{"order":["a"]},"tvLook":{"theme":"x"}}"""), obj(open))
        assertEquals(obj("""{"legalNotes":false}"""), obj(LegalNotesPref.withShown("not json", false)))
    }
}
