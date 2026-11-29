// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.Capabilities
import com.wittywilla.wittymediaclient.net.Compat
import com.wittywilla.wittymediaclient.net.has
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// The 0.7.0 contract (net/Compat.kt): a 0.9 server or nothing, and what it no longer lists is taken as there.
class CompatTest {
    private val nine = Capabilities(apiVersions = listOf(1), apiRevision = 20)

    @Test fun aNineServerIsUsedAndAnOlderOneNeedsUpdating() {
        assertNull(Compat.problem(nine, "0.7.0"))
        // 0.8.5-alpha said revision 16.
        assertEquals("server-old", Compat.problem(nine.copy(apiRevision = 16), "0.7.0"))
        assertEquals("server-old", Compat.problem(nine.copy(apiRevision = 0), "0.7.0"))
        assertEquals("app-old", Compat.problem(nine.copy(minClientVersions = mapOf("android" to "0.7.1")), "0.7.0"))
        assertNull(Compat.problem(nine.copy(minClientVersions = mapOf("android" to "0.7.0")), "0.7.0"))
    }

    @Test fun whatEveryNineServerHasNeedsNoListing() {
        for (name in listOf("skip-markers", "pair-qr", "profile-avatars", "screen-time", "sdui-experiences", "module-settings", "syncplay")) {
            assertTrue(name, nine.has(name))
        }
    }

    @Test fun optionalThingsAreStillAsked() {
        assertFalse(nine.has("p2p"))
        assertFalse(nine.has("karaoke-auto"))
        assertFalse(nine.has("intro-detection"))
        assertTrue(nine.copy(features = listOf("p2p")).has("p2p"))
    }
}
