// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.games

import android.content.Context
import android.hardware.display.DisplayManager
import android.view.Display
import android.os.Handler
import android.os.Looper
import android.view.Surface
import androidx.core.content.edit
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.wittywilla.wittymediaclient.WittyApp
import com.wittywilla.wittymediaclient.diag.ClientLog
import com.wittywilla.wittymediaclient.net.ApiError
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.IOException
import java.util.UUID

// One game being played: started on the server, its stream shown here, its controls sent back, and saved and
// stopped at the end (the server's docs/GAMING-API.md, "Playing a game" and "What a TV app must build itself").

// How a game starts: from the beginning, from the automatic save, from a slot (as the website's ?slot=), or with
// the defaults only (no cheats, no patches).
// A seat in someone else's game: `invite` (an invite to accept first) or `join` (the game's session), and `me`, this
// account, whose seat is given up on leaving. Their game goes on.
data class GameStart(val resume: Boolean, val slot: Int? = null, val safeMode: Boolean = false, val invite: String = "", val join: String = "", val me: Long = 0) {
    val joined: Boolean get() = invite.isNotEmpty() || join.isNotEmpty()
}

// The steps on the way to the first picture, as the website's loading screen names them.
enum class GameStage(val words: String) {
    Prepare("Getting the game ready"),
    Start("Starting the console"),
    Connect("Connecting to this device"),
    Picture("Waiting for the first picture"),
    Playing(""),
}

data class GameProblem(val title: String, val body: String, val retry: Boolean = true, val defaults: Boolean = false)

// The pages of the game menu.
enum class GameMenu { Main, Save, Load, Controllers, More, Discs, Connection }

private const val RECONNECT_WINDOW_MS = 55_000L
private const val TOAST_MS = 3_000L

// A stream to connect to directly, without the server's game routes: only for testing against a version 2 stand-in on
// this machine (the debug build's StandInActivity). The controls still come from the server the app is signed in to.
data class DirectStream(val endpoint: StreamEndpoint, val console: String, val title: String)

class GamePlay(
    private val app: WittyApp,
    val gameId: Long,
    private var start: GameStart,
    val isTv: Boolean,
    private val scope: CoroutineScope,
    private val direct: DirectStream? = null,
) {
    val api = GamesApi(app.api)
    // A seat in someone else's game: leaving gives up the seat rather than saving and stopping it.
    val joined: Boolean get() = start.joined
    private val main = Handler(Looper.getMainLooper())
    val input = GameInput(app, scope, isTv)
    private var sound = GameSound(soundLatencySeconds("lowest"))

    // The picture: H.264 decoded on its own thread, or a JPEG a frame. Each says when a picture reaches the screen.
    @Volatile
    private var gotPicture = false
    private val video = H264Player(onPicture = ::pictureArrived, needKeyframe = { transport?.requestKeyframe() })
    private val jpeg = JpegPlayer(onPicture = ::pictureArrived)

    var stage by mutableStateOf(GameStage.Prepare)
        private set
    var unpacked by mutableStateOf<Float?>(null)
        private set
    var problem by mutableStateOf<GameProblem?>(null)
        private set
    var item by mutableStateOf<GameItem?>(null)
        private set
    var session by mutableStateOf<GameSession?>(null)
        private set
    var settings by mutableStateOf(GameSettings.NONE)
        private set
    var controls by mutableStateOf<GameControls?>(null)
        private set
    var consoleName by mutableStateOf("")
        private set

    // The picture's shape and turn, as the game says and changes them.
    var aspect by mutableDoubleStateOf(4.0 / 3.0)
        private set
    var frameSize by mutableStateOf(256 to 240)
        private set
    var turns by mutableIntStateOf(0)
        private set

    // "h264" or "jpeg": which surface the picture goes to.
    var videoKind by mutableStateOf("h264")
        private set

    var menu by mutableStateOf<GameMenu?>(null)
        private set

    // What the menu is asking, over its page: Quit without saving, replacing a save, or a save's new name.
    var ask by mutableStateOf<MenuAsk?>(null)

    // The Save page's Name field, the date and time now each time the page opens.
    var saveName by mutableStateOf("")
    var toast by mutableStateOf("")
        private set

    // What the server says about this game before it plays, such as its processor drawing it: shown on the start
    // screen, where there's room to read it, never over the game.
    var notes by mutableStateOf(listOf<String>())
        private set
    var saving by mutableStateOf(false)
        private set
    // False while quitting without saving: the screen then says so, not "Saving…".
    var savingState by mutableStateOf(true)
        private set

    // The player should go: saved and stopped, or the game ended itself.
    var finished by mutableStateOf(false)
        private set
    var paused by mutableStateOf(false)
        private set
    var fastForward by mutableStateOf(false)
        private set
    var slowMotion by mutableStateOf(false)
        private set
    var saves by mutableStateOf<List<GameSave>>(emptyList())
        private set
    var disc by mutableIntStateOf(0)
        private set
    var discs by mutableIntStateOf(0)
        private set

    private var routes: List<GameRoute> = GameRoute.plan(emptyList())
    private var routeIndex = 0
    private var offered: List<GameModeInfo> = emptyList()

    // How the game reaches this device: "auto", or a mode this device chose for itself (the website's Connection).
    var chosenMode by mutableStateOf(chosenModeFor(app))
        private set
    var modeInUse by mutableStateOf("")
        private set

    // Which version of the server's stream is in use: 1, or 2 where the server offers it (docs/GAMING-STREAM.md).
    var streamVersion by mutableIntStateOf(0)
        private set

    // The console's own frame rate, for a TV to switch its display to.
    var fps by mutableDoubleStateOf(0.0)
        private set

    // Who holds which player, from a version 2 server.
    var seats by mutableStateOf<List<GameEvent.Seat>>(emptyList())
        private set
    private var transport: GameTransport? = null
    private var transportSerial = 0
    private var pictureTimer: Job? = null
    private var lostAt = 0L
    private var away = false
    private var pausedForAway = false
    private var stopped = false
    private var toastSerial = 0
    private var began = false
    private var starting: Job? = null

    val deviceId: String by lazy { deviceIdFor(app) }

    // The screen's refresh rate: in the hello, and reported when it changes, so the server can run the game at it.
    private val display = app.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager
    private var reportedHz = 0f
    private fun displayHz(): Float = display.getDisplay(Display.DEFAULT_DISPLAY)?.refreshRate ?: 60f
    private val displayListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(displayId: Int) {}
        override fun onDisplayRemoved(displayId: Int) {}
        override fun onDisplayChanged(displayId: Int) {
            if (displayId != Display.DEFAULT_DISPLAY) return
            val hz = displayHz()
            if (hz == reportedHz) return
            reportedHz = hz
            transport?.sendEvent(buildJsonObject {
                put("type", "report")
                put("hz", hz)
            })
        }
    }

    // MARK: starting

    fun begin() {
        if (began) return
        began = true
        input.send = { bytes -> transport?.send(bytes) }
        input.onSeats = { ports -> transport?.sendEvent(seatsRequest(ports)) }
        display.registerDisplayListener(displayListener, main)
        input.onMenu = { openMenu() }
        input.onNotice = ::say
        input.onShortcut = ::shortcut
        input.loadProfile = { key -> controls?.console?.let { console -> api.resolvePad(key, console, gameId) } }
        starting = scope.launch { startGame() }
    }

    private suspend fun startGame() {
        direct?.let { return startDirect(it) }
        problem = null
        stage = GameStage.Prepare
        unpacked = null
        gotPicture = false
        try {
            val game = api.item(gameId)
            item = game
            val console = game.console
            // What the controls and the picture need, read while the game gets ready. Either failing still plays.
            val settingsCall = scope.async { runCatching { api.settings(gameId) }.getOrDefault(GameSettings.NONE) }
            val controlsCall = scope.async { runCatching { api.controls(console, deviceId, gameId) }.getOrNull() }
            val consolesCall = scope.async { runCatching { api.consoles() }.getOrDefault(emptyList()) }
            // A game in an archive is unpacked first: ask about once a second, showing how far it's got. A seat in
            // someone else's game is ready already.
            while (!start.joined) {
                val ready = api.prepare(gameId)
                if (ready.ready) break
                unpacked = ready.fraction
                delay(1_000)
            }
            unpacked = null
            stage = GameStage.Start
            settings = settingsCall.await()
            controls = controlsCall.await()
            consoleName = consolesCall.await().firstOrNull { it.id == console }?.name ?: console.uppercase()
            sound.close()
            sound = GameSound(soundLatencySeconds(settings.text("audio.latency", "lowest")))
            sound.setVolume(settings.number("audio.volume", 1.0), settings.flag("audio.mute", false))
            jpeg.smooth = settings.text("display.scaling", "sharp") == "smooth"
            val started = if (start.joined) {
                // An invite, once accepted, is this seat: starting again doesn't accept it twice.
                if (start.join.isEmpty()) start = start.copy(join = api.acceptInvite(start.invite), invite = "")
                api.session(start.join, seat = true)
            } else api.play(gameId, start.resume, start.safeMode)
            session = started
            // What goes wrong while it plays is filed under the game's session on the server.
            ClientLog.session = started.id
            if (started.aspect > 0) aspect = started.aspect
            if (started.width > 0 && started.height > 0) frameSize = started.width to started.height
            turns = started.turns
            disc = started.disc
            discs = started.discs
            notes = started.notices.map { it.trim() }.filter { it.isNotEmpty() }.distinct().take(3)
            offered = started.modes.mapNotNull(GameModeInfo::from)
            if (GameRoute.needsUpdate(offered)) {
                problem = GameProblem("Update this app", "This server sends games in a newer way than this app knows. Update WittyMediaClient to play.", retry = false)
                return
            }
            routes = GameRoute.plan(offered, chosenMode)
            routeIndex = 0
            if (started.fps > 0) fps = started.fps
            input.start(GameInput.Setup(controls ?: GameControls(console = console), settings, console, gameId))
            input.setEnabled(menu == null && !away)
            connect()
        } catch (e: CancellationException) {
            throw e
        } catch (e: ApiError) {
            if (e.status == 401) {
                problem = GameProblem("Signed out", "Sign in again to play.", retry = false)
                return
            }
            problem = GameProblem(
                if (e.status == 409 || e.status == 422) "This game can't start" else "The game didn't start",
                e.message.orEmpty(), retry = e.status != 422 && e.status != 404, defaults = e.status >= 500,
            )
        } catch (e: IOException) {
            problem = GameProblem("The server can't be reached", "Check this device's connection, then try again.")
        } catch (e: Exception) {
            ClientLog.warn("game", "Starting a game failed: ${e.javaClass.simpleName}")
            problem = GameProblem("The game didn't start", "Something went wrong on the way. Try again.")
        }
    }

    private suspend fun startDirect(to: DirectStream) {
        problem = null
        stage = GameStage.Start
        gotPicture = false
        item = GameItem(id = 0, title = to.title, console = to.console)
        consoleName = to.console.uppercase()
        controls = runCatching { api.controls(to.console, deviceId) }.getOrNull()
        val v2 = listOf("webrtc", "ws-h264", "ws-jpeg").map { JsonObject(mapOf("id" to JsonPrimitive(it), "stream" to JsonPrimitive(2))) }
        val made = GameSession(id = "stand-in", console = to.console, modes = v2)
        session = made
        offered = made.modes.mapNotNull(GameModeInfo::from)
        routes = GameRoute.plan(offered, chosenMode)
        routeIndex = 0
        input.start(GameInput.Setup(controls ?: GameControls(console = to.console), settings, to.console, 0))
        input.setEnabled(menu == null && !away)
        connect()
    }

    // The connection modes this game can use, for the menu's Connection.
    val connectionChoices: List<String>
        get() = GameModes.supported.filter { id -> offered.any { it.id == id && it.stream == GAME_STREAM } }

    // Start again after a problem: from the automatic save if there's one, or as asked.
    fun retry(safeMode: Boolean = false) {
        closeTransport()
        stopped = false
        lostAt = 0
        if (start.joined) Unit
        else if (session != null) start = GameStart(resume = true, safeMode = safeMode)
        else if (safeMode) start = start.copy(safeMode = true)
        endLogSession()
        session = null
        starting = scope.launch { startGame() }
    }

    // MARK: the connection

    private fun connect() {
        val sid = session?.id ?: return
        if (stopped) return
        closeTransport()
        val route = routes.getOrElse(routeIndex) { routes.last() }
        modeInUse = route.modeId
        streamVersion = route.stream
        videoKind = route.video
        if (!gotPicture) stage = GameStage.Connect
        val serial = ++transportSerial
        val receiver = Receiver(serial)
        val endpoint = direct?.endpoint ?: api.streamEndpoint(sid)
        val made = try {
            when {
                route.video == "webrtc" -> WebRtcV2Transport(app, api, endpoint, hello(route), receiver)
                else -> WebSocketV2Transport(api, endpoint, hello(route), receiver)
            }
        } catch (e: Exception) {
            ClientLog.warn("game", "Couldn't connect over $route: ${e.javaClass.simpleName}")
            null
        }
        transport = made
        if (made == null) {
            main.post { if (serial == transportSerial) nextMode() }
            return
        }
        if (route.video == "webrtc") made.attachSurface(webrtcSurface)
        made.setVolume(settings.number("audio.volume", 1.0), settings.flag("audio.mute", false))
        waitForPicture(serial, if (route.video == "webrtc") WEBRTC_PICTURE_MS else GameModes.FIRST_PICTURE_MS)
    }

    // A connection that hasn't shown a picture in time gives way to the next way of sending it.
    private fun waitForPicture(serial: Int, ms: Long) {
        pictureTimer?.cancel()
        pictureTimer = scope.launch {
            delay(ms)
            if (serial == transportSerial && !gotPicture && !stopped) nextMode()
        }
    }

    // No picture in time: the next way of sending it, or a problem to show.
    private fun nextMode() {
        if (routeIndex + 1 < routes.size) {
            routeIndex++
            ClientLog.warn("game", "No picture over ${routes[routeIndex - 1]}; trying ${routes[routeIndex]}")
            connect()
        } else {
            closeTransport()
            problem = GameProblem("No picture came", "The game started on the server, but its picture didn't reach this device. Try again.")
        }
    }

    private fun closeTransport() {
        transportSerial++
        pictureTimer?.cancel()
        transport?.close()
        transport = null
    }

    // What this device says about itself to a version 2 server.
    private fun hello(route: GameRoute): StreamHello {
        val metrics = app.resources.displayMetrics
        return StreamHello(
            app = "WittyMediaClient Android " + runCatching { app.packageManager.getPackageInfo(app.packageName, 0).versionName }.getOrNull().orEmpty(),
            device = deviceId,
            name = app.deviceName,
            video = listOf(if (route.video == "jpeg") "jpeg" else "h264"),
            seats = input.seatPorts(),
            hz = displayHz(),
            width = metrics.widthPixels,
            height = metrics.heightPixels,
            latency = settings.text("emulation.latency", "auto"),
        )
    }

    // One connection's messages. Anything from a connection that has since been replaced is ignored.
    private inner class Receiver(private val serial: Int) : GameTransport.Receiver {
        private fun current() = serial == transportSerial

        override fun opened() {
            main.post {
                if (current() && !gotPicture) {
                    stage = GameStage.Picture
                    // It's through: a slow server (a big game, no graphics card, an encoder starting) can take a while
                    // for its first frame, and another way of connecting wouldn't make it come any sooner.
                    waitForPicture(serial, GameModes.PICTURE_AFTER_CONNECTING_MS)
                }
                if (current()) input.setEnabled(menu == null && !away)
            }
        }

        override fun media(message: StreamMessage) {
            if (!current()) return
            when (message) {
                is StreamMessage.Video -> video.submit(message)
                is StreamMessage.Jpeg -> jpeg.submit(message)
                is StreamMessage.Pcm -> sound.play(message)
                else -> {}
            }
        }

        override fun event(event: GameEvent) {
            main.post { if (current()) handle(event) }
        }

        override fun lost(status: Int) {
            main.post { if (current()) this@GamePlay.lost(status) }
        }

        override fun shown() {
            if (current()) pictureArrived()
        }
    }

    private fun handle(event: GameEvent) {
        when (event) {
            is GameEvent.Hello -> if (event.video.isNotEmpty()) videoKind = event.video
            is GameEvent.Rumble -> input.rumble(event.port, event.effect, event.strength, event.ms)
            is GameEvent.Stream -> {
                // Over a WebSocket the stream says whether pictures come as H.264 or JPEG. WebRTC draws its own, whatever the codec.
                if (event.video.isNotEmpty() && videoKind != "webrtc") videoKind = if (event.video == "jpeg") "jpeg" else "h264"
                event.aspect?.takeIf { it > 0 }?.let { aspect = it }
                event.fps?.takeIf { it > 0 }?.let { fps = it }
                turns = event.turns
                seats = event.seats
            }
            is GameEvent.Seats -> seats = event.seats
            is GameEvent.Refused -> {
                // The server's words are for the log; the person gets plain ones, or none when the connection is
                // simply tried again (the server closes it, and lost() moves on).
                ClientLog.warn("game", "The stream refused: ${event.code}: ${event.text.take(200)}")
                GameWords.refusal(event.code, event.port)?.let(::say)
            }
            is GameEvent.Message -> say(event.text)
            is GameEvent.Geometry -> {
                event.aspect?.takeIf { it > 0 }?.let { aspect = it }
                if (event.width > 0 && event.height > 0) frameSize = event.width to event.height
            }
            is GameEvent.Rotation -> turns = event.turns
            is GameEvent.AvInfo -> event.aspect?.takeIf { it > 0 }?.let { aspect = it }
            is GameEvent.Frame -> if (event.width > 0 && event.height > 0) frameSize = event.width to event.height
            is GameEvent.Disc -> {
                disc = event.index
                discs = event.count
            }
            GameEvent.Shutdown -> {
                stopped = true
                closeTransport()
                finished = true
            }
            is GameEvent.Ended -> {
                stopped = true
                closeTransport()
                input.setEnabled(false)
                // The game shut itself down: leave, as for version 1's shutdown.
                if (event.code == "quit") finished = true
                else problem = GameProblem("The game stopped", event.text.ifEmpty { "It stopped on the server." }, retry = event.code != "evicted")
            }
            else -> {}
        }
    }

    // The connection dropped. Within the server's minute the game is still there: connect again.
    private fun lost(status: Int) {
        if (stopped || away) return
        com.wittywilla.wittymediaclient.player.ScreenTimeWatch.check() // the server ends a game when a profile's time is up
        transport = null
        if (!gotPicture) {
            if (status == 404) {
                problem = GameProblem("The game stopped", "It isn't running on the server any more.")
                return
            }
            nextMode()
            return
        }
        val now = System.currentTimeMillis()
        if (lostAt == 0L) lostAt = now
        if (now - lostAt > RECONNECT_WINDOW_MS) {
            problem = GameProblem("The connection was lost", "The server saved the game. Resume to carry on.")
            return
        }
        say("Reconnecting…")
        scope.launch {
            delay(1_000)
            if (stopped || away || transport != null) return@launch
            val stillThere = direct != null || try {
                api.session(session?.id ?: return@launch)
                true
            } catch (e: ApiError) {
                e.status != 404
            } catch (_: IOException) {
                true
            }
            if (!stillThere) {
                problem = GameProblem("The game stopped", "The server saved it and stopped it. Resume to carry on.")
                return@launch
            }
            connect()
        }
    }

    private fun pictureArrived() {
        if (gotPicture) return
        gotPicture = true
        main.post {
            stage = GameStage.Playing
            lostAt = 0
            pictureTimer?.cancel()
            // Started from a slot, as the website's ?slot=: load it once the game is up.
            start.slot?.let { slot ->
                start = start.copy(slot = null)
                act(GameAction("load", slot = slot), "Loaded ${GameWords.slotName(slot).lowercase()}")
            }
        }
    }

    // A new picture has come since this was last asked: for the connection's own keeping track.
    fun surfaceFor(kind: String, surface: Surface?) {
        when (kind) {
            "jpeg" -> jpeg.setSurface(surface)
            "webrtc" -> {
                webrtcSurface = surface
                transport?.attachSurface(surface)
            }
            else -> video.setSurface(surface)
        }
    }

    // WebRTC draws its own picture: onto this surface.
    private var webrtcSurface: Surface? = null

    // MARK: the app coming and going

    // Away from the app: let go of everything, pause the game if the person's settings say so, and close the
    // connection. The server keeps the game for a minute with nobody connected, then saves and stops it.
    fun disappeared() {
        if (away) return
        away = true
        input.setEnabled(false)
        sound.hold(true)
        val sid = session?.id
        if (sid != null && !stopped && gotPicture && settings.flag("emulation.pauseHidden", true) && !paused) {
            pausedForAway = true
            scope.launch { runCatching { api.action(sid, GameAction("pause", on = true)) } }
        }
        closeTransport()
    }

    fun appeared() {
        if (!away) return
        away = false
        sound.hold(false)
        val sid = session?.id ?: return
        if (stopped || problem != null) return
        scope.launch {
            val stillThere = direct != null || try {
                api.session(sid)
                true
            } catch (e: ApiError) {
                e.status != 404
            } catch (_: IOException) {
                true
            }
            if (!stillThere) {
                problem = GameProblem("The game was saved", "It stopped on the server while you were away. Resume to carry on from there.")
                return@launch
            }
            if (pausedForAway) {
                pausedForAway = false
                runCatching { api.action(sid, GameAction("pause", on = false)) }
            }
            lostAt = 0
            connect()
        }
    }

    // MARK: the menu

    fun openMenu(page: GameMenu = GameMenu.Main) {
        if (problem != null || saving) return
        menu = page
        ask = null
        input.setEnabled(false)
        if (page == GameMenu.Save) saveName = SaveNames.defaultName()
        if (page == GameMenu.Save || page == GameMenu.Load) loadSaves()
    }

    fun closeMenu() {
        menu = null
        ask = null
        if (!away) input.setEnabled(true)
    }

    // Back in the menu goes up a page, and from its first page back to the game.
    fun menuBack() {
        if (ask != null) {
            ask = null
            return
        }
        when (menu) {
            null -> openMenu()
            GameMenu.Main -> closeMenu()
            GameMenu.Discs, GameMenu.Connection -> menu = GameMenu.More
            else -> menu = GameMenu.Main
        }
    }

    fun showMenu(page: GameMenu) {
        menu = page
        ask = null
        if (page == GameMenu.Save) saveName = SaveNames.defaultName()
        if (page == GameMenu.Save || page == GameMenu.Load) loadSaves()
    }

    private fun loadSaves() {
        scope.launch { runCatching { api.saves(gameId) }.onSuccess { saves = it } }
    }

    val quickSlot: Int get() = settings.number("states.quickSlot", 1.0).toInt().coerceIn(1, 99)
    val confirms: Boolean get() = settings.flag("states.confirm", true)

    fun say(words: String) {
        if (words.isBlank()) return
        toast = words
        val mine = ++toastSerial
        main.postDelayed({ if (toastSerial == mine) toast = "" }, TOAST_MS)
    }

    private fun act(action: GameAction, done: String = "", after: () -> Unit = {}) {
        val sid = session?.id ?: return
        scope.launch {
            try {
                api.action(sid, action)
                say(done)
                after()
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiError) {
                say(e.message.orEmpty())
            } catch (_: Exception) {
                say("That didn't work. Try again.")
            }
        }
    }

    // A quick save has no name; the Save page sends the one in its Name field.
    fun save(slot: Int, name: String? = null) {
        closeMenu()
        act(SaveNames.saveAction(slot, name), SaveNames.saved(slot, name))
    }

    fun load(slot: Int) {
        closeMenu()
        val title = SaveNames.title(slot, saves)
        act(GameAction("load", slot = slot), if (title == GameWords.slotName(slot)) "Loaded ${title.lowercase()}" else "Loaded “$title”")
    }

    // A save's new name; an empty one clears it. The list shows the server's answer.
    fun rename(slot: Int, name: String) {
        ask = null
        scope.launch {
            try {
                val renamed = api.renameSave(gameId, slot, name)
                saves = saves.map { if (it.slot == slot) renamed else it }
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiError) {
                say(e.message.orEmpty())
            } catch (_: Exception) {
                say("That didn't work. Try again.")
            }
        }
    }

    fun reset() {
        closeMenu()
        act(GameAction("reset"), "Reset")
    }

    fun undoLoad() {
        closeMenu()
        act(GameAction("undo"), "Undone")
    }

    fun changeDisc(n: Int) {
        closeMenu()
        act(GameAction("disc", slot = n), "Disc ${n + 1}")
    }

    fun pause(on: Boolean) {
        closeMenu()
        act(GameAction("pause", on = on)) { paused = on }
    }

    // A connection mode of this device's own choosing, kept for next time, and used straight away.
    fun useMode(mode: String) {
        chosenMode = mode
        app.getSharedPreferences("wittyplay", Context.MODE_PRIVATE).edit { putString("mode", mode) }
        closeMenu()
        if (session == null || stopped) return
        routes = GameRoute.plan(offered, mode)
        routeIndex = 0
        connect()
    }

    fun setDevice(port: Int, device: Int) {
        val sid = session?.id ?: return
        scope.launch {
            try {
                api.action(sid, GameAction("device", port = port, device = device))
                session = session?.let { s -> s.copy(devices = s.devices.map { if (it.port == port) it.copy(current = device) else it }) }
            } catch (e: ApiError) {
                say(e.message.orEmpty())
            } catch (_: IOException) {
                say("That didn't work. Try again.")
            }
        }
    }

    // Press Start and Press Select, for what a remote or the screen can't reach.
    fun press(target: Int) {
        closeMenu()
        main.postDelayed({ input.press(target) }, 150)
    }

    fun toggleFastForward() {
        closeMenu()
        speed(if (fastForward) 1.0 else settings.number("emulation.ffSpeed", 2.0)) { fastForward = !fastForward; slowMotion = false }
    }

    fun toggleSlowMotion() {
        closeMenu()
        speed(if (slowMotion) 1.0 else settings.number("emulation.slowSpeed", 0.5)) { slowMotion = !slowMotion; fastForward = false }
    }

    private fun speed(value: Double, after: () -> Unit) = act(GameAction("speed", value = value), after = after)

    // A shortcut held with the shortcut button, or a keyboard's.
    private fun shortcut(s: PadShortcut, on: Boolean) {
        val sid = session?.id ?: return
        when (s) {
            PadShortcut.Menu -> if (on) openMenu()
            PadShortcut.QuickSave -> if (on) act(GameAction("save", slot = quickSlot), "Saved to slot $quickSlot")
            PadShortcut.QuickLoad -> if (on) act(GameAction("load", slot = quickSlot), "Loaded slot $quickSlot")
            PadShortcut.FastForward -> {
                fastForward = on
                act(GameAction("speed", value = if (on) settings.number("emulation.ffSpeed", 2.0) else 1.0))
            }
            PadShortcut.Slow -> {
                slowMotion = on
                act(GameAction("speed", value = if (on) settings.number("emulation.slowSpeed", 0.5) else 1.0))
            }
            PadShortcut.Rewind -> scope.launch {
                try {
                    api.action(sid, GameAction("rewind", on = on))
                } catch (e: ApiError) {
                    if (on) say(e.message.orEmpty())
                } catch (_: IOException) {
                }
            }
            PadShortcut.Pause -> if (on) act(GameAction("pause", on = !paused)) { paused = !paused }
            PadShortcut.Advance -> if (on) act(GameAction("advance", value = 1.0))
            PadShortcut.Screenshot -> {}
        }
    }

    // MARK: stopping

    // The log's session back to none, unless something else has started since.
    private fun endLogSession() {
        val sid = session?.id ?: return
        if (ClientLog.session == sid) ClientLog.session = ""
    }

    // Save and quit (or, in someone else's game, give up the seat): the answer comes once everything is written, so the
    // next device carries on from here. With save = false (Quit without saving, asked first) the resume state isn't
    // written; the game's own battery save still is.
    fun quit(save: Boolean = true) {
        if (saving) return
        val sid = session?.id
        endLogSession()
        menu = null
        ask = null
        savingState = save
        saving = true
        stopped = true
        starting?.cancel()
        input.stop()
        closeTransport()
        sound.hold(true)
        scope.launch {
            if (sid != null && direct == null) {
                try {
                    if (start.joined) api.leaveSeat(sid, start.me) else api.stop(sid, save)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: ApiError) {
                    if (e.status != 404) say(e.message.orEmpty())
                } catch (_: Exception) {
                }
            }
            saving = false
            finished = true
        }
    }

    // Leaving the screen for good, any way at all: nothing is left running, and the server still saves.
    fun close() {
        starting?.cancel()
        display.unregisterDisplayListener(displayListener)
        input.stop()
        closeTransport()
        video.close()
        jpeg.close()
        sound.close()
        endLogSession()
        val sid = session?.id
        if (!stopped && sid != null && direct == null) {
            stopped = true
            val api = api
            val seat = start.takeIf { it.joined }
            app.scope.launch { runCatching { if (seat != null) api.leaveSeat(sid, seat.me) else api.stop(sid) } }
        }
    }

    companion object {
        // This device's own name for touch layouts, which belong to the device that saved them.
        fun deviceIdFor(context: Context): String {
            val prefs = context.getSharedPreferences("wittyplay", Context.MODE_PRIVATE)
            prefs.getString("device", null)?.let { return it }
            val made = "android-" + UUID.randomUUID().toString().replace("-", "").take(16)
            prefs.edit { putString("device", made) }
            return made
        }

        fun chosenModeFor(context: Context): String =
            context.getSharedPreferences("wittyplay", Context.MODE_PRIVATE).getString("mode", "auto") ?: "auto"

        // Whether the touch controls show on this device, its own choice.
        fun touchShown(context: Context): Boolean = context.getSharedPreferences("wittyplay", Context.MODE_PRIVATE).getBoolean("touch", true)

        fun setTouchShown(context: Context, on: Boolean) {
            context.getSharedPreferences("wittyplay", Context.MODE_PRIVATE).edit { putBoolean("touch", on) }
        }
    }
}
