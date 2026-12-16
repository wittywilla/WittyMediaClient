# WittyMediaClient feature parity

The owner's rule for 0.10.0-alpha: every feature of today's apps works in the Rust client, **every layout and view option
included**. It may look different. It may not be missing. This list is the client's part of the parity inventory; the
server's is `docs/plans/PARITY.md` on WittyMediaServer's `rust-server-0.10`. The Rust client session owns it.

**How it was made.** On 2026-12-16 six sweeps read the code of today's apps on `v0.9.0-alpha`: `apple/App` (two halves),
`apple/WittyKit` and `apple/TopShelf`, `android/.../ui`, the rest of `android/`, and `desktop/` with `shared/`. Each wrote
one row per thing a person can do or see, with every option it offers.

**Read it with that in mind.**
- The sweeps read some long files by their strings and declarations, not line by line. Missing rows are likely; extra rows
  less so. Anyone who finds a feature that isn't here adds a row.
- The same feature appears once per app that has it, so each app's version is checked. They aren't merged yet.
- Rows marked *Desktop (server page)* are the server's web app inside the desktop shell. In the Rust client those pages
  come from the server as SDUI, so the server's parity rows cover how they work, and these rows cover that the client
  shows them.
- "Rust client" says what works today: *Yes*, *Partly* (with what's missing), or *Not yet*. Change it only after checking
  on a device or in a test, and say where in the commit.
- No real titles. Brands appear only where a feature is about that product (AirPlay, Moonlight).

| Area | Rows |
|---|---|
| [Connect](#connect) | 76 |
| [Sign-in](#sign-in) | 36 |
| [Accounts and profiles](#accounts-and-profiles) | 83 |
| [Home](#home) | 38 |
| [Browse and libraries](#browse-and-libraries) | 46 |
| [Layouts and views](#layouts-and-views) | 34 |
| [Item pages](#item-pages) | 47 |
| [Search](#search) | 16 |
| [Playback (video)](#playback-video) | 129 |
| [Playback (audio and music)](#playback-audio-and-music) | 83 |
| [Live TV](#live-tv) | 77 |
| [Photos](#photos) | 6 |
| [Books and comics](#books-and-comics) | 7 |
| [Games](#games) | 59 |
| [Downloads and offline](#downloads-and-offline) | 13 |
| [Remote and casting](#remote-and-casting) | 43 |
| [Watch together](#watch-together) | 34 |
| [Settings](#settings) | 60 |
| [Accessibility](#accessibility) | 38 |
| [Notifications](#notifications) | 17 |
| [System integration](#system-integration) | 47 |
| [Away from home](#away-from-home) | 24 |
| [Diagnostics](#diagnostics) | 23 |
| [Other](#other) | 49 |

## Rows

### Connect

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Approve a sign-in from a phone or computer (QR code, code and PIN) | Shows a code (XXXX-XXXX style) with a QR code to scan and, for secure pairing, a PIN that changes every 30 s; "Get a new code"; waits for approval; messages for expired, denied, lost; can switch to the code entry screen or a password | Desktop | Desktop app | shared/connect/connect.js (pairScreen), shared/connect/qr.js, desktop/main.js (pairStart, pairPoll, pairPin) | Not yet |
| Cached server logos kept per server and replaced when the server's logo version changes | Automatic cache | iPhone, iPad, Vision Pro | Apple app | apple/App/SignInKit.swift | Not yet |
| Certificate problem message | "That server's security certificate can't be trusted, so nothing was sent to it." Only certificate errors are shown this way; no override offered | Desktop | Desktop app | shared/connect/connect.js, desktop/main.js (certificate-error) | Not yet |
| Check the server is the one remembered (identity) | Server proves its key with a fresh challenge; warns when another key answers at a known address; short fingerprint to compare by eye | all | Apple kit | WittyKit/Identity.swift | Not yet |
| Choose a remembered or found server | Click or Enter on the card; the card shows a spinner while asked; Escape stops the wait; a server that moved to a new address with the same ID is asked at its new address | Desktop | Desktop app | shared/connect/connect.js (choose), desktop/main.js (probe, openServer) | Not yet |
| Choose a server and its address | Server in use can be switched; "Enter an address" when none is left | all | Apple kit | WittyKit/ServerBook.swift, WittyKit/PeerManager.swift | Not yet |
| Choose or add a server, with a list of saved servers | Saved servers first (on by default, toggle); last-used server first; "Your servers" list; edit, remove one, remove old servers (stale-days choice), remove all | all | Apple app | App/ConnectViews.swift, App/ManageServersViews.swift, App/ConnectParts.swift | Not yet |
| Connect away from home (private peer-to-peer link) | Reach server from away; "Home network" vs "Connect away from home" reach badges; stop connecting from away; "Private connection" / "Invite only" / "Encrypted" notes | iPhone, iPad, Apple TV, Mac, Vision Pro (away-from-home invite flow is iOS only, see Where) | Apple app | App/AwayModel.swift, App/AwayViews.swift, App/ConnectParts.swift | Not yet |
| Connect away from home (server list) | Connect away from home option appears only when the connector is in the app; "Connect away" failure message with retry | all | Android app | ConnectAnywhere.kt, ConnectScreens.kt | Not yet |
| Connect by scanning a QR code shown on a server | Camera permission request; permission-denied note; "not one of ours" message; camera failure message | Android phone, Android tablet | Android app | ConnectScreens.kt, QrScanner.kt | Not yet |
| Connect from away (private connection) | Connection kept for use away from home (same network, direct, relay, offline, reconnecting); "Stop connecting from away" and "Connect from away again" | all | Android app | net/PeerRules.kt, p2p/PeerManager.kt, p2p/PeerLibrary.kt, net/PeerRoute.kt | Not yet |
| Connect from away with a pasted invite link | "Paste an invite link" field and button; "not an invite" message; invite refused message | Android phone, Android tablet | Android app | AwayScreens.kt, App.kt | Not yet |
| Connect from away: TV shows a code to type on a phone | Code shown on the TV; expiry message; signed-in phone types the code | Android TV | Android app | AwayScreens.kt, App.kt | Not yet |
| Connect page on a plain web browser (no app bridge) | Only checks the address and remembers servers in browser storage; no discovery, no codes, no away connection; used by the shared page on web TVs | Other (smart TV web page) | Desktop app | shared/connect/connect.js (webBridge) | Not yet |
| Connect with a code typed on the device | Six-digit code boxes with blinking caret; on-screen code pad with delete key (used on remote-style input); code errors: wrong format, no server found, not here, code used already, liar/mismatch | all | Android app | ConnectScreens.kt, SignInKit.kt, CodePad.kt, App.kt | Not yet |
| Connecting progress screen | Elapsed time; step states; Try again, Back, Cancel (cancel stops and leaves the connection) | all | Android app | ConnectingScreen.kt | Not yet |
| Connecting progress screen with steps | Steps: looking for a way, reaching server, signing in and so on; slow hint after a while; failed step named with reason; Copy details | all | Apple kit | WittyKit/ConnectSteps.swift | Not yet |
| Connecting screen with step list | Four steps (Code or link read, Server found, Encrypted connection made, Signed in) each ticked, in progress, skipped or failed; one line on what is being done; elapsed clock "0:07 so far"; hint after 10 s that it can take up to a minute the first time away; Cancel | Desktop | Desktop app | shared/connect/connect.js (connectingScreen), desktop/main.js (joinProgress, cancelJoining), shared/data/connect-steps.json | Not yet |
| Connecting state screen | Animated connecting indicator with status messages | all | Apple app | App/ConnectingView.swift | Not yet |
| Connection check screen | Step list (read, found, secure, sign-in) with done/now/failed/skipped states; failure reason per step; Try again; Copy details; Share details (share sheet); expandable details; Other server | all (Share: phone and tablet; TV gets one row that opens the full log) | Android app | ConnectCheckScreen.kt, ConnectingScreen.kt | Not yet |
| Connection check screen after a failed connection from away | Each step ticked or crossed; one plain sentence on what failed and the next thing to try; Try again; Copy details; Share log (saves a text file to Documents, not on TV); Choose a server; Technical details (open by default on TV) with a note that no keys or tokens are included | Desktop | Desktop app | shared/connect/connect.js (checkScreen), desktop/main.js (checkFailed, connect-check-save), shared/data/connect-steps.json | Not yet |
| Connection check with report | Steps: reach server, identity, sign-in; shows failed step and next step; text report can be copied | all | Android app | net/ConnectSteps.kt | Not yet |
| Create an invite link for another device | Invite valid once, time-limited (default 15 min); shows invite link; "Show a QR code"; "Share the invite"; "Create an invite link" | iPhone, iPad (iOS-only QR/share block), Mac, Vision Pro | Apple app | App/AwayViews.swift, App/AwayModel.swift | Not yet |
| Edit and remove saved servers | Edit servers / Done toggle; swipe to remove (phone and tablet); Remove button on each card (TV); Remove old servers by staleness (stale-days choices); Remove all servers (destructive, with confirmation); Undo after a removal | all | Android app | ConnectScreens.kt, ServerScreens.kt | Not yet |
| Enter a code (at home) | Asks servers on this network for a code shown under "Connect a device"; waits while servers are found; separate from away connection | all | Android app | AwayScreens.kt | Not yet |
| Enter a code from a server (at home) | Eight-character code from the server's Connect a device; typed with or without dashes/spaces, O read as 0, I and L as 1; asks every found and remembered server; errors: format, not found, none to ask, refused, used, liar | Desktop | Desktop app | shared/connect/connect.js (codeEntryScreen, sendCode), desktop/code.js, desktop/main.js (enterCode) | Not yet |
| Enter a connection code shown on the server's web page | Four-four code without I, L, O or U; typed or read from a QR code; tries each known server in turn; wrong-code and restarted-server messages | all | Apple kit | WittyKit/WebJoin.swift, WittyKit/Scrypt.swift | Not yet |
| Enter a server address | One field, Connect button; accepts an IP, a name, or http(s) URL; default port 9797 added when none given; plain http only for private-network addresses; errors for empty, not a web address, credentials in address, public http, unreachable, not a server | Desktop | Desktop app | shared/connect/connect.js (addressScreen, submit), shared/connect/address.js | Partly: typed address, no checks yet |
| Enter a server address by hand | Address field with hint; Connect button; checks for scheme (http/https), public plain http refused, default ports; errors for empty, bad scheme, credentials in address, not a server, not set up, server too old, app too old, certificate problem, unreachable | all | Android app | ConnectScreens.kt, App.kt | Partly: typed address, no checks yet |
| Find servers on the local network | Bonjour browse; list keeps rows in place while new servers arrive; oldest dropped past a limit; a saved server is looked up by its ID; message to open Settings when local network access is denied | all | Apple kit | WittyKit/Discovery.swift, WittyKit/ServerFinder.swift | Not yet |
| Find servers on the local network and list them | Found on your network list; searching state; "search not supported" note; "nothing found" note after a long search | all | Android app | ConnectScreens.kt | Not yet |
| Find servers on the local network automatically | Found by mDNS (_wittymedia._tcp) and a UDP question to port 9797, asked every 5 s; a server drops off after 20 s without an answer; at most 32 kept; list sorted by name. Runs only while the connect screen is open | Desktop | Desktop app | desktop/discover.js, desktop/main.js (discover-start), shared/connect/connect.js | Not yet |
| Find servers on the network | Discovery on local network; list is sorted by ranking | all | Android app | net/Discovery.kt, net/ServerFinder.kt, net/DiscRanking.kt | Not yet |
| Forget a server | Removes server, its sign-in and its saved choices; confirmation | all | Android app | data/ForgetServer.kt | Not yet |
| Forget a server | Confirm forget; removes its sign-in and downloads from device; undo ("Removed … Undo") | all | Apple app | App/ForgetServerModel.swift, App/ManageServersViews.swift | Not yet |
| Found-server cards | Card shows the host, "Found on your network" with a Wi-Fi icon; a found server that is also remembered is listed once, under saved servers; "Looking for servers" status, then "No servers found" after 6 s | Desktop | Desktop app | shared/connect/connect.js (serverCard, renderFound) | Not yet |
| Identity check and fingerprint | Server must prove its identity key; fingerprint shown on sign-in and code screens; "This isn't the server you used before" with Back or "This is my server, trust it"; for a reinstalled server, "Remove the old server" | Desktop | Desktop app | shared/connect/connect.js (identityScreen, fingerprintOf), desktop/identity.js, desktop/main.js (admitted) | Not yet |
| Join another server with a link or code | "Join with a link or code"; "Join another server"; "Join from away"; paste invite link; "Scan a QR code" (camera); "Show a code on this device instead"; "Join with a code" | iPhone, iPad (camera scan iOS-only), Mac, Vision Pro | Apple app | App/ConnectViews.swift, App/EnterCode.swift, App/AwayViews.swift | Not yet |
| Keyboard and remote navigation on the connect screen | Arrow keys move focus to the nearest control; Enter activates; Escape or GoBack goes back; Delete on a server card removes it; F6 moves between title bar and page | Desktop, Desktop (TV mode) | Desktop app | shared/connect/connect.js (moveFocus, keydown), desktop/titlebar/titlebar.js | Not yet |
| Loading, connect, code, server-mismatch and sign-in stages shown before the app opens | Stages: starting, connect (with message), code entry (from sign-in or not), server mismatch, sign-in by a chosen way | all | Apple app | apple/App/WittyMediaApp.swift | Partly: code shown, no QR |
| Lost contact with a remembered server | Stays on the list, asks again every 5 s for the first minute then every 15 s, and opens the server by itself once it answers; a "Lost contact" message otherwise | Desktop | Desktop app | shared/connect/connect.js (watchLost), desktop/main.js (lostQuery) | Not yet |
| Manage servers page | Back; Remove old servers; Remove all servers; Saved-first toggle; per-server remove with confirmation | all | Android app | ServerScreens.kt | Not yet |
| Offline / no-network message | "This device isn't connected to a network."; retry | all | Apple app | App/AppModel.swift | Not yet |
| Open logs folder from the connect screen | Footer button "Open logs folder" | Desktop | Desktop app | shared/connect/connect.js (openLogs), desktop/main.js (openLogs) | Not yet |
| Paste an invite link (away from home) | wittymedia://p2p/ invite link; optional home address and code inside it; shows the connecting screen; errors for not an invite, refused, invite expired, used, invite off | Desktop | Desktop app | shared/connect/connect.js (joinLink), desktop/p2p.js (parseInvite), desktop/main.js (joinByInvite) | Not yet |
| Recent servers list | Saved servers first (setting toggle, "Saved servers first" hint); "Last used" tag; "Private connection" chip for servers reached from away; stale-server marker; "Found on your network" cards | all | Android app | ConnectScreens.kt, SignInKit.kt, ConnectAnywhere.kt | Not yet |
| Refuse plain-http sign-in outside local network | Only local addresses take plain http; names that resolve to the internet are stopped before a sign-in is sent | all | Apple kit | WittyKit/Address.swift, WittyKit/Identity.swift | Not yet |
| Remember servers used before ("Used before") | Newest first; one entry per server whatever its address; cap on how many are kept; "Not reached lately" marker; remove servers not reached for N days; remove all | all | Apple kit | WittyKit/ServerBook.swift | Not yet |
| Remembered servers list | Up to 8 recent; "Not reached lately" after 90 days; "Show saved servers first" toggle; remove servers not reached for 30 days, 90 days, 6 months, 1 year | all | Android app | data/ServerRules.kt, data/SessionStore.kt, data/ForgetServer.kt | Not yet |
| Remembered servers list ("Your servers") | Up to 8, most recent first; card shows logo or letter avatar on a colour picked from the name, name or host, and when last reached; pills: In use, Last used, Not reached lately (90+ days), Private connection (away-only); "Reached today / yesterday / N days ago / Not reached since this app was updated" | Desktop | Desktop app | shared/connect/connect.js, desktop/state.js, desktop/servers.js | Not yet |
| Remove a server from this device | Removes its settings, logo, cookies, kept sign-in and away-route; asks the server to drop this device | all | Apple kit | WittyKit/ForgetServer.swift | Not yet |
| Remove all servers | One button with confirmation listing every server name; warns about signing out of the one in use | Desktop | Desktop app | shared/connect/connect.js (removeAllScreen) | Not yet |
| Remove one remembered server | Bin button on each row; Delete or Backspace on the focused card; right-click "Remove this server" (native menu on desktop). Asks first only if it is the server in use ("You're using this server now, so you'll be signed out of it here.") | Desktop | Desktop app | shared/connect/connect.js (recentRow, removeOne), desktop/main.js (server-menu, forgetServers) | Not yet |
| Remove servers not reached for a while | Choices: 30 days, 90 days, 6 months, 1 year; shows which servers, then Remove; servers whose last-reached time is unknown are never picked | Desktop | Desktop app | shared/connect/connect.js (removeOldScreen), desktop/servers.js (STALE_CHOICES) | Not yet |
| Scan QR code to join or sign in | Camera scan; if camera fails, paste link or type code instead | iPhone, iPad | Apple app | App/ConnectViews.swift, App/PairApprove.swift, App/ConnectCheckView.swift | Partly: code shown, no QR |
| Server brand badge with the server's mark or initials | Mark image, or characters from the name (one or two letters) | iPhone, iPad, Vision Pro, Mac, Apple TV | Apple app | apple/App/SignInKit.swift | Not yet |
| Server brand shown on connect and sign-in: the server's logo, or its themed wordmark (coloured parts, gradients, or a fallback mark) | Logo image; themed coloured wordmark parts; app's own name on the app's own pages | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Server choice on TV | Remote-friendly picker with focus memory; "Manage servers" row | Android TV | Android app | ConnectScreens.kt, ServerScreens.kt | Not yet |
| Server identity warning (key changed) | Warning with fingerprint; "Trust this server" (keeps new key); "Remove old one" (removes the saved copy); Back | all | Android app | ConnectScreens.kt, App.kt | Not yet |
| Server just updated waiting screen | Waits on own page, rechecks every few seconds, continues by itself; link to finish in browser | all | Apple kit | WittyKit/PostUpdate.swift | Not yet |
| Server just updated, waiting for an admin | Screen "{name} was just updated" rechecks every 15 s and opens the server by itself when ready; Check again (TV); Finish setup on a computer (desktop opens the setup page in the server view; elsewhere the address and QR code are shown); Choose another server | Desktop | Desktop app | shared/connect/connect.js (updatedScreen), desktop/main.js (finishSetup) | Not yet |
| Server list cards: saved servers with their logo, name and address; found-on-network servers shown by address; "Away from home" peer servers; "Last used" marker and "stale" age marker; spinner while connecting | Markers: Last used (accent), stale (old), found on network; TV shows address and time on one line | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Server logo and name colouring | Server name shown in its own colour; logo cached per server | all | Android app | data/LogoCache.kt, net/BrandName.kt, net/BrandEditor.kt | Not yet |
| Server logo on the card | Fetched by the app once the server proves its identity, kept with the server until its logo version changes; PNG, JPEG, WebP, GIF or SVG, up to 256 KB | Desktop | Desktop app | desktop/main.js (logoOf), desktop/guards.js (logoType) | Not yet |
| Server not set up yet screen | Shows setup address without scheme; QR/link to finish in a browser | all | Apple kit | WittyKit/AppearanceLook.swift (SetupRequired), WittyKit/WittyClient.swift | Not yet |
| Server or app too old notices | App told to update when below server's minimum; server told to update when app is too old | all | Apple kit | WittyKit/Version.swift, WittyKit/WittyClient.swift | Not yet |
| Server reachability and connection check screen | Reach states: "No way to the server", "Reaching the server at home", "From away, peer to peer"; retry; "Go back" | all | Apple app | App/ConnectCheckView.swift, App/ConnectingView.swift, App/AwayModel.swift | Not yet |
| Server too old or app too old | Messages "That server is too old for this app" and "This server needs a newer version of this app", with the connect screen kept | Desktop | Desktop app | shared/connect/connect.js (ERRORS), desktop/guards.js (compatibility) | Not yet |
| Server updated, admin must finish setup | Full-screen waiting page; checks again every 15 seconds and moves on when setup is done; Check again (TV, focused first); Choose another server; QR code for finishing setup on a computer | all | Android app | PostUpdateScreen.kt | Not yet |
| Setup needed screen | Retry; Back; QR code with the server address for finishing setup in a browser | all | Android app | ConnectScreens.kt | Not yet |
| Show saved servers first (device setting) | On by default, off to list found servers above saved ones; kept per device in the browser storage of the connect page | Desktop | Desktop app | shared/connect/connect.js (savedFirstSwitch), shared/data/strings.en.json | Not yet |
| Sign in with a code shown on the connect screen | On TV: on-screen number pad (1-9, 0, erase), six-digit entry, shakes on a wrong code and empties; desktop: code field; "Use a password instead" | Desktop (TV mode and desktop) | Desktop app | shared/connect/connect.js (codeScreen, codeInput) | Partly: code shown, no QR |
| Sign in with a six-digit code from a TV or the server | Typing six digits signs in at once; on desktop one text field with Connect; "Sign in with a password instead" opens the server's own page; "Show a code on this screen instead" | Desktop | Desktop app | shared/connect/connect.js (signInScreen), desktop/main.js (redeem) | Not yet |
| Trust a new or changed server | "Trust this server" / "This server is my server, trust it"; "This isn't the server you used before" warning; "Only continue if you reinstalled or restored this server yourself." | all | Apple app | App/ConnectViews.swift, App/AppModel.swift | Not yet |
| Type a server address to connect | Scheme optional (defaults to http for a private address, https otherwise); default port 9797; IPv6 with brackets; refuses spaces, credentials, javascript/file/data/mailto schemes; plain http refused for public hosts; a plain-http redirect to https on the same host is followed | all | Apple kit | WittyKit/Address.swift | Partly: typed address, no checks yet |
| Undo after removing servers | Toast "{name} is back." with Undo, for 8 seconds; after that the removal is final, and the server is told the sign-in is over (signed out, device taken off the server's list) | Desktop | Desktop app | desktop/main.js (undoForget, finishForgetting), desktop/servers.js | Not yet |

### Sign-in

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Administrator sign-in needs password again | Admin invites and admin codes ask for the password again; "Use the parents' PIN instead" / "Use a parent's password instead" in parental flow | all | Apple app | App/PairApprove.swift, App/AwayViews.swift, App/Household.swift | Not yet |
| Approve a TV sign-in on a phone | Password entry (with two-step code if on); scan the TV's QR or type code instead; choose which profile to sign in as; Approve or Deny; invite hint; Sign in another TV | Android phone, Android tablet | Android app | PairV2Screens.kt | Not yet |
| Approve another device's sign-in from a phone | Type the code shown on the device, scan its QR code, or open the approval web address; pick profile to sign in as | iPhone, iPad, Mac (inferred: approval UI in app) | Apple kit | WittyKit/Pairing.swift | Not yet |
| Enter a 6-digit sign-in code using a number pad or boxed digits (paste, auto-complete from one-time code) | Digits only; submits on 6th digit; shows checking state and wrong-try count | all (Apple TV: on-screen number pad) | Apple app | apple/App/SettingsKit.swift | Not yet |
| Enter a sign-in code that came with an invite | Code entry; error for refused code; "A code signed this device in" | all | Apple app | App/EnterCode.swift | Not yet |
| Enter an 8-letter code (sign in on Apple TV, letters shown in two groups of four) | Uppercase ASCII letters only; submits at 8 | all | Apple app | apple/App/SettingsKit.swift | Partly: code shown, no QR |
| First-run look and theme choice | "Choose a look" (every look drawn as it is on this device) then "Choose a theme" (preview of chosen look in each theme); administrator-required look or theme is locked and skips the page | all | Android app | LookScreens.kt | Not yet |
| Get a TV sign-in invite from a phone | Get code button; code valid for a number of minutes; adults only | Android phone, Android tablet | Android app | PairV2Screens.kt | Not yet |
| Keep sign-in in the keychain | Keychain status messages for locked or unsigned app; asks for sign-in again if it cannot be kept | all | Apple kit | WittyKit/KeychainWords.swift | Not yet |
| Keychain storage of sign-in | "This device only" storage; key for connecting from away | all (macOS uses a separate keychain path) | Apple app | App/Keychain.swift | Not yet |
| Multiple accounts on one server | Other account button; switch profile without signing out (Who's watching) | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Not yet |
| On-screen number pad for typing a code with the remote | Digits 0–9, delete key; focus-driven on Apple TV | Apple TV | Apple app | apple/App/SignInKit.swift | Not yet |
| Re-sign-in prompt | "Sign in again" on expired session; "Sign in again to use remote control" | all | Android app | net/Api.kt, player/RemoteController.kt | Not yet |
| Set up two-step sign-in | Shows secret in groups of four; otpauth link; recovery codes shown once; turn off | all | Apple kit | WittyKit/Account.swift, WittyKit/WittyClient.swift | Not yet |
| Show a QR code to sign in from another device, with caption | QR size 180 pt phone, 280 pt Apple TV | all | Apple app | apple/App/SignInKit.swift | Partly: code shown, no QR |
| Sign in a device with a QR code and PIN from another signed-in device | PIN changes every 30 seconds; six digits to approve; five wrong PINs end it; Deny; administrators also give password and code; expired/locked messages | all | Apple kit | WittyKit/Pairing.swift | Partly: code shown, no QR |
| Sign in a TV with a code from a phone | Phone scans the code on TV screen (QR); or type the six-digit code from the TV; authenticator-code entry; "Not this TV" cancel; code expires (minutes shown) | iPhone, iPad (camera scan iOS-only), Mac, Vision Pro | Apple app | App/PairApprove.swift, App/PairDevice.swift | Not yet |
| Sign in from away via a one-time invite (remote access) | Invite link valid for whole minutes; or six digits for a device to type | all | Apple kit | WittyKit/Pairing.swift, WittyKit/PeerConnect.swift | Not yet |
| Sign in on a TV by approving from a phone (QR and changing PIN) | QR code or typed code; six-digit PIN that changes with a countdown (spoken for screen readers); "Scan with camera" or "Type instead"; wrong-PIN and locked/expired/denied outcomes; wait after too many tries | all | Android app | PairV2Screens.kt | Not yet |
| Sign in on the server's own page | Username and password, two-step code from an authenticator app, recovery code, show or hide password, forgotten password; the app loads the server's page and the server handles all of it | Desktop | Desktop app | shared/data/strings.en.json (signInTitle, twoFactorTitle, recoveryTitle), desktop/main.js (showServer) | Not yet |
| Sign in on the TV with a PIN shown on the TV | PIN shown on TV screen; "Sign in with your phone" | Apple TV, iPhone | Apple app | App/PairDevice.swift | Not yet |
| Sign in with a code shown on the server | "Show code instead" and "Use password" choices on the code screen; typed code | all | Android app | ConnectScreens.kt | Partly: code shown, no QR |
| Sign in with a code shown on the server screen | "Show a code on this device instead" (shownCode way); "The code is typed on the device" | all | Apple app | App/AppModel.swift, App/ConnectViews.swift | Partly: code shown, no QR |
| Sign in with a QR code and PIN | Code shown on TV to scan with phone camera (camera asked for at that moment only); typed code also works; PIN that changes | all | Android app | net/PairV2.kt, AndroidManifest.xml (CAMERA permission) | Not yet |
| Sign in with the older code (ten minutes, no PIN) | Code shown for ten minutes; used when the server only offers the code method | all | Apple kit | WittyKit/Pairing.swift | Not yet |
| Sign in with username and password | Usual sign-in; "Use a password" way; signed-out state | all | Apple app | App/AppModel.swift, App/ConnectViews.swift | Yes |
| Sign in with username and password | Password and username; wrong-password message keeps device as it was | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/Household.swift | Yes |
| Sign out of this device | Sign out of a profile; sign-in ends; kids profile needs parents' PIN to leave | all | Apple kit | WittyKit/Household.swift | Not yet |
| Sign-in code boxes that shake on a wrong code; split code shown as two groups (for an 8-letter code, as on TV) | 6-digit (phone) or 8-letter with dash after four; box size changes on Apple TV | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Sign-in kept by the system, one per server | Session cookie set HttpOnly, sealed by the system keychain where available, kept 90 days; on Plasma Bigscreen TV kept in the app folder (no keyring); two servers on one machine swap which sign-in the shared cookie holds | Desktop | Desktop app | desktop/signins.js, desktop/p2p.js (loadKey, saveKey), desktop/main.js (keepSignIn, SESSION_DAYS), desktop/tv.js (switches) | Partly: kept in a private file in the app's folder, one server; not yet the system keychain or one per server |
| Sign-in kept on device | Sign-in stored encrypted on device (keystore); cleared on forget | all | Android app | data/SessionStore.kt | Not yet |
| Sign-in page layouts: a phone/desktop card with a back button; an Apple TV side-by-side page with actions scrolling; a centred Apple TV page | Layout chosen by device and the page's "centred" flag | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Two-step (two-factor) sign-in | Authenticator code or recovery code; "Use recovery code" / "Use authenticator code" switch; up to 32 characters; wrong code messages | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Not yet |
| Two-step sign-in with authenticator code | Code field when the account asks; wrong-code message; recovery codes accepted | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/Account.swift | Not yet |
| Username and password sign-in | Username and password fields; Sign in; Forgot password link; wrong-password and wrong-name messages | all | Android app | ConnectScreens.kt | Yes |
| Who's watching: pick a profile to sign in | Profile tiles (last-used profile focused first); Change server; Use another account; Use a code instead; profile style list | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Not yet |

### Accounts and profiles

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Activity report for a managed profile | Days newest first; watched list; screen time per day; refusals and extra time given | all | Apple kit | WittyKit/Household.swift | Not yet |
| Add a profile: profile kinds Kids, Guest or Adult (Adult and Guest need an admin; others see Kids only); sign-in name, optional display name, optional password or PIN, optional picture, age limit for non-adult profiles | Kinds: kids, guest, adult; age level chosen at creation | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Administrator layout and placement settings | Layers of placements per look for everyone | all | Apple kit | WittyKit/LayoutEditing.swift, WittyKit/SDUI/SDUIModules.swift | Not yet |
| Administrator requires a look or theme | Required for profile, for kids profiles, or for everyone; locked control shows who required it | all | Apple kit | WittyKit/AppearanceLook.swift | Not yet |
| Age limit "What they may watch": age levels from the rating list; toggle "Also show titles without a rating" when a limit is set | Age levels (from the age-rating list); unrated toggle | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Age limit for a profile | One age for everything, or per media kind; ratings ladder per rating system; "For everyone" to "Up to age N"; unrated allowed per kind | all | Apple kit | WittyKit/Household.swift | Not yet |
| Ask a parent for extra time | Minutes choices; with parents' PIN, or with a manager's name and password; extra time given from parent's own device | all | Apple kit | WittyKit/Household.swift | Not yet |
| Ask a parent for more time | Extra time chips: 15 min style minutes or one hour; sign-off with parent password or PIN ("Ask a parent" alternative switch); Give more time | all | Android app | ScreenTimeOverlay.kt | Not yet |
| Change own password | New password with current password; code when two-step is on; other sign-ins end | all | Apple kit | WittyKit/WittyClient.swift | Not yet |
| Change password, two-step sign-in and devices | Change password (8 characters minimum, signs other devices out); turn two-step sign-in on or off with an authenticator app and saved recovery codes; devices list with sign-out of one or all others | Desktop (server page) | Desktop app | shared/data/strings.en.json (changePassword, twoStepTurnOn, devicesHint, signOutOthers) | Not yet |
| Collections rule for a profile | Titles in a collection by rating; always allow; never allow | all | Apple kit | WittyKit/Household.swift | Not yet |
| Collections rule: each manual collection is cycled between "By their rating", "Always allow" and "Never allow" | Three states per collection; collection title counts | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Customise a page | Reorder sections; hide; pin to top; card size S, M, L; choose a strip's first tab; density | all | Apple kit | WittyKit/SDUI/SDUICustomise.swift | Not yet |
| Customise the main menu | Reorder entries; hide entries (Settings always shown) | all | Apple kit | WittyKit/SDUI/SDUICustomise.swift | Not yet |
| Different age for some kinds (films, TV shows, games, music, books): same as everything else, a chosen age for that kind, or no age limit; separate "Also those with no rating" toggle per kind | Per-kind age choices from the kind's rating system | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Display name and username | Profile name (anyone may choose) or username; show "@username" beneath when they differ; show username in the corner instead | all | Apple kit | WittyKit/Models.swift, WittyKit/Account.swift | Not yet |
| Feature switches for a profile | Turn off games, recordings, downloads, sharing, comments, remote, edit profile, Live TV; "feature-off" refusal | all | Apple kit | WittyKit/Household.swift | Not yet |
| Forget a profile's history | Clears what was written down about it; today's screen time kept | all | Apple kit | WittyKit/Household.swift | Not yet |
| Hide genres, or show only chosen genres (lists of genres on this server; includes genres no longer present) | Toggle per genre | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Hide or keep genres for a profile | Genres a profile may see, from the server's genre list | all | Apple kit | WittyKit/Household.swift | Not yet |
| Hide videos with chosen tags (comma-separated) | Tag text field | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Import a theme file (ZIP) | Limit set by the server; file size checked before reading; not offered on Apple TV | iPhone, iPad, Mac (not Apple TV) | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/PickedFile.swift | Not yet |
| Layout chooser on first connect | Layout step (each look drawn as a wireframe), then colour step; either can be locked by administrator | all | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/LayoutWire.swift | Not yet |
| Libraries limit: turn each library on or off for the profile (all off = every library) | One toggle per library | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Look (overall style) chosen per device | Choose one of fourteen looks for this device or for every device the profile uses; reset to the server's look | all | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/ExperienceLook.swift | Not yet |
| Looks and themes for profile or everyone | Who must use what: "Require a look", "Require a theme", "Free to choose", "People pick their own look/theme", "Let people import themes"; "Administrators only"; "Your look is set"; "Saved for this device." / "Saved for all your devices." | all (admin feature) | Apple app | App/AppearanceViews.swift, App/LookKit.swift | Not yet |
| Manage household profiles (adults) | Your profile plus profiles you manage; administrator-only section; each profile's name, picture, limits, report and parents' PIN; profiles not yours show a "not yours" note | all | Android app | ProfileSettings.kt | Not yet |
| Manage other profiles (add, rename, picture, password, delete) | Add adult, Kids or Guest profile; kids/guest start with age limit; change names and picture; delete with watch history; clear a Kids or Guest password | all | Apple kit | WittyKit/Household.swift | Not yet |
| Name and picture: edit profile display name, sign-in username and picture | Username must be unique; picture from the picture set | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Parental controls: screen-time limits and time extension | Ask a parent for more time ("Ask a parent", "Give time", "Add more time"); time choices in minutes (ScreenTimeRules extras); parent's username and password or parents' PIN; "How long" selector; time-up dialog with "OK"; time-left warning a few minutes ahead | all (parental controls sheet is non-tvOS-only path via separate Household path) | Apple app | App/Household.swift | Not yet |
| Parental limits page | Pages: see, kinds (library types), hide genres, only genres, collections, allowed titles, time | all | Apple app | App/Household.swift (LimitsPage enum) | Not yet |
| Parents' PIN | Set PIN (digits); remove PIN; administrator-only PIN note | all | Android app | ProfileSettings.kt | Not yet |
| Parents' PIN | Set or remove; 4 to 12 digits; asked before leaving a kids profile | all | Apple kit | WittyKit/Household.swift | Not yet |
| Parents' PIN (admins): set, change or remove a PIN (4 to 12 digits) that lets a parent give more screen time on that device; needs your password and an authenticator code when two-step sign-in is on | Set / Not set status; Remove by saving empty | all | Apple app | apple/App/ProfileSettings.swift | Partly: code shown, no QR |
| Parents' PIN needed to leave a children's profile or to sign out | 4-or-more-digit PIN page with OK and Back | all | Apple app | apple/App/ProfileSwitch.swift | Not yet |
| Parents' PIN page: set, change or remove the PIN (4 to 12 digits), with your password and an authenticator code when two-step sign-in is on | Set PIN / Change PIN / Remove it | all | Apple app | apple/App/ProfileSettings.swift | Partly: code shown, no QR |
| Password (adult) or Password or PIN (kids/guest): set a new one; kids and guest profiles can have the password removed so they sign in with a tap on the home network | Set, Remove it (non-adult with a password) | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Personal colours | Edit colour tokens grouped as the website does; refused when text would be hard to read; reasons given in words | all | Apple kit | WittyKit/Theme.swift | Not yet |
| Profile colour from name | Automatic colour from the name, same on every device and in the browser | all | Android app | AvatarRules.kt | Not yet |
| Profile kinds | Own account (adult), Kids, Guest | all | Apple kit | WittyKit/Household.swift, WittyKit/Account.swift | Not yet |
| Profile limits by age and kind | Ages: Everything, Little kids, Kids 7+, Older kids 10+, Teens 13+, Older teens 16+, Up to age N, No age limit; separate age per kind (films, TV, games, music, books); hide unrated titles; library, genre, collection, tag and exception limits; features turned off per profile (games, recording, downloads, share links, comments, away from home, own name and picture) | Desktop (server page) | Desktop app | shared/data/strings.en.json (limits*, feature_*, ageKids7) | Not yet |
| Profile limits: exceptions per title | Always allow; Never allow; By rating (default) | all | Android app | ProfileSettings.kt | Not yet |
| Profile limits: libraries, collections and tags | Tabs: See, Do, Time; allowed libraries and collections; tags; lists; genres (hide genres or only genres); unrated titles; Live TV channels and tuner channels; search for exceptions | all | Android app | ProfileSettings.kt | Not yet |
| Profile limits: what they can do | Feature choices (some are adult-only); Leave limits (yes/no) | all | Android app | ProfileSettings.kt | Not yet |
| Profile limits: what they see (age) | Age: Everything, For everyone, Little kids, Kids 7+, Older kids, Teens, Older teens, No limit; per kind (same as everything or chosen per kind) | all | Android app | ProfileSettings.kt | Not yet |
| Profile name and username | Profile name; "Show username under name" toggle; username used for sign-in; username-empty error; kids see a different username hint | all | Android app | YouScreens.kt, ProfileSettings.kt | Not yet |
| Profile name, username and picture | Profile name (or username if left empty); show username instead of profile name; picture from initial and colour; Kids profiles' names editable only by an adult | Desktop (server page) | Desktop app | shared/data/strings.en.json (profileNameLabel, showUsernameLabel, pictureInitial) | Not yet |
| Profile page: name and picture, password or PIN, limits (What they see, What they can do, Screen time), watch Report, Remove profile | Shows "Limits" group only for profiles a person can limit | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Profile picture | Pick a picture from the server's set (filled shapes); pick a colour from the shared colour set; initial letter shown when none chosen; "Change picture" | all | Android app | AvatarPictureRules.kt, ProfileFace.kt, YouScreens.kt | Not yet |
| Profile picture | Initial on a colour picked from name; or a chosen shape with a colour; shape and colour lists from the server | all | Apple kit | WittyKit/ProfilePictures.swift, WittyKit/AvatarLook.swift | Not yet |
| Profile picture chosen from a picture set and colour (star, shape etc.) in place of an initial | Picture set with colour options | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Profile report | Report of what the profile watched (by PIN); Clear report with confirmation; report hint and no-titles state | all | Android app | ProfileSettings.kt | Not yet |
| Profile report and extra time | Two-week report: screen time used per day, what was watched, what was refused, and extra time given by whom; clear the report; give more time today (10 minutes, 1 hour, or custom) | Desktop (server page) | Desktop app | shared/data/strings.en.json (reportFor, reportGive, reportClear) | Not yet |
| Profile screen time | Allowance per day: No limit, 45 minutes, 1 hour, 2 hours, 1 h 30 min; bedtime and early-start rules; extra time | all | Android app | ProfileSettings.kt, ScreenTimeOverlay.kt | Not yet |
| Profile tiles for choosing who is watching: avatar (picture or initial on a colour), name, optional @username, Kids and Guest badges | Show username on/off (per profile); Kids and Guest badges; pressed/focused state lifts the avatar | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Profiles and what they can do | Profile switches under "What they can do" (adult-only switches hidden for Kids and Guest profiles); profile playing on other devices can be turned off | all | Android app | net/ProfileRules.kt, player/RemoteController.kt | Not yet |
| Profiles list (People): every profile for an admin, or the Kids profiles a parent looks after; each shows role and a summary of its limits | Role labels; "you" marker on your own | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Remove profile with confirmation (watch history deleted, cannot be undone) | Destructive confirm dialog | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Save or undo limit changes (Save bar appears only when changed; "Undo these changes"); time problems block saving | Save, Undo | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Screen time and bedtime limits for profiles | Server's pages: daily allowance (No limit, or hours), school days (Mon-Fri), weekends, not-before time, bedtime on school nights and Friday/Saturday; "Ask a parent" for extra time (10 minutes, 1 hour, custom); parents' PIN 4 to 12 digits | Desktop (server page) | Desktop app | shared/data/strings.en.json (timeAllowance, timeSchoolDays, askParent, parentsPinTitle) | Not yet |
| Screen time limit for a profile | Screen-time notice when time is up; recordings and other features can be limited; playback refused with notice | all | Android app | player/ScreenTimeWatch.kt, net/ScreenTimeTap.kt | Not yet |
| Screen time: daily allowance for school days (Mon–Fri) and weekends, with step buttons; "Not before" start time, bedtime on school nights and on Fridays/Saturdays, in quarter-hour steps, or Off | Allowance steps; time steps of 15 min; Off option for times | all (Apple TV: larger step buttons) | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Screen-time allowance | Minutes on school days and weekends; 0 means no limit; bedtime window with from and until times; early start | all | Apple kit | WittyKit/Household.swift | Not yet |
| Screen-time warning | Warning a few minutes before time is up (minutes-left count); "Screen time is over" notice with when playing can start again (today or tomorrow, bedtime or early reasons); Ask a parent; Switch profile | all | Android app | ScreenTimeOverlay.kt | Not yet |
| Screen-time warnings | Notices when 10, 5, 2 and 1 minutes are left; comes back if more time is given | all | Apple kit | WittyKit/Household.swift | Not yet |
| See and sign out sign-in devices | Lists each device with name, kind (phone, tablet, TV, computer, browser), place (machine, home, VPN, internet), last seen, this device marked; sign out one or all others | all | Apple kit | WittyKit/Account.swift, WittyKit/WittyClient.swift | Not yet |
| Set your own picture (shown on Who's watching and around the app); nothing is uploaded, each app draws its own | Save button, enabled only when changed; "Your picture is changed." confirmation | all | Apple app | apple/App/ProfileSwitch.swift | Not yet |
| Shared channel sets with every profile on the server | "Shared with everyone" / "Share with every profile on this server" (channel sets) | Android TV | Android app | tv/TvSets.kt, net/GuideSets.kt | Not yet |
| Shell layout editor | Move regions (server name, menu, search, You, clock, Dock, key legend, spotlight) by pick up, step, drop; hide or show regions that allow it; undo, redo, reset; For me or For everyone (administrator); save and share presets as text | all | Apple kit | WittyKit/LayoutEditing.swift | Not yet |
| Sign in with another account from the Who's watching screen | Button, quiet style | all | Apple app | apple/App/ProfileSwitch.swift | Not yet |
| Sign out and leave a server | "Change server" signs this device out of the server (session ended on the server, cookie removed, away connection closed) and returns to the connect screen | Desktop | Desktop app | desktop/main.js (leaveServer), shared/data/strings.en.json (changeServer) | Not yet |
| Switch profile | "Switch profile" action; "Who's watching?" profile picker | all | Apple app | App/Household.swift, App/ModulePages.swift | Not yet |
| Switch profile and "Who's watching?" | Shown by the server's pages: Switch profile, Sign in with another account, Watching now, Asks for a password; profile PIN or password; parents' PIN to unlock | Desktop (server page) | Desktop app | shared/data/strings.en.json (whoTitle, switchProfile, switchPinLabel, parentPinTitle) | Not yet |
| Switch profile on a shared screen | Tap a profile listed for this home network; PIN for kids and guest profiles; "Watching now", "Kids", "Guest" labels; falls back to Sign out on classic sign-in screen | all | Apple kit | WittyKit/Household.swift | Not yet |
| Switch profile with its password or PIN, or an authenticator code when the server asks for one; wrong attempts shake the field and show the server's words (including wait-after-too-many) | Password field or 6-digit-style code field, Switch and Back buttons | all | Apple app | apple/App/ProfileSwitch.swift | Not yet |
| Switch profile without signing out | Who's watching list; password, PIN or two-step code; "Switch profile" on You and on the time-up notice; signs out instead where the server does not list profiles to the device | all | Android app | ProfileSwitch.kt, ProfilesRoute.kt | Not yet |
| Theme (colours) chosen separately from the look | Themes from the server list with four preview colours; default theme; imported themes marked with importer | all | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/Theme.swift | Not yet |
| Theme maker | Whole theme from a few choices; every colour checked for readability | all | Apple kit | WittyKit/Theme.swift | Not yet |
| Watch Report for a profile (last two weeks): screen time today, give extra time today (extra time choices), what they watched by day with durations, refused attempts and extra-time events; clear the record (confirmation) | Extra time buttons from the server's list; Clear with confirm | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| What they can do: per-feature switches (installing modules, settings, libraries are admin-only; TV sign-in adults only); fixed-off features are greyed out | Feature switches from the server's feature list | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Who's watching screen: choose a profile from a grid of tiles; the current profile is marked "current"; profiles without a password open with a tap | Locked profiles show a padlock; tile sizes differ by device | all | Apple app | apple/App/ProfileSwitch.swift | Not yet |
| Wireframe layouts | Menu position top, side, rail, bottom, none; open sidebar; styles pill, gloss, cable, bevel, tele, crossbar, under; Home hero, banner, carousel, cross, tiles, widgets, list; cards poster, landscape, plate, block, logo; TV and headset dock; finish flat, gloss, bevel, glass, crt | all | Apple kit | WittyKit/LayoutWire.swift | Not yet |
| Your picture: pick the initial or one of the picture shapes, then a colour for the picture; Save changes it on your profile | Initial, picture shapes (picture set from server), 6–8 colours; Save enabled only when changed; tile size larger on Apple TV | all | Apple app | apple/App/ProfilePictureViews.swift, apple/App/ProfileSwitch.swift | Not yet |

### Home

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Apple TV top bar with Home, Libraries, Games, Live TV, Search, plus You and libraries the person added | Server-configurable side menu (tvSideMenu) instead of the top bar | Apple TV | Apple app | apple/App/Shell.swift, apple/App/TvTabs.swift, apple/App/TvSideMenu.swift | Not yet |
| Brand name, logo and colours | Name: fixed or theme-following colour; gradient (left-to-right, top-to-bottom, diagonal) with editable stops; "Any colour" picker; letters selected to colour; bold toggle; presets; mark kind: Letter, Initials, Your own (1 to 2 characters), uploaded logo (up to 2 MB, min 16 px), remove logo; "Top bar and TV bar", "Side menu", "Mark for the rail and small spaces" placements | all (logo upload and colour editor iOS/Mac only; Apple TV uses server colours) | Apple app | App/BrandEditor.swift, App/BrandArt.swift, App/LayoutEditor.swift | Not yet |
| Can't decide? random pick | One random film or disc with year, length and two genres | all | Apple kit | WittyKit/HomeLook.swift | Not yet |
| Card badges and progress | Disc-kind plate; watched tick or count left; progress bar; episode label and season count | all | Apple kit | WittyKit/HomeLook.swift | Not yet |
| Customise home | Customize home at the foot of Home: move sections up or down, hide or show, pin to top; density Compact / Comfortable / Spacious; card size per row Small / Medium / Large; Reset | all | Android app | SduiCustomise.kt, WebHome.kt, LayoutEditorScreen.kt | Not yet |
| Customize Home layout (edit mode) | Edit layout; Undo; Redo; Reset to default (experience); Reset everything (menu and pages too); Save for me / Save for everyone (scope "For me" / "For everyone"); Keep as a preset; Import preset from pasted text; Share preset; Delete preset; move sections up/down/left/right; "Pin to top"; "Always shown" / hidden toggle; Page sections arranged for you | iPhone, iPad, Mac, Vision Pro (Apple TV uses remote focus moves: "Press to pick up, then move with the arrow keys") | Apple app | App/LayoutEditor.swift, App/LayoutThumb.swift | Not yet |
| Empty library states | "Your libraries are being scanned" with scanning note; "Your libraries are empty" with Open library settings (administrator); Add a library; Another folder of media | all | Android app | WebHome.kt | Not yet |
| Featured hero rotation | Start turning the featured titles / Stop turning the featured titles | all | Android app | WebHome.kt | Not yet |
| Greeting and time of day | Good morning / Good afternoon / Good evening with the profile's name | all | Android app | HomeLook.kt | Not yet |
| Hero billboard facts and main button | Year, length, age rating, score out of 10, disc kind, up to three genres; main button says Play, Resume, Read, Listen, Insert disc; Disc menu button | all | Apple kit | WittyKit/HomeLook.swift | Not yet |
| Hero picture fade | Backdrop fades into the page with its own alpha, on the page, scene or picture behind it | all | Apple kit | WittyKit/HeroFade.swift | Not yet |
| Home "Continue" from TV home screen | Card on Android TV home screen opens the title; "Watch Next" entries | Android TV | Android app | data/TvHome.kt, net/SduiTopShelf.kt | Not yet |
| Home cannot load | Server out of reach, retried every few seconds; shows what the server said | all | Android app | WebHome.kt | Not yet |
| Home greeting | Morning (5 to noon), afternoon (to 6), evening | all | Apple kit | WittyKit/HomeLook.swift | Not yet |
| Home hero (featured banner) | Featured title pinned in hero; debug build only pins a chosen title | all | Android app | MainActivity.kt, net/SduiScreen.kt | Not yet |
| Home layout experiences | Layout chosen per experience ("Experiences"); per-device layouts | all | Android app | net/SduiExperiences.kt, net/LayoutThumb.kt | Not yet |
| Home page built from the server's layout (SDUI) | Pages drawn from server-sent layout; sections: shelves, grids, cards, tabs, filter bars, detail headers, season list, track list, banners, notices, search box, lists, dock, key legend, carousel, cross bar, widget grid, numbered rows, native views | all | Android app | net/SduiClient.kt, net/SduiScreen.kt, net/SduiPage.kt, net/SduiRouter.kt | Not yet |
| Home page with rows and sections | Home layout from server; sections, cards, "See all"; "Continue listening"; "Played lately"; "Your most played" | all | Apple app | App/PageKit.swift, App/ModulePages.swift, App/BrowseViews.swift | Partly: the server's Home with rows that fill as they're reached, and See all opening the library's page; tried on the made-up server |
| Home sections | Hero; library strip; Jump back in; On TV now; recommendations (Recommended for you, Because you watch); Continue listening; Continue reading; Continue the disc; Can't decide?; sections in saved order, hidden ones left out | all | Android app | HomeLook.kt, WebHome.kt | Not yet |
| Home sections | Hero billboard; libraries; Jump back in (continue, next up); On TV now; recommendations; saved views; recently added; Can't decide? (only when shown); order and hide chosen per profile | all | Apple kit | WittyKit/HomeLook.swift, WittyKit/Models.swift | Not yet |
| Layout card size per row | Small / Medium / Large; "small cards" / "medium cards" / "large cards" | all | Apple app | App/LayoutEditor.swift | Not yet |
| Layout density per page | Page density values (capitalized, from server) | all | Apple app | App/LayoutEditor.swift | Not yet |
| Layout editor (rearrange home) | Pick up a region or section with OK, move with arrows, drop with OK, Back puts it back; undo and redo; hide and show regions; pin a section to top; card size; spacing density; region styles (for spotlight); positions: start, end, top, bottom, middle, in the menu, floating, in the dock, side; applies to this profile (Me) or everyone (admin) | Android phone, Android tablet, Android TV | Android app | net/LayoutEditor.kt, net/LayoutApi.kt, net/LayoutThumb.kt | Not yet |
| Layout module settings | Per-module setting choices: "Shows the choices", "Not set", "Clear", "Less", "More", "A new one" | all | Apple app | App/LayoutModulesSettings.swift | Not yet |
| Layout region position and style | Position options and style options per region (via LayoutWords) | all | Apple app | App/LayoutEditor.swift, App/LayoutThumb.swift | Not yet |
| Menu style and position | Menu drawn as sidebar/rail (start), top tabs or bar, or phone bottom tab bar; defaults by style | all | Android app | net/LayoutEditor.kt (navDefault), net/Themes.kt | Not yet |
| Modules and pages from a server shown as sections | Module pages list; "Add a library" ("Another folder of media"); "See all" | all | Apple app | App/ModulePages.swift, App/PageKit.swift | Not yet |
| Newer server notice | Shown to administrators; Later hides it until the next version; Docker owners told to update themselves | all | Apple kit | WittyKit/HomeLook.swift, WittyKit/Models.swift | Not yet |
| Newer server notice (administrators) | "A newer version of the server is ready to install" with How to update / Update | Android phone, Android tablet | Android app | HomeLook.kt, App.kt | Not yet |
| On TV now | Favourite channels first; what is on, time left, progress | all | Apple kit | WittyKit/HomeLook.swift | Not yet |
| On TV now row | Channels on now; "Off air" and "No guide data" states; choosing one watches it | all | Android app | HomeLook.kt, BrowseScreens.kt | Not yet |
| Page personalisation ("Customise") | Per-profile: section order, hide, pin, card size, density, Opens on tab | all | Android app | net/SduiPersonal.kt, net/SduiRev8.kt | Not yet |
| Phone/tablet/Vision Pro floating bottom tab bar with Home, TV guide, Search, You tabs | Nav styles set by server: bottom tabs, top tabs, sidebar, rail, rail drawer, ornament; bar hides while typing and when a video is full screen | iPhone, iPad, Vision Pro | Apple app | apple/App/Shell.swift, apple/App/ShellFrame.swift | Not yet |
| Recommendations row | Because you watch row, naming why when the server says | all | Apple kit | WittyKit/Browse.swift, WittyKit/Models.swift | Not yet |
| Server home screen and tabs | The server's own pages in the app; bottom tabs Home, Libraries, Games, Live TV, Search, You (Games and Live TV tabs appear only when there is content) | Desktop (server page) | Desktop app | shared/data/strings.en.json (homeTab, librariesTab, gamesTab, liveTvTab, searchTab, youTab) | Not yet |
| Server name colouring on Home and every bar | Live preview where the name appears; "Saved. Every screen shows it now." | all | Apple app | App/BrandEditor.swift | Not yet |
| Top menu choice on TV | Tick libraries to put them in the top menu after Search; TV only | Desktop (TV mode) | Desktop app | shared/data/settingsmenu.json (topMenu), shared/data/strings.en.json (topMenuHint) | Not yet |
| Top shelf | Shelf of continue-watching and new items for Android TV home | Android TV | Android app | net/SduiTopShelf.kt, net/ShelfRules.kt | Not yet |

### Browse and libraries

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Add or scan a library's files | "Scan for new files"; "Looking for new files…"; "Add audio files to this library's folders and scan it." | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPages.swift | Not yet |
| Album and artist pages | Albums of seven or more tracks, then singles and EPs; top tracks; bio; genres; other versions of an album (deluxe, remastered) named | all | Apple kit | WittyKit/MusicPagesLook.swift | Not yet |
| Album page on Apple TV: lists its tracks by name and artist; choosing one starts the music player from that track | Track list | Apple TV | Apple app | apple/App/TvViews.swift | Not yet |
| Artist and author pages | "Go to artist", "Go to album", "Find an artist…", "Find an author…", "Follow a podcast" (podcast library) | all | Apple app | App/MusicPages.swift, App/ListeningViews.swift | Not yet |
| Browse by library type | Labels adapt: Albums, Artists, Authors (audiobooks), Podcasts | all | Android app | net/ServerPages.kt | Not yet |
| Card sizes | Cards: posters at 104 wide (148 on wider screens); landscape cards for episodes; Small / Medium / Large per row when customising | all | Android app | WebCards.kt, SduiCustomise.kt | Not yet |
| Category and collection art | Gradient colour from the name when there is no picture; "See all" shows the count | all | Apple kit | WittyKit/LibraryLook.swift, WittyKit/Browse.swift | Not yet |
| Collections | Collections entry in the menu; New collection (add item to collection); Save to collection; Watch later | all | Android app | App.kt, WebPages.kt, SduiParts.kt | Not yet |
| Collections | Hand-made collections take titles; smart collections fill themselves; Liked songs kept by server; playlists for songs | all | Apple kit | WittyKit/Browse.swift, WittyKit/Models.swift | Not yet |
| Cover flow | Cover browsing on music pages | iPhone, iPad | Apple kit | WittyKit/MusicPagesLook.swift | Not yet |
| Film and TV library page | Shelves (categories, collections, studios and networks, services) or a grid once anything is chosen | all | Apple kit | WittyKit/Browse.swift | Not yet |
| Filter and sort bar | "Filter and sort" toolbar with sort choice and filter options | all | Android app | net/SduiScreen.kt (FilterBar) | Not yet |
| Games shelf sorts | A to Z, Newest first, Oldest first, Highest rated, Recently added; "Most played"; game rows "Play now", "Resumes it", "Needs setting up", "Not on this server", "How games stand" | all (phones: list; Apple TV: focus rows) | Apple app | App/GamesViews.swift, App/GameShelfRows.swift, App/GameShelfParts.swift | Not yet |
| Genres in a library | Browse music by genre | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/MusicPagesLook.swift | Not yet |
| Item page (movie, show, book, album, game, photo) | Synopsis, cast and crew ("Created by", "Directed by"), "Other versions", "Other videos", "Bonus features", "Also listed on", "Where to watch", "Watch later" / "Saved to Watch later", "Use default" / "Use the layout set in Settings" | all | Apple app | App/ItemPages.swift, App/MediaPages.swift | Partly: the server's page opens from a card (header with facts and synopsis, Play, a row of more); tried only on the made-up server. No cast, versions, extras or Watch later yet |
| Libraries and genres browsing | Server's pages; manage libraries (admin); Libraries tab with empty-state text pointing to the server's Settings | Desktop (server page) | Desktop app | shared/data/strings.en.json (librariesNone), shared/data/settingsmenu.json (libraries) | Not yet |
| Library browsing with cards | Library types: Music, Books, Podcasts, Games, Photos, Video; "Nothing listed"; "Nothing here yet" empty states with server prompts | all | Apple app | App/BrowseViews.swift, App/MusicPages.swift, App/ListeningViews.swift | Not yet |
| Library filters | Category, Type, Studio, Network, Listed on, Decade, Year, Age rating, Picture, Sound, Audio language, Subtitles, Edition, Tags; Score 9 to 6; Watched or not watched; each shows a limited number with "more" | all | Apple kit | WittyKit/Browse.swift | Not yet |
| Library layout | Shelves (categories, collections, studios, networks, Recently added, Highest rated, one row per category) or grid | all | Android app | WebLibrary.kt | Not yet |
| Library list and kinds | Libraries tab (TV) or Menu sheet (phone); icons per kind: movies, shows, music, books, audiobooks, podcasts, radio, photos, shorts, channels, music videos, videos, games, anime, collections | all | Android app | Shell.kt, TvTabs.kt, WebLook.kt, PhoneShell.kt | Not yet |
| Library not loading state | "This library wouldn't load"; "The server didn't answer. Try again in a moment."; "They may have been moved or renamed." | all | Apple app | App/MusicPages.swift | Not yet |
| Library opens as a games library, a music library, a photos page, or the server's generic library page | Games library, listening (music) library, Photos module, generic page | all | Apple app | apple/App/Shell.swift | Not yet |
| Library page filters | Filter chips: Category, Type, Studio, Network, Listed on, Decade, Year, Age rating, Picture (resolution), Sound (format), Audio language, Subtitles, Edition, Tags, Score (minimum rating), Watched, Words (search) | all | Android app | WebLibrary.kt | Not yet |
| Library sort | Shuffle; Recently added (newest first default); Title A to Z; Newest; Oldest; Highest rated; Best quality | all | Android app | WebLibrary.kt | Not yet |
| Library sort | Shuffle; Recently added; Title A to Z; Newest; Oldest; Highest rated; Best quality; direction turns round where it makes sense | all | Apple kit | WittyKit/Browse.swift | Not yet |
| Library tabs the person adds to Apple TV's top menu | Per-library tab | Apple TV | Apple app | apple/App/Shell.swift, apple/App/TvSets.swift | Not yet |
| Long lists load as you scroll | Pages of rows; more loaded as you reach the end | all | Apple kit | WittyKit/SDUI/SDUIPatch.swift, WittyKit/WittyClient.swift | Not yet |
| Music album sort | Newest first / By title (sort albums sheet) | all | Android app | WebMusic.kt | Not yet |
| Music album sorts | Title; Artist; Year (newest first); Recently added; Most played | all | Apple kit | WittyKit/MusicPagesLook.swift | Not yet |
| Music artist sorts | Name; Most albums (or Most books for audiobooks) | all | Apple kit | WittyKit/MusicPagesLook.swift | Not yet |
| Music library sorts and views | Sort albums; sort: By title, Newest first; genre filter "All genres"; Singles and EPs; artist, album, song tabs (Part: albums, artists, songs); "Unknown album" fallback | all | Apple app | App/MusicPages.swift, App/ListeningViews.swift | Not yet |
| Music library tabs | Home; Albums; Artists; Songs; Music videos (when a music video library exists); Playlists. Podcasts: Home and Podcasts. Audiobooks: Home, Books, Authors | all | Apple kit | WittyKit/MusicPagesLook.swift | Not yet |
| Music library views | Artists; Albums; All songs; Playlists; Liked songs; Most played; Recently added; Played lately; Newest; Year; Title; Name; Length; Date added; Most albums; Most books; Podcasts; Shows; Audiobooks; Books; Authors; Music videos (by artist) | all | Android app | MusicLook.kt, WebMusic.kt, MusicVideosLook.kt | Not yet |
| Pinned library in the menu | Libraries marked for the main menu appear in the menu; pinned library route | all | Android app | App.kt, PhoneShell.kt | Not yet |
| Saved views | Save current filters and sort as a named view; pin; open from Home or library | all | Apple kit | WittyKit/Browse.swift, WittyKit/WittyClient.swift | Not yet |
| Scan a library now (administrators) | Starts a rescan; progress "Scanning 12/40"; "?" until files counted | all | Apple kit | WittyKit/Browse.swift, WittyKit/WittyClient.swift | Not yet |
| Search box | Search with voice (system speech recogniser) | Android phone, Android tablet, Android TV | Android app | net/SduiScreen.kt (SearchBox), AndroidManifest.xml (queries) | Not yet |
| Show season and episode choice | Season picker; "Resume S1 · E2 from 12:34" resume label; season remembered | all | Apple app | App/ItemPages.swift | Not yet |
| Shuffle a library | Shuffle action | all | Android app | WebLibrary.kt | Not yet |
| Smart playlists and playlists | New playlist; "Make one, or a smart one"; "Smart playlist"; "Your playlists"; "Add to a playlist"; "Save the queue as a playlist"; playlist picker | all | Apple app | App/MusicPages.swift, App/MusicPlayerUI.swift | Not yet |
| Songs tab views and sorts | Liked, played, recent or added views; sorted by title, artist, album, year, date added or length; genre; matching words | all | Apple kit | WittyKit/MusicPagesLook.swift, WittyKit/WittyClient.swift | Not yet |
| Studio, network and service logos | Logo shown, or the name when none; white, dark or original logo chosen for the page's colour | all | Apple kit | WittyKit/LibraryLook.swift, WittyKit/Browse.swift | Not yet |
| Titles awaiting match check (administrators) | Count of titles waiting for an administrator to check their match | all | Apple kit | WittyKit/WittyClient.swift | Not yet |
| Titles count words | "35 titles", "1 episode" and other kind words | all | Apple kit | WittyKit/Browse.swift | Not yet |
| Track list with disc and track numbers | Disc N and Track N shown when applicable | all | Android app | net/SduiScreen.kt | Not yet |
| Watch later | Add or remove a title or show from Watch later; first use names the collection | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/TvMoreInfo.swift | Not yet |

### Layouts and views

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Brand mark and name | Name up to a limit; mark is text (1-2 characters) or logo (PNG or JPEG, 2 MB max, sized between min and max pixels) | all | Android app | net/BrandEditor.kt, net/BrandName.kt | Not yet |
| Brand marks | Server's own logo or mark on its screens; app mark on Connect screens; TV backdrop | all | Android app | Brand.kt, BrandArt.kt | Not yet |
| Browse grid vs list for game and music collections | Grid and list layouts for games and music shelves | all | Apple app | App/GamesViews.swift, App/MusicPages.swift | Not yet |
| Card and poster sizes in grids | Poster aspect 2:3 for video and books; square for audio; poster grid vs row | all | Apple app | App/BrowseViews.swift, App/PageKit.swift, App/ItemPages.swift | Not yet |
| Custom theme colours | Custom colours checked for contrast; warnings when text is hard to read | Android phone, Android tablet, Android TV | Android app | net/BrandEditor.kt, net/Themes.kt | Not yet |
| Dense or relaxed page density | Density per page (set in layout editor) | all | Apple app | App/LayoutEditor.swift | Not yet |
| Density | Compact; comfortable; spacious | all | Apple kit | WittyKit/InputRules.swift | Not yet |
| Edit layout | Scope: For everyone (administrators) or For me (this device); per section: show or hide (On / Off), pin to top (On / Off), card size (Small / Medium / Large); spacing (Compact / Comfortable / Spacious); Reset everything; Undo and Redo; move with arrows, drop, or cancel | all | Android app | LayoutEditorScreen.kt | Not yet |
| Edit layout | Opens the layout editor (native row, part app.layout-editor) when the server offers it | Desktop | Desktop app | shared/data/settingsmenu.json (editLayout), shared/data/strings.en.json (rowEditLayout) | Not yet |
| Finish (scene background, glass panels, glossy buttons, type set) | Scene layers from the look's finish; glass panels; glossy buttons; type set; off with reduced motion or when contrast is asked for | all | Android app | Finish.kt | Not yet |
| Grid or shelves on library pages | Shelves by default; Grid once a sort or filter is chosen; Title A to Z is the grid's default sort | all | Apple kit | WittyKit/Browse.swift | Not yet |
| Import a theme file | "Import a theme…" accepts a ZIP theme file; works with every look; "Theme added." | Desktop | Desktop app | shared/data/strings.en.json (themeImport, themeImported) | Not yet |
| Layout choice for this device | "As the server sets it" or the app's own look, chosen per device; "This server doesn't offer a choice of layouts" when none | Desktop | Desktop app | shared/data/settingsmenu.json (look), shared/data/strings.en.json (rowLayout, layoutFollow, layoutNotHere) | Not yet |
| Library drawer beside a rail entry: lists a library's views with a title count, close button | Opens when a rail entry has a drawer; "1 title" / "N titles" | iPad, Mac, Vision Pro | Apple app | apple/App/ShellFrame.swift | Not yet |
| Look (whole app UI layout) | Each look offered by the server, marked when chosen; administrator-required look shown as locked with who set it; layout thumbnails | all | Android app | LookScreens.kt, YouScreens.kt | Not yet |
| Look and first-run layout choice | First-run screens "Choose a layout" and "Choose colours"; "Use this"; each look is a layout of its own; "Follow the server" | Desktop | Desktop app | shared/data/strings.en.json (firstLookTitle, firstThemeTitle, lookServer) | Not yet |
| Menu style (app's main menu) | Bottom tabs (phone); sidebar; rail; rail drawer (pinned or opened); top menu bar (TV); TV side menu (TV); Keep menu open | all | Android app | ExperienceFrames.kt, PhoneShell.kt, TvTabs.kt, LayoutThumb.kt | Not yet |
| Menu style set by the server: bottom floating tab bar (default), top tabs, floating glass bar, cable bar, bevel bar, teletext-style coloured keys bar, crossbar (large icon over name), sidebar, rail, rail with drawer, headset ornament | Each is a navigation style chosen by the server's layout; the menu shows every place when not bottom tabs | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellFrame.swift, apple/App/ShellParts.swift | Not yet |
| Server name and colours (brand editor, administrator) | Name text; colour per letter or word; preset swatches; gradient swatches (Blue to green, Pink to yellow, etc.); gradient direction (left to right, right to left, down and right, up and right); theme preview; contrast check; rail mark | all | Android app | BrandEditorScreen.kt, BrandEditorParts.kt, Brand.kt, BrandText.kt | Not yet |
| Server name coloured in every frame | Custom colour and gradient kept on every screen and theme change | all | Android app | Brand.kt, BrandText.kt | Not yet |
| Settings menu layout | Groups and rows in the server's order; rows hidden by limits or missing features are left out; TV summaries per row | all | Apple kit | WittyKit/SettingsMenu.swift | Not yet |
| Show episode layout | Cards or list, per show, or the server's default; administrator sets it for everyone | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/Models.swift | Not yet |
| Side menu with brand lockup (or icon-only badge when collapsed), icons and labels, selected state, and a Keep-menu-open pin | Pin toggle ("Keep menu open"), remembered; can be hidden by server placement | iPad, Mac, Vision Pro | Apple app | apple/App/ShellFrame.swift | Not yet |
| Side menu, rail, bottom or top tabs, TV menus | Sidebar; rail with library drawer; bottom tabs; top tabs; TV top menu; TV side menu; menu breadth and how wide it opens | all | Apple kit | WittyKit/SDUI/SDUILayout.swift | Not yet |
| Theme | Automatic (follows device light or dark); the server's theme; each bundled theme; a theme you made; an imported theme file (any file picked) | all | Android app | YouScreens.kt, LookScreens.kt, Theme.kt | Not yet |
| Theme choice (per device) | Automatic (light or dark as the device is set), The server's choice, or a named theme: Witty, Aero Aurora, Aero Day, Aero Meadow, Aero Sunset, Cable blue, Cinema, High contrast, Evergreen, Light, Midnight, True black, Paper, Satellite, Teletext; Light and Dark | Desktop | Desktop app | shared/data/themes.json, shared/data/strings.en.json (themeAutomatic, themeServer), shared/data/settingsmenu.json (theme) | Not yet |
| Theme choice for the app | Theme chosen per account and device; custom theme; dark or light; Auto follows device dark mode | all | Android app | net/Themes.kt, net/LookRules.kt, net/SduiTheme.kt | Not yet |
| Theme maker | Name, scheme (dark or light), accent, tint, corner style (soft or round); outputs colour set and corner radius (10 or 18 px examples) | Desktop | Desktop app | shared/data/theme-maker-examples.json, shared/data/strings.en.json (themeMadeByYou) | Not yet |
| Title bar colours follow the server page | The app's title bar takes the page's background, text and border colours; checked against a strict colour pattern; default dark colours until a server says otherwise | Desktop | Desktop app | desktop/preload.js (report), desktop/main.js (theme), desktop/titlebar/titlebar.js (onTheme) | Not yet |
| Top tab bar entries show selected tab and open their page or entry, with teletext key colours | Chosen-tab marks: tinted pill, glass pill, flat accent band, bevelled key, coloured key, large icon | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellFrame.swift | Not yet |
| TV guide row height and preview size | Row height from shape, row size chosen by viewer; preview starts on left or right; preview width sizes | Apple TV | Apple kit | WittyKit/TvLook.swift | Not yet |
| TV highlight and background choices | Highlight and background as dark or light; Now-playing highlight: highlight, last or off | Apple TV | Apple kit | WittyKit/TvLook.swift | Not yet |
| TV theme for the guide | Modern (follows app), Classic, Satellite, Teletext, Newspaper, Big picture, Outline, Compact, Custom; Custom: layout, type and colours chosen | Apple TV | Apple kit | WittyKit/TvLook.swift | Not yet |
| Views and filters on Home page | Layouts drawn by the page's card sizes and density | all | Android app | net/SduiScreen.kt, net/SduiPage.kt | Not yet |

### Item pages

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Administrator tools on title page | Edit, Match, Refresh, Disc settings, Artwork; in a more menu on phone | all | Apple kit | WittyKit/TitlePage.swift | Not yet |
| Artwork and animated artwork (canvas) | Artwork picker; animated artwork loop on title pages; turned off with reduced motion or on constrained devices | all | Android app | WebTitle.kt, CanvasLoop.kt, TitleAdmin.kt | Not yet |
| Bonus features and other versions | Bonus features list; Other versions chips; Also listed on | all | Android app | WebTitle.kt, DiscWhy.kt | Not yet |
| Cast, crew and credits | Cast and crew by department; Show all cast; Show all credits; creators and directors lines; studios | all | Android app | SduiParts.kt, WebTitle.kt | Not yet |
| Cast, crew and guests | Cast; guests; crew by department; person pages only for people in the library | all | Apple kit | WittyKit/TvMoreInfo.swift | Not yet |
| Crumb trail | Library name, or show, season and episode number | all | Apple kit | WittyKit/TitlePage.swift | Not yet |
| Disc (Blu-ray style) menus and titles | Feature Presentation; Bonus Features; Disc Menus; "All 12 titles on the disc" count; "Name scenes & extras" with editable names; "Play title" per title; "Preview not available" | iPhone, iPad, Mac, Vision Pro | Apple app | App/DiscSections.swift, App/DiscWhy.swift | Not yet |
| Disc and copies | Copy chooser for alternative versions (e.g. "Another copy", quality, codec, size; "In your library" marker); Disc title and playlist choice with confidence (High, Medium, Low) | all | Android app | net/MediaExtras.kt, net/DiscRanking.kt | Not yet |
| Disc choice for the film (administrators) | Choose which title is the film for everyone; clear to the engine's pick; ask the ranking again; ask a second disc reader (Blu-ray, when enabled) | all | Apple kit | WittyKit/DiscRanking.swift, WittyKit/WittyClient.swift | Not yet |
| Disc page | Disc menu; Disc settings; Main menu; Disc 2 and further discs; Insert disc; Continue the disc; disc formats labelled Blu-ray or DVD | all | Android app | TitleLook.kt, HomeLook.kt, WebPages.kt | Not yet |
| Disc page | Feature with scenes (two per row on phone), bonus features, disc menus, table of all titles, Insert disc with tray effect option, default main menu first or film | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/DiscRanking.swift | Not yet |
| Disc titles and scene names (administrators) | Name each title and scene; saved for everyone | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Not yet |
| Encrypted disc | Says it cannot play; copy protection is not bypassed | all | Apple kit | WittyKit/TitlePage.swift | Not yet |
| Extras and bonus features | Featurette, Behind the scenes, or Extra; bonus list | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Not yet |
| Facts table | Runtime; file and codec names; languages; subtitles; size; the full set on wider screens | all | Apple kit | WittyKit/TitlePage.swift | Not yet |
| Film, episode, disc and show pages | Words, facts, and rows (Play, Resume, Play from start, Watch later, Mark watched, Mark unwatched, Save to, Play on, Watch party, Artwork, Refresh, Edit); extra rows behind the more menu | all | Android app | TitleLook.kt, WebTitle.kt, WebPages.kt, SduiParts.kt | Not yet |
| Find intros and credits (administrator) | Find intros and credits on a show by comparing episodes; Finding intros and credits state | all | Android app | TitleAdmin.kt, ExtrasJobs.kt | Not yet |
| Hero with backdrop fade | Hero image with fade mask | all | Apple app | App/HeroFadeMask.swift, App/ItemPages.swift | Not yet |
| Item details, cast and related | Server's pages (not in desktop code) | Desktop (server page) | Desktop app | desktop/main.js (showServer) | Not yet |
| Item page main button | Play; Resume from a time or Start over; Resume named with season and episode; Read; Listen | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/HomeLook.swift | Partly: whatever buttons the server's header sends, Play included, work; only Play is tried |
| Layout and feature notes on item pages | "Nothing plays from these services." notice | all | Apple app | App/ItemPages.swift | Not yet |
| Make a canvas (administrator) | Make a canvas or Make a new canvas from a film or episode; Making a canvas state; needs a server with encoding support | all | Android app | TitleAdmin.kt, ExtrasJobs.kt | Not yet |
| Mark as watched or unwatched; watch later; like | Watched set or cleared from the item; Watch later add; liking songs | all | Apple kit | WittyKit/SDUI/SDUIClient.swift, WittyKit/WittyClient.swift | Not yet |
| Mark streaming services and rent or buy | Services: Stream, Free, Free with adverts, Rent, Buy | all | Android app | net/MediaExtras.kt | Not yet |
| Media extras: canvas moving picture, intros and credits | "Moving picture" canvas loop behind title page (make one from the video, play canvases, remove canvas); "Find intros and credits"; "Skip buttons"; "Intros and credits" | iPhone, iPad, Mac, Apple TV (not Vision Pro) | Apple app | App/MediaCanvas.swift, App/MediaPages.swift | Not yet |
| Media extras: skip points and background loops | Skip points for videos; looping video behind a title; notes about background tasks (Waiting its turn, Paused, Working…, failed with fix) | all | Android app | net/MediaExtras.kt, net/TaskFollow.kt | Not yet |
| Other versions button | Director's cut or other version with resolution; opens that version | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Not yet |
| Play on another device from a title | Play on... row opens the remote device chooser for that title | all | Android app | RemoteScreens.kt, App.kt | Not yet |
| Play, resume and start over | Play; Resume (where progress exists); Play from start / Start over | all | Android app | WebPages.kt, TitleLook.kt | Not yet |
| Play, resume, and start over | "Play", "Start over" on Listening; resume position; "Play feature" on discs | all | Apple app | App/ItemPages.swift, App/ListeningViews.swift, App/DiscSections.swift | Not yet |
| Save to a collection | Pick collection the item is in; add to a collection | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/TitlePage.swift | Not yet |
| Scene pictures | Picture of a title or scene; retried twice, then "Preview not available" | all | Apple kit | WittyKit/TitlePage.swift | Not yet |
| Server task progress card | Asking your server; Working; Still being made; Started, carries on on the server; Stop where the server allows; Done; lost contact message | all | Android app | ExtrasJobs.kt | Not yet |
| Show page seasons and episodes | Season chosen; opens at the season of the next episode; "Other videos" for episodes without a season; Play or Resume S and E | all | Apple kit | WittyKit/TitlePage.swift | Not yet |
| Show page: seasons and episodes | Season list; episode list; Specials; Next episode button; episode artwork landscape cards | all | Android app | WebTitle.kt, WebPages.kt, SduiEpisodeView.kt | Not yet |
| Start a watch party from a title | Watch party row (films and episodes) | all | Android app | PartyScreens.kt | Not yet |
| Technical details shown on title | Video codec names (H.264, HEVC, AV1, VP8, VP9, MPEG-1/2/4, VC-1, ProRes); audio and subtitle language names; source and file details | all | Android app | TitleLook.kt | Not yet |
| Title and detail page | Cast and crew; Also on (streaming services); trailers; "Open item page"; "Open the film" / "Open the show"; "Watch now"; "Record"; "Remind me" / "Remove reminder"; "Watch from the start" | all | Android app | net/TitlePage.kt, net/MoreInfo.kt, net/MediaExtras.kt, tv/TvMoreInfo.kt | Not yet |
| Title extras (editions, tags, studios, other versions, bonus features) | Sheet with more/save; "More about …"; "Other versions" | all | Apple app | App/ItemPages.swift | Not yet |
| Title logo | Logo shown in place of the name when the title has one | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Not yet |
| Title not found or not allowed | "This title isn't available"; "This title couldn't be loaded" with Try again and Back to library | all | Android app | WebPages.kt | Not yet |
| Trailers | Trailer list from the server; opens trailer item | all | Apple kit | WittyKit/TvMoreInfo.swift, WittyKit/TitlePage.swift | Not yet |
| Where the details came from | Credit line under synopsis; legal notice on streaming listings | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/TitlePage.swift | Not yet |
| Where to watch | Copies, other versions and streaming services offered in the server's region; Hide the code; See every offer (opens browser on phone and tablet; TV shows a code); services shown as facts, not playable | all | Android app | WhereToWatch.kt | Not yet |
| Where to watch | Groups: included with subscription, free, free with adverts, rent, buy; provider logos; offers for the region; rows left out when no key or nothing known | all | Apple kit | WittyKit/MediaExtras.swift | Not yet |
| Why this disc title was picked | "Why this title"; "How the engine decided"; "Make it the film"; "Another … to play as the film"; "Other versions" | all | Apple app | App/DiscWhy.swift | Not yet |
| Why this title (disc) | Shows what Play plays and why, and how sure the engine is; candidate versions as rows; Rank again; Ranked again; administrators can make another candidate the film | Android phone, Android tablet (TV shows the server's own disc page) | Android app | DiscWhy.kt | Not yet |

### Search

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Empty-state guidance and result messages: "Find anything on this server", "No results", "The search didn't work" with the reason, and a legal notice on results | Messages only | all | Apple app | apple/App/ShellParts.swift | Not yet |
| Find a channel by number or name | Typed number or name; subchannels by dot or dash; number not in current set offers all channels | Apple TV, iPhone, iPad (channel picker) | Apple kit | WittyKit/ChannelSets.swift | Not yet |
| Find a song, video, artist, author in a library | "Find a song…", "Find a video or an artist…", "Find an artist…", "Find an author…", "Nobody by that name here" empty result | all | Apple app | App/MusicPages.swift | Not yet |
| Find lyrics online and "Other versions" lyrics | "Search for lyrics", "Find"; "Nothing found. Try fewer words." ; "Other versions" tab; "Lyrics saved" | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPanels.swift, App/LyricsModel.swift | Not yet |
| Search covers movies, shows, episodes, music, books and games | Search across all libraries | all | Apple app | apple/App/ShellParts.swift | Not yet |
| Search filters | Words (text search) combined with the library filters (Category, Type, Year, etc.) | all | Android app | WebLibrary.kt | Not yet |
| Search for other versions of lyrics online | Lists found words; timed or words-only, and how different | all | Apple kit | WittyKit/SoundLook.swift, WittyKit/WittyClient.swift | Not yet |
| Search on Apple TV: field "Titles, shows and songs" that searches as you type | Keyboard on Apple TV; Try again button on error | Apple TV | Apple app | apple/App/ShellParts.swift | Not yet |
| Search page | Search box; server-drawn search page; Search by voice button where the server page offers it; Search tab (phone bottom bar, TV bar, and menu) | all | Android app | App.kt, SduiParts.kt, PhoneShell.kt, TvTabs.kt | Not yet |
| Search results grouped by library type on Apple TV | Groups by media type (from the library list); poster grid | Apple TV | Apple app | apple/App/ShellParts.swift, apple/App/TvStores.swift | Not yet |
| Search results split into "Shows" grid and "Everything else" grid | Poster grid; a heading only when there are shows | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellParts.swift | Not yet |
| Search screen with a text box (searches on Return/Search press, as the website's) | Phone/tablet/Vision Pro: prompt "Search your libraries…", clear button, keyboard search submit, no autocapitalisation | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellParts.swift | Not yet |
| Search songs and music videos by words | Matching words on Songs tab and music videos | all | Apple kit | WittyKit/MusicPagesLook.swift, WittyKit/MusicVideos.swift | Not yet |
| Search tab | Server's Search tab in the bottom tabs | Desktop (server page) | Desktop app | shared/data/strings.en.json (searchTab) | Not yet |
| Search the library | Results grouped as Films, Shows, Discs, Videos, Music, Audiobooks, Podcasts, Books, Games, Photos, Radio; anything else under Everything else | all | Apple kit | WittyKit/Browse.swift, WittyKit/WittyClient.swift | Not yet |
| Search upcoming programmes | Finds programmes coming up that match words | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/GuideRules.swift | Not yet |

### Playback (video)

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| "How this is playing" info dialog: source file, picture, sound, subtitles, server work (nothing, very little, a lot), streaming, and reasons the video is not played directly | Read-only facts | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| "How this is playing" info panel | Shows the server's explanation of the stream (summary and lines) | all | Android app | player/PlayerScreen.kt | Not yet |
| "How this is playing" panel: decision shown as Direct play, Rewrapped or Transcoding, with show/episode and year | Subtitle line under title | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| "More" menu | Watch party (movie only, when server allows it), "Play on…" (send to another screen), "Show in 2D / Show as stored" (3D only), "Stop and leave" | all | Android app | player/PlayerScreen.kt | Not yet |
| 3D film view toggle | "Show in 2D" / "Show as stored" (only when the film is 3D) | all | Android app | player/PlayerScreen.kt | Not yet |
| 3D picture shown as 2D | Side-by-side or top-bottom stored pictures; option to show one eye | all | Apple kit | WittyKit/Models.swift | Not yet |
| 3D video | Off; Side by side; Over-under; shown as 2D one eye or red/cyan anaglyph | all | Android app | VideoPlayer.kt | Not yet |
| Audio track choice | Audio and language sheet; list in order: your language, picked lately, other tracks; search box when there are many; speaker count shown on sound tracks | all | Android app | VideoPlayer.kt, WebTitle.kt | Not yet |
| Audio track choice | Menu "Audio & language" lists every sound track, the language's own track first, recently picked tracks next, then the rest; names show language, channel layout (Mono, Stereo, 5.1 style), and "Track N" when unlabelled; One track still shows its language | all | Android app | player/PlayerScreen.kt, player/TrackWords.kt, net/TrackOrder.kt, net/TrackLabels.kt | Not yet |
| Audio track choice: ordered by device language and recently used; one track still shows language and speaker count | Track list (Apple TV "Audio" menu; phone "Audio" menu, "Sound track") | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Automatic quality drop when the server can't keep up | Server converts slower than playback speed: lowers the picture size (1080p, 720p, 540p, 360p ladder), or caps the speed; said in words on screen for a few seconds | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt, net/LiveAuto.kt | Not yet |
| Automatic retry and network recovery | Several retries with growing wait; "Try again" and "Back" buttons when out of tries; retries as soon as the network comes back; messages for forbidden, busy, server error, lost contact, can't play here | all | Android app | player/PlaybackRules.kt, player/PlayerScreen.kt, player/VideoSession.kt | Not yet |
| Back and forward 10 seconds buttons | Back 10 seconds; Forward 10 seconds | all | Android app | VideoPlayer.kt | Not yet |
| Chapters and scenes panel | Current chapter; scene picture taken a quarter in; scene names "Scene N" when unnamed | all | Apple kit | WittyKit/PlayerLook.swift, WittyKit/Models.swift | Not yet |
| Choose subtitle and sound tracks | Languages named (not "Unknown"); forced, hearing-impaired (SDH) and commentary marks; subtitles off first; device languages first, then recently picked; subtitle format names | all | Apple kit | WittyKit/Models.swift, WittyKit/PlayerLook.swift, WittyKit/TrackOrder.swift | Not yet |
| Compact strip remote for video (horizontal scrolling keys: Top menu, Menu, Return, arrows, OK, Audio, Subtitle, Angle, Stop); wide variant also has number keys | Wide or narrow layout | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerRemote.swift | Not yet |
| Connection problem messages: retries automatically when the network returns; "This stopped playing, and starting it again didn't work"; Try again and Back on error screen | Try again, Back | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Control auto-hide | Hide controls after 2 s / 3.5 s / 6 s / Never; controls show on any touch and on pause | all | Android app | VideoPlayer.kt | Not yet |
| Controller shortcuts | Left shoulder rewinds 10 s, right shoulder fast-forwards 10 s, X or Square or Y play/pause, A or Cross confirm, B or Circle back | Desktop, Desktop (TV mode) | Desktop app | shared/data/input-map.json, desktop/titlebar/tvmenu.js | Not yet |
| Controls hide after a time | Hide after seconds of play; never | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Disc feature and bonus-feature playback choice | "Play feature", "Play title", "Play" per title | iPhone, iPad, Mac, Vision Pro | Apple app | App/DiscSections.swift | Not yet |
| Dynamic range / loudness levelling for music | Off, "Each song the same", "Keep each album's balance" | all | Android app | player/SoundRules.kt | Not yet |
| Floating on-screen remote over the video (phone/tablet): stop and close, Top menu, Menu, Return, D-pad with Enter, Angle (video version), Audio & language, Subtitles, previous and next chapter, rewind 10 s, forward 30 s, stop, play, pause, number keys 0–9 | Drag to move; corner handle to resize (60%–160%); double-tap a handle to reset size; show or hide see-through (3 levels); fainter when controls hidden | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerRemote.swift | Not yet |
| Full screen | Full screen and Leave full screen buttons; double-tap centre | Android phone, Android tablet | Android app | VideoPlayer.kt | Not yet |
| Full-screen film player with on-screen controls that hide after 5 s | Controls show on OK, tap or Up/Down; hide again after 5 s while playing; Back steps down one level (menu, then controls, then leave) | Android phone, Android tablet, Android TV | Android app | player/PlayerScreen.kt | Not yet |
| Full-screen picture-in-picture | Going Home or to another app shrinks a playing film into a small window (phones and tablets, not TV) | Android phone, Android tablet | Android app | MainActivity.kt, ui/Pip.kt (referenced) | Not yet |
| Hardware keyboard shortcuts: Space or K play/pause; Left/Right 10 s; Page Up/Down 60 s; Home/End; Up/Down volume; M mute; I info; Shift+, and Shift+. slower/faster; F fullscreen (iOS); R remote toggle; Shift+/ shortcut list; Escape closes panel or minimises | Shortcut dialog lists all | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Info dialog "How this is playing" with technical facts about the stream | Read-only | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Keep playing in the background | Video or audio keeps playing with the window hidden, minimised or covered: the page is not throttled and the system is kept from suspending the app; stays on for 30 s after playback stops; the server page can switch it off ("Keep playing when this tab is in the background") so the page pauses like a browser tab | Desktop | Desktop app | desktop/playback.js, desktop/preload.js (background-play), desktop/main.js (awake) | Not yet |
| Keep screen awake while playing | Screen stays on while picture plays (here or in mini player) | all | Android app | VideoPlayer.kt | Not yet |
| Keep screen on while playing; hide system bars | Screen stays on while picture plays; bars hidden during a film and shown when leaving | Android phone, Android tablet | Android app | player/PlayerScreen.kt | Not yet |
| Keyboard shortcuts | Space or K play/pause; arrows back/forward 10 s; Page Up/Down a minute; Home/End; up/down volume; M mute; I details; < and > speed; F fullscreen; R remote; Esc; ? list | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Keyboard shortcuts for playback | Space play/pause, J seek back 10 s, L seek forward 10 s, Rewind and Fast forward on remotes, arrow keys (up or down shows controls; left or right seeks while hidden) | Desktop, Desktop (TV mode) | Desktop app | shared/data/input-map.json, desktop/preload.js | Not yet |
| Keyboard shortcuts sheet | Space or K play and pause; Left and Right back or forward 10 s; Up and Down volume; F full screen; M mute; R remote; I how this is playing; < and > slower or faster; ? this list; Esc mini player | Android tablet and phone with a keyboard | Android app | VideoPlayer.kt | Not yet |
| Mini player | Mini player button shrinks the film to a small window inside the app (picture only); Esc key on keyboard | Android phone, Android tablet | Android app | VideoPlayer.kt | Not yet |
| Mini player dock while a video is minimised: picture, title and episode, tap to reopen, play/pause, full player, stop | Dock sits above tabs | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift, apple/App/Shell.swift | Not yet |
| Minimise video into a mini player dock and keep playing; Back from the player | — | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Next episode and up-next | Next episode button (in a watch party it moves everyone); Watch next / You might also like panel with Play | all | Android app | VideoPlayer.kt | Not yet |
| Next episode button | Offered in the last 30 seconds or at credits that run to the end | all | Apple kit | WittyKit/MediaSkips.swift, WittyKit/PlaybackRules.swift | Not yet |
| Next episode with countdown | "Next episode" button in bar when next item exists; watch-next shown 30 s before end; auto countdown of 8 s then plays next; "Play now" or "Cancel" (Cancel leaves the player) | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt | Not yet |
| Next episode: offered in the last 30 seconds; countdown of 8 seconds to the next episode with Play now and Cancel; the end of an episode with nothing next stays on screen | Play now, Cancel, Next episode | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Next-episode card in the last 30 seconds or at the end: next episode, or a recommended title when none; Play and dismiss; countdown | Shown when a next item exists or recommended | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| On-screen remote | Show or hide; floating or in a strip above the seek bar; keys rewind 10 s, previous minute, forward 30 s, next minute, play, pause, stop, menus and digits only for discs; transparency steps; size | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Pace notice when the server converts slower than playback | Text note for a few seconds | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Pause on leaving and on phone call | Playback pauses when app stops or a call comes in; position saved | all | Android app | player/PlayerScreen.kt | Not yet |
| Phone opens videos in landscape and returns to portrait at the end or on close (not for tall videos or on iPad); Rotate to landscape/portrait button; Fullscreen button on iPad | Rotate or fullscreen toggle | iPhone, iPad | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Phone/tablet video player: tap to show or hide controls; double tap left or right third to go back or on 10 seconds; close panels with a tap | Controls auto-hide after a chosen time while playing (never while paused or a panel is open) | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Picture fit | Fit (contain) or Fill screen (cover) | all | Android app | VideoPlayer.kt | Not yet |
| Picture fit or fill | Fit whole picture; fill to zoom the screen | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Picture in picture | Full-screen film keeps playing in a small window when the person goes Home or to another app; closing it stops with place kept; tapping returns to the player | Android phone, Android tablet (not TV, not from mini player) | Android app | Pip.kt, VideoPlayer.kt | Not yet |
| Picture in picture and calls | Video keeps playing in picture in picture; after a call or alarm plays on only if it was playing and the app is on screen | iPhone, iPad, Mac | Apple kit | WittyKit/PlayerTouch.swift | Not yet |
| Picture-in-picture on phone/tablet; allowed to start automatically from inline | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Play / pause, seek back and forward | Seek step 10 s on buttons; Left/Right or Rewind/Fast-forward keys seek (step grows with key repeat); draggable and tappable seek bar; seek bar is a slider for screen readers | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt | Not yet |
| Play a video in the app's player | Resume or start over; plays from the server's chosen place; progress saved after the first few seconds | all | Apple kit | WittyKit/PlaybackRules.swift, WittyKit/Models.swift | Partly: play, pause, ±10 s |
| Play/Pause, speed button (speed panel), quality button (quality panel when more than one), Scenes, Audio & language, Subtitles, on-screen remote toggle, Viewing settings (gear), keyboard shortcuts (?), Info ("How this is playing"), Mini player, Next episode, Back (keeps playing in mini player) | Buttons shown per stream; Remote label only when wide | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Playback failure and retry | Retries a failing stream a limited number of times; plain-word messages; token and connection recovery | all | Apple kit | WittyKit/PlaybackRules.swift, WittyKit/Problem.swift | Not yet |
| Playback pauses when the app goes to the background unless in picture-in-picture; sound stops for other audio playing; phone-call interruption resumes only if it was playing | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Playback problem note | Connection note shown over the picture | all | Android app | VideoPlayer.kt | Not yet |
| Playback speed | 0.5, 0.75, 1 (Normal), 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10, 12, 16 (only up to the server's maximum); "may be muted" warning above 4x | all | Android app | VideoPlayer.kt | Not yet |
| Playback speed | 0.5x to 16x in steps (0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10, 12, 16), limited by server maximum; speeds above 4x marked "May be muted"; "Normal" at 1x; sound passed to a TV or receiver is decoded when speed is not 1x | all | Android app | player/PlayerScreen.kt, player/VideoFetch.kt | Not yet |
| Playback speed | 0.5, 0.75, normal, 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10, 12, 16; list up to server's maximum speed (4 when unset) | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Playback speed: speeds offered up to the server's maximum; faster/slower without pitch change; speed kept when the stream is replaced; note when a fast speed may be muted | Speed list (menu on Apple TV "Speed"; phone player speed control); fast speeds load further ahead | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Player error screen with message and Try again / back | — | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Player stays up after the end when there is nothing next, offering to watch something else | — | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Pointer lock for the player | Allowed only for the server's own address, so the player can lock the mouse to the video | Desktop | Desktop app | desktop/moonlight.js (permissionAllowed), desktop/main.js (setPermissionRequestHandler) | Not yet |
| Quality menu | Auto; Original (with source height); each size the server offers, with the one in use marked | all | Android app | VideoPlayer.kt | Not yet |
| Quality menu | Auto (server picks), Original (file as stored, with its height), then each size the server offers with its bitrate (Mbit/s or kbit/s); chosen size is reloaded from the same place | all | Android app | player/PlayerScreen.kt, net/Models.kt (QualityMenu) | Not yet |
| Quality menu | Auto; Original; sizes at or below the picture's own (for example 720p) within profile limits; current choice marked | all | Apple kit | WittyKit/Models.swift | Not yet |
| Quality menu: Auto, Original, or a chosen size; choosing re-requests the stream at the same place; automatic step-down to a smaller size when the server cannot keep up, with a note; or slower speed to keep up | Auto / Original / size list (Apple TV "Quality" menu) | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Remote keys for playback | Play/Pause (also X button and Space), Play, Pause, Rewind, Fast-forward, Next episode (media Next), Captions key opens Subtitles, Back/B/Escape steps back, Left/Right seek or move, Up/Down show controls, OK/A shows controls or skips intro | Android TV, Android phone (keyboard and controllers) | Android app | player/PlayerScreen.kt, shared input map | Not yet |
| Resume where left off | Progress saved every 10 s; resume offered only for items at least 60 seconds in | Desktop (server page) | Desktop app | shared/data/input-map.json (progressSaveSeconds, resumeMinimumSeconds) | Not yet |
| Resume where left off and start over | Resumes from saved place; "Start over" from the start (player opened with start-over flag); place saved on pause, on stop and about once a minute; not saved before a short initial span | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt | Not yet |
| Resume where you stopped; "start over" option when opening from a start-over action | Resume point saved every second while playing; start over on first start | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Rotation | Turns to landscape for video and back at end or on close (follows phone rotation); Rotate to portrait / Rotate to landscape button per video; not for tall video | Android phone, Android tablet | Android app | VideoPlayer.kt, WatchOrientation.kt | Not yet |
| Scenes (chapter grid) | Grid of scene pictures (4 across), each with number, name and start time; playing scene marked; film pauses while open; OK plays from that scene | all | Android app | player/PlayerScreen.kt (ScenesGrid), player/SceneRules.kt | Not yet |
| Scenes (chapters) | Scenes sheet with a picture for each scene; chapter marks on seek bar on or off; film waits while scenes are open (not in a watch party) | all | Android app | VideoPlayer.kt | Not yet |
| Scenes grid (chapters with pictures and times, "Playing now" marker, current scene focused); the film waits while choosing | Apple TV only (chapters shown only when more than one) | Apple TV | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Scenes panel: scene pictures with start time, "Now playing" marker, scene number and name; picks a scene; film pauses while open and resumes on close | Two-column grid | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Screen-time stop | Playback stops with place kept when screen time runs out; can start again after | all | Android app | ScreenTimeOverlay.kt | Not yet |
| Seek bar | Tap to jump (no drag); loaded and played parts shown; scene marks on the bar; seek bar on or off | Android phone, Android tablet | Android app | VideoPlayer.kt | Not yet |
| Seek bar drag with chapter ticks and buffered progress; VoiceOver adjusts by 10 seconds | — | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Seek bar options | Show seek bar; show chapter marks | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Seek bar with elapsed/total time, chapter tick marks (optional), and scene name next to time when chapters exist | Seek bar on/off and chapter marks on/off in viewing settings | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Seek to a point in the film; seeking past what has loaded reopens the stream at that point | — | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Server's own player inside a page: the app's bars step aside and background music stops while it plays | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Not yet |
| Server's own web player page | Server pages that play media open in the app's web view (kept to the signed-in server); game controllers reach the page; a file the page offers for saving goes to the system download manager | all | Android app | WebPlayer.kt | Not yet |
| Skip by itself (intros, recaps, credits, adverts, previews) | Per-device setting on this app's "Playing on this device" row: Intros, Recaps, Credits, Adverts, Previews, Other parts someone named, What the video's own file says to skip; credits that run to the end go on to the next episode; a Skip button is shown either way | Desktop | Desktop app | shared/data/settingsmenu.json (playingHere), shared/data/strings.en.json (skipIntros, skipCredits, skipFileAuto) | Not yet |
| Skip intro button (appears inside the intro, skips to its end) | Button "Skip intro" | iPhone, iPad, Vision Pro, Mac, Apple TV (contextual action) | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Skip intro, recap, adverts and credits | Skip button ("Skip intro" and the matching label) while the stretch plays; "Skipped the intro." announcement; automatic skip setting per part (intro, recap, adverts, credits) | all | Android app | SkipOverlay.kt, VideoPlayer.kt, YouPlaying.kt | Not yet |
| Skip intro, recap, adverts and credits | Skip intro button (from skip markers, playback intro, or on-device rules); skip credits; "Skip intro, recap and credits when the server has found them."; skip markers list; "What the video's own file says to skip"; "Skip markers" setting; skip by itself for chosen parts on this device; "I'm seeking" suppresses skip | iPhone, iPad, Mac, Apple TV, Vision Pro (button drawn per platform in MediaSkips.swift, tvOS and iOS branches) | Apple app | App/MediaSkips.swift, App/MediaPages.swift | Not yet |
| Skip intro, recap, adverts, credits and other marked parts | Button appears over the picture ("Skip intro", "Skip recap", "Skip adverts", "Skip credits", "Skip preview", "Skip dream sequence" or a named part); Up/OK activates it; a notice says what was skipped; each kind has its own automatic-skip setting (Recaps, Intros, Adverts, Other parts someone named, Previews, Credits, plus file-level auto) | all | Android app | player/SkipRules.kt, player/SkipTracker.kt, player/ExtrasPrefs.kt, player/PlayerScreen.kt | Not yet |
| Skip intro, recap, adverts, credits, previews and named parts | Button to skip each kind; kinds in a fixed order; auto-skip per kind; scene after credits gets no button; Undo after automatic skip; skip only when the film plays into the part, not after a seek | all | Apple kit | WittyKit/MediaSkips.swift | Not yet |
| Skip intro/credits buttons over the picture (Skip Intro style) | Shown when markers exist | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Skip recap, intro, adverts and credits automatically or by button (skip driver, enabled only when the feature is on) | Skip actions shown as contextual menu on Apple TV | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Skip settings per kind | Intro, recap, credits, adverts, previews, custom parts, follow file's own choice | all | Apple kit | WittyKit/MediaSkips.swift | Not yet |
| Sound effects on media side | Audio attributes set for movie playback; other apps quiet during film; pulling out headphones pauses | all | Android app | player/PlayerScreen.kt | Not yet |
| Sound shaping: equaliser presets | Presets: More bass, More treble, Clear voices, Classical, Quiet room, Speech; plus Flat/custom bands (10 bands); decibel readout | all | Android app | player/SoundRules.kt, player/SoundShaper.kt | Not yet |
| Speed panel (speed list, current marked, note "may be muted" above 4x) and Quality panel (rows with details) | Speed list from server maximum; quality rows | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Start, resume and start over | Play; Resume; Play from start; Start over; Back closes the player with its place kept | all | Android app | VideoPlayer.kt, App.kt | Not yet |
| Stopped by screen time | Playing stops when time runs out; message with time it starts again; feature-off message | all | Apple kit | WittyKit/Household.swift | Not yet |
| Stream conversion keeps up | Lowers size, then speed, then tells the viewer when the server cannot keep up | all | Apple kit | WittyKit/PaceRules (WittyKit/Models.swift) | Not yet |
| Stream stalls for 30 seconds are retried; the time-up screen closes the player when screen time runs out | Automatic | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Streaming choice (device setting): saved per device, can measure connection speed to choose the stream | Streaming choice list (from the streaming gear) | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Streaming mode | Server's choice (auto); Standard; Robust | all | Android app | VideoPlayer.kt | Not yet |
| Streaming mode | Server's choice; Standard; Robust (favours smooth playback on a poor link); device may time its connection first | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Subtitle choice | Off, then each subtitle track in order (your language, picked lately, others); search box when many; styled subtitle tracks drawn in the picture | all | Android app | VideoPlayer.kt | Not yet |
| Subtitle choice | Menu "Subtitles": Off, then each subtitle track ordered as audio; names show language, Forced, Commentary, kind (Styled text, Pictures, Text); burned-in subtitles handled by the server | all | Android app | player/PlayerScreen.kt, player/TrackWords.kt | Not yet |
| Subtitle choice: Off or any track, ordered by language and recent use | Off and track list (Apple TV "Subtitles" menu; phone "Subtitles" menu) | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Subtitle size | S / M / L / XL | all | Android app | VideoPlayer.kt | Not yet |
| Subtitle text size | Small / Medium / Large / Extra large (0.8x, 1.0x, 1.25x, 1.5x); menu stays open after change | all | Android app | player/ViewPrefs.kt, player/PlayerScreen.kt | Not yet |
| System Now Playing info: title, show and episode label, overview and poster art on lock screen, Control Center and Apple TV info panel | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Tap and double-tap gestures | Tap picture to show or hide controls; double-tap left or right side jumps back or forward 10 seconds; double-tap centre toggles full screen | Android phone, Android tablet | Android app | VideoPlayer.kt | Not yet |
| Touch gestures on the picture | Tap shows or hides controls; quick second tap on left or right third goes back or on 10 seconds; play button alone pauses | iPhone, iPad | Apple kit | WittyKit/PlayerTouch.swift | Not yet |
| Track matching on load | Server's language picked when the player's tracks match; wrong language is not guessed | all | Apple kit | WittyKit/PlaybackRules.swift | Not yet |
| Track picker (audio and subtitles) as a grid of tiles with the active one ticked; Subtitles include Off | Two-column tiles | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Video dims or pauses on TV display: TV matches the film's frame rate and dynamic range (HDR10, HLG, Dolby Vision where supported) | Automatic | Apple TV | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Video fullscreen | HTML fullscreen takes the whole window (title bar hidden); window full screen also hides the bar | Desktop | Desktop app | desktop/main.js (enter-html-full-screen, layout) | Not yet |
| Video player controls | Playback speed choices (limited by server max speed); skip back and forward; subtitles; audio track; picture controls | iPhone, iPad, Mac, Apple TV | Apple app | App/ItemPages.swift, App/MediaCanvas.swift (player UI in PlayerScreen.swift and VideoPlayerUI.swift, not in this sweep) | Not yet |
| Video quality choice | Row "Video quality" in the server's settings (quality page) | Desktop (server page) | Desktop app | shared/data/settingsmenu.json (quality) | Not yet |
| Viewing information | "How this is playing" panel: Direct play, Rewrapped, Transcoding, bit rate | all | Android app | VideoPlayer.kt | Not yet |
| Viewing settings | Apply to This video or Everything; Seek bar; Chapter marks; Remote on or off; Remote style Floating or In control bar; Hide controls after (see above); Subtitle size; Picture Fit or Fill screen; 3D video Off, Side by side, Over-under; show 3D as 2D (one eye) or Red/cyan glasses; Streaming mode | all | Android app | VideoPlayer.kt | Not yet |
| Viewing settings panel: apply to this video or everything; seek bar on/off; chapter marks on/off; remote on/off; remote style Floating or In control bar; hide controls after a chosen delay; picture Fit or Fill screen; streaming mode for the device; skip settings | Per-title or global scope, saved on this device | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Viewing settings per title (or global): picture fill or fit, controls hide delay, seek bar, chapter marks, on-screen remote style (floating or strip) | Stored per title or global scope | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Volume and mute | Mute / Sound on button | all | Android app | VideoPlayer.kt | Not yet |
| Watch next when nothing follows | Recommendation offered after a title ends | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Watch party panel in player | Party panel down the side of the picture (phone and tablet); its own Back | all | Android app | VideoPlayer.kt, PartyScreens.kt | Not yet |
| Watch progress saved and marked watched past the end | Automatic | all | Apple app | apple/App/PlayerScreen.swift | Not yet |
| Watch-next card: next episode, or a recommended title ("Because you watched…" or "You might also like"); Play, Dismiss; countdown text | Shown near the end | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Not yet |
| Watch-party video timing | Seek and drift correction with the room | all | Apple kit | WittyKit/SyncPlay.swift | Not yet |

### Playback (audio and music)

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Album art canvas (animated background) | Short looping picture behind a track; off when battery saver, data saver, metered connection, away from home, reduce motion, low memory or film playing; still artwork otherwise | all | Android app | player/CanvasRules.kt | Not yet |
| Artist information | Biographies and photos from an online source when turned on in settings | all | Android app | WebMusic.kt | Not yet |
| Audio CD in the server's drive | "An audio CD in the server's drive: play it or import it to the library." | all | Apple app | App/ModulePages.swift | Not yet |
| Audio keeps playing with the window hidden | Same as keep-playing-in-background: audible audio keeps the page running and the system awake | Desktop | Desktop app | desktop/playback.js, desktop/main.js (keepPlaying) | Not yet |
| Audiobook and podcast chapters | Chapter list; next chapter; resume at first unfinished chapter | all | Apple kit | WittyKit/MusicPagesLook.swift, WittyKit/ListeningRules.swift | Not yet |
| Audiobooks | Resume; Back 15 seconds; Forward 30 seconds; Chapters; sleep at end of chapter; Finished state | all | Android app | WebAudio.kt, WebNowPlaying.kt, ListeningScreens.kt | Not yet |
| Background audio and lock-screen controls | Background audio playback; lock-screen/Now Playing controls; Apple TV Play/Pause on remote | iPhone, iPad, Mac, Apple TV, Vision Pro | Apple app | App/Listening.swift, App/NowPlaying.swift, App/BackgroundTime.swift | Not yet |
| Background picture choice | Album art; Canvas video; Visualizer; Canvas dimmed with reason when not allowed | iPhone, iPad, Mac | Apple kit | WittyKit/MusicShow.swift, WittyKit/MediaCanvas.swift | Not yet |
| Booklet (PDF) for an album | Album booklet opened in the device's PDF reader; shared through the app's file provider only | Android phone, Android tablet | Android app | AndroidManifest.xml, res/xml/shared_files.xml | Not yet |
| Booklet and text beside album | Booklet PDF; text extras; other versions of words | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/SoundLook.swift | Not yet |
| Canvas video rules | Plays when on, not on mobile data, Low Data Mode off, server at home; not on Apple TV HD; up to 720p; MP4 or QuickTime on Apple devices | all | Apple kit | WittyKit/MediaCanvas.swift | Not yet |
| Continuous listening memory: keeps place for books and podcasts | Keeps the place per book/podcast (keepsPlace); "Chapters, highlights and notes, and the page you were on." | all | Apple app | App/Listening.swift, App/ModulePages.swift | Not yet |
| Converted audio when a track can't play directly | Server converts track; position mapped when converted; track retries or restarts | all | Android app | player/ListeningSource.kt, player/ListeningRules.kt | Not yet |
| Cover browsing | Next cover and Previous cover on album pages | all | Android app | WebMusic.kt | Not yet |
| Crossfade | Off; 2 seconds; 4; 6; 8; 12 seconds; "Also within an album" toggle (off keeps album songs running together) | all | Android app | NowPlayingPanels.kt, player/SoundRules.kt | Not yet |
| Crossfade between tracks | Fades out one track and into the next (on/off with playback, pause and move) | all | Android app | player/Crossfade.kt | Not yet |
| Equaliser | "Use the equaliser" switch; presets Flat, More bass, More treble, Clear voices, Rock, Pop, Classical, Jazz, Quiet room, Speech, Your own; ten bands from 31 Hz to 16 kHz; overall level control | all | Android app | NowPlayingPanels.kt, player/SoundRules.kt | Not yet |
| Equaliser | Flat, More bass, More treble, Clear voices, Rock, Pop, Classical, Jazz and others; ten bands 31 Hz to 16 kHz; preamp; custom | all | Apple kit | WittyKit/SoundLook.swift | Not yet |
| Equaliser for music: 10 bands, preamp, on/off; loudness levelling (volume normalisation) applied to songs as they play | Equaliser on/off, band gains, preamp, loudness levelling | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Not yet |
| Full Now Playing screen | Play and pause; Previous and Next; Back 15 seconds and Forward 30 seconds (audiobooks); Shuffle; Repeat off, Repeat all, Repeat this song; Queue; Sleep; Like; More; Volume; Speed; Lyrics; Karaoke; Visualizer; Chapters; Full screen; Collapse the player; Stop playing and close; Go to album, artist or book | all | Android app | WebNowPlaying.kt, WebAudio.kt, NowPlaying.kt | Not yet |
| Gapless and crossfade | Gapless on or off; crossfade seconds (none within albums unless asked) | all | Apple kit | WittyKit/SoundLook.swift | Not yet |
| Go to artist, album, or book from player | "Go to album", "Go to artist", "Go to book", "Watch the video" (video from audio), "Watch the video, from here when the two line up" | all | Apple app | App/MusicPlayerUI.swift | Not yet |
| Karaoke | Voice on, lower, lowest; Sing (voice off, kept for the moment); Mix sliders Voice, Background Music, Track; quick version or separated parts; key change; count-in of 3, 2, 1 or none; guide voice | all | Apple kit | WittyKit/KaraokeStems.swift, WittyKit/SoundLook.swift | Not yet |
| Karaoke key change (semitones) and speed change that keeps pitch, with a speed range 1/32 to 32 | Key in semitones; speed | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/StemPlayer.swift | Not yet |
| Karaoke mode | Voice level: Voice on, Voice lower, Voice lowest; Sing (silences the voice in one press); Mix panel with Voice, Background Music and Track levels (Hide the Mix); key up and down with Reset every level; Words sooner and Words later; 3-2-1 count-in before a line after a break | all | Android app | Karaoke.kt, NowPlayingLook.kt | Not yet |
| Karaoke mode for a song: its separate parts are fetched and played in step; mix each part's level (vocals can be turned down or off) | Limit about 400 MB of parts per song; falls back to the normal track with a message when too big or unreadable | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/StemPlayer.swift | Not yet |
| Karaoke mode: voice and music separation | Karaoke on/off; Mix panel and Voice panel; voice removal options: "As recorded", "Voice off", "Keeps the singer quietly, as a guide" (guide voice), "Takes the singer out, or puts them back"; voice presets (Presets vs Advanced); "Background Music" / "Hear the voice" / "Guide voice" toggles; key shift (Raise key / Lower key); overall level up/down; "Karaoke version" fetch on demand | iPhone, iPad, Mac, Vision Pro (karaoke stems player UI, partial on Apple TV via focusable controls) | Apple app | App/KaraokeStems.swift, App/KaraokeStemsViews.swift, App/MusicPanels.swift | Not yet |
| Karaoke preparation | Preparing shown with percent; asked again while server works; falls back to normal track if parts fail | all | Apple kit | WittyKit/KaraokeStems.swift | Not yet |
| Karaoke: separated vocals, backing and track sliders | Sliders: Voice, Background Music, Track (levels 0-1 in steps); "Sing" toggle that mutes voice; Reset; quality shown as "Separated" or "Quick version" and "Preparing a better version…" with percent; falls back to the normal track when parts can't be played or are too large | all | Android app | player/KaraokeRules.kt, player/KaraokeStems.kt, player/StemMixer.kt | Not yet |
| Key change (pitch shift in semitones) for a song while keeping its speed | Semitone shift | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Not yet |
| Like (favourite) a track | Toggle like on a track; likes loaded per library | all | Android app | player/Listening.kt (toggleLike, loadLikes) | Not yet |
| Like and unlike a song | "Add to liked songs" / "Remove from liked songs" (heart) | all | Apple app | App/MusicPlayerUI.swift, App/NowPlaying.swift | Not yet |
| Like songs | Liked songs collection; like or unlike | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/Models.swift | Not yet |
| Listening and reading lists | Continue listening; Continue reading; Playing, Finished and No album states | all | Android app | ListeningScreens.kt, HomeLook.kt | Not yet |
| Listening report | Song counts as played once heard for a set time; finished when moved on by itself | all | Apple kit | WittyKit/ListeningRules.swift | Not yet |
| Loudness correction per file | Volume correction the file is tagged with | all | Apple kit | WittyKit/SoundLook.swift, WittyKit/WittyClient.swift | Not yet |
| Lyrics display | Follow along (timed, line highlighted; falls back to Read without times); Read (plain text) | all | Apple kit | WittyKit/MusicShow.swift, WittyKit/MusicLook.swift | Not yet |
| Lyrics search and correction | Search online where the server may; choose another version; nudge timing Sooner or Later in 0.25 s steps within two minutes; edit lines | all | Apple kit | WittyKit/MusicLook.swift, WittyKit/SoundLook.swift, WittyKit/WittyClient.swift | Not yet |
| Lyrics: show, follow, edit and time | Lyrics panel; tabs "Other versions" (online search), "Edit", "Tap along"; "Save"; "Start" tap-along timing; "This line starts now (N of M)"; "Undo the last one"; "Start again"; "Previous line" / "Next line"; word offset "Sooner" / "Later" / "Reset" (250 ms steps); "Marked as having no words"; "This song has no words"; "Add the words under Edit first"; "Turn on online lyrics" | iPhone, iPad, Mac, Vision Pro | Apple app | App/LyricsModel.swift, App/MusicPanels.swift, App/MusicPlayerUI.swift | Not yet |
| Mono check: reports when a song is effectively mono | Automatic check | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Not yet |
| Moving artwork behind songs and titles | "Moving artwork" on/off on this device (short silent video behind a song or title, where the server has one; stays still on battery saver) | Desktop | Desktop app | shared/data/settingsmenu.json (playingHere), shared/data/strings.en.json (canvasRow, canvasHint) | Not yet |
| Music now-playing screen | Mini bar and full player; Play/Pause; Previous; Next; "Back 15 seconds" (backSeconds); "Forward 30 seconds" (forwardSeconds); Shuffle on/off; Repeat off / Repeat all / Repeat this song; "Volume" (silent toggle); Queue or Chapters (books); "Full screen"; "Collapse the player"; "Stop playing and close"; "Close the full player" | iPhone, iPad, Mac, Vision Pro (mini bar and full player), Apple TV (Now Playing with Play/Pause on remote, see NowPlaying.swift) | Apple app | App/MusicPlayerUI.swift, App/NowPlaying.swift | Not yet |
| Music playback speed | 0.75, 1 (Normal), 1.25, 1.5, 1.75, 2, 2.5, 3 (only up to the server's maximum) | all | Android app | WebNowPlaying.kt | Not yet |
| Music playback speed | Speeds 0.75x, 1x, 1.25x, 1.5x, 1.75x, 2x; cycles; speed kept for audiobooks separately from music; pitch kept with speed change; pitch shifts by semitones for key shift | all | Android app | player/ListeningRules.kt, player/Listening.kt, player/SoundRules.kt | Not yet |
| Music playback speed | 0.75, normal, 1.25, 1.5, 1.75, 2, 2.5, 3 up to server maximum | all | Apple kit | WittyKit/MusicLook.swift | Not yet |
| Music player with background playback and system media controls | Plays with screen off and app left (foreground service); notification and lock-screen controls; Back 15 s and Forward 30 s buttons; media keys and headphone buttons; voice assistant control | all | Android app | player/ListeningService.kt, player/Listening.kt | Not yet |
| Music videos | Music videos tab; Home shelf of newest; Watch the video from a song at same place when lined up; song link on video card | all | Apple kit | WittyKit/MusicVideos.swift | Not yet |
| Music videos library | Music videos grouped by artist, with "On its album" links | all | Android app | MusicVideosLook.kt | Not yet |
| Now Playing bar | Mini bar with Previous, Play or Pause, Next; Open Now Playing; Show the full player; Collapse the player; Volume | all | Android app | WebAudio.kt | Not yet |
| Now playing screen | Album art, Canvas video or visualizer behind it (choice remembered); queue; sleep timer; speed; lyrics; Sound panel | iPhone, iPad, Mac | Apple kit | WittyKit/MusicShow.swift, WittyKit/MusicLook.swift | Not yet |
| Play all my music | Every song in a random order | all | Apple kit | WittyKit/WittyClient.swift | Not yet |
| Play on another device | "Play on another device" (Play on button) | all | Apple app | App/MusicPlayerUI.swift | Not yet |
| Playback speed | Speed choices shown as a picker "Playback speed"; "Speed …" label cycles speed; limited by server max speed; words for each speed (ListeningRules.speedWords) | iPhone, iPad, Mac, Vision Pro, Apple TV | Apple app | App/MusicPlayerUI.swift, App/NowPlaying.swift, App/Listening.swift | Not yet |
| Playlists and likes | Add to a playlist; New playlist; Add to liked songs / Remove from liked songs; Like / Liked; Start a station from a song | all | Android app | WebMusic.kt, WebNowPlaying.kt | Not yet |
| Previous track behaviour | Previous goes to the start of this track first, unless just begun | all | Apple kit | WittyKit/ListeningRules.swift | Not yet |
| Queue | Queue sheet; Play next; Add to the queue; Repeat the queue / Repeat this one; Stop and clear the queue; Save queue; Move up and down in a queue | all | Android app | WebMusic.kt, NowPlaying.kt, WebNowPlaying.kt | Not yet |
| Queue | Play now, Play next, Add to queue; jump to a queue entry; remove an entry; move an entry up or down | all | Android app | player/Listening.kt, player/ListeningRules.kt | Not yet |
| Queue and repeat | Queue in added order; play next; shuffle keeps the playing track first; repeat off, all, or one; remove; move; "N to come" summary | all | Apple kit | WittyKit/ListeningRules.swift, WittyKit/MusicLook.swift | Not yet |
| Queue: view, reorder, remove, clear | Queue list with move up, move down, remove each track; "Clear what's to come"; "Add to queue" / "Play next" / "Plays next"; "Play newest"; "Save the queue as a playlist"; "Start over" | all | Apple app | App/NowPlaying.swift, App/MusicPlayerUI.swift, App/ListeningViews.swift | Not yet |
| Read the album booklet and book chapters | "Read the words, or the album's booklet"; "Chapters" for books; "Close the lyrics" | all | Apple app | App/MusicPanels.swift, App/MusicPlayerUI.swift | Not yet |
| Resume or start over for books and podcasts | Books and podcasts carry on from saved place; songs start over; Resume and Start over offered | all | Apple kit | WittyKit/ListeningRules.swift | Not yet |
| Resume place for audiobooks and podcasts | Place kept for long items (audiobooks, podcasts); not kept for songs; listened-time counted after 5 s | all | Android app | player/ListeningRules.kt, player/Listening.kt | Not yet |
| Show mode: album art vs canvas vs visualizer vs lyrics vs karaoke | Art choice: Album art, Canvas video, Visualizer; Lyrics, Karaoke, Read tabs; "Behind the words" | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPlayerUI.swift, App/MusicShowViews.swift | Not yet |
| Shuffle and repeat | Shuffle on/off; repeat cycles through repeat modes | all | Android app | player/Listening.kt | Not yet |
| Sleep timer | Turn it off (shows stop time); In 15 minutes; In 30 minutes; In 45 minutes; In 1 hour; In 90 minutes; After this song (At the end of this chapter for audiobooks) | all | Android app | WebNowPlaying.kt | Not yet |
| Sleep timer | Pause at a clock time, or at the end of the current track; cancels when set again | all | Android app | player/Listening.kt (sleep, sleepAfterThis; choices are picked in UI files outside this list) | Not yet |
| Sleep timer | Off; minutes (choices via SleepChoices, e.g. preset minute values); "after this one" (afterThis); "Turn it off"; Cancel; "Sleep: after this one" label | iPhone, iPad, Mac, Vision Pro, Apple TV | Apple app | App/Listening.swift, App/NowPlaying.swift, App/MusicPlayerUI.swift | Not yet |
| Sleep timer | In 15, 30, 45, 60 or 90 minutes; After this song (or end of chapter for books and podcasts) | all | Apple kit | WittyKit/MusicLook.swift | Not yet |
| Song lyrics timing labels | Lyrics shown as "Timed", "Words only" or "No words" (instrumental) | all | Android app | net/Models.kt | Not yet |
| Sound settings: crossfade, gapless, ReplayGain, equaliser, volume levelling | Gapless toggle ("No gaps: start the next song right as this one ends"); Crossfade choice (seconds, with words); "Also within an album" crossfade toggle; ReplayGain mode choice (SoundSettings.Leveling); "Use the equaliser" toggle; equaliser Preset choice plus "Your own" custom; decibel readout per band; "Volume leveling" | iPhone, iPad, Mac, Vision Pro (sound panel is iOS/visionOS path; Apple TV has its own panel) | Apple app | App/MusicPanels.swift, App/SoundEngine.swift (outside this sweep) | Not yet |
| Sound visualiser: a live spectrum of what is heard | Spectrum display | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Not yet |
| Spatial and sound visualiser | Visual bars follow the sound (Spectrum and VisualizerLevels) | all | Android app | player/SoundRules.kt (VisualizerLevels, Spectrum) | Not yet |
| Start a station from a song | "Start a station from this song" / "Start a station from this"; "There isn't enough here yet to make a station from this song" | all | Apple app | App/MusicPlayerUI.swift, App/MusicPages.swift | Not yet |
| Station from a song | Songs like the chosen one, that one first | all | Apple kit | WittyKit/WittyClient.swift | Not yet |
| Synced lyrics | Lyrics panel with words that follow the song (tap a line to seek); Sooner and Later nudges (a quarter second each); "Tap along" timing with Start again, Undo the last one, Timing saved; Fix lyrics (search under another name, or add your own); Search for lyrics; Other versions; Lyrics saved on the server (your own) used first; .lrc file beside a song used first; "This song has no words" | all | Android app | NowPlayingPanels.kt, NowPlayingLook.kt | Not yet |
| Visualizer | Styles: Bars, Waves, Drift; "Style changes by itself" every 15 seconds, every minute, every 2 minutes, or Off (stays on one style) | all | Android app | Visualizer.kt, NowPlayingLook.kt | Not yet |
| Visualizer | Effects: 17 classics plus Aurora Rings, plus Bars, Waves, Drift; change every 15 s, minute, 2 minutes or stay on one; calm mode System, On, Off; intensity and speed; colours from effect or theme accent; shows with the player or not | all | Apple kit | WittyKit/MusicShow.swift, WittyKit/SoundLook.swift | Not yet |
| Visualizer effects and calm mode | Visualizer picker: effect (Bars fallback until full effects update), colour choice, calm mode choice, shuffle-every interval (Off / N s / N min); "Canvas video: on/off" toggle; "More visualizer styles"; "Intensity and speed"; "Calm mode"; visualizer off if server disabled | iPhone, iPad, Mac, Vision Pro, Apple TV | Apple app | App/MusicVisualizer.swift, App/MusicShowViews.swift, App/NowPlaying.swift | Not yet |
| Vocal reduction for a song (lowers the singer in the mix), keeping bass and air | Amount of vocal cut (karaoke-style) | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Not yet |
| Voice settings for karaoke | As recorded; nine voices (female, mid, low, each high, medium or low); Advanced groups of controls; reset | all | Apple kit | WittyKit/VoiceFx.swift | Not yet |
| Voice settings for the singer: low cut, bass, presence, air, compressor (threshold, ratio, make-up gain), doubling, echo (time, feedback, mix), room reverb (room sizes), pan; separate music bass, treble and pocket tone | Each effect off by default; bypassed when off | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/StemPlayer.swift | Not yet |
| Volume leveling | Off; per track; per album | all | Apple kit | WittyKit/SoundLook.swift | Not yet |
| Volume leveling (ReplayGain) | Off; Each song the same; Keep each album's balance | all | Android app | NowPlayingPanels.kt, player/SoundRules.kt | Not yet |

### Live TV

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| "We'll be right back" slate shown in the preview between programmes, with the next programme named | Automatic | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Add a channel to a set from the guide (existing set or a new set with just that channel) | Sheet listing your editable sets, or new set | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Channel details sheet | Opens from a programme: "This programme" or "The whole day"; Watch channel now; Watch from the start (catch-up, if kept); Watch alternative channel; Remind me / Reminder set; Record this; Record every airing; Add to set | Android TV | Android app | tv/TvSheets.kt, tv/TvMoreInfo.kt | Not yet |
| Channel logos in the guide (server logos; shown when the look allows) and channel accent colour; locked channels marked | Logos on/off per look | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Channel number entry | Digits and dot or dash for subchannels (for example 4.1) | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/InputRules.swift | Not yet |
| Channel problem pages | Won't open or stopped; encrypted; no tuner free; ways forward offered each time | all | Apple kit | WittyKit/TvProblemPage.swift | Not yet |
| Channel seek and time-shift | Left/Right back or forward within what the server keeps; seek back to a past moment on a library channel by starting over | Android TV | Android app | tv/LiveTv.kt, net/TimeShift.kt | Not yet |
| Channel sets | All channels; Favourites; own custom sets; source sets; group sets; picker sections; set shared with every profile (administrators) | all | Apple kit | WittyKit/ChannelSets.swift | Not yet |
| Channel sets: choose which channels the guide shows (set picker lists sets with channel counts, "Shared" tag; the choice is remembered on this TV) | Set list per server and account | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Channels per page | Page size choice; "Previous page" / "Next page" buttons when paged | Android TV | Android app | tv/TvGuide.kt, net/GuideRules.kt | Not yet |
| Day jump: Now, earlier/later jumps, half an hour earlier or later, Today, Tomorrow, then the next 14 days by weekday | Day list | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Dock of guide controls | Shortcuts row (toggle on or off, remembered): Look, Day, Channels, Filter, Recordings, Record, More info, Help; colour keys: Red/Green = day back/forward, Yellow = next set, Blue = find channel | Android TV | Android app | tv/TvGuideDock.kt, tv/TvGuide.kt | Not yet |
| Edit a set's channels: search all channels by name or number, toggle each, reorder with up/down, remove | Channel search; channel count | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Edit channel lineup (admin) | Opens "Edit channels" on server page from the Channels menu (admins only) | Android TV | Android app | tv/TvGuide.kt | Not yet |
| Edit channel sets | Rename; add or remove channels; move set up or down; cycle to next or previous set with remote; names must be unique | all | Apple kit | WittyKit/ChannelSets.swift | Not yet |
| Empty and error states with action | "No channels yet" (admins told how to make channels, others asked to contact server owner); "Try again" on guide load failure; "No favourites yet: hold Select on a channel" | Android TV | Android app | tv/TvGuide.kt | Not yet |
| Failure screen with actions | "Try again", "Watch <other channel> instead", "Next channel", "Back to the guide", "Watch live" (from start) | Android TV | Android app | tv/TvChannel.kt | Not yet |
| Favourite a channel (hold to make favourite, star marker); favourites set | Star toggle with confirmation message | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Filter and search the guide | Search the schedule by programme words (a search narrows rows; "Show every channel again" clears); "Show only these in the guide" | Android TV | Android app | tv/TvGuide.kt, tv/TvFind.kt | Not yet |
| Find a channel and go to a channel by its number (Go to channel sheet, number entry) | Number field; channel search shows first 60 | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Find a channel: search by name or number; show only matching channels in the guide, or show every channel again | Filter on/off | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Go to channel by number or name | Digit keys on remote dial a channel number after a short pause; Find a channel by number or words; "Go to channel N"; not-found message offers "Show all channels" or "Stay here" | Android TV | Android app | tv/TvGuide.kt, tv/TvFind.kt | Not yet |
| Guide actions for the highlighted programme: Watch full screen, Watch from the start (catch-up where allowed), Start over and Open the show/film (recorded titles), Record, Favourite (star), channel up/down, More info, Day | Buttons shown by what the programme allows | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Guide channel sets | Pick a set (All channels, Favourites, own sets, shared sets, sources, groups); Previous/Next set; Find a set; New set; Edit sets (rename, move up or down, delete); set remembered per server and account | Android TV | Android app | tv/TvSets.kt, net/GuideSets.kt, tv/TvGuide.kt | Not yet |
| Guide dock (controls row): Look, Day, Channels, Filter, Recordings (profile permitting), Record (profile permitting), Legend; colour keys A–D on teletext-style looks | Look choices (7 looks); coloured keys on receiver/teletext/box looks | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Guide gap and back-soon pages | Channel's own "back soon" slate; gaps shown | all | Apple kit | WittyKit/GuideRules.swift, WittyKit/ServerPages.swift | Not yet |
| Guide hero panel for the highlighted programme: channel number, logo, name; title, sub-title, year, genre, rating and HD/ATSC/clear tags; "when" with progress bar and time left; next programme; description; encryption and notices | Looks change layout (modern, receiver, listings, cinema, outline, teletext, box, compact) | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Guide keeps the channel you just watched in the middle and returns to it after watching | Automatic | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Guide look (themes) | Modern, Classic (cable box), Satellite (receiver), Teletext, Newspaper (listings), Big picture (preview first), Outline, Compact, Custom; "Automatic" follows dark mode | Android TV | Android app | tv/TvStyle.kt, net/TvLook.kt | Not yet |
| Guide messages: no channels yet (admin prompt to make channels from library or add tuner/IPTV); "No favourites yet: hold Select…"; "No channels match…"; toast after actions | Messages | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Guide paging | All channels in one list, or pages of a chosen size (choices include all) | Apple TV, iPhone, iPad | Apple kit | WittyKit/ChannelSets.swift | Not yet |
| Guide paging: page of 25, 50, 75 or 100 channels, or all channels in one list | Page sizes 25, 50, 75, 100, All | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Guide paging: previous/next page buttons when paging is on | Page size 25, 50, 75, 100 or all | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Guide preview | Preview of highlighted channel (or last watched, or off); preview sound on/off; preview size Small / Medium / Large / Extra large / Huge | Android TV | Android app | net/TvLook.kt, tv/TvGuide.kt, tv/TvGuideHero.kt | Not yet |
| Guide search, Go to channel by number (channel not in current set offers to show all channels), filter by words, sets, and Channels menu (Sets, Find, Go, Edit channels) | Sheets | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Half-hour and day movement | Half an hour earlier / later; "Now"; quick jumps "Tonight 8 PM", "Tomorrow 8 PM", "Tomorrow morning"; Day list of 15 days (Today, Tomorrow, then day names) | Android TV | Android app | tv/TvGuide.kt, net/GuideRules.kt | Not yet |
| Hold Select menu on a cell | More about this; The whole day; Watch now; Watch from the start; Remind me or Remove the reminder; Record this; Record every airing; Add to or Remove from favourites; Add to set; Take out of set | Android TV | Android app | tv/TvGuide.kt (CellMenu) | Not yet |
| Last channel remembered and go back | Last channel (LastChannel) resumed | Apple TV, iPhone, iPad | Apple app | App/LiveTv.swift | Not yet |
| Live audio and subtitle tracks | Menu: Audio, Subtitles, Quality; "Automatic" or chosen track | Android TV | Android app | tv/TvChannel.kt, tv/LiveTvTracks.kt | Not yet |
| Live channel stops when leaving the guide for Home | Automatic | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Live picture guard | Silences sound while picture stands still and recovers | Android TV | Android app | tv/LiveGuard.kt | Not yet |
| Live preview of the highlighted channel in a small window beside the guide: picture, sound on/off, smaller/larger size, watch full screen, hide preview, "Show preview" when off; preview options: off, highlight, or last watched | Sizes stepped between named sizes | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Live quality (automatic step) | Steps 1080p, 720p, 540p, 360p, auto goes down when link stalls and up after room; notice "change of quality" | Android TV | Android app | net/LiveAuto.kt, tv/LiveTv.kt | Not yet |
| Live quality Auto | Starts at a step the device settled on; steps down on stalls, up when room; manual size choice | all | Apple kit | WittyKit/LiveAuto.swift | Not yet |
| Live TV channel guide and channel playback | Channel label shown; "TV guide"; "On TV now"; channel states: starting, error messages "This channel can't be played right now.", "This channel didn't start in time. Try it again in a moment." | Apple TV, iPhone, iPad (guide on Apple TV is #if os(tvOS) only) | Apple app | App/LiveTv.swift, App/BrowseViews.swift | Not yet |
| Live TV limits | Live TV hidden for profiles whose limits turn it off; channels allowed or hidden per profile | all | Android app | ScreenTimeOverlay.kt, ProfileSettings.kt | Not yet |
| Live TV on Apple TV without a web guide | Guide drawn natively; editors show a card with the QR address to use on a computer or in a browser | Apple TV | Apple kit | WittyKit/TvLevels.swift | Not yet |
| Live TV tab and tuner settings | Live TV tab; server's Live TV and tuners settings; antenna, cable and internet TV channels; channels made from this server's libraries; recording rules (permission "Recording Live TV") | Desktop (server page) | Desktop app | shared/data/strings.en.json (liveTvTab, limitsTunerChannels, feature_recordings), shared/data/settingsmenu.json (liveTv) | Not yet |
| Long-press / context menu on a guide programme: Watch now, Watch from the start, Remind me or Remove the reminder, Record this, Record every airing, Add to favourites or Remove, Add to set | Menu items shown by what the channel and programme allow | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Manage my channel sets: New set, Edit (name, channels, share with everyone on this server if allowed), move sets up/down, Delete (confirm; shared sets vanish for everyone) | Limits on number of sets and channels per set | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| More-info sheet for a TV programme: Watch now, Watch from the start, Record, Remind me / Remove reminder, Open its item page, Add to / Remove from Watch later, open a person's page, play a trailer, other airings (channel) | Action buttons; result messages ("Recording…", "Added to Watch later") | Apple TV | Apple app | apple/App/TvMoreInfoView.swift | Not yet |
| Per-profile Live TV controls: Live TV on/off, channels made from this server's libraries, antenna/cable/internet TV channels | Three toggles, dependent on Live TV being on | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Picture stall guard | Sound silenced while picture stands still; seek to put it right | all | Apple kit | WittyKit/LiveAuto.swift | Not yet |
| Play/Pause on the remote in the guide starts watching the highlighted channel | Remote button | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Programme guide grid | Channels as rows, half-hour columns; highlight moves cell by cell; past either edge moves time; "Now" line; Day -/+ keys; Previous/Next page | Android TV | Android app | tv/TvGuide.kt, tv/TvGuideGrid.kt | Not yet |
| Programme more info | Logo, title, times, description, actions (watch, record, remind, from start, watch later, open), cast and crew, where to watch, trailers, other airings | Apple TV, iPhone, iPad | Apple kit | WittyKit/TvMoreInfo.swift | Not yet |
| Programme reminders | "Remind me" / "Remove the reminder" on guide cells, sheets and banner; a reminder alert fires when a programme starts; "Tell me when this starts" | Android TV | Android app | tv/TvGuide.kt, tv/TvSheets.kt, tv/TvStores.kt (TvReminders) | Not yet |
| Record a programme | Minutes of padding before and after (No padding, 1 min before, 5 min after); cancel; delete file (administrators) | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/Notes.swift, WittyKit/GuideRules.swift | Not yet |
| Record a series | Keep all or newest N; skip episodes already recorded; record on any channel the show is on; options changeable | all | Apple kit | WittyKit/ChannelSets.swift | Not yet |
| Record confirm options for a programme: Record this, Record every airing, Remind me | Confirmation dialog | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Recording a programme | Record this (one airing); Record every airing (series); options: Recordings to keep (Keep all, Keep the newest 1, 2, 3, 5, 10, 20), Start early and End late (None, 1, 2, 5, 10, 15, 30, 60 min), New episodes only, Any channel, not only this one | Android TV | Android app | tv/TvRecordOptions.kt, net/GuideSets.kt | Not yet |
| Recordings | Recordings screen on TV (finished recordings) | Android TV | Android app | TvRoute.kt | Not yet |
| Recordings and series from live TV | Recordings page; "This programme is no longer kept, so it can't be watched from the start." | Apple TV, iPhone, iPad | Apple app | App/LiveTv.swift, App/AppModel.swift | Not yet |
| Recordings list | Recordings (Series section and list); "More info"; Remove from list (keeps file); Cancel recording or Keep recording; Delete file (admin only, finished files); conflict warning "No tuner will be free when this starts"; rules listed with Change and stop | Android TV | Android app | tv/TvRecordings.kt | Not yet |
| Recordings list | Statuses scheduled, recording, done, failed, cancelled; file size; More info | all | Apple kit | WittyKit/GuideRules.swift | Not yet |
| Remind me / remove reminder on a programme; reminded programmes marked in the grid | Toggle | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Reminders | Comes up before a programme starts and stays after it starts | all | Apple kit | WittyKit/GuideRules.swift | Not yet |
| Start over and back to live on a channel | Start over (channels that keep a stream), Back to live, Watch live; "Skip break" for ad breaks on start-over streams | Android TV | Android app | tv/TvChannel.kt, tv/LiveTv.kt, net/TimeShift.kt | Not yet |
| Start over and time-shift | Start over the programme on now; breaks skipped; rewind further than the stream keeps; back to live | all | Apple kit | WittyKit/TimeShift.swift | Not yet |
| Tracks chosen on TV live | Automatic or chosen track per channel | Android TV | Android app | tv/LiveTvTracks.kt | Not yet |
| TV guide | Guide on the whole screen (TV); TV guide tab in the phone bottom bar; Live TV tab in TV top bar; channels with on-now programmes | all | Android app | TvRoute.kt, TvTabs.kt, PhoneShell.kt | Not yet |
| TV guide grid | Half-hour columns; gaps and short programmes drawn as cells; time window moves; jump to Tonight 8 PM or Tomorrow morning; go back and forward through the schedule | all | Apple kit | WittyKit/GuideRules.swift | Not yet |
| TV guide grid (Apple TV): channels as rows, programmes across by time, time header, Earlier/Later edges move the time by half an hour, page up and down through channels | Half-hour steps; now line with current time | Apple TV | Apple app | apple/App/TvGuide.swift | Not yet |
| Watch a channel | Live player; Watch full screen; live picture changes when quality changes; back leaves to the guide | all | Android app | TvRoute.kt, WebPlayer.kt, App.kt | Not yet |
| Watch a channel full screen | Watch channel now; Channel up / down; Next channel; Back to the guide; Play/Pause twice for live | Android TV | Android app | tv/TvChannel.kt, tv/PlayPause.kt, tv/LiveTv.kt | Not yet |
| Watch banner | Shows what is on and next, progress, what a library channel is really playing | all | Apple kit | WittyKit/ServerPages.swift | Not yet |
| Watch from the start (catch-up) | Programme that has started on a channel that keeps enough history | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/TvMoreInfo.swift | Not yet |

### Photos

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Photo and video download to this device | Server page may save what the server sends (http, https or its own generated files); anything else is refused and logged; Downloads permission per profile | Desktop | Desktop app | desktop/main.js (will-download), desktop/guards.js (downloadAllowed), shared/data/strings.en.json (feature_downloads) | Not yet |
| Photo libraries | Photos library tab (TV) and menu entry; photo view is drawn by the server's page | all | Android app | TvTabs.kt, WebLook.kt | Not yet |
| Photo viewer on Apple TV: full-screen photo, Left/Right to move through the library's photos | Left/Right arrows | Apple TV | Apple app | apple/App/TvViews.swift | Not yet |
| Photo viewing | Photo pictures shown; Apple TV shows photos itself; on iPhone and iPad the server's page | all | Apple kit | WittyKit/ServerPages.swift, WittyKit/WittyClient.swift | Not yet |
| Photo viewing with neighbours | Photo page with the photos around it; "Moving pictures" | Apple TV, iPhone, iPad, Mac | Apple app | App/MediaCanvas.swift, App/AppModel.swift | Not yet |
| Share links | Server's share-link settings; links open a photo, video or album without signing in; per-profile permission | Desktop (server page) | Desktop app | shared/data/strings.en.json (feature_sharing), shared/data/settingsmenu.json (shareLinks) | Not yet |

### Books and comics

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Book reader with chapters, notes and page position | Chapters; Notes (highlights, notes); "Play this book"; "Comics and manga, a page or a spread at a time."; "Pages with thumbnails and your notes." | all | Apple app | App/ModulePages.swift, App/ListeningViews.swift, App/MusicPages.swift | Not yet |
| Books library | Books library (Books, Authors, Most books); continue reading row | all | Android app | MusicLook.kt, HomeLook.kt | Not yet |
| Books tab and book ratings | Book age limits per kind; no book reader in the desktop code | Desktop (server page) | Desktop app | shared/data/strings.en.json (kind_book) | Not yet |
| Podcasts library | "Follow a podcast"; "Your podcasts will live here"; "Ask whoever runs this server to follow some shows."; "Follow a podcast from this library's ⋯." | all | Apple app | App/MusicPages.swift | Not yet |
| Read books in the server's reader | EPUB, CBZ (comics) and PDF open in the server's web reader; progress kept | iPhone, iPad, Mac (Apple TV: no web view) | Apple kit | WittyKit/Models.swift, WittyKit/ServerPages.swift | Not yet |
| Reader | Opens a book or comic in the server's reader page (Route to reader) | all | Android app | App.kt | Not yet |
| Resume reading | Last place kept; most recently read book first in lists | all | Apple kit | WittyKit/Models.swift | Not yet |

### Games

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Battery level and controller battery are passed to game pages (numbers only) | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Not yet |
| Battery level for controllers and device | "Battery N%" chips for controllers and this device; low-battery notice once; "Low" wording at a fifth or less | all | Android app | games/GameBattery.kt | Not yet |
| Console eras and media | Era, years and media (cart, pocket, disc) from server or built-in table | all | Apple kit | WittyKit/GameShelves.swift, WittyKit/Games.swift | Not yet |
| Controller battery display | Battery shown per controller and this device; low warnings once | all | Apple kit | WittyKit/Batteries.swift | Not yet |
| Controller lights | Game sets light; off or brightness | all | Apple kit | WittyKit/GameStream.swift | Not yet |
| Controller mapping profiles | Standard layout mapping with profile over it; dead zone; press point; stick as D-pad; turbo buttons repeat while held; profile per controller | all | Apple kit | WittyKit/GamePad.swift, WittyKit/Games.swift | Not yet |
| Controller motion sensors | Game can read motion; sent up to 60 times a second | iPhone, iPad, Apple TV (controller dependent) | Apple kit | WittyKit/GameStream.swift, WittyKit/GameStreamV2.swift | Not yet |
| Controller rumble | Two motors (heavy low, light high) strength and length | all | Apple kit | WittyKit/GameStream.swift | Not yet |
| Controllers and button mapping | Controller map per console; quick-save and fast-forward shortcuts on pad; Player 1..N seats; "Connect a controller to play. Back opens the menu" | all | Android app | games/GamePad.kt, games/GameInput.kt, games/GameData.kt | Not yet |
| Controllers settings | Controllers row (only when games are on) | Desktop (server page) | Desktop app | shared/data/settingsmenu.json (controllers) | Not yet |
| Game background picture | Picture behind the controller screen | all | Apple kit | WittyKit/Games.swift | Not yet |
| Game connection modes | Stream over WebSocket or WebRTC; tries in order, waits 8 s (WebRTC), 12 s (WebSocket) or 45 s for a slow server before the next | all | Apple kit | WittyKit/GameModes.swift, WittyKit/GameTransport.swift | Not yet |
| Game controller input | Connected controller; "A controller"; Home, Options and Start/Select handling; "Press Select" and "Press Start" prompts | iPhone, iPad, Apple TV, Vision Pro | Apple app | App/GameInput.swift | Not yet |
| Game controllers | Controllers reach the game page; a controller counts as one on TV; a plugged-in controller stays out of a phone's page | all | Android app | WebPlayer.kt | Not yet |
| Game details page | Play or Resume; Start over; Start with default settings (safe mode); Favourite (add or remove); More for this game; Read more / Show less; Other versions (chips); facts: Released, Year, Developer, Publisher, Players, Series, Genres; Refresh game details | all | Android app | games/GamePage.kt | Not yet |
| Game invites | Game links open a game or an invite to join | all | Android app | App.kt | Not yet |
| Game library and shelf | Sort: A to Z, Newest first, Oldest first, Highest rated, Recently added; Favourite toggle ("Add to favourites" / "Remove from favourites"); "Hold OK" hint on Apple TV; "Play now"; "Pulls it out"; "Plays it" | all (Apple TV focus; phones and tablets touch) | Apple app | App/GamesViews.swift, App/GameShelfRows.swift, App/GamePage.swift | Not yet |
| Game library with shelves | Shelves: Continue playing, Consoles, Recently added, Favourites, Most played; sort options: Highest rated, A to Z, Newest first, Oldest first, Recently added; Home / Consoles / Search tabs on TV | all | Android app | games/GameLibrary.kt, games/GameData.kt | Not yet |
| Game limits | Games tab hidden when the profile's limits turn games off | all | Android app | ScreenTimeOverlay.kt | Not yet |
| Game machinery: console cores | Console and core state; "Needs setting up"; "Yours on {console}"; cores installed on the server | all | Apple app | App/GameMachinery.swift | Not yet |
| Game moments and save states from the server | Moment list: "This moment"; "Delete this moment?"; "Press and hold to delete it" | iPhone, iPad, Apple TV | Apple app | App/GamePage.swift | Not yet |
| Game on other device as player seat | Seat taken by another device message; take a seat | all | Android app | games/GameTransport.kt, games/GameData.kt | Not yet |
| Game page | "About this game"; "More for this game"; "Made for two"; "Ready on your server"; "Not on this server"; "Install a core" ("It needs a core for this console"); "This console can't play here yet."; "Uses the server's graphics card" / "needs a graphics card this server doesn't have"; "Defaults only: no cheats and no patches" option | all | Apple app | App/GamePage.swift | Not yet |
| Game page actions | Play; Resume; Start over; load a save slot; safe start (defaults only, no cheats or patches); accept an invite; join a friend's game as a player | all | Apple kit | WittyKit/Games.swift, WittyKit/GamesAPI.swift | Not yet |
| Game preparation | Archived game being unpacked, with progress | all | Apple kit | WittyKit/Games.swift, WittyKit/GamesAPI.swift | Not yet |
| Game problems with retry | "Try again" / "Resume"; "Start with default settings"; messages: core missing, BIOS missing, needs graphics card, server busy, cannot be reached, signed out, game saved, connection lost | all | Android app | games/GamePlayer.kt, games/GameData.kt, games/GamesApi.kt | Not yet |
| Game server pages (web) | Web game page for iPhone/iPad (WebPlayerView); "This server's address can't be used for a game."; "Opens the offers page in the browser" | iPhone, iPad, Mac, Apple TV has none | Apple app | App/GameShelfRows.swift, App/AppModel.swift | Not yet |
| Game settings | Settings resolved per level, with limits | all | Apple kit | WittyKit/Games.swift | Not yet |
| Game sharing with invites | Invite code and join for multiplayer seats | all | Android app | games/GamePlay.kt (GameStart invite, join) | Not yet |
| Game video stream (WebRTC) | Stream video from server; fallback "Trying another way of sending the picture" | iPhone, iPad, Apple TV, Vision Pro (not Mac) | Apple app | App/GameWebRTC.swift | Not yet |
| Game-play controls and touch layout | Touch controls arranged per shape: phones upright or sideways, tablets upright or sideways, computers, TVs; Face buttons together, Screens together, Swap screens, Save and quit, Save a moment, Rewind, Reset the game, Change disc, Memory cards, Button hints; default layout reset | Desktop (server page) | Desktop app | shared/data/strings.en.json (wpArrangeTouch, wpLayoutReset, wpShapeDesktop) | Not yet |
| Games home shelves | Each console a shelf; games shown as cases, cartridges or spines; shelf chosen per device (Cases, Cartridges, Shelf); letter dividers | iPhone, iPad, Mac, Apple TV | Apple kit | WittyKit/GameShelves.swift | Not yet |
| Games library and game settings | Games tab with All games; "No games here yet" empty state; Game settings row (only when games are on) | Desktop (server page) | Desktop app | shared/data/strings.en.json (gamesTab, gamesAll, gamesNone), shared/data/settingsmenu.json (gameSettings) | Not yet |
| Games library sorts | Title; newest; oldest; rating; date added; made-for-two shelf | all | Apple kit | WittyKit/GamesAPI.swift | Not yet |
| Games on someone's own PC | Plays in the server's web page on iPhone and iPad (Moonlight app as fallback); Mac starts desktop Moonlight; Apple TV starts the game on the PC and says what to do next; wake the PC | iPhone, iPad, Mac, Apple TV | Apple kit | WittyKit/Rigs.swift, WittyKit/ServerPages.swift | Not yet |
| Games per console and search | Consoles page (tile per console); search games in a library | all | Android app | games/GameLibrary.kt | Not yet |
| Games tab (WittyPlay) | Games library in couch mode; game page; Play; Open WittyPlay (TV); games-all; Return To Server in the game frame | all | Android app | GamesRoute.kt, TvTabs.kt, App.kt | Not yet |
| In-game menu | Resume; Save; Load; Quick save; Quick load; Fast forward / Normal speed; Controllers (players and connection); Show touch / Hide touch (touch screen); Change disc (multi-disc); Connection; Leave the game / Save and quit | all | Android app | games/GamePlayer.kt, games/GamePlay.kt | Not yet |
| Join a multiplayer game | "Join a game" and "Multiplayer" (marked "Coming later" on the server) | Desktop (server page) | Desktop app | shared/data/strings.en.json (wpJoinGame, wpMultiplayerLater) | Not yet |
| Loading and cancel | Shows progress steps (getting ready, starting console, connecting, waiting for first picture); "Cancel" while loading; longer-wait notes | all | Android app | games/GamePlayer.kt, games/GamePlay.kt | Not yet |
| On-screen touch controls | Layout with D-pad, face buttons, sticks, shoulder buttons; can be moved, sized and hidden; on TV, remote is for menus only | Android phone, Android tablet | Android app | games/GameTouchControls.kt, games/GameTouch.kt, games/GameData.kt (Placement) | Not yet |
| Picture layout | Fit; fill the screen; quarter turns; aspect from the game | all | Apple kit | WittyKit/GameStream.swift | Not yet |
| Picture stream modes | Automatic (recommended), WebRTC (lowest latency), WebSocket with H.264, WebSocket with JPEG (most compatible) | all | Android app | games/GameStream.kt, games/GameWebRtc.kt, games/GameTransport.kt | Not yet |
| Play a game on a PC | Play asks the server which way works: Play in this app instead, or Open in Moonlight instead; Get Moonlight; How to set up Moonlight (steps, hideable); wake-up signal sent; "nothing here can reach this PC" message | all | Android app | RigGame.kt | Not yet |
| Play a game on a PC through Moonlight | Asks the Moonlight app (if installed) to stream a game from a game PC, or to pair with a PIN (four digits); finds Moonlight on Windows, /Applications on macOS, PATH or Flatpak on Linux; one launch per two seconds; refuses any other request | Desktop | Desktop app | desktop/moonlight.js, desktop/main.js (moonlight-launch, moonlight-status) | Not yet |
| Play game in player (console emulator) | Start, Select and pause to open menu; Game menu pages: main, save, load, controllers, reset, quit; "Save state", "Load state", "Quick save" (slot number set in settings), "Quick load"; slots 1 to 99; "Reset the game?"; "Save and quit"; "Show touch controls" / "Hide touch controls" (touch controls hide while a controller is connected); controller profiles (on website); stick and stylus input; Siri Remote as player 1; Back to the game | iPhone, iPad, Apple TV, Mac (macOS uses separate view), Vision Pro | Apple app | App/GamePlayer.swift, App/GameInput.swift, App/GameTouch.swift, App/GameMachinery.swift | Not yet |
| Play games in a web-hosted PC app | Moonlight (separate app) used to play on a PC; the app asks for it | Android phone, Android tablet | Android app | net/Moonlight.kt, AndroidManifest.xml (queries) | Not yet |
| Ports and players | Up to four players (more when the console takes them); controllers joined as player; multitap; Four Score-style adapters | all | Apple kit | WittyKit/Games.swift | Not yet |
| Resume choice | Resume as the main button with Start over beside it; or play resumes; or play starts over | all | Apple kit | WittyKit/Games.swift | Not yet |
| Save slots | Automatic save slot written when a game stops; named slots for saving; some slots only for loading | all | Apple kit | WittyKit/Games.swift | Not yet |
| Save slots and save moments | Save or Load (Choose a slot / Choose a save); Quick save and Quick load; moments: Before you loaded, Before starting over, Moment N; "Play from here"; Delete for good (confirm) | all | Android app | games/GamePlay.kt, games/GamePage.kt, games/GamePlayer.kt | Not yet |
| Server game links (Play, Resume, Start over, save slots) open in the app's own game player instead of the web page | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Not yet |
| Shortcuts held with Select | Menu (Start and Select together); fast forward and rewind held; slow; quick save; quick load; pause; advance; screenshot | iPhone, iPad, Mac, Apple TV | Apple kit | WittyKit/GamePad.swift | Not yet |
| Sound delay limit | Most sound that may wait before some is dropped | all | Apple kit | WittyKit/GameStream.swift | Not yet |
| Sound latency setting | Latency choice for game sound | all | Android app | games/GameStream.kt (soundLatencySeconds), games/GameMedia.kt | Not yet |
| Touch controls layout and editing | On-screen pad: stick, buttons, stylus, touch ink (edge/hit colours); "console's own layout" option; "Touch controls" toggle | iPhone, iPad, Vision Pro | Apple app | App/GameTouch.swift | Not yet |
| Touch controls on phone and tablet | Layout per orientation (portrait or landscape); buttons, D-pad, stick; saved positions; stylus on touch-screen consoles | iPhone, iPad | Apple kit | WittyKit/TouchControls.swift | Not yet |
| TV remote and keyboard mapping | Remote keys and keyboard keys mapped to game buttons from console defaults | all | Apple kit | WittyKit/GamePad.swift | Not yet |
| WittyPlay games frame over the app on iPhone and iPad: opens the games home or one games library; a game plays in the app's game player; leaving closes it and returns to the app; Back button and retry on error | Opens at home or a chosen library | iPhone, iPad, Vision Pro | Apple app | apple/App/WittyPlayFrame.swift | Not yet |

### Downloads and offline

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Cache cleared on sign-out or profile change | Everything kept is removed | all | Apple kit | WittyKit/SDUI/SDUICache.swift | Not yet |
| Download messages | "This download only works in a web browser" note; "This device can't save downloads" note | all | Android app | WebPlayer.kt | Not yet |
| Downloads from the server | Saved as a file through the system's own download (no save dialog from the app); server page only | Desktop | Desktop app | desktop/main.js (will-download) | Not yet |
| Downloads page | Downloads entry in the menu (phone and tablet only) | Android phone, Android tablet | Android app | App.kt | Not yet |
| Files the server sends to keep are saved to the app's folder (visible in Files), with a "Saved" confirmation | Alert "is in this app's folder in Files" | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Not yet |
| Offline mode | Not in this code: nothing plays without the server | all | Android app | — | Not yet |
| Offline mode | None in the desktop code; reconnects when the server is lost | Desktop | Desktop app | desktop/main.js (did-fail-load) | Not yet |
| Offline pages | Last good page kept on disk and shown when the network is down; asked again with its tag so unchanged pages cost nothing | all | Apple kit | WittyKit/SDUI/SDUICache.swift, WittyKit/SDUI/SDUIClient.swift | Not yet |
| Remove sign-in and downloads for a server | "Removes its sign-in and downloads from this device" | all | Apple app | App/ConnectViews.swift, App/ForgetServerModel.swift | Not yet |
| Save a file from a server page | Download links from the server's pages save through the system download manager (signed-in server's own addresses only); notification when done | all | Android app | WebPlayer.kt | Not yet |
| Save a song's file | Download file action for a track (via the server's file address) | all | Android app | NowPlayingPanels.kt | Not yet |
| Share log to a file | Connection check's details saved as "WittyMediaClient connection check.txt" in Documents, through a Save dialog | Desktop | Desktop app | desktop/main.js (connect-check-save) | Not yet |
| Top Shelf list of recent items on Apple TV | Top Shelf written and cleared when signing out or forgetting a server | Apple TV | Apple app | App/ForgetServerModel.swift | Not yet |

### Remote and casting

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| "Move it to this device" brings what another device is playing here at the same place and stops it there | Button when the device is playing a playable item | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| "Play on another device" hands the current video or music to another device with its queue | Action in the Apple TV player menu and the phone/tablet player's More menu; video or music source | all | Apple app | apple/App/RemoteHub.swift | Not yet |
| "Playing on other devices is turned off" message with the admin's setting note | Message only | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Apple TV refuses remote arrow keys from another device (cannot move its own highlight) | Message: "This Apple TV can't move its highlight from another device." | Apple TV | Apple app | apple/App/RemoteFocus.swift | Not yet |
| Apple TV remote navigation | Focus navigation; Play/Pause on remote; remote section rows; Menu button; "Press to select"; "Press to drop"; "Press to pick up" | Apple TV | Apple app | App/Kit.swift, App/LayoutEditor.swift, App/NowPlaying.swift, App/GamesViews.swift | Partly: Menu goes back through the pages opened; focus moves by the arrows and OK. The layout editor, games and now-playing parts aren't there |
| Casting (AirPlay, Chromecast) | None found in the desktop code | Desktop | Desktop app | none | Not yet |
| Casting (Chromecast or AirPlay) | Not found in this code | — | Android app | — | Not yet |
| Commands a device accepts from other devices: play a queue (music or video), pause, resume, stop, seek to a position or by offset, next, previous, volume, mute, choose audio track, choose subtitle (or Off), playback speed | Refused with a reason when not available (e.g. nothing more that way, no such sound track) | all | Apple app | apple/App/RemotePlayers.swift | Not yet |
| Control this device from another device | Other devices can play, pause, stop, seek, next, previous, volume, mute, audio, subtitles, speed and navigate (Apple TV keys); owner can switch remote control on or off; profile can be refused it | all (phones and tablets touched, not steered) | Apple kit | WittyKit/RemoteProtocol.swift, WittyKit/Models.swift | Not yet |
| Controlled device obeys commands from other devices (play, pause, seek, change audio/subtitles, etc.) and reports its state back; refusals explained on screen | Commands refused with a reason when not possible on this device | all | Apple app | apple/App/RemoteDevice.swift | Not yet |
| Controller view of devices | Lists devices on the account, connected first then by name; what each is playing; progress; speed choices 0.25 to 4; kind icon | all | Apple kit | WittyKit/RemoteProtocol.swift | Not yet |
| Device stays reachable in the background only while music or picture-in-picture video plays (iOS); otherwise it shows as disconnected for half a minute | Automatic (iOS behaviour) | iPhone, iPad, Vision Pro | Apple app | apple/App/RemoteHub.swift | Not yet |
| Gaming PC streaming: "Play here" (in-app web player), "Play in your browser" (Mac), "Open in Moonlight" (Mac, game-streaming app), "Start on <PC name>" (starts the PC), "Wake <PC name>" when the PC supports waking, "Check again", steps to set up the streaming app, link to get the free streaming app | Setup steps listed; a notice when not ready; install link (not on Apple TV) | iPhone, iPad, Vision Pro, Mac, Apple TV (view only) | Apple app | apple/App/RigViews.swift | Not yet |
| Let other devices control this device: on/off switch (default on), stored on this device; when off, this device leaves the remote list | On / Off | all | Apple app | apple/App/RemoteHub.swift | Not yet |
| Let other devices control this one | Setting on this device ("Let other devices control this one"), on until turned off; remote can play, pause, seek, change track, speed, navigate | all | Android app | player/RemoteHub.kt, player/RemoteDevice.kt, player/RemotePlayers.kt | Not yet |
| Let others control this device | "Let others control" switch (letOthersControl) | all | Android app | YouPlaying.kt | Not yet |
| Pair an Apple TV from the phone | Code on TV or PIN on TV; "Enter the code on your TV"; "Type this code on your TV" | iPhone, iPad, Mac | Apple app | App/PairApprove.swift, App/PairDevice.swift | Not yet |
| Play on another device | Play on... sends what plays here, or a title, to another device (handed over at its place) | all | Android app | RemoteScreens.kt, App.kt | Not yet |
| Play on another device: list other signed-in devices (name, owner, status line, online/offline) and start the current video or music there ("Play here") or move what is playing here to it ("Move here", stops it here) | Offline devices greyed for about half a minute; queue carried if the other device supports it | iPhone, iPad, Vision Pro, Mac, Apple TV | Apple app | apple/App/RemoteViews.swift | Not yet |
| Play on another screen | "Play on…" from More menu; sends the playing video to another device; "Stop here" on source device | all | Android app | player/RemoteHub.kt, net/remote/RemoteTarget.kt | Not yet |
| Play-on button on the video player (icon) and on title pages ("Play on…" in a menu on a compact row) and "Play on…" on the music player's More menu | Shown only when remote control is on for this account | iPhone, iPad, Vision Pro, Apple TV, Mac | Apple app | apple/App/RemoteViews.swift | Not yet |
| Queue on a remote device: list of the queued titles, tap to jump, "playing now" marker | Shown only when more than one item is queued | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote audio track and subtitle choice menus; subtitles can be turned Off | Track list from the other device | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote button in the player | Remote button shown in the player; Remote style Floating or In control bar | all | Android app | VideoPlayer.kt | Not yet |
| Remote command failures | Words for refused commands, from the device's reason or the server's | all | Apple kit | WittyKit/RemoteProtocol.swift | Not yet |
| Remote control of navigation keys | Navigate keys sent to the device (arrow, Home, back, media) | all | Android app | player/RemotePlayers.kt | Not yet |
| Remote control of this device | Settings row "Remote control" (native): "Let other devices control this one" (phones, tablets or browsers can play, pause, skip or lower volume here) | Desktop | Desktop app | shared/data/settingsmenu.json (remoteControl), shared/data/strings.en.json (letOthersControl) | Not yet |
| Remote control offered only when the server enables it and this profile may use it; this device appears to other devices with its name and platform (phone, tablet, Apple TV) | Device name; platform phone/tablet/TV; media kinds and features limited to what the server accepts | all | Apple app | apple/App/RemoteHub.swift, apple/App/RemoteDevice.swift | Not yet |
| Remote control pad: directional pad (Up, Down, Left, Right, Select), Back, Home, Menu, Play/Pause; on phone/tablet a swipe surface and tap to select | Keys: up, down, left, right, select, back, home, menu, playpause | iPhone, iPad, Vision Pro, Mac, Apple TV | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote control panel | Device status ("Playing …", "Paused: …", "Loading …", "Nothing playing", "Not connected"); commands with errors such as "Sign in again", "feature turned off", "device is busy" | all | Android app | player/RemoteController.kt, net/remote/RemoteRules.kt, net/remote/RemoteTarget.kt | Not yet |
| Remote control screen for another device: title and poster, status (Playing, Paused, Buffering, Not connected, Nothing playing), who owns it | Shows "Playing something" when hidden from this account | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote for one device | Transport (play, pause, seek); volume steps with Mute or Sound on; tracks; speed; keys on TV; touch pad on touch screens | all | Android app | RemoteScreens.kt | Not yet |
| Remote keys accepted from another device: Back, Menu (close the player or panel, else go back, else Home), Home, Play/Pause; arrow keys drive the Apple TV focus, or in a video Left/Right skip back/forward 10 seconds and Select plays or pauses | Keys: back, menu, home, playpause, left, right, up, down, select | all | Apple app | apple/App/RemotePlayers.swift | Not yet |
| Remote playback speed menu | Speed list from RemoteLook.rates; current marked | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote seek: drag a position bar, with elapsed and total time | Slider on phone/tablet/Mac; progress strip on Apple TV | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote transport: Play/Pause, Stop, Back 10 seconds, Forward 10 seconds, Previous and Next (when queue) | Capability-dependent buttons | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote volume: mute/unmute; slider on phone/tablet, Quieter/Louder keys on Apple TV (10% steps) | Volume 0–100% | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| Remote-control settings for a device: presets for start position, audio and subtitle track carried into a command-started video | — | all | Apple app | apple/App/RemoteHub.swift | Not yet |
| Reports this device's state to controllers (screen, status, position, duration, speed, volume, mute, track lists, queue) | Automatic, rate-limited | all | Apple app | apple/App/RemotePlayers.swift | Not yet |
| Send an item to a device (cast) | Play a queue from an index with a chosen start place and track | all | Apple kit | WittyKit/RemoteProtocol.swift | Not yet |
| Settings rows: "Let other devices control this one" switch (Apple TV: a button), "Remote control" (opens the devices list), "Watch party" row | Remote controls only shown when remote control is available | all | Apple app | apple/App/RemoteViews.swift | Not yet |
| TV remote keys | Up, Down, Left, Right, Select, Home, Menu, Back and volume keys | Android TV | Android app | RemoteScreens.kt | Not yet |
| Your remote devices | You, Remote control: every device the account may steer; open each remote | all | Android app | RemoteScreens.kt, YouScreens.kt | Not yet |

### Watch together

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Accept or decline a party invitation | Accept / decline a room invite | all | Android app | player/RemoteHub.kt | Not yet |
| Host controls: make another person host, remove a person from the party, change "Everyone can play, pause and seek" and "Wait for everyone" | Per-person menu (Make host, Remove) | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Invite people from this server to the party (listed as Invite / Invited) | Only when the host can list profiles | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Join a party | Type the code (letters and digits, capitals, spaces and dashes ignored; two halves shown); join from list of rooms invited to or already seated in | all (Apple TV uses a code pad) | Apple kit | WittyKit/SyncPlay.swift, WittyKit/InputRules.swift | Not yet |
| Join a party by typed code or from the list of open parties; sitting back down in a party after the app was closed (seat kept about two minutes) | Join by code or by room | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Not yet |
| Join a party by typing its code (letters and numbers, length set by server; Apple TV uses an on-screen letter pad) or from "Your watch parties" (Go back in / Join) | Code boxes; wrong-code shake | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Join a watch party | Join by code or invitation | all | Android app | PartyScreens.kt | Not yet |
| Leave a party; the host can end it for everyone | Leave; End party (host only) | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Not yet |
| Leave or end a party | Leave (seat kept for two minutes); host or administrator ends it for everyone; party over messages | all | Apple kit | WittyKit/SyncPlay.swift | Not yet |
| Leave party; End party for everyone (host, with confirmation) | Confirmation dialog | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Party control | Host only, or everyone can play and pause | all | Apple kit | WittyKit/SyncPlay.swift | Not yet |
| Party ends for everyone when it is over; the closing reason shown | Message from the server | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Not yet |
| Party invitations | Invitation banner over any screen with Accept and Decline | all | Android app | PartyScreens.kt | Not yet |
| Party members and queue | Members list with "You"; queue of items with next up | all | Apple kit | WittyKit/SyncPlay.swift | Not yet |
| Party panel | People list; Queue; How it runs (host settings); Leave; End for everyone; Go back in | all | Android app | PartyScreens.kt | Not yet |
| Party playback rules | Host setting: Everyone can play, pause and seek, or only the host; Wait for everyone (pauses for anyone still loading, up to 15 seconds) | all | Android app | PartyScreens.kt | Not yet |
| Party players keep in step: clock sync, small speed nudges and jumps when far behind; players pause and play together; a stall waits for others | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Not yet |
| Party queue | Play now; Move up; Move down; Take out; Previous; Next; Play on another device | all | Android app | PartyScreens.kt | Not yet |
| Party queue: tap an item to jump to it (host or allowed viewers); "Watch this in the party" adds the current title | Queue list with playing-now marker | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Party room screen: large party code with Copy (phone/tablet), people with Host and You badges and their state, drift line ("In step" or seconds behind/ahead) | Copy the code button | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Party steers this player: playback follows the party's position, and a player that drifts is pulled back; leaving the party is announced | Drift shown for the room panel | all | Apple app | apple/App/RemoteHub.swift | Not yet |
| Party sync | Players follow the server's clock; small drift nudged, large drift jumped; waits for members still loading; member states ready, loading, buffering, lagging, away, blocked | all | Apple kit | WittyKit/SyncPlay.swift | Not yet |
| Start a watch party | From a film or episode: start one, with a name (optional) | all | Android app | PartyScreens.kt | Not yet |
| Start a watch party | From a title or from an episode with the rest of its season as the queue; party code shown | all | Apple kit | WittyKit/SyncPlay.swift | Not yet |
| Start a watch party from a title: name it, everyone can play/pause/seek (or host only), wait for everyone when someone stalls; whole-season option that queues the rest of the season | Switches: Everyone can play/pause/seek; Wait for everyone; Carry on with rest of season | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Start a watch party from a title: party shared with people on the same server; the host's play, pause, seek, speed and next are followed by everyone | Start options via SyncStart (see party views) | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Not yet |
| Viewers without control are told only the host can do this; a viewer's own play/pause/seek is sent to the party when allowed | "Only the host can do that" notice | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Not yet |
| Watch parties turned off | Message when turned off for the profile or the server | all | Android app | PartyScreens.kt | Not yet |
| Watch parties turned off message (administrator setting) | Message only | all | Apple app | apple/App/WatchPartyViews.swift | Not yet |
| Watch party | Start a watch party from More menu (movies only); join; host or guest; play/pause/seek sync across people; "Catching up" and "Loading"/"Buffering" status; "Leave" with "You left the watch party"; "Stay in step" follows room; "Can't watch this one" when account can't watch | all | Android app | player/WatchParty.kt, net/syncplay/*.kt, player/PlayerScreen.kt | Not yet |
| Watch party | Settings row "Watch party" (native) on the server's sharing page, when parties are on | Desktop | Desktop app | shared/data/settingsmenu.json (watchParty) | Not yet |
| Watch party button on the player (people icon, filled when in a party, shows member count) and on title pages | Shown only when the server supports watch parties and the item is playable | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/RemoteViews.swift | Not yet |
| Watch party from the player's menu (Apple TV "Watch party" item) | Opens the party sheet | Apple TV, iPhone, iPad | Apple app | apple/App/RemoteHub.swift | Not yet |
| Watch party panel | Panel beside the picture (party list, members, leave) | all | Android app | ui/PartyPanel (referenced from player/PlayerScreen.kt) | Not yet |

### Settings

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Activity (background tasks) | Tasks by library; pause, resume, cancel, retry; finished tasks (all or only failed) | all | Apple kit | WittyKit/ServerPages.swift, WittyKit/WittyClient.swift | Not yet |
| Appearance: looks and themes | Built-in themes: default, midnight, cinema, evergreen, oled, light, paper, contrast, aeroday, aeroaurora, aeromeadow, aerosunset, cable, satellite, teletext; own imported themes by name (up to 26 MB); look choice; "Choose another server" | all | Apple app | App/AppearanceViews.swift, App/LookKit.swift | Not yet |
| Apple TV colour choice by swatches suited to each colour kind (backgrounds, text, borders, accents), plus "The theme's" to clear | Preset swatches per kind (background, text, border, accent) | Apple TV | Apple app | apple/App/PersonalColoursView.swift | Not yet |
| Automatic skip choices | Per kind: Recaps, Intros, Adverts, Other parts someone named, Previews, Credits; file-level auto skip | all | Android app | player/ExtrasPrefs.kt, player/SkipRules.kt | Not yet |
| Automatic theme follows device | Theme set to Automatic follows device light or dark | all | Android app | YouScreens.kt, App.kt | Not yet |
| Away from home (From away screen) | Settings row, when reaching this server away from home is possible: shows how it is reached now, state Ready / Not set up / Off, the device's name on the server's list; Stop connecting away from home (asks first) or Connect away from home again | Desktop | Desktop app | shared/data/settingsmenu.json (away), desktop/main.js (awayInfo, awayChoice) | Not yet |
| Change password | Current password, new password, repeat new password; password-too-short and passwords-differ errors | all | Android app | YouScreens.kt | Not yet |
| Game settings | Quick save slot number; touch controls show/hide; "Defaults only" option; consoles and cores on the website | iPhone, iPad, Apple TV | Apple app | App/GamePlayer.swift, App/GamePage.swift | Not yet |
| Grouped settings lists with coloured icon tiles, values, detail text, "This device" badge and destructive rows in red | Row kinds: value, detail, badge, chevron, destructive | all | Apple app | apple/App/SettingsKit.swift | Not yet |
| Karaoke voice and Mix defaults | Voice levels saved per person and server; Sing never kept for another day | all | Apple kit | WittyKit/KaraokeStems.swift, WittyKit/VoiceFx.swift | Not yet |
| Layout settings and modules | Layout (see Home); module settings choices | all | Apple app | App/LayoutEditor.swift, App/LayoutModulesSettings.swift | Not yet |
| Legal notices | Short notices with links to the Legal page | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Not yet |
| Licences | Licences text page | all | Android app | Shell.kt | Not yet |
| Licences | Native row "Licences" showing the licence list | Desktop | Desktop app | shared/data/settingsmenu.json (licences), shared/data/NOTICE.txt | Not yet |
| Licences screen listing open-source licence notes (plus connect-from-away library notices when available) | Read-only text | all | Apple app | apple/App/Shell.swift | Not yet |
| Live TV settings: channel sets, channels per page, Look (theme, preview, logos), Help | Look panel: theme choice, preview on/off and size, preview sound, logos; channels per page from the Channels menu | Android TV | Android app | tv/TvSheets.kt, net/TvLook.kt, tv/TvGuide.kt | Not yet |
| Logs and diagnoser pages on the server | Server log and diagnoser pages reached through the server's website (administrator) | all | Android app | OnAComputer.kt | Not yet |
| Module settings | Each module's settings page: switches, choice chips, number with minus and plus, secret fields, text fields, read-only info; changes saved as made; refusal keeps old value and says why | all | Android app | ModuleSettingsScreens.kt | Not yet |
| Module settings | Settings from installed modules shown in app | all | Android app | net/ModuleSettings.kt | Not yet |
| Modules menu entries | Module pages added to the menus | all | Apple kit | WittyKit/ShellLook.swift, WittyKit/Models.swift | Not yet |
| Music and sound settings | Gapless, crossfade, ReplayGain, equaliser, visualizer, shuffle interval, karaoke voice settings (see Playback) | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPanels.swift, App/MusicShowViews.swift | Not yet |
| Name and logo | Server name; logo upload; mark kind (Letter, Initials, Your own, Logo); colour (fixed or follows theme) | all | Apple app | App/BrandEditor.swift | Not yet |
| Name and logo (brand editor) | Native row "Name and logo" for admins (part app.brand-editor) | Desktop | Desktop app | shared/data/settingsmenu.json (nameAndLogo) | Not yet |
| Notices | Server notices page | all | Android app | App.kt | Not yet |
| Notification choices | Choose which kinds to receive: new episodes, recordings, failed scans, module updates, server updates, and more | all | Apple kit | WittyKit/Notes.swift | Not yet |
| Notifications: choose kinds | New episodes; Recordings (finished or failed); Failed scans; Module updates; Server updates; on or off | Android phone, Android tablet | Android app | net/Notes.kt, AndroidManifest.xml (POST_NOTIFICATIONS) | Not yet |
| Personal colour picker on phone, tablet and Mac: system colour picker per colour | System colour picker | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PersonalColoursView.swift | Not yet |
| Picture-in-picture and rotation settings | Playing here: which parts skip automatically; artwork may move; canvas caption | all | Android app | YouPlaying.kt | Not yet |
| Playback quality preset for live TV | Auto quality with ladder limits | Android TV | Android app | net/LiveAuto.kt | Not yet |
| Playback settings | Maximum speed from server; streaming mode; viewer choices | all | Apple kit | WittyKit/PlayerLook.swift | Not yet |
| Profiles and limits are applied by the server everywhere; admins see everyone, others see only the Kids profiles they look after | — | all | Apple app | apple/App/ProfileSettings.swift | Not yet |
| Recording options (keep, start early, end late) | Chosen per recording; choices listed under Recording options (see Live TV row) | Android TV | Android app | net/GuideSets.kt, tv/TvRecordOptions.kt | Not yet |
| Remember per server and per person | Stream and sound choices kept on the device; live-TV channel set chosen per server and account | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/SoundLook.swift | Not yet |
| Remote access (away from home) setup | Connect a device with a code or QR code; remove a device from the remote list | all | Apple kit | WittyKit/PeerRoute.swift, WittyKit/PeerConnect.swift | Not yet |
| Remote and "Let other devices control" | On/off choice | all | Android app | player/RemoteHub.kt | Not yet |
| Saved servers first | Switch: saved servers listed before found ones | all | Android app | ConnectScreens.kt, ServerScreens.kt | Not yet |
| Saved servers preferences | "Saved servers first" toggle; "Show saved servers first"; "Removing old servers" (stale days); "Remove all servers" | all | Apple app | App/ManageServersViews.swift | Not yet |
| Server details | Server fingerprint; Change server; Sign out | all | Android app | YouScreens.kt, ConnectScreens.kt | Not yet |
| Server name and mark (administrators) | Name up to 80 characters; each letter coloured (text, accent, theme token, fixed colour or gradient); bold; presets (for example rainbow); mark for small spaces: letter, initials, text or image; logo PNG or JPEG up to 2 MB (16 to 4096 px); back to app icon; contrast warnings | all | Apple kit | WittyKit/BrandEditing.swift, WittyKit/BrandAPI.swift | Not yet |
| Server settings on the server's website | Settings pages opened in the web view; on TV a QR card to open the page on a computer or phone | all | Android app | OnAComputer.kt, YouScreens.kt, App.kt | Not yet |
| Servers on this device | Settings row opens the list of remembered servers (Manage servers); Remove and Back to server | Desktop | Desktop app | shared/data/settingsmenu.json (servers), desktop/main.js (settings-open) | Not yet |
| Settings for installed modules | Each module's settings page with rows; secrets never shown; server rows for administrators | all | Apple kit | WittyKit/SDUI/SDUIModules.swift | Not yet |
| Settings menu | Groups and rows drawn from server; rows show when the condition holds (not TV, notOff, etc.); TV rows open a card or are desktop-only | all | Android app | net/SettingsMenu.kt, net/ModuleSettings.kt | Not yet |
| Settings menu | Groups and rows as the Android app and web order them | all | Apple kit | WittyKit/SettingsMenu.swift | Not yet |
| Settings rows the app adds to the server's Settings page | Rows added only on the desktop: Servers on this device, Away from home, This app's log; shown only on the server page reached in this app | Desktop | Desktop app | desktop/preload.js (settings), desktop/main.js (settings-info) | Not yet |
| Settings screen with title, description and a width cap on large screens | Phone full width; Apple TV up to 1100 pt | all | Apple app | apple/App/SettingsKit.swift | Not yet |
| Settings-style screens pushed from the navigation stack: notices, logs, names, password, two-step sign-in, devices, sign in on TV, family, theme, away-from-home, servers, media extras, personal colours, modules, layout editor, brand editor, module settings, top menu | Each is a settings screen (see the Settings rows in other files) | all (top menu: Apple TV) | Apple app | apple/App/Shell.swift | Not yet |
| Show or hide settings TV-only rows | Rows marked desktop-only are hidden on TV | Android TV | Android app | net/SettingsMenu.kt, net/TvLevels.kt | Not yet |
| Signed-in devices | Active now list; Sign out this device (confirmation); Sign out other devices (confirmation) | all | Android app | YouScreens.kt | Not yet |
| Sound panel | Volume; mute; equaliser; leveling; crossfade; gapless | all | Apple kit | WittyKit/SoundLook.swift | Not yet |
| Sound settings | Equaliser preset (Flat, More bass, More treble, Clear voices, Classical, Quiet room, Speech); loudness levelling (Off, Each song the same, Keep each album's balance); crossfade; pitch shift | all | Android app | player/SoundRules.kt, player/SoundShaper.kt, player/Crossfade.kt | Not yet |
| Streaming choice (video) | Stream mode: auto or other choice kept per device | all | Android app | player/ViewPrefs.kt | Not yet |
| Subtitle size | Small, Medium, Large, Extra large | all | Android app | player/ViewPrefs.kt | Not yet |
| This app's log | Settings row opens the logs folder | Desktop | Desktop app | shared/data/settingsmenu.json (appLog), desktop/main.js (openLogs) | Not yet |
| Two-step sign-in | Turn on (scan QR key or type key; code check; codes left); turn off with confirmation; open the server's page instead when unavailable | all | Android app | YouScreens.kt | Not yet |
| Typeface set | Typeface sets: System, Rounded, Humanist, Serif, Mono; Dynamic type sizes; "Free to choose" | all | Apple app | App/LookKit.swift, App/Kit.swift | Not yet |
| Version tag | "WittyMediaServer" version and stage (for example ALPHA) on every page | all | Apple kit | WittyKit/ShellLook.swift | Not yet |
| You tab rows | Profile; account (username, password, two-step); this device (names, theme, top menu, look, playing here, from away, devices); this server (server admin pages, Change server, Sign out); Notices; Log; Licences | all | Android app | YouRules.kt, YouScreens.kt, Shell.kt | Not yet |
| Your account settings | Names, username, password, two-step sign-in, sign-in devices, own colours | all | Apple kit | WittyKit/Account.swift | Not yet |
| Your colours (personal theme colours): change any theme colour just for you, grouped, following you to every device | Per-colour row shows "Yours" or "The theme's" and its hex value; Save; Reset per colour; Reset all (back to the theme's colours) | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PersonalColoursView.swift | Not yet |

### Accessibility

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Activity button and task rows labelled for VoiceOver with the task state | Labels | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Not yet |
| Colour-contrast refusal: the server refuses a colour pair that is too close, and shows which pair, how far apart and what is needed; nothing is saved | Refusal notes per colour pair | all | Apple app | apple/App/PersonalColoursView.swift | Not yet |
| Contrast checks | Brand colour and personal colour changes refused when text is hard to read | all | Apple kit | WittyKit/BrandEditing.swift, WittyKit/Theme.swift | Not yet |
| Focus memory | Returns to the last item used in each group and zone | all | Apple kit | WittyKit/InputRules.swift, WittyKit/SDUI/SDUIFocus.swift | Not yet |
| Focus ring and large targets on TV | Focus ring, scaled buttons, minimum target size | Android TV | Android app | tv/TvStyle.kt, ui (referenced) | Partly: ring is a line around the focused node, heavier with contrast; sizes of targets are the page's |
| High contrast and forced colours | CSS for prefers-contrast: more and forced-colors: active; High contrast theme | Desktop | Desktop app | shared/connect/connect.css, shared/data/themes.json | Partly: increase contrast (and Windows, GNOME high contrast) gives plain borders and a heavier ring; no High contrast theme |
| Keyboard focus and Escape | Focus always visible; Escape or GoBack goes back a screen; Escape on the title bar returns focus to the page | Desktop | Desktop app | shared/connect/connect.js, desktop/titlebar/titlebar.js | Partly: Escape and Backspace go back a page, to the page as it was left. The title bar has no place yet |
| Keyboard shortcuts for moving layout items | Left, right, up, down arrows; Return to drop; Escape to cancel | Mac, iPad (hardware keyboard) | Apple app | App/LayoutEditor.swift | Not yet |
| Keyboard shortcuts sheet listing every player shortcut; game controllers and TV remotes work (D-pad moves, A or OK chooses, B goes back) | Shown from the player | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PlayerRemote.swift | Not yet |
| Keyboard shortcuts: Cmd+K, Ctrl+K, Cmd+F open Search; Ctrl+[ and Ctrl+] move to previous/next tab; Cmd+[ goes Back | Shortcuts (iPad/Mac keyboard) | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellShortcuts.swift | Not yet |
| Keys and key legend | Select, arrows, Options, Long OK, Ctrl letters; legend shown with a pad or remote in use | all | Apple kit | WittyKit/InputRules.swift | Not yet |
| Large TV layout | TV mode connect screen sized for across the room (words on the left, actions on the right); larger type on the server's TV mode address | Desktop (TV mode) | Desktop app | shared/connect/connect.js (tv class), shared/connect/connect.css, desktop/tv.js (tenFootAddress) | Not yet |
| Layout editor described by spoken words | Spoken words for each move ("Arrows move it between its places", "OK drops it", "Back puts it back") | all | Android app | net/LayoutEditor.kt | Not yet |
| Layout editor with keys | Pick up, move with arrows, drop or cancel; drags with a finger work too | all | Android app | LayoutEditorScreen.kt | Not yet |
| Profile tiles and server cards read aloud with name, Kids/Guest status, Last used and stale state; headings marked for VoiceOver | — | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Rail menu opens on hover, or from the "." key; Escape closes the drawer, then the rail | Keyboard shortcut "." (open/close), Escape (close) | Mac, iPad with keyboard | Apple app | apple/App/ShellFrame.swift | Not yet |
| Reduce Motion | Visualizer calm mode follows the system setting or is set on or off; canvas video held still when wanted | all | Apple kit | WittyKit/SoundLook.swift, WittyKit/MediaCanvas.swift | Partly: read from the system; nothing animates yet, so nothing is held still |
| Reduce Transparency and modest devices | Fewer effects (glass, gloss, glow, texture, bevel) a step lower; only first scene layer drawn | all | Apple kit | WittyKit/ExperienceLook.swift | Not yet |
| Reduced motion | Follows the system's animation setting: no focus grow, no slide, no pop; scroll jumps; screens dim instead of moving | all | Android app | App.kt, Controls.kt, ExperienceFrames.kt, Karaoke.kt, NowPlayingPanels.kt | Not yet |
| Reduced motion | Live album canvas off when reduce-motion is on | all | Android app | player/CanvasRules.kt | Not yet |
| Reduced motion | Wrong-code shake skipped when reduced motion is set; CSS for prefers-reduced-motion | Desktop | Desktop app | shared/connect/connect.js (reduceMotion), shared/connect/connect.css | Not yet |
| Reduced transparency and reduced motion honoured; low-power mode lightens visuals on iOS | Reduce transparency, reduce motion, Low Power Mode (iOS only) | all | Apple app | apple/App/WittyMediaApp.swift | Partly: reduce motion is read; reduce transparency and Low Power Mode aren't |
| Reduced-motion and text scaling | Scale factor on small pills and labels; Dynamic type through PageType sizes | all | Apple app | App/PageKit.swift, App/Kit.swift | Not yet |
| Remote and controller input labels | Key legend shows OK, Back, Menu, Search (remote); Enter, Esc, Options, Search (keyboard); tap hides legend | all | Android app | net/InputRules.kt, MainActivity.kt | Not yet |
| Remote and keyboard focus | Focus starts on the right control per screen; focus remembered when returning; Back and Options keys mapped; Up from the top of a page goes to the bar (TV) | all | Android app | KeyActions.kt, WindowClasses.kt, WebPlayer.kt, TvTabs.kt | Not yet |
| Remote and pad focus | Zones: Stage, Bar, Dock, layer; Back goes layer, then Dock, then Stage, then Bar, then Home; Page Up and Page Down; jump to a letter in long lists | Apple TV, iPad, Mac | Apple kit | WittyKit/InputRules.swift, WittyKit/SDUI/SDUIFocus.swift | Not yet |
| Remote-control focus for layout moves | Press to pick up, then move with arrows; Press to drop | Apple TV | Apple app | App/LayoutEditor.swift | Not yet |
| Screen reader announcements and labels | Live region announces each screen title; labels on icon buttons, code boxes spoken in words, PIN spoken digit by digit | Desktop | Desktop app | shared/connect/connect.js (announcer, aria-label), shared/connect/index.html | Partly: new screens announced politely, errors live; no PIN countdown yet; no screen reader tried |
| Screen reader labels | Every control named; announcements when a player's skip appears and when layout moves are made; live regions; headings; merged code-entry description | all | Android app | SkipOverlay.kt, LayoutEditorScreen.kt, SignInKit.kt, Kit.kt | Partly: every control named, lists and places, new screens and alerts announced; none of the player's or layout editor's; no screen reader tried |
| Screen reader labels | Battery readings spoken; cards read in order; Markdown links read by their text; scene and bonus names spoken; "Play scene N" and similar | all | Apple kit | WittyKit/Battery.swift (WittyKit/Batteries.swift), WittyKit/SDUI/SDUIMarkdown.swift, WittyKit/SDUI/SDUIScreen.swift, WittyKit/TitlePage.swift | Not yet |
| Screen reader labels on controls | Labels: Position "x of y", "Playing now", "In use", "Selected", "Next episode in N seconds", "Back 10 seconds", "Forward 10 seconds"; live announcements for changes | all | Android app | player/PlayerScreen.kt, tv/TvGuide.kt, net/LayoutEditor.kt | Not yet |
| Search announces the result count to assistive tech ("Nothing found" or "N found") | Announcement | all | Apple app | apple/App/ShellParts.swift | Not yet |
| Subtitle size and video controls | Subtitle size S / M / L / XL; controls shown on any touch | all | Android app | VideoPlayer.kt | Not yet |
| Subtitle text size and system caption style | Four sizes; subtitles keep system caption style | all | Android app | player/PlayerScreen.kt, player/ViewPrefs.kt | Not yet |
| Text size | Text roles sized from the default text size; lines per text part; long text cut with an ellipsis | all | Apple kit | WittyKit/SDUI/SDUILayout.swift, WittyKit/SDUI/SDUIScreen.swift | Partly: follows the system's text size (Apple, Android, Windows, GNOME, KDE; not macOS), up to twice; lines per text part are the page's |
| Touch-sized targets | CSS for hover:none (touch) layouts | Desktop | Desktop app | shared/connect/connect.css | Not yet |
| TV focus ring and text | Focus ring colour, stronger text at distance, hero scrim strength | Apple TV | Apple kit | WittyKit/Theme.swift, WittyKit/TvGeometry.swift | Partly: ring is a line, heavier with contrast; ring colour is the theme's; no stronger text at distance |
| VoiceOver labels on controls and rows | Labels on play, skip, queue, layout and rows; "Less" / "More"; "Move \(name)" for accessibility; "unread" notes label | all | Apple app | App/Kit.swift, App/LayoutEditor.swift, App/NotesViews.swift, App/MusicShowViews.swift | Partly: cards and rows named with their place; no Less/More or Move |

### Notifications

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Bell list | Each profile's notifications, unread count, link to the page each one is about | all | Apple kit | WittyKit/Notes.swift | Not yet |
| Choose what you are told about | Toggle per notification kind ("What you're told about") | all | Apple app | App/NotesViews.swift | Not yet |
| Clear one notification | "Clear <title>" per note | all | Apple app | App/NotesViews.swift | Not yet |
| Download notifications | System notification when a download is done | all | Android app | WebPlayer.kt | Not yet |
| Mark notifications read | Mark some or all; read ones removed from unread count | all | Apple kit | WittyKit/Notes.swift | Not yet |
| New server notifications in the phone's own list | Notifications shown while app is open; off until turned on | Android phone, Android tablet | Android app | net/Notes.kt, AndroidManifest.xml | Not yet |
| Notifications | None in the desktop code (no system notifications); server's Notifications settings page is shown in the app | Desktop | Desktop app | shared/data/settingsmenu.json (notifications) | Not yet |
| Notifications list | "Notifications, N unread"; "Mark all read"; "Clear all"; "Show more"; "Nothing new"; "New episodes, finished recordings and updates show up here." | all | Apple app | App/NotesViews.swift | Not yet |
| Notifications page | Notifications from your server; Mark all read; Clear all; Show more; Nothing new; read or unread per item | all | Android app | Notes.kt | Not yet |
| Notifications tab | Notifications tab with unread count (phone and TV) | all | Android app | Shell.kt, TvTabs.kt | Not yet |
| On this phone choices | Choices for what to notify about on this device (toggles) | all | Android app | Notes.kt | Not yet |
| Reminder alert on TV | Alert when a reminded programme starts | Android TV | Android app | tv/TvRecordings.kt (TvReminderAlert), tv/TvStores.kt | Not yet |
| Reminder for a programme | Comes up before it starts | all | Apple kit | WittyKit/GuideRules.swift | Not yet |
| Screen time warnings | Shown on screen at 10, 5, 2 and 1 minutes left | all | Apple kit | WittyKit/Household.swift | Not yet |
| Skip notice with Undo | Said for a few seconds after an automatic skip, with a way back | all | Apple kit | WittyKit/MediaSkips.swift | Not yet |
| Tap notification to open now playing | Tap opens the player's own screen | Android phone, Android tablet | Android app | MainActivity.kt (OPEN_NOW_PLAYING), player/ListeningService.kt | Not yet |
| Watch party and news overlay | Hub's news line over every screen; invitation banners | all | Android app | PartyScreens.kt | Not yet |

### System integration

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Android TV home screen channel and Watch Next | App publishes a channel and Watch Next entries; card opens the title or plays it on the server signed in | Android TV | Android app | data/TvHome.kt, MainActivity.kt | Not yet |
| Android TV Top Shelf | Shown only when the server enables the Top Shelf feature (sdui-topshelf), on TV | Android TV | Android app | App.kt | Not yet |
| Background audio with foreground service | Music keeps playing with screen off and app left | all | Android app | player/ListeningService.kt, AndroidManifest.xml | Not yet |
| Background sound | Playback keeps sound while in background; video does not play behind the lock screen | iPhone, iPad, Mac | Apple kit | WittyKit/PlayerTouch.swift, WittyKit/PeerManager.swift | Not yet |
| Camera | Camera permission for QR scanning (asked only when needed) | Android phone, Android tablet, Android TV | Android app | QrScanner.kt, ConnectScreens.kt | Not yet |
| Clipboard | Copy the connection check details; Copy invite | all | Android app | ConnectCheckScreen.kt, AwayScreens.kt | Not yet |
| Double-click title bar | Mac: follows System Settings (Zoom, Minimize or none); other systems: maximise or restore | Desktop | Desktop app | desktop/mac.js (doubleClickAction), desktop/titlebar/titlebar.js | Not yet |
| Downloads and external links | Web and mail links open in the system's browser or mail app (5 per 30 s); other links are refused; the server page can only save from its own address | Desktop | Desktop app | desktop/main.js (openOutside), desktop/guards.js (outsideAddress) | Not yet |
| FreeBSD start script and uninstall | Starts in the system's Electron; plays sound through a sound server, starting one if needed; uninstall with --uninstall | Desktop | Desktop app | desktop/build/freebsd/wittymediaclient.sh, desktop/build/freebsd/uninstall.sh | Not yet |
| Full screen | Window full screen (Mac menu); HTML full screen for video | Desktop | Desktop app | desktop/main.js (layout), desktop/mac.js | Not yet |
| Fullscreen Karaoke | Hides system bars during karaoke; swipe to show them | Android phone, Android tablet | Android app | Karaoke.kt | Not yet |
| Guide key on remote | Guide key invokes a registered handler (what it opens is set by the app's guide handler, not in these files) | Android TV | Android app | MainActivity.kt | Not yet |
| Help menu | Manage servers…, Away from home… (when offered), Open logs folder, Copy diagnostic info; note "F6 moves between the page and this bar" | Desktop | Desktop app | desktop/main.js (showHelpMenu) | Not yet |
| Helper program for away-from-home connections | Bundled helper started for connections away from home; missing helper gives a message to reinstall | Desktop | Desktop app | desktop/p2p.js (helperPath), desktop/scripts/build-wittyconnect.mjs | Not yet |
| Links into the app | Server links open the matching screen: home, library, detail, album, artist, settings section, profiles, guide, live player, reader, now playing, pair, collections, downloads, share, play on, watch party, remote, help | all | Android app | App.kt | Not yet |
| Links into the app | wittymedia item or route links open a screen (sign-in first if needed); pairing links from QR codes | all | Apple kit | WittyKit/DeepLink.swift, WittyKit/Pairing.swift | Not yet |
| Linux packages | .deb, .rpm, Flatpak, Snap; desktop entry and mime database updated on removal | Desktop | Desktop app | desktop/package.json, desktop/scripts/package-snap.mjs, desktop/build/linux/after-remove.sh | Not yet |
| Local network and shared app storage | Local network permission explained; shared app group for Top Shelf | all | Apple kit | WittyKit/ServerFinder.swift, WittyKit/TopShelf.swift | Not yet |
| Logo for light or dark look | Logo variant chosen for the page colour | all | Apple kit | WittyKit/LogoLook.swift | Not yet |
| Mac menu bar | App menu, Edit, View (Actual Size Cmd+0, Zoom In Cmd+Plus or Cmd+=, Zoom Out Cmd+-, full screen), Server (Change server, Manage Servers…, Away from Home…), Window, Help (Open logs folder, Copy diagnostic info) | Mac | Desktop app | desktop/mac.js (menu) | Not yet |
| Mac window buttons | Red, yellow and green buttons in the app's own title bar; hidden with the bar when a video fills the window | Mac | Desktop app | desktop/mac.js, desktop/main.js (layout) | Not yet |
| macOS uninstaller command | Lists what it found and asks before removing; keeps settings, sign-ins, logs and caches; --dry-run lists only | Mac | Desktop app | desktop/build/mac/Uninstall WittyMediaClient.command | Not yet |
| Media session for system controls | Now-playing card, media keys, voice control, headphone buttons | all | Android app | player/PlayerScreen.kt, player/ListeningService.kt | Not yet |
| Controllers with A and B swapped | Buttons from a controller whose maker swaps A and B mapped to the matching keys | all | Android app | MainActivity.kt, net/InputRules.kt | Not yet |
| Open help, licences and logs | Help sheet; "Licenses of what this app ships" (notices); "Logs" (from You) | all | Apple app | App/HelpSheet.swift, App/AppModel.swift | Not yet |
| Open links in the browser | Web links that leave the server open in the browser (phone and tablet); no script bridge | Android phone, Android tablet | Android app | WebPlayer.kt, WhereToWatch.kt | Not yet |
| Open this on a phone or computer | "Open this on a phone or computer"; "This page is made for a phone, tablet or computer."; open in browser | iPhone, iPad, Mac | Apple app | App/ModulePages.swift, App/MediaSkips.swift | Not yet |
| Opens links from outside the app (scheme deep links) | Only Apple TV registers the URL scheme (for Top Shelf) | Apple TV | Apple app | apple/App/WittyMediaApp.swift | Not yet |
| PDF booklet from album | Album booklet opened in another app (PDF reader) | Android phone, Android tablet | Android app | AndroidManifest.xml, res/xml/shared_files.xml | Not yet |
| Permissions granted to pages | Full screen and clipboard write allowed for any page; pointer lock only for the server's address; camera, location and others refused | Desktop | Desktop app | desktop/moonlight.js (permissionAllowed), desktop/main.js | Not yet |
| Picture in picture | Film shrinks to a small window when Home is pressed | Android phone, Android tablet | Android app | MainActivity.kt, ui/Pip.kt | Not yet |
| Right-to-left and mixed text | Titles and file names kept in order in a right-to-left language | all | Apple kit | WittyKit/Bidi.swift | Not yet |
| Share | Share the connection check details; share a sign-in or away invite | Android phone, Android tablet | Android app | ConnectCheckScreen.kt, AwayScreens.kt | Not yet |
| Share and open a web link (no deep links) | No outside web link opens a screen; only the home-screen card can open a title | all | Android app | AndroidManifest.xml | Not yet |
| Single window | A second launch brings the one window to the front | Desktop | Desktop app | desktop/main.js (requestSingleInstanceLock) | Not yet |
| Siri Remote and AirPlay Now Playing | Now Playing info; "Watch the video" link | Apple TV, iPhone, iPad, Mac | Apple app | App/NowPlaying.swift, App/MusicPlayerUI.swift | Not yet |
| Siri, shortcuts, widgets | Not found in this code | — | Android app | — | Not yet |
| Title bar with window controls | Minimise, maximise or restore, close; Change server button shown when a server is in use; Help menu; path text for away connections | Desktop | Desktop app | desktop/titlebar/index.html, desktop/titlebar/titlebar.js | Not yet |
| Top Shelf (Apple TV) | Continue watching and Recently added rows; poster, wide or square pictures; progress bar; selecting opens the item, show, or plays it; signed-out clears the shelf | Apple TV | Apple kit | TopShelf/ContentProvider.swift, WittyKit/TopShelf.swift, WittyKit/SDUI/SDUIClient.swift | Not yet |
| Top Shelf entries cleared on forget | Top Shelf cleared when a server is forgotten or signed out | Apple TV | Apple app | App/ForgetServerModel.swift | Not yet |
| TV menu | Back to WittyMediaClient, Change server, Manage servers, Stop or Connect again away from home, Quit WittyMediaClient; arrows, OK, Back, or a controller (D-pad or left stick, A, B) | Desktop (TV mode) | Desktop app | desktop/titlebar/tvmenu.html, desktop/titlebar/tvmenu.js | Not yet |
| TV mode (Plasma Bigscreen or --tv) | Starts full screen with no title bar and the server's big-screen mode; --no-tv turns it off; Plasma Bigscreen detected by its session settings; Back at top level opens a TV menu | Desktop (TV mode) | Desktop app | desktop/tv.js, desktop/main.js (TV, openTvMenu) | Not yet |
| Wake from sleep reconnects away-from-home link | On resume the away connection is checked again | Desktop | Desktop app | desktop/main.js (powerMonitor resume) | Not yet |
| Web join and sign-in from a web page | Joining a server from a web address | all | Android app | net/WebJoin.kt | Not yet |
| Window size remembered | Size kept between runs (100 to 32768 px) | Desktop | Desktop app | desktop/main.js (createWindow), desktop/state.js | Not yet |
| Windows installer and uninstaller | Uninstall removes installed files; asks whether to remove settings (silent install keeps them unless /RemoveData); upgrades never remove them | Desktop | Desktop app | desktop/build/installer.nsh, desktop/build/after-pack.js | Not yet |
| Zoom the page | Zoom in, zoom out, actual size, in half steps (Mac menu or keys) | Mac | Desktop app | desktop/main.js (zoomPage), desktop/mac.js | Not yet |

### Away from home

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Automatic return to home server address | "Back on the server's own address" when back home | all | Android app | p2p/PeerManager.kt | Not yet |
| Away invite: create, share, join with code | "Create the invite", "Share the invite", "Show a QR code", "Works once. Send it the way you'd send a password."; invite time-limit (minutes); code from authenticator app | iPhone, iPad, Mac, Vision Pro | Apple app | App/AwayViews.swift | Not yet |
| Away status | Away: On or Off; At home now; Ready; Not set up; Not here; No way to connect | all | Android app | AwayScreens.kt | Not yet |
| Away-from-home connection | Connect away from home; Reach server away; Stop connecting from away; "This device can now reach its server from away"; "From away, peer to peer" | iPhone, iPad, Mac, Vision Pro | Apple app | App/AwayModel.swift, App/AwayViews.swift | Not yet |
| Away-from-home connection stays alive: network change is reported so the connection is re-established; the connection ends when signed out or left | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/PeerLibrary.swift | Not yet |
| Code for a TV away from home | A TV that shows a code: type or scan the code on the server page to sign it in | Desktop (server page) | Desktop app | shared/data/strings.en.json (awayCodeTitle, awayCodeScan) | Not yet |
| Connect away from home | Start or stop away connection; "Stop connecting from away" (confirmation); admin password to start; two-step code at start | all | Android app | AwayScreens.kt, App.kt | Not yet |
| Connect away from home (peer to peer) | Works through a private connection with nothing set up on the router; first found by the saved connection or an invite; stays signed in | Desktop | Desktop app | desktop/p2p.js, desktop/main.js (openTunnel, reachFromAway) | Not yet |
| Connect from away without opening a port | Automatic: home address first, then away; returns home by itself; stops when the screen leaves | all | Apple kit | WittyKit/PeerManager.swift, WittyKit/PeerRoute.swift | Not yet |
| Connect through a private network | Private connection status words: same network, direct, through a relay (with limits), reconnecting; server reached from away after waiting | all | Android app | net/PeerRules.kt, p2p/PeerManager.kt, p2p/PeerBridge.kt | Not yet |
| Connect to your server from away without opening it to the internet: device key created on this device, server enrolment by typed join code (code valid 15 minutes), connection state shown; "Away from home" server cards | Join code for a device with no keyboard; enrolment; connection states (online/offline paths); Apple TV uses a smaller memory budget | iPhone, iPad, Vision Pro, Apple TV (only in builds that include the connect-away library) | Apple app | apple/App/PeerLibrary.swift, apple/App/SignInKit.swift | Not yet |
| Connection ended in background and restarted when app becomes active again | Automatic (scene phase) | all | Apple app | apple/App/WittyMediaApp.swift | Not yet |
| Connection status text | Connecting, offline, local, direct or relayed; relay limits in Mbit/s and picture height in words | all | Apple kit | WittyKit/PeerConnect.swift, WittyKit/PeerManager.swift | Not yet |
| Invite a device | Settings page on the server creates an invite link (valid 15 minutes, once) shown as a QR code, copy, or share; admins type their password again | Desktop (server page) | Desktop app | shared/data/strings.en.json (awayInviteMake, awayInviteQr, awayAdminPassword) | Not yet |
| Lower quality from away | Start live TV at 720p and 3 Mbit/s until learned; robust streaming choice; canvas video held back on slow links | all | Apple kit | WittyKit/LiveAuto.swift, WittyKit/MediaCanvas.swift | Not yet |
| Make an invite | Make an invite; QR code and link; Copy or Share the invite (copied state); invite expires; invite ready message | all | Android app | AwayScreens.kt | Not yet |
| Notices on the licences screen for the away-from-home library | Shown only when that library is included | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/Shell.swift, apple/App/PeerLibrary.swift | Not yet |
| Path status in the title bar | Private connection · same network / direct / through a relay (with relay limits, such as 4 Mbit/s or 720p) / connecting / reconnecting | Desktop | Desktop app | desktop/p2p.js (pathWords), desktop/titlebar/titlebar.js (route) | Not yet |
| Reach a server that is not at home | When the home address fails, the app tries the away connection automatically, with a "Reaching your server away from home" screen | Desktop | Desktop app | desktop/main.js (startUp, openIfCompatible), shared/connect/connect.js (awayConnecting) | Not yet |
| Remember this server away | Saved servers reached through a private connection show "Private connection" | all | Android app | ConnectAnywhere.kt, SignInKit.kt | Not yet |
| Remote access devices list | Devices allowed to reach the server from away; remove device | all | Apple kit | WittyKit/PeerRoute.swift | Not yet |
| Remove a device from away access | "Only people you invite can join. You can end an invite or remove a device at any time." | iPhone, iPad, Mac, Vision Pro | Apple app | App/AwayViews.swift | Not yet |
| Stop or connect again away from home | Stop asks first and takes this device off the server's list; Connect away from home again puts it back on | Desktop | Desktop app | desktop/main.js (stopAway, startAway), shared/connect/connect.js (fromAwayScreen) | Not yet |
| Watch away with sign-in kept | Connection key kept; re-made if it can't be opened (connect at home once) | all | Android app | p2p/PeerManager.kt | Not yet |

### Diagnostics

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| "This app's log" screen showing the last 200 lines of the app's client log | Shows "Nothing has been logged yet." when empty | all | Apple app | apple/App/Shell.swift | Not yet |
| Connecting log | Per-step log of the connection attempt (noted) | all | Android app | ConnectingScreen.kt | Not yet |
| Connection and sync errors with retry | "Try again"; "The server sent an answer this app can't read. Updating the server or this app may help."; "This copy of the app isn't signed" | all | Apple app | App/AppModel.swift, App/BrowseViews.swift | Not yet |
| Connection check | Step-by-step check with failure codes; Try again; Copy details; Share details | all | Android app | ConnectCheckScreen.kt | Not yet |
| Connection check report | Copyable text report with time, app, device, server kind, failed step and next step | all | Android app | net/ConnectSteps.kt | Not yet |
| Connection check with copy and share | Failed connection from away shows the step, cause, next step and details to copy or save | Desktop | Desktop app | shared/connect/connect.js (checkScreen), desktop/main.js (connect-check) | Not yet |
| Copy diagnostic info | Help menu and Mac Help menu: copies app version, device, log folder and the latest log lines, with secrets removed | Desktop | Desktop app | desktop/main.js (copyDiagnostics), desktop/clientlog.js (diagnostics) | Not yet |
| Crash handling | Page crashes reload the page (at most once a second); a failed title bar reloads; reports the crash | Desktop | Desktop app | desktop/main.js (watchContents, child-process-gone) | Not yet |
| Crash report | Crash recorded and sent in the next report | all | Android app | diag/ClientLog.kt, WittyApp.kt | Not yet |
| Crash reports | Saved and sent at next start | all | Apple kit | WittyKit/ClientLog.swift | Not yet |
| Design gallery page (developer) | "App screens"; "Press for the next choice" | Apple TV, iPhone, iPad, Mac | Apple app | App/DesignPage.swift | Not yet |
| Errors reported to the server | Errors and warnings sent to the connected server (5 s batches, 25 per request, 30 per minute, held after failures); repeats counted once | Desktop | Desktop app | desktop/clientlog.js, desktop/main.js (postReport) | Not yet |
| Local app log | Small size-limited log file in caches | all | Apple kit | WittyKit/ClientLog.swift | Not yet |
| Local app log | client.log kept in the app's data folder, 2 MB per file, three files kept; 120 lines a minute; secrets removed | Desktop | Desktop app | desktop/clientlog.js | Not yet |
| Open logs folder | Help menu, Mac Help menu, connect screen footer, Settings row | Desktop | Desktop app | desktop/main.js (openLogs) | Not yet |
| Playback failure note | Notes on the player for connection failure, reconnect and stream ended | all | Android app | player/VideoSession.kt, player/PlayerScreen.kt | Not yet |
| Problem messages with what to do | Offline; server not answering; sign-in no longer accepted; unreadable answer; retry where it can help | all | Apple kit | WittyKit/Problem.swift | Not yet |
| Reading text on Apple TV or selecting it elsewhere (text selection on non-TV) | Selectable text on phone/tablet/Mac; focusable on Apple TV | all | Apple app | apple/App/Shell.swift | Not yet |
| Section failed with Retry | "Couldn't load this" with Retry on a page section | all | Apple kit | WittyKit/SDUI/SDUIPatch.swift | Not yet |
| Send error reports to the server | Reports sent only to the connected server, redacted of tokens and passwords, rate limited; queue drops newest when full | all | Apple kit | WittyKit/ClientLog.swift | Not yet |
| Send logs to the server | Redacted log events sent in reports; "Reports to the server were dropped" logged | all | Android app | diag/ClientLog.kt | Not yet |
| Server features check | Features from server hide optional things it lacks | all | Apple kit | WittyKit/Models.swift, WittyKit/WittyClient.swift | Not yet |
| This app's log | Last lines of the app's own log on this device; nothing leaves the device | all | Android app | Shell.kt, App.kt, YouScreens.kt | Not yet |

### Other

| Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|
| Activity button showing the server's background work (scans and other jobs) with a progress ring and count of busy tasks | Hidden when the server says so or nothing is shown; polls every 3 s while busy, every 20 s when idle; "Reconnecting" state | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Not yet |
| Activity settings shortcut for administrators (opens the server's activity page) | Shown only when not read-only | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Not yet |
| Activity sheet with "Now" and "History" tabs | Now shows tasks grouped by name with average percent; History filtered All / Failed | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Not yet |
| Alert "That can only be played on an iPhone or iPad." when a web-only item is opened on Apple TV | Message only | Apple TV | Apple app | apple/App/Shell.swift | Not yet |
| Alert and notice close action | "Close this notice"; "Try again" | all | Apple app | App/Parts.swift | Not yet |
| Animated artwork (canvas) on pages | Loop of short video behind title and home art; blocked with reduced motion and in some conditions | all | Android app | CanvasLoop.kt, TitleAdmin.kt | Not yet |
| Apple TV focus ring and lift: the focused tile is outlined and enlarged with a shadow; reduced motion removes the lift | Focus ring width and gap from design tokens | Apple TV | Apple app | apple/App/TvFocus.swift | Partly: ring yes, no lift (so nothing for reduced motion to remove); no screen reader adapter on tvOS |
| Apple TV note that the page can only be opened on a phone, tablet or computer | Message only | Apple TV | Apple app | apple/App/Shell.swift | Not yet |
| Apple TV screens without a web view | Server pages shown as cards with what is set now; QR address to open on a computer | Apple TV | Apple kit | WittyKit/TvLevels.swift, WittyKit/ServerPages.swift | Not yet |
| Apple TV Top Shelf: the home screen's picks shown on the Apple TV home screen, from the app's home or the server's own Top Shelf document; posters cached, old ones removed | Shelf sections and items from the server | Apple TV | Apple app | apple/App/TopShelfWriter.swift | Not yet |
| Copy text to the clipboard | Phone/tablet/Vision Pro only | iPhone, iPad, Vision Pro | Apple app | apple/App/SettingsKit.swift | Not yet |
| Dark/light/auto theme follows system appearance when set to auto | Theme choice: auto, plus fixed schemes; system scheme tracked | all | Apple app | apple/App/WittyMediaApp.swift | Not yet |
| Data extraction rules: no cloud or device backup | Backup disabled; device transfer off | all | Android app | AndroidManifest.xml, res/xml/data_extraction_rules.xml | Not yet |
| Debug-only touch preview screen | Enabled by a debug-only defaults key; iOS debug builds only | iPhone, iPad (debug) | Apple app | apple/App/WittyMediaApp.swift | Not yet |
| Each tab keeps its own navigation stack; Back on a tab's first screen returns to the bar | — | all | Apple app | apple/App/Shell.swift | Not yet |
| Error and empty states with actions | Try again; Back to home; Back to library; Undo for removals; Retry; Open library settings; Choose another server; Check again | all | Android app | WebPages.kt, ServerScreens.kt, PostUpdateScreen.kt, WebHome.kt | Partly: a page that can't be had shows the server's words with Retry and Back. Other states aren't there |
| Footer with server version number and stage tag (e.g. pre-release badge) and legal notice links | Legal notices (general, search results) open their server page | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellParts.swift | Not yet |
| Help link and About | Help and about group: Help, About this server, Legal, Licences | Desktop (server page) | Desktop app | shared/data/settingsmenu.json (help, aboutServer, legal, licences) | Not yet |
| Help sheet | Help sheet with platform-specific help (iOS and visionOS) | iPhone, iPad, Vision Pro | Apple app | App/HelpSheet.swift | Not yet |
| Input in use indicator on Apple TV (controller in use) | Shows input device in use | Apple TV | Apple app | App/InputInUse.swift | Not yet |
| Legal text on the connect screen | Footer text on the connect screen about the server being the owner's | Desktop | Desktop app | shared/data/strings.en.json (legalConnect), shared/connect/connect.js (legal) | Not yet |
| Mini player sits above the tab bar while something plays; video dock keeps a video playing across the app | — | iPhone, iPad, Vision Pro | Apple app | apple/App/Shell.swift | Not yet |
| Mobile tab bar and side menu | Tabs; "Close the menu"; swipe-back gesture (BackSwipe) | iPhone, iPad, Mac (menu bar on Mac) | Apple app | App/MobileShell.swift | Not yet |
| Network security config | Network security config file present (its contents were not read in this sweep) | all | Android app | res/xml/network_security.xml | Not yet |
| Notices at the top of the screen for remote and party events (e.g. now playing on another device, party ended, you left the party), announced to VoiceOver; cleared after 4 s | Automatic | all | Apple app | apple/App/RemoteHub.swift | Not yet |
| Page opened in the browser when it has no native screen ("Open in your browser") | Shown for web-only pages | iPhone, iPad, Vision Pro, Mac, Apple TV (Apple TV: note only, with address) | Apple app | apple/App/Shell.swift | Not yet |
| Pages refresh while open | Refreshed again while a library scan is running; quiet refresh | all | Apple kit | WittyKit/SDUI/SDUIModels.swift, WittyKit/SDUI/SDUIScreen.swift | Not yet |
| Pause, Resume and Cancel buttons on a running task | Shown only when the task allows each action; hidden for read-only users | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Not yet |
| Phone bottom bar | Home, TV guide, Search, Menu, You; Back on pages | Android phone, Android tablet | Android app | PhoneShell.kt | Not yet |
| Phone menu sheet | Menu sheet lists libraries, Collections and server-added pages; "No libraries yet" | Android phone, Android tablet | Android app | PhoneShell.kt, App.kt | Not yet |
| Post-update wait screen: "update in progress" with a Check button and an "Other" button; checks again every 15 seconds; admins see a QR code and address to finish the update on the server | Check, Other (other action); admin-only finish instructions and QR | all | Apple app | apple/App/PostUpdateView.swift | Not yet |
| Record a programme: start early and finish late (On time, or padding minutes); record every airing of a series with options: new episodes only, any channel, keep all or the newest N | Padding choices; keep choices (All, newest N); options saved as "Record" | Apple TV | Apple app | apple/App/TvSets.swift | Not yet |
| Retry screen when a server page fails to open ("This page couldn't open…") with Try again and Back | — | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Not yet |
| Screen saver blocked during playback | Keeps screen on while picture plays (phone and TV) | all | Android app | player/PlayerScreen.kt, tv/LiveTv.kt | Not yet |
| Screen stays awake while a server page or game is open | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Not yet |
| Server identity warning and removal | Identity changed warning with Trust or Remove | all | Android app | App.kt, ConnectScreens.kt | Not yet |
| Server pages in a web view | Books, disc menus, the TV guide settings and other server pages open in the app on iPhone and iPad | iPhone, iPad | Apple kit | WittyKit/ServerPages.swift, WittyKit/Rigs.swift | Not yet |
| Server pages inside the app | Server's own pages open with the app's bar (Back) and sign-in cookie kept to that server | all | Android app | WebPages.kt, WebPlayer.kt | Not yet |
| Server unreachable and lost contact | "Server out of reach" with Try again; "Lost contact with your server" messages; retries | all | Android app | App.kt, ConnectScreens.kt, WebHome.kt | Not yet |
| Server-defined menus, pages and modules (SDUI) render inside the shell | Server menu order and layout | all | Apple app | apple/App/Shell.swift | Not yet |
| Server-driven pages | Pages rendered by the server for this profile and device; rows, cards, hero, dock, tabs, focus order | all | Apple kit | WittyKit/SDUI/SDUIScreen.swift, WittyKit/SDUI/SDUIClient.swift | Not yet |
| Settings and You are one menu entry at the end; hidden entries follow the household's and server's placement rules | — | all | Apple app | apple/App/ShellFrame.swift | Not yet |
| Shared shake-on-error animation honours Reduce Motion (no shake when reduced) | — | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Shell re-drawn per server and per person (switching server or profile starts a fresh first screen) | — | all | Apple app | apple/App/WittyMediaApp.swift, apple/App/Shell.swift | Not yet |
| Sign-in background glow and Apple TV backdrop image | Apple TV has a backdrop image | all | Apple app | apple/App/SignInKit.swift | Not yet |
| Try again and "Scan again" on failed history items, with the error and suggested fix shown | Retry (scan tasks are labelled "Scan again") | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Not yet |
| Watch-on-device pause when screen is off | Pauses film on leaving; resumes on return only if asked | all | Android app | player/PlayerScreen.kt | Not yet |
| Watch-party and remote item links | Items open from links with sign-in first | all | Apple kit | WittyKit/DeepLink.swift | Not yet |
| Web player for server pages opened in-app (games page, pages under the strip) | Opened in-app on iPhone/iPad/Vision Pro | iPhone, iPad, Vision Pro | Apple app | apple/App/Shell.swift, apple/App/WebPlayerView.swift | Not yet |
