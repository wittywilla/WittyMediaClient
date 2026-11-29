// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject

// Live TV's Auto quality, the same rules as the server's web/src/pages/tv/liveAuto.ts: a channel at a rate the link
// carries. A live stream can't be made ahead and stored, so a stream faster than the link stalls every few seconds: a
// home server's upload, reached peer to peer from away, carries 5 to 20 Mbit/s. The channel starts on a step of
// LADDER (lower peer to peer), goes straight down to the step the link carries when the stream needs more than the
// link gives, one step down when it keeps stalling, and up once the link has had plenty of room for a while, never to
// a step the server's own limit would make the same stream.
//
// Every change of step is a new stream, which the viewer sees as a tune-in. So the step is kept on this device for
// each way it reaches the server (linkOf): a phone at home and the same phone away are two links, and each starts
// where it last settled.
object LiveAuto {
    data class Step(val height: Int, val kbps: Int)

    // 0 is no cap: the profile's own.
    val LADDER = listOf(Step(0, 0), Step(1080, 6000), Step(720, 3000), Step(540, 1500), Step(360, 800))
    // Where a device reached peer to peer starts, before it has learned anything: 720p at 3 Mbit/s fits a 5 Mbit/s
    // upload with room for its own spikes.
    const val PEER_START = 2
    // The stream may use this much of what the link gives; the rest is room for a burst and the network's own.
    const val SHARE = 0.8
    // Stalls in a window that mean the step is too high, whatever the arithmetic says.
    const val STALLS = 2
    // Up only with this much room for the step gone to (its cap times this), and never sooner than UP_AFTER_SEC.
    const val UP_ROOM = 2.5
    const val UP_AFTER_SEC = 90.0
    // What a channel with no cap is taken to come at, for the room going up to it needs.
    const val FULL_KBPS = 12000
    // How often the player looks, how many of the latest fragments it judges by, and how far back stalls count.
    const val LOOK_EVERY_MS = 3000L
    const val FRAGS = 4
    const val STALL_WINDOW_MS = 30_000L

    data class Frag(val bytes: Long, val durationSec: Double, val loadMs: Long)
    data class Look(val frags: List<Frag>, val stalls: Int, val sinceChangeSec: Double)
    // The server's own limits for this viewer (the tune answer's quality.limits); 0 is none.
    data class Limits(val maxHeight: Int = 0, val maxKbps: Int = 0)

    // The ways a device reaches the server.
    const val HOME = "home"
    const val P2P = "p2p"
    const val RELAY = "relay"
    const val AWAY = "away"
    private val LINKS = setOf(HOME, P2P, RELAY, AWAY)

    private fun clamp(step: Int) = step.coerceIn(0, LADDER.size - 1)

    // The choice the server reads for a step (?quality=, as the player's quality menu writes it): h<height>-b<kbps>.
    fun stepChoice(step: Int): String {
        val s = LADDER[clamp(step)]
        return if (s.kbps > 0) "h${s.height}-b${s.kbps}" else ""
    }

    // The link, from what the tune answer says of it (quality.via, .away and .local):
    //   home   on the home network, peer to peer or not
    //   p2p    peer to peer from away, straight to the server
    //   relay  peer to peer through a relay
    //   away   away some other way (an address of the owner's, a reverse proxy)
    fun linkOf(via: String, away: Boolean, local: Boolean): String = when {
        local -> HOME
        via == "p2p-relay" -> RELAY
        via.startsWith("p2p") -> P2P
        away -> AWAY
        else -> HOME
    }

    // The step a channel starts on: the one this device settled on over this link, or the link's own.
    fun startStep(saved: Int?, link: String): Int {
        if (saved != null && saved in LADDER.indices) return saved
        return if (link == P2P || link == RELAY) PEER_START else 0
    }

    // The rate a stream comes at and what the link gave while loading it, in bits a second, from its last few
    // fragments.
    data class Rates(val stream: Double, val link: Double)

    fun rates(frags: List<Frag>): Rates {
        val bits = frags.sumOf { it.bytes * 8.0 }
        val sec = frags.sumOf { it.durationSec }
        val load = frags.sumOf { it.loadMs } / 1000.0
        return Rates(if (sec > 0) bits / sec else 0.0, if (load > 0) bits / load else 0.0)
    }

    // What a step really gets from a server with limits: the smaller of the two, where 0 is "none".
    private fun least(a: Int, b: Int) = if (a > 0 && b > 0) minOf(a, b) else maxOf(a, b)
    private fun got(step: Int, lim: Limits) = Step(least(LADDER[step].height, lim.maxHeight), least(LADDER[step].kbps, lim.maxKbps))
    private fun more(a: Int, b: Int) = (if (a > 0) a.toDouble() else Double.POSITIVE_INFINITY) > (if (b > 0) b.toDouble() else Double.POSITIVE_INFINITY)

    // The step to be on now: the same one, a lower one (a higher number) or a higher one.
    fun autoStep(step: Int, look: Look, limits: Limits = Limits()): Int {
        val at = clamp(step)
        if (look.frags.size < 3) return at
        val (stream, link) = rates(look.frags)
        val last = LADDER.size - 1
        if (at < last) {
            if (link > 0 && stream > SHARE * link) {
                // Straight to the first step the link carries.
                for (s in at + 1 until last) if (LADDER[s].kbps * 1000.0 <= SHARE * link) return s
                return last
            }
            if (look.stalls >= STALLS) return at + 1
        }
        if (at > 0 && look.stalls == 0 && look.sinceChangeSec >= UP_AFTER_SEC) {
            val now = got(at, limits)
            // The best step there's room for, that the server would really send more for.
            for (s in 0 until at) {
                val next = got(s, limits)
                if (!more(next.kbps, now.kbps) && !more(next.height, now.height)) continue
                if (link >= (if (next.kbps > 0) next.kbps else FULL_KBPS) * 1000.0 * UP_ROOM) return s
            }
        }
        return at
    }

    // Why a change was made, for the log.
    fun autoWhy(from: Int, to: Int, look: Look): String {
        if (to < from) return "room"
        val (stream, link) = rates(look.frags)
        return if (link > 0 && stream > SHARE * link) "the link" else "stalls"
    }

    // MARK: what this device keeps, as text (the steps, one for each link, as a JSON object)

    // The step kept for a link, from what was kept. Anything spoiled, or kept by an earlier build, is nothing.
    fun savedStep(kept: String?, link: String): Int? {
        val o = parse(kept) ?: return null
        return (o[link] as? JsonPrimitive)?.takeIf { !it.isString }?.intOrNull?.takeIf { it in LADDER.indices }
    }

    // What to keep once a link has settled on a step.
    fun withStep(kept: String?, link: String, step: Int): String {
        val o = parse(kept) ?: JsonObject(emptyMap())
        return buildJsonObject {
            for ((k, v) in o) if (k != link) put(k, v)
            put(link, JsonPrimitive(clamp(step)))
        }.toString()
    }

    // The link kept as the last one, or home.
    fun lastLink(kept: String?): String = kept?.takeIf { it in LINKS } ?: HOME

    private fun parse(kept: String?): JsonObject? =
        runCatching { json.parseToJsonElement(kept.orEmpty()).jsonObject }.getOrNull()
}

// The tune answer's quality: what the menu offers and how this viewer reaches the server (docs/CLIENT-API.md, Quality).
@kotlinx.serialization.Serializable
data class TunedQuality(
    val choice: String = "",
    val via: String = "",
    val away: Boolean = false,
    // The link underneath is across the home network, peer to peer or not (server 0.9). Grants nothing.
    val local: Boolean = false,
    val limits: TunedLimits? = null,
)

@kotlinx.serialization.Serializable
data class TunedLimits(val maxHeight: Int = 0, val maxKbps: Int = 0)
