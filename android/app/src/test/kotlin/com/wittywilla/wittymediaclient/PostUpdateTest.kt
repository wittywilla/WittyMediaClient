// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.Capabilities
import com.wittywilla.wittymediaclient.net.Compat
import com.wittywilla.wittymediaclient.net.PostUpdate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// A server just updated, waiting for an admin to finish its setup (net/PostUpdate.kt, UPDATE-OOBE.md §4).
class PostUpdateTest {
    private val json = "application/json; charset=utf-8"

    @Test fun theRefusalIsReadFromA503() {
        val body = """{"code":"post_update_required","server":"Living room\u0007","finishAt":"http://192.168.1.20:8096/setup/update"}"""
        assertEquals(PostUpdate.Blocked("Living room", "http://192.168.1.20:8096/setup/update"), PostUpdate.read(503, json) { body })
        // Anything else is not this.
        assertNull(PostUpdate.read(503, json) { """{"code":"setup_required"}""" })
        assertNull(PostUpdate.read(500, json) { body })
        assertNull(PostUpdate.read(503, "text/html") { body })
        assertNull(PostUpdate.read(503, json) { "not json" })
    }

    @Test fun whereToFinish() {
        // The server's own web address, as it gave it.
        assertEquals("http://192.168.1.20:8096/setup/update", PostUpdate.finishAddress("http://wms.local:8096", "http://192.168.1.20:8096/setup/update", emptyList()))
        // None given, or one that isn't a web address: where this app reaches it.
        assertEquals("http://wms.local:8096/setup/update", PostUpdate.finishAddress("http://wms.local:8096", "", emptyList()))
        assertEquals("http://wms.local:8096/setup/update", PostUpdate.finishAddress("http://wms.local:8096", "javascript:alert(1)", emptyList()))
        // Reached away from home through this device's own local address: the server's address at home instead.
        assertEquals("http://192.168.1.20:8096/setup/update", PostUpdate.finishAddress("http://127.0.0.1:41000", "", listOf("http://192.168.1.20:8096")))
    }

    @Test fun aServerJustUpdatedCanStillBeSignedInTo() {
        val nine = Capabilities(apiVersions = listOf(1), apiRevision = 20)
        assertNull(Compat.problem(nine.copy(setupRequired = true, setupState = "post-update"), "0.7.0"))
        assertEquals("not-set-up", Compat.problem(nine.copy(setupRequired = true, setupState = "first-run"), "0.7.0"))
        assertEquals("not-set-up", Compat.problem(nine.copy(setupRequired = true), "0.7.0"))
    }
}
