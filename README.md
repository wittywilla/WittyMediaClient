<p align="center">
  <img src="desktop/build/icons/256x256.png" width="96" alt="">
</p>

# WittyMediaClient

Apps that connect to a [WittyMediaServer](https://github.com/wittywilla/WittyMediaServer), for TV boxes, phones, tablets and desktops: a desktop app (Electron) for Windows, macOS, Linux, FreeBSD and KDE Plasma Bigscreen, and native apps for Android, Android TV, iPhone, iPad and Apple TV. You need one if you'd rather not use a browser on that device. They are client apps only: your media stays on your own server, and the apps contact nothing except the server you choose.

This is alpha software. WittyMediaClient 0.7.0 goes with WittyMediaServer 0.9.0-alpha, and each needs the other: the apps tell you when a server is too old for them, and a 0.9 server tells an app older than 0.7.0 that it needs a newer version. Most of it is early, and [Platforms](#platforms) says how far each app has been run. More about the server is at <https://wittymediaserver.com>.

<!-- pictures -->

![WittyMediaClient on Android TV: Home, with the menu along the top and a film to play](docs/images/app-tv-home.webp)

<sub>WittyMediaClient 0.6.2 on Android TV, signed in as a made-up profile. From a test server filled only with openly licensed media; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names everything shown.</sub>

![The TV guide on Android TV, with its Shortcuts open](docs/images/app-tv-guide.webp)

<sub>The guide on Android TV, playing [Plan 9 from Outer Space](https://commons.wikimedia.org/wiki/File:Plan_9_from_Outer_Space_(1959_film).webm), Ed Wood, 1959, public domain. From a test server filled only with openly licensed media; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names everything shown.</sub>

![Who's watching? on Android TV, with a tile for each profile](docs/images/app-tv-who.webp)

<sub>Who's watching?, with made-up profiles.</sub>

![WittyMediaClient on an Android phone: Home, with a film, the libraries and the menu along the bottom](docs/images/app-phone-home.webp)

<sub>The same app on an Android phone, with [Wing It!](https://commons.wikimedia.org/wiki/File:WING_IT!_-_Blender_Open_Movie-full_movie.webm), Blender Studio, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). From a test server filled only with openly licensed media; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names everything shown.</sub>

![Music on an Android phone: albums and artists](docs/images/app-phone-music.webp)

<sub>Music on a phone. From a test server filled only with openly licensed media; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names everything shown.</sub>

![TV mode: the server's libraries as large tiles, with Home, Live TV, Libraries, Books, More and Search along the top](docs/images/tv-mode.webp)

<sub>TV mode in a browser, the layout the TV apps follow. From a test server filled only with openly licensed media; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names everything shown.</sub>

![The home page at phone width](docs/images/phone-home.webp)

<sub>The server's pages at phone width, in a browser. From a test server filled only with openly licensed media; the server's [credits list](https://github.com/wittywilla/WittyMediaServer/blob/master/docs/images/CREDITS.md) names everything shown.</sub>

<!-- /pictures -->

## What it does

- **Finds your server** on the network, or takes its address, and signs in with a code or a password. It checks the server's identity first.
- **Connects with a QR code, a code or a link.** On the server, **Settings → Remote access → Connect a device** shows a QR code to scan with a phone or tablet. **Enter a code (at home)** takes the code the server shows there, on the same network as the server. An invite link works at home and away from home. While it connects, the app shows each step as it's done, with Cancel.
- **Reaches your server away from home** over a private, encrypted connection, with nothing to set up on your router. The app says **Private connection** while it uses one. [Platform status](docs/PLATFORMS.md#away-from-home) says how far each app has been run that way.
- **Plays your films and shows,** with resume, on the native apps. The desktop app is a frameless window around the server's web interface, so it has everything the server has.
- **Works with a remote, a keyboard or a touch screen.** In the phone players a tap shows the controls and never pauses, and a double tap skips. A phone turns to landscape for a video, and **Rotate** in the player turns it back for that video.
- **Live TV** has WittyTV's guide on a phone as well as a TV. On Android TV and Apple TV, +30 goes on 30 seconds, up to live.
- **Plays games on someone's own PC** through the server's page where it can, with the separately installed Moonlight app as the fallback. No part of that has reached a real PC from these apps yet. The server's own games (WittyPlay 0.8.1) start and stream in a browser with a 0.9 server. They haven't been run from these apps with one: if an app can't start a game, a browser plays it.

The native apps have their own screens for video, music, audiobooks and podcasts. On Android the music visualizer shows whether or not the server has the WittyVisualizer module. Everything else opens the server's own page inside the app, signed in. Apple TV has no web view, so it says plainly what it can't do: [Platform status](docs/PLATFORMS.md#features) has the list.

| Folder | What it is |
|---|---|
| [`desktop/`](desktop) | Windows, macOS, Linux, FreeBSD and KDE's Plasma Bigscreen: a frameless window around the server's web interface, in Electron |
| [`android/`](android) | Android TV, Google TV, Fire TV, phones and tablets, on ARM and x86, 32-bit and 64-bit, with an APK for each: Kotlin, Compose, Media3 |
| [`apple/`](apple) | Apple TV, iPhone, iPad and Apple Vision Pro: SwiftUI, AVPlayer, laid out as the Android app. A Mac has the desktop app |
| [`shared/`](shared) | What every app shares, as plain data: themes, wording, button meanings and test cases |
| [`docs/`](docs) | [Installing and removing](docs/INSTALLING.md), [design](docs/DESIGN.md), [status](docs/PLATFORMS.md), [porting to TVs](docs/PORTING.md), [how the apps look](docs/APP-DESIGN.md), [Plasma Bigscreen](docs/PLASMA-BIGSCREEN.md), games ([experience](docs/WITTYPLAY-EXPERIENCE.md), [streaming](docs/WITTYPLAY-STREAMING.md), [Android](docs/WITTYPLAY-ANDROID.md)), [checks only the owner can do](docs/OWNER-STEPS.md) |

How to use your server is in **Help** inside WittyMediaServer.

### Logs

Each app keeps a small log of its own, and reports errors to the server it is connected to. Those reports go
to that server and nowhere else: there is no telemetry and no other address. The owner can turn them off with
"App errors" in the server's settings, and reads them in the server's log, under `clients`.

| App | The file | How to reach it |
|---|---|---|
| Desktop | `logs/client.log` in the app's data folder, 2 MB and three files at most | **Help** in the title bar, or in the menu bar on a Mac: "Open logs folder" and "Copy diagnostic info". The connect screen has the link too |
| Android | `logs/client.log` in the app's private storage, 1 MB and three files at most | Profile, "This app's log". Errors reach the server's log |
| Apple | `logs/client.log` in the app's caches, 1 MB and three files at most | Not yet: no screen for it. Errors reach the server's log |

**What is kept and sent:** crashes, what stopped working in the app (with its reason and exit code), failed requests
with their request ID, playback errors with their stream ID, and failed connections, plus the app's version and
the system's name and version. The desktop app's file also has the address that failed, which isn't sent. The server's
page reports its own errors, so the desktop app doesn't repeat them.

**What never is:** tokens, passwords, cookies, stream addresses' secrets and file contents. Text is cleaned before it's
written anywhere, by the rules tested in `shared/data/redaction-cases.json`.

A report that fails is dropped. Repeats are grouped with a count, and nothing is ever tried again in a loop.

## How to get it

**Desktop.** Each release has installers, made by `electron-builder` from `desktop/`:

| You have | Download |
|---|---|
| Windows 10 or later | `wittymediaclient-<version>-windows-amd64-setup.exe` |
| A Mac with Apple silicon | `wittymediaclient-<version>-macos-arm64.dmg` |
| A Mac with an Intel chip | `wittymediaclient-<version>-macos-x64.dmg` |
| Debian, Ubuntu and relatives | `wittymediaclient-<version>-linux-amd64.deb` |
| Fedora and relatives | `wittymediaclient-<version>-linux-amd64.rpm` |
| Arch and relatives | `wittymediaclient-<version>-linux-amd64.pacman` |
| Any other Linux | `wittymediaclient-<version>-linux-amd64.AppImage` |
| Linux with Flatpak | `wittymediaclient-<version>-linux-amd64.flatpak` |
| Ubuntu and other Linux with snapd | `wittymediaclient-<version>-linux-amd64.snap` |
| FreeBSD, amd64 | `wittymediaclient-<version>-freebsd-amd64.pkg` |
| KDE Plasma Bigscreen | The `.deb`, `.rpm` or `.pacman` for its distribution, or the `.flatpak` |

They aren't code-signed yet, so Windows and macOS warn about them. Each upgrades in place and removes cleanly, down to your settings if you ask: [Installing and removing](docs/INSTALLING.md) has the steps and every folder involved.

The FreeBSD package holds only the app, under a megabyte, and uses the system's Electron from the ports tree, which `pkg` installs with it. See [porting](docs/PORTING.md#freebsd).

**On a TV with Plasma Bigscreen,** the Linux app opens as a TV app by itself: the whole screen, no title bar, the server's big screen mode, and everything reachable with arrows, Enter and Back. Install a `.deb`, `.rpm`, `.pacman` or the `.flatpak` so it appears in the launcher, as an AppImage doesn't add itself to any. Anywhere else, `wittymediaclient --tv` asks for the same, and `--no-tv` turns it off inside Bigscreen. Back at the top of the app opens a small menu with Change server and Quit.

**Android.** Each release has a sideload APK for each kind of processor, `wittymediaclient-<version>-android-<processor>.apk`, and a universal one with all four. Phones and TVs use the same ones:

| Processor | Size | For |
|---|---|---|
| `arm64-v8a` | 16 MB | Nearly every phone and tablet from the last several years, and TVs and boxes that run 64-bit Android |
| `armeabi-v7a` | 10 MB | Older phones, and TVs and sticks that run 32-bit Android, as many do even on a 64-bit chip |
| `x86_64` | 20 MB | Android on a PC with an Intel or AMD processor, and Android's emulators |
| `x86` | 16 MB | Older 32-bit Intel tablets and emulators |
| `universal` | 51 MB | Any of them: the one to take if you're not sure |

With Android's `adb` tool, this lists what a device runs, best first, and the first is its APK:

```bash
adb shell getprop ro.product.cpu.abilist
```

A device refuses an APK it can't run when installing it, and nothing changes. All five have the same version, so any one can replace another. A new version installs over the one you have and keeps your sign-in and settings: every release is signed with the same release key.

**Updating from 0.6.0 or older: uninstall once.** Versions up to 0.6.0 were each signed with a different temporary key, so Android refuses to install a newer version over them ("App not installed" or "package conflicts with an existing package"). Uninstall WittyMediaClient once, install the new version, and sign in again. From then on, every update installs over the last one. [Why](docs/ANDROID-SIGNING.md). There's no store listing yet.

**iPhone and iPad.** Each release has `wittymediaclient-<version>-ios.ipa`, one file for both. It's unsigned, for [AltStore](https://altstore.io), [SideStore](https://sidestore.io) or Sideloadly, which sign it with your own Apple ID as they install it. The release's `apps.json` is a source for AltStore and SideStore: add its address there and the app is listed, with its updates. With a free Apple ID an app has to be refreshed every 7 days, which those stores do for you. The app has run in the iOS simulator, and never on a real iPhone or iPad.

**Apple TV.** Each release has `wittymediaclient-<version>-tvos.ipa`, unsigned as well. AltStore and SideStore don't install to an Apple TV, so it needs a tool that signs and installs there: Sideloadly, or Xcode on a Mac. Its Top Shelf stays empty unless the signer gives the app and its extension the same App Group: [the owner's steps](docs/OWNER-STEPS.md#try-apple-needs-a-mac).

**Apple Vision Pro.** There's nothing to download yet. It needs a Mac to build.

## What it needs

- A WittyMediaServer to connect to. The native apps talk to its client API, which is in **Help** inside the server.
- **Desktop:** Windows 10 or later, macOS, Linux on x64, FreeBSD on amd64, or Plasma Bigscreen. It brings its own Electron, except on FreeBSD, where the package brings in the system's.
- **Android:** Android 6 or later, on ARM or x86, 32-bit or 64-bit: an APK for each, or a universal one. Fire TV needs Fire OS 6 or later.
- **Apple:** iOS 16, tvOS 17, or visionOS 2, or later. A Mac has the desktop app.
- **Games on a PC:** the Moonlight app, installed separately, only where it's the fallback.

## Platforms

| Platform | Where it stands |
|---|---|
| Windows 10 and later | Run from source and as a packaged app. The setup and uninstaller ran under Wine, not on real Windows |
| Linux | `.deb`, `.rpm` and `.pacman` installed, opened on a virtual screen, upgraded and removed in containers. The `.rpm` also ran on Fedora 44 in a virtual machine, and it ran from source on Ubuntu 26.04 |
| FreeBSD 15.1 and 14.4, amd64 | In virtual machines, as an installed package: picture and sound seen on 15.1, as far as the connect screen on 14.4. Not a real FreeBSD desktop |
| KDE Plasma Bigscreen | The real shell in a virtual machine: opened from its launcher, video and sound seen, keys through the real input stack. Never on a TV or with a real remote |
| macOS | Packaged on a Mac for Apple silicon and Intel, and run from source on macOS 27 on Apple silicon, where `npm run test:app` passes. The Apple silicon package was opened and used with a server. Not run on an Intel Mac |
| Android TV | Run on an emulator, Android 16, with arrow keys and OK only |
| Android phones | Run on emulators, Android 16 and Android 6. Android 7 to 15 not run |
| Android on x86 and ARM | An APK for each of the four, and a universal one. The emulators were 64-bit x86, and the other three are compiled, never run |
| Google TV, Fire TV, tablets | Compiled, never run |
| iPhone | Run in the iOS 27 simulator: connected, signed in, Home, a library, an item, and a film played. Never on a real iPhone |
| Apple TV | Compiled by Xcode 27 on a Mac, unsigned, and run in the tvOS 27 simulator against a real server: the server's pages, reaching it away from home, forgetting servers. Never on a real Apple TV |
| iPad, Apple Vision Pro | Compiled by Xcode 27 on a Mac, unsigned, for the devices and their simulators. Never run |
| The server's own games (WittyPlay), every app | Play in a browser with a 0.9 server (WittyPlay 0.8.1). Not run from the apps with a 0.9 server |

**No real device or remote has touched any of the Android builds,** and finding servers hasn't been tried on a real network anywhere. [Platform status](docs/PLATFORMS.md) says exactly what was seen and what wasn't.

## Building and testing

**Working on a Mac?** Start with WittyMediaServer's [MAC-START-HERE.md](https://github.com/wittywilla/WittyMediaServer/blob/v0.9.0-alpha/MAC-START-HERE.md): what to install, what to clone, and every Mac task in order. The apps' are parts 4 to 6, with the long steps in [MAC-FOLLOW-UPS.md](MAC-FOLLOW-UPS.md). What each app has of the server's 0.8.1 features is in [docs/PARITY-0.8.1.md](docs/PARITY-0.8.1.md).

**Desktop.** You need [Node.js](https://nodejs.org) 22.12 or newer.

```bash
cd desktop
npm ci
npm start
```

```bash
npm test
```

```bash
npm run test:app
```

`npm test` runs the app's rules with no window. `test:app` runs the real app against a stand-in server on 127.0.0.1, with a window for a few seconds. It replaces the network search, so the Windows firewall doesn't ask anything, and opening a browser and the Help menu, so nothing outside it starts. Set `WMC_SHOTS` to a folder for a picture of each screen. `npm run package:win`, `package:linux` and `package:mac` make the installers, and `scripts/test` has the checks that really install them.

For a system that can't run the stand-in, such as a virtual machine, this runs the real app against a real server, with key presses alone, and plays a video. The server needs a film in its first library:

```bash
WMC_SERVER=http://192.168.1.20:8096 WMC_USER=me WMC_PASSWORD=... npm run test:real -- --tv
```

On FreeBSD, run Electron yourself, as the `electron` npm package has no build for it: `/usr/local/share/electron42/electron test/app/real-server.js --tv`. Set `WMC_APP` to an installed `app.asar` to test that instead of this folder.

In the app, Tab moves around the page. **F6** moves between the page and the title bar, where the arrow keys move along the bar and Escape goes back to the page. **Change server** signs out of the server you're leaving. On the list of servers, each one under **Used before** has a bin beside it when you point at it or move to it with the keyboard; Delete or Backspace on the server, or a right-click, does the same. It can be undone for a few seconds. After that the app has forgotten the server: its address, your sign-in to it (which the server is told to end) and everything kept for it on this computer. **Remove all servers** and **Remove servers not reached for…** are under the list, and ask first.

On a Mac the window has the system's own red, yellow and green buttons, at the left of the title bar, and the app has a menu bar: Help is there, and Change server is under **Server**. A double-click on the title bar does what System Settings say.

**Android.** CI uses Java 17 and Gradle 9.8.2.

```bash
cd android
gradle testDebugUnitTest lintSideload assembleSideload
```

```bash
sh scripts/check-abis.sh app/build/outputs/apk/sideload
```

`lintSideload` is what keeps Android 6 honest: it fails on a call that version doesn't have. `check-abis.sh` says which processors each of the five APKs carries, and fails if one is missing a native library for its processor, or carries another's.

**Apple.** Run on any system with Swift:

```bash
cd apple/WittyKit
swift test
```

The apps themselves need a Mac with Xcode and XcodeGen: in `apple`, `xcodegen generate`, then open `WittyMedia.xcodeproj`. CI builds them on every pull request. `bash apple/scripts/check-on-mac.sh` builds each one and opens it in a simulator, and [the owner's steps](docs/OWNER-STEPS.md#try-apple-needs-a-mac) cover signing and real devices.

**Shared data.** The sample server answers those tests use are checked against a real server with `WMS_TOKEN=<token> node shared/scripts/check-fixtures.mjs <server address>`. After a theme changes in the server, rerun `node shared/scripts/build-themes.mjs` with a clone of WittyMediaServer beside this one, or `WMS_THEMES` set to its `themes` folder. CI fails if `shared/data/themes.json` is out of date.

### Changelog

Never write into `CHANGELOG.md`'s Unreleased section: every pull request would write at the same place, and each merge
would put all the others into conflict. Add one file to `changes/unreleased/` instead, named for the issue or pull
request and what it is about, in small letters and dashes (`173-connecting-shows-progress.md`). Its first line is the
section, one of `Added`, `Changed`, `Fixed`, `Removed` or `Security`; a line `Group: <title>` may follow, for entries
that belong together under a bold title (`Group: WittyTV on a phone (#160)`); the rest is the entry: one list item that
opens with its point in bold, written for users, with the issue's number, and its later lines indented two spaces.

```markdown
Fixed
Group: WittyTV on a phone (#160)
- **Clear of the navigation bar**, at the foot and, on its side, the buttons on the right.
```

`node scripts/changelog.mjs` shows the Unreleased section as it will read, and `node scripts/changelog.mjs --check`
checks every entry and that nothing was written into `CHANGELOG.md`'s Unreleased section, as CI does. Before a release
is tagged, `node scripts/changelog.mjs --release <version>` folds the entries into the version's dated section and
deletes their files; then write the section's opening paragraph under its date. The script is a copy of
WittyMediaServer's `scripts/changelog.mjs`: change it there.

## Licence

GNU GPL v3.0 (or later): see [LICENSE](LICENSE) and [NOTICE](NOTICE). If you redistribute it or build on it, please keep the NOTICE attribution.

Third-party parts, by the app that ships them, are listed in full in [NOTICE](NOTICE):

- **Desktop:** Electron (MIT), which bundles Chromium and FFmpeg. Their licences ship with every build, in `LICENSE.electron.txt` and `LICENSES.chromium.html`.
- **Android:** AndroidX, Jetpack Compose, Media3, ZXing core, Coil, OkHttp, Okio, Kotlin and its libraries (all Apache-2.0), and Bouncy Castle (MIT).
- **Apple:** only Apple's own system frameworks.

Moonlight is a GPL-3.0 program these apps only start. Nothing of it is copied, linked or bundled.

## Legal

WittyMediaClient is an independent open-source project. It isn't associated with, sponsored by or
endorsed by any device or platform maker, publisher, rights holder or service. It connects to a
server its owner runs. What's on that server is theirs, not this project's: the project, its
contributors and affiliates don't provide, host, endorse or check it. Any third-party names here
only describe what it works with, and belong to their owners. It's provided “as is”, with no
warranty; see [LICENSE](LICENSE). Local law applies to how you use it. This isn't legal advice.
