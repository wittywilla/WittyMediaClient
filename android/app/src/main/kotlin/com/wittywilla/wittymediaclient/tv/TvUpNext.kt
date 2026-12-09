// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.tv

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.max
import androidx.compose.ui.unit.min
import coil3.compose.AsyncImage
import com.wittywilla.wittymediaclient.net.GuideChannel
import com.wittywilla.wittymediaclient.net.TvLook
import com.wittywilla.wittymediaclient.net.Tuned
import com.wittywilla.wittymediaclient.net.UpNextRules
import com.wittywilla.wittymediaclient.ui.LocalReduceMotion
import com.wittywilla.wittymediaclient.ui.LocalWords
import com.wittywilla.wittymediaclient.ui.ringOutside

// "Coming up next" over the live picture, drawn as the server's page draws it (web/src/pages/tv/TvPlayer.tsx, UpNextStrip
// and SqueezePromo, and tv.css's .ctv-upnext and .ctv-squeeze): the same in every app. Every size is a share of the
// player, as the page's are (its cqh and cqw), so it looks the same on a phone and on a TV. The rules of when are
// UpNextRules (net/UpNext.kt). The What's next screen between programmes needs nothing here: the server draws it into
// the stream.

// What the page's --on-image is: words over the picture's dark.
private val OnImage = Color.White

// The picture's own dark, that everything here sits on: rgb(8 10 16).
private val PictureDark = Color(8, 10, 16)

// The page's --r-sm and --r-xs at its theme radius (10): the strip's corners and the art's.
private const val R_SM = 6f
private const val R_XS = 4f

// How small the picture gets over the end credits, and the point of the screen it shrinks towards (its top right).
private const val SQUEEZE_SCALE = 0.42f
private const val SQUEEZE_X = 0.96f
private const val SQUEEZE_Y = 0.06f

// The page's cubic-bezier(.2, .8, .2, 1), the design's "out" easing, and ease-out.
private val EaseOut = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)
private val CssEaseOut = CubicBezierEasing(0f, 0f, 0.58f, 1f)

// The channel's own colour pushed from the look's background, as the page's channelVars, else the look's accent; and
// the words that read on it.
data class UpNextColours(val accent: Color, val onAccent: Color)

fun upNextColours(dress: TvDress, info: Tuned?): UpNextColours {
    val c = dress.look.colours
    val accent = TvLook.channelAccent(info?.accent, c.bg) ?: TvLook.solid(c.accent)
    return UpNextColours(tvColour(accent), tvColour(TvLook.readableOn(TvLook.solid(accent))))
}

// Type in the look's family at a size measured off the player.
@Composable
private fun type(dress: TvDress, size: Dp, weight: FontWeight = W.Regular, tabular: Boolean = false): TextStyle {
    val d = LocalDensity.current
    return dress.font(10f, weight, tabular = tabular).copy(fontSize = with(d) { size.toSp() })
}

private fun clamp(low: Dp, v: Dp, high: Dp): Dp = max(low, min(v, high))

// "Up next": a strip along the bottom of the picture naming the next programme, by its logo where the library has one,
// with when it starts and the channel's logo. Centred, so a logo in either bottom corner stays clear. `at` is the
// moment this showing went up: each showing comes in afresh.
@Composable
fun UpNextStrip(dress: TvDress, info: Tuned, channel: GuideChannel?, at: Long) {
    val next = info.next ?: return
    val plan = info.upNext ?: return
    val api = LocalTvApi.current
    val words = LocalWords.current
    val reduce = LocalReduceMotion.current
    val colours = upNextColours(dress, info)
    val art = UpNextRules.art(plan)
    var broken by remember(at) { mutableStateOf(false) }
    val pic = art.kind != UpNextRules.ArtKind.Title && !broken
    val come = remember(at) { Animatable(if (reduce) 1f else 0f) }
    LaunchedEffect(at) { if (!reduce) come.animateTo(1f, tween(450, easing = CssEaseOut)) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val h = maxHeight / 100
        val w = maxWidth / 100
        val height = clamp(dress.pt(48), h * 11, dress.pt(130))
        val border = h * 0.6f
        val corner = RoundedCornerShape(dress.pt(R_SM))
        val density = LocalDensity.current
        Row(
            Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = h * 7)
                .graphicsLayer {
                    alpha = come.value
                    translationY = (1 - come.value) * with(density) { (h * 2).toPx() }
                }
                .widthIn(max = min(w * 66, dress.pt(1100)))
                .height(height)
                .shadow(h * 3, corner, ambientColor = Color.Black.copy(alpha = 0.68f), spotColor = Color.Black.copy(alpha = 0.68f))
                .clip(corner)
                .background(Brush.horizontalGradient(listOf(PictureDark.copy(alpha = 0.92f), PictureDark.copy(alpha = 0.78f))))
                // The channel's colour along the foot, under everything else, as the page's border.
                .drawBehind { drawRect(colours.accent, Offset(0f, size.height - border.toPx()), Size(size.width, border.toPx())) }
                .padding(bottom = border, end = h * 2)
                .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(h * 2),
        ) {
            Box(Modifier.fillMaxHeight().background(colours.accent).padding(horizontal = h * 2.2f), contentAlignment = Alignment.Center) {
                Text(
                    words["tvUpNext"].orEmpty().uppercase(), color = colours.onAccent, maxLines = 1, overflow = TextOverflow.Ellipsis, softWrap = false,
                    style = type(dress, clamp(dress.pt(12), h * 2.6f, dress.pt(30)), W.Heavy).copy(letterSpacing = 0.06.em),
                )
            }
            if (pic) {
                val logo = art.kind == UpNextRules.ArtKind.Logo
                AsyncImage(
                    model = runCatching { api.mediaUrl(art.src) }.getOrNull(), contentDescription = next.title, contentScale = ContentScale.Fit,
                    onError = { broken = true },
                    modifier = Modifier
                        .fillMaxHeight(0.78f)
                        .then(if (logo) Modifier.widthIn(max = h * 26) else Modifier.aspectRatio(2f / 3f).clip(RoundedCornerShape(dress.pt(R_XS)))),
                )
            }
            Column(Modifier.weight(1f, fill = false)) {
                if (!pic || art.kind == UpNextRules.ArtKind.Poster) {
                    Text(next.title, color = OnImage, maxLines = 1, overflow = TextOverflow.Ellipsis, style = type(dress, clamp(dress.pt(14), h * 3.4f, dress.pt(40)), W.Bold))
                }
                Text(
                    (next.sub?.takeIf { it.isNotEmpty() }?.let { "$it · " } ?: "") + tvClock(next.start), color = OnImage.copy(alpha = 0.9f),
                    maxLines = 1, overflow = TextOverflow.Ellipsis, style = type(dress, clamp(dress.pt(11), h * 2.4f, dress.pt(28)), tabular = true),
                )
            }
            Box(
                Modifier
                    .fillMaxHeight(0.55f)
                    // A hairline before the channel, on the strip's dark.
                    .drawBehind { drawRect(Color.White.copy(alpha = 0.25f), Offset.Zero, Size(1.dp.toPx(), size.height)) }
                    .padding(start = h * 2),
                contentAlignment = Alignment.Center,
            ) {
                ChannelMark(dress, channel, info, colours, Modifier.fillMaxHeight().widthIn(max = h * 16), type(dress, clamp(dress.pt(14), h * 3f, dress.pt(34)), W.Bold), numberOnly = true)
            }
        }
    }
}

// The channel's logo, as tall as it's given; without one its number (and name), as the page's ChannelLogo fallback.
@Composable
private fun ChannelMark(dress: TvDress, channel: GuideChannel?, info: Tuned, colours: UpNextColours, modifier: Modifier, style: TextStyle, numberOnly: Boolean) {
    val url = channel?.let { channelLogoUrl(LocalTvApi.current, dress, it, highlighted = false, onDark = true) }
    if (url != null) {
        AsyncImage(model = url, contentDescription = channel.name, contentScale = ContentScale.Fit, alignment = if (numberOnly) Alignment.Center else Alignment.CenterStart, modifier = modifier)
        return
    }
    val number = info.number ?: channel?.number.orEmpty()
    val name = info.name ?: channel?.name.orEmpty()
    Text(
        if (numberOnly) number else "$number $name".trim(), color = if (numberOnly) colours.accent else OnImage,
        maxLines = 1, overflow = TextOverflow.Ellipsis, softWrap = false, style = style,
    )
}

// Squeeze-back: how far the picture has gone into its box (0 full screen, 1 in the box), as the page's transition.
@Composable
fun squeezeAmount(squeezed: Boolean): Float {
    val reduce = LocalReduceMotion.current
    val k by animateFloatAsState(if (squeezed) 1f else 0f, if (reduce) snap() else tween(700, easing = EaseOut), label = "squeeze")
    return k
}

// The live picture, shrunk by k towards the top right into a box framed in the channel's colour, over the channel's
// dark (the page's .ctv-squeezed). The picture is laid out smaller, not scaled: a surface view can't be scaled. Its
// place in the composition never changes, so the player's view is never made again.
@Composable
fun SqueezeFrame(dress: TvDress, k: Float, colours: UpNextColours, picture: @Composable (Modifier) -> Unit) {
    val glow = lerpColour(PictureDark, colours.accent, 0.35f)
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .then(if (k > 0f) Modifier.drawBehind { squeezeDark(glow) } else Modifier),
    ) {
        val f = 1 - (1 - SQUEEZE_SCALE) * k
        val density = LocalDensity.current
        val x = with(density) { (maxWidth * (SQUEEZE_X * (1 - f))).roundToPx() }
        val y = with(density) { (maxHeight * (SQUEEZE_Y * (1 - f))).roundToPx() }
        // Its corners, frame and shadow shrink with it, as the page's transform scales them.
        val shape = RoundedCornerShape(dress.pt(6) * f)
        Box(
            Modifier
                .offset { IntOffset(x, y) }
                .size(maxWidth * f, maxHeight * f)
                .then(
                    if (k > 0f) {
                        Modifier
                            .shadow(dress.pt(40) * f * k, shape, clip = false, ambientColor = Color.Black.copy(alpha = 0.6f), spotColor = Color.Black.copy(alpha = 0.6f))
                            .ringOutside(shape, colours.accent.copy(alpha = k), 0.dp, dress.pt(3) * f)
                    } else {
                        Modifier
                    },
                ),
        ) {
            picture(Modifier.fillMaxSize())
        }
    }
}

// The page's radial-gradient(120% 120% at 0% 100%, the channel's colour in the dark, the dark at 70%): an ellipse from
// the bottom left corner reaching 1.2 times the screen each way.
private fun androidx.compose.ui.graphics.drawscope.DrawScope.squeezeDark(glow: Color) {
    val rx = 1.2f * size.width
    val ry = 1.2f * size.height
    val tall = size.height * rx / ry
    scale(scaleX = 1f, scaleY = ry / rx, pivot = Offset(0f, size.height)) {
        drawRect(
            Brush.radialGradient(0f to glow, 0.7f to PictureDark, center = Offset(0f, size.height), radius = rx),
            topLeft = Offset(0f, size.height - tall), size = Size(size.width, tall),
        )
    }
}

private fun lerpColour(a: Color, b: Color, t: Float) = Color(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)

// While the end credits roll in their box (top right), the rest of the screen says what's on next, as stations did.
// `lift` is how high the player's own banner or Dock reaches from the foot of the screen while it shows: the promo
// moves up out of its way, and the channel's name gives way to the banner's.
@Composable
fun SqueezePromo(dress: TvDress, info: Tuned, channel: GuideChannel?, lift: Dp?) {
    val next = info.next ?: return
    val plan = info.upNext ?: return
    val api = LocalTvApi.current
    val words = LocalWords.current
    val reduce = LocalReduceMotion.current
    val colours = upNextColours(dress, info)
    val art = UpNextRules.art(plan)
    var broken by remember { mutableStateOf(false) }
    val come = remember { Animatable(if (reduce) 1f else 0f) }
    LaunchedEffect(Unit) { if (!reduce) come.animateTo(1f, tween(700, easing = CssEaseOut)) }
    val chAlpha by animateFloatAsState(if (lift == null) 1f else 0f, if (reduce) snap() else tween(200), label = "squeezeChannel")
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .graphicsLayer { alpha = come.value }
            .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
    ) {
        val h = maxHeight / 100
        val w = maxWidth / 100
        val foot by animateDpAsState(max(h * 9, lift ?: 0.dp), if (reduce) snap() else tween(200), label = "squeezeFoot")
        val shadow = Shadow(Color.Black.copy(alpha = 0.6f), Offset.Zero, with(LocalDensity.current) { (h * 0.5f).toPx() })
        Box(Modifier.padding(start = w * 6, top = h * 7).height(h * 9).graphicsLayer { alpha = chAlpha }, contentAlignment = Alignment.CenterStart) {
            ChannelMark(dress, channel, info, colours, Modifier.fillMaxHeight().widthIn(max = w * 30), type(dress, h * 4, W.Bold), numberOnly = false)
        }
        Column(
            Modifier.align(Alignment.BottomStart).padding(start = w * 6, bottom = foot).width(w * 46),
            verticalArrangement = Arrangement.spacedBy(h * 1.2f),
        ) {
            Text(
                words["tvUpNext"].orEmpty().uppercase(), color = colours.onAccent, maxLines = 1, overflow = TextOverflow.Ellipsis, softWrap = false,
                style = type(dress, h * 3, W.Heavy).copy(letterSpacing = 0.08.em),
                modifier = Modifier.background(colours.accent, RoundedCornerShape(dress.pt(R_XS))).padding(horizontal = h * 1.6f, vertical = h * 0.6f),
            )
            if (art.kind == UpNextRules.ArtKind.Logo && !broken) {
                AsyncImage(
                    model = runCatching { api.mediaUrl(art.src) }.getOrNull(), contentDescription = next.title, contentScale = ContentScale.Fit,
                    alignment = Alignment.BottomStart, onError = { broken = true }, modifier = Modifier.heightIn(max = h * 22),
                )
            } else {
                Text(next.title, color = OnImage, maxLines = 2, overflow = TextOverflow.Ellipsis, style = type(dress, h * 7, W.Heavy).copy(lineHeight = 1.05.em, shadow = shadow))
            }
            next.sub?.takeIf { it.isNotEmpty() }?.let {
                Text(it, color = OnImage.copy(alpha = 0.9f), maxLines = 1, overflow = TextOverflow.Ellipsis, style = type(dress, h * 3.4f))
            }
            Text(tvClock(next.start), color = colours.accent, maxLines = 1, overflow = TextOverflow.Ellipsis, style = type(dress, h * 5, W.Heavy, tabular = true))
        }
        // The poster, bottom right: what the strip's art was, or beside a logo, the poster too. It keeps below the box
        // the picture is in, smaller if the banner leaves it less room.
        val poster = when {
            art.kind == UpNextRules.ArtKind.Poster && !broken -> art.src
            art.kind == UpNextRules.ArtKind.Logo -> plan.poster
            else -> null
        }
        val boxFoot = maxHeight * (SQUEEZE_Y * (1 - SQUEEZE_SCALE) + SQUEEZE_SCALE)
        val posterH = min(h * 42, maxHeight - boxFoot - foot - h * 2)
        if (!poster.isNullOrEmpty() && posterH > h * 12) {
            AsyncImage(
                model = runCatching { api.mediaUrl(poster) }.getOrNull(), contentDescription = null, contentScale = ContentScale.Crop,
                onError = { if (art.kind == UpNextRules.ArtKind.Poster) broken = true },
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(end = w * 6, bottom = foot)
                    .height(posterH)
                    .aspectRatio(2f / 3f)
                    .shadow(h * 3, RoundedCornerShape(dress.pt(4)), ambientColor = Color.Black.copy(alpha = 0.6f), spotColor = Color.Black.copy(alpha = 0.6f))
                    .clip(RoundedCornerShape(dress.pt(4))),
            )
        }
    }
}
