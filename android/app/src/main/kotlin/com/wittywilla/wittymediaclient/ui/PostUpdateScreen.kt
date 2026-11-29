// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import com.wittywilla.wittymediaclient.data.fill
import com.wittywilla.wittymediaclient.net.PostUpdate
import kotlinx.coroutines.delay

// "{Server} was just updated": the server is up, but an admin has to finish setting it up (its Modules step) before
// anyone can use it (UPDATE-OOBE.md §4). Full screen and standalone, over everything, with no way to dismiss it: it
// asks every 15 seconds and carries on by itself once setup is done. An admin is also shown where to finish, with a
// QR code: setup itself is on a computer, as phone and TV stay simple. On a TV, two controls only: Check again and
// Choose another server.
@Composable
fun PostUpdateScreen(nav: Nav, s: Map<String, String>) {
    val blocked = nav.postUpdate ?: return
    val admin = nav.me?.isAdmin == true
    val tv = LocalMetrics.current.tv
    val name = blocked.server.ifEmpty { nav.brandName }.ifEmpty { "Your server" }
    var round by remember { mutableIntStateOf(0) }
    var checking by remember { mutableStateOf(false) }
    LaunchedEffect(round) {
        if (round > 0) {
            checking = true
            nav.checkPostUpdate()
            checking = false
        }
        delay(PostUpdate.CHECK_EVERY_MS)
        round++
    }
    BackHandler { /* nothing to go back to until setup is done; Choose another server is the way out */ }
    val base = remember(blocked) { runCatching { nav.app.api.mediaUrl("/") }.getOrDefault("").trimEnd('/') }
    val finish = remember(blocked, base) { if (base.isEmpty() && blocked.finishAt.isEmpty()) "" else PostUpdate.finishAddress(base, blocked.finishAt, emptyList()) }
    // Words from the shared strings once they're there; these until then.
    fun say(key: String, english: String) = s[key]?.takeIf { it.isNotEmpty() } ?: english
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).safeDrawingPadding()) {
        DesignPage(
            fill(say("postUpdateTitle", "{name} was just updated"), "name" to name), Modifier.weight(1f),
            lead = say("postUpdateLead", "An admin needs to finish setting it up before you can use it. This page will carry on by itself once they have."),
            tag = "post-update", centred = true, top = { Lockup(nav.brandName, nav.brandLogo) },
            actions = {
                // A TV has Check again (focused first) beside the way out; a phone checks by itself and has the way out.
                if (tv) WittyButton(say("postUpdateCheck", "Check again"), { round++ }, kind = ButtonKind.Primary, tall = true, busy = checking, requestFocus = true, focusKey = "post-update-check")
                WittyButton(say("postUpdateOther", "Choose another server"), { nav.changeServer() }, kind = if (tv) ButtonKind.Secondary else ButtonKind.Primary, tall = true, requestFocus = !tv, focusKey = "post-update-other")
            },
        ) {
            if (admin && finish.isNotEmpty()) {
                DesignSection(say("postUpdateFinish", "Finish setup on a computer")) {
                    DesignNote(say("postUpdateFinishHint", "Open this address in a web browser, or scan the code with a phone, and sign in as an admin."))
                    QrCard(finish, "", size = if (LocalMetrics.current.tv) 320 else null)
                    Text(
                        finish, color = LocalExtraColours.current.accentText, fontSize = LocalDesignSizes.current.body, fontWeight = FontWeight.Bold,
                        modifier = Modifier.semantics { contentDescription = fill(say("postUpdateFinishAt", "Finish setup at {address}"), "address" to finish) },
                    )
                }
            }
        }
    }
}
