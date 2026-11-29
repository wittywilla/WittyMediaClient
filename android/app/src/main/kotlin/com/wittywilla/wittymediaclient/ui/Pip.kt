// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.ui

import android.app.Activity
import android.app.PictureInPictureParams
import android.os.Build
import android.util.Rational
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

// Picture in picture on a phone or tablet: a film playing full screen carries on in a small window when the person
// goes Home or to another app, as other streaming apps do. Closing the small window stops the film with its place
// kept (the app's ON_STOP, App.kt); tapping it comes back to the player. Not on a TV, and not from the mini player.
object Pip {
    // The picture's shape while a film plays full screen, or null when nothing should go into a small window.
    @Volatile
    var shape: (() -> Pair<Int, Int>?)? = null

    // In the small window now: the player draws the picture alone.
    var active by mutableStateOf(false)

    // Android takes 1:2.39 to 2.39:1; a picture outside that is brought to its edge.
    fun ratio(width: Int, height: Int): Rational? {
        if (width <= 0 || height <= 0) return null
        val r = width.toDouble() / height
        return when {
            r > MOST -> Rational(239, 100)
            r < 1 / MOST -> Rational(100, 239)
            else -> Rational(width, height)
        }
    }

    // From the activity, when the person is leaving it (Home, Recents, another app).
    fun leaving(activity: Activity) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val (w, h) = shape?.invoke() ?: return
        val r = ratio(w, h) ?: return
        runCatching { activity.enterPictureInPictureMode(PictureInPictureParams.Builder().setAspectRatio(r).build()) }
    }

    private const val MOST = 2.39
}
