// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.tv

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.clearAndSetSemantics
import coil3.compose.AsyncImage
import com.wittywilla.wittymediaclient.net.GuideChannel
import com.wittywilla.wittymediaclient.net.LogoBug
import com.wittywilla.wittymediaclient.ui.LocalReduceMotion

// The channel's logo over the picture (LogoBugRules says when), as the server's page draws it (BugOverlay.tsx and
// bug.css): in a box the size of the picture itself, not its bars, its height a share of the picture's, 5% in from
// the corner, at the owner's opacity, fading in and out over half a second. A picture, not a control: the banner
// already names the channel, so screen readers skip it. With no logo for the channel, nothing.
@Composable
fun PictureBug(dress: TvDress, bug: LogoBug, channel: GuideChannel?, ownLogo: String?, shown: Boolean, aspect: Float) {
    val api = LocalTvApi.current
    val url = channel?.let { channelLogoUrl(api, dress, it, highlighted = false, onDark = true, always = true) }
        ?: ownLogo?.takeIf { it.startsWith("/") }?.let { runCatching { api.mediaUrl(it) }.getOrNull() }
        ?: return
    val reduce = LocalReduceMotion.current
    val alpha by animateFloatAsState(if (shown) bug.opacity.coerceIn(0, 100) / 100f else 0f, if (reduce) snap() else tween(500), label = "bug")
    BoxWithConstraints(Modifier.fillMaxSize().clearAndSetSemantics { }) {
        // A video is fitted whole, so on a screen of another shape it has bars: the box is the picture between them.
        val boxAspect = if (maxHeight.value > 0) maxWidth.value / maxHeight.value else 0f
        val (w, h) = when {
            aspect <= 0f || boxAspect <= 0f -> maxWidth to maxHeight
            aspect > boxAspect -> maxWidth to maxWidth / aspect
            else -> maxHeight * aspect to maxHeight
        }
        Box(Modifier.align(Alignment.Center).size(w, h)) {
            val unit = h / 100
            val size = unit * bug.size.coerceIn(1, 100)
            val (corner, inPicture) = when (bug.corner) {
                "top-left" -> Alignment.TopStart to Alignment.CenterStart
                "top-right" -> Alignment.TopEnd to Alignment.CenterEnd
                "bottom-left" -> Alignment.BottomStart to Alignment.CenterStart
                else -> Alignment.BottomEnd to Alignment.CenterEnd
            }
            AsyncImage(
                model = url, contentDescription = null, contentScale = ContentScale.Fit, alignment = inPicture,
                modifier = Modifier
                    .align(corner)
                    .padding(unit * 5)
                    .height(size)
                    .widthIn(max = size * 3)
                    .graphicsLayer { this.alpha = alpha },
            )
        }
    }
}
