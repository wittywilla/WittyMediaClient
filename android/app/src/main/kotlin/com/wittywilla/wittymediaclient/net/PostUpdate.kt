// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.Interceptor
import okhttp3.Response

// A server that was just updated and isn't ready until an admin finishes setting it up (the server's
// docs/CLIENT-API.md, "Post-update setup"; UPDATE-OOBE.md §4 in the plans). Its capabilities say
// `setupState: "post-update"`, and every app route but sign-in answers 503 with
// {"code": "post_update_required", "server": "<name>", "finishAt": "<web address>/setup/update"}.
object PostUpdate {
    const val STATE = "post-update"
    const val CODE = "post_update_required"
    const val PATH = "/setup/update"
    // How often the page asks whether setup is finished.
    const val CHECK_EVERY_MS = 15_000L

    // What the page shows: the server's name, and where an admin finishes.
    data class Blocked(val server: String = "", val finishAt: String = "")

    // From capabilities: the name, and /setup/update beside the setupURL it gives (http://host:port/setup).
    fun fromCapabilities(serverName: String, setupURL: String): Blocked {
        val url = setupURL.trim()
        val finish = if (url.startsWith("http://") || url.startsWith("https://")) url.trimEnd('/').removeSuffix("/setup") + PATH else ""
        return Blocked(serverName.filterNot { it.isISOControl() }.trim().take(NAME_MOST), finish)
    }

    // From a refused request's answer: the block, or null for any other answer.
    fun read(status: Int, contentType: String?, body: () -> String): Blocked? {
        if (status != 503 || contentType?.startsWith("application/json") != true) return null
        val o = runCatching { json.parseToJsonElement(body()).jsonObject }.getOrNull() ?: return null
        fun text(name: String) = runCatching { o[name]?.jsonPrimitive?.content }.getOrNull().orEmpty().filterNot { it.isISOControl() }.trim()
        if (text("code") != CODE) return null
        return Blocked(text("server").take(NAME_MOST), text("finishAt"))
    }

    // Where to finish, for the QR code and the words under it: the server's own web address (finishAt) when it is a
    // plain http(s) one, else the address this app reaches the server at, with /setup/update. One only this device can
    // open (the connection away from home's local address) becomes the server's first address at home.
    fun finishAddress(base: String, finishAt: String, home: List<String>): String {
        val given = finishAt.trim().toHttpUrlOrNull()?.takeIf { it.scheme == "http" || it.scheme == "https" }
        // One the server only knows itself by (127.0.0.1, localhost) is no use to anyone else: this app's own then.
        if (given != null && !isLocalHost(given.host)) {
            val root = given.newBuilder().encodedPath("/").query(null).fragment(null).build().toString().trimEnd('/')
            val path = given.encodedPath.takeIf { it != "/" } ?: PATH
            return tvCardAddress(root, path + (given.encodedQuery?.let { "?$it" } ?: ""), home)
        }
        return tvCardAddress(base, PATH, home)
    }

    private fun isLocalHost(host: String) = host == "localhost" || host.endsWith(".localhost") || host == "127.0.0.1" || host == "::1" || host == "[::1]"

    private const val NAME_MOST = 80
}

// Hears the 503 of a server in post-update setup on every request, as ScreenTimeTap hears screen time.
object PostUpdateTap : Interceptor {
    @Volatile
    var listener: ((PostUpdate.Blocked) -> Unit)? = null
    private const val MOST_BYTES = 16L * 1024

    override fun intercept(chain: Interceptor.Chain): Response {
        val response = chain.proceed(chain.request())
        val hears = listener ?: return response
        if (response.code != 503) return response
        PostUpdate.read(response.code, response.header("Content-Type")) {
            runCatching { response.peekBody(MOST_BYTES).string() }.getOrDefault("")
        }?.let(hears)
        return response
    }
}
