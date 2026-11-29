// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient

import com.wittywilla.wittymediaclient.net.PeerRules
import org.junit.Assert.assertEquals
import org.junit.Test

// ONE-TIME (0.7.0, delete in 0.7.1 with PeerRules.keyMoves): peer.<url> moves to peer.<serverId> once (audit F10).
class PeerKeyMovesTest {
    private val home = "http://192.168.1.20:8096"

    @Test fun aServerWithAnIdHasItsKeysMoved() {
        val moves = PeerRules.keyMoves(setOf("peer.$home", "peer.off.$home", "key"), listOf(home to "abc123"))
        assertEquals(mapOf("peer.off.$home" to "peer.off.abc123", "peer.$home" to "peer.abc123"), moves)
    }

    @Test fun whatTheIdAlreadyHasStaysAndTheOldKeyGoes() {
        val moves = PeerRules.keyMoves(setOf("peer.$home", "peer.abc123"), listOf(home to "abc123"))
        assertEquals(mapOf("peer.$home" to ""), moves)
    }

    @Test fun aServerWithNoIdYetKeepsItsAddressKey() {
        assertEquals(emptyMap<String, String>(), PeerRules.keyMoves(setOf("peer.$home"), listOf(home to "")))
        assertEquals(emptyMap<String, String>(), PeerRules.keyMoves(setOf("peer.abc123"), listOf(home to "abc123")))
    }

    @Test fun twoAddressesOfOneServerMoveOnce() {
        val other = "http://wms.local:8096"
        val moves = PeerRules.keyMoves(setOf("peer.$home", "peer.$other"), listOf(home to "abc123", other to "abc123"))
        assertEquals(mapOf("peer.$home" to "peer.abc123", "peer.$other" to ""), moves)
    }
}
