// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import AVKit
import Network
import SwiftUI
import VideoToolbox
import WittyKit

// The system's player does the seek bar, the remote, AirPlay, HDR and the screen reader. This drives
// it: asks the server what to play, saves progress, gets over failures and moves on to the next
// episode. The rules are in docs/CLIENT-API.md.
//
// Lock-screen and Control Center controls come from the system's player too. It keeps the now-playing
// information up to date itself (`updatesNowPlayingInfoCenter`, on by default) from `externalMetadata`,
// and answers the remote commands, so writing to MPNowPlayingInfoCenter here would only fight it.
/// Where the film is, a few times a second, for the phone's and tablet's controls. Kept apart from the model so
/// the rest of the player isn't drawn again with every tick.
@MainActor
final class VideoClock: ObservableObject {
    /// The film's time, and how far it has loaded.
    @Published var time = 0.0
    @Published var buffered = 0.0
    @Published var playing = false
    @Published var waiting = false
    @Published var rate: Float = 1
}

@MainActor
final class PlaybackModel: ObservableObject {
    let player = AVPlayer()
    let clockface = VideoClock()
    /// Played to the end with nothing after it: the website's player stays, offering something else.
    @Published var ended = false
    @Published var item: Item?
    @Published var stream: Playback?
    @Published var error = ""
    /// What the player says about a server converting slower than the video plays, for a few seconds.
    @Published var paceNote = ""
    /// Inside the intro: where to skip to.
    @Published var introEnd: Double?
    /// The last thirty seconds, with something to go on to.
    @Published var offerNext = false
    /// Seconds left before the next episode starts, while counting down.
    @Published var countdown: Int?
    /// While the video floats over other apps, going to the background isn't a reason to pause.
    var inPictureInPicture = false
    /// The person paused it (the play button), as against the system pausing it for a call: a call that ends plays on
    /// only what was playing (WittyKit's InterruptionRule).
    private var pausedByPerson = false
    private var playingBeforeCall = false
    var onFinished: (@MainActor (Int64?) -> Void)?
    /// Another device or a watch party steering this player: see RemoteHub.swift. Nil, it plays by itself.
    weak var steering: PlaybackSteering?
    /// Where to start and which tracks, when something other than the person's own resume point decides.
    var preset: PlaybackPreset?
    #if os(tvOS)
    /// More for the system player's bar: Play on another device, and Watch party.
    var extraMenus: [UIMenuElement] = []
    #endif
    /// Skip recap, intro, adverts and credits, and skipping by itself: see MediaSkips.swift.
    let skips = SkipDriver()
    /// The speeds offered, up to the server's limit (GET /prefs).
    @Published var speeds = PlayerSpeeds.offered(max: nil)
    /// Apple TV's scenes grid is open over the film, which waits meanwhile.
    @Published var scenesOpen = false
    private var resumeAfterScenes = false

    func openScenes() {
        if player.timeControlStatus != .paused && steering == nil { player.pause(); resumeAfterScenes = true }
        scenesOpen = true
    }

    func closeScenes(playFrom start: Double? = nil) {
        scenesOpen = false
        if let start { seek(toFilm: start) }
        if resumeAfterScenes { resumeAfterScenes = false; player.play() }
    }

    private var clock = PlaybackClock()
    private var retry = RetryBudget()
    /// Goes up every time what's playing is replaced or stopped. Anything still running from
    /// before can tell it has been left behind, however long the network took to answer.
    private var generation = 0
    private var active = false
    private var everStarted = false
    private var playWhenReady = true
    private var waitingForNetwork = false

    private var client: WittyClient?
    private(set) var id: Int64 = 0
    private var audio: Int?
    private var subtitle: Int?
    /// The viewer's choice of size and rate: nil leaves it to the server (Auto).
    private var quality: String?

    private var timeObserver: Any?
    private var fastObserver: Any?
    private var endObserver: NSObjectProtocol?
    private var failObserver: NSObjectProtocol?
    private var interruptionObserver: NSObjectProtocol?
    private var statusObserver: NSKeyValueObservation?
    private var waitingObserver: NSKeyValueObservation?
    private var monitor: NWPathMonitor?
    private var failedItem: ObjectIdentifier?
    private var readyItem: ObjectIdentifier?
    private var countdownTask: Task<Void, Never>?
    private var retryTask: Task<Void, Never>?
    private var stallTask: Task<Void, Never>?

    /// What this device can do, asked each time as a TV's output or a phone's network can change.
    private var facts: DeviceFacts {
        let hevc = VTIsHardwareDecodeSupported(kCMVideoCodecType_HEVC)
        let av1 = VTIsHardwareDecodeSupported(CMVideoCodecType(0x6176_3031)) // 'av01'
        var hdr: [String] = []
        #if os(tvOS)
        let modes = AVPlayer.availableHDRModes
        if modes.contains(.hdr10) { hdr.append("hdr10") }
        if modes.contains(.hlg) { hdr.append("hlg") }
        if modes.contains(.dolbyVision) { hdr.append("dv5") }
        let kind = DeviceFacts.Kind.tv
        #elseif os(macOS)
        if AVPlayer.eligibleForHDRPlayback { hdr = ["hdr10", "hlg"] }
        let kind = DeviceFacts.Kind.computer
        #elseif os(visionOS)
        // A headset is held to what suits an iPad: one person, a large screen, often on battery.
        if AVPlayer.eligibleForHDRPlayback { hdr = ["hdr10", "hlg"] }
        let kind = DeviceFacts.Kind.tablet
        #else
        if AVPlayer.eligibleForHDRPlayback { hdr = ["hdr10", "hlg"] }
        let kind: DeviceFacts.Kind = UIDevice.current.userInterfaceIdiom == .pad ? .tablet : .phone
        #endif
        #if os(macOS)
        let channels: Int? = nil
        #else
        let channels: Int? = AVAudioSession.sharedInstance().maximumOutputNumberOfChannels
        #endif
        let path = monitor?.currentPath
        return DeviceFacts(kind: kind, hevc: hevc, av1: av1, hdr: hdr, audioChannels: channels,
                           costlyNetwork: path?.isExpensive == true || path?.isConstrained == true)
    }

    /// Safe to call again: coming back to a screen runs its task again, and it was either
    /// left running, or stopped and has to start from where it got to.
    func start(id: Int64, client: WittyClient, startOver: Bool) async {
        guard !active else { return }
        active = true
        generation += 1
        let run = generation
        self.id = id
        self.client = client
        error = ""
        clock = PlaybackClock()
        retry.reset()
        failedItem = nil
        readyItem = nil
        let beginning = startOver && !everStarted
        everStarted = true
        let given = preset
        preset = nil
        if let given {
            audio = given.audio ?? audio
            subtitle = given.subtitle ?? subtitle
        }
        activateAudio()
        watchNetwork()
        watchPlayer()
        do {
            let fetched = try await client.item(id)
            guard run == generation else { return }
            item = fetched
        } catch {
            guard run == generation else { return }
            show(error)
            return
        }
        // The speeds the bar offers stop at the server's limit.
        if let prefs = try? await client.prefs(), run == generation { speeds = PlayerSpeeds.offered(max: prefs.maxSpeed) }
        // Left out, startSec lets the server resume where the viewer stopped.
        await open(startSec: given?.startSec ?? (beginning ? 0 : nil))
    }

    /// Started and not stopped: it can be shown again from the dock.
    var isRunning: Bool { active }

    func togglePlay() {
        if steering?.steerToggle(self) == true { return }
        if player.timeControlStatus == .paused {
            if ended {
                ended = false
                seek(toFilm: 0)
            }
            pausedByPerson = false
            player.play()
        } else {
            pausedByPerson = true
            player.pause()
        }
    }

    /// How far ahead the player loads at a speed: the system's own choice (0) at normal speed or slower,
    /// and 30 seconds of the viewer's time faster than that, as the website and the Android app keep.
    nonisolated static func forwardBuffer(_ rate: Float) -> TimeInterval {
        rate > 1 ? min(30 * Double(rate), 300) : 0
    }

    /// Faster or slower without changing the pitch of voices, and kept when the stream is replaced.
    func setSpeed(_ rate: Float) {
        if steering?.steerSpeed(self, rate) == true { return }
        clockface.rate = rate
        player.defaultRate = rate
        if player.timeControlStatus != .paused { player.rate = rate }
        // Faster uses up what was loaded faster: load further ahead, and have the server convert further ahead.
        player.currentItem?.preferredForwardBufferDuration = Self.forwardBuffer(rate)
        keepInStep(rate)
        if let client, let id = stream?.streamId, !id.isEmpty, stream?.protocolName == "hls" {
            Task.detached { try? await client.setStreamRate(id, rate: Double(rate)) }
        }
    }

    /// A change of speed can leave the sound and the picture apart for good (the owner's "4× then back to
    /// normal"): a seek to where it is lines them up again. Once the speed has stayed put for a moment,
    /// and only for a real change, as the website and the Android app do (KeepInStep).
    private var settledRate: Float = 1
    private var realignTask: Task<Void, Never>?

    private func keepInStep(_ rate: Float) {
        realignTask?.cancel()
        realignTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 400_000_000)
            guard let self, !Task.isCancelled, PaceRules.realignNeeded(from: self.settledRate, to: rate) else { return }
            self.settledRate = rate
            guard self.player.timeControlStatus == .playing, let item = self.player.currentItem else { return }
            item.seek(to: self.player.currentTime(), toleranceBefore: .zero, toleranceAfter: .zero, completionHandler: nil)
        }
    }

    /// The gear's Streaming choice: kept on this device, and the video asked for again at the same place.
    func setStreaming(_ choice: DeviceStreaming) {
        DeviceStreaming.save(choice)
        playWhenReady = player.timeControlStatus != .paused
        let at = clock.saveable ?? clock.filmSeconds
        Task { await open(startSec: at, replace: true) }
    }

    /// What this connection carries, kept for a few minutes as the website keeps it, for robust streams.
    private static var measured: (kbps: Double, at: Date)?
    private static var serverMode: (mode: String?, at: Date)?

    private func streamingFacts(_ client: WittyClient) async -> (String?, Double?) {
        let choice = DeviceStreaming.load()
        if Self.serverMode == nil || Date().timeIntervalSince(Self.serverMode!.at) > 60 {
            Self.serverMode = ((try? await client.capabilities())?.remoteStreaming, Date())
        }
        guard choice.measures(serverMode: Self.serverMode?.mode) else { return (choice.asked, nil) }
        if let known = Self.measured, Date().timeIntervalSince(known.at) < 600 { return (choice.asked, known.kbps) }
        let kbps = await client.measureSpeed()
        if kbps > 50 { Self.measured = (kbps, Date()) }
        return (choice.asked, kbps > 50 ? kbps : nil)
    }

    func choose(audio: Int? = nil, subtitle: Int? = nil) {
        if let audio { self.audio = audio; rememberTrack(stream?.audio?.first { $0.index == audio }, "audio") }
        if let subtitle { self.subtitle = subtitle; rememberTrack(stream?.subtitles?.first { $0.index == subtitle }, "subtitle") }
        playWhenReady = player.timeControlStatus != .paused
        let at = clock.saveable ?? clock.filmSeconds
        Task { await open(startSec: at) }
    }

    /// A conversion slower than this speed stops every few seconds to catch up. The server goes faster by
    /// itself first; then the player asks for the next size down at the same place and says why, as the
    /// website and the Android app do. A quality the viewer chose is kept, and they are told instead.
    private var paceWatch: Task<Void, Never>?
    private var autoQuality: String?

    private func watchPace(_ answer: Playback, client: WittyClient) {
        paceWatch?.cancel()
        guard answer.decision == "transcode", let id = answer.streamId, !id.isEmpty else { return }
        paceWatch = Task { @MainActor [weak self] in
            var behind = 0
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 5_000_000_000)
                guard let self, !Task.isCancelled else { return }
                // Paused by the viewer, not waiting for the stream: a server that can't keep up stalls the player.
                guard self.player.timeControlStatus != .paused else { behind = 0; continue }
                guard let p = await client.streamPace(id) else { continue }
                behind = (!p.keepingUp && p.speed > 0) ? behind + 1 : 0
                guard p.fastest, behind >= 2 else { continue }
                let height = answer.output?.height ?? 0
                let lower = PaceRules.lowerHeight(height)
                let chosen = !(self.quality ?? "").isEmpty && self.quality != "auto" && self.quality != self.autoQuality
                switch PaceRules.step(speed: p.speed, rate: p.rate, height: height, viewerChose: chosen) {
                case .lower:
                    self.autoQuality = "h\(lower)"
                    self.paceNote = PaceRules.steppedDown(speed: p.speed, rate: p.rate, height: lower)
                    self.choose(quality: "h\(lower)")
                case .slower:
                    // The speed it keeps up with, and the menu stops there for this video (the next one asks the server again).
                    let to = PaceRules.sustainableRate(speed: p.speed, rate: p.rate)
                    self.speeds = self.speeds.filter { $0 <= to }
                    self.setSpeed(Float(to))
                    self.paceNote = PaceRules.slower(rate: p.rate, to: to)
                    behind = 0
                    try? await Task.sleep(nanoseconds: 8_000_000_000)
                    self.paceNote = ""
                    continue
                case .tell:
                    self.paceNote = PaceRules.tooSlow(speed: p.speed, rate: p.rate)
                }
                try? await Task.sleep(nanoseconds: 8_000_000_000)
                self.paceNote = ""
                return
            }
        }
    }

    /// The quality menu's choice ("" for Auto, "original", or a size): the stream is asked for again at the same place.
    func choose(quality: String) {
        self.quality = quality
        playWhenReady = player.timeControlStatus != .paused
        let at = clock.saveable ?? clock.filmSeconds
        Task { await open(startSec: at, replace: true) }
    }

    /// After a failure: from the last good place, or wherever the server says if there wasn't one.
    func tryAgain() {
        error = ""
        waitingForNetwork = false
        retry.reset()
        failedItem = nil
        playWhenReady = true
        if item == nil, let client {
            active = false
            Task { await start(id: id, client: client, startOver: false) }
        } else {
            let at = clock.saveable
            Task { await open(startSec: at, replace: true) }
        }
    }

    private func open(startSec: Double?, replace: Bool = false) async {
        guard active, let client else { return }
        let run = generation
        clock.switching()
        let device = facts
        #if os(iOS) || os(visionOS)
        let (streaming, kbps) = await streamingFacts(client)
        guard run == generation else { return }
        #else
        let (streaming, kbps): (String?, Double?) = (nil, nil)
        #endif
        let request = PlaybackRequest(profile: device.profile, capabilities: device.capabilities, audio: audio, subtitle: subtitle, startSec: startSec,
                                      streaming: streaming, measuredKbps: kbps, quality: quality, rate: clockface.rate == 1 ? nil : Double(clockface.rate))
        do {
            let answer = try await client.playback(id, request)
            guard run == generation else {
                // Left while it was being asked for. Don't leave the conversion running.
                endOnServer(answer.streamId)
                return
            }
            let before = stream
            stream = answer
            clock.switching(startsAt: answer.offset + (answer.startAtSec ?? 0))
            skips.opened(item: id, stream: answer, client: client)
            watchPace(answer, client: client)
            ClientLog.shared.session = answer.streamId ?? ""
            error = ""
            if replace || answer.url != before?.url {
                // The address already carries a short-lived stream token.
                guard let url = client.mediaURL(answer.url) else {
                    error = "The server sent an address that can't be used."
                    return
                }
                load(url, startAt: answer.startAtSec)
                if let old = before?.streamId, old != answer.streamId { endOnServer(old) }
            } else {
                // The same stream: the player can do this by itself.
                clock.ready()
                if let startSec, abs(startSec - clock.filmSeconds) > 2 {
                    _ = await player.seek(to: CMTime(seconds: max(0, startSec - answer.offset), preferredTimescale: 600))
                }
                await pickTracks(answer)
            }
        } catch {
            guard run == generation else { return }
            show(error)
        }
    }

    private func load(_ url: URL, startAt: Double?) {
        let next = AwayCookie.playerItem(url)
        // Faster or slower with voices at their own pitch, and the sound kept with the picture: the same
        // stretching as music and watch parties use, rather than whatever this system's default is.
        next.audioTimePitchAlgorithm = .timeDomain
        next.preferredForwardBufferDuration = Self.forwardBuffer(clockface.rate)
        #if !os(macOS)
        addMetadata(to: next)
        #endif
        let itemId = ObjectIdentifier(next)
        failedItem = nil
        readyItem = nil
        if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
        if let failObserver { NotificationCenter.default.removeObserver(failObserver) }
        endObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: next, queue: .main) { [weak self] _ in
            Task { @MainActor [weak self] in self?.finished() }
        }
        failObserver = NotificationCenter.default.addObserver(forName: .AVPlayerItemFailedToPlayToEndTime, object: next, queue: .main) { [weak self] note in
            let problem = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error
            Task { @MainActor [weak self] in self?.failed(problem, item: itemId) }
        }
        // A stream that never starts only shows up here, not in the notification above.
        statusObserver = next.observe(\.status) { [weak self] observed, _ in
            let status = observed.status
            let problem = observed.error
            Task { @MainActor [weak self] in
                switch status {
                case .readyToPlay: await self?.becameReady(itemId, startAt: startAt)
                case .failed: self?.failed(problem, item: itemId)
                default: break
                }
            }
        }
        player.replaceCurrentItem(with: next)
    }

    /// A seek before this is ignored or lost, and a play before it plays from the wrong place.
    private func becameReady(_ itemId: ObjectIdentifier, startAt: Double?) async {
        guard active, readyItem != itemId, let current = player.currentItem, ObjectIdentifier(current) == itemId else { return }
        readyItem = itemId
        let run = generation
        if let startAt, startAt > 0 {
            _ = await player.seek(to: CMTime(seconds: startAt, preferredTimescale: 600))
        }
        guard run == generation else { return }
        clock.ready()
        if playWhenReady { player.play() }
        playWhenReady = true
        if let stream { await pickTracks(stream) }
    }

    /// Sound and text tracks inside a stream are switched in the player, and nothing else knows
    /// which one the server chose. Picture subtitles and "off" are nothing to choose here.
    private func pickTracks(_ answer: Playback) async {
        guard let current = player.currentItem else { return }
        if let tracks = answer.audio, tracks.count > 1, let wanted = tracks.first(where: { $0.index == answer.audioIndex }),
           let group = try? await current.asset.loadMediaSelectionGroup(for: .audible) {
            select(wanted, among: tracks, in: group, on: current)
        }
        guard let group = try? await current.asset.loadMediaSelectionGroup(for: .legible) else { return }
        let inPlayer = answer.subtitleDelivery == "hls" || answer.subtitleDelivery == "embedded"
        if inPlayer, let tracks = answer.subtitles, let wanted = tracks.first(where: { $0.index == answer.subtitleIndex }) {
            select(wanted, among: tracks, in: group, on: current)
        } else if player.currentItem === current {
            current.select(nil, in: group)
        }
    }

    private func select(_ wanted: Track, among tracks: [Track], in group: AVMediaSelectionGroup, on current: AVPlayerItem) {
        guard player.currentItem === current else { return }
        let options = group.options.map { TrackOption(language: $0.extendedLanguageTag ?? $0.locale?.identifier, name: $0.displayName) }
        if let at = TrackMatch.pick(wanted: wanted, among: tracks, options: options) {
            current.select(group.options[at], in: group)
        }
    }

    /// An expired token or a stream that went away: ask again from the same place. One item can say
    /// it failed in both of the ways above, which counts as one. The detail is for the log only.
    private func failed(_ problem: Error?, item: ObjectIdentifier) {
        guard active, failedItem != item else { return }
        failedItem = item
        // The profile's screen time is up: the time-up screen says so and closes this player (Household.swift).
        if Household.caught(problem) { player.pause(); return }
        let detail = problem.map { problem -> String in
            let found = problem as NSError
            return "\(found.domain) \(found.code): \(found.localizedDescription)"
        } ?? "no details"
        guard let wait = retry.next() else {
            ClientLog.shared.report("error", "player", "Playback failed: \(detail)", session: stream?.streamId ?? "")
            noteConnection(problem)
            player.pause()
            error = "This stopped playing, and starting it again didn't work."
            return
        }
        ClientLog.shared.report("warn", "player", "Playback failed: \(detail)", session: stream?.streamId ?? "")
        let at = clock.saveable
        let run = generation
        retryTask?.cancel()
        retryTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: Pause.nanoseconds(wait))
            guard !Task.isCancelled, let self, run == self.generation else { return }
            await self.open(startSec: at, replace: true)
        }
    }

    /// Words for the screen, and a note to try again by itself when it's the network.
    private func show(_ problem: Error) {
        let trouble = Problem.of(problem)
        if trouble == .cancelled { return }
        if Household.caught(problem) { player.pause(); return }
        // The screen says there's a problem, so nothing should carry on playing behind it.
        player.pause()
        waitingForNetwork = trouble.isConnection
        let words = plainWords(trouble)
        error = words.isEmpty ? "The server no longer accepts this sign-in." : words
    }

    private func noteConnection(_ problem: Error?) {
        if let problem, Problem.of(problem).isConnection { waitingForNetwork = true }
    }

    private func finished() {
        guard active, countdown == nil else { return }
        saveFinished()
        if steering?.steerEnded(self) == true { return }
        guard stream?.nextId != nil else {
            #if os(tvOS)
            onFinished?(nil)
            #else
            // The website's player stays at the end, offering something to watch next.
            ended = true
            #endif
            return
        }
        startCountdown()
    }

    private func startCountdown() {
        countdown = 8
        countdownTask?.cancel()
        countdownTask = Task { [weak self] in
            while let left = self?.countdown, left > 0 {
                try? await Task.sleep(nanoseconds: 1_000_000_000)
                if Task.isCancelled { return }
                self?.countdown = left - 1
            }
            self?.onFinished?(self?.stream?.nextId)
        }
    }

    /// The website's Dismiss: no countdown, and nothing else changes.
    func stopCountdown() {
        countdownTask?.cancel()
        countdown = nil
    }

    func cancelCountdown() {
        countdownTask?.cancel()
        countdown = nil
        onFinished?(nil)
    }

    /// Straight on to the next one, from the button or the end of the countdown.
    func playNext() {
        countdownTask?.cancel()
        countdown = nil
        onFinished?(stream?.nextId)
    }

    private func tick(_ inPlayer: Double) {
        guard active else { return }
        let playing = player.timeControlStatus == .playing
        if playing { retry.played(seconds: 1) }
        if clock.tick(playerSeconds: inPlayer, offset: stream?.offset ?? 0, playing: playing) { save() }
        // Only published when they change: these redraw the whole screen, once a second otherwise.
        let intro = stream?.intro
        let skip = intro.flatMap { clock.filmSeconds >= $0.startSec && clock.filmSeconds < $0.endSec - 1 ? $0.endSec : nil }
        if skip != introEnd { introEnd = skip }
        if let to = skips.tick(film: clock.filmSeconds, duration: stream?.durationSec ?? item?.runtimeSec ?? 0, hasNext: stream?.nextId != nil,
                               playing: playing, rate: Double(player.rate)) {
            skips.jump { seek(toFilm: to) }
        }
        let near = stream?.nextId != nil && clock.nearEnd(duration: stream?.durationSec)
        if near != offerNext { offerNext = near }
    }

    /// Goes past what a growing stream has so far by opening a new one.
    func seek(toFilm target: Double) {
        if steering?.steerSeek(self, to: target) == true { return }
        guard let current = stream else { return }
        skips.seeked()
        let known = player.currentItem?.seekableTimeRanges.last?.timeRangeValue.end.seconds
        switch current.seekPlan(toFilm: target, seekableEnd: known) {
        case .inPlayer(let at):
            player.seek(to: CMTime(seconds: at, preferredTimescale: 600))
        case .reopen(let at):
            Task { await open(startSec: at) }
        }
    }

    func skipIntro() {
        if let end = introEnd { seek(toFilm: end) }
    }

    /// In its own task: the last save happens as the screen is leaving.
    /// `leaving`: the app is going to the background, so the system is asked for the time to send it first.
    private func save(leaving: Bool = false) {
        guard let client, let at = clock.saveable, let duration = stream?.durationSec ?? item?.runtimeSec else { return }
        let id = id
        #if canImport(UIKit)
        let time = leaving ? BackgroundTime("Keep the place in the film") : nil
        Task {
            try? await client.saveProgress(id, positionSec: at, durationSec: duration)
            time?.end()
        }
        #else
        Task.detached { try? await client.saveProgress(id, positionSec: at, durationSec: duration) }
        #endif
    }

    /// Past the end, which is what makes it count as watched.
    private func saveFinished() {
        guard let client, let duration = stream?.durationSec ?? item?.runtimeSec else { return }
        let id = id
        Task.detached { try? await client.saveProgress(id, positionSec: duration, durationSec: duration) }
    }

    private func endOnServer(_ streamId: String?) {
        guard let client, let streamId, !streamId.isEmpty else { return }
        Task.detached { try? await client.stopStream(streamId) }
    }

    /// Going to the background on a TV or a phone: keep the place, and stop, unless it's floating.
    func sceneChanged(_ phase: ScenePhase) {
        guard active, phase != .active else { return }
        clock.tick(playerSeconds: player.currentTime().seconds, offset: stream?.offset ?? 0, playing: false)
        save(leaving: true)
        #if !os(macOS)
        if phase == .background, !inPictureInPicture { player.pause() }
        #endif
    }

    func stop() {
        guard active else { return }
        clock.tick(playerSeconds: player.currentTime().seconds, offset: stream?.offset ?? 0, playing: false)
        save()
        generation += 1
        active = false
        player.pause()
        countdownTask?.cancel()
        retryTask?.cancel()
        stallTask?.cancel()
        if let timeObserver { player.removeTimeObserver(timeObserver) }
        timeObserver = nil
        if let fastObserver { player.removeTimeObserver(fastObserver) }
        fastObserver = nil
        for observer in [endObserver, failObserver, interruptionObserver].compactMap({ $0 }) {
            NotificationCenter.default.removeObserver(observer)
        }
        endObserver = nil
        failObserver = nil
        interruptionObserver = nil
        statusObserver = nil
        waitingObserver = nil
        monitor?.cancel()
        monitor = nil
        ClientLog.shared.session = ""
        paceWatch?.cancel()
        player.replaceCurrentItem(with: nil)
        deactivateAudio()
        // Stops the conversion straight away instead of letting it run on.
        endOnServer(stream?.streamId)
        stream = nil
        skips.reset()
        introEnd = nil
        offerNext = false
        countdown = nil
    }

    private func watchPlayer() {
        if let timeObserver { player.removeTimeObserver(timeObserver) }
        timeObserver = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 1, preferredTimescale: 1), queue: .main) { [weak self] time in
            let seconds = time.seconds
            Task { @MainActor [weak self] in self?.tick(seconds) }
        }
        #if !os(tvOS)
        if let fastObserver { player.removeTimeObserver(fastObserver) }
        fastObserver = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 0.25, preferredTimescale: 600), queue: .main) { [weak self] time in
            let seconds = time.seconds
            Task { @MainActor [weak self] in self?.showTime(seconds) }
        }
        #endif
        // Stuck waiting for far longer than a slow network explains. The player would wait for ever.
        waitingObserver = player.observe(\.timeControlStatus) { [weak self] observed, _ in
            let waiting = observed.timeControlStatus == .waitingToPlayAtSpecifiedRate
            Task { @MainActor [weak self] in self?.waitingChanged(waiting) }
        }
    }

    private func showTime(_ inPlayer: Double) {
        guard active, inPlayer.isFinite else { return }
        let offset = stream?.offset ?? 0
        let face = clockface
        let film = max(0, inPlayer + offset)
        if abs(face.time - film) >= 0.2 { face.time = film }
        if let loaded = player.currentItem?.loadedTimeRanges.last?.timeRangeValue.end.seconds, loaded.isFinite {
            let end = loaded + offset
            if abs(face.buffered - end) >= 1 { face.buffered = end }
        }
        let playing = player.timeControlStatus != .paused
        if face.playing != playing { face.playing = playing }
        let waiting = player.timeControlStatus == .waitingToPlayAtSpecifiedRate
        if face.waiting != waiting { face.waiting = waiting }
        if playing, ended { ended = false }
    }

    private func waitingChanged(_ waiting: Bool) {
        stallTask?.cancel()
        stallTask = nil
        guard waiting, active, let current = player.currentItem else { return }
        let itemId = ObjectIdentifier(current)
        stallTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 30_000_000_000)
            guard !Task.isCancelled else { return }
            self?.failed(nil, item: itemId)
        }
    }

    /// Nothing is polled. When the network comes back after it was the reason for stopping, carry on.
    private func watchNetwork() {
        monitor?.cancel()
        let watching = NWPathMonitor()
        watching.pathUpdateHandler = { [weak self] path in
            let online = path.status == .satisfied
            Task { @MainActor [weak self] in self?.networkChanged(online: online) }
        }
        watching.start(queue: DispatchQueue.global(qos: .utility))
        monitor = watching
    }

    private func networkChanged(online: Bool) {
        guard online, waitingForNetwork, active else { return }
        tryAgain()
    }

    // MARK: Sound

    /// Without `.playback` nothing is heard with the silent switch on. A failure here is no reason
    /// not to try playing, so it goes in the log and carries on.
    private func activateAudio() {
        #if !os(macOS)
        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playback, mode: .moviePlayback)
            try session.setActive(true)
        } catch {
            ClientLog.shared.warn("player", "The audio session couldn't start: \((error as NSError).code)")
        }
        // The player pauses itself for a phone call. After it, the video plays on only if it was playing, the system says
        // it may, and the app is on screen or floating: never sound behind the lock screen, never a film paused by hand.
        if let interruptionObserver { NotificationCenter.default.removeObserver(interruptionObserver) }
        interruptionObserver = NotificationCenter.default.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: .main) { [weak self] note in
            guard let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt, let kind = AVAudioSession.InterruptionType(rawValue: raw) else { return }
            let options = AVAudioSession.InterruptionOptions(rawValue: (note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt) ?? 0)
            Task { @MainActor [weak self] in
                guard let self else { return }
                if kind == .began {
                    self.playingBeforeCall = !self.pausedByPerson && !self.ended
                    return
                }
                let resume = InterruptionRule.resumes(playingAtBegin: self.playingBeforeCall, shouldResume: options.contains(.shouldResume),
                                                      onScreen: UIApplication.shared.applicationState == .active,
                                                      pictureInPicture: self.inPictureInPicture)
                self.playingBeforeCall = false
                // Through togglePlay, so a watch party steering this player hears of it.
                if resume, self.active, self.player.timeControlStatus == .paused { self.togglePlay() }
            }
        }
        #endif
    }

    private func deactivateAudio() {
        #if !os(macOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
    }

    // MARK: What the system shows

    #if !os(macOS)
    /// For the info panel on Apple TV, the lock screen and Control Center.
    private func addMetadata(to next: AVPlayerItem) {
        guard let item else { return }
        func entry(_ identifier: AVMetadataIdentifier, _ value: String) -> AVMetadataItem {
            let made = AVMutableMetadataItem()
            made.identifier = identifier
            made.value = value as NSString
            made.extendedLanguageTag = "und"
            return made
        }
        var entries = [entry(.commonIdentifierTitle, item.showTitle?.isEmpty == false ? "\(item.showTitle ?? "") · \(item.episodeLabel)" : item.title)]
        if item.showTitle?.isEmpty == false { entries.append(entry(.iTunesMetadataTrackSubTitle, item.title)) }
        if let overview = item.overview, !overview.isEmpty { entries.append(entry(.commonIdentifierDescription, overview)) }
        next.externalMetadata = entries
        guard let client, let poster = client.posterURL(item) else { return }
        Task { [weak next] in
            // A picture is a nice extra, and has to be small enough to hand around.
            guard let data = try? await client.imageData(poster), data.count <= 2 * 1024 * 1024, let next else { return }
            let art = AVMutableMetadataItem()
            art.identifier = .commonIdentifierArtwork
            art.value = data as NSData
            art.dataType = (data.first == 0x89 ? kCMMetadataBaseDataType_PNG : kCMMetadataBaseDataType_JPEG) as String
            art.extendedLanguageTag = "und"
            next.externalMetadata.append(art)
        }
    }
    #endif
}

#if os(macOS)
private struct PlayerHost: NSViewRepresentable {
    @ObservedObject var playback: PlaybackModel
    func makeNSView(context: Context) -> AVPlayerView {
        let view = AVPlayerView()
        view.player = playback.player
        view.controlsStyle = .floating
        return view
    }
    func updateNSView(_ view: AVPlayerView, context: Context) {}
}
#else
private struct PlayerHost: UIViewControllerRepresentable {
    @ObservedObject var playback: PlaybackModel
    @ObservedObject var skips: SkipDriver

    final class Coordinator: NSObject, AVPlayerViewControllerDelegate {
        let playback: PlaybackModel
        /// What the bar was last built from, so a menu that's open isn't rebuilt from under the person.
        var builtFrom = ""

        init(_ playback: PlaybackModel) { self.playback = playback }

        #if os(iOS) || os(visionOS)
        func playerViewControllerWillStartPictureInPicture(_ controller: AVPlayerViewController) {
            Task { @MainActor [playback] in playback.inPictureInPicture = true }
        }

        func playerViewControllerDidStopPictureInPicture(_ controller: AVPlayerViewController) {
            Task { @MainActor [playback] in playback.inPictureInPicture = false }
        }
        #endif

        #if os(tvOS)
        /// The remote's scrubbing, which a watch party's host does for everyone and nobody else may.
        func playerViewController(_ controller: AVPlayerViewController, timeToSeekAfterUserNavigatedFrom old: CMTime, to target: CMTime) -> CMTime {
            MainActor.assumeIsolated { playback.steering?.steerScrub(playback, from: old, to: target) ?? target }
        }
        #endif
    }

    func makeCoordinator() -> Coordinator { Coordinator(playback) }

    func makeUIViewController(context: Context) -> AVPlayerViewController {
        let controller = AVPlayerViewController()
        controller.player = playback.player
        controller.delegate = context.coordinator
        // For the UI tests: the player is on screen.
        controller.view.accessibilityIdentifier = "player"
        #if os(tvOS)
        // Lets the TV switch to the film's frame rate and dynamic range. It may go dark for a moment.
        controller.appliesPreferredDisplayCriteriaAutomatically = true
        #else
        controller.allowsPictureInPicturePlayback = true
        controller.canStartPictureInPictureAutomaticallyFromInline = true
        #endif
        return controller
    }

    func updateUIViewController(_ controller: AVPlayerViewController, context: Context) {
        #if os(tvOS)
        // On Apple TV the choices belong in the system player's own bar, where the remote reaches them.
        let stream = playback.stream
        let rate = playback.player.defaultRate
        let shape = "\(stream?.url ?? "")|\(stream?.audioIndex ?? -2)|\(stream?.subtitleIndex ?? -2)|\(stream?.quality?.choice ?? "-")|\(rate)|\(playback.speeds.count)|\(skips.shape)|\(playback.offerNext)"
        guard shape != context.coordinator.builtFrom else { return }
        context.coordinator.builtFrom = shape
        controller.transportBarCustomMenuItems = Self.menus(playback) + playback.extraMenus
        var actions: [UIAction] = []
        actions += skips.actions(playback)
        if playback.offerNext { actions.append(UIAction(title: "Next episode") { _ in playback.playNext() }) }
        controller.contextualActions = actions
        #endif
    }

    #if os(tvOS)
    /// The bar's own menus, as Android TV's player has them: Audio, Subtitles, Quality, Speed and Scenes. Each is the
    /// system's, so the remote reaches it, the choice in use has its tick, and Back closes it.
    @MainActor static func menus(_ playback: PlaybackModel) -> [UIMenuElement] {
        let stream = playback.stream
        var menus: [UIMenuElement] = []
        // One sound track still says which language and how many speakers.
        if let audio = stream?.audio, !audio.isEmpty {
            menus.append(UIMenu(title: "Audio", image: UIImage(systemName: "speaker.wave.2"), children: inOrder(TrackWords.audioList(audio), "audio").map { track, name in
                UIAction(title: name.title, subtitle: [name.sub, name.detail].filter { !$0.isEmpty }.joined(separator: " · "),
                         state: track.index == stream?.audioIndex ? .on : .off) { _ in playback.choose(audio: track.index) }
            }))
        }
        if let subtitles = stream?.subtitles, !subtitles.isEmpty {
            let off = UIAction(title: "Off", state: (stream?.subtitleIndex ?? -1) < 0 ? .on : .off) { _ in playback.choose(subtitle: -1) }
            menus.append(UIMenu(title: "Subtitles", image: UIImage(systemName: "captions.bubble"), children: [off] + inOrder(TrackWords.subtitleList(subtitles), "subtitle").map { track, name in
                UIAction(title: name.title, subtitle: [name.sub, name.detail].filter { !$0.isEmpty }.joined(separator: " · "),
                         state: track.index == stream?.subtitleIndex ? .on : .off) { _ in playback.choose(subtitle: track.index) }
            }))
        }
        if let quality = stream?.quality {
            menus.append(UIMenu(title: "Quality", image: UIImage(systemName: "slider.horizontal.3"), children: quality.rows.map { row in
                UIAction(title: row.name, subtitle: row.detail.isEmpty ? nil : row.detail, state: row.active ? .on : .off) { _ in playback.choose(quality: row.choice) }
            }))
        }
        let rate = Double(playback.player.defaultRate)
        menus.append(UIMenu(title: "Speed", image: UIImage(systemName: "speedometer"), children: playback.speeds.map { speed in
            UIAction(title: PlayerSpeeds.words(speed), subtitle: speed > 4 ? "May be muted" : nil, state: abs(speed - rate) < 0.001 ? .on : .off) { _ in playback.setSpeed(Float(speed)) }
        }))
        if let chapters = stream?.chapters, chapters.count > 1 {
            // A grid of pictures, as on the website and Android TV, rather than a list of names.
            menus.append(UIAction(title: "Scenes", image: UIImage(systemName: "rectangle.grid.2x2")) { _ in playback.openScenes() })
        }
        return menus
    }
    #endif
}
#endif

/// Apple TV's player is the system's (its sessions look after it); iPhone, iPad and Apple Vision Pro have the
/// website's controls over the picture, and leaving keeps it playing in the dock: see VideoPlayerUI.swift.
struct PlayerScreen: View {
    let id: Int64
    let startOver: Bool

    var body: some View {
        #if os(iOS) || os(visionOS)
        PhonePlayerScreen(id: id, startOver: startOver)
        #else
        SystemPlayerScreen(id: id, startOver: startOver)
        #endif
    }
}

private struct SystemPlayerScreen: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.client) private var client
    @Environment(\.scenePhase) private var scenePhase
    @StateObject private var playback = PlaybackModel()
    let id: Int64
    let startOver: Bool
    @FocusState private var onCountdown: Bool

    private func leave() {
        if case .player? = model.path.last { model.path.removeLast() }
    }

    /// The film's end, the viewer's Cancel, or the next episode.
    private func moveOn(_ next: Int64?) {
        guard case .player? = model.path.last else { return }
        model.path.removeLast()
        // A list of tracks goes on by itself; the server only knows what follows an episode.
        if let then = next ?? ServerPages.next(after: id, in: model.playingList) { model.path.append(.player(then, startOver: false)) }
    }

    #if !os(tvOS)
    /// The system player has no place for these on iPhone, iPad and Mac.
    private var choices: some View {
        HStack(spacing: Tokens.Space.s3) {
            if playback.introEnd != nil {
                Button("Skip intro") { playback.skipIntro() }
            }
            if playback.offerNext {
                Button("Next episode") { playback.playNext() }
            }
            if let audio = playback.stream?.audio, audio.count > 1 {
                Menu("Audio") {
                    ForEach(ordered(audio, "audio")) { track in
                        Button { playback.choose(audio: track.index) } label: {
                            if track.index == playback.stream?.audioIndex { Label(track.label, systemImage: "checkmark") } else { Text(track.label) }
                        }
                    }
                }
                .accessibilityLabel("Sound track")
            }
            if let subtitles = playback.stream?.subtitles, !subtitles.isEmpty {
                Menu("Subtitles") {
                    Button { playback.choose(subtitle: -1) } label: {
                        if playback.stream?.subtitleIndex == -1 { Label("Off", systemImage: "checkmark") } else { Text("Off") }
                    }
                    ForEach(ordered(subtitles, "subtitle")) { track in
                        Button { playback.choose(subtitle: track.index) } label: {
                            if track.index == playback.stream?.subtitleIndex { Label(track.label, systemImage: "checkmark") } else { Text(track.label) }
                        }
                    }
                }
            }
        }
        .buttonStyle(.bordered)
        .padding()
    }
    #endif

    var body: some View {
        ZStack(alignment: .topTrailing) {
            Color.black.ignoresSafeArea()
            if playback.error.isEmpty {
                // No label of its own: the system's player already speaks for itself and its controls.
                PlayerHost(playback: playback, skips: playback.skips).ignoresSafeArea()
                if !playback.paceNote.isEmpty {
                    Text(playback.paceNote)
                        .foregroundStyle(.white)
                        .padding(12)
                        .background(Color.black.opacity(0.8), in: RoundedRectangle(cornerRadius: 10))
                        .padding()
                        .frame(maxWidth: 720)
                        .frame(maxWidth: .infinity, alignment: .top)
                }
            } else {
                // The player is always dark, whatever the theme. There's a way out here on any
                // device: on a TV there would otherwise be nothing to focus at all.
                ProblemView(words: playback.error, retry: { playback.tryAgain() }, back: leave)
                    .environment(\.colorScheme, .dark)
            }
            if let left = playback.countdown {
                VStack(spacing: Tokens.Space.s4) {
                    Text("\(say("nextEpisodeIn")) \(left)").font(.title2).foregroundStyle(.white)
                    Button("Play now") { playback.playNext() }.focused($onCountdown)
                    Button(say("cancel")) { playback.cancelCountdown() }
                }
                .padding(Tokens.Space.s8)
                .background(RoundedRectangle(cornerRadius: Tokens.Radius.lg).fill(Color.black.opacity(0.8)))
                .environment(\.colorScheme, .dark)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .remoteSection()
            }
            #if !os(tvOS)
            choices
            #endif
            #if os(tvOS)
            if playback.scenesOpen, let chapters = playback.stream?.chapters {
                TvScenesGrid(chapters: chapters, current: Scenes.current(chapters.map(\.start), at: playback.clockface.time),
                             picture: { index in client.sceneURL(id, sec: Scenes.pictureSec(chapters, index, duration: playback.stream?.durationSec ?? 0)) },
                             pick: { start in playback.closeScenes(playFrom: start) }, close: { playback.closeScenes() })
            }
            #endif
        }
        #if os(tvOS)
        .toolbar(.hidden, for: .tabBar)
        #endif
        #if os(iOS) || os(visionOS)
        .navigationBarTitleDisplayMode(.inline)
        .navigationTitle(playback.item?.title ?? "")
        #endif
        .onChange(of: playback.countdown != nil) { counting in
            // Focus has to come out of the player, or the remote can't reach the buttons.
            if counting {
                onCountdown = true
                announce("\(say("nextEpisodeIn")) \(playback.countdown ?? 0)")
            }
        }
        .onChange(of: scenePhase) { playback.sceneChanged($0) }
        .modifier(PlayerTogether(playback: playback))
        .task {
            // A film stops the music, whether or not the system has said so yet.
            model.listening.pauseForVideo()
            playback.onFinished = { next in moveOn(next) }
            model.remote.adopt(playback, id: id)
            playback.skips.wanted = model.has(MediaFeature.markers)
            await playback.start(id: id, client: client, startOver: startOver)
        }
        .onDisappear { playback.stop() }
    }
}

#if os(tvOS)
/// The scenes over the film on Apple TV: a grid of pictures, each with its number, name and time, the one playing
/// marked and focused first. Menu closes it and the film plays on; choosing one plays from there.
private struct TvScenesGrid: View {
    @Environment(\.palette) private var palette
    let chapters: [Chapter]
    let current: Int
    let picture: (Int) -> URL?
    let pick: (Double) -> Void
    let close: () -> Void
    @FocusState private var focused: Int?

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black.opacity(0.92).ignoresSafeArea()
            VStack(alignment: .leading, spacing: 30) {
                HStack(alignment: .firstTextBaseline, spacing: 20) {
                    Text("Scenes").font(.title2.weight(.semibold)).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                    Text("\(chapters.count) scenes · the film waits while you choose").foregroundStyle(.white.opacity(0.7))
                }
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 48), count: 4), spacing: 48) {
                            ForEach(Array(chapters.enumerated()), id: \.offset) { index, chapter in
                                Button { pick(chapter.start) } label: {
                                    VStack(alignment: .leading, spacing: 10) {
                                        ArtImage(url: picture(index), width: 400, placeholder: "\(index + 1)")
                                            .aspectRatio(16 / 9, contentMode: .fit)
                                            .overlay(alignment: .bottomTrailing) {
                                                Text(PlayerTime.format(chapter.start)).font(.caption.monospacedDigit().weight(.bold)).foregroundStyle(.white)
                                                    .padding(.horizontal, 8).background(Color.black.opacity(0.7), in: RoundedRectangle(cornerRadius: 6)).padding(8)
                                            }
                                            .overlay(alignment: .topLeading) {
                                                if index == current {
                                                    Text("Playing now").font(.caption.weight(.bold)).foregroundStyle(palette.onAccent)
                                                        .padding(.horizontal, 8).background(palette.accent, in: RoundedRectangle(cornerRadius: 6)).padding(8)
                                                }
                                            }
                                        Text("\(index + 1). \(Scenes.name(chapters, index))").font(.callout).lineLimit(1)
                                    }
                                }
                                .buttonStyle(.card)
                                .focused($focused, equals: index)
                                .id(index)
                                .accessibilityLabel("Play \(Scenes.name(chapters, index)), from \(PlayerTime.format(chapter.start))")
                            }
                        }
                        .padding(.vertical, 20)
                    }
                    .onAppear {
                        proxy.scrollTo(current, anchor: .center)
                        focused = current
                    }
                }
            }
            .padding(.horizontal, 80).padding(.top, 60)
        }
        .onExitCommand(perform: close)
        .environment(\.colorScheme, .dark)
    }
}
#endif
/// The sound track and subtitle menus list this device's languages first, then the ones picked lately, then the rest
/// by name, as the web app and the Android app do (WittyKit TrackOrder).
private func ordered(_ tracks: [Track], _ kind: String) -> [Track] {
    TrackOrder.order(uniqued(tracks), language: { $0.language }, title: { $0.label }, device: Locale.preferredLanguages,
                     recent: UserDefaults.standard.stringArray(forKey: "tracks.recent." + kind) ?? [])
}

/// Named tracks in the same order: the names count tracks as the file lists them, the menu shows them in this order.
private func inOrder(_ named: [(Track, TrackName)], _ kind: String) -> [(Track, TrackName)] {
    let names = Dictionary(named.map { ($0.0.index, $0.1) }, uniquingKeysWith: { first, _ in first })
    return ordered(named.map { $0.0 }, kind).compactMap { track in names[track.index].map { (track, $0) } }
}

private func rememberTrack(_ track: Track?, _ kind: String) {
    guard let track else { return }
    let key = "tracks.recent." + kind
    UserDefaults.standard.set(TrackOrder.remember(UserDefaults.standard.stringArray(forKey: key) ?? [], track.language), forKey: key)
}
