// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.Serializable

// "Coming up next" on a library channel, as the server's page has it (web/src/pages/tv/upNext.ts): the server says
// when the "Up next" strip shows over the programme on now, and for how long, and when its end credits play; the
// player shows the strip while the picture is at one of those moments of the schedule, and over the credits, where the
// channel squeezes them, shrinks the picture into a box with the next programme around it. Times are the schedule's,
// in Unix seconds, from the stream's program date-times.

// What `tune` and `startover` carry as `upNext`.
@Serializable
data class UpNextPlan(
    val at: List<Long> = emptyList(),
    val sec: Long = 0,
    // The next programme's clear logo and its poster, where the library has them.
    val logo: String? = null,
    val poster: String? = null,
    // When the programme's end credits play, where they are known; squeeze: shrink the picture into a box over them.
    val credits: Span? = null,
    val squeeze: Boolean = false,
)

object UpNextRules {
    // The squeeze ends a moment before the credits do, so the picture is back to full size for what follows.
    const val SQUEEZE_RETURN = 1.5

    // The moment the strip went up, if the picture at t is within one of its showings.
    fun at(plan: UpNextPlan?, t: Double?): Long? {
        if (plan == null || t == null || plan.sec <= 0) return null
        return plan.at.firstOrNull { t >= it && t < it + plan.sec }
    }

    enum class ArtKind { Logo, Poster, Title }

    data class Art(val kind: ArtKind, val src: String)

    // The art the strip shows: the next programme's clear logo, else its poster, else its title in words.
    fun art(plan: UpNextPlan): Art = when {
        !plan.logo.isNullOrEmpty() -> Art(ArtKind.Logo, plan.logo)
        !plan.poster.isNullOrEmpty() -> Art(ArtKind.Poster, plan.poster)
        else -> Art(ArtKind.Title, "")
    }

    // Whether the picture at t is in the programme's end credits and the channel squeezes them into a box.
    fun squeezing(plan: UpNextPlan?, t: Double?): Boolean {
        val c = plan?.credits ?: return false
        return plan.squeeze && t != null && t >= c.start && t < c.end - SQUEEZE_RETURN
    }

    sealed interface Overlay {
        data object None : Overlay
        // The strip, keyed by the moment it went up, so each showing comes in afresh.
        data class Strip(val at: Long) : Overlay
        data object Squeeze : Overlay
    }

    // What goes over the picture now, as TvPlayer.tsx decides it: only over a picture that plays, never over the mini
    // guide, and the strip never over the channel's own banner or the Dock, nor while the credits are squeezed. Both
    // need a next programme to name.
    fun overlay(plan: UpNextPlan?, t: Double?, hasNext: Boolean, picture: Boolean, banner: Boolean, menu: Boolean): Overlay {
        if (!picture || menu || !hasNext || plan == null) return Overlay.None
        if (squeezing(plan, t)) return Overlay.Squeeze
        if (banner) return Overlay.None
        return at(plan, t)?.let { Overlay.Strip(it) } ?: Overlay.None
    }
}
