// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.Serializable

// The channel's logo over the picture, the way a broadcaster's sits in a corner (a "bug"), as the server's page has it
// (web/src/pages/tv/logoBug.ts; docs/CLIENT-API.md, Logo over the picture). The server says where it goes and which
// stretches of the schedule it shows over; the player follows the moment its own picture is at, so the logo leaves for
// the commercials even behind live or started over.

// `tune`'s `bug`. corner: top-left, top-right, bottom-left or bottom-right; opacity in percent; size the logo's height as
// a percent of the picture's. always: up whenever no commercial or bumper plays, and `over` isn't used.
@Serializable
data class LogoBug(
    val on: Boolean = false,
    val corner: String = "bottom-right",
    val opacity: Int = 60,
    val size: Int = 8,
    val over: List<String> = emptyList(),
    val always: Boolean = false,
)

// One stretch of the schedule, Unix seconds: `programme`, `commercial`, `bumper` or `slate`.
@Serializable
data class ScreenPart(val start: Long = 0, val end: Long = 0, val screen: String = "")

object LogoBugRules {
    // The stretch of the schedule at moment t, or null outside them all.
    fun screenAt(parts: List<ScreenPart>?, t: Double?): String? {
        if (parts == null || t == null) return null
        return parts.firstOrNull { t >= it.start && t < it.end }?.screen
    }

    // What is on when the stretches don't reach t: what the tune answer says is playing.
    fun screenOf(p: GuideProgramme?): String? {
        val kind = p?.kind?.takeIf { it.isNotEmpty() } ?: return null
        if (kind == "slate") return "slate"
        if (kind != "filler") return "programme"
        return if (p.role == "ad" || p.role == "pad") "commercial" else "bumper"
    }

    // Whether the logo shows over a stretch; null is not knowing what's on, which only "always" shows over.
    fun over(bug: LogoBug?, screen: String?): Boolean {
        if (bug == null || !bug.on) return false
        if (bug.always) return screen != "commercial" && screen != "bumper"
        return screen != null && screen in bug.over
    }

    // Whether the logo shows at moment t.
    fun shows(bug: LogoBug?, parts: List<ScreenPart>?, t: Double?, fallback: GuideProgramme? = null): Boolean =
        over(bug, screenAt(parts, t) ?: screenOf(fallback))
}
