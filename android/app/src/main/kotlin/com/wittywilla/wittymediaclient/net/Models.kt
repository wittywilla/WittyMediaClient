// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
package com.wittywilla.wittymediaclient.net

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// What the server sends, keeping only the fields this app uses. Times are in
// seconds and may be fractional. Lists may arrive as null.

@Serializable
data class ServerStatus(
    val name: String = "",
    val version: String = "",
    val setupRequired: Boolean = false,
    val brandName: String = "",
    // The name's parts in order, those with `accent` drawn in the theme's brandAccent (docs/CLIENT-API.md, Themes).
    val brandParts: List<BrandPart> = emptyList(),
    // The version of the server's own logo, or empty for the app's mark.
    val brandLogo: String = "",
    val theme: String = "default",
    val user: User? = null,
    // A newer version the server's update check found, for administrators only; empty for none.
    val update: String = "",
)

// `color` is how Design 2 colours a part (net/BrandEditor.kt: fg, accent, token, static, gradient); `accent` stays the
// short way to ask for the accent kind. `bold` draws the part in the heavy weight.
@Serializable
data class BrandPart(val text: String = "", val accent: Boolean = false, val color: BrandColor? = null, val bold: Boolean = false)

@Serializable
data class User(
    val id: Long = 0,
    val name: String = "",
    // The profile name, which anyone may choose. Empty means the username.
    val displayName: String = "",
    // The corner of the server's pages shows the username instead of the profile name.
    val showUsername: Boolean = false,
    val twoFactor: Boolean = false,
    val isAdmin: Boolean = false,
    val kind: String = "adult",
    // The picture this profile chose, as "name:colour", or empty for its initial (ui/AvatarPictureRules.kt).
    val avatar: String = "",
)

@Serializable
data class Profile(
    val id: Long = 0,
    // The username, which signing in needs.
    val name: String = "",
    val displayName: String = "",
    val kind: String = "adult",
    val hasPassword: Boolean = true,
    val avatar: String = "",
)

@Serializable
data class Profiles(val style: String = "classic", val profiles: List<Profile> = emptyList())

@Serializable
data class LoginResult(val token: String = "", val user: User? = null)

@Serializable
data class Library(
    val id: Long = 0,
    val name: String = "",
    val type: String = "",
    val console: String = "",
    val itemCount: Int = 0,
    // A commercials library is only in the menus when it asks to be.
    val showMain: Boolean = false,
    val scanning: Boolean = false,
) {
    val inMainMenus: Boolean get() = type != "commercials" || showMain
}

// GET /modules/web: the server's add-ons and the pages they put in the menus.
@Serializable
data class ModuleBundles(val bundles: List<ModuleBundle> = emptyList())

@Serializable
data class ModuleBundle(val id: String = "", val pages: List<ModulePage> = emptyList())

@Serializable
data class ModulePage(val id: String = "", val title: String = "", val icon: String = "", val where: String = "")

@Serializable
data class Progress(
    val positionSec: Double = 0.0,
    val durationSec: Double = 0.0,
    val watched: Boolean = false,
    val resumeSec: Double = 0.0, // where Resume goes; 0 means start over
    val updatedAt: Long = 0,
)

@Serializable
data class Item(
    val id: Long = 0,
    val libraryId: Long = 0,
    val kind: String = "video",
    val title: String = "",
    val year: Int? = null,
    val overview: String = "",
    val genres: List<String> = emptyList(),
    val contentRating: String = "",
    val runtimeSec: Double = 0.0,
    val updatedAt: Long = 0,
    val progress: Progress? = null,
    val showId: Long? = null,
    val showTitle: String? = null,
    val season: Int? = null,
    val episode: Int? = null,
    val episodeEnd: Int? = null,
    val nextId: Long? = null,
    val introStart: Double? = null,
    val introEnd: Double? = null,
    val console: String = "",
    val tagline: String = "",
    // Worked out by the server from its list of formats, so no client keeps a list of its own.
    val audioDirect: Boolean = false,
    val reader: String = "",
    val album: String = "",
    val albumArtist: String = "",
    val artist: String = "",
    val track: Int? = null,
    // The website's facts: a rating out of ten, a disc's menus, whether there's artwork at all.
    val rating: Double? = null,
    val disc: DiscFacts? = null,
    val poster: String = "",
    val backdrop: String = "",
    // The facts table on the item page.
    val studio: String = "",
    val container: String = "",
    val videoCodec: String = "",
    val width: Int = 0,
    val height: Int = 0,
    val audioLangs: List<String>? = null,
    val subLangs: List<String>? = null,
    val sizeBytes: Long = 0,
    val aired: String = "",
    // A track's disc in a set of several, and the CD image a track was ripped from, which plays it.
    val discNo: Int? = null,
    val cdDisc: Long? = null,
) {
    val isDisc: Boolean get() = kind in setOf("dvd-iso", "dvd-folder", "bluray-iso", "bluray-folder")
}

@Serializable
data class DiscFacts(val hasMenus: Boolean? = null)

// GET /me/recommended: picks for this person, and the title they're picked because of.
@Serializable
data class ForYou(val items: List<Item> = emptyList(), val shows: List<Show> = emptyList(), val because: String = "")

// An album, a book or a podcast: the server groups them from their tracks, so these have no ID of
// their own. `coverItem` is a track whose poster is the cover.
@Serializable
data class Album(
    val artist: String = "",
    val title: String = "",
    val year: Int? = null,
    val tracks: Int = 0,
    val durationSec: Double = 0.0,
    val coverItem: Long = 0,
    val genre: String = "",
)

@Serializable
data class Artist(
    val name: String = "",
    val albums: Int = 0,
    val tracks: Int = 0,
    val coverItem: Long = 0,
)

// GET /music/home: a listening library's front page in one answer, for the cover flow and the rows under it.
@Serializable
data class MusicHome(
    val hero: List<Album> = emptyList(),
    val albums: List<Album> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val songs: List<Item> = emptyList(),
    val recent: List<Item> = emptyList(),
    @SerialName("continue") val resume: List<Item> = emptyList(),
    val genres: List<String> = emptyList(),
    val counts: MusicCounts = MusicCounts(),
)

@Serializable
data class MusicCounts(val albums: Int = 0, val artists: Int = 0, val songs: Int = 0, val liked: Int = 0)

// GET /music/artist: an artist's or author's page, with a biography when the owner has turned that on.
@Serializable
data class ArtistInfo(
    val name: String = "",
    val albums: List<Album> = emptyList(),
    val tracks: List<Item> = emptyList(),
    val top: List<Item> = emptyList(),
    val genres: List<String> = emptyList(),
    val online: Boolean = false,
    val bio: String = "",
    val bioUrl: String = "",
)

@Serializable
data class Show(
    val id: Long = 0,
    val title: String = "",
    val year: Int? = null,
    val overview: String = "",
    val updatedAt: Long = 0,
    val episodeCount: Int = 0,
    val seasonCount: Int = 0,
    val unwatched: Int = 0,
    val genres: List<String> = emptyList(),
    val contentRating: String = "",
    val network: String = "",
    val status: String = "",
    // How its episodes are laid out for everyone, an administrator's choice: "cards", "list", or "" for the server's.
    val view: String = "",
)

@Serializable
data class Season(
    val number: Int = 0,
    val title: String = "",
    val overview: String = "",
    val episodeCount: Int = 0,
    // Left out until something has been watched.
    val unwatched: Int? = null,
)

@Serializable
data class ShowDetail(
    val show: Show = Show(),
    val seasons: List<Season> = emptyList(),
    val episodes: List<Item> = emptyList(),
    val nextUpId: Long? = null,
)

@Serializable
data class Hub(
    val key: String = "",
    val title: String = "",
    val libraryId: Long? = null,
    // A saved view's choices, as the library page's address carries them: "genre=Drama&sort=added".
    val query: String = "",
    val items: List<Item> = emptyList(),
    val shows: List<Show> = emptyList(),
)

@Serializable
data class Home(
    val hubs: List<Hub> = emptyList(),
    val featured: List<Item> = emptyList(),
    val libraries: List<Library> = emptyList(),
)

// One programme in the guide. Times are seconds since 1970, as the server sends them.
@Serializable
data class GuideProgramme(
    val start: Long = 0,
    val end: Long = 0,
    // `show`, `filler`, `slate`, `broadcast` or `none`. A slate is the channel's own "back soon".
    val kind: String? = null,
    val title: String = "",
    val sub: String? = null,
    val desc: String? = null,
    val genre: String? = null,
    val rating: String? = null,
    val year: Int? = null,
    // What in the library it plays, for a library channel.
    val itemId: Long? = null,
    val showId: Long? = null,
    val season: Int? = null,
    val episode: Int? = null,
    // Why a filler is where it is (`pre`, `post`, `break`, `ad`, `between`, `pad`, `next` for the What's next screen).
    val role: String? = null,
) {
    fun isOn(now: Long) = start <= now && now < end
}

// Whether a channel is encrypted, in the server's words: every client shows the same.
@Serializable
data class GuideSecurity(val state: String = "", val label: String = "", val detail: String = "")

// The same station another way, for one that can't be watched as it is.
@Serializable
data class GuideAlternative(val key: String = "", val number: String = "", val name: String = "")

// The name a channel's logo goes by in the logo service.
@Serializable
data class GuideBrand(val kind: String = "", val name: String = "")

// One channel from GET /guide. Channels and tuners aren't items, so they don't go through /playback.
@Serializable
data class GuideChannel(
    val key: String = "",
    // `library` or `tuner`. A library channel is off air between its programmes.
    val kind: String? = null,
    val number: String = "",
    val name: String = "",
    val group: String? = null,
    val radio: Boolean? = null,
    val hd: Boolean? = null,
    val atsc3: Boolean? = null,
    val encrypted: String = "", // why it can't be tuned: this server never decrypts a broadcast
    // Whether Record is offered: the server's word alone, and missing means no. Only tuner channels the profile may
    // record ever have it; no app works it out for itself (docs/APP-DESIGN.md, On a TV).
    val canRecord: Boolean? = null,
    val noRecord: String? = null,
    val security: GuideSecurity? = null,
    val alternative: GuideAlternative? = null,
    val notices: List<String>? = null,
    val description: String? = null,
    val categories: List<String>? = null,
    // The channel's own colour.
    val accent: String? = null,
    val favourite: Boolean = false,
    val brand: GuideBrand? = null,
    // The owner's picture for it, as an address on the server. Not every channel has one.
    val logo: String? = null,
    val programmes: List<GuideProgramme> = emptyList(),
    // How many days back its source keeps (catch-up), and whether its last check worked: `ok`,
    // `failing`, or empty when it hasn't been checked.
    val catchupDays: Int? = null,
    val health: String? = null,
) {
    val canTune: Boolean get() = encrypted.isEmpty()
}

// A page of the guide. The look the server's owner starts people on comes with it: `layout` and `skin` are from before
// there were themes. How many channels there are with what was asked, where this page starts, and the groups.
@Serializable
data class Guide(
    val channels: List<GuideChannel> = emptyList(),
    val theme: String? = null,
    val total: Int? = null,
    val offset: Int? = null,
    val groups: List<String>? = null,
    // The channel set it's of, and where `locate` found its channel: -1 when it isn't in it.
    val set: String? = null,
    val located: Int? = null,
)

// What GET /tv/{key}/tune answers: the stream, what's on and next, and what the server says about the channel.
@Serializable
data class Tuned(
    val url: String? = null,
    val streamUrl: String? = null,
    val key: String? = null,
    val number: String? = null,
    val name: String? = null,
    val logo: String? = null,
    val accent: String? = null,
    val now: GuideProgramme? = null,
    val next: GuideProgramme? = null,
    // What a library channel is really playing, when that isn't the programme (a bumper, say).
    val playing: GuideProgramme? = null,
    val notices: List<String>? = null,
    val alternative: GuideAlternative? = null,
    val security: GuideSecurity? = null,
    // The server's clock when it answered, and how much of the stream it keeps for pausing and rewinding.
    val serverTime: Long = 0,
    val bufferSec: Double = 0.0,
    // Time-shift (server #648): whether the programme on now can be started over, and on a start-over answer, where
    // its programme and breaks are (TimeShiftRules).
    val startOver: Boolean? = null,
    val timeline: Timeline? = null,
    // What the stream was made to, and how this viewer reaches the server (LiveAuto.kt).
    val quality: TunedQuality? = null,
    // "Coming up next" on a library channel (UpNext.kt): when the "Up next" strip shows over now, naming next.
    val upNext: UpNextPlan? = null,
    // The channel's logo over the picture, and the stretches of the schedule it goes by (LogoBug.kt).
    val bug: LogoBug? = null,
    val screens: List<ScreenPart>? = null,
)

// What GET /update says, for administrators: only what Home's notice of a newer server uses.
@Serializable
data class UpdateChange(val version: String = "", val notes: String = "")

@Serializable
data class UpdateLatest(val version: String = "", val changes: List<UpdateChange> = emptyList())

@Serializable
data class UpdateStatus(
    val current: String = "",
    val latest: UpdateLatest? = null,
    // apply, installer or docker: a server in Docker is updated by its owner, so the notice says how.
    val method: String = "",
)

@Serializable
data class ItemPage(val items: List<Item> = emptyList(), val total: Int = 0)

@Serializable
data class ShowPage(val shows: List<Show> = emptyList(), val total: Int = 0)

@Serializable
data class Track(
    val index: Int = 0,
    val language: String = "",
    val languageName: String = "",
    val title: String = "",
    val codec: String = "",
    val channels: Int = 0,
    val delivery: String = "",
    val url: String = "",
    val text: Boolean = false,
    // What the file marks the track as: the one to play by default, only the foreign lines (forced), for the deaf and
    // hard of hearing (sdh), or someone talking over the film (commentary). See docs/CLIENT-API.md, Playback.
    @SerialName("default") val isDefault: Boolean = false,
    val forced: Boolean = false,
    val sdh: Boolean = false,
    val commentary: Boolean = false,
)

@Serializable
data class Intro(val startSec: Double = 0.0, val endSec: Double = 0.0)

// What POST /items/{id}/playback answers: see docs/CLIENT-API.md. The film's
// position is always the player's time plus timeOffsetSec.
@Serializable
data class Playback(
    val decision: String = "",
    val protocol: String = "",
    val url: String = "",
    val streamId: String = "",
    val tokenExpiresInSec: Int = 0,
    val durationSec: Double = 0.0,
    val seek: String = "native",
    val startAtSec: Double = 0.0,
    val timeOffsetSec: Double = 0.0,
    val audio: List<Track> = emptyList(),
    val subtitles: List<Track> = emptyList(),
    val audioIndex: Int = 0,
    val subtitleIndex: Int = -1,
    val subtitleDelivery: String = "none",
    val intro: Intro? = null,
    val nextId: Long? = null,
    // Why it plays this way, in plain words to show as they are.
    val explain: Explanation? = null,
    // A 3D picture stored in the frame: sbs or tab. Asking with `flatten3d` shows one eye.
    val stereo: String = "",
    val flattened: Boolean = false,
    // The quality menu, for a video the server can offer one for.
    val quality: QualityMenu? = null,
    // Named points in the film, for the scenes panel and the marks on the seek bar.
    val chapters: List<Chapter> = emptyList(),
    // A file with several pictures lists them; videoIndex is the one playing.
    val videos: List<VideoStream> = emptyList(),
    val videoIndex: Int = 0,
    // What reaches the player: its size, among other things (the server's `output`).
    val output: StreamOutput? = null,
)

@Serializable
data class Chapter(val start: Double = 0.0, val title: String = "")

@Serializable
data class VideoStream(val index: Int = 0, val title: String = "", val width: Int = 0, val height: Int = 0)

// GET /items/{id}/recommend: something to watch after this, and the show it belongs to.
@Serializable
data class Recommendation(val item: Item? = null, val show: Show? = null)

// GET /prefs: the server's limits for players, and how a show's episodes are laid out unless it says otherwise.
// `visualizer` is false when the owner has taken the music player's visualizer off the server.
@Serializable
data class PlayerPrefs(val maxSpeed: Double = 4.0, val episodeView: String = "", val visualizer: Boolean? = null)

@Serializable
data class Explanation(
    val summary: String = "",
    val source: String = "",
    val picture: String = "",
    val sound: String = "",
    val subtitles: String = "",
    val reasons: List<String> = emptyList(),
    // What it costs the server: none, light or heavy.
    val load: String = "",
    val streaming: String = "",
) {
    val lines: List<String> get() = listOf(source, picture, sound, subtitles).filter { it.isNotEmpty() } + reasons
}

// What this device really plays, found by asking it. Replaces the profile's lists.
@Serializable
data class DeviceCapabilities(
    val videoCodecs: List<String>? = null,
    val audioCodecs: List<String>? = null,
    val hdr: List<String>? = null,
    val tenBit: Boolean? = null,
    val maxHeight: Int? = null,
    val maxAudioChannels: Int? = null,
    val hlsAudio: List<String>? = null,
    val hlsVideo: List<String>? = null,
)

// Left out, a field lets the server decide: which tracks, and where to resume.
@Serializable
data class PlaybackRequest(
    val profile: String,
    val audio: Int? = null,
    val subtitle: Int? = null,
    val startSec: Double? = null,
    val capabilities: DeviceCapabilities? = null,
    val maxBitrateKbps: Int? = null,
    val forceTranscode: Boolean? = null,
    val flatten3d: Boolean? = null,
    val burnSubtitle: Boolean? = null,
    val video: Int? = null,
    val streaming: String? = null,
    val measuredKbps: Int? = null,
    // The viewer's choice of size and rate ("", "original", "h720-b4000"): docs/CLIENT-API.md, Quality.
    val quality: String? = null,
    // The player's speed, so the stream is made far enough ahead from the start (left out at 1×).
    val rate: Float? = null,
)

// The quality menu's easy sizes, from a video's /playback answer: the sizes at or below the picture's own and within
// the profile's limits.
@Serializable
data class QualityPreset(val name: String = "", val height: Int = 0, val kbps: Int = 0) {
    // What a request asks for to get this size: at most this many lines and this rate.
    val choice: String get() = "h$height-b$kbps"
}

@Serializable
data class QualityMenu(
    // What streams are made to now, in the form of a request's quality.
    val choice: String = "",
    val presets: List<QualityPreset> = emptyList(),
    val sourceHeight: Int = 0,
    val sourceKbps: Int = 0,
)

@Serializable
data class Capabilities(
    val server: String = "",
    val version: String = "",
    val apiVersion: Int = 0,
    val apiRevision: Int = 0,
    val apiVersions: List<Int> = emptyList(),
    val setupRequired: Boolean = false,
    // "done", "first-run" or "post-update" (PostUpdate.kt): setupRequired is true for both that aren't done.
    val setupState: String = "",
    val serverName: String = "",
    // Where the server is set up in a web browser (its /setup page); post-update setup is at /setup/update there.
    val setupURL: String = "",
    val features: List<String> = emptyList(),
    val minClientVersions: Map<String, String> = emptyMap(),
)

@Serializable
data class PairStart(
    val code: String = "",
    val deviceSecret: String = "",
    val expiresInSec: Int = 600,
    val intervalSec: Int = 3,
    val approvePath: String = "/pair",
    val approveUrl: String = "",
)

@Serializable
data class PairPoll(val status: String = "", val token: String = "", val intervalSec: Int = 0)

@Serializable
data class PairStartRequest(val device: String, val platform: String)

@Serializable
data class PairPollRequest(val deviceSecret: String)

@Serializable
data class PairRedeemRequest(val code: String, val device: String, val platform: String)

@Serializable
data class ProgressReport(val positionSec: Double, val durationSec: Double)

@Serializable
data class ViewReport(val seconds: Double)

@Serializable
// The code is the authenticator app's, for an account with two-factor sign-in.
data class Credentials(val name: String, val password: String, val device: String, val code: String = "")

@Serializable
data class RigPlayRequest(val client: String, val os: String)

@Serializable
data class RigInfo(
    val id: Long = 0,
    val name: String = "",
    val canWake: Boolean = false,
)

// One way to play, best first. Which fields are filled depends on its kind.
@Serializable
data class RigMethod(
    val kind: String = "",
    val label: String = "",
    val note: String = "",
    @SerialName("package") val packageName: String = "",
    val activity: String = "",
    val extras: Map<String, String> = emptyMap(),
    val steps: List<String> = emptyList(),
)

@Serializable
data class RigInstall(
    val name: String = "",
    val url: String = "",
    val note: String = "",
    val license: String = "",
)

// What POST /modules/wittyrigs/games/{id}/play answers.
@Serializable
data class RigPlay(
    val rig: RigInfo = RigInfo(),
    val ready: Boolean = false,
    val message: String = "",
    val methods: List<RigMethod> = emptyList(),
    val install: RigInstall? = null,
    val setup: List<String> = emptyList(),
)

@Serializable
data class RigWake(val ok: Boolean = false, val note: String = "")

// You and settings: docs/APP-DESIGN.md. What the server's internal/server answers for an account.

// A signed-in device. `where` is machine, home, vpn or internet; times are Unix seconds.
@Serializable
data class DeviceSession(
    val id: String = "",
    val device: String = "",
    val createdAt: Long = 0,
    val lastSeen: Long = 0,
    val where: String = "",
    val current: Boolean = false,
)

@Serializable
data class TwoFactorStatus(val on: Boolean = false, val recoveryLeft: Int = 0, val available: Boolean = false)

@Serializable
data class TwoFactorSetup(val secret: String = "", val uri: String = "")

@Serializable
data class RecoveryCodes(val recovery: List<String> = emptyList())

// What a TV asking to be signed in is, and who it may be signed in as.
@Serializable
data class PairChoice(val id: Long = 0, val name: String = "", val kind: String = "adult")

@Serializable
data class PairInfo(
    val code: String = "",
    val device: String = "",
    val platform: String = "",
    val ip: String = "",
    val expiresAt: Long = 0,
    val profiles: List<PairChoice> = emptyList(),
)

@Serializable
data class PairInvite(val code: String = "", val expiresInSec: Int = 0)

// Only what changed is sent: a Kids profile may not touch its names, but may choose which shows.
@Serializable
data class ProfileUpdate(val displayName: String? = null, val username: String? = null, val showUsername: Boolean? = null)

@Serializable
data class PasswordChange(val password: String, val current: String)

@Serializable
data class PasswordOnly(val password: String)

@Serializable
data class CodeOnly(val code: String)

@Serializable
data class PasswordAndCode(val password: String, val code: String)

@Serializable
data class PairAnswer(val code: String, val userId: Long? = null)

@Serializable
data class UserIdOnly(val userId: Long)

// A collection, for Save to: its owner, and whether it's a system one such as Watch later.
@Serializable
data class Collection(
    val id: Long = 0,
    val ownerId: Long = 0,
    val name: String = "",
    val kind: String = "manual",
    val system: String = "",
    // For a playlist's row on the music pages: how many, and a track whose poster is its picture.
    val count: Int = 0,
    val coverId: Long = 0,
)

@Serializable
data class CollectionItems(val items: List<Long> = emptyList(), val shows: List<Long> = emptyList())

@Serializable
data class WatchLater(val collectionId: Long = 0)

@Serializable
data class NewCollection(val name: String, val kind: String = "manual")

// GET /browse/shelves: a library's categories, collections, studios and networks.
@Serializable
data class ArtRef(val type: String = "item", val id: Long = 0, val v: Long = 0)

@Serializable
data class ShelfCard(val id: Long = 0, val key: String = "", val name: String = "", val genre: String = "", val kind: String = "", val count: Int = 0, val art: List<ArtRef> = emptyList())

@Serializable
data class Shelves(
    val categories: List<ShelfCard> = emptyList(),
    val collections: List<ShelfCard> = emptyList(),
    val studios: List<ShelfCard> = emptyList(),
    val networks: List<ShelfCard> = emptyList(),
)

// GET /browse: items and shows together, and how many there are in all.
@Serializable
data class BrowseHit(val type: String = "item", val item: Item? = null, val show: Show? = null)

@Serializable
data class BrowsePage(val results: List<BrowseHit> = emptyList(), val total: Int = 0)

@Serializable
data class Facet(val value: String = "", val label: String = "", val count: Int = 0)

// GET /legal/notices: the short notices every client shows at the foot of a page, and the words for the link.
@Serializable
data class LegalNotice(val text: String = "", val section: String = "")

@Serializable
data class LegalNotices(val linkText: String = "", val notices: Map<String, LegalNotice> = emptyMap())

// "0.6.2-alpha" as the website shows it (components/common.tsx VersionTag): the number, and the stage in capitals.
fun versionParts(version: String): Pair<String, String> {
    val match = Regex("""^v?(\d+\.\d+\.\d+)(?:-([a-zA-Z]+)[.\d]*)?""").find(version)
        ?: return (version.ifEmpty { "dev" }) to (if (version == "dev") "DEV" else "")
    return match.groupValues[1] to match.groupValues[2].uppercase()
}

// A song's words (GET /music/lyrics/{id}, web/src/audio/lyrics.ts). Times are in milliseconds from the start.
@Serializable
data class LyricWord(val t: Double = 0.0, val text: String = "")

@Serializable
data class LyricLine(val t: Double = 0.0, val end: Double? = null, val text: String = "", val words: List<LyricWord>? = null)

// `offsetMs` is the listener's own correction: later words are a positive number. `online` says whether the server may
// look for words online, `tried` whether it has for this song, and `canEdit` whether this person may fix them. `retry`
// means another song's look-up is under way: ask again in a few seconds.
@Serializable
data class Lyrics(
    val itemId: Long = 0,
    val source: String = "",
    val sourceName: String = "",
    val creditUrl: String = "",
    val synced: Boolean = false,
    val lines: List<LyricLine> = emptyList(),
    val plain: String = "",
    val instrumental: Boolean = false,
    val offsetMs: Double = 0.0,
    val failed: String = "",
    val online: Boolean = false,
    val tried: Boolean = false,
    val canEdit: Boolean = false,
    val retry: Boolean = false,
) {
    // Only timed lines follow the music.
    val timed: List<LyricLine> get() = if (synced) lines else emptyList()

    // The line sung at this moment, or -1 before the first: the website's lineAt, with a timing being tried out.
    fun lineAt(seconds: Double, offset: Double = offsetMs): Int = lineIndex(timed, seconds * 1000 - offset)
}

// The last line that has started by this many milliseconds, or -1.
fun lineIndex(lines: List<LyricLine>, ms: Double): Int {
    var lo = 0
    var hi = lines.size - 1
    var at = -1
    while (lo <= hi) {
        val mid = (lo + hi) ushr 1
        if (lines[mid].t <= ms) { at = mid; lo = mid + 1 } else hi = mid - 1
    }
    return at
}

// Another version of a song's words, from POST /music/lyrics/{id}/search.
@Serializable
data class FoundLyrics(
    val provider: String = "",
    val id: String = "",
    val title: String = "",
    val artist: String = "",
    val album: String = "",
    val durationSec: Double? = null,
    val hasSynced: Boolean = false,
    val instrumental: Boolean = false,
) {
    // "Timed · same length", "Words only · 12 s different", as the website's list says.
    fun facts(songSeconds: Double?): String {
        val kind = if (instrumental) "No words" else if (hasSynced) "Timed" else "Words only"
        val found = durationSec ?: 0.0
        val song = songSeconds ?: 0.0
        if (found == 0.0 || song == 0.0) return kind
        val off = kotlin.math.abs(found - song)
        return "$kind · ${if (off < 3) "same length" else "${Math.round(off)} s different"}"
    }
}

// Something beside an album to read (GET /music/extras/{id}): a booklet, which is a PDF, or text.
@Serializable
data class Extra(val name: String = "", val kind: String = "", val size: Long = 0) {
    val isBooklet: Boolean get() = kind == "booklet"
}

@Serializable
data class ExtraText(val text: String = "")

// The volume correction a file is tagged with (GET /music/loudness/{id}): each may be missing.
@Serializable
data class Loudness(val trackDb: Double? = null, val albumDb: Double? = null, val trackPeak: Double? = null, val albumPeak: Double? = null)

// Songs tied to their music videos (GET /music/links/{id}, docs/CLIENT-API.md, Music videos): the song or the video at
// one end of a tie, as /music/links and /music/videos send it.
@Serializable
data class MusicLinkSide(
    val id: Long = 0,
    val libraryId: Long = 0,
    val title: String = "",
    // A song's artist (its album's when it has none of its own), or a video's.
    val artist: String = "",
    val album: String = "",
    val runtimeSec: Double = 0.0,
    val updatedAt: Long = 0,
)

// `syncMs` is where the song starts in the video; missing when the two don't line up. `state` is `tied`, or
// `suggested` for an administrator to look at.
@Serializable
data class MusicLink(
    val songId: Long = 0,
    val videoId: Long = 0,
    val state: String = "",
    val how: String = "",
    val syncMs: Long? = null,
    val song: MusicLinkSide = MusicLinkSide(),
    val video: MusicLinkSide = MusicLinkSide(),
)

// What one song or video is tied to. `role` is `song`, `video`, or empty for what can't be tied.
@Serializable
data class MusicLinks(
    val itemId: Long = 0,
    val role: String = "",
    val tied: List<MusicLink> = emptyList(),
    val suggested: List<MusicLink> = emptyList(),
    val canEdit: Boolean = false,
)

// A music video in a music library's Music videos: the creator video card, with the song it's tied to when this person
// may see that song.
@Serializable
data class MusicVideoCard(
    val id: Long = 0,
    val libraryId: Long = 0,
    val title: String = "",
    val durationSec: Double = 0.0,
    val vertical: Boolean = false,
    val creatorId: Long = 0,
    // Whose it is: the artist.
    val creator: String = "",
    val hasAvatar: Boolean = false,
    val uploadDate: String = "",
    // Plays on this server, and what the source said when it was archived.
    val views: Long = 0,
    val origViews: Long = 0,
    val positionSec: Double = 0.0,
    val watched: Boolean = false,
    val updatedAt: Long = 0,
    val song: MusicLinkSide? = null,
    val syncMs: Long? = null,
)

@Serializable
data class MusicVideoPage(val videos: List<MusicVideoCard> = emptyList(), val more: Boolean = false)

// How a stream's conversion keeps up with its player: GET /hls/{id}/work (docs/CLIENT-API.md, Quality).
@Serializable
data class StreamPace(
    // Seconds of the film made per second; 0 before it has been measured.
    val speed: Double = 0.0,
    val rate: Double = 1.0,
    val leadSec: Double = 0.0,
    val keepingUp: Boolean = true,
    // The server's faster setting is already in use: only a lower quality or speed would help.
    val fastest: Boolean = false,
)

@Serializable
data class StreamWork(val encoder: String = "", val pace: StreamPace? = null)

// The stream as it reaches the player: /playback's `output`.
@Serializable
data class StreamOutput(val width: Int = 0, val height: Int = 0, val videoCodec: String = "", val encoder: String = "")
