<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- Copyright (C) 2026 WittyWilla and contributors -->
# Mac follow-ups

**Start with WittyMediaServer's [MAC-START-HERE.md](https://github.com/wittywilla/WittyMediaServer/blob/v0.9.0-alpha/MAC-START-HERE.md)**: what the Mac needs, how to clone every repository,
and the order to do everything in. Its parts 4 to 6 are this repository's (the desktop app, iPhone and iPad, Apple
TV), and each item names the section below that has its long steps. Add new Mac work in both: an item there, the
steps here.

Newest first. Each section is one pass that needs a Mac: Xcode, the iPhone and Apple TV simulators, the macOS desktop
app. Work through the newest first, tick each box here as you go, commit the ticks, and say in the PR what ran and what
didn't. The GitHub issues labelled `mac` point at these sections.

## 0.7.0 apps on Apple: what CI built and what nobody ran (2026-11-29)

Written on the Windows PC overnight for the 0.9.0-alpha line. Nothing Apple was built or run there: WittyKit's tests
ran on Linux (the `swift:6.1-noble` container CI uses), and the App code was compiled only by each PR's macOS CI job.
No iPhone, iPad, Apple TV or simulator has run any of this. Apple apps 0.7.0 are not to be released yet (the owner's
answer 1 in `0.FuturePlans/0.9.0/README.md`). Use the client's `v0.9.0-alpha` branch and a server from WittyMediaServer's
`v0.9.0-alpha` (it must answer `apiRevision` 20 or more: until WittyMediaServer#705 lands it answers 16, and these apps
say "This server needs updating"; for the checks below build the server from #705's branch, or set its `apiRevision` to
20 locally and don't commit it).

```bash
cd ~/<where the repos are>/WittyMediaClient
git fetch origin && git switch v0.9.0-alpha && git pull
cd apple && swift test --package-path WittyKit && xcodegen generate && open WittyMedia.xcodeproj
```

- [ ] **1. A 0.9 server and a 0.8 server (#180, PR #184).** On the iPhone simulator, connect to the 0.9 server: it
  connects, and You shows Profiles, Looks and layout, Module settings and a profile picture as before (those gates now
  come from `Capabilities.baseline`). Connect to a 0.8.5 server: the app says it needs updating and goes no further.
- [ ] **2. Enter a code at home (#181, PR #192).** On the server open Settings, Remote Access, Connect a device, Show a code.
  On the iPhone simulator (same network) choose Enter a code on the first screen, type the code: within a few seconds
  it is signed in, and the server's list of devices has it. Then type a wrong code (`K7QM-2XHD`): it says no server on
  this network made it. Type the right code again after restarting the server: it says the server doesn't know it any
  more. Time how long the step before the first request takes on an iPhone (scrypt, 32 MiB): over 2 seconds on a
  recent iPhone in a Release build is worth an issue. Also on Apple TV with the remote: the button is there and the
  field takes the code.
- [ ] **3. The QR code's home address and code (#181, PR #192).** On a real iPhone at home, scan the QR code under Connect a
  device: it signs in at home straight away (Console: "A code signed this device in"), without starting a connection
  away from home. Away from home (phone on mobile data) the same QR code still joins away from home as before.
- [ ] **4. Live TV Auto quality on Apple TV (#182, PR #191).** Play a tuner channel at home: Console shows the tune with
  no `quality=` and the picture is as before. Limit the Mac's network to the Apple TV to ~4 Mbit/s (Network Link
  Conditioner on a shared connection, or the router): within about a minute Console says "Auto quality: no cap to 1080p
  6000 kbit/s" and then lower, the picture keeps playing, and the server's dashboard shows one stream for the device
  (the old one left). Lift the limit: after 90 s or more it steps back up one step at a time. Change channel: the next
  one starts at the step it settled on.
- [ ] **5. The tune-in fix on Apple TV (#182, PR #191).** Change channels quickly twenty times, and join a programme mid-way:
  no channel plays sound under a still picture for more than about a second; if Console says "The picture stood still
  with the sound playing", the picture comes back after it. Play a radio-only channel: it is never silenced. Watch for
  frame drops or heat on an Apple TV HD with the extra video output (Instruments, Core Animation FPS).
- [ ] **6. Ways from away kept by ID only (#150, PR #193).** Set up connecting away from home on the Apple TV, quit the app,
  open it: it still reaches the server away from home. Forget the server: `defaults read` on the app's container shows
  no `peer.` key left for it.
- [ ] **7. Numbers from a server that used to stop the app (#183, PR #197).** Nothing to see when it works. To check:
  a stand-in server (or the real one with a patched answer) sending `intervalSec: 1e12` on `/pair/start`: the Apple TV
  pairing screen stays up and asks again at most a day later, instead of closing.
- [ ] **9. "{Server} was just updated" (#199, PR #200).** Build the server from WittyMediaServer#849 as #154 says
  (`lastRunVersion` set to `0.8.5-alpha`). Signed in as a non-admin on the iPhone simulator: the page shows the
  server's name, the lead and the two buttons, nothing behind it can be reached, and it goes by itself within 15 s of
  an admin finishing at `/setup/update`. As an admin: also "Finish setup on a computer", a QR code a phone can scan,
  and the address. On Apple TV: focus starts on Check again, the remote reaches both buttons and nothing else, and the
  QR code scans from across the room. Choose another server goes to the list of servers.
- [ ] **10. Touch in the iPhone and iPad player (#209, PR #210).** Play a film: one tap shows the controls, the next
  hides them, and neither pauses; a quick double tap on the left third goes back 10 s, on the right third on 10 s; with
  the audio or subtitle panel open a tap closes it. With the controls showing, tap the dark band at the top (between
  Back and the buttons) and the one above the seek bar: the controls hide, nothing pauses (#221). VoiceOver: the
  play button still plays and pauses. On an iPad with a keyboard, Space and K still pause. On Apple TV (the system's
  film player) nothing changed: the Siri Remote's Play/Pause button pauses and plays, a touch on its surface shows the
  bar, and a click on its centre does what Apple's player always does.
- [ ] **11. A call during a film (#209).** On a real iPhone, play, then call it from another phone and hang up: the film
  plays on. Pause, call, hang up: it stays paused. Play, press Home (no picture in picture), call, hang up: no sound
  until the app is opened. Same in a watch party: the others follow.
- [ ] **12. Apple TV live TV (#209).** Start over a programme on a library channel, press Up: the next channel plays live,
  On 30 and Back 10 work, and the server's dashboard shows no leftover start-over stream. Pause a tuner channel for a
  minute, press Play/Pause: it plays on from where it paused (not live). Pause, press Home, come back: still paused.
  Near a programme's end, open the Dock after it ends: Start over isn't offered until the banner shows the next one.
- [ ] **13. Found by reading on the iPhone, iPad and Apple TV, not fixed (#209): confirm on a device, then fix.**
  (a) Picture in picture: start it from the full player, then press Back or Mini player: does the floating window close?
  Tapping its "back to app" after leaving the player: does it reopen the player? (b) Music from the mini player while
  a video plays in the dock: are both heard, and which does the lock screen show? (c) Video in the dock: does Control
  Center still show it and do AirPods' presses work? (d) A server page's own player: does a left-edge drag on its scrub
  bar go back out of the page? Does the screen stay awake on a paused page or on settings? (e) Away from home, play a
  video on a server page, press Home and come back: does the page reload and lose its place? (f) Turn the phone by
  hand during a film, then press Rotate: does it ask for the way it already is? (g) iPad: upside-down and Split View.
  (h) Apple TV with a TV remote's channel buttons (HDMI-CEC): do they change channel? (i) On a lineup of more than 500
  channels, on channel 600 press Left: does the list open on it? (j) Choose a Filter in the guide, watch, change
  channel, press Back: is the channel watched highlighted?
- [ ] **8. Fixed from reading (#183): check on a real device.**
  (a) The place in a film: play a film on an iPhone, press Home at once, and turn on Airplane Mode a few seconds later.
  Open the app on another device: the film resumes where the iPhone left it (the app asks the system for time to send
  it, `BackgroundTime.swift`). Still not done: if the network is already gone when Home is pressed, the place is lost.
  Nothing is kept on the device to send later; that would be a new issue.
  (b) Switch between two servers with large menus in Instruments (Time Profiler): the kept menu and catalogue are now
  decoded off the main thread (`SDUICenter.restoreMenu`). The bar still shows before the server answers, a moment later
  than before at most.
  (c) Pick a 200 MB picture as a logo in Name and logo: "The logo must be 2 MB or smaller" appears at once, and the
  memory gauge in Xcode doesn't jump. Import a 30 MB file as a theme in Appearance: "That file is too big to be a
  theme" appears at once.
  (d) With a passcode set, restart the iPhone and don't unlock it. Let background refresh start the app (or start it
  from Xcode with "Wait for the executable to be launched"), then unlock: it's still signed in, not on the sign-in page.
  Console shows "Waiting for the first unlock to read the sign-in". Sign out: if the keychain refuses the delete,
  Console says "written over", and the next start is signed out.

## 0.8.2-alpha: security checks that need Apple devices (2026-11-23)

Written on the Windows PC during the 0.8.2 security pass. The code was read there; these need a Mac, a simulator or a
device to confirm at run time. Report what each showed in the PR that ticks them.

- [ ] **1.** Sign in on the iPhone simulator, then look at the keychain item the app keeps (Xcode's debugger, or
  `security dump-keychain` for the simulator's keychain): it is accessible after first unlock, this device only, and
  nothing else of the sign-in is in `UserDefaults` (`defaults read` on the app's container plist).
- [ ] **2.** With the app in the background on Apple TV, open `wittymedia://item/1`, `wittymedia://show/1`,
  `wittymedia://route/%2Fwatch%2F1` and a few malformed ones (too long, a query, another scheme's address): the first
  three open only once signed in, the others do nothing, and nothing crashes.
- [ ] **3.** Point the iPhone app at a server by its `https://` address with a self-signed certificate: it refuses,
  says why, and doesn't offer to carry on. At a plain `http://` address on the home network it connects; at a plain
  `http://` public address it refuses (App Transport Security allows local networking only).
- [ ] **4.** Pair the Apple TV with a phone by QR code and PIN, then check Console.app for the app's process: no
  sign-in token, PIN or pairing secret appears in the logs.
- [ ] **5.** In the macOS desktop app (Electron), open the developer tools shortcut (Cmd-Alt-I) in the released
  build: nothing opens. Drag a web address onto the window: the app doesn't navigate to it.

## Pictures the Windows PC couldn't take (2026-11-24)

The README's pictures were retaken for 0.8.4-alpha and client 0.6.2 on Windows: Android TV and an Android phone in
headless emulators, and the web pages in a headless browser, from a test server filled only with the openly licensed
media in `D:\WittyDemoMedia` (its README says how to rebuild that server). These need a Mac or a real window:

- [ ] **1.** The macOS desktop app: open it, connect to a demo server built from the release's branch (never one with
  your own media), and take Home at 1920 × 1080 as `docs/images/app-desktop-home.webp`. Add it to the README's pictures
  and to `docs/images/CREDITS.md`. (The 0.8.0 desktop picture, `client-home.webp`, is gone: it showed the old interface.)
- [ ] **2.** iPhone, iPad and Apple TV pictures, if the README or a store listing is to show them: Home, a film's page,
  the TV guide with **Shortcuts** open, and an album's page, from the simulators, signed in to the same demo server.
- [ ] **3.** Use made-up profile names only, and keep the menu bar, Dock and other apps out of the frame.

## WittyMediaClient 0.6.0: what's left for the owner (2026-11-23)

0.6.0 was tagged from the Windows PC with `tag.yml`, and `release.yml` built and published every package: Windows,
macOS, Linux, Flatpak, Snap, FreeBSD, the Android sideload APKs and the unsigned iPhone/iPad and Apple TV IPAs. Nothing
is signed with a real certificate (as in every release so far; see `docs/OWNER-STEPS.md`). The release notes say the
Apple builds weren't tested on Apple devices yet. Before the next update, on the MacBook:

- [ ] **1.** Download `wittymediaclient-0.6.0-ios.ipa` and the Apple TV IPA from the GitHub release, sign and install
  them with AltStore, SideStore or Sideloadly, and check that they start and connect to a 0.8.1-alpha server.
- [ ] **2.** Work through the two sections below in the simulators (the centred computer-settings card, and the 0.8.1 UI
  changes on Apple), then the older "0.8.1-alpha: what the Mac must do".
- [ ] **3.** Open the macOS desktop app from the release (unsigned: right-click, Open, the first time), connect to the
  server, and play a film, a song and live TV.
- [ ] **4.** Anything else that needs your own accounts (an Apple Developer certificate and notarisation, a Play Store
  or App Store listing) is optional and listed in `docs/OWNER-STEPS.md`; none of it is needed for this release.
- [ ] **5.** Tell the next session what you found, so the fixes go into 0.8.2-alpha.

## 0.8.2-alpha: the client issue fixes on Apple (2026-11-23)

Written 2026-11-23 on the Windows PC for client issues #76, #77, #80 and #85, with Android fixed and checked on its
emulators. Only the parts that apply to Apple were ported. WittyKit's part was compiled and its tests run with Swift
6.1 on Linux. The apps were only compiled, by CI's macOS runner.

| Where | What changed on Apple |
|---|---|
| `apple/WittyKit/Sources/WittyKit/GuideRules.swift` | `GuideRules.upcoming(after:on:told:)` and `GuideRules.headline(_:upcoming:fallback:)`: in a slate (a bumper or a gap) a banner names the next real programme, never another slate (#85). Tested in `GuideRulesTests.testASlateNamesWhatComesAfterIt`. |
| `apple/App/TvChannel.swift` (`ChannelBanner`) | In a slate: "Up next: <title>", then "At <time>", and no second Next line. |
| `apple/App/TvGuide.swift` (guide hero, `SlateCard`, preview) | The hero's title in a slate is "Up next: <title>"; neither shows a slate as what's coming up. The preview says "Tuning…" only until the channel first plays, not over a moving picture when it buffers. |
| `apple/App/ConnectViews.swift` (`CodeView`) | iPhone and iPad read `codeHintPhone` ("It signs in phones too…"); Apple TV keeps `codeHint` (#80). |

Not ported, and why:
- #76 (no focus after Next on the colours step) came from Android's focus memory. Apple's chooser
  (`AppearanceViews.swift`) has its own focus; step 4 below checks it.
- #77 (empty library on a TV): on Android TV an empty library page now shows its title, the server's words and a
  focused button. On tvOS, focus stays in the top tab bar when a page has nothing focusable. Step 5 checks whether
  that is enough.
- #80's see-through chooser and the mini player's message are Android-only code.

- [ ] **1.** Build and run the Apple TV simulator (1080p) against a 0.8.1 server with a library channel. Make one in the
  web app: Live TV, then New channel, with rules and "Real TV starts on the half hour" on, so the schedule has gaps.
- [ ] **2.** Tune the channel during a gap (the guide shows its slate cells dimmed). The banner should say "Up next:
  <a real title>" and "At <time>". Nowhere should "We'll be right back" appear as a programme or as Next. The picture
  itself still shows the "We'll be right back" card, which is correct.
- [ ] **3.** In the guide, highlight the same channel during a gap: the hero's title should be "Up next: <title>".
- [ ] **4.** First run on Apple TV: Choose a layout, then Next. On Choose colours, something should be focused at once
  (a theme), and the first press of Down shouldn't land on the preview.
- [ ] **5.** An empty library (an empty Podcasts folder) on Apple TV: the page shouldn't be blank with focus nowhere.
  If it is, port Android's `SduiTvEmpty` (`android/.../ui/SduiRender.kt`): the title, the words and a focused button.
- [ ] **6.** iPhone simulator: Sign in with a code. The words should say a phone can be signed in this way, and must
  not mention a TV only.
- [ ] **7.** (With #102 merged.) Apple TV simulator, two servers on the network, one named so it sorts first and
  started a few seconds after the other: on Choose a server, the row that took focus first must stay where it is when
  the second answers, and OK must open the highlighted server (`Discovery.keepOrder`, `ConnectViews.swift` `show`).

## 0.8.1-alpha: the centred card for a computer's settings (2026-11-22)

Written 2026-11-22 on the Windows PC. Every screen Apple TV sends to a computer (the server's desktop-only settings,
and a module's page Apple TV can't show) is now one centred card, as the sign-in screens are: the server's name small
under the glow, the setting's symbol and name, one line, the QR code large on a white tile with "or open" and the
address under it, what is set now in a card, **Back** focused, and the server's own words at the foot. One view,
`OnAComputerCard` in `apple/App/ModulePages.swift`, draws both `EditorOnComputerPage` and `ModuleOnPhonePage`.
Compiled by CI's macOS runner only. Android TV's twin ran here: compare `docs/mac-081/tv-card-android-1080p.png`.

- [ ] **1.** Apple TV simulator (1080p), against the 0.8.1 server of the section below, signed in as its administrator.
- [ ] **2.** You → **Libraries**, **Metadata and artwork**, **Live transcoding**, **Remote Access**, **Backup**: each card
  is centred, the QR code is the largest thing on it and scans with a phone, the address under it is readable from a
  sofa, the "set now" card shows (Libraries: the count and kinds; Backup: the schedule), and **Back** has focus.
  Menu and Back both return to You. Nothing on it names a keyboard key.
- [ ] **3.** A long name and address: rename a library to a long name, open Libraries; and open the card through a
  long address (a WittyPlay library's settings): the heading wraps to two lines at most, the address wraps between
  its parts, Back still shows without scrolling.
- [ ] **4.** A module's page (Statistics, or the Folder browser if installed): the same card, saying to open it on a
  phone or computer, with no "set now" card.
- [ ] **5.** Light theme (You → Look and theme → Light): the glow, the white tile and the words still read.

## 0.8.1-alpha UI changes on Apple: what the Mac must check (2026-11-22)

Written 2026-11-22 on the Windows PC, for Claude on the owner's MacBook. After #67, the server's 0.8.1 UI changes
(karaoke #524, backdrops #545, the mini player #523, menu placement #538, and more) were ported to the Apple apps in
WittyMediaClient #82 (branch `apple-081-ui`). [docs/PARITY-0.8.1.md](docs/PARITY-0.8.1.md), under "The UI changes
after client #67", lists every change and where it stands: ported, already so, web only (free), or owned by another
session. Do this section before the older one below; they can share the server from its step 2.

**Written on Windows, never run on any Apple device or simulator.** WittyKit's part was compiled and its tests run with
Swift 6.1 on Linux (749 pass). The apps were only compiled, by CI's macOS runner:

| File | What changed |
|---|---|
| `apple/WittyKit/Sources/WittyKit/VoiceFx.swift` (new) | Voice settings' controls, ranges, the nine presets and As recorded, what's kept, and the numbers for the audio units |
| `apple/WittyKit/Sources/WittyKit/KaraokeStems.swift` | The voice is out each time karaoke starts (`sing` is true), `toggleGuide`, `guideLevel` 0.2, `pristine`, `voiceParts` |
| `apple/WittyKit/Sources/WittyKit/HeroFade.swift` (new) | The fade curve of #545 |
| `apple/App/StemPlayer.swift` | **New audio units**: the voice through its bus, EQ (low cut, warmth, presence, air), the dynamics processor, doubling and echo delays, reverb and pan; the music through its bus and EQ (bass, treble, room for the voice) |
| `apple/App/KaraokeStems.swift` | `fx` and its store, `toggleGuide`, `hearVoice`, `voiceOut`, `waiting` |
| `apple/App/KaraokeStemsViews.swift` | The Mix's contents, `KaraokeVoiceFxPanel`, `KaraokeChip`, Apple TV's `KaraokeStemsPanels` |
| `apple/App/MusicPanels.swift` (`KaraokeView`) | The first screen, the Mix and Voice settings as a side panel or sheet, idle hiding, the visualizer's styles |
| `apple/App/MusicPlayerUI.swift`, `Listening.swift` | The iPad bar's More menu (Lyrics, Karaoke, Visualizer), a solid bar backing |
| `apple/App/HeroFadeMask.swift` (new), `ItemPages.swift`, `SDUI/SDUIHeader.swift`, `BrowseViews.swift` | Backdrops masked, not painted over |
| `apple/App/SDUI/SDUICenter.swift` | The strip of sections: of what's placed in More, only the libraries and Collections |
| `apple/App/TvWordsView.swift` | Apple TV's karaoke screen uses the new bar |

The reference pictures for karaoke, the hero's edges and the phone's menu were removed: they showed titles that aren't in the demo media. Retake them from a server whose only libraries are `D:\WittyDemoMedia`, with online lookups off. What is left is in `docs/mac-081/ui/`, with more on the PC under
`D:\projects-0.8.0\_status\082-fixes\` (`karaoke\`, `hero-edges\`, `layout\`).

### Steps

- [ ] **1. The code and a server.** `git switch apple-081-ui` in WittyMediaClient (or `v0.8.1-alpha` once #82 has
  merged), and the server's `v0.8.1-alpha`, built and run as step 2 of the section below (port 19555, fresh data, a
  film with a backdrop, and an album). For karaoke, the server must make the parts: Settings → Lyrics and music
  information → karaoke on (the quick version needs nothing installed). Using the same server, set Demucs up as the
  server's own Mac step 4 says, then check the separated version too.
- [ ] **2. WittyKit's tests on macOS**: `cd apple/WittyKit && swift test`. Expected: all pass, among them the new
  `VoiceFxTests` and `HeroFadeTests`, and `KaraokeStemsTests` with the voice out by default.
- [ ] **3. Build and open the apps**: `bash apple/scripts/check-on-mac.sh`. Expected: every line of
  `apple/build-logs/report.txt` says `ok`.
- [ ] **4. iPhone (simulator), karaoke.** Play a song from the album, open the player, **Karaoke**.
  - [ ] The first screen is the words, **Previous line**, **Play**, **Next line**, **Guide voice** and **Mix**, with
    nothing else on the bar.
  - [ ] **The singer is out** as it starts, on the quick version and the separated one, even if the Voice slider was
    left at 100% last time. **Guide voice** brings them back quietly (20%), and a second press takes them out again.
  - [ ] **Mix** opens a sheet from the bottom (it can be dragged taller): Voice, Background Music and Track, **Voice
    off**, **Guide voice**, **Reset** (dimmed until something moves), "Separated." or "Quick version." with the
    note, the Key and words' timing steppers, Follow along / Read, and **Voice settings**. Compare
    `karaoke-phone-kar-mix.jpg`. While the version is being made, the same sliders show dimmed with "Preparing
    karaoke… n%".
  - [ ] **Voice settings**: Presets and Advanced. Presets has three rows (Female vocal, Mid-range vocal, Low vocal), each
    with High, Medium and Low, and **As recorded**. Choosing one is heard straight away: listen for the echo and room
    on Female vocal, High, against As recorded. Compare `karaoke-phone-kar-voice-presets.jpg`. With the voice out it
    says so, with **Hear the voice**. Advanced on a phone shows only the "bigger screen" note. Close the app and
    open karaoke again: the preset is kept, and the voice is out again.
  - [ ] **Idle**: leave it 4 seconds and the title row and "Behind the words" fade away; the words don't move. A tap
    on the words brings them back, and another hides them. With VoiceOver on, they never hide.
  - [ ] **Behind the words → Visualizer**: Bars, Waves, Drift and **More** sit under it. Choosing one changes the
    visualizer behind the words, and Now Playing's visualizer is the same one afterwards.
  - [ ] **Sound check (the real risk)**: with Female vocal, High chosen and Echo moved in Advanced on an iPad, the sound
    never drops out and never clips while the parts play, seek, pause and change song. If the dynamics processor
    (`kAudioUnitSubType_DynamicsProcessor`) misbehaves, say so and bypass it rather than ship silence.
- [ ] **5. iPad (simulator), on its side.**
  - [ ] Karaoke's **Mix** and **Voice settings** open as a panel at the right, with the words still showing. Voice settings is on the bar here.
    Advanced lists every control in four groups, with its value ("+3 dB", "320 ms", "Centre").
  - [ ] **The music bar** (the wide one along the bottom): after the queue and the volume there is **⋯ More** with
    Lyrics, Karaoke and Visualizer. Each opens the full player at that part. Compare
    `layout-miniplayer-more-menu-open-1440.jpg`.
  - [ ] In **Aero Day** or another glass theme, no page text reads through the bar.
- [ ] **6. Backdrops (#545)**, on iPhone and iPad, in Witty, Light, Aero Sunset and Aero Aurora (scene themes):
  - [ ] Open a film. The picture at the top fades into the page with no straight line where it ends, and on an iPad
    no hard edges at the sides. The title's words still read where they overlap it.
  - [ ] An SDUI title page (a show, a game) the same.
- [ ] **7. The strip of sections (#538)**, on iPhone: with WittyIntegratedFileBrowser or another module that places
  itself in More, and an administrator signed in: the strip along the top lists the libraries and Collections, not
  Server folders. Server folders is in Menu.
- [ ] **8. Apple TV (simulator), with the remote only.**
  - [ ] Now Playing → **Karaoke**: the bar shows **Guide voice**, **Mix** and **Voice settings**. Each opens below; Up
    and Down move between rows, Left and Right a slider 5% at a time. Voice settings' presets are reached with the
    arrows, and Advanced says to use a computer. Compare `karaoke-tv-kar-voice-presets.jpg` and
    `karaoke-tv-kar-mix.jpg`.
  - [ ] Home's billboard and a title's page: the picture fades out at the bottom with no line, in Witty and Aero
    Sunset. The words at the left read as before.
  - [ ] The top menu: if a module placed in More (Server folders) shows in the scrolling row, say in the PR whether it
    should move behind a More item instead. That's a design question for the owner, not fixed here.
  - [ ] No keyboard shortcut shows anywhere (the standing rule). The only remote hints are the game player's controls
    and "Play/Pause twice for live".
- [ ] **9. The macOS desktop app.** Nothing native changed. With the server from step 1, check these show as the
  website does, since they are the website: karaoke's new first screen and Mix (press **K** on a song), the mini
  player's More menu, a film's backdrop in Aero Sunset, and in `--tv` mode (`open -a WittyMediaClient --args --tv`)
  no keyboard hints on the karaoke screen. The menu bar's zoom shortcuts are the system's own and are fine.
- [ ] **10. After #531 (readability) merges** into the server's `v0.8.1-alpha`, regenerate the shared theme data
  (`WMS_THEMES=../WittyMediaServer/themes node shared/scripts/build-themes.mjs`, as ci.yml checks it and client commit `0dbb225` did; any computer can do this part), commit it, and check
  the selected row and badges in Witty, Light and Paper on iPhone and Apple TV.
- [ ] **11. Report**: tick these boxes, add the pictures from steps 4 to 8 to `docs/mac-081/ui/` with `-mac` in their
  names, and say in #82 (or a follow-up PR) what ran and what was fixed. Close or update the `mac` issues: #68
  (iPhone and iPad), #69 (Apple TV), #70 (macOS desktop).

Not ported (gaps listed in the parity table): karaoke's Controls menu, Album art beside the words, the theme's
`tv.heroScrim` on Apple (step 8 below), and Apple TV's album page (waiting for tv-album-081).

---

## WittyTV guide and Who's watching? on Apple TV (not done on Windows)

The Android TV changes in this pass have no Apple TV twin yet, and Swift can't be compiled on the Windows PC. For the Mac:

- [ ] `apple/App/TvGuide.swift`: start the preview no wider than 440 (as `GUIDE_PREVIEW_START` in `tv/TvGuideHero.kt`), keep the hero's top padding small when the guide sits under the tab bar, give the grid a whole number of rows, and drop the always-on dock under the grid.
- [ ] Add a **Shortcuts** button next to the set button in the guide's bar that shows or hides the dock (Look, Day, Channels, Filter, Recordings, Record, More info, Help) under it. Closed by default, remembered per device, Menu opens and focuses it, Back closes it. No keyboard letter badges on tvOS; move the "Up and Down change channel…" hint line into Help.
- [ ] `apple/App/ConnectViews.swift` (Who's watching, around line 717): it already centres one row; check it against `WhoStep` in Android's `TvWhoPage` (title with ’, "Sign in with your phone" from the new `usePhone` string, Change server as a link, smaller faces above four profiles) at 1080p and 720p with 1, 3 and 8 profiles.

## 0.8.2-alpha: Apple TV's own Settings pages (2026-11-22)

Written 2026-11-22 on the Windows PC. The TV apps now draw the desktop Settings pages a remote can use themselves
(wittywilla/WittyMediaClient#72; the table of every setting is [docs/TV-SETTINGS-PARITY.md](docs/TV-SETTINGS-PARITY.md)):
Video quality, Skipping and content, Appearance and Activity change things; Playback, Sharing and photos and About show
their values; the editors kept for a computer are rows that open the card with the QR code. The pages are data,
`shared/data/tv-settings.json`, drawn with the module-settings rows Apple TV already had.

**Written on Windows, never run on any Apple device or simulator** (WittyKit's part compiled and its tests passed with
Swift 6.1 on Linux, the app only compiled by CI's macOS runner). Issue: #90.

| File | What changed |
|---|---|
| `apple/WittyKit/Sources/WittyKit/TvSettings.swift` (new), `Tests/WittyKitTests/TvSettingsTests.swift` (new) | The pages, how values are read and how a change is sent |
| `apple/WittyKit/Sources/WittyKit/SDUI/SDUIModules.swift` | A row's `step` |
| `apple/App/TvSettingsViews.swift` (new) | Apple TV: `TvSettingsPageView` |
| `apple/App/LayoutModulesSettings.swift` | `ModuleSettingRow` is shared, with a read-only note and the step |
| `apple/App/AppModel.swift`, `Shell.swift` | Routes `.tvSettings(id)` and `.onComputer(path, title:)` |
| `apple/App/YouViews.swift` | You's new rows on Apple TV |

The same pages **ran** on Android TV here: compare with the pictures in `docs/mac-082/` (all of them are in
`D:\projects-0.8.0\_status\tv-settings\` on the PC).

**Brought onto 0.9.0 on the Mac (2026-12-03, local branch `90-tv-settings`).** Since this was written, You became
the server's settings menu (the catalogue's `settingsMenu`, `shared/data/settingsmenu.json`), so the hand-made rows
of this branch are gone: a TV now opens its own page for a menu row whose `path` is a page's `path` in
`tv-settings.json` (Video quality, Share links, Activity, Playback, Appearance, About), on Apple TV and Android TV
alike, and never the card for those. What the menu doesn't have, the TV doesn't show: **Skipping and content** has no
row (it is reached from Playback's link), and **Appearance** is an administrator's row there, so an adult who isn't
one has no Appearance on a TV until the server's menu gives it one. Steps 5 and 12 below are as written for the old
rows; read them with that in mind. WittyKit's TvSettingsTests: 6 pass (one new); tvOS and iOS build.

### Steps

- [ ] **1. The code.** WittyMediaClient's branch `tv-settings-082` (its draft PR), or `v0.8.2-alpha` once merged, and
  the server's `v0.8.1-alpha` (or `v0.8.2-alpha`):

  ```bash
  cd ~/<where the repos are>/WittyMediaClient && git fetch origin && git switch tv-settings-082 && git pull
  ```

- [ ] **2. A server** as in step 2 of the 0.8.1 section below (port 19555, fresh data, one library is enough), signed in
  as its administrator. Make a second profile, an adult who isn't an administrator, in Settings → Profiles.
- [ ] **3. WittyKit's tests:** `cd apple/WittyKit && swift test --filter TvSettingsTests`. Expected: 5 tests pass.
- [ ] **4. Build and open Apple TV:** `bash apple/scripts/check-on-mac.sh`, then the Apple TV simulator against the
  server, signed in as the administrator. Use only the simulator's remote (arrows, select, Menu) from here on.
- [ ] **5. You.** Expected new rows: **Video quality** and **Skipping and content** (Yours), **Appearance and
  branding** (On this device, after Look and theme), **Pages and menu**, **Network** and **Data folder** (Server).
  **Playback and discs**, **Activity**, **Share links** and **About this server** open the new pages, not the
  "Open this on a phone" card. Compare `docs/mac-082/02-you.png`.
- [ ] **6. Video quality.** Two rows, At home and Away from home, each "Auto (recommended)"; select one: its list
  opens; choose **720p, about 4 Mb/s**: the row says it, "Saved." shows. In Safari, `http://<server>/settings/quality`
  shows 720p at home too. Limits: "No limit" twice. Compare `docs/mac-082/03-quality.png`.
- [ ] **7. Skipping and content.** Seven switches (all Off but **Do as the video's file says**, On) and ten choices
  (Play it, Any strength). Turn **Skip intros** On; Safari's Settings → Playback → Skipping shows it on. Compare
  `docs/mac-082/04-skipping.png`.
- [ ] **8. Appearance.** Theme and Look open Apple TV's Theme. **Moving posters** and **Moving backgrounds** On;
  turning one off saves. **Language of the server's pages** lists 27 languages by their own names; choose Deutsch,
  then English again (Safari's pages follow). **Time zone** is read only. **Made on a computer**: Make a theme, Import
  a theme, Your colours, Colours for everyone, **Name and logo** (with the server's name): each opens the card with
  the address and a code, and Menu comes back. Compare `docs/mac-082/05-appearance.png`.
- [ ] **9. Activity.** Show the activity button On; Activity button On; Who else can see it and statistics "Only
  administrators"; Keep at most **500 tasks** (+ makes 550, − 500), For no longer than **30 days**; Clear the history
  opens the card. Compare `docs/mac-082/06-activity.png`.
- [ ] **10. Playback, Sharing and photos, About** show a note at the top ("To change this, use the WittyMediaClient
  app…") and values only: selecting a row changes nothing, and the remote can still reach every row to the end.
  About lists WittyMediaServer's version and each module with its version. Compare `docs/mac-082/07-playback.png`,
  `08-sharing.png`, `09-about.png`.
- [ ] **11. Pages and menu, Network, Data folder** open the card ("Change this on a computer") with the address and a code.
- [ ] **12. The other profile.** Sign in as the adult who isn't an administrator: Video quality, Skipping and content,
  Appearance (without Language and time zone, Colours for everyone and Name and logo), Activity (only Show the activity
  button) and Share links (only Your links). No Playback row, no Server group.
- [ ] **13.** Tick these, commit, and comment on the `mac` issue for this section with what ran and what didn't.

## 0.8.1-alpha: what the Mac must do

Written 2026-11-19 on the Windows PC, for Claude on the owner's MacBook. WittyMediaServer 0.8.1-alpha added TV mode
levels, skip parts from `.wittyinfo` files, karaoke's three-slider Mix and more; [docs/PARITY-0.8.1.md](docs/PARITY-0.8.1.md)
says, feature by feature and platform by platform, what the apps already had, what was done on Windows, and what is left.
This section is the Mac's part of it. The server's own Mac items (its installer and service, the data folder, the
graphics paths, karaoke on Apple silicon) are in WittyMediaServer's `MAC-FOLLOW-UPS.md`, under the same heading.

Issues: iPhone and iPad #68, Apple TV #69, the macOS desktop app #70 (server: wittywilla/WittyMediaServer#527 to #530).

**Written on Windows, never run on any Apple device or simulator** (WittyKit's part was compiled and its tests run with
Swift 6.1 on Linux; the apps were only compiled, by CI's macOS runner):

| File | What changed |
|---|---|
| `apple/WittyKit/Sources/WittyKit/MediaSkips.swift` | `segments`, previews, parts someone named ("Skip dream sequence"), a scene after the credits, parts only marked, `SkipPrefs.fileAuto` and `SkipPrefs.none` |
| `apple/WittyKit/Sources/WittyKit/KaraokeStems.swift` | The Mix is Voice, Background Music (`music`) and Track (`track`); new gains |
| `apple/WittyKit/Sources/WittyKit/TvLevels.swift` (new), `SDUI/SDUICatalog.swift` | The server's TV levels table from the catalogue, `tvSummary` |
| `apple/App/MediaPages.swift` | You → Playing: Previews, Other parts someone named, What the video's own file says to skip |
| `apple/App/MediaSkips.swift` | A watch party skips nothing by itself, not even what a file asks |
| `apple/App/KaraokeStemsViews.swift` | "Voice" and "Mix" on the bar; the Mix lists the three sliders |
| `apple/App/ModulePages.swift`, `Shell.swift`, `SDUI/SDUIActions.swift` | Apple TV: `EditorOnComputerPage`, the card for an editor the server keeps for a computer, and SDUI routes to one go there |

The same changes on Android **ran** on the emulators here: compare against the pictures in `docs/mac-081/`, named
below (all of them, desktop included, are in `D:\projects-0.8.0\_status\082-fixes\clients\` on the PC).

### Steps

- [ ] **1. The code.** WittyMediaClient's PR from branch `clients-081-parity` (into `v0.8.1-alpha`), and the server's
  `v0.8.1-alpha`, side by side:

  ```bash
  cd ~/<where the repos are>/WittyMediaClient
  git fetch origin && git switch clients-081-parity && git pull
  cd ../WittyMediaServer
  git fetch origin && git switch v0.8.1-alpha && git pull
  ```

  If the PR is merged by then, use `v0.8.1-alpha` in both.

- [ ] **2. A 0.8.1 server on the Mac**, with fresh data, on port 19555 so it can't be mistaken for another:

  ```bash
  cd ~/<where the repos are>/WittyMediaServer
  (cd web && npm ci && npm run build)
  go build -o /tmp/wms-081/wittymediaserver ./cmd/wittymediaserver
  /tmp/wms-081/wittymediaserver serve -data /tmp/wms-081/data -listen 0.0.0.0:19555 -open-browser=false
  ```

  Open `http://127.0.0.1:19555` in Safari and go through setup: an account, metadata writing off, and two libraries,
  one with a film or episode **three minutes long or more**, one with an album. Then give that video the test
  `.wittyinfo` from this repository (recap 0:00 to 0:15, intro 0:20 to 0:40, a part named "Dream sequence" 0:50 to
  1:10 that skips itself, a preview at 1:20 that is only marked, credits 2:00 to 2:50 with a scene after them from 2:30):

  ```bash
  TOKEN=$(curl -s -X POST http://127.0.0.1:19555/api/login -H 'Content-Type: application/json' \
    -d '{"name":"<you>","password":"<your password>"}' | sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
  ITEM=<the video's id, from its page's address>
  curl -s -X PUT "http://127.0.0.1:19555/api/wittyinfo/item/$ITEM" -H "Authorization: Bearer $TOKEN" \
    -H 'Content-Type: application/json' \
    -d "{\"info\": $(cat ../WittyMediaClient/docs/mac-081/skip-test.wittyinfo.json)}"
  curl -s "http://127.0.0.1:19555/api/media/$ITEM/markers" -H "Authorization: Bearer $TOKEN"
  ```

  Expected: the last answer has `segments` with six parts and `"source":"wittyinfo"`.

- [ ] **3. WittyKit's tests on macOS.**

  ```bash
  cd ~/<where the repos are>/WittyMediaClient/apple/WittyKit && swift test
  ```

  Expected: every test passes, `MediaSkipsTests`, `KaraokeStemsTests` and the new `TvLevelsTests` among them. On Linux
  they did; the Mac is the first to run them with Apple's own Foundation.

- [ ] **4. Build both apps and open them in the simulators.**

  ```bash
  cd ~/<where the repos are>/WittyMediaClient && bash apple/scripts/check-on-mac.sh
  ```

  Expected: every line of `apple/build-logs/report.txt` says `ok`. A `FAIL building` lists the errors: fix them here
  (CI's macOS runner compiled these files, so a failure is most likely a newer Xcode).

- [ ] **5. iPhone (simulator), against the server from step 2** (`http://<the Mac's address>:19555`, or
  `http://127.0.0.1:19555` from the simulator):
  - [ ] **You → Playing (Skip buttons):** Intros, Recaps, Credits, Adverts, Previews, Other parts someone named, all
    "Ask"; then **What the video's own file says to skip**, "By itself". Compare `docs/mac-081/android-phone-07-playing-on-this-device.png`.
  - [ ] **Play the video from step 2** from the start and leave it: **Skip recap** shows at 0:05 and goes to 0:15;
    **Skip intro** at 0:25; at 0:50 it jumps to 1:10 by itself, saying **Skipped dream sequence** with Undo (Undo goes
    back to 0:50 and the part then plays); at 1:25 there is **no** button (the preview is only marked); at 2:05
    **Skip credits** goes to **2:30**, the scene after them, not to the next episode.
  - [ ] **Karaoke:** play a song of the album, open the player, **Karaoke**. While it's made it says "Preparing
    karaoke…"; then the bar has **Voice** (a slider), **Sing** and **Mix**. Mix shows Voice, Background Music and
    Track at 100%, "Quick version" and Reset. Background Music to 0: the
    music goes and the voice stays. On the quick version the music can't go below the voice on Apple (the gain stops
    at nothing; Android and the website take the music out of the whole song): say whether that is good enough.
  - [ ] **Theme contrast:** You → Theme, try Witty, Light, High contrast, Teletext and Aero Day. The Skip buttons,
    the karaoke Mix and the new rows read in each.

- [ ] **6. iPad (simulator):** the same as step 5, sideways, quickly: the Mix sits in the middle and no row is cut off.

- [ ] **7. Apple TV (simulator), with the remote only** (arrows, Select, Menu: the Siri Remote window in the simulator):
  - [ ] **The skip check of step 5**, with the remote: each button takes focus when it shows, Select skips.
  - [ ] **TV levels:** open a server editor the table keeps for a computer: Home's **Your libraries → Manage**, or
    You → Libraries where it's listed. Expected: **Change this on a computer** with the server's sentence ("To change
    this, use the WittyMediaClient app on a Windows or Mac computer, or a web browser."), what is set now ("2 libraries",
    "movies 1, music 1"), and a QR code with the server's address on your network. Compare
    `docs/mac-081/android-tv-05-libraries-card.png`. A page the table doesn't list (one of a module's) still shows the old "Open this
    on a phone or computer" card. If no route on Apple TV reaches such an editor, say so in the PR.
  - [ ] **Karaoke with the remote:** Down from the bar reaches the Mix; Up and Down move between Voice, Background
    Music, Track and Reset; Left and Right move a level 5% at a time.
  - [ ] **10-foot contrast and focus:** in Witty, Light, High contrast and Teletext, the focus ring shows on every
    row, slider and button of these screens.

- [ ] **8. The hero scrim on Apple (not done on Windows).** WittyMediaServer #444 puts words over a picture on a scrim
  in the theme's own page colour, at least the theme's `tv.heroScrim`. Android does this in `ui/HeroScrim.kt`; the
  Apple apps still draw their own fixed fades (`apple/App/SDUI/SDUIHeader.swift` around lines 176 and 345,
  `BrowseViews.swift` 401, `GamePage.swift` 548). Port `HeroScrim` (read `tv.heroScrim` with the theme, default 0.72),
  use it in those places, and check Home's hero and a title's page in Light and Aero Sunset: dark words on a light
  wash, light words on a dark one.

- [ ] **9. The macOS desktop app.**

  ```bash
  cd ~/<where the repos are>/WittyMediaClient/desktop
  npm ci && npm test && npm run test:app
  WMC_SERVER=http://127.0.0.1:19555 WMC_USER=<you> WMC_PASSWORD=<your password> WMC_SHOTS=/tmp/wmc-mac npm run test:real
  WMC_SERVER=http://127.0.0.1:19555 WMC_USER=<you> WMC_PASSWORD=<your password> WMC_SHOTS=/tmp/wmc-mac-tv npm run test:real -- --tv
  ```

  Expected: `npm test` passes; `test:real` says "All 8 passed" and with `--tv` "All 11 passed". The TV menu should
  match `docs/mac-081/desktop-tv-09-menu.png`. Then `npm run package:mac`, open the `.dmg`, start the app with `--tv`
  (`open -a WittyMediaClient --args --tv`), go to Settings → Libraries: it should say **Leave TV mode to change this**
  with a **Leave TV mode** button (a computer in TV mode, never the QR card).

- [ ] **10. Report:** tick these boxes, commit with the pictures of steps 5 to 9 (in `docs/mac-081/`), push, and say in
  the PR what ran, what didn't, and what was fixed. Close the `mac` issues this section answers.

---

## 0.5.2 (2026-11-16): peer to peer everywhere, and one Choose a server page

Written 2026-11-16 on the Windows PC, for Claude on the owner's MacBook. Everything here needs a Mac:
Xcode, the iPhone and Apple TV simulators, and the macOS desktop app. Work through it in order.
Tick each box in this file as you go, commit the ticks, and say in the PR what was run and what wasn't.

**State when this was written: 0.5.2 is released from `main`** (tag `v0.5.2`). It holds everything
below. The owner thinks Apple TV is fine. macOS, iPhone and iPad have **not** been run with these
changes: the checks here are in case they don't match the Apple TV page or don't connect. If a check
fails, fix it on a branch off `main`, with a GitHub issue first, and release it as the next small version
(0.5.3) only with the owner's OK.

**Proven on GitHub's macOS runner (CI, 2026-11-16):** `apple/scripts/build-wittyconnect.sh` builds
`Wittyconnect.xcframework` without `--if-available` (106 libraries in its notices), and the tvOS and
iOS apps compile with it. The desktop app's `.app` was packaged on macOS by `build.yml`, and
`helper-packaged.sh` passed there. Nothing was *run* on a Mac.

## What the owner asked for

1. **Every copy of WittyMediaClient must connect peer to peer, for real.** Windows, macOS, Linux, Flatpak,
   Snap, FreeBSD, Android, iPhone, iPad and Apple TV. A copy that says "its connection helper is missing"
   or "built without peer to peer" counts as broken.
2. **Every copy shows the same Choose a server page**: the one the Apple TV already draws. That means:
   - the app's own mark (the orbitw W on a screen, from `scripts/sync-brand.sh`), never the old purple
     circle with a play triangle;
   - "Choose a server" with "Pick one you've used, one on this network, or connect from anywhere." under it;
   - small-capital section labels with a hairline: YOUR SERVERS, ON THIS NETWORK;
   - round avatars with the server's first letter, a blue dot and a **Peer to peer** chip for a server
     reached from away;
   - the **Connect from anywhere** panel: globe badge, title, one line, the picture (this device, dashed
     line, green Encrypted lock, dashed line, your server), the ways in as real buttons, and three tick
     chips (End to end encrypted, Nothing opened on your router, Invite only).

## What was wrong, and what 0.5.2 fixed (PR 59, merged)

- **0.5.1's desktop installers had no helper.** `release.yml`'s desktop job ran `electron-builder` directly,
  never checked out WittyMediaServer, never had Go, so `wittyconnect` was never built. Fixed: the desktop,
  Flatpak/Snap and FreeBSD jobs check out the server, set up Go, build the helper (no `--if-available`),
  and `scripts/test/helper-packaged.sh` fails any unpacked app without `wittyconnect` and its notices.
- **0.5.1's iPhone and Apple TV apps had no peer-to-peer library.** The apple job's log says
  `NOT BUILT: Go isn't installed`. Fixed in `release.yml` and `build.yml`: `actions/setup-go` before
  `apple/scripts/build-wittyconnect.sh`, and the release runs it **without** `--if-available`, so a
  release without the library fails instead of shipping. **This has not run on GitHub's macOS runner yet.**
- **FreeBSD never had a helper.** The package now carries it beside `app.asar`
  (`/usr/local/share/wittymediaclient/wittyconnect`), and `desktop/p2p.js` `helperPath` looks there when
  the app runs from an `.asar` (FreeBSD runs our archive in the system's Electron).
- **The desktop page was the old design.** `shared/connect/connect.js` and `connect.css` now draw the
  Design 2 page above; the marks come from `shared/brand/mark-client.svg` and `mark-server.svg`, written
  by WittyMediaServer's genicon (server branch `desktop-brand-marks`, which must be merged for
  `scripts/sync-brand.sh --check` to keep them).
- **Android** got the same panel and cards (`android/.../ui/ConnectAnywhere.kt`, `ConnectScreens.kt`).
- **Proven on Windows 11**: `desktop/test/app/p2p-real.js`, all three runs (home, away with the home
  address gone, invite through Join with a link or code). Never yet on macOS with the new page.
- **Proven on the Android phone emulator**: the app built with the library (`-Pp2p=required`) joined a
  server by an invite link pasted under Join with a link or code, and the server logged it connected
  directly. Joining by a shown code needs the server's address book (DHT), which that test kept off.

## What to compare against

The Apple TV's Choose a server page is the reference. The desktop page is `shared/connect` (same
strings in `shared/data/strings.en.json`); the iPhone's is `apple/App/ConnectParts.swift` and
`ConnectViews.swift`. Things most likely to differ on the iPhone, worth looking at first:

- **Strings.** The desktop and Android now use `findTitle` "Choose a server", `findSubtitle` "Pick one
  you've used, one on this network, or connect from anywhere.", `recentServers` "Your servers",
  `foundServers` "On this network", `peerChip`, and the `anywhere*` keys. If the Apple app reads its own
  copy of the strings, check it has the same words (`grep -rn "Choose a server\|anywhereTitle" apple/`).
- **Panel buttons.** Desktop: Join with a link or code, Show a code to type in. Android: Join with a link
  or code (a screen that takes a pasted link and also shows a code), Scan a QR code, Enter an address.
  The iPhone should offer the same ways in; section 6 below.
- **Colours.** Peer blue `#0a84ff`, Encrypted green `#3ad29f`, as the desktop's `--peer` and `--ok`.
- **The lockup.** The client mark (screen on a stand, W in a ring, mint dot), never the old purple circle
  with a play triangle.

## 1. Get the code

```bash
cd ~/<where the repos are>/WittyMediaClient
git fetch origin && git switch main && git pull
cd ../WittyMediaServer
git fetch origin && git switch v0.8.0-alpha && git pull
```

The server's `v0.8.0-alpha` has genicon writing `shared/brand/mark-*.svg` (PR 393). The release built the
helper and library from the server's default branch (`master`); either works for these checks.

- [ ] Both checked out side by side (`WittyMediaClient` and `WittyMediaServer` in one folder).

## 2. The brand files are current

```bash
cd WittyMediaClient
sh scripts/sync-brand.sh --check
```

It must say every file is up to date. If it lists `shared/brand/*.svg` as missing, the server branch
isn't `desktop-brand-marks`. If it lists many PNGs as different, that is the PC's rasteriser, not a
design change: run `sh scripts/sync-brand.sh` on the Mac, look at `git diff --stat`, and commit only
if the pictures look the same.

- [ ] `sync-brand.sh --check` passes on the Mac.

## 3. macOS desktop app: the page, and the helper inside the app

```bash
cd desktop
npm ci --ignore-scripts --no-audit --no-fund
npm test
WITTYMEDIASERVER_SRC="$PWD/../../WittyMediaServer" node scripts/build-wittyconnect.mjs mac-arm64
WITTYMEDIASERVER_SRC="$PWD/../../WittyMediaServer" node scripts/build-wittyconnect.mjs mac-x64
npm run sync
CSC_IDENTITY_AUTO_DISCOVERY=false npx electron-builder --mac --dir -c.directories.output=out-p2p-check
bash ../scripts/test/helper-packaged.sh out-p2p-check
```

`helper-packaged.sh` must print `ok:` for `WittyMediaClient.app/Contents/Resources/wittyconnect` and
its notices file. Then:

```bash
mkdir -p /tmp/wmc-shots
WMC_SHOTS=/tmp/wmc-shots npx electron test/app/run.js journey
WMC_SHOTS=/tmp/wmc-shots npx electron test/app/run.js tv
```

Open `/tmp/wmc-shots/list-empty.png`, `list-found.png`, `list-recent.png` and `tv-list.png`. Compare
with the Apple TV page (run the tvOS app in the simulator, or the owner's screenshot). Check:
the client mark in the lockup (screen on a stand, W in a ring, mint dot), "Choose a server" centred,
YOUR SERVERS / ON THIS NETWORK with hairlines, the panel with the dashed-line picture and green
Encrypted, the three tick chips. On a Mac the Help menu is in the menu bar; the in-window Help test is
skipped there.

- [ ] `npm test` passes on macOS.
- [ ] `helper-packaged.sh` passes for the `.app`.
- [ ] `run.js journey` and `run.js tv` pass, and the pictures match the Apple TV page.

## 4. macOS desktop app: peer to peer for real

The same three runs the PC passed. A server of your own on a port of its own: never the owner's
installed server, never port 9797.

```bash
cd ../WittyMediaServer
GOWORK=off go build -o /tmp/wms-p2p/wms ./cmd/wittymediaserver
cp -R web/dist /tmp/wms-p2p/ 2>/dev/null || true   # the server needs its built web pages; build them (cd web && npm ci && npm run build) if web/dist is empty
```

Then follow `desktop/test/app/p2p-real.js`'s header. The PC's script, which works and can be copied to
bash on the Mac nearly as is (change paths, use `python3`):

1. Start the server: `WMS_NO_DIALOG=1 WMS_NO_BROWSER=1 /tmp/wms-p2p/wms serve -data /tmp/wms-p2p/data -listen 127.0.0.1:19511 -open-browser=false &`
2. Wait for `curl -fsS http://127.0.0.1:19511/api/health`.
3. `POST /api/setup` with `{"name":"owner","password":"<a long one>","device":"check","acknowledgedLegal":true}`, keep the `token`.
4. `POST /api/v1/setup/complete` with `{}`.
5. `PUT /api/settings` with `{"saveMetadata":"0","lanDiscovery":"0"}`.
6. `PUT /api/v1/p2p/settings` with `{"enabled":true,"accept":true,"port":0,"layers":{"dht":false,"relay":false,"holePunch":false,"portMap":false,"ipv6":false},"devicesOnly":true,"relayKbps":4000,"relayForOthers":false,"staticRelays":[]}`.
7. `GET /api/v1/p2p` must give a `serverId`.
8. A forwarder on 127.0.0.1:19512 to 19511 (the Python one in `apple/scripts/p2p-check.sh`).
9. With `WMC_SERVER=http://127.0.0.1:19512 WMC_DIRECT=http://127.0.0.1:19511 WMC_USER=owner WMC_PASSWORD=... WMC_TEST_DIR=/tmp/wms-p2p/app WITTYCONNECT=$PWD/../WittyMediaClient/desktop/bin/mac-arm64/wittyconnect`:
   `npx electron test/app/p2p-real.js --phase=home`, stop the forwarder, `--phase=away`, then `--phase=invite`.

Every step must print `ok`. The invite run now goes through **Join with a link or code** in the
Connect from anywhere panel, so it also proves the new button.

- [ ] home passed on macOS.
- [ ] away passed on macOS (found peer to peer with the home address gone, still signed in).
- [ ] invite passed on macOS.
- [ ] `docs/PLATFORMS.md`'s desktop rows say so, with the date.

## 5. iPhone, iPad and Apple TV: the library is in, and peer to peer works

The Apple app already draws the Design 2 page (`apple/App/ConnectParts.swift`, `ConnectViews.swift`).
What failed is the library: 0.5.1 shipped without it. First prove it builds:

```bash
cd ../WittyMediaClient
WITTYMEDIASERVER_SRC="$PWD/../WittyMediaServer" bash apple/scripts/build-wittyconnect.sh
ls apple/Frameworks
```

It must build **without** `--if-available` and leave the Wittyconnect framework in `apple/Frameworks`.
If it fails, that failure is what the release would hit: fix it here, in the script or the server's
`scripts/build-wittyconnect-mobile.sh`, before anything else.

Then the real checks, which build their own server and need nothing of the owner's:

```bash
WITTYMEDIASERVER_SRC="$PWD/../WittyMediaServer" bash apple/scripts/p2p-check.sh tvos
WITTYMEDIASERVER_SRC="$PWD/../WittyMediaServer" bash apple/scripts/p2p-check.sh ios
```

Both must pass at home, away and invite. Look at the pictures in `apple/build/p2p-check`.

- [ ] The library builds without `--if-available`.
- [ ] `p2p-check.sh tvos` passes.
- [ ] `p2p-check.sh ios` passes.
- [ ] The iPhone's Choose a server page shows the Connect from anywhere panel with the picture, Join with
      a link or code, Scan a QR code and Enter an address, and the three tick chips. "Join with a link or
      code" must not say "built without peer to peer".

## 6. iPhone and the desktop: the same ways in

The desktop panel has **Join with a link or code** and **Show a code to type in** (a code this device
shows, which someone signed in types into the server). Apple TV has its code; the iPhone panel has
Join (paste a link), Scan and Enter an address. Check that an iPhone that has never met the server can
also show a code (Join from away by code), as Android and the desktop can. If it can't, add a "Show a
code to type in" button to `remoteWays` on iOS that opens the same join-by-code screen the TV uses.

- [ ] iPhone can join by a code it shows, or a button for it is added and tested in `p2p-check.sh ios`.

## 7. Before a release

- [ ] Download 0.5.2's macOS `.dmg` and the iPhone `.ipa` from the GitHub release, and check the
      helper is inside: `WittyMediaClient.app/Contents/Resources/wittyconnect`, and
      `Payload/*.app/Frameworks/Wittyconnect.framework` (or the library linked into the app binary).
- [ ] If anything above needed a fix: bump to 0.5.3 (memory: version bumps), say so in CHANGELOG.md,
      and release it with the owner's OK.

## 8. Interface parity with the server's 0.8.1 audit (issue 60)

Added 2026-11-18 from the Windows PC. The server's interface audit (WittyMediaServer issue 438, its
`docs/UI-PLATFORMS.md`) fixes problems once, in tokens, SDUI specs and shared parts. On Windows, PR 62 made
the desktop connect screen and Android follow it. These need the Mac. Tick each and say in the PR what ran.

- [ ] **Hero scrim on iPhone, iPad, Apple TV and the macOS app's native screens.** `shared/data/themes.json`
  now has each theme's `heroScrim`, and WittyKit's `Theme.heroScrim` is already read from the server's
  `tv.heroScrim`, but nothing draws with it. Every hero and title header that puts words over a picture
  (`App/ItemPages.swift`, `App/BrowseViews.swift`, `App/MobileShell.swift`, the SDUI hero) should have a scrim
  in the page's own colour, at least `heroScrim` where the words are, fading out past them; words at full
  colour (no 0.86 opacity). Android's `ui/HeroScrim.kt` is the reference: with the old 0.72 it is exactly the
  shade the phone had, so only themes that raised it look different.
- [ ] **Read the new theme colours.** `themes.json` also carries `focus`, `scrim`, `onImage`, `borderStrong`,
  `accentHover` and `controlLine`. Decode them (Codable ignores them today) and use `focus` for the ring.
- [ ] **Page top under the bar.** A page's first line is 16pt (`space.4`) under the floating bar, and a hero
  that opens the page goes under the bar (the audit's R7). Check Home, a library, Settings and a title page
  on iPhone, iPad and Apple TV, in light, dark and an Aero theme.
- [ ] **Pictures never stop on a line** (server PR 411): a hero's foot fades into the page; a hero below
  setup notices fades at its top too. Check Home and a title page.
- [ ] **Focus ring:** Apple TV 4 units, 1.06, lifted 6 (`DesignTokens.Tv.Focus`); iPad with a keyboard 3pt
  (`focus.input.keys`). Check it is visible on every theme, including Contrast and the Aero themes.
- [ ] **macOS desktop app:** the server's page under the 32px title bar at phone and desktop widths, and in
  full screen (no title bar, no gap). The connect screen now loads `theme.css`: check it still opens.
- [ ] **Android emulator pass** if it wasn't done on the PC: Home's billboard and a title header in Default,
  Light, Contrast and Aero Sunset; page top under the bar; the TV rail's focus ring.

## Never

- Never use or stop the owner's installed server (port 9797) for any of this.
- Never write competitor product names in code, docs or UI.
- Never push, tag or release without the owner's OK, and make a GitHub issue first.

## TV levels (WittyMediaServer #469)

Written 2026-11-18 with WittyMediaServer #469 (what a TV offers: the server's TV levels, its `docs/TV-MODE.md`).
Android TV was done on the PC. Nothing below was run; each item needs a Mac or Plasma Bigscreen.

**For Claude on the Mac:** work through this list and tick items off here.
Merge nothing and don't release or tag without the owner's OK.

### Apple TV (tvOS)

1. Decode `tvLevels` from `GET /sdui/catalog` (screens by address, with `:name` and a trailing `*`, first match
   wins; parts by id), as `android/.../net/TvLevels.kt` does. Keep the old behaviour when it is missing.
2. Wherever tvOS shows `OpenOnPhone` or `ModuleOnPhonePage` for a server page, decide by the table instead: a
   `desktopOnly` screen is the card; anything else the app can draw itself is drawn. Console and gaming screens
   (controllers, mapping, game settings) must never be the card.
3. The card: the table's `note` as its words, the address, the QR code, and the lines of
   `GET /sdui/tv-summary/{summary}`. When the server address is one only the TV can reach, use the first of the
   summary's `addresses` in the QR code. Focus starts on Back; Menu leaves.
4. An SDUI page whose rendered document says `page.tv` = `desktopOnly` or `view` is the card (with the page shown
   read only under it for `view`). Module settings pages and rows with `tv` show their values read only on tvOS.
5. The app's own editors on tvOS (layout, name and logo, making a canvas, if tvOS has them) are the card when the
   parts `app.layout-editor`, `app.brand-editor` and `title.canvas` are `desktopOnly`.
6. iPhone, iPad and the Mac app keep every screen: only tvOS follows the table.

### Plasma Bigscreen

7. Plasma Bigscreen shows the server's own pages with `?tv=1&client=tv` (the desktop app sees the Bigscreen session),
   so it is a TV device. Check on the real shell: open You, then Libraries, Live transcoding and Channels and tuners;
   each should be the card with the address, a QR code and Back focused, and Back (Escape from the remote) should
   return. Open Controllers and My game settings: both should work fully with a pad.
8. The desktop app started with `--tv` anywhere else sends `client=desktop`: a computer in TV mode. Check on Linux,
   Windows and macOS that the same screens say "Leave TV mode to change this." with no QR code, that Leave TV mode
   opens the same page in the normal layout with Back to TV mode, and that started without `--tv` every editor opens.

## What a relay allows (issue 65, WittyMediaServer #476)

Written 2026-11-18 on the Windows PC. The connection library now reports, through a relay that carries whole
connections, what the relay allows: `relayKbps`, `relayMaxHeight` and `relayAllows`. The apps say it beside
"through a relay", for example **Peer to peer · through a relay · 4 Mbit/s, 720p**.

Checked on the PC: the desktop's `test/p2p.test.js`, and WittyKit's `PeerConnectTests` built and run with Swift 6.1 on
Linux. **Not checked:** the Android unit test (`PeerRulesTest.whatARelayAllowsIsSaidAndNothingElseFromIt`) and any app
on a real device.

- [ ] `cd android && ./gradlew testDebugUnitTest --tests '*PeerRulesTest*'` passes
- [ ] `swift test --filter PeerConnectTests` passes in `apple/WittyKit` with Xcode
- [ ] With the server and a WittyRelay from the server's `docs/REMOTE.md`, "Try it yourself", an iPhone or Apple TV
      simulator on a network that blocks direct connections shows the line with the limits

## Peer to peer, hardened (0.8.2)

Written 2026-11-23 on the Windows PC. An invite link's server name is shown without control characters or the
invisible ones that turn text around (`PeerConnect.shownName`, the same on Android and the desktop). The server now
also ends a device's sign-ins when it is taken off the list.

Checked on the PC: WittyKit built and its `Peer` tests (30) run with Swift 6.1 on Linux; the desktop's
`test/p2p.test.js`; the desktop's real peer-to-peer harness (`test/app/p2p-real.js`, home, away, invite and the new
`revoked` phase) under xvfb on Linux against a local server. **Not checked:** anything in Xcode or on a device.

- [ ] `swift test --filter PeerInviteTests` passes in `apple/WittyKit` with Xcode
- [ ] On an iPhone and an Apple TV simulator, an invite whose name has a right-to-left override (`n=Home%E2%80%AEtxt.exe`)
      shows "Hometxt.exe" before connecting
- [ ] On an iPhone reaching the server from away: take the iPhone off the list in Settings, Remote Access on the server.
      The app stops getting answers at once, and after "Change server" and back it asks for a sign-in again (the old
      one was ended with the device)
- [ ] `./desktop/test/app/p2p-real.js --phase=revoked` passes on macOS after `--phase=home` and `--phase=away` (see the
      file for what to set)

## Centring, the same everywhere (WittyMediaServer #609)

`docs/APP-DESIGN.md`, Centring, is the rule: the column centred in the window; headings, lead text, the lockup, the
server's pill, single buttons and notices centred; things side by side (code boxes, a code beside its QR code, a row of
buttons or links) centred as a group; lists, server cards and forms read from the start. On a TV the words and what to
do keep their two halves, each centred in its half. The desktop app follows it (`shared/connect/connect.css`); the
phone and TV apps were not built or checked on the PC.

- [ ] Android phone and Android TV: Add a server, Enter a code, Paste a link, sign-in and the settings screens centre
      their lockup, title and lead like the desktop app (no left-aligned title inside a centred column)
- [ ] Android TV and Apple TV: on the two-sided connect screens, the words half is centred in its half, and the links
      under the number pad are centred under it
- [ ] iPhone, iPad, Apple TV and Mac: the same screens in WittyKit and the App target follow the rule
- [ ] Pictures before and after for each, next to the desktop ones in the pull request
