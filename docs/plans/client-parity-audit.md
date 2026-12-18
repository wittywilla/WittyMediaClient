> The audit of what the Rust client still owes today's apps, copied from the session notes on 2026-12-18.

# Parity audit of docs/PARITY.md "Not yet" rows

Source: docs/PARITY.md on origin/rust-rebuild (988 rows with last column "Not yet"). Built = origin/rust-rebuild plus the five unmerged branches (merge-roles, fs, settings, servers, commands). Read-only audit, 2026-12-18, from `git show` and `git grep`; no build or test was run, so DONE means "code and a named test exist on a built ref", not "tried on a device". Branch rows that flip a status in their own PARITY.md were reused (15 rows).

Verdicts: DONE, SDUI (client part is the generic witty-screens renderer; real owner is the server or a module), SERVER (needs a server or module feature first), CLIENT (client work left, grouped into packages), DROP.

## Summary

| Section | DONE | SDUI | SERVER | CLIENT | DROP | Total |
|---|---|---|---|---|---|---|
| Connect | 25 | 1 | 0 | 42 | 1 | 69 |
| Sign-in | 8 | 1 | 0 | 11 | 2 | 22 |
| Accounts and profiles | 15 | 51 | 0 | 11 | 0 | 77 |
| Home | 6 | 20 | 0 | 4 | 0 | 30 |
| Browse and libraries | 1 | 39 | 1 | 2 | 0 | 43 |
| Layouts and views | 7 | 11 | 0 | 7 | 1 | 26 |
| Item pages | 3 | 39 | 0 | 4 | 0 | 46 |
| Search | 0 | 15 | 0 | 1 | 0 | 16 |
| Playback (video) | 5 | 2 | 0 | 90 | 3 | 100 |
| Playback (audio and music) | 1 | 10 | 0 | 66 | 0 | 77 |
| Live TV | 0 | 56 | 0 | 21 | 0 | 77 |
| Photos | 0 | 2 | 0 | 4 | 0 | 6 |
| Books and comics | 0 | 4 | 0 | 3 | 0 | 7 |
| Games | 0 | 19 | 0 | 39 | 1 | 59 |
| Downloads and offline | 1 | 0 | 0 | 9 | 3 | 13 |
| Remote and casting | 1 | 0 | 0 | 39 | 2 | 42 |
| Watch together | 0 | 0 | 0 | 34 | 0 | 34 |
| Settings | 23 | 15 | 0 | 19 | 1 | 58 |
| Accessibility | 17 | 1 | 0 | 10 | 0 | 28 |
| Notifications | 0 | 7 | 0 | 9 | 1 | 17 |
| System integration | 2 | 1 | 0 | 35 | 9 | 47 |
| Away from home | 0 | 4 | 0 | 20 | 0 | 24 |
| Diagnostics | 3 | 1 | 0 | 17 | 2 | 23 |
| Other | 13 | 10 | 0 | 20 | 4 | 47 |
| **All** | 131 | 309 | 1 | 517 | 30 | 988 |

Notes: SDUI rows assume the server already serves the page. Several CLIENT packages (CAST, PARTY, AWAY, SCREEN, CONN identity) may also need routes not yet in the typed client API (not checked here, except GET /me/limits which docs say is missing). Only one row is SERVER because most dependencies sit inside client packages; see the dependency lines.

## Work packages (by user impact)

### 1. Video player: controls, quality, skip, next-up, viewing settings (81 rows, about 5-6 days, split in two)

(a) engine-facing: quality menu, auto quality drop and retry, 3D, picture fit, subtitle size and styling, chapters and scenes, "How this is playing"; (b) controls: skip intro/recap/credits (button, auto-skip per kind, undo notice), next-up card and countdown, mini player dock, keyboard shortcuts and sheet, on-screen remote and disc-menu strip, viewing settings (per title or global), streaming choice.

Dependencies and notes: Builds on the built Player controls and the settings sheet (sound, subtitles, speed, per-device). Needs witty-player to expose chapters (read already), 3D/aspect and quality switching on both engines. Progress saving and resume are already done (app.rs).

Rows: #291, #329, #330, #331, #332, #333, #334, #335, #336, #337, #338, #339, #340, #341, #344, #345, #347, #348, #352, #353, #354, #355, #356, #357, #358, #359, #360, #361, #362, #363, #364, #366, #367, #368, #372, #373, #376, #377, #379, #380, #381, #382, #383, #388, #389, #390, #391, #393, #396, #397, #398, #399, #400, #401, #402, #403, #404, #409, #410, #411, #412, #413, #414, #415, #418, #420, #421, #422, #423, #424, #427, #747, #769, #770, #771, #807, #827, #828, #844, #933, #960

### 2. Music and audio player (66 rows, about 6-8 days, best split into three)

now-playing screen with queue, shuffle/repeat, sleep timer, speed, go-to, likes and playlists; sound engine (crossfade, gapless, ReplayGain/loudness, 10-band EQ, voice/karaoke stems and key change); lyrics (timed, edit, search) and audiobook/podcast chapters, resume and listening report.

Dependencies and notes: The visualizer is done; everything else on the music side is open. Sound features need witty-player to grow a mixing graph that works on AVPlayer, Media3 and libmpv; check CPU budgets (idle must stay at zero). Several rows lean on server routes (lyrics search, stems).

Rows: #343, #406, #433, #434, #436, #440, #441, #443, #444, #445, #446, #447, #448, #449, #450, #451, #452, #453, #454, #455, #456, #457, #458, #459, #460, #461, #463, #464, #465, #466, #467, #468, #470, #471, #472, #473, #477, #480, #481, #482, #483, #484, #485, #486, #487, #488, #489, #490, #491, #492, #493, #494, #495, #496, #500, #501, #502, #503, #504, #505, #753, #762, #791, #792, #793, #794

### 3. Connect and sign-in: codes, QR, trust, status screens (45 rows, about 5-6 days)

typed code entry with the number pad, QR code and rotating-PIN pairing, QR scanning with camera permission, approving another device from this one, the connecting-progress and "server updated / setup needed / too old / offline / certificate" screens, remember-and-retry for lost servers, logo cache, remove-all and undo, and trust/identity (key challenge, fingerprint, changed-key warning, secret store for the sign-in).

Dependencies and notes: Needs QR drawing (not yet in witty-paint) and a QR decoder plus camera on iOS and Android. Identity needs the server key-challenge call in witty-client-api (rows 3, 34, 54, 67, 974, 779). Sign-in is kept in the app folder by design today; moving it to the keychain/keystore is part of this package.

Rows: #0, #1, #2, #3, #9, #14, #15, #16, #17, #18, #24, #25, #26, #34, #37, #39, #48, #52, #54, #55, #56, #58, #59, #60, #61, #62, #63, #64, #66, #67, #68, #70, #71, #72, #73, #76, #77, #78, #83, #86, #779, #851, #959, #969, #974

### 4. Live TV player (21 rows, about 4-5 days)

watching a channel (full-screen player, banner, channel up/down, number entry and digit dialling, last channel, go to channel), start over / back to live / catch-up / time-shift, live audio and subtitle tracks, automatic live quality, picture-stall guard, problem and failure pages with actions, and the live preview beside the guide.

Dependencies and notes: The guide grid, sets, recordings and reminders are SDUI. The preview needs a second player instance on weak hardware: measure memory.

Rows: #314, #510, #511, #512, #522, #525, #527, #533, #539, #547, #548, #549, #550, #558, #573, #574, #575, #579, #580, #581, #582

### 5. System integration: media session, background, PiP, windows, links, TV mode (59 rows, about 8-10 days, split per OS)

media session (now-playing card, media keys, headphone buttons, lock screen, Android foreground service, Apple remote), background audio, picture in picture and mini window, keep-screen-on and pause on leaving, rotation, immersive mode, deep links and URL scheme, clipboard, share, open in browser, Mac menu bar and Help menu, single window, window size and full screen, TV mode, Android TV Watch Next and Apple TV Top Shelf, voice search.

Dependencies and notes: Only partly testable on the Mac: use the Windows PC and emulators. AccessKit already covers screen readers; this is the rest of the platform glue.

Rows: #176, #197, #231, #346, #349, #350, #351, #365, #369, #370, #371, #374, #375, #387, #405, #416, #417, #432, #435, #437, #474, #611, #655, #667, #845, #847, #848, #849, #850, #852, #854, #856, #857, #858, #859, #861, #862, #866, #869, #872, #874, #875, #877, #879, #881, #882, #885, #886, #887, #888, #890, #891, #949, #950, #964, #972, #973, #985, #986

### 6. Looks, themes and frame arranging (21 rows, about 4-5 days)

the server theme (docs "Not started"), look and theme choice per device and first run, automatic light/dark, typeface sets, finish effects, arranging the main menu and shell regions, top menu choices on TV, library tabs in the menu, pages that open as a layer.

Dependencies and notes: Needs witty-screens theme API and a server theme document; frame and menu styles themselves are done.

Rows: #74, #102, #110, #111, #112, #154, #162, #188, #196, #221, #249, #252, #253, #254, #258, #259, #260, #745, #748, #797, #951

### 7. Screen time and parental enforcement (8 rows, about 2-3 days)

screen-time stop when time runs out, warnings at 10/5/2/1 minutes, ask a parent for more time (PIN or manager sign-off).

Dependencies and notes: Needs the "my limits" client API route that docs say is missing (GET /me/limits).

Rows: #96, #97, #146, #149, #150, #392, #408, #843

### 8. Games (player, controllers, touch, streaming) (39 rows, about 8-10 days, split)

(a) game player (WebRTC and WebSocket streams, picture layout, loading and cancel, in-game menu, saves and quick save, ports and seats, invites); (b) input (controllers, mapping, rumble, lights, motion, battery, touch controls and editing, remote and keyboard mapping, A/B swap, sound latency); (c) PC streaming handoff to Moonlight.

Dependencies and notes: Largest single block. Library, game pages and settings are SDUI. Needs a WebRTC stack in Rust that fits the size budgets.

Rows: #596, #597, #599, #600, #601, #602, #603, #604, #607, #608, #609, #617, #621, #624, #625, #626, #630, #633, #635, #636, #637, #638, #639, #640, #641, #642, #643, #645, #646, #647, #648, #649, #650, #651, #652, #653, #654, #751, #870

### 9. Casting and remote control (42 rows, about 5-6 days)

report this device's state, obey commands from other devices (play queue, seek, volume, tracks, speed, keys), controller screens (device list, remote pad, transport, seek, volume, queue, tracks), "Play on another device" and "Move it to this device", the let-others-control switch, pairing an Apple TV.

Dependencies and notes: Probably needs remote routes in witty-client-api (unchecked) and the live events channel (events already run). No AirPlay or Chromecast existed in the old apps: not part of parity.

Rows: #293, #479, #668, #669, #670, #671, #674, #675, #676, #677, #678, #679, #680, #681, #682, #683, #684, #685, #686, #687, #688, #689, #690, #691, #692, #693, #694, #695, #696, #697, #698, #699, #700, #701, #702, #703, #704, #705, #706, #707, #709, #776

### 10. Watch together (39 rows, about 5 days)

join by code or list, party panel (people, queue, rules, host controls), start from a title, invitations banner, drift correction and clock sync, leave/end, turned-off messages.

Dependencies and notes: Probably needs sync routes in witty-client-api (unchecked). Sync quality depends on the player reporting accurate position.

Rows: #301, #425, #428, #710, #711, #712, #713, #714, #715, #716, #717, #718, #719, #720, #721, #722, #723, #724, #725, #726, #727, #728, #729, #730, #731, #732, #733, #734, #735, #736, #737, #738, #739, #740, #741, #742, #743, #846, #963

### 11. Connect away from home (iroh), invites (31 rows, about 6-8 days)

iroh link in the app (home address first, then away, return home by itself), status words and path status, invites (create, share, QR, paste, join, code for a TV), remote-access devices, reconnect after sleep and on network change, lower live quality from away.

Dependencies and notes: iroh already opens on the Apple TV simulator and links for 32-bit Android. QR (see CONN) is shared.

Rows: #7, #8, #10, #11, #12, #35, #41, #82, #749, #775, #889, #894, #895, #896, #897, #898, #900, #901, #902, #903, #904, #905, #906, #908, #909, #910, #911, #912, #913, #916, #917

### 12. Downloads, saved files, offline pages (8 rows, about 2-3 days)

save files the server sends (songs, photos, server-page downloads), where they go on each system, download-done notification, last good page kept on disk for offline.

Dependencies and notes: Small: the old apps had no offline playback, only file saves.

Rows: #583, #657, #658, #659, #662, #664, #665, #833

### 13. Module views host, readers and photo viewer (12 rows, about 4-5 days)

host a module's own view (web view and the view-bridge JSON-RPC from WittyModule) for readers, photos, web games and web-only pages; on Apple TV say it is not available; photo viewer with arrows on TV; "open this on a phone" messages.

Dependencies and notes: Depends on the module-view contract being finished; Apple TV has no web view.

Rows: #585, #586, #587, #589, #593, #594, #622, #873, #944, #947, #975, #987

### 14. Canvas loops and moving artwork (6 rows, about 2 days)

looping canvas video behind title pages, now playing and home art, rules (battery saver, data saver, reduce motion, away), "moving artwork" setting.

Dependencies and notes: Uses the video node in witty-paint; must stay off by default on low-end devices.

Rows: #290, #429, #439, #469, #817, #946

### 15. Diagnostics: logs, crash and error reports, connection check (23 rows, about 3-4 days)

app log file and screen, connection check with step list and copyable report, connecting log, crash reports and redacted error reports to the server, logs folder, help sheet.

Dependencies and notes: Nothing exists yet; start with the log file since the other rows read it.

Rows: #19, #20, #21, #40, #666, #795, #871, #918, #919, #921, #922, #923, #924, #926, #927, #929, #930, #931, #932, #937, #938, #940, #957

### 16. System notifications and reminders (5 rows, about 1-2 days)

system notifications on Android and Apple (new items, recordings, reminders when a programme starts) and a per-device choice of kinds; bell list is SDUI.

Dependencies and notes: Needs push or polling decision with the server.

Rows: #572, #835, #840, #841, #842

### 17. Accessibility and keys leftovers (8 rows, about 1-2 days)

key legend and input labels, search result announcements, rail menu keys, reduce transparency, text selection, input-in-use indicator, search and menu shortcuts.

Dependencies and notes: Roles, names, focus and system text settings are done.

Rows: #808, #809, #814, #815, #820, #826, #935, #958

### 18. Packaging, installers, uninstallers (3 rows, about 2 days)

Linux packages (deb, rpm, Flatpak, Snap), Windows installer and uninstaller, macOS uninstaller.

Dependencies and notes: Release engineering; the CI workflows already build the binaries.

Rows: #863, #868, #892

(Row numbers are the [n] prefixes below; they are positions among the 988 "Not yet" rows in file order.)

## Per-row verdicts

Format: section | feature | verdict | evidence-or-reason

Connect | [0] Approve a sign-in from a phone or computer (QR code, code and PIN) | CLIENT:CONN | shows a code (pairing, polled every 3 s) but no QR code and no rotating PIN: screens.rs pair(); QR drawing is also missing in witty-paint
Connect | [1] Cached server logos kept per server and replaced when the server's logo version  | CLIENT:CONN | no logo cache; frame shows the badge from the name only
Connect | [2] Certificate problem message | CLIENT:CONN | no certificate-specific message yet
Connect | [3] Check the server is the one remembered (identity) | CLIENT:CONN | api.identity() reads id+name only; no key challenge or fingerprint
Connect | [4] Choose a remembered or found server | DONE | servers branch journey a_server_used_before_is_listed_and_chosen_again
Connect | [5] Choose a server and its address | DONE | servers branch: Choose a server screen (servers.rs, journey a_server_used_before_is_listed...)
Connect | [6] Choose or add a server, with a list of saved servers | DONE | servers branch: Choose a server screen (servers.rs, journey a_server_used_before_is_listed...)
Connect | [7] Connect away from home (private peer-to-peer link) | CLIENT:AWAY | iroh opens an endpoint in tests but is not in the app
Connect | [8] Connect away from home (server list) | CLIENT:AWAY | iroh opens an endpoint in tests but is not in the app
Connect | [9] Connect by scanning a QR code shown on a server | CLIENT:CONN | QR scanner (camera) not built
Connect | [10] Connect from away (private connection) | CLIENT:AWAY | needs iroh link in the app
Connect | [11] Connect from away with a pasted invite link | CLIENT:AWAY | needs iroh link in the app
Connect | [12] Connect from away: TV shows a code to type on a phone | CLIENT:AWAY | needs iroh link in the app
Connect | [13] Connect page on a plain web browser (no app bridge) | DROP | web-browser connect page; the Rust client has no browser build
Connect | [14] Connect with a code typed on the device | CLIENT:CONN | typed-code entry and connecting-progress screens not built (sign-in shows only a spinner state)
Connect | [15] Connecting progress screen | CLIENT:CONN | typed-code entry and connecting-progress screens not built (sign-in shows only a spinner state)
Connect | [16] Connecting progress screen with steps | CLIENT:CONN | typed-code entry and connecting-progress screens not built (sign-in shows only a spinner state)
Connect | [17] Connecting screen with step list | CLIENT:CONN | typed-code entry and connecting-progress screens not built (sign-in shows only a spinner state)
Connect | [18] Connecting state screen | CLIENT:CONN | typed-code entry and connecting-progress screens not built (sign-in shows only a spinner state)
Connect | [19] Connection check screen | CLIENT:DIAG | connection check screen/report not built
Connect | [20] Connection check screen after a failed connection from away | CLIENT:DIAG | connection check screen/report not built
Connect | [21] Connection check with report | CLIENT:DIAG | connection check screen/report not built
Connect | [22] Create an invite link for another device | SDUI | invite creation is the server's Settings page; needs witty-page to draw the QR component
Connect | [23] Edit and remove saved servers | DONE | servers branch: remove server (journey removing_a_server_forgets_what_was_kept_for_it)
Connect | [24] Enter a code (at home) | CLIENT:CONN | typing a connection code from the server's Connect a device is not built
Connect | [25] Enter a code from a server (at home) | CLIENT:CONN | typing a connection code from the server's Connect a device is not built
Connect | [26] Enter a connection code shown on the server's web page | CLIENT:CONN | typing a connection code from the server's Connect a device is not built
Connect | [27] Find servers on the local network | DONE | servers branch discover.rs + discover/apple.rs + discover/multicast.rs, journey a_server_announced_on_the_network_is_found_listed_and_chosen
Connect | [28] Find servers on the local network and list them | DONE | servers branch discover.rs + discover/apple.rs + discover/multicast.rs, journey a_server_announced_on_the_network_is_found_listed_and_chosen
Connect | [29] Find servers on the local network automatically | DONE | servers branch discover.rs + discover/apple.rs + discover/multicast.rs, journey a_server_announced_on_the_network_is_found_listed_and_chosen
Connect | [30] Find servers on the network | DONE | servers branch discover.rs + discover/apple.rs + discover/multicast.rs, journey a_server_announced_on_the_network_is_found_listed_and_chosen
Connect | [31] Forget a server | DONE | servers branch journey removing_a_server_forgets_what_was_kept_for_it (no undo toast)
Connect | [32] Forget a server | DONE | servers branch journey removing_a_server_forgets_what_was_kept_for_it (no undo toast)
Connect | [33] Found-server cards | DONE | servers branch: found-on-network cards
Connect | [34] Identity check and fingerprint | CLIENT:CONN | fingerprint display needs identity key (see row 3)
Connect | [35] Join another server with a link or code | CLIENT:AWAY | join with link or code
Connect | [36] Keyboard and remote navigation on the connect screen | DONE | focus keys on every screen: journey every_profile_tile_can_be_reached_with_the_keys_and_is_named, witty-shell/keys.rs
Connect | [37] Lost contact with a remembered server | CLIENT:CONN | re-asking lost servers on a timer not built
Connect | [38] Manage servers page | DONE | servers branch: the server list screen with remove-old and saved-first
Connect | [39] Offline / no-network message | CLIENT:CONN | no offline-network message
Connect | [40] Open logs folder from the connect screen | CLIENT:DIAG | no logs folder
Connect | [41] Paste an invite link (away from home) | CLIENT:AWAY | invite link paste
Connect | [42] Recent servers list | DONE | servers branch: recent servers list
Connect | [43] Refuse plain-http sign-in outside local network | DONE | address.rs refuses plain http off the home network (PublicHttp)
Connect | [44] Remember servers used before ("Used before") | DONE | servers branch servers.rs (cap, newest first, one per id) and "Not reached lately"
Connect | [45] Remembered servers list | DONE | servers branch servers.rs (cap, newest first, one per id) and "Not reached lately"
Connect | [46] Remembered servers list ("Your servers") | DONE | servers branch list cards (initial avatar; no logo)
Connect | [47] Remove a server from this device | DONE | servers branch: removing_a_server_forgets_what_was_kept_for_it
Connect | [48] Remove all servers | CLIENT:CONN | no "remove all servers" button
Connect | [49] Remove one remembered server | DONE | servers branch: remove one server
Connect | [50] Remove servers not reached for a while | DONE | servers branch: Remove servers not reached for a while
Connect | [51] Server brand badge with the server's mark or initials | DONE | frame badge from the server's mark/initials (brand.rs on settings branch, frame in rust-rebuild)
Connect | [52] Server brand shown on connect and sign-in: the server's logo, or its themed word | CLIENT:CONN | brand not shown on the sign-in screen yet
Connect | [53] Server choice on TV | DONE | servers branch list is focus-driven; works on TV
Connect | [54] Server identity warning (key changed) | CLIENT:CONN | key-changed warning needs identity key
Connect | [55] Server just updated waiting screen | CLIENT:CONN | server-just-updated waiting screen
Connect | [56] Server just updated, waiting for an admin | CLIENT:CONN | server-just-updated waiting screen
Connect | [57] Server list cards: saved servers with their logo, name and address; found-on-net | DONE | servers branch list with Last used/found markers
Connect | [58] Server logo on the card | CLIENT:CONN | logo on the card
Connect | [59] Server not set up yet screen | CLIENT:CONN | setup-needed screen with QR
Connect | [60] Server or app too old notices | CLIENT:CONN | too-old notices
Connect | [61] Server reachability and connection check screen | CLIENT:CONN | reachability states screen
Connect | [62] Server too old or app too old | CLIENT:CONN | too-old / updated / setup-needed screens
Connect | [63] Server updated, admin must finish setup | CLIENT:CONN | too-old / updated / setup-needed screens
Connect | [64] Setup needed screen | CLIENT:CONN | too-old / updated / setup-needed screens
Connect | [65] Show saved servers first (device setting) | DONE | servers branch: saved_servers_can_go_below_the_found_ones_and_that_is_kept_on_the_device
Connect | [66] Sign in with a six-digit code from a TV or the server | CLIENT:CONN | typed six-digit code
Connect | [67] Trust a new or changed server | CLIENT:CONN | trust prompt needs identity key
Connect | [68] Undo after removing servers | CLIENT:CONN | no undo toast after removing
Sign-in | [69] Administrator sign-in needs password again | DONE | settings branch: Confirm-it's-you page (403 confirm_needed)
Sign-in | [70] Approve a TV sign-in on a phone | CLIENT:CONN | approving another device (scan/type code then approve) not built
Sign-in | [71] Approve another device's sign-in from a phone | CLIENT:CONN | approving another device (scan/type code then approve) not built
Sign-in | [72] Enter a 6-digit sign-in code using a number pad or boxed digits (paste, auto-com | CLIENT:CONN | code pad and invite-code entry not built
Sign-in | [73] Enter a sign-in code that came with an invite | CLIENT:CONN | code pad and invite-code entry not built
Sign-in | [74] First-run look and theme choice | CLIENT:LOOK | first-run look/theme choice
Sign-in | [75] Get a TV sign-in invite from a phone | SDUI | server Settings page creates the invite; needs QR component
Sign-in | [76] Keep sign-in in the keychain | CLIENT:CONN | sign-in is kept in the app folder, deliberately not in a secret store (docs/RUST-REBUILD.md "Staying signed in"); keychain/keystore not used
Sign-in | [77] Keychain storage of sign-in | CLIENT:CONN | sign-in is kept in the app folder, deliberately not in a secret store (docs/RUST-REBUILD.md "Staying signed in"); keychain/keystore not used
Sign-in | [78] On-screen number pad for typing a code with the remote | CLIENT:CONN | on-screen number pad for remotes
Sign-in | [79] Re-sign-in prompt | DONE | rust-rebuild journey a_kept_sign_in_the_server_ended_is_forgotten
Sign-in | [80] Set up two-step sign-in | DONE | settings branch journey two_step_sign_in_is_turned_on_with_the_password_again_and_off_again
Sign-in | [81] Sign in a TV with a code from a phone | DONE | rust-rebuild journey a_code_signs_in_without_a_password (code shown, polled)
Sign-in | [82] Sign in from away via a one-time invite (remote access) | CLIENT:AWAY | invite sign-in from away
Sign-in | [83] Sign in on a TV by approving from a phone (QR and changing PIN) | CLIENT:CONN | QR and rotating PIN
Sign-in | [84] Sign in on the server's own page | DROP | the server's own web sign-in page; the client has native sign-in
Sign-in | [85] Sign in on the TV with a PIN shown on the TV | DONE | rust-rebuild screens::pair shows the code to type elsewhere
Sign-in | [86] Sign in with a QR code and PIN | CLIENT:CONN | QR and PIN
Sign-in | [87] Sign in with the older code (ten minutes, no PIN) | DONE | rust-rebuild pairing code flow
Sign-in | [88] Sign-in code boxes that shake on a wrong code; split code shown as two groups (f | DROP | shake animation is looks only; wrong-code message exists
Sign-in | [89] Sign-in kept on device | DONE | keep.rs keeps the sign-in between starts (journey the_sign_in_is_kept_between_starts); not encrypted
Sign-in | [90] Sign-in page layouts: a phone/desktop card with a back button; an Apple TV side- | DONE | screens.rs sign-in layouts per viewport
Accounts and profiles | [91] Activity report for a managed profile | SDUI | server profile pages via SDUI
Accounts and profiles | [92] Add a profile: profile kinds Kids, Guest or Adult (Adult and Guest need an admin | SDUI | server profile pages via SDUI
Accounts and profiles | [93] Administrator requires a look or theme | SDUI | server profile pages via SDUI
Accounts and profiles | [94] Age limit "What they may watch": age levels from the rating list; toggle "Also s | SDUI | server profile pages via SDUI
Accounts and profiles | [95] Age limit for a profile | SDUI | server profile pages via SDUI
Accounts and profiles | [96] Ask a parent for extra time | CLIENT:SCREEN | ask-a-parent for more time (doc: not yet)
Accounts and profiles | [97] Ask a parent for more time | CLIENT:SCREEN | ask-a-parent for more time (doc: not yet)
Accounts and profiles | [98] Change own password | DONE | settings branch journey a_password_is_changed_and_a_wrong_one_is_told
Accounts and profiles | [99] Change password, two-step sign-in and devices | DONE | settings branch journey a_password_is_changed_and_a_wrong_one_is_told
Accounts and profiles | [100] Collections rule for a profile | SDUI | server profile limits page
Accounts and profiles | [101] Collections rule: each manual collection is cycled between "By their rating", "A | SDUI | server profile limits page
Accounts and profiles | [102] Customise the main menu | CLIENT:LOOK | arranging the main menu is listed under "Not started" in docs
Accounts and profiles | [103] Different age for some kinds (films, TV shows, games, music, books): same as eve | SDUI | server profile limits page
Accounts and profiles | [104] Display name and username | SDUI | server profile limits page
Accounts and profiles | [105] Forget a profile's history | SDUI | server profile limits page
Accounts and profiles | [106] Hide genres, or show only chosen genres (lists of genres on this server; include | SDUI | server profile limits page
Accounts and profiles | [107] Hide or keep genres for a profile | SDUI | server profile limits page
Accounts and profiles | [108] Hide videos with chosen tags (comma-separated) | SDUI | server profile limits page
Accounts and profiles | [109] Import a theme file (ZIP) | SDUI | server theme page (import)
Accounts and profiles | [110] Layout chooser on first connect | CLIENT:LOOK | look/layout choice per device
Accounts and profiles | [111] Libraries limit: turn each library on or off for the profile (all off = every li | CLIENT:LOOK | look/layout choice per device
Accounts and profiles | [112] Look (overall style) chosen per device | CLIENT:LOOK | look/layout choice per device
Accounts and profiles | [113] Looks and themes for profile or everyone | SDUI | server profile/household pages
Accounts and profiles | [114] Manage household profiles (adults) | SDUI | server profile/household pages
Accounts and profiles | [115] Manage other profiles (add, rename, picture, password, delete) | SDUI | server profile/household pages
Accounts and profiles | [116] Name and picture: edit profile display name, sign-in username and picture | SDUI | server profile/household pages
Accounts and profiles | [117] Parental controls: screen-time limits and time extension | SDUI | server profile/household pages
Accounts and profiles | [118] Parental limits page | SDUI | server profile/household pages
Accounts and profiles | [119] Parents' PIN | SDUI | server profile/household pages
Accounts and profiles | [120] Parents' PIN | SDUI | server profile/household pages
Accounts and profiles | [121] Parents' PIN needed to leave a children's profile or to sign out | DONE | journey leaving_a_profile_that_takes_the_parents_pin_asks_for_it_and_a_wrong_one_asks_again
Accounts and profiles | [122] Password (adult) or Password or PIN (kids/guest): set a new one; kids and guest  | SDUI | server profile page; colour row is generic (modform a_colour_row_is_picked_from_swatches)
Accounts and profiles | [123] Personal colours | SDUI | server profile page; colour row is generic (modform a_colour_row_is_picked_from_swatches)
Accounts and profiles | [124] Profile colour from name | DONE | profiles screen draws profile.colour (screens.rs)
Accounts and profiles | [125] Profile kinds | SDUI | server profile pages
Accounts and profiles | [126] Profile limits by age and kind | SDUI | server profile pages
Accounts and profiles | [127] Profile limits: exceptions per title | SDUI | server profile pages
Accounts and profiles | [128] Profile limits: libraries, collections and tags | SDUI | server profile pages
Accounts and profiles | [129] Profile limits: what they can do | SDUI | server profile pages
Accounts and profiles | [130] Profile limits: what they see (age) | SDUI | server profile pages
Accounts and profiles | [131] Profile name and username | SDUI | server profile pages
Accounts and profiles | [132] Profile name, username and picture | SDUI | server profile pages
Accounts and profiles | [133] Profile page: name and picture, password or PIN, limits (What they see, What the | SDUI | server profile pages
Accounts and profiles | [134] Profile picture | SDUI | server profile pages
Accounts and profiles | [135] Profile picture | DONE | initial on colour drawn; shapes come from server set
Accounts and profiles | [136] Profile picture chosen from a picture set and colour (star, shape etc.) in place | SDUI | server profile pages
Accounts and profiles | [137] Profile report | SDUI | server profile pages
Accounts and profiles | [138] Profile report and extra time | SDUI | server profile pages
Accounts and profiles | [139] Profile screen time | SDUI | server profile pages
Accounts and profiles | [140] Profile tiles for choosing who is watching: avatar (picture or initial on a colo | DONE | journey whos_watching_lists_the_profiles... (padlock, current)
Accounts and profiles | [141] Profiles and what they can do | SDUI | server profile pages
Accounts and profiles | [142] Profiles list (People): every profile for an admin, or the Kids profiles a paren | SDUI | server profile pages
Accounts and profiles | [143] Remove profile with confirmation (watch history deleted, cannot be undone) | SDUI | server profile pages
Accounts and profiles | [144] Save or undo limit changes (Save bar appears only when changed; "Undo these chan | SDUI | server profile pages
Accounts and profiles | [145] Screen time and bedtime limits for profiles | SDUI | server profile pages
Accounts and profiles | [146] Screen time limit for a profile | CLIENT:SCREEN | time-up notice
Accounts and profiles | [147] Screen time: daily allowance for school days (Mon–Fri) and weekends, with step b | SDUI | server screen-time settings page
Accounts and profiles | [148] Screen-time allowance | SDUI | server screen-time settings page
Accounts and profiles | [149] Screen-time warning | CLIENT:SCREEN | warnings at 10/5/2/1 minutes
Accounts and profiles | [150] Screen-time warnings | CLIENT:SCREEN | warnings at 10/5/2/1 minutes
Accounts and profiles | [151] See and sign out sign-in devices | SDUI | server pages
Accounts and profiles | [152] Set your own picture (shown on Who's watching and around the app); nothing is up | SDUI | server pages
Accounts and profiles | [153] Shared channel sets with every profile on the server | SDUI | server pages
Accounts and profiles | [154] Shell layout editor | CLIENT:LOOK | shell regions editor not started
Accounts and profiles | [155] Sign in with another account from the Who's watching screen | DONE | journey using_another_account_goes_to_the_name_and_password_form
Accounts and profiles | [156] Sign out and leave a server | DONE | change_server_lets_go_of_the_address_from_the_form_and_from_the_profiles; servers branch sign-out
Accounts and profiles | [157] Switch profile | DONE | journey the_profile_button_of_the_frame_moves_this_device_to_another_profile
Accounts and profiles | [158] Switch profile and "Who's watching?" | DONE | journey the_profile_button_of_the_frame_moves_this_device_to_another_profile
Accounts and profiles | [159] Switch profile on a shared screen | DONE | journeys whos_watching_lists_the_profiles_and_a_tap_or_a_password_signs_in, leaving_a_profile...
Accounts and profiles | [160] Switch profile with its password or PIN, or an authenticator code when the serve | DONE | journeys whos_watching_lists_the_profiles_and_a_tap_or_a_password_signs_in, leaving_a_profile...
Accounts and profiles | [161] Switch profile without signing out | DONE | journeys whos_watching_lists_the_profiles_and_a_tap_or_a_password_signs_in, leaving_a_profile...
Accounts and profiles | [162] Theme (colours) chosen separately from the look | CLIENT:LOOK | server theme not started
Accounts and profiles | [163] Theme maker | SDUI | server theme page
Accounts and profiles | [164] Watch Report for a profile (last two weeks): screen time today, give extra time  | SDUI | server profile pages
Accounts and profiles | [165] What they can do: per-feature switches (installing modules, settings, libraries  | SDUI | server profile pages
Accounts and profiles | [166] Wireframe layouts | DONE | frame menu styles: journey each_menu_style_is_on_the_side_the_look_says...
Accounts and profiles | [167] Your picture: pick the initial or one of the picture shapes, then a colour for t | DONE | settings branch brand editor (logo upload needs a server call)
Home | [168] Brand name, logo and colours | DONE | settings branch brand editor (logo upload needs a server call)
Home | [169] Can't decide? random pick | SDUI | SDUI page components (server Home)
Home | [170] Card badges and progress | SDUI | SDUI page components (server Home)
Home | [171] Customize Home layout (edit mode) | SDUI | SDUI page components (server Home)
Home | [172] Empty library states | SDUI | SDUI page components (server Home)
Home | [173] Greeting and time of day | SDUI | SDUI page components (server Home)
Home | [174] Hero billboard facts and main button | SDUI | SDUI page components (server Home)
Home | [175] Hero picture fade | SDUI | SDUI page components (server Home)
Home | [176] Home "Continue" from TV home screen | CLIENT:SYS | Android TV Watch Next
Home | [177] Home cannot load | DONE | journey a_page_that_fails_says_the_servers_words_and_asks_again_once_a_time
Home | [178] Home greeting | SDUI | SDUI hero/greeting
Home | [179] Home hero (featured banner) | SDUI | SDUI hero/greeting
Home | [180] Home layout experiences | SDUI | server experiences, client part is customise.rs
Home | [181] Home page built from the server's layout (SDUI) | DONE | rust-rebuild journey home (witty-screens)
Home | [182] Home sections | SDUI | SDUI sections
Home | [183] Home sections | SDUI | SDUI sections
Home | [184] Layout card size per row | DONE | customise.rs journeys a_page_is_arranged_for_me... (size, density, move)
Home | [185] Layout density per page | DONE | customise.rs journeys a_page_is_arranged_for_me... (size, density, move)
Home | [186] Layout editor (rearrange home) | DONE | customise.rs journeys a_page_is_arranged_for_me... (size, density, move)
Home | [187] Layout module settings | SDUI | module settings pages (modform.rs)
Home | [188] Layout region position and style | CLIENT:LOOK | shell region position/style
Home | [189] Modules and pages from a server shown as sections | SDUI | server pages in SDUI
Home | [190] Newer server notice | SDUI | server pages in SDUI
Home | [191] Newer server notice (administrators) | SDUI | server pages in SDUI
Home | [192] On TV now | SDUI | server pages in SDUI
Home | [193] On TV now row | SDUI | server pages in SDUI
Home | [194] Recommendations row | SDUI | server pages in SDUI
Home | [195] Server home screen and tabs | SDUI | server pages in SDUI
Home | [196] Top menu choice on TV | CLIENT:LOOK | top menu choice on TV (menu arranging)
Home | [197] Top shelf | CLIENT:SYS | Android TV Top Shelf
Browse and libraries | [198] Add or scan a library's files | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [199] Album and artist pages | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [200] Album page on Apple TV: lists its tracks by name and artist; choosing one starts | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [201] Artist and author pages | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [202] Browse by library type | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [203] Card sizes | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [204] Category and collection art | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [205] Collections | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [206] Collections | SDUI | SDUI browse pages and commands (commands branch)
Browse and libraries | [207] Cover flow | SERVER | needs a cover-flow component in witty-screens
Browse and libraries | [208] Film and TV library page | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [209] Filter and sort bar | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [210] Games shelf sorts | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [211] Genres in a library | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [212] Libraries and genres browsing | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [213] Library browsing with cards | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [214] Library filters | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [215] Library layout | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [216] Library not loading state | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [217] Library opens as a games library, a music library, a photos page, or the server' | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [218] Library page filters | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [219] Library sort | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [220] Library sort | SDUI | SDUI browse/filter/sort pages
Browse and libraries | [221] Library tabs the person adds to Apple TV's top menu | CLIENT:LOOK | library tabs in Apple TV top menu (menu arranging)
Browse and libraries | [222] Long lists load as you scroll | DONE | rows fetch items when near (docs Pages row)
Browse and libraries | [223] Music album sort | SDUI | SDUI browse pages
Browse and libraries | [224] Music album sorts | SDUI | SDUI browse pages
Browse and libraries | [225] Music artist sorts | SDUI | SDUI browse pages
Browse and libraries | [226] Music library sorts and views | SDUI | SDUI browse pages
Browse and libraries | [227] Music library tabs | SDUI | SDUI browse pages
Browse and libraries | [228] Music library views | SDUI | SDUI browse pages
Browse and libraries | [229] Saved views | SDUI | SDUI browse pages
Browse and libraries | [230] Scan a library now (administrators) | SDUI | scan command (commands branch)
Browse and libraries | [231] Search box | CLIENT:SYS | voice search needs system speech
Browse and libraries | [232] Show season and episode choice | SDUI | SDUI browse pages
Browse and libraries | [233] Shuffle a library | SDUI | SDUI browse pages
Browse and libraries | [234] Smart playlists and playlists | SDUI | SDUI browse pages
Browse and libraries | [235] Songs tab views and sorts | SDUI | SDUI browse pages
Browse and libraries | [236] Studio, network and service logos | SDUI | SDUI browse pages
Browse and libraries | [237] Titles awaiting match check (administrators) | SDUI | SDUI browse pages
Browse and libraries | [238] Titles count words | SDUI | SDUI browse pages
Browse and libraries | [239] Track list with disc and track numbers | SDUI | SDUI browse pages
Browse and libraries | [240] Watch later | SDUI | SDUI browse pages
Layouts and views | [241] Brand mark and name | DONE | settings branch brand editor and frame badge
Layouts and views | [242] Brand marks | DONE | settings branch brand editor and frame badge
Layouts and views | [243] Browse grid vs list for game and music collections | SDUI | SDUI/server theme page
Layouts and views | [244] Card and poster sizes in grids | SDUI | SDUI/server theme page
Layouts and views | [245] Custom theme colours | SDUI | SDUI/server theme page
Layouts and views | [246] Dense or relaxed page density | DONE | customise.rs density and scope
Layouts and views | [247] Edit layout | DONE | customise.rs density and scope
Layouts and views | [248] Edit layout | DONE | customise.rs density and scope
Layouts and views | [249] Finish (scene background, glass panels, glossy buttons, type set) | CLIENT:LOOK | finish (glass, gloss) depends on the server theme, not started
Layouts and views | [250] Grid or shelves on library pages | SDUI | SDUI browse pages
Layouts and views | [251] Import a theme file | SDUI | SDUI browse pages
Layouts and views | [252] Layout choice for this device | CLIENT:LOOK | look choice per device / first run
Layouts and views | [253] Look (whole app UI layout) | CLIENT:LOOK | look choice per device / first run
Layouts and views | [254] Look and first-run layout choice | CLIENT:LOOK | look choice per device / first run
Layouts and views | [255] Server name and colours (brand editor, administrator) | DONE | settings branch Server name and badge editor (logo upload missing)
Layouts and views | [256] Settings menu layout | DONE | settings branch settings_screens.rs
Layouts and views | [257] Show episode layout | SDUI | SDUI episode layout
Layouts and views | [258] Theme | CLIENT:LOOK | theme choice (auto/server/custom)
Layouts and views | [259] Theme choice (per device) | CLIENT:LOOK | theme choice (auto/server/custom)
Layouts and views | [260] Theme choice for the app | CLIENT:LOOK | theme choice (auto/server/custom)
Layouts and views | [261] Theme maker | SDUI | server theme maker page
Layouts and views | [262] Title bar colours follow the server page | DROP | Electron title-bar colouring
Layouts and views | [263] TV guide row height and preview size | SDUI | TV guide look settings are server pages
Layouts and views | [264] TV highlight and background choices | SDUI | TV guide look settings are server pages
Layouts and views | [265] TV theme for the guide | SDUI | TV guide look settings are server pages
Layouts and views | [266] Views and filters on Home page | SDUI | TV guide look settings are server pages
Item pages | [267] Administrator tools on title page | SDUI | SDUI item page
Item pages | [268] Artwork and animated artwork (canvas) | SDUI | SDUI item page
Item pages | [269] Bonus features and other versions | SDUI | SDUI item page
Item pages | [270] Cast, crew and credits | SDUI | SDUI item page
Item pages | [271] Cast, crew and guests | SDUI | SDUI item page
Item pages | [272] Crumb trail | SDUI | SDUI item page
Item pages | [273] Disc (Blu-ray style) menus and titles | SDUI | SDUI disc/item page
Item pages | [274] Disc and copies | SDUI | SDUI disc/item page
Item pages | [275] Disc choice for the film (administrators) | SDUI | SDUI disc/item page
Item pages | [276] Disc page | SDUI | SDUI disc/item page
Item pages | [277] Disc page | SDUI | SDUI disc/item page
Item pages | [278] Disc titles and scene names (administrators) | SDUI | SDUI disc/item page
Item pages | [279] Encrypted disc | SDUI | SDUI disc/item page
Item pages | [280] Extras and bonus features | SDUI | SDUI disc/item page
Item pages | [281] Facts table | SDUI | SDUI disc/item page
Item pages | [282] Film, episode, disc and show pages | SDUI | SDUI disc/item page
Item pages | [283] Find intros and credits (administrator) | SDUI | server command
Item pages | [284] Hero with backdrop fade | SDUI | SDUI item page
Item pages | [285] Item details, cast and related | SDUI | SDUI item page
Item pages | [286] Layout and feature notes on item pages | SDUI | SDUI item page
Item pages | [287] Make a canvas (administrator) | SDUI | SDUI item page
Item pages | [288] Mark as watched or unwatched; watch later; like | SDUI | commands branch
Item pages | [289] Mark streaming services and rent or buy | SDUI | SDUI item page
Item pages | [290] Media extras: canvas moving picture, intros and credits | CLIENT:CANVAS | canvas loop behind title page
Item pages | [291] Media extras: skip points and background loops | CLIENT:VID | skip markers and background loops
Item pages | [292] Other versions button | SDUI | SDUI item page
Item pages | [293] Play on another device from a title | CLIENT:CAST | Play on... chooser
Item pages | [294] Play, resume and start over | DONE | journey playing_from_a_title_works_as_from_home (play with resume flag, api.rs play)
Item pages | [295] Play, resume, and start over | DONE | journey playing_from_a_title_works_as_from_home (play with resume flag, api.rs play)
Item pages | [296] Save to a collection | SDUI | SDUI item page
Item pages | [297] Scene pictures | SDUI | SDUI item page
Item pages | [298] Server task progress card | SDUI | SDUI item page
Item pages | [299] Show page seasons and episodes | SDUI | SDUI item page
Item pages | [300] Show page: seasons and episodes | SDUI | SDUI item page
Item pages | [301] Start a watch party from a title | CLIENT:PARTY | start a party from a title
Item pages | [302] Technical details shown on title | SDUI | SDUI item page
Item pages | [303] Title and detail page | SDUI | SDUI item page
Item pages | [304] Title extras (editions, tags, studios, other versions, bonus features) | SDUI | SDUI item page
Item pages | [305] Title logo | SDUI | SDUI item page
Item pages | [306] Title not found or not allowed | DONE | page fails with the server's words
Item pages | [307] Trailers | SDUI | SDUI item page
Item pages | [308] Where the details came from | SDUI | SDUI item page
Item pages | [309] Where to watch | SDUI | SDUI item page
Item pages | [310] Where to watch | SDUI | SDUI item page
Item pages | [311] Why this disc title was picked | SDUI | SDUI item page
Item pages | [312] Why this title (disc) | SDUI | SDUI item page
Search | [313] Empty-state guidance and result messages: "Find anything on this server", "No re | SDUI | SDUI search page
Search | [314] Find a channel by number or name | CLIENT:LIVE | find channel by number or name in the player
Search | [315] Find a song, video, artist, author in a library | SDUI | SDUI search page
Search | [316] Find lyrics online and "Other versions" lyrics | SDUI | SDUI search page
Search | [317] Search covers movies, shows, episodes, music, books and games | SDUI | SDUI search page
Search | [318] Search filters | SDUI | SDUI search page
Search | [319] Search for other versions of lyrics online | SDUI | SDUI search page
Search | [320] Search on Apple TV: field "Titles, shows and songs" that searches as you type | SDUI | SDUI search page
Search | [321] Search page | SDUI | SDUI search page
Search | [322] Search results grouped by library type on Apple TV | SDUI | SDUI search page
Search | [323] Search results split into "Shows" grid and "Everything else" grid | SDUI | SDUI search page
Search | [324] Search screen with a text box (searches on Return/Search press, as the website's | SDUI | SDUI search page
Search | [325] Search songs and music videos by words | SDUI | SDUI search page
Search | [326] Search tab | SDUI | SDUI search page
Search | [327] Search the library | SDUI | SDUI search page
Search | [328] Search upcoming programmes | SDUI | SDUI search page
Playback (video) | [329] "How this is playing" info dialog: source file, picture, sound, subtitles, serve | CLIENT:VID | "How this is playing" panel
Playback (video) | [330] "How this is playing" info panel | CLIENT:VID | "How this is playing" panel
Playback (video) | [331] "How this is playing" panel: decision shown as Direct play, Rewrapped or Transco | CLIENT:VID | decision subtitle
Playback (video) | [332] "More" menu | CLIENT:VID | More menu in player
Playback (video) | [333] 3D film view toggle | CLIENT:VID | 3D modes
Playback (video) | [334] 3D picture shown as 2D | CLIENT:VID | 3D modes
Playback (video) | [335] 3D video | CLIENT:VID | 3D modes
Playback (video) | [336] Automatic quality drop when the server can't keep up | CLIENT:VID | auto quality drop
Playback (video) | [337] Automatic retry and network recovery | CLIENT:VID | retry with growing wait
Playback (video) | [338] Chapters and scenes panel | CLIENT:VID | chapters panel (chapters are read but not shown)
Playback (video) | [339] Compact strip remote for video (horizontal scrolling keys: Top menu, Menu, Retur | CLIENT:VID | disc-menu strip remote
Playback (video) | [340] Connection problem messages: retries automatically when the network returns; "Th | CLIENT:VID | connection problem retry
Playback (video) | [341] Controller shortcuts | CLIENT:VID | controller shortcuts
Playback (video) | [342] Disc feature and bonus-feature playback choice | SDUI | page buttons
Playback (video) | [343] Dynamic range / loudness levelling for music | CLIENT:AUD | loudness levelling
Playback (video) | [344] Floating on-screen remote over the video (phone/tablet): stop and close, Top men | CLIENT:VID | floating remote
Playback (video) | [345] Full screen | CLIENT:VID | full screen toggle
Playback (video) | [346] Full-screen picture-in-picture | CLIENT:SYS | PiP
Playback (video) | [347] Hardware keyboard shortcuts: Space or K play/pause; Left/Right 10 s; Page Up/Dow | CLIENT:VID | shortcut sheet / info dialog
Playback (video) | [348] Info dialog "How this is playing" with technical facts about the stream | CLIENT:VID | shortcut sheet / info dialog
Playback (video) | [349] Keep playing in the background | CLIENT:SYS | keep playing in background
Playback (video) | [350] Keep screen awake while playing | CLIENT:SYS | keep screen awake
Playback (video) | [351] Keep screen on while playing; hide system bars | CLIENT:SYS | keep screen awake
Playback (video) | [352] Keyboard shortcuts | CLIENT:VID | player keyboard shortcuts beyond Left/Right seek
Playback (video) | [353] Keyboard shortcuts for playback | CLIENT:VID | player keyboard shortcuts beyond Left/Right seek
Playback (video) | [354] Keyboard shortcuts sheet | CLIENT:VID | player keyboard shortcuts beyond Left/Right seek
Playback (video) | [355] Mini player | CLIENT:VID | mini player dock
Playback (video) | [356] Mini player dock while a video is minimised: picture, title and episode, tap to  | CLIENT:VID | mini player dock
Playback (video) | [357] Minimise video into a mini player dock and keep playing; Back from the player | CLIENT:VID | mini player dock
Playback (video) | [358] Next episode and up-next | CLIENT:VID | next-episode card and countdown
Playback (video) | [359] Next episode button | CLIENT:VID | next-episode card and countdown
Playback (video) | [360] Next episode with countdown | CLIENT:VID | next-episode card and countdown
Playback (video) | [361] Next episode: offered in the last 30 seconds; countdown of 8 seconds to the next | CLIENT:VID | next-episode card and countdown
Playback (video) | [362] Next-episode card in the last 30 seconds or at the end: next episode, or a recom | CLIENT:VID | next-episode card and countdown
Playback (video) | [363] On-screen remote | CLIENT:VID | on-screen remote
Playback (video) | [364] Pace notice when the server converts slower than playback | CLIENT:VID | pace notice
Playback (video) | [365] Pause on leaving and on phone call | CLIENT:SYS | pause on leaving / call
Playback (video) | [366] Phone opens videos in landscape and returns to portrait at the end or on close ( | CLIENT:VID | orientation and picture fit
Playback (video) | [367] Picture fit | CLIENT:VID | orientation and picture fit
Playback (video) | [368] Picture fit or fill | CLIENT:VID | picture fit
Playback (video) | [369] Picture in picture | CLIENT:SYS | picture in picture
Playback (video) | [370] Picture in picture and calls | CLIENT:SYS | picture in picture
Playback (video) | [371] Picture-in-picture on phone/tablet; allowed to start automatically from inline | CLIENT:SYS | picture in picture
Playback (video) | [372] Play/Pause, speed button (speed panel), quality button (quality panel when more  | CLIENT:VID | quality button
Playback (video) | [373] Playback failure and retry | CLIENT:VID | failure retry
Playback (video) | [374] Playback pauses when the app goes to the background unless in picture-in-picture | CLIENT:SYS | pause on background
Playback (video) | [375] Playback problem note | CLIENT:SYS | pause on background
Playback (video) | [376] Player error screen with message and Try again / back | CLIENT:VID | player error screen / after-end state
Playback (video) | [377] Player stays up after the end when there is nothing next, offering to watch some | CLIENT:VID | player error screen / after-end state
Playback (video) | [378] Pointer lock for the player | DROP | web-view pointer lock
Playback (video) | [379] Quality menu | CLIENT:VID | quality menu
Playback (video) | [380] Quality menu | CLIENT:VID | quality menu
Playback (video) | [381] Quality menu | CLIENT:VID | quality menu
Playback (video) | [382] Quality menu: Auto, Original, or a chosen size; choosing re-requests the stream  | CLIENT:VID | quality menu
Playback (video) | [383] Remote keys for playback | CLIENT:VID | remote key map for playback
Playback (video) | [384] Resume where left off | DONE | app.rs progress saving (api.progress) and play(resume) journey
Playback (video) | [385] Resume where left off and start over | DONE | app.rs progress saving (api.progress) and play(resume) journey
Playback (video) | [386] Resume where you stopped; "start over" option when opening from a start-over act | DONE | app.rs progress saving (api.progress) and play(resume) journey
Playback (video) | [387] Rotation | CLIENT:SYS | rotation
Playback (video) | [388] Scenes (chapter grid) | CLIENT:VID | scenes grid
Playback (video) | [389] Scenes (chapters) | CLIENT:VID | scenes grid
Playback (video) | [390] Scenes grid (chapters with pictures and times, "Playing now" marker, current sce | CLIENT:VID | scenes grid
Playback (video) | [391] Scenes panel: scene pictures with start time, "Now playing" marker, scene number | CLIENT:VID | scenes grid
Playback (video) | [392] Screen-time stop | CLIENT:SCREEN | stop at screen-time end
Playback (video) | [393] Seek bar options | CLIENT:VID | seek bar options
Playback (video) | [394] Server's own player inside a page: the app's bars step aside and background musi | DROP | server's own web player superseded by native playback
Playback (video) | [395] Server's own web player page | DROP | server's own web player superseded by native playback
Playback (video) | [396] Skip by itself (intros, recaps, credits, adverts, previews) | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [397] Skip intro button (appears inside the intro, skips to its end) | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [398] Skip intro, recap, adverts and credits | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [399] Skip intro, recap, adverts and credits | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [400] Skip intro, recap, adverts, credits and other marked parts | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [401] Skip intro, recap, adverts, credits, previews and named parts | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [402] Skip intro/credits buttons over the picture (Skip Intro style) | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [403] Skip recap, intro, adverts and credits automatically or by button (skip driver,  | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [404] Skip settings per kind | CLIENT:VID | skip intro/recap/credits buttons and auto-skip
Playback (video) | [405] Sound effects on media side | CLIENT:SYS | audio focus / attributes (player audio focus exists in witty-player)
Playback (video) | [406] Sound shaping: equaliser presets | CLIENT:AUD | EQ presets
Playback (video) | [407] Start, resume and start over | DONE | play(resume=false) starts at 0 (api.rs play)
Playback (video) | [408] Stopped by screen time | CLIENT:SCREEN | stopped by screen time
Playback (video) | [409] Stream conversion keeps up | CLIENT:VID | stream conversion keeps up / stall retry
Playback (video) | [410] Stream stalls for 30 seconds are retried; the time-up screen closes the player w | CLIENT:VID | stream conversion keeps up / stall retry
Playback (video) | [411] Streaming choice (device setting): saved per device, can measure connection spee | CLIENT:VID | streaming choice setting
Playback (video) | [412] Streaming mode | CLIENT:VID | streaming choice setting
Playback (video) | [413] Streaming mode | CLIENT:VID | streaming choice setting
Playback (video) | [414] Subtitle size | CLIENT:VID | subtitle size
Playback (video) | [415] Subtitle text size | CLIENT:VID | subtitle size
Playback (video) | [416] System Now Playing info: title, show and episode label, overview and poster art  | CLIENT:SYS | system now-playing info
Playback (video) | [417] Video dims or pauses on TV display: TV matches the film's frame rate and dynamic | CLIENT:SYS | Apple TV frame-rate matching
Playback (video) | [418] Video fullscreen | CLIENT:VID | fullscreen
Playback (video) | [419] Video quality choice | SDUI | server quality settings page
Playback (video) | [420] Viewing information | CLIENT:VID | viewing information
Playback (video) | [421] Viewing settings | CLIENT:VID | viewing settings (partly in playing.json from settings branch: speed, skip steps, subtitles, sound language)
Playback (video) | [422] Viewing settings panel: apply to this video or everything; seek bar on/off; chap | CLIENT:VID | viewing settings (partly in playing.json from settings branch: speed, skip steps, subtitles, sound language)
Playback (video) | [423] Viewing settings per title (or global): picture fill or fit, controls hide delay | CLIENT:VID | viewing settings (partly in playing.json from settings branch: speed, skip steps, subtitles, sound language)
Playback (video) | [424] Watch next when nothing follows | CLIENT:VID | watch next when nothing follows
Playback (video) | [425] Watch party panel in player | CLIENT:PARTY | party panel in player
Playback (video) | [426] Watch progress saved and marked watched past the end | DONE | app.rs progress saving each second (api.progress)
Playback (video) | [427] Watch-next card: next episode, or a recommended title ("Because you watched…" or | CLIENT:VID | watch-next card
Playback (video) | [428] Watch-party video timing | CLIENT:PARTY | party timing
Playback (audio and music) | [429] Album art canvas (animated background) | CLIENT:CANVAS | album art canvas
Playback (audio and music) | [430] Artist information | SDUI | SDUI/server pages
Playback (audio and music) | [431] Audio CD in the server's drive | SDUI | SDUI/server pages
Playback (audio and music) | [432] Audio keeps playing with the window hidden | CLIENT:SYS | background audio
Playback (audio and music) | [433] Audiobook and podcast chapters | CLIENT:AUD | audiobook chapters and seek steps
Playback (audio and music) | [434] Audiobooks | CLIENT:AUD | audiobook chapters and seek steps
Playback (audio and music) | [435] Background audio and lock-screen controls | CLIENT:SYS | lock screen controls
Playback (audio and music) | [436] Background picture choice | CLIENT:AUD | background picture choice (visualizer part exists)
Playback (audio and music) | [437] Booklet (PDF) for an album | CLIENT:SYS | open PDF in system reader
Playback (audio and music) | [438] Booklet and text beside album | SDUI | server page
Playback (audio and music) | [439] Canvas video rules | CLIENT:CANVAS | canvas rules
Playback (audio and music) | [440] Continuous listening memory: keeps place for books and podcasts | CLIENT:AUD | place memory
Playback (audio and music) | [441] Converted audio when a track can't play directly | CLIENT:AUD | converted audio fallback
Playback (audio and music) | [442] Cover browsing | SDUI | SDUI album page
Playback (audio and music) | [443] Crossfade | CLIENT:AUD | crossfade / EQ
Playback (audio and music) | [444] Crossfade between tracks | CLIENT:AUD | crossfade / EQ
Playback (audio and music) | [445] Equaliser | CLIENT:AUD | crossfade / EQ
Playback (audio and music) | [446] Equaliser | CLIENT:AUD | crossfade / EQ
Playback (audio and music) | [447] Equaliser for music: 10 bands, preamp, on/off; loudness levelling (volume normal | CLIENT:AUD | 10-band EQ
Playback (audio and music) | [448] Full Now Playing screen | CLIENT:AUD | full Now Playing screen
Playback (audio and music) | [449] Gapless and crossfade | CLIENT:AUD | gapless
Playback (audio and music) | [450] Go to artist, album, or book from player | CLIENT:AUD | go-to menu
Playback (audio and music) | [451] Karaoke | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [452] Karaoke key change (semitones) and speed change that keeps pitch, with a speed r | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [453] Karaoke mode | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [454] Karaoke mode for a song: its separate parts are fetched and played in step; mix  | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [455] Karaoke mode: voice and music separation | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [456] Karaoke preparation | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [457] Karaoke: separated vocals, backing and track sliders | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [458] Key change (pitch shift in semitones) for a song while keeping its speed | CLIENT:AUD | karaoke and key change
Playback (audio and music) | [459] Like (favourite) a track | CLIENT:AUD | like toggle
Playback (audio and music) | [460] Like and unlike a song | CLIENT:AUD | like toggle
Playback (audio and music) | [461] Like songs | CLIENT:AUD | like toggle
Playback (audio and music) | [462] Listening and reading lists | SDUI | SDUI listening lists
Playback (audio and music) | [463] Listening report | CLIENT:AUD | listening report to server
Playback (audio and music) | [464] Loudness correction per file | CLIENT:AUD | per-file loudness
Playback (audio and music) | [465] Lyrics display | CLIENT:AUD | lyrics
Playback (audio and music) | [466] Lyrics search and correction | CLIENT:AUD | lyrics
Playback (audio and music) | [467] Lyrics: show, follow, edit and time | CLIENT:AUD | lyrics
Playback (audio and music) | [468] Mono check: reports when a song is effectively mono | CLIENT:AUD | lyrics
Playback (audio and music) | [469] Moving artwork behind songs and titles | CLIENT:CANVAS | moving artwork
Playback (audio and music) | [470] Music now-playing screen | CLIENT:AUD | now-playing screen
Playback (audio and music) | [471] Music playback speed | CLIENT:AUD | music speed
Playback (audio and music) | [472] Music playback speed | CLIENT:AUD | music speed
Playback (audio and music) | [473] Music playback speed | CLIENT:AUD | music speed
Playback (audio and music) | [474] Music player with background playback and system media controls | CLIENT:SYS | foreground service and media controls
Playback (audio and music) | [475] Music videos | SDUI | SDUI music videos
Playback (audio and music) | [476] Music videos library | SDUI | SDUI music videos
Playback (audio and music) | [477] Now Playing bar | CLIENT:AUD | now playing bar
Playback (audio and music) | [478] Play all my music | SDUI | server command
Playback (audio and music) | [479] Play on another device | CLIENT:CAST | play on another device
Playback (audio and music) | [480] Playback speed | CLIENT:AUD | speed picker
Playback (audio and music) | [481] Playlists and likes | CLIENT:AUD | add to playlist from player
Playback (audio and music) | [482] Previous track behaviour | CLIENT:AUD | previous/queue
Playback (audio and music) | [483] Queue | CLIENT:AUD | previous/queue
Playback (audio and music) | [484] Queue | CLIENT:AUD | previous/queue
Playback (audio and music) | [485] Queue and repeat | CLIENT:AUD | previous/queue
Playback (audio and music) | [486] Queue: view, reorder, remove, clear | CLIENT:AUD | previous/queue
Playback (audio and music) | [487] Read the album booklet and book chapters | CLIENT:AUD | booklet/chapters reader
Playback (audio and music) | [488] Resume or start over for books and podcasts | CLIENT:AUD | resume
Playback (audio and music) | [489] Resume place for audiobooks and podcasts | CLIENT:AUD | resume
Playback (audio and music) | [490] Shuffle and repeat | CLIENT:AUD | shuffle/repeat
Playback (audio and music) | [491] Sleep timer | CLIENT:AUD | sleep timer
Playback (audio and music) | [492] Sleep timer | CLIENT:AUD | sleep timer
Playback (audio and music) | [493] Sleep timer | CLIENT:AUD | sleep timer
Playback (audio and music) | [494] Sleep timer | CLIENT:AUD | sleep timer
Playback (audio and music) | [495] Song lyrics timing labels | CLIENT:AUD | lyrics labels
Playback (audio and music) | [496] Sound settings: crossfade, gapless, ReplayGain, equaliser, volume levelling | CLIENT:AUD | sound settings
Playback (audio and music) | [497] Sound visualiser: a live spectrum of what is heard | DONE | witty-visualizer journeys music_shows_the_visualizer_and_nothing_ticks_after_it_stops
Playback (audio and music) | [498] Start a station from a song | SDUI | server command
Playback (audio and music) | [499] Station from a song | SDUI | server command
Playback (audio and music) | [500] Synced lyrics | CLIENT:AUD | synced lyrics
Playback (audio and music) | [501] Vocal reduction for a song (lowers the singer in the mix), keeping bass and air | CLIENT:AUD | vocal reduction
Playback (audio and music) | [502] Voice settings for karaoke | CLIENT:AUD | vocal reduction
Playback (audio and music) | [503] Voice settings for the singer: low cut, bass, presence, air, compressor (thresho | CLIENT:AUD | vocal reduction
Playback (audio and music) | [504] Volume leveling | CLIENT:AUD | volume levelling
Playback (audio and music) | [505] Volume leveling (ReplayGain) | CLIENT:AUD | volume levelling
Live TV | [506] "We'll be right back" slate shown in the preview between programmes, with the ne | SDUI | SDUI guide component
Live TV | [507] Add a channel to a set from the guide (existing set or a new set with just that  | SDUI | SDUI guide component
Live TV | [508] Channel details sheet | SDUI | SDUI guide component
Live TV | [509] Channel logos in the guide (server logos; shown when the look allows) and channe | SDUI | SDUI guide component
Live TV | [510] Channel number entry | CLIENT:LIVE | channel number entry, problem pages, time-shift
Live TV | [511] Channel problem pages | CLIENT:LIVE | channel number entry, problem pages, time-shift
Live TV | [512] Channel seek and time-shift | CLIENT:LIVE | channel number entry, problem pages, time-shift
Live TV | [513] Channel sets | SDUI | SDUI guide sets and editors
Live TV | [514] Channel sets: choose which channels the guide shows (set picker lists sets with  | SDUI | SDUI guide sets and editors
Live TV | [515] Channels per page | SDUI | SDUI guide sets and editors
Live TV | [516] Day jump: Now, earlier/later jumps, half an hour earlier or later, Today, Tomorr | SDUI | SDUI guide sets and editors
Live TV | [517] Dock of guide controls | SDUI | SDUI guide sets and editors
Live TV | [518] Edit a set's channels: search all channels by name or number, toggle each, reord | SDUI | SDUI guide sets and editors
Live TV | [519] Edit channel lineup (admin) | SDUI | SDUI guide sets and editors
Live TV | [520] Edit channel sets | SDUI | SDUI guide sets and editors
Live TV | [521] Empty and error states with action | SDUI | SDUI guide sets and editors
Live TV | [522] Failure screen with actions | CLIENT:LIVE | failure screen with actions
Live TV | [523] Favourite a channel (hold to make favourite, star marker); favourites set | SDUI | SDUI guide
Live TV | [524] Filter and search the guide | SDUI | SDUI guide
Live TV | [525] Find a channel and go to a channel by its number (Go to channel sheet, number en | CLIENT:LIVE | go to channel by number
Live TV | [526] Find a channel: search by name or number; show only matching channels in the gui | SDUI | SDUI guide
Live TV | [527] Go to channel by number or name | CLIENT:LIVE | digit keys dial a channel
Live TV | [528] Guide actions for the highlighted programme: Watch full screen, Watch from the s | SDUI | SDUI guide
Live TV | [529] Guide channel sets | SDUI | SDUI guide
Live TV | [530] Guide dock (controls row): Look, Day, Channels, Filter, Recordings (profile perm | SDUI | SDUI guide
Live TV | [531] Guide gap and back-soon pages | SDUI | SDUI guide
Live TV | [532] Guide hero panel for the highlighted programme: channel number, logo, name; titl | SDUI | SDUI guide
Live TV | [533] Guide keeps the channel you just watched in the middle and returns to it after w | CLIENT:LIVE | guide returns to the channel just watched
Live TV | [534] Guide look (themes) | SDUI | SDUI guide
Live TV | [535] Guide messages: no channels yet (admin prompt to make channels from library or a | SDUI | SDUI guide
Live TV | [536] Guide paging | SDUI | SDUI guide
Live TV | [537] Guide paging: page of 25, 50, 75 or 100 channels, or all channels in one list | SDUI | SDUI guide
Live TV | [538] Guide paging: previous/next page buttons when paging is on | SDUI | SDUI guide
Live TV | [539] Guide preview | CLIENT:LIVE | live preview window beside the guide
Live TV | [540] Guide search, Go to channel by number (channel not in current set offers to show | SDUI | SDUI guide
Live TV | [541] Half-hour and day movement | SDUI | SDUI guide
Live TV | [542] Hold Select menu on a cell | SDUI | SDUI guide
Live TV | [543] Last channel remembered and go back | SDUI | SDUI guide
Live TV | [544] Live audio and subtitle tracks | SDUI | SDUI guide
Live TV | [545] Live channel stops when leaving the guide for Home | SDUI | SDUI guide
Live TV | [546] Live picture guard | SDUI | SDUI guide
Live TV | [547] Live preview of the highlighted channel in a small window beside the guide: pict | CLIENT:LIVE | live preview
Live TV | [548] Live quality (automatic step) | CLIENT:LIVE | live quality and channel playback
Live TV | [549] Live quality Auto | CLIENT:LIVE | live quality and channel playback
Live TV | [550] Live TV channel guide and channel playback | CLIENT:LIVE | live quality and channel playback
Live TV | [551] Live TV limits | SDUI | server limits/guide pages
Live TV | [552] Live TV on Apple TV without a web guide | SDUI | server limits/guide pages
Live TV | [553] Live TV tab and tuner settings | SDUI | server limits/guide pages
Live TV | [554] Long-press / context menu on a guide programme: Watch now, Watch from the start, | SDUI | server limits/guide pages
Live TV | [555] Manage my channel sets: New set, Edit (name, channels, share with everyone on th | SDUI | server limits/guide pages
Live TV | [556] More-info sheet for a TV programme: Watch now, Watch from the start, Record, Rem | SDUI | server limits/guide pages
Live TV | [557] Per-profile Live TV controls: Live TV on/off, channels made from this server's l | SDUI | server limits/guide pages
Live TV | [558] Picture stall guard | CLIENT:LIVE | picture stall guard
Live TV | [559] Play/Pause on the remote in the guide starts watching the highlighted channel | SDUI | SDUI guide/recordings
Live TV | [560] Programme guide grid | SDUI | SDUI guide/recordings
Live TV | [561] Programme more info | SDUI | SDUI guide/recordings
Live TV | [562] Programme reminders | SDUI | SDUI guide/recordings
Live TV | [563] Record a programme | SDUI | SDUI guide/recordings
Live TV | [564] Record a series | SDUI | SDUI guide/recordings
Live TV | [565] Record confirm options for a programme: Record this, Record every airing, Remind | SDUI | SDUI guide/recordings
Live TV | [566] Recording a programme | SDUI | SDUI guide/recordings
Live TV | [567] Recordings | SDUI | SDUI guide/recordings
Live TV | [568] Recordings and series from live TV | SDUI | SDUI guide/recordings
Live TV | [569] Recordings list | SDUI | SDUI guide/recordings
Live TV | [570] Recordings list | SDUI | SDUI guide/recordings
Live TV | [571] Remind me / remove reminder on a programme; reminded programmes marked in the gr | SDUI | SDUI guide/recordings
Live TV | [572] Reminders | CLIENT:NOTIF | reminder alert
Live TV | [573] Start over and back to live on a channel | CLIENT:LIVE | start over, tracks
Live TV | [574] Start over and time-shift | CLIENT:LIVE | start over, tracks
Live TV | [575] Tracks chosen on TV live | CLIENT:LIVE | start over, tracks
Live TV | [576] TV guide | SDUI | SDUI guide
Live TV | [577] TV guide grid | SDUI | SDUI guide
Live TV | [578] TV guide grid (Apple TV): channels as rows, programmes across by time, time head | SDUI | SDUI guide
Live TV | [579] Watch a channel | CLIENT:LIVE | watch a channel, banner, catch-up
Live TV | [580] Watch a channel full screen | CLIENT:LIVE | watch a channel, banner, catch-up
Live TV | [581] Watch banner | CLIENT:LIVE | watch a channel, banner, catch-up
Live TV | [582] Watch from the start (catch-up) | CLIENT:LIVE | watch a channel, banner, catch-up
Photos | [583] Photo and video download to this device | CLIENT:DL | save a file from a server page
Photos | [584] Photo libraries | SDUI | server photo page
Photos | [585] Photo viewer on Apple TV: full-screen photo, Left/Right to move through the libr | CLIENT:VIEWS | photo viewer
Photos | [586] Photo viewing | CLIENT:VIEWS | photo viewer
Photos | [587] Photo viewing with neighbours | CLIENT:VIEWS | photo viewer
Photos | [588] Share links | SDUI | server settings page
Books and comics | [589] Book reader with chapters, notes and page position | CLIENT:VIEWS | book reader
Books and comics | [590] Books library | SDUI | SDUI library pages
Books and comics | [591] Books tab and book ratings | SDUI | SDUI library pages
Books and comics | [592] Podcasts library | SDUI | SDUI library pages
Books and comics | [593] Read books in the server's reader | CLIENT:VIEWS | reader pages
Books and comics | [594] Reader | CLIENT:VIEWS | reader pages
Books and comics | [595] Resume reading | SDUI | server keeps last place
Games | [596] Battery level and controller battery are passed to game pages (numbers only) | CLIENT:GAMES | battery
Games | [597] Battery level for controllers and device | CLIENT:GAMES | battery
Games | [598] Console eras and media | SDUI | server data
Games | [599] Controller battery display | CLIENT:GAMES | controller features
Games | [600] Controller lights | CLIENT:GAMES | controller features
Games | [601] Controller mapping profiles | CLIENT:GAMES | controller features
Games | [602] Controller motion sensors | CLIENT:GAMES | controller features
Games | [603] Controller rumble | CLIENT:GAMES | controller features
Games | [604] Controllers and button mapping | CLIENT:GAMES | controller features
Games | [605] Controllers settings | SDUI | server page
Games | [606] Game background picture | SDUI | server page
Games | [607] Game connection modes | CLIENT:GAMES | connection modes and controllers
Games | [608] Game controller input | CLIENT:GAMES | connection modes and controllers
Games | [609] Game controllers | CLIENT:GAMES | connection modes and controllers
Games | [610] Game details page | SDUI | server game page
Games | [611] Game invites | CLIENT:SYS | game links open the app
Games | [612] Game library and shelf | SDUI | SDUI game library/page
Games | [613] Game library with shelves | SDUI | SDUI game library/page
Games | [614] Game limits | SDUI | SDUI game library/page
Games | [615] Game machinery: console cores | SDUI | SDUI game library/page
Games | [616] Game moments and save states from the server | SDUI | SDUI game library/page
Games | [617] Game on other device as player seat | CLIENT:GAMES | seat taken
Games | [618] Game page | SDUI | SDUI game page
Games | [619] Game page actions | SDUI | SDUI game page
Games | [620] Game preparation | SDUI | server task progress
Games | [621] Game problems with retry | CLIENT:GAMES | game problems
Games | [622] Game server pages (web) | CLIENT:VIEWS | web game page
Games | [623] Game settings | SDUI | server game settings
Games | [624] Game sharing with invites | CLIENT:GAMES | invites and WebRTC
Games | [625] Game video stream (WebRTC) | CLIENT:GAMES | invites and WebRTC
Games | [626] Game-play controls and touch layout | CLIENT:GAMES | touch layout
Games | [627] Games home shelves | SDUI | SDUI game shelves
Games | [628] Games library and game settings | SDUI | SDUI game shelves
Games | [629] Games library sorts | SDUI | SDUI game shelves
Games | [630] Games on someone's own PC | CLIENT:GAMES | PC streaming handoff
Games | [631] Games per console and search | SDUI | SDUI games
Games | [632] Games tab (WittyPlay) | SDUI | SDUI games
Games | [633] In-game menu | CLIENT:GAMES | in-game menu
Games | [634] Join a multiplayer game | DROP | marked Coming later in the old app
Games | [635] Loading and cancel | CLIENT:GAMES | game player
Games | [636] On-screen touch controls | CLIENT:GAMES | game player
Games | [637] Picture layout | CLIENT:GAMES | game player
Games | [638] Picture stream modes | CLIENT:GAMES | game player
Games | [639] Play a game on a PC | CLIENT:GAMES | game player
Games | [640] Play a game on a PC through Moonlight | CLIENT:GAMES | game player
Games | [641] Play game in player (console emulator) | CLIENT:GAMES | game player
Games | [642] Play games in a web-hosted PC app | CLIENT:GAMES | game player
Games | [643] Ports and players | CLIENT:GAMES | game player
Games | [644] Resume choice | SDUI | SDUI game page
Games | [645] Save slots | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [646] Save slots and save moments | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [647] Server game links (Play, Resume, Start over, save slots) open in the app's own g | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [648] Shortcuts held with Select | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [649] Sound delay limit | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [650] Sound latency setting | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [651] Touch controls layout and editing | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [652] Touch controls on phone and tablet | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [653] TV remote and keyboard mapping | CLIENT:GAMES | saves, shortcuts, touch, sound
Games | [654] WittyPlay games frame over the app on iPhone and iPad: opens the games home or o | CLIENT:GAMES | saves, shortcuts, touch, sound
Downloads and offline | [655] Cache cleared on sign-out or profile change | CLIENT:SYS | cache clear on sign-out
Downloads and offline | [656] Download messages | DROP | web-browser-only message
Downloads and offline | [657] Downloads from the server | CLIENT:DL | file downloads
Downloads and offline | [658] Downloads page | CLIENT:DL | file downloads
Downloads and offline | [659] Files the server sends to keep are saved to the app's folder (visible in Files), | CLIENT:DL | file downloads
Downloads and offline | [660] Offline mode | DROP | old app never had offline mode (row records an absence)
Downloads and offline | [661] Offline mode | DROP | old app never had offline mode (row records an absence)
Downloads and offline | [662] Offline pages | CLIENT:DL | last good page kept on disk
Downloads and offline | [663] Remove sign-in and downloads for a server | DONE | servers branch removing_a_server_forgets_what_was_kept_for_it
Downloads and offline | [664] Save a file from a server page | CLIENT:DL | save a file
Downloads and offline | [665] Save a song's file | CLIENT:DL | save a file
Downloads and offline | [666] Share log to a file | CLIENT:DIAG | share log
Downloads and offline | [667] Top Shelf list of recent items on Apple TV | CLIENT:SYS | Top Shelf
Remote and casting | [668] "Move it to this device" brings what another device is playing here at the same  | CLIENT:CAST | handoff and tvOS messages
Remote and casting | [669] "Play on another device" hands the current video or music to another device with | CLIENT:CAST | handoff and tvOS messages
Remote and casting | [670] "Playing on other devices is turned off" message with the admin's setting note | CLIENT:CAST | handoff and tvOS messages
Remote and casting | [671] Apple TV refuses remote arrow keys from another device (cannot move its own high | CLIENT:CAST | handoff and tvOS messages
Remote and casting | [672] Casting (AirPlay, Chromecast) | DROP | row records that old apps had no casting
Remote and casting | [673] Casting (Chromecast or AirPlay) | DROP | row records that old apps had no casting
Remote and casting | [674] Commands a device accepts from other devices: play a queue (music or video), pau | CLIENT:CAST | controller and controlled device
Remote and casting | [675] Control this device from another device | CLIENT:CAST | controller and controlled device
Remote and casting | [676] Controlled device obeys commands from other devices (play, pause, seek, change a | CLIENT:CAST | controller and controlled device
Remote and casting | [677] Controller view of devices | CLIENT:CAST | controller and controlled device
Remote and casting | [678] Device stays reachable in the background only while music or picture-in-picture  | CLIENT:CAST | controller and controlled device
Remote and casting | [679] Gaming PC streaming: "Play here" (in-app web player), "Play in your browser" (Ma | CLIENT:CAST | controller and controlled device
Remote and casting | [680] Let other devices control this device: on/off switch (default on), stored on thi | CLIENT:CAST | controller and controlled device
Remote and casting | [681] Let other devices control this one | CLIENT:CAST | controller and controlled device
Remote and casting | [682] Let others control this device | CLIENT:CAST | controller and controlled device
Remote and casting | [683] Pair an Apple TV from the phone | CLIENT:CAST | controller and controlled device
Remote and casting | [684] Play on another device | CLIENT:CAST | controller and controlled device
Remote and casting | [685] Play on another device: list other signed-in devices (name, owner, status line,  | CLIENT:CAST | controller and controlled device
Remote and casting | [686] Play on another screen | CLIENT:CAST | controller and controlled device
Remote and casting | [687] Play-on button on the video player (icon) and on title pages ("Play on…" in a me | CLIENT:CAST | controller and controlled device
Remote and casting | [688] Queue on a remote device: list of the queued titles, tap to jump, "playing now"  | CLIENT:CAST | controller and controlled device
Remote and casting | [689] Remote audio track and subtitle choice menus; subtitles can be turned Off | CLIENT:CAST | controller and controlled device
Remote and casting | [690] Remote button in the player | CLIENT:CAST | controller and controlled device
Remote and casting | [691] Remote command failures | CLIENT:CAST | controller and controlled device
Remote and casting | [692] Remote control of navigation keys | CLIENT:CAST | controller and controlled device
Remote and casting | [693] Remote control of this device | CLIENT:CAST | controller and controlled device
Remote and casting | [694] Remote control offered only when the server enables it and this profile may use  | CLIENT:CAST | controller and controlled device
Remote and casting | [695] Remote control pad: directional pad (Up, Down, Left, Right, Select), Back, Home, | CLIENT:CAST | controller and controlled device
Remote and casting | [696] Remote control panel | CLIENT:CAST | controller and controlled device
Remote and casting | [697] Remote control screen for another device: title and poster, status (Playing, Pau | CLIENT:CAST | controller and controlled device
Remote and casting | [698] Remote for one device | CLIENT:CAST | controller and controlled device
Remote and casting | [699] Remote keys accepted from another device: Back, Menu (close the player or panel, | CLIENT:CAST | controller and controlled device
Remote and casting | [700] Remote playback speed menu | CLIENT:CAST | controller and controlled device
Remote and casting | [701] Remote seek: drag a position bar, with elapsed and total time | CLIENT:CAST | controller and controlled device
Remote and casting | [702] Remote transport: Play/Pause, Stop, Back 10 seconds, Forward 10 seconds, Previou | CLIENT:CAST | controller and controlled device
Remote and casting | [703] Remote volume: mute/unmute; slider on phone/tablet, Quieter/Louder keys on Apple | CLIENT:CAST | controller and controlled device
Remote and casting | [704] Remote-control settings for a device: presets for start position, audio and subt | CLIENT:CAST | controller and controlled device
Remote and casting | [705] Reports this device's state to controllers (screen, status, position, duration,  | CLIENT:CAST | controller and controlled device
Remote and casting | [706] Send an item to a device (cast) | CLIENT:CAST | controller and controlled device
Remote and casting | [707] Settings rows: "Let other devices control this one" switch (Apple TV: a button), | CLIENT:CAST | controller and controlled device
Remote and casting | [708] TV remote keys | DONE | witty-shell keys.rs and Android TV journey (Back, leaving the app)
Remote and casting | [709] Your remote devices | CLIENT:CAST | list of remote devices
Watch together | [710] Accept or decline a party invitation | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [711] Host controls: make another person host, remove a person from the party, change  | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [712] Invite people from this server to the party (listed as Invite / Invited) | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [713] Join a party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [714] Join a party by typed code or from the list of open parties; sitting back down i | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [715] Join a party by typing its code (letters and numbers, length set by server; Appl | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [716] Join a watch party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [717] Leave a party; the host can end it for everyone | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [718] Leave or end a party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [719] Leave party; End party for everyone (host, with confirmation) | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [720] Party control | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [721] Party ends for everyone when it is over; the closing reason shown | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [722] Party invitations | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [723] Party members and queue | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [724] Party panel | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [725] Party playback rules | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [726] Party players keep in step: clock sync, small speed nudges and jumps when far be | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [727] Party queue | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [728] Party queue: tap an item to jump to it (host or allowed viewers); "Watch this in | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [729] Party room screen: large party code with Copy (phone/tablet), people with Host a | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [730] Party steers this player: playback follows the party's position, and a player th | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [731] Party sync | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [732] Start a watch party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [733] Start a watch party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [734] Start a watch party from a title: name it, everyone can play/pause/seek (or host | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [735] Start a watch party from a title: party shared with people on the same server; t | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [736] Viewers without control are told only the host can do this; a viewer's own play/ | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [737] Watch parties turned off | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [738] Watch parties turned off message (administrator setting) | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [739] Watch party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [740] Watch party | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [741] Watch party button on the player (people icon, filled when in a party, shows mem | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [742] Watch party from the player's menu (Apple TV "Watch party" item) | CLIENT:PARTY | party panel, join, invitations, sync
Watch together | [743] Watch party panel | CLIENT:PARTY | party panel, join, invitations, sync
Settings | [744] Activity (background tasks) | SDUI | server activity page
Settings | [745] Appearance: looks and themes | CLIENT:LOOK | looks/themes
Settings | [746] Apple TV colour choice by swatches suited to each colour kind (backgrounds, text | DONE | modform a_colour_row_is_picked_from_swatches_or_typed
Settings | [747] Automatic skip choices | CLIENT:VID | auto-skip per kind
Settings | [748] Automatic theme follows device | CLIENT:LOOK | follow device light/dark
Settings | [749] Away from home (From away screen) | CLIENT:AWAY | settings row
Settings | [750] Change password | DONE | settings branch Settings, Password
Settings | [751] Game settings | CLIENT:GAMES | game settings
Settings | [752] Grouped settings lists with coloured icon tiles, values, detail text, "This devi | DONE | settings_screens.rs
Settings | [753] Karaoke voice and Mix defaults | CLIENT:AUD | karaoke defaults
Settings | [754] Layout settings and modules | SDUI | module settings pages
Settings | [755] Legal notices | SDUI | server legal page
Settings | [756] Licences | DONE | settings branch About and licences
Settings | [757] Licences | DONE | settings branch About and licences
Settings | [758] Licences screen listing open-source licence notes (plus connect-from-away librar | DONE | settings branch About and licences
Settings | [759] Live TV settings: channel sets, channels per page, Look (theme, preview, logos), | SDUI | server pages
Settings | [760] Logs and diagnoser pages on the server | SDUI | server pages
Settings | [761] Modules menu entries | DONE | frame menu from renderMenu
Settings | [762] Music and sound settings | CLIENT:AUD | music sound settings
Settings | [763] Name and logo | DONE | settings branch brand editor (logo upload needs a server call)
Settings | [764] Name and logo (brand editor) | DROP | settings branch says not needed: editor is in Settings
Settings | [765] Notices | SDUI | server notices page
Settings | [766] Notification choices | SDUI | server notifications page
Settings | [767] Notifications: choose kinds | SDUI | server notifications page
Settings | [768] Personal colour picker on phone, tablet and Mac: system colour picker per colour | SDUI | colour row generic
Settings | [769] Picture-in-picture and rotation settings | CLIENT:VID | playback settings
Settings | [770] Playback quality preset for live TV | CLIENT:VID | playback settings
Settings | [771] Playback settings | CLIENT:VID | playback settings
Settings | [772] Profiles and limits are applied by the server everywhere; admins see everyone, o | DONE | docs: restrictions are the server's, nothing is filtered on the device
Settings | [773] Recording options (keep, start early, end late) | SDUI | server recording options
Settings | [774] Remember per server and per person | DONE | playing.json and device.json per device
Settings | [775] Remote access (away from home) setup | CLIENT:AWAY | remote access setup
Settings | [776] Remote and "Let other devices control" | CLIENT:CAST | let others control switch
Settings | [777] Saved servers first | DONE | servers branch saved-first toggle
Settings | [778] Saved servers preferences | DONE | servers branch saved-first toggle
Settings | [779] Server details | CLIENT:CONN | fingerprint needs identity key; address/version/sign out done
Settings | [780] Server name and mark (administrators) | DONE | settings branch Server name and badge
Settings | [781] Server settings on the server's website | SDUI | QR card to server settings page
Settings | [782] Servers on this device | DONE | servers branch
Settings | [783] Settings for installed modules | DONE | modform.rs module settings
Settings | [784] Settings menu | DONE | settings branch settings_screens.rs
Settings | [785] Settings menu | DONE | settings branch settings_screens.rs
Settings | [786] Settings rows the app adds to the server's Settings page | DONE | servers branch (Servers on this device)
Settings | [787] Settings screen with title, description and a width cap on large screens | DONE | settings_screens.rs
Settings | [788] Settings-style screens pushed from the navigation stack: notices, logs, names, p | DONE | settings_screens.rs
Settings | [789] Show or hide settings TV-only rows | SDUI | SDUI condition
Settings | [790] Signed-in devices | SDUI | server devices page
Settings | [791] Sound panel | CLIENT:AUD | sound and video settings
Settings | [792] Sound settings | CLIENT:AUD | sound and video settings
Settings | [793] Streaming choice (video) | CLIENT:AUD | sound and video settings
Settings | [794] Subtitle size | CLIENT:AUD | sound and video settings
Settings | [795] This app's log | CLIENT:DIAG | app log
Settings | [796] Two-step sign-in | DONE | settings branch Two-step sign-in
Settings | [797] Typeface set | CLIENT:LOOK | typeface sets
Settings | [798] Version tag | SDUI | server footer
Settings | [799] You tab rows | DONE | settings branch Settings (account)
Settings | [800] Your account settings | DONE | settings branch Settings (account)
Settings | [801] Your colours (personal theme colours): change any theme colour just for you, gro | SDUI | server personal colours page
Accessibility | [802] Activity button and task rows labelled for VoiceOver with the task state | DONE | witty-shell access.rs: every control named; focus memory (back_comes_to_the_page_as_it_was_left)
Accessibility | [803] Colour-contrast refusal: the server refuses a colour pair that is too close, and | DONE | witty-shell access.rs: every control named; focus memory (back_comes_to_the_page_as_it_was_left)
Accessibility | [804] Contrast checks | DONE | witty-shell access.rs: every control named; focus memory (back_comes_to_the_page_as_it_was_left)
Accessibility | [805] Focus memory | DONE | witty-shell access.rs: every control named; focus memory (back_comes_to_the_page_as_it_was_left)
Accessibility | [806] Keyboard shortcuts for moving layout items | DONE | everything_in_the_arranging_screen_can_be_reached_and_is_named
Accessibility | [807] Keyboard shortcuts sheet listing every player shortcut; game controllers and TV  | CLIENT:VID | player shortcut sheet
Accessibility | [808] Keyboard shortcuts: Cmd+K, Ctrl+K, Cmd+F open Search; Ctrl+[ and Ctrl+] move to  | CLIENT:A11Y | search/menu shortcuts
Accessibility | [809] Keys and key legend | CLIENT:A11Y | key legend
Accessibility | [810] Large TV layout | DONE | screens scale to the window (home_draws_at_every_size)
Accessibility | [811] Layout editor described by spoken words | DONE | arranging screen and profile tiles named (journeys)
Accessibility | [812] Layout editor with keys | DONE | arranging screen and profile tiles named (journeys)
Accessibility | [813] Profile tiles and server cards read aloud with name, Kids/Guest status, Last use | DONE | arranging screen and profile tiles named (journeys)
Accessibility | [814] Rail menu opens on hover, or from the "." key; Escape closes the drawer, then th | CLIENT:A11Y | rail menu keys
Accessibility | [815] Reduce Transparency and modest devices | CLIENT:A11Y | reduce transparency
Accessibility | [816] Reduced motion | DONE | system reduce motion read (RUST-REBUILD system settings row); nothing animates yet
Accessibility | [817] Reduced motion | CLIENT:CANVAS | canvas respects reduce motion
Accessibility | [818] Reduced motion | DONE | comfort.rs text size and reduce motion
Accessibility | [819] Reduced-motion and text scaling | DONE | comfort.rs text size and reduce motion
Accessibility | [820] Remote and controller input labels | CLIENT:A11Y | input labels
Accessibility | [821] Remote and keyboard focus | DONE | focus journeys; access.rs
Accessibility | [822] Remote and pad focus | DONE | focus journeys; access.rs
Accessibility | [823] Remote-control focus for layout moves | DONE | focus journeys; access.rs
Accessibility | [824] Screen reader labels | DONE | focus journeys; access.rs
Accessibility | [825] Screen reader labels on controls | DONE | merge-roles branch roles.rs
Accessibility | [826] Search announces the result count to assistive tech ("Nothing found" or "N found | CLIENT:A11Y | result count announcement
Accessibility | [827] Subtitle size and video controls | CLIENT:VID | subtitle size and system caption style
Accessibility | [828] Subtitle text size and system caption style | CLIENT:VID | subtitle size and system caption style
Accessibility | [829] Touch-sized targets | SDUI | witty-screens sizes
Notifications | [830] Bell list | SDUI | server notifications page
Notifications | [831] Choose what you are told about | SDUI | server notifications page
Notifications | [832] Clear one notification | SDUI | server notifications page
Notifications | [833] Download notifications | CLIENT:DL | download-done notification
Notifications | [834] Mark notifications read | SDUI | server notifications page
Notifications | [835] New server notifications in the phone's own list | CLIENT:NOTIF | system notification
Notifications | [836] Notifications | DROP | old desktop app had none
Notifications | [837] Notifications list | SDUI | server notifications page
Notifications | [838] Notifications page | SDUI | server notifications page
Notifications | [839] Notifications tab | SDUI | server notifications page
Notifications | [840] On this phone choices | CLIENT:NOTIF | device notification choices and reminders
Notifications | [841] Reminder alert on TV | CLIENT:NOTIF | device notification choices and reminders
Notifications | [842] Reminder for a programme | CLIENT:NOTIF | device notification choices and reminders
Notifications | [843] Screen time warnings | CLIENT:SCREEN | warnings
Notifications | [844] Skip notice with Undo | CLIENT:VID | skip notice with Undo
Notifications | [845] Tap notification to open now playing | CLIENT:SYS | tap notification
Notifications | [846] Watch party and news overlay | CLIENT:PARTY | news line and invitation banner
System integration | [847] Android TV home screen channel and Watch Next | CLIENT:SYS | Android TV home
System integration | [848] Android TV Top Shelf | CLIENT:SYS | Android TV home
System integration | [849] Background audio with foreground service | CLIENT:SYS | background audio
System integration | [850] Background sound | CLIENT:SYS | background audio
System integration | [851] Camera | CLIENT:CONN | camera permission for QR
System integration | [852] Clipboard | CLIENT:SYS | clipboard
System integration | [853] Double-click title bar | DROP | Electron title-bar behaviour
System integration | [854] Downloads and external links | CLIENT:SYS | open links in browser
System integration | [855] FreeBSD start script and uninstall | DROP | Electron start script
System integration | [856] Full screen | CLIENT:SYS | window full screen
System integration | [857] Fullscreen Karaoke | CLIENT:SYS | immersive mode
System integration | [858] Guide key on remote | CLIENT:SYS | guide key
System integration | [859] Help menu | CLIENT:SYS | Help menu
System integration | [860] Helper program for away-from-home connections | DROP | helper program superseded by in-process iroh
System integration | [861] Links into the app | CLIENT:SYS | deep links
System integration | [862] Links into the app | CLIENT:SYS | deep links
System integration | [863] Linux packages | CLIENT:PACK | Linux packages
System integration | [864] Local network and shared app storage | DONE | servers branch Info.plist (NSLocalNetworkUsageDescription, NSBonjourServices)
System integration | [865] Logo for light or dark look | SDUI | server logo variant
System integration | [866] Mac menu bar | CLIENT:SYS | Mac menu bar
System integration | [867] Mac window buttons | DROP | Electron custom title bar
System integration | [868] macOS uninstaller command | CLIENT:PACK | macOS uninstaller
System integration | [869] Media session for system controls | CLIENT:SYS | media session
System integration | [870] Controllers with A and B swapped | CLIENT:GAMES | controller A/B swap
System integration | [871] Open help, licences and logs | CLIENT:DIAG | help sheet and logs
System integration | [872] Open links in the browser | CLIENT:SYS | open links in browser
System integration | [873] Open this on a phone or computer | CLIENT:VIEWS | open this on a phone or computer message
System integration | [874] Opens links from outside the app (scheme deep links) | CLIENT:SYS | URL scheme
System integration | [875] PDF booklet from album | CLIENT:SYS | PDF booklet
System integration | [876] Permissions granted to pages | DROP | web-page permissions
System integration | [877] Picture in picture | CLIENT:SYS | PiP
System integration | [878] Right-to-left and mixed text | DONE | witty-text with parley bidi; journey rows_go_to_their_end_in_both_reading_directions
System integration | [879] Share | CLIENT:SYS | share
System integration | [880] Share and open a web link (no deep links) | DROP | row records an absence
System integration | [881] Single window | CLIENT:SYS | single window
System integration | [882] Siri Remote and AirPlay Now Playing | CLIENT:SYS | now playing
System integration | [883] Siri, shortcuts, widgets | DROP | row records an absence
System integration | [884] Title bar with window controls | DROP | Electron title bar
System integration | [885] Top Shelf (Apple TV) | CLIENT:SYS | Top Shelf
System integration | [886] Top Shelf entries cleared on forget | CLIENT:SYS | Top Shelf
System integration | [887] TV menu | CLIENT:SYS | TV mode menu
System integration | [888] TV mode (Plasma Bigscreen or --tv) | CLIENT:SYS | TV mode (docs/PLASMA-BIGSCREEN.md)
System integration | [889] Wake from sleep reconnects away-from-home link | CLIENT:AWAY | reconnect after sleep
System integration | [890] Web join and sign-in from a web page | CLIENT:SYS | join from a web link
System integration | [891] Window size remembered | CLIENT:SYS | window size remembered
System integration | [892] Windows installer and uninstaller | CLIENT:PACK | Windows installer
System integration | [893] Zoom the page | DROP | page zoom is replaced by text size (settings branch prefs.rs)
Away from home | [894] Automatic return to home server address | CLIENT:AWAY | away link
Away from home | [895] Away invite: create, share, join with code | CLIENT:AWAY | away link
Away from home | [896] Away status | CLIENT:AWAY | away link
Away from home | [897] Away-from-home connection | CLIENT:AWAY | away link
Away from home | [898] Away-from-home connection stays alive: network change is reported so the connect | CLIENT:AWAY | away link
Away from home | [899] Code for a TV away from home | SDUI | server page shows the TV code
Away from home | [900] Connect away from home | CLIENT:AWAY | away link
Away from home | [901] Connect away from home (peer to peer) | CLIENT:AWAY | away link
Away from home | [902] Connect from away without opening a port | CLIENT:AWAY | away link
Away from home | [903] Connect through a private network | CLIENT:AWAY | away link
Away from home | [904] Connect to your server from away without opening it to the internet: device key  | CLIENT:AWAY | away link
Away from home | [905] Connection ended in background and restarted when app becomes active again | CLIENT:AWAY | away link
Away from home | [906] Connection status text | CLIENT:AWAY | away link
Away from home | [907] Invite a device | SDUI | server Settings page creates the invite
Away from home | [908] Lower quality from away | CLIENT:AWAY | away link
Away from home | [909] Make an invite | CLIENT:AWAY | away link
Away from home | [910] Notices on the licences screen for the away-from-home library | CLIENT:AWAY | away link
Away from home | [911] Path status in the title bar | CLIENT:AWAY | away link
Away from home | [912] Reach a server that is not at home | CLIENT:AWAY | away link
Away from home | [913] Remember this server away | CLIENT:AWAY | away link
Away from home | [914] Remote access devices list | SDUI | server remote-access page
Away from home | [915] Remove a device from away access | SDUI | server remote-access page
Away from home | [916] Stop or connect again away from home | CLIENT:AWAY | stop/connect again
Away from home | [917] Watch away with sign-in kept | CLIENT:AWAY | stop/connect again
Diagnostics | [918] "This app's log" screen showing the last 200 lines of the app's client log | CLIENT:DIAG | app log screen / connecting log
Diagnostics | [919] Connecting log | CLIENT:DIAG | app log screen / connecting log
Diagnostics | [920] Connection and sync errors with retry | DONE | journey a_page_that_fails_says_the_servers_words_and_asks_again_once_a_time
Diagnostics | [921] Connection check | CLIENT:DIAG | connection check, copy details
Diagnostics | [922] Connection check report | CLIENT:DIAG | connection check, copy details
Diagnostics | [923] Connection check with copy and share | CLIENT:DIAG | connection check, copy details
Diagnostics | [924] Copy diagnostic info | CLIENT:DIAG | connection check, copy details
Diagnostics | [925] Crash handling | DROP | web-page crash reload
Diagnostics | [926] Crash report | CLIENT:DIAG | crash reports
Diagnostics | [927] Crash reports | CLIENT:DIAG | crash reports
Diagnostics | [928] Design gallery page (developer) | DROP | developer gallery
Diagnostics | [929] Errors reported to the server | CLIENT:DIAG | error reports to the server
Diagnostics | [930] Local app log | CLIENT:DIAG | local log
Diagnostics | [931] Local app log | CLIENT:DIAG | local log
Diagnostics | [932] Open logs folder | CLIENT:DIAG | local log
Diagnostics | [933] Playback failure note | CLIENT:VID | playback failure note
Diagnostics | [934] Problem messages with what to do | DONE | pages and sign-in say what went wrong (journeys a_wrong_address_says_so, a_wrong_password_says_so...)
Diagnostics | [935] Reading text on Apple TV or selecting it elsewhere (text selection on non-TV) | CLIENT:A11Y | text selection
Diagnostics | [936] Section failed with Retry | SDUI | SDUI section error
Diagnostics | [937] Send error reports to the server | CLIENT:DIAG | redacted reports
Diagnostics | [938] Send logs to the server | CLIENT:DIAG | redacted reports
Diagnostics | [939] Server features check | DONE | server features check (a_server_that_cannot_arrange_yet_says_so_plainly)
Diagnostics | [940] This app's log | CLIENT:DIAG | app log
Other | [941] Activity button showing the server's background work (scans and other jobs) with | SDUI | server activity page
Other | [942] Activity settings shortcut for administrators (opens the server's activity page) | SDUI | server activity page
Other | [943] Activity sheet with "Now" and "History" tabs | SDUI | server activity page
Other | [944] Alert "That can only be played on an iPhone or iPad." when a web-only item is op | CLIENT:VIEWS | web-only item message
Other | [945] Alert and notice close action | SDUI | SDUI alert
Other | [946] Animated artwork (canvas) on pages | CLIENT:CANVAS | animated artwork
Other | [947] Apple TV note that the page can only be opened on a phone, tablet or computer | CLIENT:VIEWS | web-only page message
Other | [948] Apple TV screens without a web view | SDUI | by design, all server pages are SDUI
Other | [949] Apple TV Top Shelf: the home screen's picks shown on the Apple TV home screen, f | CLIENT:SYS | Top Shelf
Other | [950] Copy text to the clipboard | CLIENT:SYS | clipboard
Other | [951] Dark/light/auto theme follows system appearance when set to auto | CLIENT:LOOK | follow system appearance
Other | [952] Data extraction rules: no cloud or device backup | DONE | packaging/android/AndroidManifest.xml allowBackup=false
Other | [953] Debug-only touch preview screen | DROP | debug-only
Other | [954] Each tab keeps its own navigation stack; Back on a tab's first screen returns to | DONE | router.rs back stack
Other | [955] Footer with server version number and stage tag (e.g. pre-release badge) and leg | SDUI | server footer
Other | [956] Help link and About | DONE | settings branch About
Other | [957] Help sheet | CLIENT:DIAG | help sheet
Other | [958] Input in use indicator on Apple TV (controller in use) | CLIENT:A11Y | input in use indicator
Other | [959] Legal text on the connect screen | CLIENT:CONN | legal text on connect screen
Other | [960] Mini player sits above the tab bar while something plays; video dock keeps a vid | CLIENT:VID | mini player above tab bar
Other | [961] Mobile tab bar and side menu | DONE | frame menu styles
Other | [962] Network security config | DROP | Android plumbing, handled by packaging/android
Other | [963] Notices at the top of the screen for remote and party events (e.g. now playing o | CLIENT:PARTY | notices for remote and party events
Other | [964] Page opened in the browser when it has no native screen ("Open in your browser") | CLIENT:SYS | open in browser
Other | [965] Pages refresh while open | DONE | journey live_events_ask_again_for_the_page_on_screen...
Other | [966] Pause, Resume and Cancel buttons on a running task | SDUI | server task commands
Other | [967] Phone bottom bar | DONE | frame menus per look
Other | [968] Phone menu sheet | DONE | frame menus per look
Other | [969] Post-update wait screen: "update in progress" with a Check button and an "Other" | CLIENT:CONN | post-update waiting screen
Other | [970] Record a programme: start early and finish late (On time, or padding minutes); r | SDUI | server recording options
Other | [971] Retry screen when a server page fails to open ("This page couldn't open…") with  | DONE | journey a_page_that_fails_says_why_and_can_be_tried_again
Other | [972] Screen saver blocked during playback | CLIENT:SYS | keep screen on
Other | [973] Screen stays awake while a server page or game is open | CLIENT:SYS | keep screen on
Other | [974] Server identity warning and removal | CLIENT:CONN | identity warning
Other | [975] Server pages in a web view | CLIENT:VIEWS | module views
Other | [976] Server pages inside the app | DONE | pages in the shell with Back
Other | [977] Server unreachable and lost contact | DONE | live events reconnect; failed page offers Retry
Other | [978] Server-defined menus, pages and modules (SDUI) render inside the shell | DONE | rust-rebuild journey home / served pages
Other | [979] Server-driven pages | DONE | rust-rebuild journey home / served pages
Other | [980] Settings and You are one menu entry at the end; hidden entries follow the househ | SDUI | server menu
Other | [981] Shared shake-on-error animation honours Reduce Motion (no shake when reduced) | DROP | no shake animation
Other | [982] Shell re-drawn per server and per person (switching server or profile starts a f | DONE | sign_out and frame redraw (a_change_of_look_redraws_the_frame)
Other | [983] Sign-in background glow and Apple TV backdrop image | DROP | looks only
Other | [984] Try again and "Scan again" on failed history items, with the error and suggested | SDUI | server task page
Other | [985] Watch-on-device pause when screen is off | CLIENT:SYS | pause when screen off
Other | [986] Watch-party and remote item links | CLIENT:SYS | deep links
Other | [987] Web player for server pages opened in-app (games page, pages under the strip) | CLIENT:VIEWS | web games page

## Owners' notes (2026-12-18)
- Games player (package 8): game-session API = WittyPlay api.json play/* and games/{id}/saves|shots, served under /api/v2/modules/wittyplay/; video over WebRTC (wittyplay-stream crate). Lands when WittyPlay rust-0.10-merge -> rust-0.10 (WittyPlay sends the commit). Don't build before. Read: `git show origin/rust-0.10-merge:api.json` in wittywilla/WittyPlay.
- Library: 142 SDUI rows -> library PARITY as CLI-<n> (source + page per row); layout-only rows -> core/SDUI.
- WittyPlay: 19 SDUI rows -> PLAY rows; mapping to come.

## Order after the usage cut (2026-12-18: max 1 subagent, Sonnet, one package at a time)
Queue -> after running queue+downloads finish:
1. video (resume rust-rebuild-video once wmp-media PlayerState rev arrives)
2. FFmpeg cross builds for wmp-media (client work): add iOS, tvOS, Android arm64/armv7, FreeBSD to WittyMediaPlayer scripts/setup-toolchain*.sh reusing scripts/ffmpeg-components.sh; bindgen sysroot args; keep build.rs 8.1 guard; MediaCodec hw device in player.rs. iOS/tvOS builds in GitHub macOS CI (no Mac builds). PRs to WittyMediaPlayer rust-0.10.
3. wmp-media engine PRs: HTTP Range ByteSource + HLS; buffered/stall; chapters/markers; quality switching; music engine.
4. client: swap witty-player to wmp-media; remove libmpv/AVPlayer/Media3.
5. then audit packages 3.. in order (connect & sign-in, live TV (WittyTV API?), system integration, ...).
- Coordinator conditions on wmp-media everywhere: (1) app-store FFmpeg LGPL-only (no --enable-gpl/--enable-nonfree), checked by the build; no store shipping until owner settles the app-store licence exception; (2) only used decoders/demuxers, per-platform size lines in CI; (3) PiP (AVSampleBufferDisplayLayer) and casting (AVRoutePickerView etc.) in the player API so every app gets them.
- WittyTV: client owns live player; contract = WittyTV api.json routes; asked WittyTV for a pure-Rust crate porting steps.js/liveAuto/timeshift/tracks/stall guard (events in, actions out). Guide = SDUI time grid from SDK.
- rust-system: 92 rows as CSP-001..092 in server docs/plans/parity/client-pages.md (#1162). SDK lacks tabs state, masked input, upload, download/copy, LogView, Progress -> server pages use stand-ins; passwords are plain fields with a `password` flag -> CHECK witty-page masks fields flagged password (dots, never spoken).
- Core: Problem.errors [{field, detail}] next contract change; page commands return field errors as Answer.errors (200), not 422.
- VIDEO WIP: rust-rebuild-video 9c2f8384 (uncompiled): engine.rs Engine trait (Snapshot + commands), `Today` adapter over witty_player::Player, types for fit/zoom/subtitle style/3D/disc keys, Features flags. Next per its plan: viewing.rs settings, settings sheet as pages, quality ladder (maxBitrateKbps re-request, auto drop on stalls), skip button/auto-skip (next boundary in Film::due), shortcuts, chapter ticks, mini player, on-screen remote, mock + journeys. Keep new logic in new modules (queue branch edits Film/app.rs/screens.rs). Asked library for chapters/segments/3D on Playback.
- Library: chapters/segments(intro|recap|credits|preview, empty until detector)/stereo3d going into Playback on lib/playroutes (#1156); next-up counts from credits start when marked. Commit to come.
- DOWNLOADS done: rust-rebuild-downloads head 674e0d2b (base merge-roles). FIX BEFORE/AT MERGE: it hand-reads GET /me/limits — use generated getLimits(own account id from getMe) (core e837d132; servers branch already does). Offline routes (GET/POST /offline/items/{id}, POST /offline/renew) asked of library; stubs stay mock-only. Not built: art for downloads, visualizer for local music, offline screen time, download-done notification, background downloads.
- Offline contract (library, commit to come): GET /offline/items/{id} -> {sizes:[{quality,label,bytes(estimate),maxBitrateKbps,ready}]} (original always ready); POST {quality} -> OfflineCopy{state: ready|making|queued, progress?(0..1), position?(queue), url?, bytes?, licenceEndsAt?}; event {kind:"offline", id:itemId} -> POST again (and once at sign-in for making/queued; no polling); POST /offline/renew {items} -> {items:[{itemId, licenceEndsAt?, revoked}]}; 30-day licence; all gated by getLimits features.downloads. Client: show making/queued states in Downloads list.
- LIVE TV crate: wittytv-player (WittyTV repo, alpha, 7ba92ce) — LOCAL ONLY until the owner OKs the push (path /Volumes/WittyDev/Github/wittytv/WittyTV/crates/wittytv-player). Don't depend on it in pushed client code until it's on GitHub (CI can't build a path dep). Shape: Player::new(viewer, lineup); handle(Event)->Vec<Action>; Events Key/Digit/Tick{now_ms}/Answer(Tune|StartOver|CatchUp|Quality|Timeline)/Stalled/Playing/Failed/Fragment/Position; Actions Tune/StartOver/CatchUp/Leave/ChangeQuality/Show|HideBanner/Show|ClearDigits/Seek/Retry/ShowFailure; next_wake_ms() for idle; send Tick (server-corrected now) before Key/Digit/Answer; words are the client's; start_over() method. Not ported: saved step, language names, controls fade, sync.js clock offset.
- GAMES API LANDED: WittyPlay rust-0.10 37b3e21 (play/*, games/{id}/saves|shots under /api/v2/modules/wittyplay/, WebRTC via wittyplay-stream). Games player package (8) can start in its turn.
- OFFLINE CONTRACT: lib/routes 5aceea3ab (getOfflineSizes, keepOffline, getOfflineFile GET /offline/items/{id}/copies/{quality} Range 206, renewOffline; EventKind::Offline; progress 0..1). Pictures: GET /pictures/{id}?w= (160/320/480/640/1280/1920/2560). Not in 4976973d1 — asked library for one rev with queue+offline; then switch downloads to generated offline calls.
