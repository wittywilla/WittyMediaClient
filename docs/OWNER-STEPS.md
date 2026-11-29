# What the owner needs to do

Things only the owner can do: checks on real devices, accounts, signing and publishing. Nothing here has been
done for you. Prices are what these programmes have charged and may have changed, so
check the sign-up page before paying.

## Decisions

These change what gets built. Each has a recommendation.

1. **Windows 7.** Supporting it means a second desktop app, frozen on a 2022 browser engine that stopped
   getting security fixes in October 2023. *Recommendation: don't. Windows 7 users can use a browser.*
   See [the design](DESIGN.md#windows-7).
2. **The app's ID.** Android and Apple use `com.wittywilla.wittymediaclient`. Once published it can never
   change, so say now if you want something else.
3. **The name people see.** Every app is "WittyMediaClient". The Xcode project and its targets are still called WittyMedia, which
   nobody sees.

CI builds every app on GitHub's computers, for every pull request, and every release carries the installers, APKs and IPAs. Building
Android there accepts the Android SDK licence terms on your behalf: they're at <https://developer.android.com/studio/terms>.

## Try Android (free, no account)

The Android apps have only run on emulators. The server's own games (WittyPlay 0.8.1) haven't been run from the apps with a
0.9 server, so a game is worth trying in each check, and noting whether it starts.

1. From the [releases page](https://github.com/wittywilla/WittyMediaClient/releases), download an APK: the README's Android section
   says which. `wittymediaclient-<version>-android-universal.apk` works on any device. A build that isn't released yet is under
   **Artifacts** in the `build` workflow's run, as **client-android**.
2. Put it on the device:
   - **Phone or tablet:** copy it over and open it. Android asks you to allow installing from that app.
   - **Android TV, Google TV, Fire TV:** in Settings, turn on Developer options and network debugging
     (the menu differs by device). Then, from a computer with Android's `adb` tool, run the two commands
     below, using your device's address.

```bash
adb connect 192.168.1.50
```

```bash
adb install wittymediaclient-<version>-android-universal.apk
```

Releases are signed with the one Android release key, so each installs over the last and keeps the sign-in. Releases
up to 0.6.0 weren't: from one of those, uninstall once. Builds from the `build` workflow and pull requests are signed
with a throwaway key, for testing only: they can't update a release, or be updated by one, without uninstalling first.
The release key is a step only you can do once: [Android release key](ANDROID-SIGNING.md#making-the-release-key-once).

**Please check on a real device and report back:** does it start, connect, sign in, and play? Are the
remote and focus usable? Is it smooth, and is there sound? Those two couldn't be checked on an emulator. A cheap TV stick is the most useful test there is.

Connecting is your main requirement and it has only run on emulators, where finding a server goes through network translation, so these matter most:

1. With a server running on the same network, does it appear by itself under "On your network"?
2. On a TV, is it already highlighted, so one press of OK chooses it? Does it stay put once you've moved?
3. On the server's web page, open your name, choose **Sign in a TV**, press **Get a code**. Can you
   type the six digits with only the arrows and OK, and does it sign you straight in?
4. Type a wrong code. Does it say so in plain words and let you try again?
5. Close and reopen the app. Does it go straight to the home screen?
6. Change the server's address (restart it on another port, or let the router give it a new one), then
   reopen the app. Does it find the server again?

The music player needs a real device too, as emulators make no sound:

7. Play an album, turn the screen off, and wait for the next song. Is there sound all the way, with no gap you'd mind?
8. Use the lock screen's buttons, and headphone or Bluetooth buttons if you have them. Does a phone call pause it?
9. On a TV, press Home while it plays. Does the card on the home screen open the app? On the emulator its Open button did nothing, because of the system.
10. Play an audiobook for a minute, close it, and reopen it on another device. Does it say Resume, and go to the same place?

## Try Apple (needs a Mac)

Apple only allows building and installing from a Mac. The apps compile with Xcode 27, CI builds them on every pull request, and the
iPhone and Apple TV apps have run in their simulators against a real server. None has run on a real device. As on Android, leave the server's own games
out of these checks.

**The quick check, which needs no Apple account.** It takes about 20 minutes, most of it Xcode building, and touches nothing but the
folder it runs in. With Xcode installed from the Mac App Store and opened once, and XcodeGen (`brew install xcodegen`, which needs
[Homebrew](https://brew.sh)), in a clone of this repository:

```bash
bash apple/scripts/check-on-mac.sh
```

It runs WittyKit's tests, builds for Apple TV, iPhone and iPad, opens each in a simulator and takes a picture. What it finds is in
`apple/build-logs`: a report, every build's log, and a picture of each app's first screen.

**On your own devices:**

1. Install **Xcode** from the Mac App Store (free), and open it once.
2. In Terminal, install the tool that creates the Xcode project: `brew install xcodegen`. This needs
   [Homebrew](https://brew.sh).
3. To reach your server away from home, build the library that does it, with Go installed (`brew install go`) and a checkout
   of WittyMediaServer beside this repository: `bash apple/scripts/build-wittyconnect.sh`. Without it the apps build and work at home.
4. In the `apple` folder, run `xcodegen generate`, then open
   `WittyMedia.xcodeproj`.
5. In Xcode's settings, under **Accounts**, add your Apple ID.
6. Choose a target such as **WittyMedia-tvOS**. Under **Signing & Capabilities**, pick your team.
7. Pair your device. For Apple TV: on the TV, go to Settings, Remotes and Devices, Remote App and Devices.
   In Xcode, open Window, Devices and Simulators.
8. Choose the device at the top of the window and press Run.

**On an Apple TV, try reaching your server away from home.** No Apple TV was to hand when that was built, so everything about it has only been
seen in a simulator: [PLATFORMS.md](PLATFORMS.md#on-apple-tv-iphone-and-ipad) lists what to try, in order, and what each would show.

A free Apple ID should be enough to run your own builds, but they expire after about a week. The first
launch asks permission to find devices on your network, and should be allowed.

**Without a Mac: AltStore and SideStore.** Every build on GitHub (the `build` workflow's `client-apple-ipa`) and every release has two unsigned
IPAs, made by `apple/scripts/package-ipas.sh`. Neither has been installed on a device.

- `wittymediaclient-<version>-ios.ipa` is one file for iPhone and iPad. Open it in AltStore, SideStore or Sideloadly, which sign it with your
  own Apple ID. A free Apple ID is enough: the iOS app asks for no entitlement at all, only permission to use the local network. Free
  sign-ins last 7 days, allow three sideloaded apps on a device, and ten new app identifiers a week.
- The release's `apps.json` is the AltStore source (`scripts/altstore-source.mjs` writes it from the built app). Its address on a release is
  `https://github.com/wittywilla/WittyMediaClient/releases/download/<tag>/apps.json`, which changes with every release, so a source added
  from it never sees the next one. GitHub's `releases/latest/download/apps.json` stays the same but skips pre-releases.
  **To decide:** somewhere with one fixed address for it, such as GitHub Pages.
- `wittymediaclient-<version>-tvos.ipa` is for Apple TV, which AltStore and SideStore can't install to: use Sideloadly or Xcode. It holds two
  things to sign, the app and its Top Shelf extension, so it uses two of a free Apple ID's app identifiers. An unsigned file carries no
  entitlements, so the signer has to add the App Group below to both for the Top Shelf to fill, and a tool that makes a group of its own
  for each Apple ID gives one the code doesn't name. Either way the app works, with an empty Top Shelf.

**The Top Shelf on Apple TV needs one more thing.** The app and its Top Shelf share a folder through an App
Group, `group.com.wittywilla.wittymediaclient`, which belongs to your signing team:

1. In Xcode, select **WittyMedia-tvOS**, then **Signing & Capabilities**, and check the App Groups box has that
   group ticked. Press the refresh button beside it if it's red.
2. Do the same for **WittyMedia-TopShelf**, and pick your team there too.

It isn't known whether a free Apple ID can do this. If it can't, delete the two
`com.apple.security.application-groups` entries from `apple/project.yml` and generate the project again. The
app works the same, with an empty Top Shelf.

**On iPhone and iPad, please check:** that Music, a book, photos, a DVD's menu and the TV guide each open inside the app, signed in, and that the
system's Back and the swipe from the edge both get out of them. Download a photo's original, and see that it's in Files, under this app.

**Please check on an Apple TV and report back:** it has only run in the simulator, so all of this is open.

1. Does the Siri Remote move through everything, with focus always visible? Try swiping and clicking the clickpad.
2. Does Back ever quit from the middle of signing in? It should only leave from the top of a tab.
3. Scan the QR code on the sign-in screen with a phone. Does it open the server's page with the code filled in?
4. Play something. Does the TV switch to the film's frame rate and HDR, does Back leave the player, and does a
   5.1 file have 5.1 sound? Do the Audio and Subtitles menus work?
5. Leave the app with something playing, then come back. Is the place kept?
6. Put the app in the top row of the Home screen. Does the Top Shelf show what you were watching, and does choosing it
   open that thing, signing in first if needed?
7. Open Music, choose an album and a track. Does sound play, and does the next track follow by itself?
8. Open Photos and a photo. Do left and right on the remote go through them, and does Back leave?
9. Choose TV guide and a channel, with a channel made on the server. Does the picture start, and does Back leave it?

**Before submitting to Apple:** the iPhone app's background audio will need explaining: it's there for picture in
picture. The icons and Top Shelf images are in `apple/Brand`, written by `scripts/sync-brand.sh`.

## Publish, when you're ready

Only worth doing once the apps work on real devices.

| Store | Cost | Reaches |
|---|---|---|
| Apple Developer Program | About $99 a year | App Store and TestFlight, for all Apple devices |
| Google Play Console | About $25, once | Android phones, tablets, Android TV, Google TV |
| Amazon Appstore | Free | Fire TV |
| Microsoft Store | Optional | Windows |
| LG, Samsung | Free developer accounts, as far as is known | webOS and Tizen, when those clients exist |

**Signing keys.** Android needs a signing key made once, kept private and backed up. If it's lost, you
can't update the app, unless you use Google's Play App Signing, which is recommended. Never put a key in
this repository: `.gitignore` already refuses `*.key` files.

**Windows and Mac warnings.** Unsigned desktop apps trigger security warnings when opened. Removing them
needs a code-signing certificate (Windows) or the Apple programme (Mac).

**Store reviews.** Both Apple and Google ask for a way to test a media app. You'd need to give reviewers a
working server, or a demo mode, which doesn't exist yet. Apple also asks why the app uses plain HTTP on the
local network and needs local network access. The reason is that home media servers run that way.

**Consoles.** PlayStation, Xbox and Nintendo all need you to apply to and be accepted by a developer
programme, usually as a company. Nothing can be built until then.

### The website, after a release

wittymediaserver.com lists the newest server and client. Its build runs on a schedule, but GitHub can start scheduled builds hours late, so a published release of the server or the client starts the site's build itself. For that, both repositories need one secret, made once:

1. On github.com, click your picture, then **Settings**, **Developer settings**, **Personal access tokens** and **Fine-grained tokens**. Click **Generate new token**.
2. Name it `Website rebuild`. Under **Repository access**, choose **Only select repositories** and pick **wittywilla/WittyMediaServer.com**. Under **Permissions**, set **Actions** to **Read and write**, and leave everything else as it is. Click **Generate token** and copy it.
3. In **wittywilla/WittyMediaServer**, open **Settings**, **Secrets and variables**, **Actions**, and click **New repository secret**. Name it `SITE_BUILD_TOKEN`, paste the token, and click **Add secret**.
4. Do the same in **wittywilla/WittyMediaClient**.

The token can only start the website's builds, nothing else. Without it, or once it has expired, a release still publishes: its **website** job says so, and the site catches up on its own schedule. To rebuild the site now, open **Actions** in wittywilla/WittyMediaServer.com, then **Build and publish**, **Run workflow**.

## Check the desktop installers

These ran for real under Wine and in Linux containers, and only a person with the machine can do the rest.
[INSTALLING.md](INSTALLING.md) says what each step should do.

**On a real Windows (a Windows Sandbox or a spare account is enough):**

1. Build it with `npm run package:win` in `desktop/`, or take the setup from a release.
2. Run `wittymediaclient-<version>-windows-amd64-setup.exe`. Choose **Only for me**, then the default folder. Check the desktop
   shortcut and the Start menu entry, and that the app opens and connects.
3. In **Settings > Apps > Installed apps**, find WittyMediaClient and uninstall it. Answer **No** to the question, and check
   `%APPDATA%\WittyMediaClient` is still there.
4. Install again, **Anyone who uses this computer** this time. Windows asks for an administrator. Uninstall, answer **Yes**, and
   check that `%APPDATA%\WittyMediaClient` and `C:\Program Files\WittyMediaClient` are gone.

**On a Mac:**

1. Take the `.dmg` for your chip from a release, or run `npm run package:mac` in `desktop/`.
2. Open it. Check that the window shows the app, Applications and the uninstaller without anything overlapping, and drag the app across.
3. Open the app, using **Open Anyway** in **System Settings > Privacy & Security**, and connect to a server.
4. Quit it, and run **Uninstall WittyMediaClient.command** from the `.dmg`. Check the list it shows, type `yes`, and check that the
   list is gone. If something of the app's stays in `~/Library`, open an issue with its name so it can be added.

**Signing.** Until these are signed, Windows and macOS warn on every download. For Windows, a code-signing certificate; for
macOS, the Apple Developer Program and its notarising. Then set electron-builder's `CSC_LINK` and `CSC_KEY_PASSWORD` secrets in the
release workflow, remove its `CSC_IDENTITY_AUTO_DISCOVERY: 'false'`, and remove `identity` and `hardenedRuntime` from `mac` in
`desktop/package.json`, which make the stand-in signature an unsigned Mac build needs.

## FreeBSD and Plasma Bigscreen, on real hardware

Both have run in virtual machines here, so this is the part that hasn't: [PLATFORMS.md](PLATFORMS.md#freebsd-plasma-bigscreen-and-linux).

**A TV box running Plasma Bigscreen:** install the `.rpm` or `.deb`, and try it from the sofa with the TV's own remote.

1. Is it readable from where you sit? Is anything cut off at the edges of the TV?
2. Does the remote's Back button work at all? KDE warns that many TVs keep Back and Home for themselves.
3. Is video smooth? Nothing here has tried hardware decoding.

**A FreeBSD desktop:** `sudo pkg install ./wittymediaclient-*.pkg`, then start WittyMediaClient from your desktop's menu. Does it play with sound? Then try `wittymediaclient --uninstall`.

**To list it in FreeBSD's own packages,** someone would need to submit a port, and to list it on Flathub, someone would need to submit the Flatpak there (each release has one as a file, never yet run). The Snap Store is the same: the release's `.snap` installs only with `--dangerous` until someone registers the name and uploads it. None of these needs doing first.
