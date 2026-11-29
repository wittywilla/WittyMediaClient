// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

// WittyTV's routes: live channels, the guide, recordings, reminders, logos and the account's look. The same calls
// Apple TV makes (WittyKit's WittyClient.swift), on this app's own connection.

private suspend inline fun <reified T> Api.read(path: String): T = json.decodeFromString(call("GET", path))

// A plain list, which a Go nil sends as null.
private suspend inline fun <reified T> Api.readList(path: String): List<T> = json.decodeFromString<List<T>?>(call("GET", path)).orEmpty()

// A channel to watch. `streamToken` puts a short-lived pass in the stream's address, as the page's player has it.
// `quality` is the step Auto asks for (LiveAuto.kt), "" for the channel as the profile has it.
suspend fun Api.tune(key: String, viewer: String, quality: String = ""): Tuned =
    read(withQuality("/tv/${GuideRules.pathPart(key)}/tune?streamToken=1&viewer=${GuideRules.pathPart(viewer)}", quality))

// This player has left the channel, so the server can stop a stream nobody watches. A start-over stream (shift) is
// this viewer's alone, so it stops at once. `quality` names the stream left, as it may be one of its own.
suspend fun Api.leaveChannel(key: String, viewer: String, shift: Boolean = false, quality: String = "") {
    call("POST", withQuality(TimeShiftRules.leavePath(key, viewer, shift), quality), "{}")
}

// A request that starts or leaves a stream, with the viewer's choice of size and rate (?quality=, as the server reads
// it from a player that sends no X-WMS-Quality header).
fun withQuality(path: String, quality: String): String =
    if (quality.isEmpty()) path else path + (if ('?' in path) "&" else "?") + "quality=" + GuideRules.queryValue(quality)

// A library channel from a moment (from, Unix seconds; null for the start of the programme on now), on a stream of
// this viewer's own; a tuner channel from its archive. 409: that moment is live.
suspend fun Api.startOver(key: String, from: Long?, viewer: String, quality: String = ""): Tuned =
    read(withQuality(TimeShiftRules.path(key, from, viewer), quality))

// A library channel's programme and breaks at a moment. Starts nothing.
suspend fun Api.timeline(key: String, at: Long): Timeline = read("/tv/${GuideRules.pathPart(key)}/timeline?at=$at")

// A page of the guide's channels with their schedule: see GuidePaging.query.
suspend fun Api.guidePage(query: String): Guide = read(query)

// Every channel's number and name, for going through them without the schedule.
suspend fun Api.lineup(): Guide = read("/guide?list=1&limit=20000")

// A day of one channel's schedule.
suspend fun Api.guideDay(key: String, from: Long): List<GuideProgramme> =
    read<Guide>("/guide?from=$from&hours=24&limit=1&channel=${GuideRules.queryValue(key)}").channels.firstOrNull()?.programmes.orEmpty()

// What's coming up that matches some words.
suspend fun Api.searchGuide(words: String, days: Int = 7): List<GuideHit> {
    val trimmed = words.trim().take(200)
    if (trimmed.length < 2) return emptyList()
    return readList("/guide/search?q=${GuideRules.queryValue(trimmed)}&days=$days&limit=60")
}

suspend fun Api.setFavourite(key: String, on: Boolean) {
    call(if (on) "PUT" else "DELETE", "/tv/favourites/${GuideRules.pathPart(key)}", if (on) "{}" else null)
}

suspend fun Api.recordings(): List<Recording> = readList("/recordings")
suspend fun Api.recordingRules(): List<RecordingRule> = readList("/recording-rules")

@Serializable
private data class RecordAsk(val channel: String, val title: String, val sub: String?, val start: Long, val stop: Long)

@Serializable
private data class SeriesAsk(val channel: String, val title: String)

@Serializable
private data class ReminderAsk(val channel: String, val title: String, val sub: String?, val start: Long, val end: Long)

// Records one programme of a tuner channel.
suspend fun Api.record(channel: String, title: String, sub: String?, start: Long, stop: Long) {
    call("POST", "/recordings", json.encodeToString(RecordAsk.serializer(), RecordAsk(channel, title, sub, start, stop)))
}

// Cancels one to come, or takes a finished one off the list. Only an administrator can delete its file too.
suspend fun Api.removeRecording(id: Long, deleteFile: Boolean = false) {
    call("DELETE", "/recordings/$id" + if (deleteFile) "?deleteFile=1" else "")
}

// Records every airing of a title on a channel.
suspend fun Api.recordSeries(channel: String, title: String) {
    call("POST", "/recording-rules", json.encodeToString(SeriesAsk.serializer(), SeriesAsk(channel, title)))
}

// A recording's options: minutes before and after.
@Serializable
private data class PaddedRecordAsk(
    val channel: String,
    val title: String,
    val sub: String?,
    val start: Long,
    val stop: Long,
    val padBefore: Int,
    val padAfter: Int,
)

// A series' options.
@Serializable
data class SeriesOptions(
    val anyChannel: Boolean = false,
    val newOnly: Boolean = false,
    val keep: Int = 0,
    val padBefore: Int = 0,
    val padAfter: Int = 0,
)

@Serializable
private data class SeriesAskWith(
    val channel: String,
    val title: String,
    val anyChannel: Boolean,
    val newOnly: Boolean,
    val keep: Int,
    val padBefore: Int,
    val padAfter: Int,
)

// Records one programme, starting and ending a few minutes either side of it.
suspend fun Api.record(channel: String, title: String, sub: String?, start: Long, stop: Long, padBefore: Int, padAfter: Int) {
    val ask = PaddedRecordAsk(channel, title, sub, start, stop, DvrRules.pad(padBefore), DvrRules.pad(padAfter))
    call("POST", "/recordings", json.encodeToString(PaddedRecordAsk.serializer(), ask))
}

// Records a title with its options.
suspend fun Api.recordSeries(channel: String, title: String, options: SeriesOptions) {
    val o = options
    val ask = SeriesAskWith(channel, title, o.anyChannel, o.newOnly, DvrRules.keep(o.keep), DvrRules.pad(o.padBefore), DvrRules.pad(o.padAfter))
    call("POST", "/recording-rules", json.encodeToString(SeriesAskWith.serializer(), ask))
}

// Changes a series' options.
suspend fun Api.changeRecordingRule(id: Long, options: SeriesOptions) {
    val o = options.copy(keep = DvrRules.keep(options.keep), padBefore = DvrRules.pad(options.padBefore), padAfter = DvrRules.pad(options.padAfter))
    call("PUT", "/recording-rules/$id", json.encodeToString(SeriesOptions.serializer(), o))
}

suspend fun Api.removeRecordingRule(id: Long) {
    call("DELETE", "/recording-rules/$id")
}

suspend fun Api.reminders(): List<TvReminder> = readList("/tv/reminders")

suspend fun Api.addReminder(channel: String, title: String, sub: String?, start: Long, end: Long): TvReminder =
    json.decodeFromString(call("POST", "/tv/reminders", json.encodeToString(ReminderAsk.serializer(), ReminderAsk(channel, title, sub, start, end))))

suspend fun Api.removeReminder(id: Long) {
    call("DELETE", "/tv/reminders/$id")
}

// Channel sets (/tv-sets): which channels the guide shows, in which order.
suspend fun Api.channelSets(): ChannelSets = read("/tv-sets")

suspend fun Api.channelSet(id: String): ChannelSetDetail = read("/tv-sets/${setPath(id)}")

private fun setPath(id: String): String = GuideRules.pathPart(SetRules.number(id) ?: id)

// A new set of this account's own; `shared` (an administrator's) shows it to every profile.
suspend fun Api.makeChannelSet(name: String, channels: List<String>, shared: Boolean): ChannelSet {
    val body = buildJsonObject {
        put("name", name.trim())
        put("channels", buildJsonArray { channels.forEach { add(JsonPrimitive(it)) } })
        put("shared", shared)
    }
    return json.decodeFromString(call("POST", "/tv-sets", body.toString()))
}

// Changes any of a set's name, channels (all of them, in their order) and sharing.
suspend fun Api.changeChannelSet(id: String, name: String? = null, channels: List<String>? = null, shared: Boolean? = null) {
    val body = buildJsonObject {
        if (name != null) put("name", name.trim())
        if (channels != null) put("channels", buildJsonArray { channels.forEach { add(JsonPrimitive(it)) } })
        if (shared != null) put("shared", shared)
    }
    call("PUT", "/tv-sets/${setPath(id)}", body.toString())
}

// Adds some channels to a set and takes others out, leaving the rest where they are.
suspend fun Api.changeSetChannels(id: String, adding: List<String>, removing: List<String> = emptyList()) {
    val body = buildJsonObject {
        put("add", buildJsonArray { adding.forEach { add(JsonPrimitive(it)) } })
        put("remove", buildJsonArray { removing.forEach { add(JsonPrimitive(it)) } })
    }
    call("POST", "/tv-sets/${setPath(id)}/channels", body.toString())
}

suspend fun Api.removeChannelSet(id: String) {
    call("DELETE", "/tv-sets/${setPath(id)}")
}

// This account's order of the custom sets it sees.
suspend fun Api.orderChannelSets(ids: List<String>) {
    val body = buildJsonObject { put("ids", buildJsonArray { ids.forEach { add(JsonPrimitive(it)) } }) }
    call("PUT", "/tv-sets/order", body.toString())
}

// Every channel of a set (or those matching `q`), with only what the picker and dialling need.
suspend fun Api.liteChannels(set: String?, q: String = "", limit: Int = 20000): Guide = read(GuidePaging.liteQuery(set, q, limit))

// Where a channel (a number or a key) is in a set, after `q`: -1 when it isn't there.
suspend fun Api.locateChannel(set: String?, q: String, wanted: String): Int =
    read<Guide>(GuidePaging.liteQuery(set, q, limit = 1, locate = wanted)).located ?: -1

// A programme from its start, on a channel that keeps an archive: the same answer as tune.
suspend fun Api.catchup(key: String, programme: GuideProgramme, viewer: String, quality: String = ""): Tuned =
    read(withQuality(CatchupRules.path(key, programme, viewer), quality))

@Serializable
private data class LogoAnswer(val logos: List<LogoInfo>? = null)

// What the logo service has for some networks or studios, in one request.
suspend fun Api.lookupLogos(brands: List<GuideBrand>): List<LogoInfo> {
    val body = buildJsonObject {
        put("logos", buildJsonArray { brands.take(200).forEach { add(buildJsonObject { put("kind", it.kind); put("name", it.name) }) } })
    }
    return json.decodeFromString<LogoAnswer>(call("POST", "/logos/lookup", body.toString())).logos.orEmpty()
}

// A logo's picture, white for a dark background, dark for a light one, or as it is for one on a plate.
fun Api.logoImageUrl(logo: LogoInfo, variant: String): String? {
    val id = logo.id ?: return null
    return runCatching { mediaUrl("/api/logos/$id/image?variant=${GuideRules.queryValue(variant)}&v=${logo.version ?: 0}") }.getOrNull()
}

@Serializable
private data class Notice(val text: String = "")

@Serializable
private data class Notices(val notices: Map<String, Notice>? = null)

// The short legal notices by kind (`tv`, `logos`, `logosBrief` and so on): the same words everywhere.
suspend fun Api.legalNotices(): Map<String, String> = read<Notices>("/legal/notices").notices.orEmpty().mapValues { it.value.text }

@Serializable
private data class SuggestingTheme(val other: Map<String, String>? = null)

// What the server's theme suggests for WittyTV, from its tokens: the page reads the same from its CSS.
suspend fun Api.themeSuggestsTv(themeId: String): String? =
    read<SuggestingTheme>("/themes/${GuideRules.pathPart(themeId)}/tokens.json").other?.get("tv-theme")

// GET /me/ui as it is: every interface choice the account has, for reading one and keeping the rest.
suspend fun Api.rawUi(): JsonObject = runCatching { json.parseToJsonElement(call("GET", "/me/ui")).jsonObject }.getOrDefault(JsonObject(emptyMap()))

// Changes some of this account's WittyTV choices, and keeps everything else in /me/ui as it was, as the page does: the
// server keeps an account's interface choices whole. A null takes a choice away.
suspend fun Api.saveTvLook(change: Map<String, JsonElement?>) {
    val ui = json.parseToJsonElement(call("GET", "/me/ui")) as? JsonObject ?: JsonObject(emptyMap())
    val look = (ui["tvLook"] as? JsonObject)?.toMutableMap() ?: mutableMapOf()
    for ((key, value) in change) {
        if (value == null || value is JsonNull) look.remove(key) else look[key] = value
    }
    val whole = ui.toMutableMap()
    whole["tvLook"] = JsonObject(look)
    call("PUT", "/me/ui", JsonObject(whole).toString())
}

// The server's error words, or a plain fallback: what Apple TV says too.
fun problemText(e: Throwable, fallback: String): String = (e as? ApiError)?.message?.takeIf { it.isNotEmpty() } ?: fallback

// One programme in full, for More info: `start` is a moment in it, Unix seconds.
suspend fun Api.programmeInfo(key: String, start: Long): JsonObject =
    json.parseToJsonElement(call("GET", "/tv/${GuideRules.pathPart(key)}/programme?start=$start")) as JsonObject
