// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

// Which app works with which server: docs/CLIENT-API.md in the server's repository, "Which app
// works with which server". Optional things are chosen by feature name, never by server version.

object Compat {
    const val API_VERSION = 1

    // The API this app can't do without: 20 is WittyMediaServer 0.9.0-alpha's, the first this app works with. An
    // older server is "server-old", and the connect screen says it needs updating.
    const val MINIMUM_API_REVISION = 20
    const val APP_KIND = "android"

    // Why this server can't be used by this app, as a reason the connect screen has words for.
    fun problem(caps: Capabilities, appVersion: String): String? = when {
        API_VERSION !in caps.apiVersions -> "app-old"
        // Just updated, and an admin is to finish setting it up: signing in still works, and the app then says so
        // (PostUpdate.kt). Only a server never set up is refused here.
        caps.setupRequired && caps.setupState != PostUpdate.STATE -> "not-set-up"
        caps.apiRevision < MINIMUM_API_REVISION -> "server-old"
        isOlder(appVersion, caps.minClientVersions[APP_KIND].orEmpty()) -> "app-old"
        else -> null
    }

    // 0.2.0 against 0.10.0, and 0.6.0-alpha against 0.6.0. Anything unreadable is taken as fine, so
    // that an odd version string can never lock someone out.
    fun isOlder(version: String, than: String): Boolean {
        val a = parts(version) ?: return false
        val b = parts(than) ?: return false
        for (i in 0 until maxOf(a.size, b.size)) {
            val x = a.getOrElse(i) { 0 }
            val y = b.getOrElse(i) { 0 }
            if (x != y) return x < y
        }
        return false
    }

    private fun parts(version: String): List<Int>? {
        val numbers = version.trim().substringBefore('-').substringBefore('+')
        if (numbers.isEmpty()) return null
        return numbers.split('.').map { it.toIntOrNull() ?: return null }
    }
}

// What every server this app works with has (API revision 20 and later), so a 0.9 server no longer lists it: a check
// for one of these is always true. Only the optional names (a module, hardware or an admin's switch: p2p,
// karaoke-auto, karaoke-stems, stems-separate, canvas-generate, intro-detection, where-to-watch-xref) are still looked
// up in the server's list, as Apple's WittyKit does (Capabilities.baseline).
val BASELINE_FEATURES = setOf(
    "skip-markers", "canvas", "system-tasks", "pair-qr", "profile-switching", "profile-avatars", "parental-controls",
    "screen-time", "sdui-topshelf", "sdui-experiences", "module-settings", "remote-protocol", "syncplay", "disc-ranking",
)

fun hasFeature(listed: kotlin.collections.Collection<String>, feature: String) = feature in BASELINE_FEATURES || feature in listed

fun Capabilities.has(feature: String) = hasFeature(features, feature)
