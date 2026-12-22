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
- Every row has an ID that is kept for good: other plans, commits and merged rows name a row by it.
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

## Capabilities

The owner's rule (2026-12-22): parity is **what a person can do**, built once in shared Rust and the better way, not once
per old app. So the rows below, which list the same feature once per old app, are merged here into capabilities. Each is
built once, drawn the same on every platform, and proven by tests; pages the server draws cover whatever they can. The old
rows stay under [Rows](#rows) with their ids, so no option is lost: a capability is done only when every row it merges is.

The groupings are in `docs/parity/caps-*.txt`; `python3 docs/parity/build.py` writes the tables from them and from the
rows' own states, and `--check` fails when a row is in no capability or the tables are stale.

**One system for televisions and remotes.** TV mode is not a set of separate screens: it is the same pages with the
television form of the frame (the server's menu for `tv`), one focus system that moves by direction on every page and
screen, one table of what a television offers of each page (WittyScreens' `tvLevels`), and one set of keys (Back, bumpers,
Search, Options, media keys) that every screen answers through the same commands. Playing on other devices and the remote
are the same commands sent over the server. The server's `docs/plans/parity/tv-mode.md` rows are proven through these.

<!-- capabilities -->

279 capabilities merge the 1091 rows: 9 done, 228 built untested, 31 partly, 11 not yet.

**Connect**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-001 | Find servers on the local network and list them, with looking and none-found states | CON-030, CON-031, CON-032, CON-033, CON-036 | Built, untested (0 of 5 rows proven) |
| C-002 | Remembered servers: list, cards with logo and name, saved shown first | CON-002, CON-007, CON-046, CON-048, CON-049, CON-050, CON-062, CON-064, CON-071 | Built, untested (3 of 9 rows proven) |
| C-003 | Choose a server, also one that moved to a new address | CON-005, CON-006, CON-058 | Built, untested (0 of 3 rows proven) |
| C-004 | Type a server address, safely (https for public names, no plain http outside the local network) | CON-028, CON-029, CON-047, CON-075 | Built, untested (0 of 4 rows proven) |
| C-005 | Remove one server, all servers, or those not reached for a while, with Undo | CON-024, CON-034, CON-035, CON-042, CON-051, CON-052, CON-053, CON-054, CON-076 | Built, untested (0 of 9 rows proven) |
| C-006 | Check and trust the server's identity; warn when the key changed | CON-004, CON-037, CON-059, CON-074 | Built, untested (2 of 4 rows proven) |
| C-007 | Connecting progress with steps, elapsed time and a way out | CON-016, CON-017, CON-018, CON-019, CON-040 | Built, untested (1 of 5 rows proven) |
| C-008 | Connection check with a report when connecting fails | CON-020, CON-021, CON-022, CON-067 | Built, untested (1 of 4 rows proven) |
| C-009 | Clear messages: certificate problem, offline, lost contact | CON-003, CON-041, CON-043 | Built, untested (0 of 3 rows proven) |
| C-010 | Server not set up, just updated, or too old for this app | CON-060, CON-061, CON-065, CON-066, CON-068, CON-069, CON-070 | Built, untested (3 of 7 rows proven) |
| C-011 | Connect or sign in with a code typed on the device | CON-015, CON-025, CON-026, CON-027, CON-072, CON-073 | Built, untested (0 of 6 rows proven) |
| C-012 | Connect by scanning a QR code | CON-010, CON-055 | Built, untested (0 of 2 rows proven) |
| C-013 | Approve another device's sign-in (QR code, code and PIN) | CON-001 | Built, untested (0 of 1 rows proven) |
| C-014 | The server's brand on connect and sign-in: logo, mark, name colouring | CON-056, CON-057, CON-063 | Built, untested (0 of 3 rows proven) |
| C-015 | Keys, remote and controller on the connect screens | CON-039 | Built, untested (0 of 1 rows proven) |
| C-016 | Open the logs from the connect screen | CON-044 | Built, untested (0 of 1 rows proven) |
| C-017 | Connect away from home: private connection, invite links, TV code | CON-008, CON-009, CON-011, CON-012, CON-013, CON-023, CON-038, CON-045 | Built, untested (0 of 8 rows proven) |
| C-018 | Connect page in a plain web browser | CON-014 | Built, untested (0 of 1 rows proven) |

**Sign-in**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-019 | Sign in with username and password | SGN-026, SGN-027, SGN-035, SGN-020 | Built, untested (2 of 4 rows proven) |
| C-020 | Two-step sign-in: authenticator and recovery codes, and setting it up | SGN-014, SGN-033, SGN-034 | Built, untested (1 of 3 rows proven) |
| C-021 | Sign in with a code shown on the server or another device (typed, number pad, boxes) | SGN-004, SGN-005, SGN-006, SGN-012, SGN-022, SGN-023, SGN-025, SGN-029 | Partly (0 of 8 rows proven) |
| C-022 | Sign in with a QR code and changing PIN, approved from a signed-in device | SGN-002, SGN-003, SGN-008, SGN-015, SGN-016, SGN-017, SGN-019, SGN-021, SGN-024 | Built, untested (0 of 9 rows proven) |
| C-023 | Sign-in kept safely by the system, one per server and account | SGN-009, SGN-010, SGN-030, SGN-031, SGN-011 | Built, untested (1 of 5 rows proven) |
| C-024 | Sign out of this device; asked to sign in again when the sign-in ends | SGN-013, SGN-028 | Built, untested (1 of 2 rows proven) |
| C-025 | Administrator actions ask for the password again | SGN-001 | Partly (0 of 1 rows proven) |
| C-026 | Who's watching: pick a profile, also one with no password | SGN-036, SGN-037 | Done (2 of 2 rows proven) |
| C-027 | Sign-in page layouts for every kind of device | SGN-032 | Built, untested (0 of 1 rows proven) |
| C-028 | First-run look and theme choice | SGN-007 | Done (1 of 1 rows proven) |
| C-029 | Sign in from away with a one-time invite | SGN-018 | Built, untested (0 of 1 rows proven) |

**Accounts and profiles**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-030 | Who's watching and switching profile, with password, PIN or authenticator code | ACC-055, ACC-070, ACC-072, ACC-073, ACC-074, ACC-075, ACC-076, ACC-081 | Built, untested (2 of 8 rows proven) |
| C-031 | Sign out and leave a server | ACC-071 | Built, untested (0 of 1 rows proven) |
| C-032 | Change own password, two-step sign-in, and see or sign out devices | ACC-009, ACC-010, ACC-066 | Built, untested (0 of 3 rows proven) |
| C-033 | Parents' PIN: set, change, remove; needed to leave a children's profile | ACC-032, ACC-033, ACC-034, ACC-035, ACC-036 | Built, untested (0 of 5 rows proven) |
| C-034 | Manage profiles: add (kinds), rename, username, password or PIN, remove | ACC-002, ACC-016, ACC-027, ACC-028, ACC-029, ACC-037, ACC-040, ACC-046, ACC-047, ACC-048, ACC-056, ACC-057, ACC-058 | Built, untested (0 of 13 rows proven) |
| C-035 | Profile picture and colour | ACC-039, ACC-049, ACC-050, ACC-051, ACC-067, ACC-083 | Built, untested (0 of 6 rows proven) |
| C-036 | Profile limits: age, kinds, libraries, collections, genres, tags, exceptions per title | ACC-005, ACC-006, ACC-011, ACC-012, ACC-015, ACC-019, ACC-020, ACC-021, ACC-024, ACC-031, ACC-041, ACC-042, ACC-043, ACC-045, ACC-059 | Built, untested (0 of 15 rows proven) |
| C-037 | Profile limits: what they can do (feature switches) | ACC-017, ACC-044, ACC-080 | Built, untested (0 of 3 rows proven) |
| C-038 | Screen time: allowance, bedtime, warnings, asking a parent for more | ACC-007, ACC-008, ACC-030, ACC-054, ACC-060, ACC-061, ACC-062, ACC-063, ACC-064, ACC-065 | Built, untested (0 of 10 rows proven) |
| C-039 | Activity and watch report for a profile; forget its history | ACC-001, ACC-018, ACC-052, ACC-053, ACC-079 | Built, untested (0 of 5 rows proven) |
| C-040 | Look and theme: per device, per profile, for everyone, or required by an administrator | ACC-004, ACC-023, ACC-025, ACC-026, ACC-077 | Built, untested (1 of 5 rows proven) |
| C-041 | Personal colours, theme maker and importing a theme file | ACC-022, ACC-038, ACC-078 | Partly (0 of 3 rows proven) |
| C-042 | Customise a page and the main menu; administrator placement settings | ACC-003, ACC-013, ACC-014 | Partly (0 of 3 rows proven) |
| C-043 | Shell layout editor and wireframe layouts | ACC-069, ACC-082 | Built, untested (0 of 2 rows proven) |
| C-044 | Channel sets shared with every profile | ACC-068 | Built, untested (0 of 1 rows proven) |

**Home**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-045 | Home drawn from the server's layout: rows, sections, modules' sections | HOM-017, HOM-018, HOM-019, HOM-020, HOM-027, HOM-035 | Built, untested (0 of 6 rows proven) |
| C-046 | Hero: featured banner, rotation, facts, main button, picture fade | HOM-008, HOM-010, HOM-011, HOM-015 | Built, untested (0 of 4 rows proven) |
| C-047 | Greeting by time of day | HOM-009, HOM-014 | Built, untested (0 of 2 rows proven) |
| C-048 | Cards: badges and progress | HOM-004 | Built, untested (0 of 1 rows proven) |
| C-049 | Rows: recommendations, on TV now, random pick | HOM-003, HOM-030, HOM-031, HOM-034 | Built, untested (0 of 4 rows proven) |
| C-050 | Home that cannot load, and empty library states | HOM-007, HOM-013 | Built, untested (0 of 2 rows proven) |
| C-051 | Customise Home: arrange, hide, card size and density per row, layout experiences | HOM-005, HOM-006, HOM-016, HOM-021, HOM-022, HOM-023, HOM-024, HOM-025, HOM-032 | Built, untested (0 of 9 rows proven) |
| C-052 | Menu style and position, per kind of device (bars, tabs, TV menu) | HOM-001, HOM-026, HOM-033, HOM-037 | Built, untested (1 of 4 rows proven) |
| C-053 | Brand name, logo, colours and the coloured server name on every bar | HOM-002, HOM-036 | Built, untested (1 of 2 rows proven) |
| C-054 | Newer server notice | HOM-028, HOM-029 | Built, untested (0 of 2 rows proven) |
| C-055 | Continue watching on the TV's own home screen (top shelf) | HOM-012, HOM-038 | Built, untested (0 of 2 rows proven) |

**Browse and libraries**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-056 | Libraries: list, kinds, and each opening as the right kind of page | BRW-005, BRW-016, BRW-020, BRW-022 | Built, untested (0 of 4 rows proven) |
| C-057 | Library page: cards, sizes, long lists loading as you scroll, title counts | BRW-006, BRW-011, BRW-017, BRW-027, BRW-044 | Built, untested (0 of 5 rows proven) |
| C-058 | Library layout: grid or shelves | BRW-019 | Built, untested (0 of 1 rows proven) |
| C-059 | Sort and filter a library; saved views | BRW-012, BRW-014, BRW-018, BRW-023, BRW-024, BRW-025, BRW-035 | Built, untested (0 of 7 rows proven) |
| C-060 | Library that doesn't load | BRW-021 | Built, untested (0 of 1 rows proven) |
| C-061 | Collections, playlists and smart playlists; Watch later | BRW-008, BRW-009, BRW-040, BRW-046 | Built, untested (0 of 4 rows proven) |
| C-062 | Art for categories, collections, studios, networks and services | BRW-007, BRW-042 | Built, untested (0 of 2 rows proven) |
| C-063 | Music library: tabs, views and sorts for albums, artists and songs | BRW-028, BRW-029, BRW-030, BRW-031, BRW-032, BRW-033, BRW-041 | Built, untested (0 of 7 rows proven) |
| C-064 | Album, artist and author pages; track lists | BRW-002, BRW-003, BRW-004, BRW-045 | Built, untested (0 of 4 rows proven) |
| C-065 | Show seasons and episodes choice | BRW-038 | Built, untested (0 of 1 rows proven) |
| C-066 | Shuffle a library | BRW-039 | Built, untested (0 of 1 rows proven) |
| C-067 | Pin a library in the menu | BRW-026, BRW-034 | Built, untested (0 of 2 rows proven) |
| C-068 | Administrators: add or scan a library, titles awaiting a match check | BRW-001, BRW-036, BRW-043 | Built, untested (0 of 3 rows proven) |
| C-069 | Games shelf sorts | BRW-013 | Built, untested (0 of 1 rows proven) |
| C-070 | Cover flow | BRW-010 | Built, untested (0 of 1 rows proven) |
| C-071 | Item page reached from a library | BRW-015 | Built, untested (0 of 1 rows proven) |
| C-072 | Search box on a library | BRW-037 | Built, untested (0 of 1 rows proven) |

**Layouts and views**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-073 | Look (the whole layout), chosen per device and at first run | LAY-013, LAY-015, LAY-016 | Built, untested (2 of 3 rows proven) |
| C-074 | Theme (colours), custom colours, theme maker and importing a theme file | LAY-005, LAY-012, LAY-027, LAY-028, LAY-029, LAY-030 | Built, untested (0 of 6 rows proven) |
| C-075 | Finish: scene background, glass panels, buttons, type | LAY-010 | Built, untested (0 of 1 rows proven) |
| C-076 | Menu style: side menu, rail, drawer, bottom or top tabs, TV menus | LAY-014, LAY-019, LAY-020, LAY-025, LAY-026, LAY-032 | Built, untested (0 of 6 rows proven) |
| C-077 | Brand mark, name and the server name coloured in every frame | LAY-001, LAY-002, LAY-021, LAY-022 | Built, untested (0 of 4 rows proven) |
| C-078 | Density and card sizes | LAY-004, LAY-006, LAY-007 | Built, untested (0 of 3 rows proven) |
| C-079 | Edit a page's layout | LAY-008, LAY-009 | Built, untested (0 of 2 rows proven) |
| C-080 | Grid, list or shelves on library and collection pages; views and filters on Home | LAY-003, LAY-011, LAY-036 | Built, untested (0 of 3 rows proven) |
| C-081 | Settings menu layout; show episode layout | LAY-023, LAY-024 | Built, untested (0 of 2 rows proven) |
| C-082 | The page's dock at the side | LAY-017 | Done (1 of 1 rows proven) |
| C-083 | A module's view keeps playing in a corner | LAY-018 | Done (1 of 1 rows proven) |
| C-084 | Title bar colours follow the page | LAY-031 | Built, untested (0 of 1 rows proven) |
| C-085 | TV guide: row height, preview size, highlight and theme | LAY-033, LAY-034, LAY-035 | Built, untested (0 of 3 rows proven) |

**Item pages**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-086 | Title page: hero with backdrop, title logo, facts, technical details, crumb trail | ITM-006, ITM-015, ITM-016, ITM-018, ITM-019, ITM-021, ITM-037, ITM-038, ITM-040, ITM-043 | Built, untested (0 of 10 rows proven) |
| C-087 | Play, resume and start over from a title | ITM-020, ITM-029, ITM-030 | Built, untested (0 of 3 rows proven) |
| C-088 | Mark watched or unwatched, like, watch later, save to a collection | ITM-023, ITM-031 | Built, untested (0 of 2 rows proven) |
| C-089 | Cast, crew, guests and credits | ITM-004, ITM-005 | Built, untested (0 of 2 rows proven) |
| C-090 | Seasons and episodes on a show's page | ITM-034, ITM-035 | Built, untested (0 of 2 rows proven) |
| C-091 | Other versions, editions, extras, bonus features and trailers | ITM-003, ITM-014, ITM-027, ITM-039, ITM-042 | Built, untested (0 of 5 rows proven) |
| C-092 | Where to watch: streaming services, rent or buy | ITM-024, ITM-044, ITM-045 | Built, untested (0 of 3 rows proven) |
| C-093 | Scene pictures, moving artwork (canvas), skip points and background loops | ITM-002, ITM-025, ITM-026, ITM-032 | Built, untested (0 of 4 rows proven) |
| C-094 | Disc pages: copies, menus and titles, encrypted discs, why a title was picked | ITM-007, ITM-008, ITM-010, ITM-011, ITM-013, ITM-046, ITM-047 | Built, untested (0 of 7 rows proven) |
| C-095 | Play on another device or start a watch party from a title | ITM-028, ITM-036 | Partly (0 of 2 rows proven) |
| C-096 | Title not found or not allowed | ITM-041 | Built, untested (0 of 1 rows proven) |
| C-097 | Administrator tools on a title: match, artwork, disc choice, scene names, intros and credits, canvas | ITM-001, ITM-009, ITM-012, ITM-017, ITM-022 | Partly (0 of 5 rows proven) |
| C-098 | Server task progress card | ITM-033 | Built, untested (0 of 1 rows proven) |

**Search**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-099 | Search the whole server as you type, with results grouped by kind | SRC-005, SRC-008, SRC-009, SRC-010, SRC-011, SRC-012, SRC-014, SRC-015 | Built, untested (4 of 8 rows proven) |
| C-100 | Search states: guidance when empty, nothing found, failed | SRC-001 | Built, untested (0 of 1 rows proven) |
| C-101 | Search filters | SRC-006 | Built, untested (0 of 1 rows proven) |
| C-102 | Find within a library: songs, videos, artists, authors, by words | SRC-003, SRC-013 | Built, untested (0 of 2 rows proven) |
| C-103 | Find a channel by number or name; search upcoming programmes | SRC-002, SRC-016 | Built, untested (0 of 2 rows proven) |
| C-104 | Find lyrics online and other versions of lyrics | SRC-004, SRC-007 | Built, untested (0 of 2 rows proven) |

**Playback (video)**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-105 | Play a video full screen with controls that hide by themselves | VID-019, VID-021, VID-025, VID-026, VID-055, VID-056, VID-118, VID-119 | Built, untested (0 of 8 rows proven) |
| C-106 | Play, pause, step back and forward, seek bar with chapter marks and loaded part | VID-014, VID-054, VID-081, VID-082, VID-083, VID-084, VID-085 | Built, untested (0 of 7 rows proven) |
| C-107 | Resume where left off, start over, progress saved and marked watched | VID-072, VID-073, VID-074, VID-100, VID-128 | Built, untested (0 of 5 rows proven) |
| C-108 | Sound and subtitle track choice, ordered by language and recent use, matched on load | VID-009, VID-010, VID-011, VID-016, VID-107, VID-108, VID-109, VID-115, VID-116 | Built, untested (0 of 9 rows proven) |
| C-109 | Subtitle size and look | VID-110, VID-111 | Built, untested (0 of 2 rows proven) |
| C-110 | Playback speed up to the server's maximum | VID-060, VID-061, VID-062, VID-063, VID-099 | Partly (0 of 5 rows proven) |
| C-111 | Quality: Auto, Original or a size; automatic drop when the server can't keep up | VID-012, VID-067, VID-068, VID-069, VID-070, VID-102, VID-120 | Built, untested (0 of 7 rows proven) |
| C-112 | Streaming mode per device | VID-104, VID-105, VID-106 | Built, untested (0 of 3 rows proven) |
| C-113 | Picture fit, fill and zoom; viewing settings per title or for everything | VID-049, VID-050, VID-121, VID-122, VID-123, VID-124 | Built, untested (0 of 6 rows proven) |
| C-114 | 3D films: shown as 2D, side by side, over-under or red and cyan | VID-006, VID-007, VID-008 | Built, untested (0 of 3 rows proven) |
| C-115 | Scenes and chapters panel with pictures | VID-015, VID-076, VID-077, VID-078, VID-079 | Built, untested (0 of 5 rows proven) |
| C-116 | Skip intros, recaps, adverts, credits and marked parts, by button or by itself, set per kind | VID-088, VID-089, VID-090, VID-091, VID-092, VID-093, VID-094, VID-095, VID-096 | Done (9 of 9 rows proven) |
| C-117 | Content filters over a title: mute or skip marked scenes | VID-001 | Done (1 of 1 rows proven) |
| C-118 | Next episode and watch next: card, countdown, recommendation when nothing follows | VID-039, VID-040, VID-041, VID-042, VID-043, VID-065, VID-126, VID-129 | Built, untested (0 of 8 rows proven) |
| C-119 | How this is playing: source, picture, sound, direct play or conversion | VID-002, VID-003, VID-004, VID-029 | Built, untested (1 of 4 rows proven) |
| C-120 | Mini player: keep watching in a corner while browsing | VID-036, VID-037, VID-038 | Built, untested (0 of 3 rows proven) |
| C-121 | More menu, keyboard shortcuts and their sheet, controller and remote keys | VID-005, VID-020, VID-028, VID-033, VID-034, VID-035, VID-071 | Built, untested (0 of 7 rows proven) |
| C-122 | Touch: tap, double-tap, gestures, the on-screen remote | VID-017, VID-024, VID-044, VID-048, VID-113, VID-114 | Built, untested (1 of 6 rows proven) |
| C-123 | Volume and mute | VID-125 | Built, untested (0 of 1 rows proven) |
| C-124 | Failure and recovery: retry by itself, clear messages, Try again, stalls, pace notice | VID-013, VID-018, VID-045, VID-057, VID-059, VID-064, VID-103 | Built, untested (0 of 7 rows proven) |
| C-125 | Screen stays awake, system bars hide, rotation and pointer while playing | VID-031, VID-032, VID-047, VID-066, VID-075 | Built, untested (0 of 5 rows proven) |
| C-126 | Picture in picture, background playback, pausing on leaving or on a call | VID-027, VID-030, VID-046, VID-051, VID-052, VID-053, VID-058 | Built, untested (0 of 7 rows proven) |
| C-127 | System Now Playing info and media keys | VID-112 | Built, untested (0 of 1 rows proven) |
| C-128 | The display matches the film: frame rate and HDR | VID-117 | Built, untested (0 of 1 rows proven) |
| C-129 | Stopped by screen time | VID-080, VID-101 | Built, untested (0 of 2 rows proven) |
| C-130 | Watch party in the player | VID-127, VID-130 | Built, untested (0 of 2 rows proven) |
| C-131 | Disc feature and bonus-feature choice | VID-022 | Built, untested (0 of 1 rows proven) |
| C-132 | The server's own web player page | VID-086, VID-087 | Built, untested (0 of 2 rows proven) |
| C-133 | Sound shaping on the media side: levelling, equaliser, effects | VID-023, VID-097, VID-098 | Partly (0 of 3 rows proven) |

**Playback (audio and music)**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-134 | Now Playing: bar, full screen, background picture, show modes | AUD-008, AUD-020, AUD-042, AUD-049, AUD-050, AUD-063 | Built, untested (0 of 6 rows proven) |
| C-135 | Background audio with lock-screen and system media controls | AUD-004, AUD-007, AUD-046 | Built, untested (0 of 3 rows proven) |
| C-136 | Queue: view, reorder, remove, clear, shuffle, repeat, previous-track rule | AUD-055, AUD-056, AUD-057, AUD-058, AUD-059, AUD-064 | Built, untested (1 of 6 rows proven) |
| C-137 | Music playback speed | AUD-043, AUD-044, AUD-045, AUD-053 | Built, untested (0 of 4 rows proven) |
| C-138 | Audiobooks and podcasts: chapters, kept place, resume or start over | AUD-005, AUD-006, AUD-012, AUD-061, AUD-062 | Built, untested (0 of 5 rows proven) |
| C-139 | Converted audio when a track can't play directly | AUD-013 | Built, untested (0 of 1 rows proven) |
| C-140 | Sound visualizer, effects and calm mode | AUD-071, AUD-072, AUD-076, AUD-077, AUD-078 | Partly (0 of 5 rows proven) |
| C-141 | Sound settings: gapless, crossfade, equaliser, volume levelling, mono check | AUD-015, AUD-016, AUD-017, AUD-018, AUD-019, AUD-021, AUD-036, AUD-040, AUD-070, AUD-082, AUD-083 | Built, untested (0 of 11 rows proven) |
| C-142 | Lyrics: show, follow, timing, search, correct | AUD-037, AUD-038, AUD-039, AUD-069, AUD-075 | Built, untested (0 of 5 rows proven) |
| C-143 | Karaoke: voice and music separated, sliders, key and speed change, voice settings | AUD-023, AUD-024, AUD-025, AUD-026, AUD-027, AUD-028, AUD-029, AUD-030, AUD-079, AUD-080, AUD-081 | Built, untested (0 of 11 rows proven) |
| C-144 | Like songs; playlists and lists | AUD-031, AUD-032, AUD-033, AUD-034, AUD-054 | Built, untested (0 of 5 rows proven) |
| C-145 | Sleep timer | AUD-065, AUD-066, AUD-067, AUD-068 | Built, untested (0 of 4 rows proven) |
| C-146 | Station from a song; play all my music | AUD-051, AUD-073, AUD-074 | Built, untested (0 of 3 rows proven) |
| C-147 | Go to the artist, album or book from the player; artist information | AUD-002, AUD-022 | Built, untested (0 of 2 rows proven) |
| C-148 | Moving artwork (canvas) behind songs | AUD-001, AUD-011, AUD-041 | Built, untested (0 of 3 rows proven) |
| C-149 | Album booklet and text | AUD-009, AUD-010, AUD-060 | Built, untested (0 of 3 rows proven) |
| C-150 | Music videos | AUD-047, AUD-048 | Partly (0 of 2 rows proven) |
| C-151 | Cover browsing | AUD-014 | Built, untested (0 of 1 rows proven) |
| C-152 | Audio CD in the server's drive | AUD-003 | Built, untested (0 of 1 rows proven) |
| C-153 | Play music on another device | AUD-052 | Built, untested (0 of 1 rows proven) |
| C-154 | Listening report | AUD-035 | Built, untested (0 of 1 rows proven) |

**Live TV**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-155 | Programme guide: grid, hero for the highlighted programme, logos, look and themes | LTV-004, LTV-027, LTV-029, LTV-045, LTV-055, LTV-071, LTV-072, LTV-073 | Built, untested (0 of 8 rows proven) |
| C-156 | Move in the guide: paging, channels per page, half hours, days, keeping your place | LTV-010, LTV-011, LTV-028, LTV-031, LTV-032, LTV-033, LTV-036 | Partly (0 of 7 rows proven) |
| C-157 | Guide controls dock, actions and hold menu on a programme | LTV-012, LTV-023, LTV-025, LTV-037, LTV-049, LTV-054 | Partly (0 of 6 rows proven) |
| C-158 | Find a channel by name or number; filter and search the guide | LTV-005, LTV-019, LTV-020, LTV-021, LTV-022, LTV-035 | Built, untested (0 of 6 rows proven) |
| C-159 | Watch a channel: full screen, banner, last channel, tracks, leaving stops it | LTV-038, LTV-039, LTV-040, LTV-070, LTV-074, LTV-075, LTV-076 | Built, untested (0 of 7 rows proven) |
| C-160 | Live preview of the highlighted channel | LTV-001, LTV-034, LTV-042 | Built, untested (0 of 3 rows proven) |
| C-161 | Start over, catch-up and time-shift | LTV-007, LTV-068, LTV-069, LTV-077 | Built, untested (0 of 4 rows proven) |
| C-162 | Live quality and picture guards | LTV-041, LTV-043, LTV-044, LTV-053 | Built, untested (0 of 4 rows proven) |
| C-163 | Channel sets: choose, make, edit, share | LTV-002, LTV-008, LTV-009, LTV-013, LTV-015, LTV-024, LTV-050 | Partly (0 of 7 rows proven) |
| C-164 | Favourite channels | LTV-018 | Built, untested (0 of 1 rows proven) |
| C-165 | Programme details, reminders | LTV-003, LTV-051, LTV-056, LTV-057, LTV-066, LTV-067 | Partly (0 of 6 rows proven) |
| C-166 | Record a programme or a series; recordings list | LTV-058, LTV-059, LTV-060, LTV-061, LTV-062, LTV-063, LTV-064, LTV-065 | Partly (0 of 8 rows proven) |
| C-167 | Guide and channel problems: empty, gaps, failures with actions | LTV-006, LTV-016, LTV-017, LTV-026, LTV-030 | Built, untested (0 of 5 rows proven) |
| C-168 | Administrators and limits: channel lineup, tuner settings, per-profile Live TV | LTV-014, LTV-046, LTV-048, LTV-052 | Built, untested (0 of 4 rows proven) |
| C-169 | Live TV on a television without a web guide | LTV-047 | Built, untested (0 of 1 rows proven) |

**Photos**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-170 | Photo libraries and viewing with neighbours, on every device | PHO-002, PHO-003, PHO-004, PHO-005 | Partly (3 of 4 rows proven) |
| C-171 | Keep a photo or video on this device | PHO-001 | Partly (0 of 1 rows proven) |
| C-172 | Share links | PHO-006 | Not yet (0 of 1 rows proven) |

**Books and comics**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-173 | Read books and comics: reader, chapters, notes, page position, resume | BOK-001, BOK-005, BOK-006, BOK-007 | Partly (0 of 4 rows proven) |
| C-174 | Books and podcasts libraries, book ratings | BOK-002, BOK-003, BOK-004 | Not yet (0 of 3 rows proven) |

**Games**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-175 | Games library: shelves, per console, sorts, search, home shelves | GAM-003, GAM-017, GAM-018, GAM-032, GAM-033, GAM-034, GAM-036, GAM-037 | Built, untested (0 of 8 rows proven) |
| C-176 | Game page: details, background picture, actions, resume choice | GAM-011, GAM-015, GAM-023, GAM-024, GAM-049, GAM-052 | Partly (0 of 6 rows proven) |
| C-177 | Play a game in the app (console cores): preparation, loading, problems, in-game menu | GAM-020, GAM-025, GAM-026, GAM-038, GAM-040, GAM-046 | Partly (0 of 6 rows proven) |
| C-178 | Save slots and save moments | GAM-021, GAM-050, GAM-051 | Built, untested (0 of 3 rows proven) |
| C-179 | Play a game that runs on a PC: connection and picture modes, video stream, sound delay | GAM-012, GAM-030, GAM-035, GAM-042, GAM-043, GAM-044, GAM-045, GAM-047, GAM-054, GAM-055 | Built, untested (0 of 10 rows proven) |
| C-180 | Controllers: input, mapping profiles, settings, remote and keyboard mapping, held shortcuts | GAM-006, GAM-009, GAM-010, GAM-013, GAM-014, GAM-053, GAM-058 | Built, untested (0 of 7 rows proven) |
| C-181 | Controller extras: battery, lights, motion, rumble | GAM-001, GAM-002, GAM-004, GAM-005, GAM-007, GAM-008 | Partly (0 of 6 rows proven) |
| C-182 | Touch controls: layout, editing, on-screen pads | GAM-031, GAM-041, GAM-056, GAM-057 | Partly (0 of 4 rows proven) |
| C-183 | Multiplayer: invites, joining, ports and players, a device as a player seat | GAM-016, GAM-022, GAM-029, GAM-039, GAM-048 | Built, untested (0 of 5 rows proven) |
| C-184 | Game limits and settings | GAM-019, GAM-028 | Built, untested (0 of 2 rows proven) |
| C-185 | The server's game pages shown in the app | GAM-027, GAM-059 | Built, untested (0 of 2 rows proven) |

**Downloads and offline**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-186 | Keep titles on the device: the downloads page, messages, removal with the server | DLD-002, DLD-003, DLD-004, DLD-009 | Done (4 of 4 rows proven) |
| C-187 | Offline mode: the app starts and plays with no server | DLD-006, DLD-007, DLD-008 | Built, untested (2 of 3 rows proven) |
| C-188 | Save a file a page offers (a song, a document, a log) | DLD-005, DLD-010, DLD-011, DLD-012 | Partly (2 of 4 rows proven) |
| C-189 | What is kept is cleared on sign-out or a change of profile | DLD-001 | Built, untested (0 of 1 rows proven) |
| C-190 | Recent titles on the TV's own home screen | DLD-013 | Not yet (0 of 1 rows proven) |

**Remote and casting**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-191 | Play on another device: the list of devices, sending a title or queue, moving it here | RMT-001, RMT-002, RMT-018, RMT-019, RMT-020, RMT-021, RMT-040 | Built, untested (0 of 7 rows proven) |
| C-192 | Remote for another device: transport, seek, volume, speed, tracks, queue, direction pad | RMT-011, RMT-022, RMT-023, RMT-024, RMT-029, RMT-030, RMT-031, RMT-032, RMT-034, RMT-035, RMT-036, RMT-037, RMT-043 | Built, untested (0 of 13 rows proven) |
| C-193 | This device takes commands from others, reports its state, and can refuse | RMT-008, RMT-009, RMT-010, RMT-012, RMT-014, RMT-015, RMT-016, RMT-027, RMT-033, RMT-039, RMT-041 | Built, untested (0 of 11 rows proven) |
| C-194 | Remote keys and navigation on every kind of remote | RMT-004, RMT-005, RMT-026, RMT-042 | Built, untested (0 of 4 rows proven) |
| C-195 | Remote control settings, limits and failure messages | RMT-003, RMT-025, RMT-028, RMT-038 | Built, untested (0 of 4 rows proven) |
| C-196 | Casting to other makers' receivers | RMT-006, RMT-007 | Not yet (0 of 2 rows proven) |
| C-197 | Pair a TV from the phone | RMT-017 | Done (1 of 1 rows proven) |
| C-198 | Game streaming from a PC to this or another device | RMT-013 | Built, untested (0 of 1 rows proven) |

**Watch together**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-199 | Start a watch party from a title or the player | WTG-023, WTG-024, WTG-025, WTG-026, WTG-032, WTG-033 | Built, untested (0 of 6 rows proven) |
| C-200 | Join a party by code, from the list, or by invitation | WTG-001, WTG-004, WTG-005, WTG-006, WTG-007, WTG-013 | Built, untested (0 of 6 rows proven) |
| C-201 | Party room: code, members, invitations, host controls | WTG-002, WTG-003, WTG-014, WTG-015, WTG-020, WTG-030, WTG-031, WTG-034 | Built, untested (0 of 8 rows proven) |
| C-202 | Party queue | WTG-018, WTG-019 | Built, untested (0 of 2 rows proven) |
| C-203 | Players keep in step, and the party steers the player | WTG-011, WTG-016, WTG-017, WTG-021, WTG-022, WTG-027 | Built, untested (0 of 6 rows proven) |
| C-204 | Leave or end a party | WTG-008, WTG-009, WTG-010, WTG-012 | Built, untested (0 of 4 rows proven) |
| C-205 | Watch parties turned off | WTG-028, WTG-029 | Built, untested (0 of 2 rows proven) |

**Settings**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-206 | The settings menu: grouped lists, rows the app adds, You tab, TV-only rows | SET-009, SET-043, SET-044, SET-045, SET-046, SET-047, SET-048, SET-058 | Built, untested (0 of 8 rows proven) |
| C-207 | Appearance: looks, themes, automatic theme, personal colours, typefaces | SET-002, SET-003, SET-005, SET-027, SET-056, SET-060 | Built, untested (0 of 6 rows proven) |
| C-208 | Account: password, two-step sign-in, signed-in devices | SET-007, SET-049, SET-055, SET-059 | Built, untested (1 of 4 rows proven) |
| C-209 | Servers on this device and what is remembered per server and person | SET-033, SET-036, SET-037, SET-041 | Built, untested (2 of 4 rows proven) |
| C-210 | Server details, name and mark (administrators), server settings pages | SET-022, SET-023, SET-038, SET-039, SET-040 | Partly (0 of 5 rows proven) |
| C-211 | Playback settings: streaming choice, subtitle size, automatic skips, picture in picture, rotation | SET-004, SET-028, SET-030, SET-052, SET-053 | Built, untested (0 of 5 rows proven) |
| C-212 | Music and sound settings, karaoke defaults | SET-010, SET-021, SET-050, SET-051 | Built, untested (0 of 4 rows proven) |
| C-213 | Module settings and the modules' menu entries; layout settings | SET-011, SET-018, SET-019, SET-020, SET-042 | Built, untested (0 of 5 rows proven) |
| C-214 | Live TV and recording settings | SET-016, SET-029, SET-032 | Partly (0 of 3 rows proven) |
| C-215 | Notification choices | SET-024, SET-025, SET-026 | Built, untested (0 of 3 rows proven) |
| C-216 | Remote control and away-from-home settings | SET-006, SET-034, SET-035 | Built, untested (0 of 3 rows proven) |
| C-217 | Game settings | SET-008 | Built, untested (0 of 1 rows proven) |
| C-218 | Activity: the server's background tasks | SET-001 | Built, untested (0 of 1 rows proven) |
| C-219 | Licences, legal notices, version, this app's log, server logs | SET-012, SET-013, SET-014, SET-015, SET-017, SET-054, SET-057 | Partly (4 of 7 rows proven) |
| C-220 | Profiles and limits apply everywhere | SET-031 | Built, untested (0 of 1 rows proven) |

**Accessibility**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-221 | Screen reader: roles, names, values and announcements on every screen | A11-001, A11-015, A11-028, A11-029, A11-030, A11-031, A11-032, A11-038 | Built, untested (0 of 8 rows proven) |
| C-222 | Keys, remote and controller reach everything; focus memory, ring and Escape | A11-004, A11-005, A11-007, A11-010, A11-011, A11-016, A11-024, A11-025, A11-026, A11-037 | Built, untested (0 of 10 rows proven) |
| C-223 | Text size, large TV layout and touch-sized targets | A11-012, A11-023, A11-035, A11-036 | Built, untested (0 of 4 rows proven) |
| C-224 | Reduce motion and reduce transparency; modest devices | A11-017, A11-018, A11-019, A11-020, A11-021, A11-022 | Partly (0 of 6 rows proven) |
| C-225 | High contrast, forced colours and contrast checks | A11-002, A11-003, A11-006 | Built, untested (0 of 3 rows proven) |
| C-226 | The layout editor by keys, remote and spoken words | A11-008, A11-013, A11-014, A11-027 | Built, untested (0 of 4 rows proven) |
| C-227 | Subtitle size, caption style and player shortcuts sheet | A11-009, A11-033, A11-034 | Built, untested (0 of 3 rows proven) |

**Notifications**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-228 | Notifications list: read, clear, open what it is about | NTF-001, NTF-003, NTF-005, NTF-007, NTF-008, NTF-009, NTF-010, NTF-016 | Built, untested (0 of 8 rows proven) |
| C-229 | Choose what you are told about, per device | NTF-002, NTF-011 | Built, untested (0 of 2 rows proven) |
| C-230 | The system's own notifications: new server news, downloads | NTF-004, NTF-006 | Built, untested (0 of 2 rows proven) |
| C-231 | Programme reminders | NTF-012, NTF-013 | Built, untested (0 of 2 rows proven) |
| C-232 | Screen time warnings | NTF-014 | Built, untested (0 of 1 rows proven) |
| C-233 | Notices over the picture: skips with Undo, parties, news | NTF-015, NTF-017 | Built, untested (1 of 2 rows proven) |

**System integration**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-234 | TV home screen: channels, Watch Next and top shelf | SYS-001, SYS-002, SYS-039, SYS-040 | Partly (0 of 4 rows proven) |
| C-235 | Background sound, media session, system Now Playing and remote keys | SYS-003, SYS-004, SYS-012, SYS-023, SYS-036 | Built, untested (0 of 5 rows proven) |
| C-236 | Picture in picture | SYS-031 | Built, untested (0 of 1 rows proven) |
| C-237 | Links into the app, and opening links outside it | SYS-008, SYS-015, SYS-016, SYS-026, SYS-028, SYS-034, SYS-044 | Built, untested (0 of 7 rows proven) |
| C-238 | Clipboard, share, camera, permissions | SYS-005, SYS-006, SYS-030, SYS-033 | Built, untested (1 of 4 rows proven) |
| C-239 | Window: title bar, buttons, full screen, size remembered, single window, zoom | SYS-007, SYS-010, SYS-011, SYS-021, SYS-035, SYS-038, SYS-045, SYS-047 | Built, untested (0 of 8 rows proven) |
| C-240 | Menus: Mac menu bar, Help menu, TV menu, help and licences | SYS-013, SYS-020, SYS-025, SYS-041 | Built, untested (1 of 4 rows proven) |
| C-241 | TV mode on a computer | SYS-042 | Built, untested (0 of 1 rows proven) |
| C-242 | Open this on a phone or computer | SYS-027 | Built, untested (0 of 1 rows proven) |
| C-243 | Right-to-left and mixed text | SYS-032 | Built, untested (0 of 1 rows proven) |
| C-244 | Controllers with swapped buttons | SYS-024 | Built, untested (0 of 1 rows proven) |
| C-245 | Packages, installers and uninstallers for every system | SYS-009, SYS-017, SYS-022, SYS-046 | Partly (0 of 4 rows proven) |
| C-246 | Assistants, shortcuts and widgets | SYS-037 | Not yet (0 of 1 rows proven) |
| C-247 | Local network and shared storage; logo for light or dark | SYS-018, SYS-019 | Partly (0 of 2 rows proven) |
| C-248 | Away-from-home helper and reconnecting after sleep | SYS-014, SYS-043 | Built, untested (0 of 2 rows proven) |
| C-249 | Album booklet as a PDF | SYS-029 | Built, untested (0 of 1 rows proven) |

**Away from home**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-250 | Reach the server from away without opening a port | AWY-004, AWY-007, AWY-008, AWY-009, AWY-010, AWY-011, AWY-019 | Built, untested (0 of 7 rows proven) |
| C-251 | Invites: make, share, join with a code, a code for a TV | AWY-002, AWY-006, AWY-014, AWY-016 | Built, untested (0 of 4 rows proven) |
| C-252 | The connection stays alive: network changes, background, sleep, return home | AWY-001, AWY-005, AWY-012, AWY-023 | Built, untested (0 of 4 rows proven) |
| C-253 | Status of the away connection | AWY-003, AWY-013, AWY-018 | Built, untested (0 of 3 rows proven) |
| C-254 | Devices allowed from away: list and remove | AWY-021, AWY-022 | Built, untested (0 of 2 rows proven) |
| C-255 | Sign-in and the server remembered from away; lower quality | AWY-015, AWY-020, AWY-024 | Built, untested (0 of 3 rows proven) |
| C-256 | Notices for the away-from-home libraries | AWY-017 | Not yet (0 of 1 rows proven) |

**Diagnostics**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-257 | This app's log: view, copy, share, open the folder, send to the server | DGN-001, DGN-002, DGN-007, DGN-013, DGN-014, DGN-015, DGN-021, DGN-023 | Built, untested (4 of 8 rows proven) |
| C-258 | Connection check with a report to copy and share | DGN-004, DGN-005, DGN-006 | Done (3 of 3 rows proven) |
| C-259 | Crash handling and reports | DGN-008, DGN-009, DGN-010 | Partly (1 of 3 rows proven) |
| C-260 | Problems said clearly, with what to do and a retry | DGN-003, DGN-016, DGN-017, DGN-019 | Built, untested (0 of 4 rows proven) |
| C-261 | Errors reported to the server; server features check | DGN-012, DGN-020, DGN-022 | Built, untested (0 of 3 rows proven) |
| C-262 | Design gallery; reading and selecting text | DGN-011, DGN-018 | Partly (0 of 2 rows proven) |

**Other**

| Capability | What a person can do | Rows it merges | State |
|---|---|---|---|
| C-263 | Server pages inside the app, refreshed while open, redrawn per server and person | OTH-027, OTH-037, OTH-038, OTH-040, OTH-041, OTH-044 | Built, untested (0 of 6 rows proven) |
| C-264 | Pages with no screen of the app's own: said clearly, or opened elsewhere | OTH-004, OTH-008, OTH-009, OTH-026, OTH-033, OTH-049 | Built, untested (3 of 6 rows proven) |
| C-265 | Tabs keep their own place; phone bars, menu sheet, mini player above the bar | OTH-015, OTH-022, OTH-023, OTH-029, OTH-030, OTH-042 | Partly (1 of 6 rows proven) |
| C-266 | Activity: the server's background work, with pause, resume, cancel and history | OTH-001, OTH-002, OTH-003, OTH-028, OTH-046 | Built, untested (0 of 5 rows proven) |
| C-267 | Server unreachable, updating, or changed identity; error and empty states with actions | OTH-016, OTH-031, OTH-036, OTH-039 | Built, untested (1 of 4 rows proven) |
| C-268 | Up next, autoplay and continuing from another device | OTH-050, OTH-051 | Built, untested (1 of 2 rows proven) |
| C-269 | Help, About, version footer and legal text | OTH-017, OTH-018, OTH-019, OTH-021 | Built, untested (0 of 4 rows proven) |
| C-270 | Screen stays awake and the screen saver waits while playing | OTH-034, OTH-035, OTH-047 | Built, untested (0 of 3 rows proven) |
| C-271 | TV focus ring and lift; input-in-use indicator | OTH-007, OTH-020 | Built, untested (0 of 2 rows proven) |
| C-272 | Theme follows the system's light or dark | OTH-012 | Built, untested (0 of 1 rows proven) |
| C-273 | Notices at the top for remote and party events; links to them | OTH-025, OTH-048 | Partly (0 of 2 rows proven) |
| C-274 | Moving artwork on pages; sign-in backdrop | OTH-006, OTH-045 | Partly (0 of 2 rows proven) |
| C-275 | Privacy of what the app stores: no cloud backup, network rules | OTH-013, OTH-024 | Built, untested (0 of 2 rows proven) |
| C-276 | Copy text; alerts that close; shake on error | OTH-005, OTH-011, OTH-043 | Partly (0 of 3 rows proven) |
| C-277 | Recording start and finish margins | OTH-032 | Built, untested (0 of 1 rows proven) |
| C-278 | Debug touch preview | OTH-014 | Not yet (0 of 1 rows proven) |
| C-279 | The TV's own home screen shows the server's picks | OTH-010 | Built, untested (0 of 1 rows proven) |

<!-- /capabilities -->

## Rows

### Connect

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| CON-001 | Approve a sign-in from a phone or computer (QR code, code and PIN) | Shows a code (XXXX-XXXX style) with a QR code to scan and, for secure pairing, a PIN that changes every 30 s; "Get a new code"; waits for approval; messages for expired, denied, lost; can switch to the code entry screen or a password | Desktop | Desktop app | shared/connect/connect.js (pairScreen), shared/connect/qr.js, desktop/main.js (pairStart, pairPoll, pairPin) | Built, untested |
| CON-002 | Cached server logos kept per server and replaced when the server's logo version changes | Automatic cache | iPhone, iPad, Vision Pro | Apple app | apple/App/SignInKit.swift | Done: each server's logo is kept with that server and fetched again only when it changed (test: a_servers_logo_is_kept_and_asked_for_again_only_when_it_changed) |
| CON-003 | Certificate problem message | "That server's security certificate can't be trusted, so nothing was sent to it." Only certificate errors are shown this way; no override offered | Desktop | Desktop app | shared/connect/connect.js, desktop/main.js (certificate-error) | Built, untested |
| CON-004 | Check the server is the one remembered (identity) | Server proves its key with a fresh challenge; warns when another key answers at a known address; short fingerprint to compare by eye | all | Apple kit | WittyKit/Identity.swift | Done: the server proves its key with a fresh challenge, the key is remembered by server id, another key is warned about, and the short fingerprint is shown to compare; needs the server's identity call (test: a_new_server_with_a_fingerprint_asks_to_be_trusted_once; a_server_that_shows_another_key_is_not_signed_in_to_until_it_is_trusted_again; a_server_that_cannot_prove_its_key_is_refused) |
| CON-005 | Choose a remembered or found server | Click or Enter on the card; the card shows a spinner while asked; Escape stops the wait; a server that moved to a new address with the same ID is asked at its new address | Desktop | Desktop app | shared/connect/connect.js (choose), desktop/main.js (probe, openServer) | Built, untested |
| CON-006 | Choose a server and its address | Server in use can be switched; "Enter an address" when none is left | all | Apple kit | WittyKit/ServerBook.swift, WittyKit/PeerManager.swift | Built, untested |
| CON-007 | Choose or add a server, with a list of saved servers | Saved servers first (on by default, toggle); last-used server first; "Your servers" list; edit, remove one, remove old servers (stale-days choice), remove all | all | Apple app | App/ConnectViews.swift, App/ManageServersViews.swift, App/ConnectParts.swift | Built, untested |
| CON-008 | Connect away from home (private peer-to-peer link) | Reach server from away; "Home network" vs "Connect away from home" reach badges; stop connecting from away; "Private connection" / "Invite only" / "Encrypted" notes | iPhone, iPad, Apple TV, Mac, Vision Pro (away-from-home invite flow is iOS only, see Where) | Apple app | App/AwayModel.swift, App/AwayViews.swift, App/ConnectParts.swift | Built, untested |
| CON-009 | Connect away from home (server list) | Connect away from home option appears only when the connector is in the app; "Connect away" failure message with retry | all | Android app | ConnectAnywhere.kt, ConnectScreens.kt | Built, untested |
| CON-010 | Connect by scanning a QR code shown on a server | Camera permission request; permission-denied note; "not one of ours" message; camera failure message | Android phone, Android tablet | Android app | ConnectScreens.kt, QrScanner.kt | Built, untested |
| CON-011 | Connect from away (private connection) | Connection kept for use away from home (same network, direct, relay, offline, reconnecting); "Stop connecting from away" and "Connect from away again" | all | Android app | net/PeerRules.kt, p2p/PeerManager.kt, p2p/PeerLibrary.kt, net/PeerRoute.kt | Built, untested |
| CON-012 | Connect from away with a pasted invite link | "Paste an invite link" field and button; "not an invite" message; invite refused message | Android phone, Android tablet | Android app | AwayScreens.kt, App.kt | Built, untested |
| CON-013 | Connect from away: TV shows a code to type on a phone | Code shown on the TV; expiry message; signed-in phone types the code | Android TV | Android app | AwayScreens.kt, App.kt | Built, untested |
| CON-014 | Connect page on a plain web browser (no app bridge) | Only checks the address and remembers servers in browser storage; no discovery, no codes, no away connection; used by the shared page on web TVs | Other (smart TV web page) | Desktop app | shared/connect/connect.js (webBridge) | Built, untested |
| CON-015 | Connect with a code typed on the device | Six-digit code boxes with blinking caret; on-screen code pad with delete key (used on remote-style input); code errors: wrong format, no server found, not here, code used already, liar/mismatch | all | Android app | ConnectScreens.kt, SignInKit.kt, CodePad.kt, App.kt | Built, untested |
| CON-016 | Connecting progress screen | Elapsed time; step states; Try again, Back, Cancel (cancel stops and leaves the connection) | all | Android app | ConnectingScreen.kt | Built, untested |
| CON-017 | Connecting progress screen with steps | Steps: looking for a way, reaching server, signing in and so on; slow hint after a while; failed step named with reason; Copy details | all | Apple kit | WittyKit/ConnectSteps.swift | Built, untested |
| CON-018 | Connecting screen with step list | Four steps (Code or link read, Server found, Encrypted connection made, Signed in) each ticked, in progress, skipped or failed; one line on what is being done; elapsed clock "0:07 so far"; hint after 10 s that it can take up to a minute the first time away; Cancel | Desktop | Desktop app | shared/connect/connect.js (connectingScreen), desktop/main.js (joinProgress, cancelJoining), shared/data/connect-steps.json | Built, untested |
| CON-019 | Connecting state screen | Animated connecting indicator with status messages | all | Apple app | App/ConnectingView.swift | Built, untested |
| CON-020 | Connection check screen | Step list (read, found, secure, sign-in) with done/now/failed/skipped states; failure reason per step; Try again; Copy details; Share details (share sheet); expandable details; Other server | all (Share: phone and tablet; TV gets one row that opens the full log) | Android app | ConnectCheckScreen.kt, ConnectingScreen.kt | Built, untested |
| CON-021 | Connection check screen after a failed connection from away | Each step ticked or crossed; one plain sentence on what failed and the next thing to try; Try again; Copy details; Share log (saves a text file to Documents, not on TV); Choose a server; Technical details (open by default on TV) with a note that no keys or tokens are included | Desktop | Desktop app | shared/connect/connect.js (checkScreen), desktop/main.js (checkFailed, connect-check-save), shared/data/connect-steps.json | Built, untested |
| CON-022 | Connection check with report | Steps: reach server, identity, sign-in; shows failed step and next step; text report can be copied | all | Android app | net/ConnectSteps.kt | Done: Connection check from reaching the server to live updates, failed step and next step shown, report copied (test: the_connection_check_follows_every_step_to_the_server_and_its_report_is_copied_without_a_key; a_server_that_is_away_stops_the_check_at_reaching_it_and_says_what_to_try) |
| CON-023 | Create an invite link for another device | Invite valid once, time-limited (default 15 min); shows invite link; "Show a QR code"; "Share the invite"; "Create an invite link" | iPhone, iPad (iOS-only QR/share block), Mac, Vision Pro | Apple app | App/AwayViews.swift, App/AwayModel.swift | Built, untested |
| CON-024 | Edit and remove saved servers | Edit servers / Done toggle; swipe to remove (phone and tablet); Remove button on each card (TV); Remove old servers by staleness (stale-days choices); Remove all servers (destructive, with confirmation); Undo after a removal | all | Android app | ConnectScreens.kt, ServerScreens.kt | Built, untested |
| CON-025 | Enter a code (at home) | Asks servers on this network for a code shown under "Connect a device"; waits while servers are found; separate from away connection | all | Android app | AwayScreens.kt | Built, untested |
| CON-026 | Enter a code from a server (at home) | Eight-character code from the server's Connect a device; typed with or without dashes/spaces, O read as 0, I and L as 1; asks every found and remembered server; errors: format, not found, none to ask, refused, used, liar | Desktop | Desktop app | shared/connect/connect.js (codeEntryScreen, sendCode), desktop/code.js, desktop/main.js (enterCode) | Built, untested |
| CON-027 | Enter a connection code shown on the server's web page | Four-four code without I, L, O or U; typed or read from a QR code; tries each known server in turn; wrong-code and restarted-server messages | all | Apple kit | WittyKit/WebJoin.swift, WittyKit/Scrypt.swift | Built, untested |
| CON-028 | Enter a server address | One field, Connect button; accepts an IP, a name, or http(s) URL; default port 9797 added when none given; plain http only for private-network addresses; errors for empty, not a web address, credentials in address, public http, unreachable, not a server | Desktop | Desktop app | shared/connect/connect.js (addressScreen, submit), shared/connect/address.js | Built, untested |
| CON-029 | Enter a server address by hand | Address field with hint; Connect button; checks for scheme (http/https), public plain http refused, default ports; errors for empty, bad scheme, credentials in address, not a server, not set up, server too old, app too old, certificate problem, unreachable | all | Android app | ConnectScreens.kt, App.kt | Built, untested |
| CON-030 | Find servers on the local network | Bonjour browse; list keeps rows in place while new servers arrive; oldest dropped past a limit; a saved server is looked up by its ID; message to open Settings when local network access is denied | all | Apple kit | WittyKit/Discovery.swift, WittyKit/ServerFinder.swift | Built, untested |
| CON-031 | Find servers on the local network and list them | Found on your network list; searching state; "search not supported" note; "nothing found" note after a long search | all | Android app | ConnectScreens.kt | Built, untested |
| CON-032 | Find servers on the local network automatically | Found by mDNS (_wittymedia._tcp) and a UDP question to port 9797, asked every 5 s; a server drops off after 20 s without an answer; at most 32 kept; list sorted by name. Runs only while the connect screen is open | Desktop | Desktop app | desktop/discover.js, desktop/main.js (discover-start), shared/connect/connect.js | Built, untested |
| CON-033 | Find servers on the network | Discovery on local network; list is sorted by ranking | all | Android app | net/Discovery.kt, net/ServerFinder.kt, net/DiscRanking.kt | Built, untested |
| CON-034 | Forget a server | Removes server, its sign-in and its saved choices; confirmation | all | Android app | data/ForgetServer.kt | Built, untested |
| CON-035 | Forget a server | Confirm forget; removes its sign-in and downloads from device; undo ("Removed … Undo") | all | Apple app | App/ForgetServerModel.swift, App/ManageServersViews.swift | Built, untested |
| CON-036 | Found-server cards | Card shows the host, "Found on your network" with a Wi-Fi icon; a found server that is also remembered is listed once, under saved servers; "Looking for servers" status, then "No servers found" after 6 s | Desktop | Desktop app | shared/connect/connect.js (serverCard, renderFound) | Built, untested |
| CON-037 | Identity check and fingerprint | Server must prove its identity key; fingerprint shown on sign-in and code screens; "This isn't the server you used before" with Back or "This is my server, trust it"; for a reinstalled server, "Remove the old server" | Desktop | Desktop app | shared/connect/connect.js (identityScreen, fingerprintOf), desktop/identity.js, desktop/main.js (admitted) | Built, untested |
| CON-038 | Join another server with a link or code | "Join with a link or code"; "Join another server"; "Join from away"; paste invite link; "Scan a QR code" (camera); "Show a code on this device instead"; "Join with a code" | iPhone, iPad (camera scan iOS-only), Mac, Vision Pro | Apple app | App/ConnectViews.swift, App/EnterCode.swift, App/AwayViews.swift | Built, untested |
| CON-039 | Keyboard and remote navigation on the connect screen | Arrow keys move focus to the nearest control; Enter activates; Escape or GoBack goes back; Delete on a server card removes it; F6 moves between title bar and page | Desktop, Desktop (TV mode) | Desktop app | shared/connect/connect.js (moveFocus, keydown), desktop/titlebar/titlebar.js | Built, untested |
| CON-040 | Loading, connect, code, server-mismatch and sign-in stages shown before the app opens | Stages: starting, connect (with message), code entry (from sign-in or not), server mismatch, sign-in by a chosen way | all | Apple app | apple/App/WittyMediaApp.swift | Done: reaching, trust, code and sign-in stages before the app opens (test: a_server_that_is_only_starting_says_so_and_asks_again_by_itself; a_new_server_with_a_fingerprint_asks_to_be_trusted_once; a_sign_in_that_wants_a_code_asks_for_it_and_lets_them_try_again) |
| CON-041 | Lost contact with a remembered server | Stays on the list, asks again every 5 s for the first minute then every 15 s, and opens the server by itself once it answers; a "Lost contact" message otherwise | Desktop | Desktop app | shared/connect/connect.js (watchLost), desktop/main.js (lostQuery) | Built, untested |
| CON-042 | Manage servers page | Back; Remove old servers; Remove all servers; Saved-first toggle; per-server remove with confirmation | all | Android app | ServerScreens.kt | Built, untested |
| CON-043 | Offline / no-network message | "This device isn't connected to a network."; retry | all | Apple app | App/AppModel.swift | Built, untested |
| CON-044 | Open logs folder from the connect screen | Footer button "Open logs folder" | Desktop | Desktop app | shared/connect/connect.js (openLogs), desktop/main.js (openLogs) | Built, untested |
| CON-045 | Paste an invite link (away from home) | wittymedia://p2p/ invite link; optional home address and code inside it; shows the connecting screen; errors for not an invite, refused, invite expired, used, invite off | Desktop | Desktop app | shared/connect/connect.js (joinLink), desktop/p2p.js (parseInvite), desktop/main.js (joinByInvite) | Built, untested |
| CON-046 | Recent servers list | Saved servers first (setting toggle, "Saved servers first" hint); "Last used" tag; "Private connection" chip for servers reached from away; stale-server marker; "Found on your network" cards | all | Android app | ConnectScreens.kt, SignInKit.kt, ConnectAnywhere.kt | Built, untested |
| CON-047 | Refuse plain-http sign-in outside local network | Only local addresses take plain http; names that resolve to the internet are stopped before a sign-in is sent | all | Apple kit | WittyKit/Address.swift, WittyKit/Identity.swift | Built, untested |
| CON-048 | Remember servers used before ("Used before") | Newest first; one entry per server whatever its address; cap on how many are kept; "Not reached lately" marker; remove servers not reached for N days; remove all | all | Apple kit | WittyKit/ServerBook.swift | Done: newest first, one entry per server, at most 8, Not reached lately, remove those not reached for a time, remove all (test: the_newest_is_first_and_one_server_is_one_entry_wherever_it_is; the_list_has_a_limit_and_the_oldest_gives_way; long_unreached_servers_are_marked_and_can_be_removed_but_not_on_a_guess) |
| CON-049 | Remembered servers list | Up to 8 recent; "Not reached lately" after 90 days; "Show saved servers first" toggle; remove servers not reached for 30 days, 90 days, 6 months, 1 year | all | Android app | data/ServerRules.kt, data/SessionStore.kt, data/ForgetServer.kt | Built, untested |
| CON-050 | Remembered servers list ("Your servers") | Up to 8, most recent first; card shows logo or letter avatar on a colour picked from the name, name or host, and when last reached; pills: In use, Last used, Not reached lately (90+ days), Private connection (away-only); "Reached today / yesterday / N days ago / Not reached since this app was updated" | Desktop | Desktop app | shared/connect/connect.js, desktop/state.js, desktop/servers.js | Built, untested |
| CON-051 | Remove a server from this device | Removes its settings, logo, cookies, kept sign-in and away-route; asks the server to drop this device | all | Apple kit | WittyKit/ForgetServer.swift | Built, untested |
| CON-052 | Remove all servers | One button with confirmation listing every server name; warns about signing out of the one in use | Desktop | Desktop app | shared/connect/connect.js (removeAllScreen) | Built, untested |
| CON-053 | Remove one remembered server | Bin button on each row; Delete or Backspace on the focused card; right-click "Remove this server" (native menu on desktop). Asks first only if it is the server in use ("You're using this server now, so you'll be signed out of it here.") | Desktop | Desktop app | shared/connect/connect.js (recentRow, removeOne), desktop/main.js (server-menu, forgetServers) | Built, untested |
| CON-054 | Remove servers not reached for a while | Choices: 30 days, 90 days, 6 months, 1 year; shows which servers, then Remove; servers whose last-reached time is unknown are never picked | Desktop | Desktop app | shared/connect/connect.js (removeOldScreen), desktop/servers.js (STALE_CHOICES) | Built, untested |
| CON-055 | Scan QR code to join or sign in | Camera scan; if camera fails, paste link or type code instead | iPhone, iPad | Apple app | App/ConnectViews.swift, App/PairApprove.swift, App/ConnectCheckView.swift | Built, untested |
| CON-056 | Server brand badge with the server's mark or initials | Mark image, or characters from the name (one or two letters) | iPhone, iPad, Vision Pro, Mac, Apple TV | Apple app | apple/App/SignInKit.swift | Built, untested |
| CON-057 | Server brand shown on connect and sign-in: the server's logo, or its themed wordmark (coloured parts, gradients, or a fallback mark) | Logo image; themed coloured wordmark parts; app's own name on the app's own pages | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| CON-058 | Server choice on TV | Remote-friendly picker with focus memory; "Manage servers" row | Android TV | Android app | ConnectScreens.kt, ServerScreens.kt | Built, untested |
| CON-059 | Server identity warning (key changed) | Warning with fingerprint; "Trust this server" (keeps new key); "Remove old one" (removes the saved copy); Back | all | Android app | ConnectScreens.kt, App.kt | Done: changed-key warning with fingerprint, trust, don't connect and remove (test: a_server_that_shows_another_key_is_not_signed_in_to_until_it_is_trusted_again; a_changed_server_can_be_removed_from_the_device) |
| CON-060 | Server just updated waiting screen | Waits on own page, rechecks every few seconds, continues by itself; link to finish in browser | all | Apple kit | WittyKit/PostUpdate.swift | Built, untested |
| CON-061 | Server just updated, waiting for an admin | Screen "{name} was just updated" rechecks every 15 s and opens the server by itself when ready; Check again (TV); Finish setup on a computer (desktop opens the setup page in the server view; elsewhere the address and QR code are shown); Choose another server | Desktop | Desktop app | shared/connect/connect.js (updatedScreen), desktop/main.js (finishSetup) | Built, untested |
| CON-062 | Server list cards: saved servers with their logo, name and address; found-on-network servers shown by address; "Away from home" peer servers; "Last used" marker and "stale" age marker; spinner while connecting | Markers: Last used (accent), stale (old), found on network; TV shows address and time on one line | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| CON-063 | Server logo and name colouring | Server name shown in its own colour; logo cached per server | all | Android app | data/LogoCache.kt, net/BrandName.kt, net/BrandEditor.kt | Built, untested |
| CON-064 | Server logo on the card | Fetched by the app once the server proves its identity, kept with the server until its logo version changes; PNG, JPEG, WebP, GIF or SVG, up to 256 KB | Desktop | Desktop app | desktop/main.js (logoOf), desktop/guards.js (logoType) | Built, untested |
| CON-065 | Server not set up yet screen | Shows setup address without scheme; QR/link to finish in a browser | all | Apple kit | WittyKit/AppearanceLook.swift (SetupRequired), WittyKit/WittyClient.swift | Done: a setup-needed screen with the address and a QR code of it (test: a_server_that_has_no_account_yet_says_to_set_it_up_and_shows_a_code_for_it) |
| CON-066 | Server or app too old notices | App told to update when below server's minimum; server told to update when app is too old | all | Apple kit | WittyKit/Version.swift, WittyKit/WittyClient.swift | Done: the app is told it is too old, or the server is (test: a_server_too_old_and_an_app_too_old_each_say_so) |
| CON-067 | Server reachability and connection check screen | Reach states: "No way to the server", "Reaching the server at home", "From away, peer to peer"; retry; "Go back" | all | Apple app | App/ConnectCheckView.swift, App/ConnectingView.swift, App/AwayModel.swift | Built, untested |
| CON-068 | Server too old or app too old | Messages "That server is too old for this app" and "This server needs a newer version of this app", with the connect screen kept | Desktop | Desktop app | shared/connect/connect.js (ERRORS), desktop/guards.js (compatibility) | Done: each case has its own words and the connect screens stay (test: a_server_too_old_and_an_app_too_old_each_say_so) |
| CON-069 | Server updated, admin must finish setup | Full-screen waiting page; checks again every 15 seconds and moves on when setup is done; Check again (TV, focused first); Choose another server; QR code for finishing setup on a computer | all | Android app | PostUpdateScreen.kt | Built, untested |
| CON-070 | Setup needed screen | Retry; Back; QR code with the server address for finishing setup in a browser | all | Android app | ConnectScreens.kt | Built, untested |
| CON-071 | Show saved servers first (device setting) | On by default, off to list found servers above saved ones; kept per device in the browser storage of the connect page | Desktop | Desktop app | shared/connect/connect.js (savedFirstSwitch), shared/data/strings.en.json | Done: a button on the list, on by default, kept in the device's settings (test: saved_servers_can_go_below_the_found_ones_and_that_is_kept_on_the_device) |
| CON-072 | Sign in with a code shown on the connect screen | On TV: on-screen number pad (1-9, 0, erase), six-digit entry, shakes on a wrong code and empties; desktop: code field; "Use a password instead" | Desktop (TV mode and desktop) | Desktop app | shared/connect/connect.js (codeScreen, codeInput) | Built, untested |
| CON-073 | Sign in with a six-digit code from a TV or the server | Typing six digits signs in at once; on desktop one text field with Connect; "Sign in with a password instead" opens the server's own page; "Show a code on this screen instead" | Desktop | Desktop app | shared/connect/connect.js (signInScreen), desktop/main.js (redeem) | Built, untested |
| CON-074 | Trust a new or changed server | "Trust this server" / "This server is my server, trust it"; "This isn't the server you used before" warning; "Only continue if you reinstalled or restored this server yourself." | all | Apple app | App/ConnectViews.swift, App/AppModel.swift | Built, untested |
| CON-075 | Type a server address to connect | Scheme optional (defaults to http for a private address, https otherwise); default port 9797; IPv6 with brackets; refuses spaces, credentials, javascript/file/data/mailto schemes; plain http refused for public hosts; a plain-http redirect to https on the same host is followed | all | Apple kit | WittyKit/Address.swift | Built, untested |
| CON-076 | Undo after removing servers | Toast "{name} is back." with Undo, for 8 seconds; after that the removal is final, and the server is told the sign-in is over (signed out, device taken off the server's list) | Desktop | Desktop app | desktop/main.js (undoForget, finishForgetting), desktop/servers.js | Built, untested |

### Sign-in

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| SGN-001 | Administrator sign-in needs password again | Admin invites and admin codes ask for the password again; "Use the parents' PIN instead" / "Use a parent's password instead" in parental flow | all | Apple app | App/PairApprove.swift, App/AwayViews.swift, App/Household.swift | Partly: approving can ask for the password again (test: a_device_can_be_refused_and_the_password_may_be_asked_for_first); the password, and a code where the account has them, is asked on the spot when letting a device in (built, untested); missing: parents' PIN or a parent's password as the other way, which the server has no call for |
| SGN-002 | Approve a TV sign-in on a phone | Password entry (with two-step code if on); scan the TV's QR or type code instead; choose which profile to sign in as; Approve or Deny; invite hint; Sign in another TV | Android phone, Android tablet | Android app | PairV2Screens.kt | Built, untested |
| SGN-003 | Approve another device's sign-in from a phone | Type the code shown on the device, scan its QR code, or open the approval web address; pick profile to sign in as | iPhone, iPad, Mac (inferred: approval UI in app) | Apple kit | WittyKit/Pairing.swift | Built, untested |
| SGN-004 | Enter a 6-digit sign-in code using a number pad or boxed digits (paste, auto-complete from one-time code) | Digits only; submits on 6th digit; shows checking state and wrong-try count | all (Apple TV: on-screen number pad) | Apple app | apple/App/SettingsKit.swift | Partly: a pad and boxes that take pasted text and send when full (test: a_code_can_be_typed_on_the_number_pad_with_erase; only_what_a_code_can_have_goes_in_and_only_as_much_as_there_are_boxes); missing: the code is ten letters and digits; one-time-code auto-fill and a wrong-try count |
| SGN-005 | Enter a sign-in code that came with an invite | Code entry; error for refused code; "A code signed this device in" | all | Apple app | App/EnterCode.swift | Built, untested |
| SGN-006 | Enter an 8-letter code (sign in on Apple TV, letters shown in two groups of four) | Uppercase ASCII letters only; submits at 8 | all | Apple app | apple/App/SettingsKit.swift | Partly: ten letters and digits without look-alikes, upper-cased, sent when full (test: only_what_a_code_can_have_goes_in_and_only_as_much_as_there_are_boxes); missing: the eight-letter two-group form |
| SGN-007 | First-run look and theme choice | "Choose a look" (every look drawn as it is on this device) then "Choose a theme" (preview of chosen look in each theme); administrator-required look or theme is locked and skips the page | all | Android app | LookScreens.kt | Done: every look drawn, then the picked look in every theme, from the server's preview; what is required is kept to (test: somebody_new_picks_a_look_and_a_theme_from_drawings_of_them_once) |
| SGN-008 | Get a TV sign-in invite from a phone | Get code button; code valid for a number of minutes; adults only | Android phone, Android tablet | Android app | PairV2Screens.kt | Built, untested |
| SGN-009 | Keep sign-in in the keychain | Keychain status messages for locked or unsigned app; asks for sign-in again if it cannot be kept | all | Apple kit | WittyKit/KeychainWords.swift | Built, untested |
| SGN-010 | Keychain storage of sign-in | "This device only" storage; key for connecting from away | all (macOS uses a separate keychain path) | Apple app | App/Keychain.swift | Built, untested |
| SGN-011 | Multiple accounts on one server | Other account button; switch profile without signing out (Who's watching) | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Done: the frame's profile button lists the profiles and moves this device to another without signing out, with password or parents' PIN where asked; the current one is marked (test: the_profile_button_of_the_frame_moves_this_device_to_another_profile; leaving_a_profile_that_takes_the_parents_pin_asks_for_it_and_a_wrong_one_asks_again) |
| SGN-012 | On-screen number pad for typing a code with the remote | Digits 0–9, delete key; focus-driven on Apple TV | Apple TV | Apple app | apple/App/SignInKit.swift | Built, untested |
| SGN-013 | Re-sign-in prompt | "Sign in again" on expired session; "Sign in again to use remote control" | all | Android app | net/Api.kt, player/RemoteController.kt | Built, untested |
| SGN-014 | Set up two-step sign-in | Shows secret in groups of four; otpauth link; recovery codes shown once; turn off | all | Apple kit | WittyKit/Account.swift, WittyKit/WittyClient.swift | Built, untested |
| SGN-015 | Show a QR code to sign in from another device, with caption | QR size 180 pt phone, 280 pt Apple TV | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| SGN-016 | Sign in a device with a QR code and PIN from another signed-in device | PIN changes every 30 seconds; six digits to approve; five wrong PINs end it; Deny; administrators also give password and code; expired/locked messages | all | Apple kit | WittyKit/Pairing.swift | Built, untested |
| SGN-017 | Sign in a TV with a code from a phone | Phone scans the code on TV screen (QR); or type the six-digit code from the TV; authenticator-code entry; "Not this TV" cancel; code expires (minutes shown) | iPhone, iPad (camera scan iOS-only), Mac, Vision Pro | Apple app | App/PairApprove.swift, App/PairDevice.swift | Built, untested |
| SGN-018 | Sign in from away via a one-time invite (remote access) | Invite link valid for whole minutes; or six digits for a device to type | all | Apple kit | WittyKit/Pairing.swift, WittyKit/PeerConnect.swift | Built, untested |
| SGN-019 | Sign in on a TV by approving from a phone (QR and changing PIN) | QR code or typed code; six-digit PIN that changes with a countdown (spoken for screen readers); "Scan with camera" or "Type instead"; wrong-PIN and locked/expired/denied outcomes; wait after too many tries | all | Android app | PairV2Screens.kt | Built, untested |
| SGN-020 | Sign in on the server's own page | Username and password, two-step code from an authenticator app, recovery code, show or hide password, forgotten password; the app loads the server's page and the server handles all of it | Desktop | Desktop app | shared/data/strings.en.json (signInTitle, twoFactorTitle, recoveryTitle), desktop/main.js (showServer) | Built, untested |
| SGN-021 | Sign in on the TV with a PIN shown on the TV | PIN shown on TV screen; "Sign in with your phone" | Apple TV, iPhone | Apple app | App/PairDevice.swift | Built, untested |
| SGN-022 | Sign in with a code shown on the server | "Show code instead" and "Use password" choices on the code screen; typed code | all | Android app | ConnectScreens.kt | Built, untested |
| SGN-023 | Sign in with a code shown on the server screen | "Show a code on this device instead" (shownCode way); "The code is typed on the device" | all | Apple app | App/AppModel.swift, App/ConnectViews.swift | Built, untested |
| SGN-024 | Sign in with a QR code and PIN | Code shown on TV to scan with phone camera (camera asked for at that moment only); typed code also works; PIN that changes | all | Android app | net/PairV2.kt, AndroidManifest.xml (CAMERA permission) | Built, untested |
| SGN-025 | Sign in with the older code (ten minutes, no PIN) | Code shown for ten minutes; used when the server only offers the code method | all | Apple kit | WittyKit/Pairing.swift | Built, untested |
| SGN-026 | Sign in with username and password | Usual sign-in; "Use a password" way; signed-out state | all | Apple app | App/AppModel.swift, App/ConnectViews.swift | Done: the name and password form, and a signed-out state (test: someone_signs_in_and_plays_a_film; a_kept_sign_in_the_server_ended_is_forgotten) |
| SGN-027 | Sign in with username and password | Password and username; wrong-password message keeps device as it was | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/Household.swift | Done: a wrong password is said and nothing is kept (test: a_wrong_password_says_so_and_keeps_nothing) |
| SGN-028 | Sign out of this device | Sign out of a profile; sign-in ends; kids profile needs parents' PIN to leave | all | Apple kit | WittyKit/Household.swift | Done: Sign out unless the account is kept on its device; a kept kids profile is left by switching with the parents' PIN; a refused sign-out is told the same way (test: the_sign_in_is_kept_between_starts; a_profile_kept_on_its_device_offers_switching_and_no_signing_out; a_profile_that_is_not_kept_on_its_device_can_sign_out_from_the_profiles; the_server_refusing_a_sign_out_that_the_limits_allowed_is_told_as_switching) |
| SGN-029 | Sign-in code boxes that shake on a wrong code; split code shown as two groups (for an 8-letter code, as on TV) | 6-digit (phone) or 8-letter with dash after four; box size changes on Apple TV | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| SGN-030 | Sign-in kept by the system, one per server | Session cookie set HttpOnly, sealed by the system keychain where available, kept 90 days; on Plasma Bigscreen TV kept in the app folder (no keyring); two servers on one machine swap which sign-in the shared cookie holds | Desktop | Desktop app | desktop/signins.js, desktop/p2p.js (loadKey, saveKey), desktop/main.js (keepSignIn, SESSION_DAYS), desktop/tv.js (switches) | Built, untested |
| SGN-031 | Sign-in kept on device | Sign-in stored encrypted on device (keystore); cleared on forget | all | Android app | data/SessionStore.kt | Built, untested |
| SGN-032 | Sign-in page layouts: a phone/desktop card with a back button; an Apple TV side-by-side page with actions scrolling; a centred Apple TV page | Layout chosen by device and the page's "centred" flag | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| SGN-033 | Two-step (two-factor) sign-in | Authenticator code or recovery code; "Use recovery code" / "Use authenticator code" switch; up to 32 characters; wrong code messages | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Built, untested |
| SGN-034 | Two-step sign-in with authenticator code | Code field when the account asks; wrong-code message; recovery codes accepted | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/Account.swift | Done: a code field when the account asks, wrong-code message, recovery codes accepted (test: a_sign_in_that_wants_a_code_asks_for_it_and_lets_them_try_again; a_recovery_code_works_once_and_cancel_goes_back_to_the_form) |
| SGN-035 | Username and password sign-in | Username and password fields; Sign in; Forgot password link; wrong-password and wrong-name messages | all | Android app | ConnectScreens.kt | Built, untested |
| SGN-036 | Who's watching: pick a profile to sign in | Profile tiles (last-used profile focused first); Change server; Use another account; Use a code instead; profile style list | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Done: tiles with picture or initial and name, last-used focused first, padlock and Current, Use another account, Use a code instead, Change server; the name and password form when the server lists no profiles (test: whos_watching_lists_the_profiles_and_a_tap_or_a_password_signs_in; the_profile_this_device_last_used_has_focus_first_and_a_password_has_a_padlock; using_another_account_goes_to_the_name_and_password_form; a_server_that_lists_no_profiles_says_to_type_a_name) |
| SGN-037 | A profile with no password (kids, guest) signs in with a tap | Name only, or its tile, signs in; a profile with a password is never signed in without it; the sign-in is kept | all | Android app | ConnectScreens.kt, ProfileSwitch.kt | Done: a name or tile with no password signs in with a tap, one with a password does not, the sign-in is kept (test: a_profile_with_no_password_signs_in_with_a_tap_and_stays_signed_in; a_profile_with_a_password_is_not_signed_in_with_a_tap) |

### Accounts and profiles

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| ACC-001 | Activity report for a managed profile | Days newest first; watched list; screen time per day; refusals and extra time given | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-002 | Add a profile: profile kinds Kids, Guest or Adult (Adult and Guest need an admin; others see Kids only); sign-in name, optional display name, optional password or PIN, optional picture, age limit for non-adult profiles | Kinds: kids, guest, adult; age level chosen at creation | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-003 | Administrator layout and placement settings | Layers of placements per look for everyone | all | Apple kit | WittyKit/LayoutEditing.swift, WittyKit/SDUI/SDUIModules.swift | Built, untested |
| ACC-004 | Administrator requires a look or theme | Required for profile, for kids profiles, or for everyone; locked control shows who required it | all | Apple kit | WittyKit/AppearanceLook.swift | Built, untested |
| ACC-005 | Age limit "What they may watch": age levels from the rating list; toggle "Also show titles without a rating" when a limit is set | Age levels (from the age-rating list); unrated toggle | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-006 | Age limit for a profile | One age for everything, or per media kind; ratings ladder per rating system; "For everyone" to "Up to age N"; unrated allowed per kind | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-007 | Ask a parent for extra time | Minutes choices; with parents' PIN, or with a manager's name and password; extra time given from parent's own device | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-008 | Ask a parent for more time | Extra time chips: 15 min style minutes or one hour; sign-off with parent password or PIN ("Ask a parent" alternative switch); Give more time | all | Android app | ScreenTimeOverlay.kt | Built, untested |
| ACC-009 | Change own password | New password with current password; code when two-step is on; other sign-ins end | all | Apple kit | WittyKit/WittyClient.swift | Built, untested |
| ACC-010 | Change password, two-step sign-in and devices | Change password (8 characters minimum, signs other devices out); turn two-step sign-in on or off with an authenticator app and saved recovery codes; devices list with sign-out of one or all others | Desktop (server page) | Desktop app | shared/data/strings.en.json (changePassword, twoStepTurnOn, devicesHint, signOutOthers) | Built, untested |
| ACC-011 | Collections rule for a profile | Titles in a collection by rating; always allow; never allow | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-012 | Collections rule: each manual collection is cycled between "By their rating", "Always allow" and "Never allow" | Three states per collection; collection title counts | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-013 | Customise a page | Reorder sections; hide; pin to top; card size S, M, L; choose a strip's first tab; density | all | Apple kit | WittyKit/SDUI/SDUICustomise.swift | Partly: reorder, hide, pin, card size, density, by C, a long press of Menu or Options, a page action or a button on phones (test: a_page_is_arranged_for_me_and_the_arrangement_comes_back); missing: choosing a strip's first tab; the real server answers 501 until it has it, and the app says so |
| ACC-014 | Customise the main menu | Reorder entries; hide entries (Settings always shown) | all | Apple kit | WittyKit/SDUI/SDUICustomise.swift | Built, untested |
| ACC-015 | Different age for some kinds (films, TV shows, games, music, books): same as everything else, a chosen age for that kind, or no age limit; separate "Also those with no rating" toggle per kind | Per-kind age choices from the kind's rating system | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-016 | Display name and username | Profile name (anyone may choose) or username; show "@username" beneath when they differ; show username in the corner instead | all | Apple kit | WittyKit/Models.swift, WittyKit/Account.swift | Built, untested |
| ACC-017 | Feature switches for a profile | Turn off games, recordings, downloads, sharing, comments, remote, edit profile, Live TV; "feature-off" refusal | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-018 | Forget a profile's history | Clears what was written down about it; today's screen time kept | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-019 | Hide genres, or show only chosen genres (lists of genres on this server; includes genres no longer present) | Toggle per genre | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-020 | Hide or keep genres for a profile | Genres a profile may see, from the server's genre list | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-021 | Hide videos with chosen tags (comma-separated) | Tag text field | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-022 | Import a theme file (ZIP) | Limit set by the server; file size checked before reading; not offered on Apple TV | iPhone, iPad, Mac (not Apple TV) | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/PickedFile.swift | Not yet |
| ACC-023 | Layout chooser on first connect | Layout step (each look drawn as a wireframe), then colour step; either can be locked by administrator | all | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/LayoutWire.swift | Built, untested |
| ACC-024 | Libraries limit: turn each library on or off for the profile (all off = every library) | One toggle per library | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-025 | Look (overall style) chosen per device | Choose one of fourteen looks for this device or for every device the profile uses; reset to the server's look | all | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/ExperienceLook.swift | Done: Settings, Look and theme, for this kind of device or every device, with Use the server's choice (test: the_app_wears_the_theme_the_server_has_and_another_look_and_theme_can_be_chosen) |
| ACC-026 | Looks and themes for profile or everyone | Who must use what: "Require a look", "Require a theme", "Free to choose", "People pick their own look/theme", "Let people import themes"; "Administrators only"; "Your look is set"; "Saved for this device." / "Saved for all your devices." | all (admin feature) | Apple app | App/AppearanceViews.swift, App/LookKit.swift | Built, untested |
| ACC-027 | Manage household profiles (adults) | Your profile plus profiles you manage; administrator-only section; each profile's name, picture, limits, report and parents' PIN; profiles not yours show a "not yours" note | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-028 | Manage other profiles (add, rename, picture, password, delete) | Add adult, Kids or Guest profile; kids/guest start with age limit; change names and picture; delete with watch history; clear a Kids or Guest password | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-029 | Name and picture: edit profile display name, sign-in username and picture | Username must be unique; picture from the picture set | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-030 | Parental controls: screen-time limits and time extension | Ask a parent for more time ("Ask a parent", "Give time", "Add more time"); time choices in minutes (ScreenTimeRules extras); parent's username and password or parents' PIN; "How long" selector; time-up dialog with "OK"; time-left warning a few minutes ahead | all (parental controls sheet is non-tvOS-only path via separate Household path) | Apple app | App/Household.swift | Built, untested |
| ACC-031 | Parental limits page | Pages: see, kinds (library types), hide genres, only genres, collections, allowed titles, time | all | Apple app | App/Household.swift (LimitsPage enum) | Built, untested |
| ACC-032 | Parents' PIN | Set PIN (digits); remove PIN; administrator-only PIN note | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-033 | Parents' PIN | Set or remove; 4 to 12 digits; asked before leaving a kids profile | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-034 | Parents' PIN (admins): set, change or remove a PIN (4 to 12 digits) that lets a parent give more screen time on that device; needs your password and an authenticator code when two-step sign-in is on | Set / Not set status; Remove by saving empty | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-035 | Parents' PIN needed to leave a children's profile or to sign out | 4-or-more-digit PIN page with OK and Back | all | Apple app | apple/App/ProfileSwitch.swift | Built, untested |
| ACC-036 | Parents' PIN page: set, change or remove the PIN (4 to 12 digits), with your password and an authenticator code when two-step sign-in is on | Set PIN / Change PIN / Remove it | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-037 | Password (adult) or Password or PIN (kids/guest): set a new one; kids and guest profiles can have the password removed so they sign in with a tap on the home network | Set, Remove it (non-adult with a password) | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-038 | Personal colours | Edit colour tokens grouped as the website does; refused when text would be hard to read; reasons given in words | all | Apple kit | WittyKit/Theme.swift | Built, untested |
| ACC-039 | Profile colour from name | Automatic colour from the name, same on every device and in the browser | all | Android app | AvatarRules.kt | Built, untested |
| ACC-040 | Profile kinds | Own account (adult), Kids, Guest | all | Apple kit | WittyKit/Household.swift, WittyKit/Account.swift | Built, untested |
| ACC-041 | Profile limits by age and kind | Ages: Everything, Little kids, Kids 7+, Older kids 10+, Teens 13+, Older teens 16+, Up to age N, No age limit; separate age per kind (films, TV, games, music, books); hide unrated titles; library, genre, collection, tag and exception limits; features turned off per profile (games, recording, downloads, share links, comments, away from home, own name and picture) | Desktop (server page) | Desktop app | shared/data/strings.en.json (limits*, feature_*, ageKids7) | Built, untested |
| ACC-042 | Profile limits: exceptions per title | Always allow; Never allow; By rating (default) | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-043 | Profile limits: libraries, collections and tags | Tabs: See, Do, Time; allowed libraries and collections; tags; lists; genres (hide genres or only genres); unrated titles; Live TV channels and tuner channels; search for exceptions | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-044 | Profile limits: what they can do | Feature choices (some are adult-only); Leave limits (yes/no) | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-045 | Profile limits: what they see (age) | Age: Everything, For everyone, Little kids, Kids 7+, Older kids, Teens, Older teens, No limit; per kind (same as everything or chosen per kind) | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-046 | Profile name and username | Profile name; "Show username under name" toggle; username used for sign-in; username-empty error; kids see a different username hint | all | Android app | YouScreens.kt, ProfileSettings.kt | Built, untested |
| ACC-047 | Profile name, username and picture | Profile name (or username if left empty); show username instead of profile name; picture from initial and colour; Kids profiles' names editable only by an adult | Desktop (server page) | Desktop app | shared/data/strings.en.json (profileNameLabel, showUsernameLabel, pictureInitial) | Built, untested |
| ACC-048 | Profile page: name and picture, password or PIN, limits (What they see, What they can do, Screen time), watch Report, Remove profile | Shows "Limits" group only for profiles a person can limit | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-049 | Profile picture | Pick a picture from the server's set (filled shapes); pick a colour from the shared colour set; initial letter shown when none chosen; "Change picture" | all | Android app | AvatarPictureRules.kt, ProfileFace.kt, YouScreens.kt | Built, untested |
| ACC-050 | Profile picture | Initial on a colour picked from name; or a chosen shape with a colour; shape and colour lists from the server | all | Apple kit | WittyKit/ProfilePictures.swift, WittyKit/AvatarLook.swift | Built, untested |
| ACC-051 | Profile picture chosen from a picture set and colour (star, shape etc.) in place of an initial | Picture set with colour options | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| ACC-052 | Profile report | Report of what the profile watched (by PIN); Clear report with confirmation; report hint and no-titles state | all | Android app | ProfileSettings.kt | Built, untested |
| ACC-053 | Profile report and extra time | Two-week report: screen time used per day, what was watched, what was refused, and extra time given by whom; clear the report; give more time today (10 minutes, 1 hour, or custom) | Desktop (server page) | Desktop app | shared/data/strings.en.json (reportFor, reportGive, reportClear) | Built, untested: who gave extra time isn't in the server's answer |
| ACC-054 | Profile screen time | Allowance per day: No limit, 45 minutes, 1 hour, 2 hours, 1 h 30 min; bedtime and early-start rules; extra time | all | Android app | ProfileSettings.kt, ScreenTimeOverlay.kt | Built, untested |
| ACC-055 | Profile tiles for choosing who is watching: avatar (picture or initial on a colour), name, optional @username, Kids and Guest badges | Show username on/off (per profile); Kids and Guest badges; pressed/focused state lifts the avatar | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| ACC-056 | Profiles and what they can do | Profile switches under "What they can do" (adult-only switches hidden for Kids and Guest profiles); profile playing on other devices can be turned off | all | Android app | net/ProfileRules.kt, player/RemoteController.kt | Built, untested |
| ACC-057 | Profiles list (People): every profile for an admin, or the Kids profiles a parent looks after; each shows role and a summary of its limits | Role labels; "you" marker on your own | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-058 | Remove profile with confirmation (watch history deleted, cannot be undone) | Destructive confirm dialog | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-059 | Save or undo limit changes (Save bar appears only when changed; "Undo these changes"); time problems block saving | Save, Undo | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-060 | Screen time and bedtime limits for profiles | Server's pages: daily allowance (No limit, or hours), school days (Mon-Fri), weekends, not-before time, bedtime on school nights and Friday/Saturday; "Ask a parent" for extra time (10 minutes, 1 hour, custom); parents' PIN 4 to 12 digits | Desktop (server page) | Desktop app | shared/data/strings.en.json (timeAllowance, timeSchoolDays, askParent, parentsPinTitle) | Built, untested |
| ACC-061 | Screen time limit for a profile | Screen-time notice when time is up; recordings and other features can be limited; playback refused with notice | all | Android app | player/ScreenTimeWatch.kt, net/ScreenTimeTap.kt | Built, untested |
| ACC-062 | Screen time: daily allowance for school days (Mon–Fri) and weekends, with step buttons; "Not before" start time, bedtime on school nights and on Fridays/Saturdays, in quarter-hour steps, or Off | Allowance steps; time steps of 15 min; Off option for times | all (Apple TV: larger step buttons) | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-063 | Screen-time allowance | Minutes on school days and weekends; 0 means no limit; bedtime window with from and until times; early start | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-064 | Screen-time warning | Warning a few minutes before time is up (minutes-left count); "Screen time is over" notice with when playing can start again (today or tomorrow, bedtime or early reasons); Ask a parent; Switch profile | all | Android app | ScreenTimeOverlay.kt | Built, untested |
| ACC-065 | Screen-time warnings | Notices when 10, 5, 2 and 1 minutes are left; comes back if more time is given | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-066 | See and sign out sign-in devices | Lists each device with name, kind (phone, tablet, TV, computer, browser), place (machine, home, VPN, internet), last seen, this device marked; sign out one or all others | all | Apple kit | WittyKit/Account.swift, WittyKit/WittyClient.swift | Built, untested |
| ACC-067 | Set your own picture (shown on Who's watching and around the app); nothing is uploaded, each app draws its own | Save button, enabled only when changed; "Your picture is changed." confirmation | all | Apple app | apple/App/ProfileSwitch.swift | Built, untested |
| ACC-068 | Shared channel sets with every profile on the server | "Shared with everyone" / "Share with every profile on this server" (channel sets) | Android TV | Android app | tv/TvSets.kt, net/GuideSets.kt | Built, untested |
| ACC-069 | Shell layout editor | Move regions (server name, menu, search, You, clock, Dock, key legend, spotlight) by pick up, step, drop; hide or show regions that allow it; undo, redo, reset; For me or For everyone (administrator); save and share presets as text | all | Apple kit | WittyKit/LayoutEditing.swift | Built, untested |
| ACC-070 | Sign in with another account from the Who's watching screen | Button, quiet style | all | Apple app | apple/App/ProfileSwitch.swift | Done: Use another account on the Who's watching screen goes to the name and password form (test: using_another_account_goes_to_the_name_and_password_form) |
| ACC-071 | Sign out and leave a server | "Change server" signs this device out of the server (session ended on the server, cookie removed, away connection closed) and returns to the connect screen | Desktop | Desktop app | desktop/main.js (leaveServer), shared/data/strings.en.json (changeServer) | Built, untested |
| ACC-072 | Switch profile | "Switch profile" action; "Who's watching?" profile picker | all | Apple app | App/Household.swift, App/ModulePages.swift | Built, untested |
| ACC-073 | Switch profile and "Who's watching?" | Shown by the server's pages: Switch profile, Sign in with another account, Watching now, Asks for a password; profile PIN or password; parents' PIN to unlock | Desktop (server page) | Desktop app | shared/data/strings.en.json (whoTitle, switchProfile, switchPinLabel, parentPinTitle) | Built, untested |
| ACC-074 | Switch profile on a shared screen | Tap a profile listed for this home network; PIN for kids and guest profiles; "Watching now", "Kids", "Guest" labels; falls back to Sign out on classic sign-in screen | all | Apple kit | WittyKit/Household.swift | Built, untested |
| ACC-075 | Switch profile with its password or PIN, or an authenticator code when the server asks for one; wrong attempts shake the field and show the server's words (including wait-after-too-many) | Password field or 6-digit-style code field, Switch and Back buttons | all | Apple app | apple/App/ProfileSwitch.swift | Built, untested |
| ACC-076 | Switch profile without signing out | Who's watching list; password, PIN or two-step code; "Switch profile" on You and on the time-up notice; signs out instead where the server does not list profiles to the device | all | Android app | ProfileSwitch.kt, ProfilesRoute.kt | Built, untested |
| ACC-077 | Theme (colours) chosen separately from the look | Themes from the server list with four preview colours; default theme; imported themes marked with importer | all | Apple kit | WittyKit/AppearanceLook.swift, WittyKit/Theme.swift | Built, untested |
| ACC-078 | Theme maker | Whole theme from a few choices; every colour checked for readability | all | Apple kit | WittyKit/Theme.swift | Built, untested |
| ACC-079 | Watch Report for a profile (last two weeks): screen time today, give extra time today (extra time choices), what they watched by day with durations, refused attempts and extra-time events; clear the record (confirmation) | Extra time buttons from the server's list; Clear with confirm | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-080 | What they can do: per-feature switches (installing modules, settings, libraries are admin-only; TV sign-in adults only); fixed-off features are greyed out | Feature switches from the server's feature list | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| ACC-081 | Who's watching screen: choose a profile from a grid of tiles; the current profile is marked "current"; profiles without a password open with a tap | Locked profiles show a padlock; tile sizes differ by device | all | Apple app | apple/App/ProfileSwitch.swift | Done: a grid that wraps and shrinks, Current ring, padlock also said to a screen reader, open by tap with no password (test: whos_watching_lists_the_profiles_and_a_tap_or_a_password_signs_in; every_profile_tile_can_be_reached_with_the_keys_and_is_named) |
| ACC-082 | Wireframe layouts | Menu position top, side, rail, bottom, none; open sidebar; styles pill, gloss, cable, bevel, tele, crossbar, under; Home hero, banner, carousel, cross, tiles, widgets, list; cards poster, landscape, plate, block, logo; TV and headset dock; finish flat, gloss, bevel, glass, crt | all | Apple kit | WittyKit/LayoutWire.swift | Built, untested |
| ACC-083 | Your picture: pick the initial or one of the picture shapes, then a colour for the picture; Save changes it on your profile | Initial, picture shapes (picture set from server), 6–8 colours; Save enabled only when changed; tile size larger on Apple TV | all | Apple app | apple/App/ProfilePictureViews.swift, apple/App/ProfileSwitch.swift | Built, untested |

### Home

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| HOM-001 | Apple TV top bar with Home, Libraries, Games, Live TV, Search, plus You and libraries the person added | Server-configurable side menu (tvSideMenu) instead of the top bar | Apple TV | Apple app | apple/App/Shell.swift, apple/App/TvTabs.swift, apple/App/TvSideMenu.swift | Built, untested |
| HOM-002 | Brand name, logo and colours | Name: fixed or theme-following colour; gradient (left-to-right, top-to-bottom, diagonal) with editable stops; "Any colour" picker; letters selected to colour; bold toggle; presets; mark kind: Letter, Initials, Your own (1 to 2 characters), uploaded logo (up to 2 MB, min 16 px), remove logo; "Top bar and TV bar", "Side menu", "Mark for the rail and small spaces" placements | all (logo upload and colour editor iOS/Mac only; Apple TV uses server colours) | Apple app | App/BrandEditor.swift, App/BrandArt.swift, App/LayoutEditor.swift | Built, untested |
| HOM-003 | Can't decide? random pick | One random film or disc with year, length and two genres | all | Apple kit | WittyKit/HomeLook.swift | Built, untested |
| HOM-004 | Card badges and progress | Disc-kind plate; watched tick or count left; progress bar; episode label and season count | all | Apple kit | WittyKit/HomeLook.swift | Built, untested |
| HOM-005 | Customise home | Customize home at the foot of Home: move sections up or down, hide or show, pin to top; density Compact / Comfortable / Spacious; card size per row Small / Medium / Large; Reset | all | Android app | SduiCustomise.kt, WebHome.kt, LayoutEditorScreen.kt | Built, untested |
| HOM-006 | Customize Home layout (edit mode) | Edit layout; Undo; Redo; Reset to default (experience); Reset everything (menu and pages too); Save for me / Save for everyone (scope "For me" / "For everyone"); Keep as a preset; Import preset from pasted text; Share preset; Delete preset; move sections up/down/left/right; "Pin to top"; "Always shown" / hidden toggle; Page sections arranged for you | iPhone, iPad, Mac, Vision Pro (Apple TV uses remote focus moves: "Press to pick up, then move with the arrow keys") | Apple app | App/LayoutEditor.swift, App/LayoutThumb.swift | Built, untested |
| HOM-007 | Empty library states | "Your libraries are being scanned" with scanning note; "Your libraries are empty" with Open library settings (administrator); Add a library; Another folder of media | all | Android app | WebHome.kt | Built, untested |
| HOM-008 | Featured hero rotation | Start turning the featured titles / Stop turning the featured titles | all | Android app | WebHome.kt | Built, untested |
| HOM-009 | Greeting and time of day | Good morning / Good afternoon / Good evening with the profile's name | all | Android app | HomeLook.kt | Built, untested |
| HOM-010 | Hero billboard facts and main button | Year, length, age rating, score out of 10, disc kind, up to three genres; main button says Play, Resume, Read, Listen, Insert disc; Disc menu button | all | Apple kit | WittyKit/HomeLook.swift | Built, untested |
| HOM-011 | Hero picture fade | Backdrop fades into the page with its own alpha, on the page, scene or picture behind it | all | Apple kit | WittyKit/HeroFade.swift | Built, untested |
| HOM-012 | Home "Continue" from TV home screen | Card on Android TV home screen opens the title; "Watch Next" entries | Android TV | Android app | data/TvHome.kt, net/SduiTopShelf.kt | Built, untested |
| HOM-013 | Home cannot load | Server out of reach, retried every few seconds; shows what the server said | all | Android app | WebHome.kt | Built, untested |
| HOM-014 | Home greeting | Morning (5 to noon), afternoon (to 6), evening | all | Apple kit | WittyKit/HomeLook.swift | Built, untested |
| HOM-015 | Home hero (featured banner) | Featured title pinned in hero; debug build only pins a chosen title | all | Android app | MainActivity.kt, net/SduiScreen.kt | Built, untested |
| HOM-016 | Home layout experiences | Layout chosen per experience ("Experiences"); per-device layouts | all | Android app | net/SduiExperiences.kt, net/LayoutThumb.kt | Built, untested |
| HOM-017 | Home page built from the server's layout (SDUI) | Pages drawn from server-sent layout; sections: shelves, grids, cards, tabs, filter bars, detail headers, season list, track list, banners, notices, search box, lists, dock, key legend, carousel, cross bar, widget grid, numbered rows, native views | all | Android app | net/SduiClient.kt, net/SduiScreen.kt, net/SduiPage.kt, net/SduiRouter.kt | Built, untested |
| HOM-018 | Home page with rows and sections | Home layout from server; sections, cards, "See all"; "Continue listening"; "Played lately"; "Your most played" | all | Apple app | App/PageKit.swift, App/ModulePages.swift, App/BrowseViews.swift | Built, untested |
| HOM-019 | Home sections | Hero; library strip; Jump back in; On TV now; recommendations (Recommended for you, Because you watch); Continue listening; Continue reading; Continue the disc; Can't decide?; sections in saved order, hidden ones left out | all | Android app | HomeLook.kt, WebHome.kt | Built, untested |
| HOM-020 | Home sections | Hero billboard; libraries; Jump back in (continue, next up); On TV now; recommendations; saved views; recently added; Can't decide? (only when shown); order and hide chosen per profile | all | Apple kit | WittyKit/HomeLook.swift, WittyKit/Models.swift | Built, untested |
| HOM-021 | Layout card size per row | Small / Medium / Large; "small cards" / "medium cards" / "large cards" | all | Apple app | App/LayoutEditor.swift | Built, untested |
| HOM-022 | Layout density per page | Page density values (capitalized, from server) | all | Apple app | App/LayoutEditor.swift | Built, untested |
| HOM-023 | Layout editor (rearrange home) | Pick up a region or section with OK, move with arrows, drop with OK, Back puts it back; undo and redo; hide and show regions; pin a section to top; card size; spacing density; region styles (for spotlight); positions: start, end, top, bottom, middle, in the menu, floating, in the dock, side; applies to this profile (Me) or everyone (admin) | Android phone, Android tablet, Android TV | Android app | net/LayoutEditor.kt, net/LayoutApi.kt, net/LayoutThumb.kt | Built, untested |
| HOM-024 | Layout module settings | Per-module setting choices: "Shows the choices", "Not set", "Clear", "Less", "More", "A new one" | all | Apple app | App/LayoutModulesSettings.swift | Built, untested |
| HOM-025 | Layout region position and style | Position options and style options per region (via LayoutWords) | all | Apple app | App/LayoutEditor.swift, App/LayoutThumb.swift | Built, untested |
| HOM-026 | Menu style and position | Menu drawn as sidebar/rail (start), top tabs or bar, or phone bottom tab bar; defaults by style | all | Android app | net/LayoutEditor.kt (navDefault), net/Themes.kt | Done: the frame draws top, side, rail, bottom and the television's menus as the server's look says (test: focus_walks_from_the_page_into_the_menu_and_back_for_every_style; focus_walks_between_the_page_and_the_menu_for_every_shape_of_window) |
| HOM-027 | Modules and pages from a server shown as sections | Module pages list; "Add a library" ("Another folder of media"); "See all" | all | Apple app | App/ModulePages.swift, App/PageKit.swift | Built, untested |
| HOM-028 | Newer server notice | Shown to administrators; Later hides it until the next version; Docker owners told to update themselves | all | Apple kit | WittyKit/HomeLook.swift, WittyKit/Models.swift | Built, untested |
| HOM-029 | Newer server notice (administrators) | "A newer version of the server is ready to install" with How to update / Update | Android phone, Android tablet | Android app | HomeLook.kt, App.kt | Built, untested |
| HOM-030 | On TV now | Favourite channels first; what is on, time left, progress | all | Apple kit | WittyKit/HomeLook.swift | Built, untested |
| HOM-031 | On TV now row | Channels on now; "Off air" and "No guide data" states; choosing one watches it | all | Android app | HomeLook.kt, BrowseScreens.kt | Built, untested |
| HOM-032 | Page personalisation ("Customise") | Per-profile: section order, hide, pin, card size, density, Opens on tab | all | Android app | net/SduiPersonal.kt, net/SduiRev8.kt | Built, untested |
| HOM-033 | Phone/tablet/Vision Pro floating bottom tab bar with Home, TV guide, Search, You tabs | Nav styles set by server: bottom tabs, top tabs, sidebar, rail, rail drawer, ornament; bar hides while typing and when a video is full screen | iPhone, iPad, Vision Pro | Apple app | apple/App/Shell.swift, apple/App/ShellFrame.swift | Built, untested |
| HOM-034 | Recommendations row | Because you watch row, naming why when the server says | all | Apple kit | WittyKit/Browse.swift, WittyKit/Models.swift | Built, untested |
| HOM-035 | Server home screen and tabs | The server's own pages in the app; bottom tabs Home, Libraries, Games, Live TV, Search, You (Games and Live TV tabs appear only when there is content) | Desktop (server page) | Desktop app | shared/data/strings.en.json (homeTab, librariesTab, gamesTab, liveTvTab, searchTab, youTab) | Built, untested |
| HOM-036 | Server name colouring on Home and every bar | Live preview where the name appears; "Saved. Every screen shows it now." | all | Apple app | App/BrandEditor.swift | Done: the editor previews with the frame's own colour rules, saves, and the frame draws the new name from the server's live event (test: the_server_name_is_edited_with_a_preview_that_is_what_every_frame_draws; the_server_says_when_its_name_changes) |
| HOM-037 | Top menu choice on TV | Tick libraries to put them in the top menu after Search; TV only | Desktop (TV mode) | Desktop app | shared/data/settingsmenu.json (topMenu), shared/data/strings.en.json (topMenuHint) | Built, untested |
| HOM-038 | Top shelf | Shelf of continue-watching and new items for Android TV home | Android TV | Android app | net/SduiTopShelf.kt, net/ShelfRules.kt | Built, untested |

### Browse and libraries

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| BRW-001 | Add or scan a library's files | "Scan for new files"; "Looking for new files…"; "Add audio files to this library's folders and scan it." | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPages.swift | Built, untested |
| BRW-002 | Album and artist pages | Albums of seven or more tracks, then singles and EPs; top tracks; bio; genres; other versions of an album (deluxe, remastered) named | all | Apple kit | WittyKit/MusicPagesLook.swift | Built, untested |
| BRW-003 | Album page on Apple TV: lists its tracks by name and artist; choosing one starts the music player from that track | Track list | Apple TV | Apple app | apple/App/TvViews.swift | Built, untested |
| BRW-004 | Artist and author pages | "Go to artist", "Go to album", "Find an artist…", "Find an author…", "Follow a podcast" (podcast library) | all | Apple app | App/MusicPages.swift, App/ListeningViews.swift | Built, untested |
| BRW-005 | Browse by library type | Labels adapt: Albums, Artists, Authors (audiobooks), Podcasts | all | Android app | net/ServerPages.kt | Built, untested |
| BRW-006 | Card sizes | Cards: posters at 104 wide (148 on wider screens); landscape cards for episodes; Small / Medium / Large per row when customising | all | Android app | WebCards.kt, SduiCustomise.kt | Built, untested |
| BRW-007 | Category and collection art | Gradient colour from the name when there is no picture; "See all" shows the count | all | Apple kit | WittyKit/LibraryLook.swift, WittyKit/Browse.swift | Built, untested |
| BRW-008 | Collections | Collections entry in the menu; New collection (add item to collection); Save to collection; Watch later | all | Android app | App.kt, WebPages.kt, SduiParts.kt | Built, untested |
| BRW-009 | Collections | Hand-made collections take titles; smart collections fill themselves; Liked songs kept by server; playlists for songs | all | Apple kit | WittyKit/Browse.swift, WittyKit/Models.swift | Built, untested |
| BRW-010 | Cover flow | Cover browsing on music pages | iPhone, iPad | Apple kit | WittyKit/MusicPagesLook.swift | Built, untested |
| BRW-011 | Film and TV library page | Shelves (categories, collections, studios and networks, services) or a grid once anything is chosen | all | Apple kit | WittyKit/Browse.swift | Built, untested |
| BRW-012 | Filter and sort bar | "Filter and sort" toolbar with sort choice and filter options | all | Android app | net/SduiScreen.kt (FilterBar) | Built, untested |
| BRW-013 | Games shelf sorts | A to Z, Newest first, Oldest first, Highest rated, Recently added; "Most played"; game rows "Play now", "Resumes it", "Needs setting up", "Not on this server", "How games stand" | all (phones: list; Apple TV: focus rows) | Apple app | App/GamesViews.swift, App/GameShelfRows.swift, App/GameShelfParts.swift | Built, untested |
| BRW-014 | Genres in a library | Browse music by genre | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/MusicPagesLook.swift | Built, untested |
| BRW-015 | Item page (movie, show, book, album, game, photo) | Synopsis, cast and crew ("Created by", "Directed by"), "Other versions", "Other videos", "Bonus features", "Also listed on", "Where to watch", "Watch later" / "Saved to Watch later", "Use default" / "Use the layout set in Settings" | all | Apple app | App/ItemPages.swift, App/MediaPages.swift | Built, untested |
| BRW-016 | Libraries and genres browsing | Server's pages; manage libraries (admin); Libraries tab with empty-state text pointing to the server's Settings | Desktop (server page) | Desktop app | shared/data/strings.en.json (librariesNone), shared/data/settingsmenu.json (libraries) | Built, untested |
| BRW-017 | Library browsing with cards | Library types: Music, Books, Podcasts, Games, Photos, Video; "Nothing listed"; "Nothing here yet" empty states with server prompts | all | Apple app | App/BrowseViews.swift, App/MusicPages.swift, App/ListeningViews.swift | Built, untested |
| BRW-018 | Library filters | Category, Type, Studio, Network, Listed on, Decade, Year, Age rating, Picture, Sound, Audio language, Subtitles, Edition, Tags; Score 9 to 6; Watched or not watched; each shows a limited number with "more" | all | Apple kit | WittyKit/Browse.swift | Built, untested |
| BRW-019 | Library layout | Shelves (categories, collections, studios, networks, Recently added, Highest rated, one row per category) or grid | all | Android app | WebLibrary.kt | Built, untested |
| BRW-020 | Library list and kinds | Libraries tab (TV) or Menu sheet (phone); icons per kind: movies, shows, music, books, audiobooks, podcasts, radio, photos, shorts, channels, music videos, videos, games, anime, collections | all | Android app | Shell.kt, TvTabs.kt, WebLook.kt, PhoneShell.kt | Built, untested |
| BRW-021 | Library not loading state | "This library wouldn't load"; "The server didn't answer. Try again in a moment."; "They may have been moved or renamed." | all | Apple app | App/MusicPages.swift | Built, untested |
| BRW-022 | Library opens as a games library, a music library, a photos page, or the server's generic library page | Games library, listening (music) library, Photos module, generic page | all | Apple app | apple/App/Shell.swift | Built, untested |
| BRW-023 | Library page filters | Filter chips: Category, Type, Studio, Network, Listed on, Decade, Year, Age rating, Picture (resolution), Sound (format), Audio language, Subtitles, Edition, Tags, Score (minimum rating), Watched, Words (search) | all | Android app | WebLibrary.kt | Built, untested |
| BRW-024 | Library sort | Shuffle; Recently added (newest first default); Title A to Z; Newest; Oldest; Highest rated; Best quality | all | Android app | WebLibrary.kt | Built, untested |
| BRW-025 | Library sort | Shuffle; Recently added; Title A to Z; Newest; Oldest; Highest rated; Best quality; direction turns round where it makes sense | all | Apple kit | WittyKit/Browse.swift | Built, untested |
| BRW-026 | Library tabs the person adds to Apple TV's top menu | Per-library tab | Apple TV | Apple app | apple/App/Shell.swift, apple/App/TvSets.swift | Built, untested |
| BRW-027 | Long lists load as you scroll | Pages of rows; more loaded as you reach the end | all | Apple kit | WittyKit/SDUI/SDUIPatch.swift, WittyKit/WittyClient.swift | Built, untested |
| BRW-028 | Music album sort | Newest first / By title (sort albums sheet) | all | Android app | WebMusic.kt | Built, untested |
| BRW-029 | Music album sorts | Title; Artist; Year (newest first); Recently added; Most played | all | Apple kit | WittyKit/MusicPagesLook.swift | Built, untested |
| BRW-030 | Music artist sorts | Name; Most albums (or Most books for audiobooks) | all | Apple kit | WittyKit/MusicPagesLook.swift | Built, untested |
| BRW-031 | Music library sorts and views | Sort albums; sort: By title, Newest first; genre filter "All genres"; Singles and EPs; artist, album, song tabs (Part: albums, artists, songs); "Unknown album" fallback | all | Apple app | App/MusicPages.swift, App/ListeningViews.swift | Built, untested |
| BRW-032 | Music library tabs | Home; Albums; Artists; Songs; Music videos (when a music video library exists); Playlists. Podcasts: Home and Podcasts. Audiobooks: Home, Books, Authors | all | Apple kit | WittyKit/MusicPagesLook.swift | Built, untested |
| BRW-033 | Music library views | Artists; Albums; All songs; Playlists; Liked songs; Most played; Recently added; Played lately; Newest; Year; Title; Name; Length; Date added; Most albums; Most books; Podcasts; Shows; Audiobooks; Books; Authors; Music videos (by artist) | all | Android app | MusicLook.kt, WebMusic.kt, MusicVideosLook.kt | Built, untested |
| BRW-034 | Pinned library in the menu | Libraries marked for the main menu appear in the menu; pinned library route | all | Android app | App.kt, PhoneShell.kt | Built, untested |
| BRW-035 | Saved views | Save current filters and sort as a named view; pin; open from Home or library | all | Apple kit | WittyKit/Browse.swift, WittyKit/WittyClient.swift | Built, untested |
| BRW-036 | Scan a library now (administrators) | Starts a rescan; progress "Scanning 12/40"; "?" until files counted | all | Apple kit | WittyKit/Browse.swift, WittyKit/WittyClient.swift | Built, untested |
| BRW-037 | Search box | Search with voice (system speech recogniser) | Android phone, Android tablet, Android TV | Android app | net/SduiScreen.kt (SearchBox), AndroidManifest.xml (queries) | Built, untested |
| BRW-038 | Show season and episode choice | Season picker; "Resume S1 · E2 from 12:34" resume label; season remembered | all | Apple app | App/ItemPages.swift | Built, untested |
| BRW-039 | Shuffle a library | Shuffle action | all | Android app | WebLibrary.kt | Built, untested |
| BRW-040 | Smart playlists and playlists | New playlist; "Make one, or a smart one"; "Smart playlist"; "Your playlists"; "Add to a playlist"; "Save the queue as a playlist"; playlist picker | all | Apple app | App/MusicPages.swift, App/MusicPlayerUI.swift | Built, untested |
| BRW-041 | Songs tab views and sorts | Liked, played, recent or added views; sorted by title, artist, album, year, date added or length; genre; matching words | all | Apple kit | WittyKit/MusicPagesLook.swift, WittyKit/WittyClient.swift | Built, untested |
| BRW-042 | Studio, network and service logos | Logo shown, or the name when none; white, dark or original logo chosen for the page's colour | all | Apple kit | WittyKit/LibraryLook.swift, WittyKit/Browse.swift | Built, untested |
| BRW-043 | Titles awaiting match check (administrators) | Count of titles waiting for an administrator to check their match | all | Apple kit | WittyKit/WittyClient.swift | Built, untested |
| BRW-044 | Titles count words | "35 titles", "1 episode" and other kind words | all | Apple kit | WittyKit/Browse.swift | Built, untested |
| BRW-045 | Track list with disc and track numbers | Disc N and Track N shown when applicable | all | Android app | net/SduiScreen.kt | Built, untested |
| BRW-046 | Watch later | Add or remove a title or show from Watch later; first use names the collection | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/TvMoreInfo.swift | Built, untested |

### Layouts and views

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| LAY-001 | Brand mark and name | Name up to a limit; mark is text (1-2 characters) or logo (PNG or JPEG, 2 MB max, sized between min and max pixels) | all | Android app | net/BrandEditor.kt, net/BrandName.kt | Built, untested |
| LAY-002 | Brand marks | Server's own logo or mark on its screens; app mark on Connect screens; TV backdrop | all | Android app | Brand.kt, BrandArt.kt | Built, untested |
| LAY-003 | Browse grid vs list for game and music collections | Grid and list layouts for games and music shelves | all | Apple app | App/GamesViews.swift, App/MusicPages.swift | Built, untested |
| LAY-004 | Card and poster sizes in grids | Poster aspect 2:3 for video and books; square for audio; poster grid vs row | all | Apple app | App/BrowseViews.swift, App/PageKit.swift, App/ItemPages.swift | Built, untested |
| LAY-005 | Custom theme colours | Custom colours checked for contrast; warnings when text is hard to read | Android phone, Android tablet, Android TV | Android app | net/BrandEditor.kt, net/Themes.kt | Built, untested |
| LAY-006 | Dense or relaxed page density | Density per page (set in layout editor) | all | Apple app | App/LayoutEditor.swift | Built, untested |
| LAY-007 | Density | Compact; comfortable; spacious | all | Apple kit | WittyKit/InputRules.swift | Built, untested |
| LAY-008 | Edit layout | Scope: For everyone (administrators) or For me (this device); per section: show or hide (On / Off), pin to top (On / Off), card size (Small / Medium / Large); spacing (Compact / Comfortable / Spacious); Reset everything; Undo and Redo; move with arrows, drop, or cancel | all | Android app | LayoutEditorScreen.kt | Built, untested |
| LAY-009 | Edit layout | Opens the layout editor (native row, part app.layout-editor) when the server offers it | Desktop | Desktop app | shared/data/settingsmenu.json (editLayout), shared/data/strings.en.json (rowEditLayout) | Built, untested |
| LAY-010 | Finish (scene background, glass panels, glossy buttons, type set) | Scene layers from the look's finish; glass panels; glossy buttons; type set; off with reduced motion or when contrast is asked for | all | Android app | Finish.kt | Built, untested |
| LAY-011 | Grid or shelves on library pages | Shelves by default; Grid once a sort or filter is chosen; Title A to Z is the grid's default sort | all | Apple kit | WittyKit/Browse.swift | Built, untested |
| LAY-012 | Import a theme file | "Import a theme…" accepts a ZIP theme file; works with every look; "Theme added." | Desktop | Desktop app | shared/data/strings.en.json (themeImport, themeImported) | Built, untested |
| LAY-013 | Layout choice for this device | "As the server sets it" or the app's own look, chosen per device; "This server doesn't offer a choice of layouts" when none | Desktop | Desktop app | shared/data/settingsmenu.json (look), shared/data/strings.en.json (rowLayout, layoutFollow, layoutNotHere) | Done: Settings, Look and theme, with Use the server's choice (test: the_app_wears_the_theme_the_server_has_and_another_look_and_theme_can_be_chosen) |
| LAY-014 | Library drawer beside a rail entry: lists a library's views with a title count, close button | Opens when a rail entry has a drawer; "1 title" / "N titles" | iPad, Mac, Vision Pro | Apple app | apple/App/ShellFrame.swift | Built, untested |
| LAY-015 | Look (whole app UI layout) | Each look offered by the server, marked when chosen; administrator-required look shown as locked with who set it; layout thumbnails | all | Android app | LookScreens.kt, YouScreens.kt | Built, untested |
| LAY-016 | Look and first-run layout choice | First-run screens "Choose a layout" and "Choose colours"; "Use this"; each look is a layout of its own; "Follow the server" | Desktop | Desktop app | shared/data/strings.en.json (firstLookTitle, firstThemeTitle, lookServer) | Done: every look, then the picked look in every theme, drawn by the server's preview (test: somebody_new_picks_a_look_and_a_theme_from_drawings_of_them_once) |
| LAY-017 | Dock of the page at the side | A look can put the page's dock at the side: a column of buttons at the end edge, three bar heights wide, the page leaves room for it | all | Go frame | WittyScreens `Frame::dock_at`, `Stage::dock` | Done: the frame leaves the room, the page draws its dock there, keys and screen reader reach it, the corner keeps clear; not seen on a real server (test: a_dock_at_the_side_is_a_column_at_the_end_edge_the_page_leaves_room_for; a_corner_keeps_clear_of_a_dock_at_the_side) |
| LAY-018 | A module's view keeps playing in a corner after its page is left | A 16:9 card at the end edge above the bars and the dock, with Open (back to its page) and Close (stops the view) | all but Apple TV | Go frame | WittyScreens `FrameState::corner`, `Frame::corner_at` | Done: a player view keeps playing in a corner card with Open and Close; signing out or another view closes it; on Wayland the corner holds nothing (test: a_view_stays_in_the_corner_after_its_page_is_left_and_is_drawn_above_the_frame; close_stops_the_view_and_clears_the_corner; a_view_that_keeps_playing_goes_to_the_corner_and_back_to_its_page_or_stops) |
| LAY-019 | Menu style (app's main menu) | Bottom tabs (phone); sidebar; rail; rail drawer (pinned or opened); top menu bar (TV); TV side menu (TV); Keep menu open | all | Android app | ExperienceFrames.kt, PhoneShell.kt, TvTabs.kt, LayoutThumb.kt | Built, untested |
| LAY-020 | Menu style set by the server: bottom floating tab bar (default), top tabs, floating glass bar, cable bar, bevel bar, teletext-style coloured keys bar, crossbar (large icon over name), sidebar, rail, rail with drawer, headset ornament | Each is a navigation style chosen by the server's layout; the menu shows every place when not bottom tabs | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellFrame.swift, apple/App/ShellParts.swift | Built, untested |
| LAY-021 | Server name and colours (brand editor, administrator) | Name text; colour per letter or word; preset swatches; gradient swatches (Blue to green, Pink to yellow, etc.); gradient direction (left to right, right to left, down and right, up and right); theme preview; contrast check; rail mark | all | Android app | BrandEditorScreen.kt, BrandEditorParts.kt, Brand.kt, BrandText.kt | Built, untested |
| LAY-022 | Server name coloured in every frame | Custom colour and gradient kept on every screen and theme change | all | Android app | Brand.kt, BrandText.kt | Built, untested |
| LAY-023 | Settings menu layout | Groups and rows in the server's order; rows hidden by limits or missing features are left out; TV summaries per row | all | Apple kit | WittyKit/SettingsMenu.swift | Built, untested |
| LAY-024 | Show episode layout | Cards or list, per show, or the server's default; administrator sets it for everyone | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/Models.swift | Built, untested |
| LAY-025 | Side menu with brand lockup (or icon-only badge when collapsed), icons and labels, selected state, and a Keep-menu-open pin | Pin toggle ("Keep menu open"), remembered; can be hidden by server placement | iPad, Mac, Vision Pro | Apple app | apple/App/ShellFrame.swift | Built, untested |
| LAY-026 | Side menu, rail, bottom or top tabs, TV menus | Sidebar; rail with library drawer; bottom tabs; top tabs; TV top menu; TV side menu; menu breadth and how wide it opens | all | Apple kit | WittyKit/SDUI/SDUILayout.swift | Built, untested |
| LAY-027 | Theme | Automatic (follows device light or dark); the server's theme; each bundled theme; a theme you made; an imported theme file (any file picked) | all | Android app | YouScreens.kt, LookScreens.kt, Theme.kt | Built, untested |
| LAY-028 | Theme choice (per device) | Automatic (light or dark as the device is set), The server's choice, or a named theme: Witty, Aero Aurora, Aero Day, Aero Meadow, Aero Sunset, Cable blue, Cinema, High contrast, Evergreen, Light, Midnight, True black, Paper, Satellite, Teletext; Light and Dark | Desktop | Desktop app | shared/data/themes.json, shared/data/strings.en.json (themeAutomatic, themeServer), shared/data/settingsmenu.json (theme) | Built, untested |
| LAY-029 | Theme choice for the app | Theme chosen per account and device; custom theme; dark or light; Auto follows device dark mode | all | Android app | net/Themes.kt, net/LookRules.kt, net/SduiTheme.kt | Built, untested |
| LAY-030 | Theme maker | Name, scheme (dark or light), accent, tint, corner style (soft or round); outputs colour set and corner radius (10 or 18 px examples) | Desktop | Desktop app | shared/data/theme-maker-examples.json, shared/data/strings.en.json (themeMadeByYou) | Built, untested |
| LAY-031 | Title bar colours follow the server page | The app's title bar takes the page's background, text and border colours; checked against a strict colour pattern; default dark colours until a server says otherwise | Desktop | Desktop app | desktop/preload.js (report), desktop/main.js (theme), desktop/titlebar/titlebar.js (onTheme) | Built, untested |
| LAY-032 | Top tab bar entries show selected tab and open their page or entry, with teletext key colours | Chosen-tab marks: tinted pill, glass pill, flat accent band, bevelled key, coloured key, large icon | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellFrame.swift | Built, untested |
| LAY-033 | TV guide row height and preview size | Row height from shape, row size chosen by viewer; preview starts on left or right; preview width sizes | Apple TV | Apple kit | WittyKit/TvLook.swift | Built, untested |
| LAY-034 | TV highlight and background choices | Highlight and background as dark or light; Now-playing highlight: highlight, last or off | Apple TV | Apple kit | WittyKit/TvLook.swift | Built, untested |
| LAY-035 | TV theme for the guide | Modern (follows app), Classic, Satellite, Teletext, Newspaper, Big picture, Outline, Compact, Custom; Custom: layout, type and colours chosen | Apple TV | Apple kit | WittyKit/TvLook.swift | Built, untested |
| LAY-036 | Views and filters on Home page | Layouts drawn by the page's card sizes and density | all | Android app | net/SduiScreen.kt, net/SduiPage.kt | Built, untested |

### Item pages

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| ITM-001 | Administrator tools on title page | Edit, Match, Refresh, Disc settings, Artwork; in a more menu on phone | all | Apple kit | WittyKit/TitlePage.swift | Partly: server actions on a title run as commands, artwork is chosen and sent from the app, and Match is the server's page opened by the app (built, untested); missing: Edit and Disc settings, for which the server draws no page |
| ITM-002 | Artwork and animated artwork (canvas) | Artwork picker; animated artwork loop on title pages; turned off with reduced motion or on constrained devices | all | Android app | WebTitle.kt, CanvasLoop.kt, TitleAdmin.kt | Built, untested |
| ITM-003 | Bonus features and other versions | Bonus features list; Other versions chips; Also listed on | all | Android app | WebTitle.kt, DiscWhy.kt | Built, untested |
| ITM-004 | Cast, crew and credits | Cast and crew by department; Show all cast; Show all credits; creators and directors lines; studios | all | Android app | SduiParts.kt, WebTitle.kt | Built, untested |
| ITM-005 | Cast, crew and guests | Cast; guests; crew by department; person pages only for people in the library | all | Apple kit | WittyKit/TvMoreInfo.swift | Built, untested |
| ITM-006 | Crumb trail | Library name, or show, season and episode number | all | Apple kit | WittyKit/TitlePage.swift | Built, untested |
| ITM-007 | Disc (Blu-ray style) menus and titles | Feature Presentation; Bonus Features; Disc Menus; "All 12 titles on the disc" count; "Name scenes & extras" with editable names; "Play title" per title; "Preview not available" | iPhone, iPad, Mac, Vision Pro | Apple app | App/DiscSections.swift, App/DiscWhy.swift | Built, untested |
| ITM-008 | Disc and copies | Copy chooser for alternative versions (e.g. "Another copy", quality, codec, size; "In your library" marker); Disc title and playlist choice with confidence (High, Medium, Low) | all | Android app | net/MediaExtras.kt, net/DiscRanking.kt | Built, untested |
| ITM-009 | Disc choice for the film (administrators) | Choose which title is the film for everyone; clear to the engine's pick; ask the ranking again; ask a second disc reader (Blu-ray, when enabled) | all | Apple kit | WittyKit/DiscRanking.swift, WittyKit/WittyClient.swift | Built, untested |
| ITM-010 | Disc page | Disc menu; Disc settings; Main menu; Disc 2 and further discs; Insert disc; Continue the disc; disc formats labelled Blu-ray or DVD | all | Android app | TitleLook.kt, HomeLook.kt, WebPages.kt | Built, untested |
| ITM-011 | Disc page | Feature with scenes (two per row on phone), bonus features, disc menus, table of all titles, Insert disc with tray effect option, default main menu first or film | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/DiscRanking.swift | Built, untested |
| ITM-012 | Disc titles and scene names (administrators) | Name each title and scene; saved for everyone | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Built, untested |
| ITM-013 | Encrypted disc | Says it cannot play; copy protection is not bypassed | all | Apple kit | WittyKit/TitlePage.swift | Built, untested |
| ITM-014 | Extras and bonus features | Featurette, Behind the scenes, or Extra; bonus list | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Built, untested |
| ITM-015 | Facts table | Runtime; file and codec names; languages; subtitles; size; the full set on wider screens | all | Apple kit | WittyKit/TitlePage.swift | Built, untested |
| ITM-016 | Film, episode, disc and show pages | Words, facts, and rows (Play, Resume, Play from start, Watch later, Mark watched, Mark unwatched, Save to, Play on, Watch party, Artwork, Refresh, Edit); extra rows behind the more menu | all | Android app | TitleLook.kt, WebTitle.kt, WebPages.kt, SduiParts.kt | Built, untested |
| ITM-017 | Find intros and credits (administrator) | Find intros and credits on a show by comparing episodes; Finding intros and credits state | all | Android app | TitleAdmin.kt, ExtrasJobs.kt | Built, untested |
| ITM-018 | Hero with backdrop fade | Hero image with fade mask | all | Apple app | App/HeroFadeMask.swift, App/ItemPages.swift | Built, untested |
| ITM-019 | Item details, cast and related | Server's pages (not in desktop code) | Desktop (server page) | Desktop app | desktop/main.js (showServer) | Built, untested |
| ITM-020 | Item page main button | Play; Resume from a time or Start over; Resume named with season and episode; Read; Listen | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/HomeLook.swift | Built, untested |
| ITM-021 | Layout and feature notes on item pages | "Nothing plays from these services." notice | all | Apple app | App/ItemPages.swift | Built, untested |
| ITM-022 | Make a canvas (administrator) | Make a canvas or Make a new canvas from a film or episode; Making a canvas state; needs a server with encoding support | all | Android app | TitleAdmin.kt, ExtrasJobs.kt | Built, untested |
| ITM-023 | Mark as watched or unwatched; watch later; like | Watched set or cleared from the item; Watch later add; liking songs | all | Apple kit | WittyKit/SDUI/SDUIClient.swift, WittyKit/WittyClient.swift | Built, untested |
| ITM-024 | Mark streaming services and rent or buy | Services: Stream, Free, Free with adverts, Rent, Buy | all | Android app | net/MediaExtras.kt | Built, untested |
| ITM-025 | Media extras: canvas moving picture, intros and credits | "Moving picture" canvas loop behind title page (make one from the video, play canvases, remove canvas); "Find intros and credits"; "Skip buttons"; "Intros and credits" | iPhone, iPad, Mac, Apple TV (not Vision Pro) | Apple app | App/MediaCanvas.swift, App/MediaPages.swift | Built, untested |
| ITM-026 | Media extras: skip points and background loops | Skip points for videos; looping video behind a title; notes about background tasks (Waiting its turn, Paused, Working…, failed with fix) | all | Android app | net/MediaExtras.kt, net/TaskFollow.kt | Built, untested |
| ITM-027 | Other versions button | Director's cut or other version with resolution; opens that version | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Built, untested |
| ITM-028 | Play on another device from a title | Play on... row opens the remote device chooser for that title | all | Android app | RemoteScreens.kt, App.kt | Built, untested |
| ITM-029 | Play, resume and start over | Play; Resume (where progress exists); Play from start / Start over | all | Android app | WebPages.kt, TitleLook.kt | Built, untested |
| ITM-030 | Play, resume, and start over | "Play", "Start over" on Listening; resume position; "Play feature" on discs | all | Apple app | App/ItemPages.swift, App/ListeningViews.swift, App/DiscSections.swift | Built, untested |
| ITM-031 | Save to a collection | Pick collection the item is in; add to a collection | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/TitlePage.swift | Built, untested |
| ITM-032 | Scene pictures | Picture of a title or scene; retried twice, then "Preview not available" | all | Apple kit | WittyKit/TitlePage.swift | Built, untested |
| ITM-033 | Server task progress card | Asking your server; Working; Still being made; Started, carries on on the server; Stop where the server allows; Done; lost contact message | all | Android app | ExtrasJobs.kt | Built, untested |
| ITM-034 | Show page seasons and episodes | Season chosen; opens at the season of the next episode; "Other videos" for episodes without a season; Play or Resume S and E | all | Apple kit | WittyKit/TitlePage.swift | Built, untested |
| ITM-035 | Show page: seasons and episodes | Season list; episode list; Specials; Next episode button; episode artwork landscape cards | all | Android app | WebTitle.kt, WebPages.kt, SduiEpisodeView.kt | Built, untested |
| ITM-036 | Start a watch party from a title | Watch party row (films and episodes) | all | Android app | PartyScreens.kt | Not yet |
| ITM-037 | Technical details shown on title | Video codec names (H.264, HEVC, AV1, VP8, VP9, MPEG-1/2/4, VC-1, ProRes); audio and subtitle language names; source and file details | all | Android app | TitleLook.kt | Built, untested |
| ITM-038 | Title and detail page | Cast and crew; Also on (streaming services); trailers; "Open item page"; "Open the film" / "Open the show"; "Watch now"; "Record"; "Remind me" / "Remove reminder"; "Watch from the start" | all | Android app | net/TitlePage.kt, net/MoreInfo.kt, net/MediaExtras.kt, tv/TvMoreInfo.kt | Built, untested |
| ITM-039 | Title extras (editions, tags, studios, other versions, bonus features) | Sheet with more/save; "More about …"; "Other versions" | all | Apple app | App/ItemPages.swift | Built, untested |
| ITM-040 | Title logo | Logo shown in place of the name when the title has one | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Built, untested |
| ITM-041 | Title not found or not allowed | "This title isn't available"; "This title couldn't be loaded" with Try again and Back to library | all | Android app | WebPages.kt | Built, untested |
| ITM-042 | Trailers | Trailer list from the server; opens trailer item | all | Apple kit | WittyKit/TvMoreInfo.swift, WittyKit/TitlePage.swift | Built, untested |
| ITM-043 | Where the details came from | Credit line under synopsis; legal notice on streaming listings | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/TitlePage.swift | Built, untested |
| ITM-044 | Where to watch | Copies, other versions and streaming services offered in the server's region; Hide the code; See every offer (opens browser on phone and tablet; TV shows a code); services shown as facts, not playable | all | Android app | WhereToWatch.kt | Built, untested |
| ITM-045 | Where to watch | Groups: included with subscription, free, free with adverts, rent, buy; provider logos; offers for the region; rows left out when no key or nothing known | all | Apple kit | WittyKit/MediaExtras.swift | Built, untested |
| ITM-046 | Why this disc title was picked | "Why this title"; "How the engine decided"; "Make it the film"; "Another … to play as the film"; "Other versions" | all | Apple app | App/DiscWhy.swift | Built, untested |
| ITM-047 | Why this title (disc) | Shows what Play plays and why, and how sure the engine is; candidate versions as rows; Rank again; Ranked again; administrators can make another candidate the film | Android phone, Android tablet (TV shows the server's own disc page) | Android app | DiscWhy.kt | Built, untested |

### Search

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| SRC-001 | Empty-state guidance and result messages: "Find anything on this server", "No results", "The search didn't work" with the reason, and a legal notice on results | Messages only | all | Apple app | apple/App/ShellParts.swift | Built, untested |
| SRC-002 | Find a channel by number or name | Typed number or name; subchannels by dot or dash; number not in current set offers all channels | Apple TV, iPhone, iPad (channel picker) | Apple kit | WittyKit/ChannelSets.swift | Built, untested |
| SRC-003 | Find a song, video, artist, author in a library | "Find a song…", "Find a video or an artist…", "Find an artist…", "Find an author…", "Nobody by that name here" empty result | all | Apple app | App/MusicPages.swift | Built, untested |
| SRC-004 | Find lyrics online and "Other versions" lyrics | "Search for lyrics", "Find"; "Nothing found. Try fewer words." ; "Other versions" tab; "Lyrics saved" | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPanels.swift, App/LyricsModel.swift | Built, untested |
| SRC-005 | Search covers movies, shows, episodes, music, books and games | Search across all libraries | all | Apple app | apple/App/ShellParts.swift | Done: every library at once, under a heading for each kind (test: typing_finds_titles_and_groups_them_in_order) |
| SRC-006 | Search filters | Words (text search) combined with the library filters (Category, Type, Year, etc.) | all | Android app | WebLibrary.kt | Built, untested |
| SRC-007 | Search for other versions of lyrics online | Lists found words; timed or words-only, and how different | all | Apple kit | WittyKit/SoundLook.swift, WittyKit/WittyClient.swift | Built, untested |
| SRC-008 | Search on Apple TV: field "Titles, shows and songs" that searches as you type | Keyboard on Apple TV; Try again button on error | Apple TV | Apple app | apple/App/ShellParts.swift | Done: searches as you type, with a keyboard the app draws, the same on every television, and Try again (tests: a_television_is_typed_on_with_the_arrows_alone, a_search_that_fails_says_why_and_can_be_tried_again). Not run on a television yet |
| SRC-009 | Search page | Search box; server-drawn search page; Search by voice button where the server page offers it; Search tab (phone bottom bar, TV bar, and menu) | all | Android app | App.kt, SduiParts.kt, PhoneShell.kt, TvTabs.kt | Built, untested |
| SRC-010 | Search results grouped by library type on Apple TV | Groups by media type (from the library list); poster grid | Apple TV | Apple app | apple/App/ShellParts.swift, apple/App/TvStores.swift | Done: by what the library holds, as a poster grid, on every device (test: typing_finds_titles_and_groups_them_in_order) |
| SRC-011 | Search results split into "Shows" grid and "Everything else" grid | Poster grid; a heading only when there are shows | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellParts.swift | Built, untested |
| SRC-012 | Search screen with a text box (searches on Return/Search press, as the website's) | Phone/tablet/Vision Pro: prompt "Search your libraries…", clear button, keyboard search submit, no autocapitalisation | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellParts.swift | Built, untested |
| SRC-013 | Search songs and music videos by words | Matching words on Songs tab and music videos | all | Apple kit | WittyKit/MusicPagesLook.swift, WittyKit/MusicVideos.swift | Built, untested |
| SRC-014 | Search tab | Server's Search tab in the bottom tabs | Desktop (server page) | Desktop app | shared/data/strings.en.json (searchTab) | Done: the server's Search entry, in the bottom tabs and every other menu, opens it (test: the_menus_search_opens_the_search_and_back_leaves_it) |
| SRC-015 | Search the library | Results grouped as Films, Shows, Discs, Videos, Music, Audiobooks, Podcasts, Books, Games, Photos, Radio; anything else under Everything else | all | Apple kit | WittyKit/Browse.swift, WittyKit/WittyClient.swift | Built, untested |
| SRC-016 | Search upcoming programmes | Finds programmes coming up that match words | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/GuideRules.swift | Built, untested |

### Playback (video)

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| VID-001 | Content filters over a title (mute or skip marked scenes) | The server marks stretches (language, fright and others) with a strength and an action; the viewer turns filters on, picks the mildest strength acted on, may force mute, skip or only a note, and turns kinds off; a note says what was done | all | Server (Playback.filters) | server docs, Playback.filters | Done: More, Content filters; off until turned on, kept on the device; stretches mute or skip and say so, strength, force and kinds can be chosen (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/filters.rs mildness_and_categories_are_the_viewers_to_choose) |
| VID-002 | "How this is playing" info dialog: source file, picture, sound, subtitles, server work (nothing, very little, a lot), streaming, and reasons the video is not played directly | Read-only facts | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-003 | "How this is playing" info panel | Shows the server's explanation of the stream (summary and lines) | all | Android app | player/PlayerScreen.kt | Done: More, How this is playing shows how the server sends it and each of its reasons (test: the_page_says_how_why_and_what_the_engine_is_doing, the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner) |
| VID-004 | "How this is playing" panel: decision shown as Direct play, Rewrapped or Transcoding, with show/episode and year | Subtitle line under title | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-005 | "More" menu | Watch party (movie only, when server allows it), "Play on…" (send to another screen), "Show in 2D / Show as stored" (3D only), "Stop and leave" | all | Android app | player/PlayerScreen.kt | Built, untested |
| VID-006 | 3D film view toggle | "Show in 2D" / "Show as stored" (only when the film is 3D) | all | Android app | player/PlayerScreen.kt | Built, untested |
| VID-007 | 3D picture shown as 2D | Side-by-side or top-bottom stored pictures; option to show one eye | all | Apple kit | WittyKit/Models.swift | Built, untested |
| VID-008 | 3D video | Off; Side by side; Over-under; shown as 2D one eye or red/cyan anaglyph | all | Android app | VideoPlayer.kt | Built, untested |
| VID-009 | Audio track choice | Audio and language sheet; list in order: your language, picked lately, other tracks; search box when there are many; speaker count shown on sound tracks | all | Android app | VideoPlayer.kt, WebTitle.kt | Built, untested |
| VID-010 | Audio track choice | Menu "Audio & language" lists every sound track, the language's own track first, recently picked tracks next, then the rest; names show language, channel layout (Mono, Stereo, 5.1 style), and "Track N" when unlabelled; One track still shows its language | all | Android app | player/PlayerScreen.kt, player/TrackWords.kt, net/TrackOrder.kt, net/TrackLabels.kt | Built, untested |
| VID-011 | Audio track choice: ordered by device language and recently used; one track still shows language and speaker count | Track list (Apple TV "Audio" menu; phone "Audio" menu, "Sound track") | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-012 | Automatic quality drop when the server can't keep up | Server converts slower than playback speed: lowers the picture size (1080p, 720p, 540p, 360p ladder), or caps the speed; said in words on screen for a few seconds | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt, net/LiveAuto.kt | Built, untested |
| VID-013 | Automatic retry and network recovery | Several retries with growing wait; "Try again" and "Back" buttons when out of tries; retries as soon as the network comes back; messages for forbidden, busy, server error, lost contact, can't play here | all | Android app | player/PlaybackRules.kt, player/PlayerScreen.kt, player/VideoSession.kt | Built, untested |
| VID-014 | Back and forward 10 seconds buttons | Back 10 seconds; Forward 10 seconds | all | Android app | VideoPlayer.kt | Built, untested |
| VID-015 | Chapters and scenes panel | Current chapter; scene picture taken a quarter in; scene names "Scene N" when unnamed | all | Apple kit | WittyKit/PlayerLook.swift, WittyKit/Models.swift | Built, untested |
| VID-016 | Choose subtitle and sound tracks | Languages named (not "Unknown"); forced, hearing-impaired (SDH) and commentary marks; subtitles off first; device languages first, then recently picked; subtitle format names | all | Apple kit | WittyKit/Models.swift, WittyKit/PlayerLook.swift, WittyKit/TrackOrder.swift | Built, untested |
| VID-017 | Compact strip remote for video (horizontal scrolling keys: Top menu, Menu, Return, arrows, OK, Audio, Subtitle, Angle, Stop); wide variant also has number keys | Wide or narrow layout | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerRemote.swift | Done: for discs a strip above or below the timeline with these keys, numbers and colours on its second page; it wraps instead of scrolling (test: the_remote_has_three_styles_and_its_choice_is_kept, both_pages_of_the_remote_fit_every_window_with_no_two_keys_in_one_place) |
| VID-018 | Connection problem messages: retries automatically when the network returns; "This stopped playing, and starting it again didn't work"; Try again and Back on error screen | Try again, Back | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-019 | Control auto-hide | Hide controls after 2 s / 3.5 s / 6 s / Never; controls show on any touch and on pause | all | Android app | VideoPlayer.kt | Built, untested |
| VID-020 | Controller shortcuts | Left shoulder rewinds 10 s, right shoulder fast-forwards 10 s, X or Square or Y play/pause, A or Cross confirm, B or Circle back | Desktop, Desktop (TV mode) | Desktop app | shared/data/input-map.json, desktop/titlebar/tvmenu.js | Built, untested |
| VID-021 | Controls hide after a time | Hide after seconds of play; never | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-022 | Disc feature and bonus-feature playback choice | "Play feature", "Play title", "Play" per title | iPhone, iPad, Mac, Vision Pro | Apple app | App/DiscSections.swift | Built, untested |
| VID-023 | Dynamic range / loudness levelling for music | Off, "Each song the same", "Keep each album's balance" | all | Android app | player/SoundRules.kt | Not yet |
| VID-024 | Floating on-screen remote over the video (phone/tablet): stop and close, Top menu, Menu, Return, D-pad with Enter, Angle (video version), Audio & language, Subtitles, previous and next chapter, rewind 10 s, forward 30 s, stop, play, pause, number keys 0–9 | Drag to move; corner handle to resize (60%–160%); double-tap a handle to reset size; show or hide see-through (3 levels); fainter when controls hidden | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerRemote.swift | Built, untested |
| VID-025 | Full screen | Full screen and Leave full screen buttons; double-tap centre | Android phone, Android tablet | Android app | VideoPlayer.kt | Built, untested |
| VID-026 | Full-screen film player with on-screen controls that hide after 5 s | Controls show on OK, tap or Up/Down; hide again after 5 s while playing; Back steps down one level (menu, then controls, then leave) | Android phone, Android tablet, Android TV | Android app | player/PlayerScreen.kt | Built, untested |
| VID-027 | Full-screen picture-in-picture | Going Home or to another app shrinks a playing film into a small window (phones and tablets, not TV) | Android phone, Android tablet | Android app | MainActivity.kt, ui/Pip.kt (referenced) | Built, untested |
| VID-028 | Hardware keyboard shortcuts: Space or K play/pause; Left/Right 10 s; Page Up/Down 60 s; Home/End; Up/Down volume; M mute; I info; Shift+, and Shift+. slower/faster; F fullscreen (iOS); R remote toggle; Shift+/ shortcut list; Escape closes panel or minimises | Shortcut dialog lists all | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-029 | Info dialog "How this is playing" with technical facts about the stream | Read-only | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-030 | Keep playing in the background | Video or audio keeps playing with the window hidden, minimised or covered: the page is not throttled and the system is kept from suspending the app; stays on for 30 s after playback stops; the server page can switch it off ("Keep playing when this tab is in the background") so the page pauses like a browser tab | Desktop | Desktop app | desktop/playback.js, desktop/preload.js (background-play), desktop/main.js (awake) | Built, untested |
| VID-031 | Keep screen awake while playing | Screen stays on while picture plays (here or in mini player) | all | Android app | VideoPlayer.kt | Built, untested |
| VID-032 | Keep screen on while playing; hide system bars | Screen stays on while picture plays; bars hidden during a film and shown when leaving | Android phone, Android tablet | Android app | player/PlayerScreen.kt | Built, untested |
| VID-033 | Keyboard shortcuts | Space or K play/pause; arrows back/forward 10 s; Page Up/Down a minute; Home/End; up/down volume; M mute; I details; < and > speed; F fullscreen; R remote; Esc; ? list | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-034 | Keyboard shortcuts for playback | Space play/pause, J seek back 10 s, L seek forward 10 s, Rewind and Fast forward on remotes, arrow keys (up or down shows controls; left or right seeks while hidden) | Desktop, Desktop (TV mode) | Desktop app | shared/data/input-map.json, desktop/preload.js | Built, untested |
| VID-035 | Keyboard shortcuts sheet | Space or K play and pause; Left and Right back or forward 10 s; Up and Down volume; F full screen; M mute; R remote; I how this is playing; < and > slower or faster; ? this list; Esc mini player | Android tablet and phone with a keyboard | Android app | VideoPlayer.kt | Built, untested |
| VID-036 | Mini player | Mini player button shrinks the film to a small window inside the app (picture only); Esc key on keyboard | Android phone, Android tablet | Android app | VideoPlayer.kt | Built, untested |
| VID-037 | Mini player dock while a video is minimised: picture, title and episode, tap to reopen, play/pause, full player, stop | Dock sits above tabs | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift, apple/App/Shell.swift | Built, untested |
| VID-038 | Minimise video into a mini player dock and keep playing; Back from the player | — | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-039 | Next episode and up-next | Next episode button (in a watch party it moves everyone); Watch next / You might also like panel with Play | all | Android app | VideoPlayer.kt | Built, untested |
| VID-040 | Next episode button | Offered in the last 30 seconds or at credits that run to the end | all | Apple kit | WittyKit/MediaSkips.swift, WittyKit/PlaybackRules.swift | Built, untested |
| VID-041 | Next episode with countdown | "Next episode" button in bar when next item exists; watch-next shown 30 s before end; auto countdown of 8 s then plays next; "Play now" or "Cancel" (Cancel leaves the player) | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt | Built, untested |
| VID-042 | Next episode: offered in the last 30 seconds; countdown of 8 seconds to the next episode with Play now and Cancel; the end of an episode with nothing next stays on screen | Play now, Cancel, Next episode | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-043 | Next-episode card in the last 30 seconds or at the end: next episode, or a recommended title when none; Play and dismiss; countdown | Shown when a next item exists or recommended | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-044 | On-screen remote | Show or hide; floating or in a strip above the seek bar; keys rewind 10 s, previous minute, forward 30 s, next minute, play, pause, stop, menus and digits only for discs; transparency steps; size | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-045 | Pace notice when the server converts slower than playback | Text note for a few seconds | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-046 | Pause on leaving and on phone call | Playback pauses when app stops or a call comes in; position saved | all | Android app | player/PlayerScreen.kt | Built, untested |
| VID-047 | Phone opens videos in landscape and returns to portrait at the end or on close (not for tall videos or on iPad); Rotate to landscape/portrait button; Fullscreen button on iPad | Rotate or fullscreen toggle | iPhone, iPad | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-048 | Phone/tablet video player: tap to show or hide controls; double tap left or right third to go back or on 10 seconds; close panels with a tap | Controls auto-hide after a chosen time while playing (never while paused or a panel is open) | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-049 | Picture fit | Fit (contain) or Fill screen (cover) | all | Android app | VideoPlayer.kt | Built, untested |
| VID-050 | Picture fit or fill | Fit whole picture; fill to zoom the screen | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-051 | Picture in picture | Full-screen film keeps playing in a small window when the person goes Home or to another app; closing it stops with place kept; tapping returns to the player | Android phone, Android tablet (not TV, not from mini player) | Android app | Pip.kt, VideoPlayer.kt | Built, untested |
| VID-052 | Picture in picture and calls | Video keeps playing in picture in picture; after a call or alarm plays on only if it was playing and the app is on screen | iPhone, iPad, Mac | Apple kit | WittyKit/PlayerTouch.swift | Built, untested |
| VID-053 | Picture-in-picture on phone/tablet; allowed to start automatically from inline | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-054 | Play / pause, seek back and forward | Seek step 10 s on buttons; Left/Right or Rewind/Fast-forward keys seek (step grows with key repeat); draggable and tappable seek bar; seek bar is a slider for screen readers | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt | Built, untested |
| VID-055 | Play a video in the app's player | Resume or start over; plays from the server's chosen place; progress saved after the first few seconds | all | Apple kit | WittyKit/PlaybackRules.swift, WittyKit/Models.swift | Built, untested |
| VID-056 | Play/Pause, speed button (speed panel), quality button (quality panel when more than one), Scenes, Audio & language, Subtitles, on-screen remote toggle, Viewing settings (gear), keyboard shortcuts (?), Info ("How this is playing"), Mini player, Next episode, Back (keeps playing in mini player) | Buttons shown per stream; Remote label only when wide | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-057 | Playback failure and retry | Retries a failing stream a limited number of times; plain-word messages; token and connection recovery | all | Apple kit | WittyKit/PlaybackRules.swift, WittyKit/Problem.swift | Built, untested |
| VID-058 | Playback pauses when the app goes to the background unless in picture-in-picture; sound stops for other audio playing; phone-call interruption resumes only if it was playing | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-059 | Playback problem note | Connection note shown over the picture | all | Android app | VideoPlayer.kt | Built, untested |
| VID-060 | Playback speed | 0.5, 0.75, 1 (Normal), 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10, 12, 16 (only up to the server's maximum); "may be muted" warning above 4x | all | Android app | VideoPlayer.kt | Partly: 0.5 to 2 in steps of a quarter, kept per device (test: the_settings_sheet_chooses_sound_subtitles_and_speed_and_remembers); missing: nothing above 2, no server maximum, no muted note |
| VID-061 | Playback speed | 0.5x to 16x in steps (0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10, 12, 16), limited by server maximum; speeds above 4x marked "May be muted"; "Normal" at 1x; sound passed to a TV or receiver is decoded when speed is not 1x | all | Android app | player/PlayerScreen.kt, player/VideoFetch.kt | Partly: 0.5 to 2 in steps of a quarter, kept per device (test: the_settings_sheet_chooses_sound_subtitles_and_speed_and_remembers); missing: nothing above 2, no server maximum, no muted note |
| VID-062 | Playback speed | 0.5, 0.75, normal, 1.25, 1.5, 1.75, 2, 2.5, 3, 3.5, 4, 5, 6, 8, 10, 12, 16; list up to server's maximum speed (4 when unset) | all | Apple kit | WittyKit/PlayerLook.swift | Partly: 0.5 to 2 in steps of a quarter, kept per device (test: the_settings_sheet_chooses_sound_subtitles_and_speed_and_remembers); missing: nothing above 2, no server maximum, no muted note |
| VID-063 | Playback speed: speeds offered up to the server's maximum; faster/slower without pitch change; speed kept when the stream is replaced; note when a fast speed may be muted | Speed list (menu on Apple TV "Speed"; phone player speed control); fast speeds load further ahead | all | Apple app | apple/App/PlayerScreen.swift | Partly: 0.5 to 2 in steps of a quarter, kept per device (test: the_settings_sheet_chooses_sound_subtitles_and_speed_and_remembers); missing: nothing above 2, no server maximum, no muted note |
| VID-064 | Player error screen with message and Try again / back | — | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-065 | Player stays up after the end when there is nothing next, offering to watch something else | — | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-066 | Pointer lock for the player | Allowed only for the server's own address, so the player can lock the mouse to the video | Desktop | Desktop app | desktop/moonlight.js (permissionAllowed), desktop/main.js (setPermissionRequestHandler) | Built, untested |
| VID-067 | Quality menu | Auto; Original (with source height); each size the server offers, with the one in use marked | all | Android app | VideoPlayer.kt | Built, untested |
| VID-068 | Quality menu | Auto (server picks), Original (file as stored, with its height), then each size the server offers with its bitrate (Mbit/s or kbit/s); chosen size is reloaded from the same place | all | Android app | player/PlayerScreen.kt, net/Models.kt (QualityMenu) | Built, untested |
| VID-069 | Quality menu | Auto; Original; sizes at or below the picture's own (for example 720p) within profile limits; current choice marked | all | Apple kit | WittyKit/Models.swift | Built, untested |
| VID-070 | Quality menu: Auto, Original, or a chosen size; choosing re-requests the stream at the same place; automatic step-down to a smaller size when the server cannot keep up, with a note; or slower speed to keep up | Auto / Original / size list (Apple TV "Quality" menu) | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-071 | Remote keys for playback | Play/Pause (also X button and Space), Play, Pause, Rewind, Fast-forward, Next episode (media Next), Captions key opens Subtitles, Back/B/Escape steps back, Left/Right seek or move, Up/Down show controls, OK/A shows controls or skips intro | Android TV, Android phone (keyboard and controllers) | Android app | player/PlayerScreen.kt, shared input map | Built, untested |
| VID-072 | Resume where left off | Progress saved every 10 s; resume offered only for items at least 60 seconds in | Desktop (server page) | Desktop app | shared/data/input-map.json (progressSaveSeconds, resumeMinimumSeconds) | Built, untested |
| VID-073 | Resume where left off and start over | Resumes from saved place; "Start over" from the start (player opened with start-over flag); place saved on pause, on stop and about once a minute; not saved before a short initial span | all | Android app | player/PlayerScreen.kt, player/PlaybackRules.kt | Built, untested |
| VID-074 | Resume where you stopped; "start over" option when opening from a start-over action | Resume point saved every second while playing; start over on first start | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-075 | Rotation | Turns to landscape for video and back at end or on close (follows phone rotation); Rotate to portrait / Rotate to landscape button per video; not for tall video | Android phone, Android tablet | Android app | VideoPlayer.kt, WatchOrientation.kt | Built, untested |
| VID-076 | Scenes (chapter grid) | Grid of scene pictures (4 across), each with number, name and start time; playing scene marked; film pauses while open; OK plays from that scene | all | Android app | player/PlayerScreen.kt (ScenesGrid), player/SceneRules.kt | Built, untested |
| VID-077 | Scenes (chapters) | Scenes sheet with a picture for each scene; chapter marks on seek bar on or off; film waits while scenes are open (not in a watch party) | all | Android app | VideoPlayer.kt | Built, untested |
| VID-078 | Scenes grid (chapters with pictures and times, "Playing now" marker, current scene focused); the film waits while choosing | Apple TV only (chapters shown only when more than one) | Apple TV | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-079 | Scenes panel: scene pictures with start time, "Now playing" marker, scene number and name; picks a scene; film pauses while open and resumes on close | Two-column grid | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-080 | Screen-time stop | Playback stops with place kept when screen time runs out; can start again after | all | Android app | ScreenTimeOverlay.kt | Built, untested |
| VID-081 | Seek bar | Tap to jump (no drag); loaded and played parts shown; scene marks on the bar; seek bar on or off | Android phone, Android tablet | Android app | VideoPlayer.kt | Built, untested |
| VID-082 | Seek bar drag with chapter ticks and buffered progress; VoiceOver adjusts by 10 seconds | — | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-083 | Seek bar options | Show seek bar; show chapter marks | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-084 | Seek bar with elapsed/total time, chapter tick marks (optional), and scene name next to time when chapters exist | Seek bar on/off and chapter marks on/off in viewing settings | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-085 | Seek to a point in the film; seeking past what has loaded reopens the stream at that point | — | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-086 | Server's own player inside a page: the app's bars step aside and background music stops while it plays | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Built, untested |
| VID-087 | Server's own web player page | Server pages that play media open in the app's web view (kept to the signed-in server); game controllers reach the page; a file the page offers for saving goes to the system download manager | all | Android app | WebPlayer.kt | Built, untested |
| VID-088 | Skip by itself (intros, recaps, credits, adverts, previews) | Per-device setting on this app's "Playing on this device" row: Intros, Recaps, Credits, Adverts, Previews, Other parts someone named, What the video's own file says to skip; credits that run to the end go on to the next episode; a Skip button is shown either way | Desktop | Desktop app | shared/data/settingsmenu.json (playingHere), shared/data/strings.en.json (skipIntros, skipCredits, skipFileAuto) | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-089 | Skip intro button (appears inside the intro, skips to its end) | Button "Skip intro" | iPhone, iPad, Vision Pro, Mac, Apple TV (contextual action) | Apple app | apple/App/PlayerScreen.swift | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-090 | Skip intro, recap, adverts and credits | Skip button ("Skip intro" and the matching label) while the stretch plays; "Skipped the intro." announcement; automatic skip setting per part (intro, recap, adverts, credits) | all | Android app | SkipOverlay.kt, VideoPlayer.kt, YouPlaying.kt | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-091 | Skip intro, recap, adverts and credits | Skip intro button (from skip markers, playback intro, or on-device rules); skip credits; "Skip intro, recap and credits when the server has found them."; skip markers list; "What the video's own file says to skip"; "Skip markers" setting; skip by itself for chosen parts on this device; "I'm seeking" suppresses skip | iPhone, iPad, Mac, Apple TV, Vision Pro (button drawn per platform in MediaSkips.swift, tvOS and iOS branches) | Apple app | App/MediaSkips.swift, App/MediaPages.swift | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-092 | Skip intro, recap, adverts, credits and other marked parts | Button appears over the picture ("Skip intro", "Skip recap", "Skip adverts", "Skip credits", "Skip preview", "Skip dream sequence" or a named part); Up/OK activates it; a notice says what was skipped; each kind has its own automatic-skip setting (Recaps, Intros, Adverts, Other parts someone named, Previews, Credits, plus file-level auto) | all | Android app | player/SkipRules.kt, player/SkipTracker.kt, player/ExtrasPrefs.kt, player/PlayerScreen.kt | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-093 | Skip intro, recap, adverts, credits, previews and named parts | Button to skip each kind; kinds in a fixed order; auto-skip per kind; scene after credits gets no button; Undo after automatic skip; skip only when the film plays into the part, not after a seek | all | Apple kit | WittyKit/MediaSkips.swift | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-094 | Skip intro/credits buttons over the picture (Skip Intro style) | Shown when markers exist | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-095 | Skip recap, intro, adverts and credits automatically or by button (skip driver, enabled only when the feature is on) | Skip actions shown as contextual menu on Apple TV | all | Apple app | apple/App/PlayerScreen.swift | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-096 | Skip settings per kind | Intro, recap, credits, adverts, previews, custom parts, follow file's own choice | all | Apple kit | WittyKit/MediaSkips.swift | Done: a Skip button while a marked part plays (intro, recap, credits, adverts, previews, extra scenes, named parts), 'Skipped … Undo' for 8 s, said to a screen reader; per kind on More, Skipping: as the title says, button, by itself, or off, kept on the device (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner; video/segments.rs a_stretch_is_a_button_skipped_by_itself_or_only_a_mark_as_the_title_and_the_viewer_say) |
| VID-097 | Sound effects on media side | Audio attributes set for movie playback; other apps quiet during film; pulling out headphones pauses | all | Android app | player/PlayerScreen.kt | Built, untested |
| VID-098 | Sound shaping: equaliser presets | Presets: More bass, More treble, Clear voices, Classical, Quiet room, Speech; plus Flat/custom bands (10 bands); decibel readout | all | Android app | player/SoundRules.kt, player/SoundShaper.kt | Not yet |
| VID-099 | Speed panel (speed list, current marked, note "may be muted" above 4x) and Quality panel (rows with details) | Speed list from server maximum; quality rows | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-100 | Start, resume and start over | Play; Resume; Play from start; Start over; Back closes the player with its place kept | all | Android app | VideoPlayer.kt, App.kt | Built, untested |
| VID-101 | Stopped by screen time | Playing stops when time runs out; message with time it starts again; feature-off message | all | Apple kit | WittyKit/Household.swift | Built, untested |
| VID-102 | Stream conversion keeps up | Lowers size, then speed, then tells the viewer when the server cannot keep up | all | Apple kit | WittyKit/PaceRules (WittyKit/Models.swift) | Built, untested |
| VID-103 | Stream stalls for 30 seconds are retried; the time-up screen closes the player when screen time runs out | Automatic | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-104 | Streaming choice (device setting): saved per device, can measure connection speed to choose the stream | Streaming choice list (from the streaming gear) | iPhone, iPad, Vision Pro | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-105 | Streaming mode | Server's choice (auto); Standard; Robust | all | Android app | VideoPlayer.kt | Built, untested |
| VID-106 | Streaming mode | Server's choice; Standard; Robust (favours smooth playback on a poor link); device may time its connection first | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-107 | Subtitle choice | Off, then each subtitle track in order (your language, picked lately, others); search box when many; styled subtitle tracks drawn in the picture | all | Android app | VideoPlayer.kt | Built, untested |
| VID-108 | Subtitle choice | Menu "Subtitles": Off, then each subtitle track ordered as audio; names show language, Forced, Commentary, kind (Styled text, Pictures, Text); burned-in subtitles handled by the server | all | Android app | player/PlayerScreen.kt, player/TrackWords.kt | Built, untested |
| VID-109 | Subtitle choice: Off or any track, ordered by language and recent use | Off and track list (Apple TV "Subtitles" menu; phone "Subtitles" menu) | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-110 | Subtitle size | S / M / L / XL | all | Android app | VideoPlayer.kt | Built, untested |
| VID-111 | Subtitle text size | Small / Medium / Large / Extra large (0.8x, 1.0x, 1.25x, 1.5x); menu stays open after change | all | Android app | player/ViewPrefs.kt, player/PlayerScreen.kt | Built, untested |
| VID-112 | System Now Playing info: title, show and episode label, overview and poster art on lock screen, Control Center and Apple TV info panel | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-113 | Tap and double-tap gestures | Tap picture to show or hide controls; double-tap left or right side jumps back or forward 10 seconds; double-tap centre toggles full screen | Android phone, Android tablet | Android app | VideoPlayer.kt | Built, untested |
| VID-114 | Touch gestures on the picture | Tap shows or hides controls; quick second tap on left or right third goes back or on 10 seconds; play button alone pauses | iPhone, iPad | Apple kit | WittyKit/PlayerTouch.swift | Built, untested |
| VID-115 | Track matching on load | Server's language picked when the player's tracks match; wrong language is not guessed | all | Apple kit | WittyKit/PlaybackRules.swift | Built, untested |
| VID-116 | Track picker (audio and subtitles) as a grid of tiles with the active one ticked; Subtitles include Off | Two-column tiles | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-117 | Video dims or pauses on TV display: TV matches the film's frame rate and dynamic range (HDR10, HLG, Dolby Vision where supported) | Automatic | Apple TV | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-118 | Video fullscreen | HTML fullscreen takes the whole window (title bar hidden); window full screen also hides the bar | Desktop | Desktop app | desktop/main.js (enter-html-full-screen, layout) | Built, untested |
| VID-119 | Video player controls | Playback speed choices (limited by server max speed); skip back and forward; subtitles; audio track; picture controls | iPhone, iPad, Mac, Apple TV | Apple app | App/ItemPages.swift, App/MediaCanvas.swift (player UI in PlayerScreen.swift and VideoPlayerUI.swift, not in this sweep) | Built, untested |
| VID-120 | Video quality choice | Row "Video quality" in the server's settings (quality page) | Desktop (server page) | Desktop app | shared/data/settingsmenu.json (quality) | Built, untested |
| VID-121 | Viewing information | "How this is playing" panel: Direct play, Rewrapped, Transcoding, bit rate | all | Android app | VideoPlayer.kt | Built, untested |
| VID-122 | Viewing settings | Apply to This video or Everything; Seek bar; Chapter marks; Remote on or off; Remote style Floating or In control bar; Hide controls after (see above); Subtitle size; Picture Fit or Fill screen; 3D video Off, Side by side, Over-under; show 3D as 2D (one eye) or Red/cyan glasses; Streaming mode | all | Android app | VideoPlayer.kt | Built, untested |
| VID-123 | Viewing settings panel: apply to this video or everything; seek bar on/off; chapter marks on/off; remote on/off; remote style Floating or In control bar; hide controls after a chosen delay; picture Fit or Fill screen; streaming mode for the device; skip settings | Per-title or global scope, saved on this device | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-124 | Viewing settings per title (or global): picture fill or fit, controls hide delay, seek bar, chapter marks, on-screen remote style (floating or strip) | Stored per title or global scope | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-125 | Volume and mute | Mute / Sound on button | all | Android app | VideoPlayer.kt | Built, untested |
| VID-126 | Watch next when nothing follows | Recommendation offered after a title ends | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| VID-127 | Watch party panel in player | Party panel down the side of the picture (phone and tablet); its own Back | all | Android app | VideoPlayer.kt, PartyScreens.kt | Built, untested |
| VID-128 | Watch progress saved and marked watched past the end | Automatic | all | Apple app | apple/App/PlayerScreen.swift | Built, untested |
| VID-129 | Watch-next card: next episode, or a recommended title ("Because you watched…" or "You might also like"); Play, Dismiss; countdown text | Shown near the end | iPhone, iPad, Vision Pro | Apple app | apple/App/VideoPlayerUI.swift | Built, untested |
| VID-130 | Watch-party video timing | Seek and drift correction with the room | all | Apple kit | WittyKit/SyncPlay.swift | Built, untested |

### Playback (audio and music)

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| AUD-001 | Album art canvas (animated background) | Short looping picture behind a track; off when battery saver, data saver, metered connection, away from home, reduce motion, low memory or film playing; still artwork otherwise | all | Android app | player/CanvasRules.kt | Built, untested |
| AUD-002 | Artist information | Biographies and photos from an online source when turned on in settings | all | Android app | WebMusic.kt | Built, untested |
| AUD-003 | Audio CD in the server's drive | "An audio CD in the server's drive: play it or import it to the library." | all | Apple app | App/ModulePages.swift | Built, untested |
| AUD-004 | Audio keeps playing with the window hidden | Same as keep-playing-in-background: audible audio keeps the page running and the system awake | Desktop | Desktop app | desktop/playback.js, desktop/main.js (keepPlaying) | Built, untested |
| AUD-005 | Audiobook and podcast chapters | Chapter list; next chapter; resume at first unfinished chapter | all | Apple kit | WittyKit/MusicPagesLook.swift, WittyKit/ListeningRules.swift | Built, untested |
| AUD-006 | Audiobooks | Resume; Back 15 seconds; Forward 30 seconds; Chapters; sleep at end of chapter; Finished state | all | Android app | WebAudio.kt, WebNowPlaying.kt, ListeningScreens.kt | Built, untested |
| AUD-007 | Background audio and lock-screen controls | Background audio playback; lock-screen/Now Playing controls; Apple TV Play/Pause on remote | iPhone, iPad, Mac, Apple TV, Vision Pro | Apple app | App/Listening.swift, App/NowPlaying.swift, App/BackgroundTime.swift | Built, untested |
| AUD-008 | Background picture choice | Album art; Canvas video; Visualizer; Canvas dimmed with reason when not allowed | iPhone, iPad, Mac | Apple kit | WittyKit/MusicShow.swift, WittyKit/MediaCanvas.swift | Built, untested |
| AUD-009 | Booklet (PDF) for an album | Album booklet opened in the device's PDF reader; shared through the app's file provider only | Android phone, Android tablet | Android app | AndroidManifest.xml, res/xml/shared_files.xml | Built, untested |
| AUD-010 | Booklet and text beside album | Booklet PDF; text extras; other versions of words | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/SoundLook.swift | Built, untested |
| AUD-011 | Canvas video rules | Plays when on, not on mobile data, Low Data Mode off, server at home; not on Apple TV HD; up to 720p; MP4 or QuickTime on Apple devices | all | Apple kit | WittyKit/MediaCanvas.swift | Built, untested |
| AUD-012 | Continuous listening memory: keeps place for books and podcasts | Keeps the place per book/podcast (keepsPlace); "Chapters, highlights and notes, and the page you were on." | all | Apple app | App/Listening.swift, App/ModulePages.swift | Built, untested |
| AUD-013 | Converted audio when a track can't play directly | Server converts track; position mapped when converted; track retries or restarts | all | Android app | player/ListeningSource.kt, player/ListeningRules.kt | Built, untested |
| AUD-014 | Cover browsing | Next cover and Previous cover on album pages | all | Android app | WebMusic.kt | Built, untested |
| AUD-015 | Crossfade | Off; 2 seconds; 4; 6; 8; 12 seconds; "Also within an album" toggle (off keeps album songs running together) | all | Android app | NowPlayingPanels.kt, player/SoundRules.kt | Built, untested |
| AUD-016 | Crossfade between tracks | Fades out one track and into the next (on/off with playback, pause and move) | all | Android app | player/Crossfade.kt | Built, untested |
| AUD-017 | Equaliser | "Use the equaliser" switch; presets Flat, More bass, More treble, Clear voices, Rock, Pop, Classical, Jazz, Quiet room, Speech, Your own; ten bands from 31 Hz to 16 kHz; overall level control | all | Android app | NowPlayingPanels.kt, player/SoundRules.kt | Built, untested |
| AUD-018 | Equaliser | Flat, More bass, More treble, Clear voices, Rock, Pop, Classical, Jazz and others; ten bands 31 Hz to 16 kHz; preamp; custom | all | Apple kit | WittyKit/SoundLook.swift | Built, untested |
| AUD-019 | Equaliser for music: 10 bands, preamp, on/off; loudness levelling (volume normalisation) applied to songs as they play | Equaliser on/off, band gains, preamp, loudness levelling | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Built, untested |
| AUD-020 | Full Now Playing screen | Play and pause; Previous and Next; Back 15 seconds and Forward 30 seconds (audiobooks); Shuffle; Repeat off, Repeat all, Repeat this song; Queue; Sleep; Like; More; Volume; Speed; Lyrics; Karaoke; Visualizer; Chapters; Full screen; Collapse the player; Stop playing and close; Go to album, artist or book | all | Android app | WebNowPlaying.kt, WebAudio.kt, NowPlaying.kt | Built, untested |
| AUD-021 | Gapless and crossfade | Gapless on or off; crossfade seconds (none within albums unless asked) | all | Apple kit | WittyKit/SoundLook.swift | Built, untested |
| AUD-022 | Go to artist, album, or book from player | "Go to album", "Go to artist", "Go to book", "Watch the video" (video from audio), "Watch the video, from here when the two line up" | all | Apple app | App/MusicPlayerUI.swift | Built, untested |
| AUD-023 | Karaoke | Voice on, lower, lowest; Sing (voice off, kept for the moment); Mix sliders Voice, Background Music, Track; quick version or separated parts; key change; count-in of 3, 2, 1 or none; guide voice | all | Apple kit | WittyKit/KaraokeStems.swift, WittyKit/SoundLook.swift | Built, untested |
| AUD-024 | Karaoke key change (semitones) and speed change that keeps pitch, with a speed range 1/32 to 32 | Key in semitones; speed | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/StemPlayer.swift | Built, untested |
| AUD-025 | Karaoke mode | Voice level: Voice on, Voice lower, Voice lowest; Sing (silences the voice in one press); Mix panel with Voice, Background Music and Track levels (Hide the Mix); key up and down with Reset every level; Words sooner and Words later; 3-2-1 count-in before a line after a break | all | Android app | Karaoke.kt, NowPlayingLook.kt | Built, untested |
| AUD-026 | Karaoke mode for a song: its separate parts are fetched and played in step; mix each part's level (vocals can be turned down or off) | Limit about 400 MB of parts per song; falls back to the normal track with a message when too big or unreadable | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/StemPlayer.swift | Built, untested |
| AUD-027 | Karaoke mode: voice and music separation | Karaoke on/off; Mix panel and Voice panel; voice removal options: "As recorded", "Voice off", "Keeps the singer quietly, as a guide" (guide voice), "Takes the singer out, or puts them back"; voice presets (Presets vs Advanced); "Background Music" / "Hear the voice" / "Guide voice" toggles; key shift (Raise key / Lower key); overall level up/down; "Karaoke version" fetch on demand | iPhone, iPad, Mac, Vision Pro (karaoke stems player UI, partial on Apple TV via focusable controls) | Apple app | App/KaraokeStems.swift, App/KaraokeStemsViews.swift, App/MusicPanels.swift | Built, untested |
| AUD-028 | Karaoke preparation | Preparing shown with percent; asked again while server works; falls back to normal track if parts fail | all | Apple kit | WittyKit/KaraokeStems.swift | Built, untested |
| AUD-029 | Karaoke: separated vocals, backing and track sliders | Sliders: Voice, Background Music, Track (levels 0-1 in steps); "Sing" toggle that mutes voice; Reset; quality shown as "Separated" or "Quick version" and "Preparing a better version…" with percent; falls back to the normal track when parts can't be played or are too large | all | Android app | player/KaraokeRules.kt, player/KaraokeStems.kt, player/StemMixer.kt | Built, untested |
| AUD-030 | Key change (pitch shift in semitones) for a song while keeping its speed | Semitone shift | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Built, untested |
| AUD-031 | Like (favourite) a track | Toggle like on a track; likes loaded per library | all | Android app | player/Listening.kt (toggleLike, loadLikes) | Built, untested |
| AUD-032 | Like and unlike a song | "Add to liked songs" / "Remove from liked songs" (heart) | all | Apple app | App/MusicPlayerUI.swift, App/NowPlaying.swift | Built, untested |
| AUD-033 | Like songs | Liked songs collection; like or unlike | all | Apple kit | WittyKit/WittyClient.swift, WittyKit/Models.swift | Built, untested |
| AUD-034 | Listening and reading lists | Continue listening; Continue reading; Playing, Finished and No album states | all | Android app | ListeningScreens.kt, HomeLook.kt | Built, untested |
| AUD-035 | Listening report | Song counts as played once heard for a set time; finished when moved on by itself | all | Apple kit | WittyKit/ListeningRules.swift | Built, untested |
| AUD-036 | Loudness correction per file | Volume correction the file is tagged with | all | Apple kit | WittyKit/SoundLook.swift, WittyKit/WittyClient.swift | Built, untested |
| AUD-037 | Lyrics display | Follow along (timed, line highlighted; falls back to Read without times); Read (plain text) | all | Apple kit | WittyKit/MusicShow.swift, WittyKit/MusicLook.swift | Built, untested |
| AUD-038 | Lyrics search and correction | Search online where the server may; choose another version; nudge timing Sooner or Later in 0.25 s steps within two minutes; edit lines | all | Apple kit | WittyKit/MusicLook.swift, WittyKit/SoundLook.swift, WittyKit/WittyClient.swift | Built, untested |
| AUD-039 | Lyrics: show, follow, edit and time | Lyrics panel; tabs "Other versions" (online search), "Edit", "Tap along"; "Save"; "Start" tap-along timing; "This line starts now (N of M)"; "Undo the last one"; "Start again"; "Previous line" / "Next line"; word offset "Sooner" / "Later" / "Reset" (250 ms steps); "Marked as having no words"; "This song has no words"; "Add the words under Edit first"; "Turn on online lyrics" | iPhone, iPad, Mac, Vision Pro | Apple app | App/LyricsModel.swift, App/MusicPanels.swift, App/MusicPlayerUI.swift | Built, untested |
| AUD-040 | Mono check: reports when a song is effectively mono | Automatic check | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Built, untested |
| AUD-041 | Moving artwork behind songs and titles | "Moving artwork" on/off on this device (short silent video behind a song or title, where the server has one; stays still on battery saver) | Desktop | Desktop app | shared/data/settingsmenu.json (playingHere), shared/data/strings.en.json (canvasRow, canvasHint) | Built, untested |
| AUD-042 | Music now-playing screen | Mini bar and full player; Play/Pause; Previous; Next; "Back 15 seconds" (backSeconds); "Forward 30 seconds" (forwardSeconds); Shuffle on/off; Repeat off / Repeat all / Repeat this song; "Volume" (silent toggle); Queue or Chapters (books); "Full screen"; "Collapse the player"; "Stop playing and close"; "Close the full player" | iPhone, iPad, Mac, Vision Pro (mini bar and full player), Apple TV (Now Playing with Play/Pause on remote, see NowPlaying.swift) | Apple app | App/MusicPlayerUI.swift, App/NowPlaying.swift | Built, untested |
| AUD-043 | Music playback speed | 0.75, 1 (Normal), 1.25, 1.5, 1.75, 2, 2.5, 3 (only up to the server's maximum) | all | Android app | WebNowPlaying.kt | Built, untested |
| AUD-044 | Music playback speed | Speeds 0.75x, 1x, 1.25x, 1.5x, 1.75x, 2x; cycles; speed kept for audiobooks separately from music; pitch kept with speed change; pitch shifts by semitones for key shift | all | Android app | player/ListeningRules.kt, player/Listening.kt, player/SoundRules.kt | Built, untested |
| AUD-045 | Music playback speed | 0.75, normal, 1.25, 1.5, 1.75, 2, 2.5, 3 up to server maximum | all | Apple kit | WittyKit/MusicLook.swift | Built, untested |
| AUD-046 | Music player with background playback and system media controls | Plays with screen off and app left (foreground service); notification and lock-screen controls; Back 15 s and Forward 30 s buttons; media keys and headphone buttons; voice assistant control | all | Android app | player/ListeningService.kt, player/Listening.kt | Built, untested |
| AUD-047 | Music videos | Music videos tab; Home shelf of newest; Watch the video from a song at same place when lined up; song link on video card | all | Apple kit | WittyKit/MusicVideos.swift | Not yet |
| AUD-048 | Music videos library | Music videos grouped by artist, with "On its album" links | all | Android app | MusicVideosLook.kt | Built, untested |
| AUD-049 | Now Playing bar | Mini bar with Previous, Play or Pause, Next; Open Now Playing; Show the full player; Collapse the player; Volume | all | Android app | WebAudio.kt | Built, untested |
| AUD-050 | Now playing screen | Album art, Canvas video or visualizer behind it (choice remembered); queue; sleep timer; speed; lyrics; Sound panel | iPhone, iPad, Mac | Apple kit | Built, untested |
| AUD-051 | Play all my music | Every song in a random order | all | Apple kit | WittyKit/WittyClient.swift | Built, untested |
| AUD-052 | Play on another device | "Play on another device" (Play on button) | all | Apple app | App/MusicPlayerUI.swift | Built, untested |
| AUD-053 | Playback speed | Speed choices shown as a picker "Playback speed"; "Speed …" label cycles speed; limited by server max speed; words for each speed (ListeningRules.speedWords) | iPhone, iPad, Mac, Vision Pro, Apple TV | Apple app | App/MusicPlayerUI.swift, App/NowPlaying.swift, App/Listening.swift | Built, untested |
| AUD-054 | Playlists and likes | Add to a playlist; New playlist; Add to liked songs / Remove from liked songs; Like / Liked; Start a station from a song | all | Android app | WebMusic.kt, WebNowPlaying.kt | Built, untested |
| AUD-055 | Previous track behaviour | Previous goes to the start of this track first, unless just begun | all | Apple kit | WittyKit/ListeningRules.swift | Done: in the first seconds Previous goes back an entry, after that it starts the track again (test: previous_goes_back_an_entry_in_the_first_seconds_and_restarts_after_that) |
| AUD-056 | Queue | Queue sheet; Play next; Add to the queue; Repeat the queue / Repeat this one; Stop and clear the queue; Save queue; Move up and down in a queue | all | Android app | WebMusic.kt, NowPlaying.kt, WebNowPlaying.kt | Built, untested |
| AUD-057 | Queue | Play now, Play next, Add to queue; jump to a queue entry; remove an entry; move an entry up or down | all | Android app | player/Listening.kt, player/ListeningRules.kt | Built, untested |
| AUD-058 | Queue and repeat | Queue in added order; play next; shuffle keeps the playing track first; repeat off, all, or one; remove; move; "N to come" summary | all | Apple kit | WittyKit/ListeningRules.swift, WittyKit/MusicLook.swift | Built, untested |
| AUD-059 | Queue: view, reorder, remove, clear | Queue list with move up, move down, remove each track; "Clear what's to come"; "Add to queue" / "Play next" / "Plays next"; "Play newest"; "Save the queue as a playlist"; "Start over" | all | Apple app | App/NowPlaying.swift, App/MusicPlayerUI.swift, App/ListeningViews.swift | Built, untested |
| AUD-060 | Read the album booklet and book chapters | "Read the words, or the album's booklet"; "Chapters" for books; "Close the lyrics" | all | Apple app | App/MusicPanels.swift, App/MusicPlayerUI.swift | Built, untested |
| AUD-061 | Resume or start over for books and podcasts | Books and podcasts carry on from saved place; songs start over; Resume and Start over offered | all | Apple kit | WittyKit/ListeningRules.swift | Built, untested |
| AUD-062 | Resume place for audiobooks and podcasts | Place kept for long items (audiobooks, podcasts); not kept for songs; listened-time counted after 5 s | all | Android app | player/ListeningRules.kt, player/Listening.kt | Built, untested |
| AUD-063 | Show mode: album art vs canvas vs visualizer vs lyrics vs karaoke | Art choice: Album art, Canvas video, Visualizer; Lyrics, Karaoke, Read tabs; "Behind the words" | iPhone, iPad, Mac, Vision Pro | Apple app | Built, untested |
| AUD-064 | Shuffle and repeat | Shuffle on/off; repeat cycles through repeat modes | all | Android app | player/Listening.kt | Built, untested |
| AUD-065 | Sleep timer | Turn it off (shows stop time); In 15 minutes; In 30 minutes; In 45 minutes; In 1 hour; In 90 minutes; After this song (At the end of this chapter for audiobooks) | all | Android app | WebNowPlaying.kt | Built, untested |
| AUD-066 | Sleep timer | Pause at a clock time, or at the end of the current track; cancels when set again | all | Android app | player/Listening.kt (sleep, sleepAfterThis; choices are picked in UI files outside this list) | Built, untested |
| AUD-067 | Sleep timer | Off; minutes (choices via SleepChoices, e.g. preset minute values); "after this one" (afterThis); "Turn it off"; Cancel; "Sleep: after this one" label | iPhone, iPad, Mac, Vision Pro, Apple TV | Apple app | App/Listening.swift, App/NowPlaying.swift, App/MusicPlayerUI.swift | Built, untested |
| AUD-068 | Sleep timer | In 15, 30, 45, 60 or 90 minutes; After this song (or end of chapter for books and podcasts) | all | Apple kit | WittyKit/MusicLook.swift | Built, untested |
| AUD-069 | Song lyrics timing labels | Lyrics shown as "Timed", "Words only" or "No words" (instrumental) | all | Android app | net/Models.kt | Built, untested |
| AUD-070 | Sound settings: crossfade, gapless, ReplayGain, equaliser, volume levelling | Gapless toggle ("No gaps: start the next song right as this one ends"); Crossfade choice (seconds, with words); "Also within an album" crossfade toggle; ReplayGain mode choice (SoundSettings.Leveling); "Use the equaliser" toggle; equaliser Preset choice plus "Your own" custom; decibel readout per band; "Volume leveling" | iPhone, iPad, Mac, Vision Pro (sound panel is iOS/visionOS path; Apple TV has its own panel) | Apple app | App/MusicPanels.swift, App/SoundEngine.swift (outside this sweep) | Built, untested |
| AUD-071 | Sound visualiser: a live spectrum of what is heard | Spectrum display | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Partly: the heard sound drives the module's effects, only behind the proven flash guard (test: nothing_is_handed_out_to_draw_without_the_guards_proof, the_flash_guard_holds_back_a_strobe_on_the_gpu); missing: a stream that can't be followed (HLS, Opus, with an engine other than the app's own) gets a moving pattern, said plainly; with no graphics card nothing is drawn |
| AUD-072 | Spatial and sound visualiser | Visual bars follow the sound (Spectrum and VisualizerLevels) | all | Android app | Partly: the heard sound drives the module's effects, only behind the proven flash guard (test: nothing_is_handed_out_to_draw_without_the_guards_proof, the_flash_guard_holds_back_a_strobe_on_the_gpu); missing: a stream that can't be followed (HLS, Opus, with an engine other than the app's own) gets a moving pattern, said plainly; with no graphics card nothing is drawn |
| AUD-073 | Start a station from a song | "Start a station from this song" / "Start a station from this"; "There isn't enough here yet to make a station from this song" | all | Apple app | App/MusicPlayerUI.swift, App/MusicPages.swift | Built, untested |
| AUD-074 | Station from a song | Songs like the chosen one, that one first | all | Apple kit | WittyKit/WittyClient.swift | Built, untested |
| AUD-075 | Synced lyrics | Lyrics panel with words that follow the song (tap a line to seek); Sooner and Later nudges (a quarter second each); "Tap along" timing with Start again, Undo the last one, Timing saved; Fix lyrics (search under another name, or add your own); Search for lyrics; Other versions; Lyrics saved on the server (your own) used first; .lrc file beside a song used first; "This song has no words" | all | Android app | NowPlayingPanels.kt, NowPlayingLook.kt | Built, untested |
| AUD-076 | Visualizer | Styles: Bars, Waves, Drift; "Style changes by itself" every 15 seconds, every minute, every 2 minutes, or Off (stays on one style) | all | Android app | Built, untested |
| AUD-077 | Visualizer | Effects: 17 classics plus Aurora Rings, plus Bars, Waves, Drift; change every 15 s, minute, 2 minutes or stay on one; calm mode System, On, Off; intensity and speed; colours from effect or theme accent; shows with the player or not | all | Apple kit | Built, untested |
| AUD-078 | Visualizer effects and calm mode | Visualizer picker: effect (Bars fallback until full effects update), colour choice, calm mode choice, shuffle-every interval (Off / N s / N min); "Canvas video: on/off" toggle; "More visualizer styles"; "Intensity and speed"; "Calm mode"; visualizer off if server disabled | iPhone, iPad, Mac, Vision Pro, Apple TV | Apple app | Built, untested |
| AUD-079 | Vocal reduction for a song (lowers the singer in the mix), keeping bass and air | Amount of vocal cut (karaoke-style) | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/SoundEngine.swift | Built, untested |
| AUD-080 | Voice settings for karaoke | As recorded; nine voices (female, mid, low, each high, medium or low); Advanced groups of controls; reset | all | Apple kit | WittyKit/VoiceFx.swift | Built, untested |
| AUD-081 | Voice settings for the singer: low cut, bass, presence, air, compressor (threshold, ratio, make-up gain), doubling, echo (time, feedback, mix), room reverb (room sizes), pan; separate music bass, treble and pocket tone | Each effect off by default; bypassed when off | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/StemPlayer.swift | Built, untested |
| AUD-082 | Volume leveling | Off; per track; per album | all | Apple kit | WittyKit/SoundLook.swift | Built, untested |
| AUD-083 | Volume leveling (ReplayGain) | Off; Each song the same; Keep each album's balance | all | Android app | NowPlayingPanels.kt, player/SoundRules.kt | Built, untested |

### Live TV

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| LTV-001 | "We'll be right back" slate shown in the preview between programmes, with the next programme named | Automatic | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-002 | Add a channel to a set from the guide (existing set or a new set with just that channel) | Sheet listing your editable sets, or new set | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| LTV-003 | Channel details sheet | Opens from a programme: "This programme" or "The whole day"; Watch channel now; Watch from the start (catch-up, if kept); Watch alternative channel; Remind me / Reminder set; Record this; Record every airing; Add to set | Android TV | Android app | tv/TvSheets.kt, tv/TvMoreInfo.kt | Built, untested |
| LTV-004 | Channel logos in the guide (server logos; shown when the look allows) and channel accent colour; locked channels marked | Logos on/off per look | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-005 | Channel number entry | Digits and dot or dash for subchannels (for example 4.1) | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/InputRules.swift | Built, untested |
| LTV-006 | Channel problem pages | Won't open or stopped; encrypted; no tuner free; ways forward offered each time | all | Apple kit | WittyKit/TvProblemPage.swift | Built, untested |
| LTV-007 | Channel seek and time-shift | Left/Right back or forward within what the server keeps; seek back to a past moment on a library channel by starting over | Android TV | Android app | tv/LiveTv.kt, net/TimeShift.kt | Built, untested |
| LTV-008 | Channel sets | All channels; Favourites; own custom sets; source sets; group sets; picker sections; set shared with every profile (administrators) | all | Apple kit | WittyKit/ChannelSets.swift | Built, untested |
| LTV-009 | Channel sets: choose which channels the guide shows (set picker lists sets with channel counts, "Shared" tag; the choice is remembered on this TV) | Set list per server and account | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| LTV-010 | Channels per page | Page size choice; "Previous page" / "Next page" buttons when paged | Android TV | Android app | tv/TvGuide.kt, net/GuideRules.kt | Built, untested |
| LTV-011 | Day jump: Now, earlier/later jumps, half an hour earlier or later, Today, Tomorrow, then the next 14 days by weekday | Day list | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-012 | Dock of guide controls | Shortcuts row (toggle on or off, remembered): Look, Day, Channels, Filter, Recordings, Record, More info, Help; colour keys: Red/Green = day back/forward, Yellow = next set, Blue = find channel | Android TV | Android app | tv/TvGuideDock.kt, tv/TvGuide.kt | Partly: the module's guide controls can't be hidden and remembered; the dock works, and the colour keys do what the guide page declares |
| LTV-013 | Edit a set's channels: search all channels by name or number, toggle each, reorder with up/down, remove | Channel search; channel count | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| LTV-014 | Edit channel lineup (admin) | Opens "Edit channels" on server page from the Channels menu (admins only) | Android TV | Android app | tv/TvGuide.kt | Built, untested |
| LTV-015 | Edit channel sets | Rename; add or remove channels; move set up or down; cycle to next or previous set with remote; names must be unique | all | Apple kit | WittyKit/ChannelSets.swift | Built, untested |
| LTV-016 | Empty and error states with action | "No channels yet" (admins told how to make channels, others asked to contact server owner); "Try again" on guide load failure; "No favourites yet: hold Select on a channel" | Android TV | Android app | tv/TvGuide.kt | Built, untested |
| LTV-017 | Failure screen with actions | "Try again", "Watch <other channel> instead", "Next channel", "Back to the guide", "Watch live" (from start) | Android TV | Android app | tv/TvChannel.kt | Built, untested |
| LTV-018 | Favourite a channel (hold to make favourite, star marker); favourites set | Star toggle with confirmation message | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-019 | Filter and search the guide | Search the schedule by programme words (a search narrows rows; "Show every channel again" clears); "Show only these in the guide" | Android TV | Android app | tv/TvGuide.kt, tv/TvFind.kt | Built, untested |
| LTV-020 | Find a channel and go to a channel by its number (Go to channel sheet, number entry) | Number field; channel search shows first 60 | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| LTV-021 | Find a channel: search by name or number; show only matching channels in the guide, or show every channel again | Filter on/off | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| LTV-022 | Go to channel by number or name | Digit keys on remote dial a channel number after a short pause; Find a channel by number or words; "Go to channel N"; not-found message offers "Show all channels" or "Stay here" | Android TV | Android app | tv/TvGuide.kt, tv/TvFind.kt | Built, untested |
| LTV-023 | Guide actions for the highlighted programme: Watch full screen, Watch from the start (catch-up where allowed), Start over and Open the show/film (recorded titles), Record, Favourite (star), channel up/down, More info, Day | Buttons shown by what the programme allows | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-024 | Guide channel sets | Pick a set (All channels, Favourites, own sets, shared sets, sources, groups); Previous/Next set; Find a set; New set; Edit sets (rename, move up or down, delete); set remembered per server and account | Android TV | Android app | tv/TvSets.kt, net/GuideSets.kt, tv/TvGuide.kt | Partly: the module's set pages offer no Delete button, and the guide has Next set but no Previous set |
| LTV-025 | Guide dock (controls row): Look, Day, Channels, Filter, Recordings (profile permitting), Record (profile permitting), Legend; colour keys A–D on teletext-style looks | Look choices (7 looks); coloured keys on receiver/teletext/box looks | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-026 | Guide gap and back-soon pages | Channel's own "back soon" slate; gaps shown | all | Apple kit | WittyKit/GuideRules.swift, WittyKit/ServerPages.swift | Built, untested |
| LTV-027 | Guide hero panel for the highlighted programme: channel number, logo, name; title, sub-title, year, genre, rating and HD/ATSC/clear tags; "when" with progress bar and time left; next programme; description; encryption and notices | Looks change layout (modern, receiver, listings, cinema, outline, teletext, box, compact) | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-028 | Guide keeps the channel you just watched in the middle and returns to it after watching | Automatic | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-029 | Guide look (themes) | Modern, Classic (cable box), Satellite (receiver), Teletext, Newspaper (listings), Big picture (preview first), Outline, Compact, Custom; "Automatic" follows dark mode | Android TV | Android app | tv/TvStyle.kt, net/TvLook.kt | Built, untested |
| LTV-030 | Guide messages: no channels yet (admin prompt to make channels from library or add tuner/IPTV); "No favourites yet: hold Select…"; "No channels match…"; toast after actions | Messages | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-031 | Guide paging | All channels in one list, or pages of a chosen size (choices include all) | Apple TV, iPhone, iPad | Apple kit | WittyKit/ChannelSets.swift | Built, untested |
| LTV-032 | Guide paging: page of 25, 50, 75 or 100 channels, or all channels in one list | Page sizes 25, 50, 75, 100, All | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| LTV-033 | Guide paging: previous/next page buttons when paging is on | Page size 25, 50, 75, 100 or all | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-034 | Guide preview | Preview of highlighted channel (or last watched, or off); preview sound on/off; preview size Small / Medium / Large / Extra large / Huge | Android TV | Android app | net/TvLook.kt, tv/TvGuide.kt, tv/TvGuideHero.kt | Built, untested |
| LTV-035 | Guide search, Go to channel by number (channel not in current set offers to show all channels), filter by words, sets, and Channels menu (Sets, Find, Go, Edit channels) | Sheets | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-036 | Half-hour and day movement | Half an hour earlier / later; "Now"; quick jumps "Tonight 8 PM", "Tomorrow 8 PM", "Tomorrow morning"; Day list of 15 days (Today, Tomorrow, then day names) | Android TV | Android app | tv/TvGuide.kt, net/GuideRules.kt | Partly: no "Tomorrow 8 PM" jump on the module's day page (Tonight and each day's morning, afternoon and evening are there) |
| LTV-037 | Hold Select menu on a cell | More about this; The whole day; Watch now; Watch from the start; Remind me or Remove the reminder; Record this; Record every airing; Add to or Remove from favourites; Add to set; Take out of set | Android TV | Android app | tv/TvGuide.kt (CellMenu) | Partly: "Take out of set" is in the set editor, not in the programme's menu |
| LTV-038 | Last channel remembered and go back | Last channel (LastChannel) resumed | Apple TV, iPhone, iPad | Apple app | App/LiveTv.swift | Built, untested |
| LTV-039 | Live audio and subtitle tracks | Menu: Audio, Subtitles, Quality; "Automatic" or chosen track | Android TV | Android app | tv/TvChannel.kt, tv/LiveTvTracks.kt | Built, untested |
| LTV-040 | Live channel stops when leaving the guide for Home | Automatic | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-041 | Live picture guard | Silences sound while picture stands still and recovers | Android TV | Android app | tv/LiveGuard.kt | Built, untested |
| LTV-042 | Live preview of the highlighted channel in a small window beside the guide: picture, sound on/off, smaller/larger size, watch full screen, hide preview, "Show preview" when off; preview options: off, highlight, or last watched | Sizes stepped between named sizes | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-043 | Live quality (automatic step) | Steps 1080p, 720p, 540p, 360p, auto goes down when link stalls and up after room; notice "change of quality" | Android TV | Android app | net/LiveAuto.kt, tv/LiveTv.kt | Built, untested |
| LTV-044 | Live quality Auto | Starts at a step the device settled on; steps down on stalls, up when room; manual size choice | all | Apple kit | WittyKit/LiveAuto.swift | Built, untested |
| LTV-045 | Live TV channel guide and channel playback | Channel label shown; "TV guide"; "On TV now"; channel states: starting, error messages "This channel can't be played right now.", "This channel didn't start in time. Try it again in a moment." | Apple TV, iPhone, iPad (guide on Apple TV is #if os(tvOS) only) | Apple app | App/LiveTv.swift, App/BrowseViews.swift | Built, untested |
| LTV-046 | Live TV limits | Live TV hidden for profiles whose limits turn it off; channels allowed or hidden per profile | all | Android app | ScreenTimeOverlay.kt, ProfileSettings.kt | Built, untested |
| LTV-047 | Live TV on Apple TV without a web guide | Guide drawn natively; editors show a card with the QR address to use on a computer or in a browser | Apple TV | Apple kit | WittyKit/TvLevels.swift | Built, untested |
| LTV-048 | Live TV tab and tuner settings | Live TV tab; server's Live TV and tuners settings; antenna, cable and internet TV channels; channels made from this server's libraries; recording rules (permission "Recording Live TV") | Desktop (server page) | Desktop app | shared/data/strings.en.json (liveTvTab, limitsTunerChannels, feature_recordings), shared/data/settingsmenu.json (liveTv) | Built, untested |
| LTV-049 | Long-press / context menu on a guide programme: Watch now, Watch from the start, Remind me or Remove the reminder, Record this, Record every airing, Add to favourites or Remove, Add to set | Menu items shown by what the channel and programme allow | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-050 | Manage my channel sets: New set, Edit (name, channels, share with everyone on this server if allowed), move sets up/down, Delete (confirm; shared sets vanish for everyone) | Limits on number of sets and channels per set | Apple TV | Apple app | apple/App/TvSets.swift | Partly: the module's set pages offer no Delete button; new, rename, channels, sharing and order work |
| LTV-051 | More-info sheet for a TV programme: Watch now, Watch from the start, Record, Remind me / Remove reminder, Open its item page, Add to / Remove from Watch later, open a person's page, play a trailer, other airings (channel) | Action buttons; result messages ("Recording…", "Added to Watch later") | Apple TV | Apple app | apple/App/TvMoreInfoView.swift | Partly: Watch later and trailers are on the title's own page, not on the programme's |
| LTV-052 | Per-profile Live TV controls: Live TV on/off, channels made from this server's libraries, antenna/cable/internet TV channels | Three toggles, dependent on Live TV being on | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| LTV-053 | Picture stall guard | Sound silenced while picture stands still; seek to put it right | all | Apple kit | WittyKit/LiveAuto.swift | Built, untested |
| LTV-054 | Play/Pause on the remote in the guide starts watching the highlighted channel | Remote button | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-055 | Programme guide grid | Channels as rows, half-hour columns; highlight moves cell by cell; past either edge moves time; "Now" line; Day -/+ keys; Previous/Next page | Android TV | Android app | tv/TvGuide.kt, tv/TvGuideGrid.kt | Built, untested |
| LTV-056 | Programme more info | Logo, title, times, description, actions (watch, record, remind, from start, watch later, open), cast and crew, where to watch, trailers, other airings | Apple TV, iPhone, iPad | Apple kit | WittyKit/TvMoreInfo.swift | Partly: trailers, Watch later and where to watch are on the title's own page, not on the programme's |
| LTV-057 | Programme reminders | "Remind me" / "Remove the reminder" on guide cells, sheets and banner; a reminder alert fires when a programme starts; "Tell me when this starts" | Android TV | Android app | tv/TvGuide.kt, tv/TvSheets.kt, tv/TvStores.kt (TvReminders) | Built, untested |
| LTV-058 | Record a programme | Minutes of padding before and after (No padding, 1 min before, 5 min after); cancel; delete file (administrators) | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/Notes.swift, WittyKit/GuideRules.swift | Built, untested |
| LTV-059 | Record a series | Keep all or newest N; skip episodes already recorded; record on any channel the show is on; options changeable | all | Apple kit | WittyKit/ChannelSets.swift | Built, untested |
| LTV-060 | Record confirm options for a programme: Record this, Record every airing, Remind me | Confirmation dialog | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-061 | Recording a programme | Record this (one airing); Record every airing (series); options: Recordings to keep (Keep all, Keep the newest 1, 2, 3, 5, 10, 20), Start early and End late (None, 1, 2, 5, 10, 15, 30, 60 min), New episodes only, Any channel, not only this one | Android TV | Android app | tv/TvRecordOptions.kt, net/GuideSets.kt | Built, untested |
| LTV-062 | Recordings | Recordings screen on TV (finished recordings) | Android TV | Android app | TvRoute.kt | Built, untested |
| LTV-063 | Recordings and series from live TV | Recordings page; "This programme is no longer kept, so it can't be watched from the start." | Apple TV, iPhone, iPad | Apple app | App/LiveTv.swift, App/AppModel.swift | Built, untested |
| LTV-064 | Recordings list | Recordings (Series section and list); "More info"; Remove from list (keeps file); Cancel recording or Keep recording; Delete file (admin only, finished files); conflict warning "No tuner will be free when this starts"; rules listed with Change and stop | Android TV | Android app | tv/TvRecordings.kt | Built, untested |
| LTV-065 | Recordings list | Statuses scheduled, recording, done, failed, cancelled; file size; More info | all | Apple kit | WittyKit/GuideRules.swift | Partly: cancelled recordings aren't listed |
| LTV-066 | Remind me / remove reminder on a programme; reminded programmes marked in the grid | Toggle | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-067 | Reminders | Comes up before a programme starts and stays after it starts | all | Apple kit | WittyKit/GuideRules.swift | Built, untested |
| LTV-068 | Start over and back to live on a channel | Start over (channels that keep a stream), Back to live, Watch live; "Skip break" for ad breaks on start-over streams | Android TV | Android app | tv/TvChannel.kt, tv/LiveTv.kt, net/TimeShift.kt | Built, untested |
| LTV-069 | Start over and time-shift | Start over the programme on now; breaks skipped; rewind further than the stream keeps; back to live | all | Apple kit | WittyKit/TimeShift.swift | Built, untested |
| LTV-070 | Tracks chosen on TV live | Automatic or chosen track per channel | Android TV | Android app | tv/LiveTvTracks.kt | Built, untested |
| LTV-071 | TV guide | Guide on the whole screen (TV); TV guide tab in the phone bottom bar; Live TV tab in TV top bar; channels with on-now programmes | all | Android app | TvRoute.kt, TvTabs.kt, PhoneShell.kt | Built, untested |
| LTV-072 | TV guide grid | Half-hour columns; gaps and short programmes drawn as cells; time window moves; jump to Tonight 8 PM or Tomorrow morning; go back and forward through the schedule | all | Apple kit | WittyKit/GuideRules.swift | Built, untested |
| LTV-073 | TV guide grid (Apple TV): channels as rows, programmes across by time, time header, Earlier/Later edges move the time by half an hour, page up and down through channels | Half-hour steps; now line with current time | Apple TV | Apple app | apple/App/TvGuide.swift | Built, untested |
| LTV-074 | Watch a channel | Live player; Watch full screen; live picture changes when quality changes; back leaves to the guide | all | Android app | TvRoute.kt, WebPlayer.kt, App.kt | Built, untested |
| LTV-075 | Watch a channel full screen | Watch channel now; Channel up / down; Next channel; Back to the guide; Play/Pause twice for live | Android TV | Android app | tv/TvChannel.kt, tv/PlayPause.kt, tv/LiveTv.kt | Built, untested |
| LTV-076 | Watch banner | Shows what is on and next, progress, what a library channel is really playing | all | Apple kit | WittyKit/ServerPages.swift | Built, untested |
| LTV-077 | Watch from the start (catch-up) | Programme that has started on a channel that keeps enough history | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/TvMoreInfo.swift | Built, untested |

### Photos

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| PHO-001 | Photo and video download to this device | Server page may save what the server sends (http, https or its own generated files); anything else is refused and logged; Downloads permission per profile | Desktop | Desktop app | desktop/main.js (will-download), desktop/guards.js (downloadAllowed), shared/data/strings.en.json (feature_downloads) | Partly: a page of the server in the web view may save a file from the server only, to Downloads (test: a_saved_file_never_replaces_one, for the saving); missing: no test of a photo or video saved, no per-profile check of its own |
| PHO-002 | Photo libraries | Photos library tab (TV) and menu entry; photo view is drawn by the server's page | all | Android app | TvTabs.kt, WebLook.kt | Partly: a photo opens full screen in the app's own viewer (test: a_photo_opens_full_screen_and_the_arrows_go_to_its_neighbours); the library itself is a page of the server's; missing: no test draws a photo library page |
| PHO-003 | Photo viewer on Apple TV: full-screen photo, Left/Right to move through the library's photos | Left/Right arrows | Apple TV | Apple app | apple/App/TvViews.swift | Done: the same viewer; Left and Right on a remote move through the library; not tried on an Apple TV (test: a_photo_opens_full_screen_and_the_arrows_go_to_its_neighbours) |
| PHO-004 | Photo viewing | Photo pictures shown; Apple TV shows photos itself; on iPhone and iPad the server's page | all | Apple kit | WittyKit/ServerPages.swift, WittyKit/WittyClient.swift | Done: the app's own viewer on every device (test: a_photo_opens_full_screen_and_the_arrows_go_to_its_neighbours) |
| PHO-005 | Photo viewing with neighbours | Photo page with the photos around it; "Moving pictures" | Apple TV, iPhone, iPad, Mac | Apple app | App/MediaCanvas.swift, App/AppModel.swift | Done: the native viewer (/photo/<item>, ?in=album): the picture at screen size, sharper once zoomed, neighbours by keys and swipes, fit, zoom, pan, info panel, slideshow; tried on the made-up server only (test: a_photo_opens_full_screen_and_the_arrows_go_to_its_neighbours, an_album_has_its_own_neighbours, a_photo_zooms_pans_and_fits_and_asks_for_a_sharper_picture_once_zoomed) |
| PHO-006 | Share links | Server's share-link settings; links open a photo, video or album without signing in; per-profile permission | Desktop (server page) | Desktop app | shared/data/strings.en.json (feature_sharing), shared/data/settingsmenu.json (shareLinks) | Not yet |

### Books and comics

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| BOK-001 | Book reader with chapters, notes and page position | Chapters; Notes (highlights, notes); "Play this book"; "Comics and manga, a page or a spread at a time."; "Pages with thumbnails and your notes." | all | Apple app | App/ModulePages.swift, App/ListeningViews.swift, App/MusicPages.swift | Partly: a book opens in the reader view a module provides (/read/<item>), over the view bridge's reader calls (test: a_book_opens_in_the_reader_the_server_names, a_book_is_opened_by_the_view_that_reads_it, a_readers_calls_are_for_the_book_it_is_open_on); missing: no reader of our own, so Apple TV gets a message; not tried with a real reader view |
| BOK-002 | Books library | Books library (Books, Authors, Most books); continue reading row | all | Android app | MusicLook.kt, HomeLook.kt | Not yet |
| BOK-003 | Books tab and book ratings | Book age limits per kind; no book reader in the desktop code | Desktop (server page) | Desktop app | shared/data/strings.en.json (kind_book) | Not yet |
| BOK-004 | Podcasts library | "Follow a podcast"; "Your podcasts will live here"; "Ask whoever runs this server to follow some shows."; "Follow a podcast from this library's ⋯." | all | Apple app | App/MusicPages.swift | Not yet |
| BOK-005 | Read books in the server's reader | EPUB, CBZ (comics) and PDF open in the server's web reader; progress kept | iPhone, iPad, Mac (Apple TV: no web view) | Apple kit | WittyKit/Models.swift, WittyKit/ServerPages.swift | Partly: as the row above; the server decides which view reads which format (test: a_book_is_opened_by_the_view_that_reads_it); missing: no test with a real reader, nothing on Apple TV |
| BOK-006 | Reader | Opens a book or comic in the server's reader page (Route to reader) | all | Android app | App.kt | Partly: as the row above, on Android too through its web view (test: a_book_opens_in_the_reader_the_server_names); missing: no test of the web view itself |
| BOK-007 | Resume reading | Last place kept; most recently read book first in lists | all | Apple kit | WittyKit/Models.swift | Partly: the reader view's progress call reaches the server, which keeps the place (test: the_readers_calls, that the call is allowed); missing: no test of resuming, nothing about list order |

### Games

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| GAM-001 | Battery level and controller battery are passed to game pages (numbers only) | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Built, untested |
| GAM-002 | Battery level for controllers and device | "Battery N%" chips for controllers and this device; low-battery notice once; "Low" wording at a fifth or less | all | Android app | games/GameBattery.kt | Built, untested |
| GAM-003 | Console eras and media | Era, years and media (cart, pocket, disc) from server or built-in table | all | Apple kit | WittyKit/GameShelves.swift, WittyKit/Games.swift | Built, untested |
| GAM-004 | Controller battery display | Battery shown per controller and this device; low warnings once | all | Apple kit | WittyKit/Batteries.swift | Built, untested |
| GAM-005 | Controller lights | Game sets light; off or brightness | all | Apple kit | WittyKit/GameStream.swift | Partly: set on Android, Mac, iPhone, iPad and Apple TV (untested); missing: Linux and Windows |
| GAM-006 | Controller mapping profiles | Standard layout mapping with profile over it; dead zone; press point; stick as D-pad; turbo buttons repeat while held; profile per controller | all | Apple kit | WittyKit/GamePad.swift, WittyKit/Games.swift | Built, untested |
| GAM-007 | Controller motion sensors | Game can read motion; sent up to 60 times a second | iPhone, iPad, Apple TV (controller dependent) | Apple kit | WittyKit/GameStream.swift, WittyKit/GameStreamV2.swift | Built, untested |
| GAM-008 | Controller rumble | Two motors (heavy low, light high) strength and length | all | Apple kit | WittyKit/GameStream.swift | Built, untested |
| GAM-009 | Controllers and button mapping | Controller map per console; quick-save and fast-forward shortcuts on pad; Player 1..N seats; "Connect a controller to play. Back opens the menu" | all | Android app | games/GamePad.kt, games/GameInput.kt, games/GameData.kt | Built, untested |
| GAM-010 | Controllers settings | Controllers row (only when games are on) | Desktop (server page) | Desktop app | shared/data/settingsmenu.json (controllers) | Built, untested |
| GAM-011 | Game background picture | Picture behind the controller screen | all | Apple kit | WittyKit/Games.swift | Built, untested |
| GAM-012 | Game connection modes | Stream over WebSocket or WebRTC; tries in order, waits 8 s (WebRTC), 12 s (WebSocket) or 45 s for a slow server before the next | all | Apple kit | WittyKit/GameModes.swift, WittyKit/GameTransport.swift | Built, untested |
| GAM-013 | Game controller input | Connected controller; "A controller"; Home, Options and Start/Select handling; "Press Select" and "Press Start" prompts | iPhone, iPad, Apple TV, Vision Pro | Apple app | App/GameInput.swift | Built, untested |
| GAM-014 | Game controllers | Controllers reach the game page; a controller counts as one on TV; a plugged-in controller stays out of a phone's page | all | Android app | WebPlayer.kt | Built, untested |
| GAM-015 | Game details page | Play or Resume; Start over; Start with default settings (safe mode); Favourite (add or remove); More for this game; Read more / Show less; Other versions (chips); facts: Released, Year, Developer, Publisher, Players, Series, Genres; Refresh game details | all | Android app | games/GamePage.kt | Built, untested |
| GAM-016 | Game invites | Game links open a game or an invite to join | all | Android app | App.kt | Built, untested |
| GAM-017 | Game library and shelf | Sort: A to Z, Newest first, Oldest first, Highest rated, Recently added; Favourite toggle ("Add to favourites" / "Remove from favourites"); "Hold OK" hint on Apple TV; "Play now"; "Pulls it out"; "Plays it" | all (Apple TV focus; phones and tablets touch) | Apple app | App/GamesViews.swift, App/GameShelfRows.swift, App/GamePage.swift | Built, untested |
| GAM-018 | Game library with shelves | Shelves: Continue playing, Consoles, Recently added, Favourites, Most played; sort options: Highest rated, A to Z, Newest first, Oldest first, Recently added; Home / Consoles / Search tabs on TV | all | Android app | games/GameLibrary.kt, games/GameData.kt | Built, untested |
| GAM-019 | Game limits | Games tab hidden when the profile's limits turn games off | all | Android app | ScreenTimeOverlay.kt | Built, untested |
| GAM-020 | Game machinery: console cores | Console and core state; "Needs setting up"; "Yours on {console}"; cores installed on the server | all | Apple app | App/GameMachinery.swift | Partly: "Install a core" opens the exact core’s page (untested); the rest is the server’s page, not proven |
| GAM-021 | Game moments and save states from the server | Moment list: "This moment"; "Delete this moment?"; "Press and hold to delete it" | iPhone, iPad, Apple TV | Apple app | App/GamePage.swift | Built, untested |
| GAM-022 | Game on other device as player seat | Seat taken by another device message; take a seat | all | Android app | games/GameTransport.kt, games/GameData.kt | Built, untested |
| GAM-023 | Game page | "About this game"; "More for this game"; "Made for two"; "Ready on your server"; "Not on this server"; "Install a core" ("It needs a core for this console"); "This console can't play here yet."; "Uses the server's graphics card" / "needs a graphics card this server doesn't have"; "Defaults only: no cheats and no patches" option | all | Apple app | App/GamePage.swift | Partly: "Install a core" opens the exact core’s page (untested); the rest is the server’s page, not proven |
| GAM-024 | Game page actions | Play; Resume; Start over; load a save slot; safe start (defaults only, no cheats or patches); accept an invite; join a friend's game as a player | all | Apple kit | WittyKit/Games.swift, WittyKit/GamesAPI.swift | Built, untested |
| GAM-025 | Game preparation | Archived game being unpacked, with progress | all | Apple kit | WittyKit/Games.swift, WittyKit/GamesAPI.swift | Built, untested |
| GAM-026 | Game problems with retry | "Try again" / "Resume"; "Start with default settings"; messages: core missing, BIOS missing, needs graphics card, server busy, cannot be reached, signed out, game saved, connection lost | all | Android app | games/GamePlayer.kt, games/GameData.kt, games/GamesApi.kt | Built, untested |
| GAM-027 | Game server pages (web) | Web game page for iPhone/iPad (WebPlayerView); "This server's address can't be used for a game."; "Opens the offers page in the browser" | iPhone, iPad, Mac, Apple TV has none | Apple app | App/GameShelfRows.swift, App/AppModel.swift | Built, untested |
| GAM-028 | Game settings | Settings resolved per level, with limits | all | Apple kit | WittyKit/Games.swift | Built, untested |
| GAM-029 | Game sharing with invites | Invite code and join for multiplayer seats | all | Android app | games/GamePlay.kt (GameStart invite, join) | Built, untested |
| GAM-030 | Game video stream (WebRTC) | Stream video from server; fallback "Trying another way of sending the picture" | iPhone, iPad, Apple TV, Vision Pro (not Mac) | Apple app | App/GameWebRTC.swift | Built, untested |
| GAM-031 | Game-play controls and touch layout | Touch controls arranged per shape: phones upright or sideways, tablets upright or sideways, computers, TVs; Face buttons together, Screens together, Swap screens, Save and quit, Save a moment, Rewind, Reset the game, Change disc, Memory cards, Button hints; default layout reset | Desktop (server page) | Desktop app | shared/data/strings.en.json (wpArrangeTouch, wpLayoutReset, wpShapeDesktop) | Partly: swap screens, screen layouts, face buttons together, button hints (untested); missing: memory cards, screens together |
| GAM-032 | Games home shelves | Each console a shelf; games shown as cases, cartridges or spines; shelf chosen per device (Cases, Cartridges, Shelf); letter dividers | iPhone, iPad, Mac, Apple TV | Apple kit | WittyKit/GameShelves.swift | Built, untested |
| GAM-033 | Games library and game settings | Games tab with All games; "No games here yet" empty state; Game settings row (only when games are on) | Desktop (server page) | Desktop app | shared/data/strings.en.json (gamesTab, gamesAll, gamesNone), shared/data/settingsmenu.json (gameSettings) | Built, untested |
| GAM-034 | Games library sorts | Title; newest; oldest; rating; date added; made-for-two shelf | all | Apple kit | WittyKit/GamesAPI.swift | Built, untested |
| GAM-035 | Games on someone's own PC | Plays in the server's web page on iPhone and iPad (Moonlight app as fallback); Mac starts desktop Moonlight; Apple TV starts the game on the PC and says what to do next; wake the PC | iPhone, iPad, Mac, Apple TV | Apple kit | WittyKit/Rigs.swift, WittyKit/ServerPages.swift | Built, untested |
| GAM-036 | Games per console and search | Consoles page (tile per console); search games in a library | all | Android app | games/GameLibrary.kt | Built, untested |
| GAM-037 | Games tab (WittyPlay) | Games library in couch mode; game page; Play; Open WittyPlay (TV); games-all; Return To Server in the game frame | all | Android app | GamesRoute.kt, TvTabs.kt, App.kt | Built, untested |
| GAM-038 | In-game menu | Resume; Save; Load; Quick save; Quick load; Fast forward / Normal speed; Controllers (players and connection); Show touch / Hide touch (touch screen); Change disc (multi-disc); Connection; Leave the game / Save and quit | all | Android app | games/GamePlayer.kt, games/GamePlay.kt | Built, untested |
| GAM-039 | Join a multiplayer game | "Join a game" and "Multiplayer" (marked "Coming later" on the server) | Desktop (server page) | Desktop app | shared/data/strings.en.json (wpJoinGame, wpMultiplayerLater) | Built, untested |
| GAM-040 | Loading and cancel | Shows progress steps (getting ready, starting console, connecting, waiting for first picture); "Cancel" while loading; longer-wait notes | all | Android app | games/GamePlayer.kt, games/GamePlay.kt | Built, untested |
| GAM-041 | On-screen touch controls | Layout with D-pad, face buttons, sticks, shoulder buttons; can be moved, sized and hidden; on TV, remote is for menus only | Android phone, Android tablet | Android app | games/GameTouchControls.kt, games/GameTouch.kt, games/GameData.kt (Placement) | Built, untested |
| GAM-042 | Picture layout | Fit; fill the screen; quarter turns; aspect from the game | all | Apple kit | WittyKit/GameStream.swift | Built, untested |
| GAM-043 | Picture stream modes | Automatic (recommended), WebRTC (lowest latency), WebSocket with H.264, WebSocket with JPEG (most compatible) | all | Android app | games/GameStream.kt, games/GameWebRtc.kt, games/GameTransport.kt | Built, untested |
| GAM-044 | Play a game on a PC | Play asks the server which way works: Play in this app instead, or Open in Moonlight instead; Get Moonlight; How to set up Moonlight (steps, hideable); wake-up signal sent; "nothing here can reach this PC" message | all | Android app | RigGame.kt | Built, untested |
| GAM-045 | Play a game on a PC through Moonlight | Asks the Moonlight app (if installed) to stream a game from a game PC, or to pair with a PIN (four digits); finds Moonlight on Windows, /Applications on macOS, PATH or Flatpak on Linux; one launch per two seconds; refuses any other request | Desktop | Desktop app | desktop/moonlight.js, desktop/main.js (moonlight-launch, moonlight-status) | Built, untested |
| GAM-046 | Play game in player (console emulator) | Start, Select and pause to open menu; Game menu pages: main, save, load, controllers, reset, quit; "Save state", "Load state", "Quick save" (slot number set in settings), "Quick load"; slots 1 to 99; "Reset the game?"; "Save and quit"; "Show touch controls" / "Hide touch controls" (touch controls hide while a controller is connected); controller profiles (on website); stick and stylus input; Siri Remote as player 1; Back to the game | iPhone, iPad, Apple TV, Mac (macOS uses separate view), Vision Pro | Apple app | App/GamePlayer.swift, App/GameInput.swift, App/GameTouch.swift, App/GameMachinery.swift | Built, untested |
| GAM-047 | Play games in a web-hosted PC app | Moonlight (separate app) used to play on a PC; the app asks for it | Android phone, Android tablet | Android app | net/Moonlight.kt, AndroidManifest.xml (queries) | Built, untested |
| GAM-048 | Ports and players | Up to four players (more when the console takes them); controllers joined as player; multitap; Four Score-style adapters | all | Apple kit | WittyKit/Games.swift | Built, untested |
| GAM-049 | Resume choice | Resume as the main button with Start over beside it; or play resumes; or play starts over | all | Apple kit | WittyKit/Games.swift | Built, untested |
| GAM-050 | Save slots | Automatic save slot written when a game stops; named slots for saving; some slots only for loading | all | Apple kit | WittyKit/Games.swift | Built, untested |
| GAM-051 | Save slots and save moments | Save or Load (Choose a slot / Choose a save); Quick save and Quick load; moments: Before you loaded, Before starting over, Moment N; "Play from here"; Delete for good (confirm) | all | Android app | games/GamePlay.kt, games/GamePage.kt, games/GamePlayer.kt | Built, untested |
| GAM-052 | Server game links (Play, Resume, Start over, save slots) open in the app's own game player instead of the web page | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Built, untested |
| GAM-053 | Shortcuts held with Select | Menu (Start and Select together); fast forward and rewind held; slow; quick save; quick load; pause; advance; screenshot | iPhone, iPad, Mac, Apple TV | Apple kit | WittyKit/GamePad.swift | Built, untested |
| GAM-054 | Sound delay limit | Most sound that may wait before some is dropped | all | Apple kit | WittyKit/GameStream.swift | Built, untested |
| GAM-055 | Sound latency setting | Latency choice for game sound | all | Android app | games/GameStream.kt (soundLatencySeconds), games/GameMedia.kt | Built, untested |
| GAM-056 | Touch controls layout and editing | On-screen pad: stick, buttons, stylus, touch ink (edge/hit colours); "console's own layout" option; "Touch controls" toggle | iPhone, iPad, Vision Pro | Apple app | App/GameTouch.swift | Built, untested |
| GAM-057 | Touch controls on phone and tablet | Layout per orientation (portrait or landscape); buttons, D-pad, stick; saved positions; stylus on touch-screen consoles | iPhone, iPad | Apple kit | WittyKit/TouchControls.swift | Built, untested |
| GAM-058 | TV remote and keyboard mapping | Remote keys and keyboard keys mapped to game buttons from console defaults | all | Apple kit | WittyKit/GamePad.swift | Built, untested |
| GAM-059 | WittyPlay games frame over the app on iPhone and iPad: opens the games home or one games library; a game plays in the app's game player; leaving closes it and returns to the app; Back button and retry on error | Opens at home or a chosen library | iPhone, iPad, Vision Pro | Apple app | apple/App/WittyPlayFrame.swift | Built, untested |

### Downloads and offline

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| DLD-001 | Cache cleared on sign-out or profile change | Everything kept is removed | all | Apple kit | WittyKit/SDUI/SDUICache.swift | Built, untested |
| DLD-002 | Download messages | "This download only works in a web browser" note; "This device can't save downloads" note | all | Android app | WebPlayer.kt | Done: said in the app's own words when a download is refused: no room, turned off for the profile, no server, the server can't convert it (test: there_is_no_room_for_what_is_too_big, a_profile_that_may_not_keep_downloads_is_told) |
| DLD-003 | Downloads from the server | Saved as a file through the system's own download (no save dialog from the app); server page only | Desktop | Desktop app | desktop/main.js (will-download) | Done, differently: a title is kept in the app's own folder to play with no server, never in the person's own folders (test: a_title_comes_into_a_file_of_the_apps_own_and_is_still_there_after_a_restart) |
| DLD-004 | Downloads page | Downloads entry in the menu (phone and tablet only) | Android phone, Android tablet | Android app | App.kt | Done: the list of what is kept (size, progress, pause, resume, cancel, play, delete, room used and free) on every device, from the server's menu entry or /downloads (test: a_download_is_paused_resumed_and_deleted_with_buttons_that_name_the_title, the_servers_menu_entry_opens_the_list) |
| DLD-005 | Files the server sends to keep are saved to the app's folder (visible in Files), with a "Saved" confirmation | Alert "is in this app's folder in Files" | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Done, differently: kept in the app's own folder and played from the Downloads list, not shown in Files (test: a_title_is_kept_from_its_page_and_played_when_the_server_is_away) |
| DLD-006 | Offline mode | Not in this code: nothing plays without the server | all | Android app | — | Done: nothing plays without the server except what was kept on the device (test: a_title_is_kept_from_its_page_and_played_when_the_server_is_away) |
| DLD-007 | Offline mode | None in the desktop code; reconnects when the server is lost | Desktop | Desktop app | desktop/main.js (did-fail-load) | Done: with no server the app opens on the Downloads list, asks again every 30 s and on Try again (test: with_nothing_kept_and_no_server_the_app_still_opens_on_the_list_and_signing_in_is_one_press_away) |
| DLD-008 | Offline pages | Last good page kept on disk and shown when the network is down; asked again with its tag so unchanged pages cost nothing | all | Apple kit | WittyKit/SDUI/SDUICache.swift, WittyKit/SDUI/SDUIClient.swift | Built, untested |
| DLD-009 | Remove sign-in and downloads for a server | "Removes its sign-in and downloads from this device" | all | Apple app | App/ConnectViews.swift, App/ForgetServerModel.swift | Done: removing a server takes its sign-in and downloads, with Undo for a while first (test: removing_a_server_forgets_what_was_kept_for_it, removing_all_servers_can_be_taken_back_and_otherwise_stands, one_account_cannot_see_or_play_anothers_and_forgetting_a_server_lets_go_of_its_files) |
| DLD-010 | Save a file from a server page | Download links from the server's pages save through the system download manager (signed-in server's own addresses only); notification when done | all | Android app | WebPlayer.kt | Partly: built, untested; part is missing (see LEFT list) |
| DLD-011 | Save a song's file | Download file action for a track (via the server's file address) | all | Android app | NowPlayingPanels.kt | Built, untested |
| DLD-012 | Share log to a file | Connection check's details saved as "WittyMediaClient connection check.txt" in Documents, through a Save dialog | Desktop | Desktop app | desktop/main.js (connect-check-save) | Done, differently: Save as a file writes in the app's own folder and shows it; phones use the share sheet (test: the_log_is_reached_from_settings_read_copied_and_filtered_and_back_returns_to_where_it_was) |
| DLD-013 | Top Shelf list of recent items on Apple TV | Top Shelf written and cleared when signing out or forgetting a server | Apple TV | Apple app | App/ForgetServerModel.swift | Not yet |

### Remote and casting

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| RMT-001 | "Move it to this device" brings what another device is playing here at the same place and stops it there | Button when the device is playing a playable item | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-002 | "Play on another device" hands the current video or music to another device with its queue | Action in the Apple TV player menu and the phone/tablet player's More menu; video or music source | all | Apple app | apple/App/RemoteHub.swift | Built, untested |
| RMT-003 | "Playing on other devices is turned off" message with the admin's setting note | Message only | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-004 | Apple TV refuses remote arrow keys from another device (cannot move its own highlight) | Message: "This Apple TV can't move its highlight from another device." | Apple TV | Apple app | apple/App/RemoteFocus.swift | Built, untested |
| RMT-005 | Apple TV remote navigation | Focus navigation; Play/Pause on remote; remote section rows; Menu button; "Press to select"; "Press to drop"; "Press to pick up" | Apple TV | Apple app | App/Kit.swift, App/LayoutEditor.swift, App/NowPlaying.swift, App/GamesViews.swift | Built, untested |
| RMT-006 | Casting (AirPlay, Chromecast) | None found in the desktop code | Desktop | Desktop app | none | Not yet |
| RMT-007 | Casting (Chromecast or AirPlay) | Not found in this code | — | Android app | — | Not yet |
| RMT-008 | Commands a device accepts from other devices: play a queue (music or video), pause, resume, stop, seek to a position or by offset, next, previous, volume, mute, choose audio track, choose subtitle (or Off), playback speed | Refused with a reason when not available (e.g. nothing more that way, no such sound track) | all | Apple app | apple/App/RemotePlayers.swift | Built, untested |
| RMT-009 | Control this device from another device | Other devices can play, pause, stop, seek, next, previous, volume, mute, audio, subtitles, speed and navigate (Apple TV keys); owner can switch remote control on or off; profile can be refused it | all (phones and tablets touched, not steered) | Apple kit | WittyKit/RemoteProtocol.swift, WittyKit/Models.swift | Built, untested |
| RMT-010 | Controlled device obeys commands from other devices (play, pause, seek, change audio/subtitles, etc.) and reports its state back; refusals explained on screen | Commands refused with a reason when not possible on this device | all | Apple app | apple/App/RemoteDevice.swift | Built, untested |
| RMT-011 | Controller view of devices | Lists devices on the account, connected first then by name; what each is playing; progress; speed choices 0.25 to 4; kind icon | all | Apple kit | WittyKit/RemoteProtocol.swift | Built, untested |
| RMT-012 | Device stays reachable in the background only while music or picture-in-picture video plays (iOS); otherwise it shows as disconnected for half a minute | Automatic (iOS behaviour) | iPhone, iPad, Vision Pro | Apple app | apple/App/RemoteHub.swift | Built, untested |
| RMT-013 | Gaming PC streaming: "Play here" (in-app web player), "Play in your browser" (Mac), "Open in Moonlight" (Mac, game-streaming app), "Start on <PC name>" (starts the PC), "Wake <PC name>" when the PC supports waking, "Check again", steps to set up the streaming app, link to get the free streaming app | Setup steps listed; a notice when not ready; install link (not on Apple TV) | iPhone, iPad, Vision Pro, Mac, Apple TV (view only) | Apple app | apple/App/RigViews.swift | Built, untested |
| RMT-014 | Let other devices control this device: on/off switch (default on), stored on this device; when off, this device leaves the remote list | On / Off | all | Apple app | apple/App/RemoteHub.swift | Built, untested |
| RMT-015 | Let other devices control this one | Setting on this device ("Let other devices control this one"), on until turned off; remote can play, pause, seek, change track, speed, navigate | all | Android app | player/RemoteHub.kt, player/RemoteDevice.kt, player/RemotePlayers.kt | Built, untested |
| RMT-016 | Let others control this device | "Let others control" switch (letOthersControl) | all | Android app | YouPlaying.kt | Built, untested |
| RMT-017 | Pair an Apple TV from the phone | Code on TV or PIN on TV; "Enter the code on your TV"; "Type this code on your TV" | iPhone, iPad, Mac | Apple app | App/PairApprove.swift, App/PairDevice.swift | Done: a signed-in app approves another device by typed or scanned code with its PIN, or makes a code to type on it (test: a_signed_in_device_approves_the_code_of_another, approving_takes_the_pin_and_a_wrong_one_says_so, a_scanned_code_of_another_device_is_approved_when_signed_in, a_signed_in_device_makes_a_code_to_type_on_another) |
| RMT-018 | Play on another device | Play on... sends what plays here, or a title, to another device (handed over at its place) | all | Android app | RemoteScreens.kt, App.kt | Built, untested |
| RMT-019 | Play on another device: list other signed-in devices (name, owner, status line, online/offline) and start the current video or music there ("Play here") or move what is playing here to it ("Move here", stops it here) | Offline devices greyed for about half a minute; queue carried if the other device supports it | iPhone, iPad, Vision Pro, Mac, Apple TV | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-020 | Play on another screen | "Play on…" from More menu; sends the playing video to another device; "Stop here" on source device | all | Android app | player/RemoteHub.kt, net/remote/RemoteTarget.kt | Built, untested |
| RMT-021 | Play-on button on the video player (icon) and on title pages ("Play on…" in a menu on a compact row) and "Play on…" on the music player's More menu | Shown only when remote control is on for this account | iPhone, iPad, Vision Pro, Apple TV, Mac | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-022 | Queue on a remote device: list of the queued titles, tap to jump, "playing now" marker | Shown only when more than one item is queued | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-023 | Remote audio track and subtitle choice menus; subtitles can be turned Off | Track list from the other device | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-024 | Remote button in the player | Remote button shown in the player; Remote style Floating or In control bar | all | Android app | VideoPlayer.kt | Built, untested |
| RMT-025 | Remote command failures | Words for refused commands, from the device's reason or the server's | all | Apple kit | WittyKit/RemoteProtocol.swift | Built, untested |
| RMT-026 | Remote control of navigation keys | Navigate keys sent to the device (arrow, Home, back, media) | all | Android app | player/RemotePlayers.kt | Built, untested |
| RMT-027 | Remote control of this device | Settings row "Remote control" (native): "Let other devices control this one" (phones, tablets or browsers can play, pause, skip or lower volume here) | Desktop | Desktop app | shared/data/settingsmenu.json (remoteControl), shared/data/strings.en.json (letOthersControl) | Built, untested |
| RMT-028 | Remote control offered only when the server enables it and this profile may use it; this device appears to other devices with its name and platform (phone, tablet, Apple TV) | Device name; platform phone/tablet/TV; media kinds and features limited to what the server accepts | all | Apple app | apple/App/RemoteHub.swift, apple/App/RemoteDevice.swift | Built, untested |
| RMT-029 | Remote control pad: directional pad (Up, Down, Left, Right, Select), Back, Home, Menu, Play/Pause; on phone/tablet a swipe surface and tap to select | Keys: up, down, left, right, select, back, home, menu, playpause | iPhone, iPad, Vision Pro, Mac, Apple TV | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-030 | Remote control panel | Device status ("Playing …", "Paused: …", "Loading …", "Nothing playing", "Not connected"); commands with errors such as "Sign in again", "feature turned off", "device is busy" | all | Android app | player/RemoteController.kt, net/remote/RemoteRules.kt, net/remote/RemoteTarget.kt | Built, untested |
| RMT-031 | Remote control screen for another device: title and poster, status (Playing, Paused, Buffering, Not connected, Nothing playing), who owns it | Shows "Playing something" when hidden from this account | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-032 | Remote for one device | Transport (play, pause, seek); volume steps with Mute or Sound on; tracks; speed; keys on TV; touch pad on touch screens | all | Android app | RemoteScreens.kt | Built, untested |
| RMT-033 | Remote keys accepted from another device: Back, Menu (close the player or panel, else go back, else Home), Home, Play/Pause; arrow keys drive the Apple TV focus, or in a video Left/Right skip back/forward 10 seconds and Select plays or pauses | Keys: back, menu, home, playpause, left, right, up, down, select | all | Apple app | apple/App/RemotePlayers.swift | Built, untested |
| RMT-034 | Remote playback speed menu | Speed list from RemoteLook.rates; current marked | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-035 | Remote seek: drag a position bar, with elapsed and total time | Slider on phone/tablet/Mac; progress strip on Apple TV | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-036 | Remote transport: Play/Pause, Stop, Back 10 seconds, Forward 10 seconds, Previous and Next (when queue) | Capability-dependent buttons | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-037 | Remote volume: mute/unmute; slider on phone/tablet, Quieter/Louder keys on Apple TV (10% steps) | Volume 0–100% | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-038 | Remote-control settings for a device: presets for start position, audio and subtitle track carried into a command-started video | — | all | Apple app | apple/App/RemoteHub.swift | Built, untested |
| RMT-039 | Reports this device's state to controllers (screen, status, position, duration, speed, volume, mute, track lists, queue) | Automatic, rate-limited | all | Apple app | apple/App/RemotePlayers.swift | Built, untested |
| RMT-040 | Send an item to a device (cast) | Play a queue from an index with a chosen start place and track | all | Apple kit | WittyKit/RemoteProtocol.swift | Built, untested |
| RMT-041 | Settings rows: "Let other devices control this one" switch (Apple TV: a button), "Remote control" (opens the devices list), "Watch party" row | Remote controls only shown when remote control is available | all | Apple app | apple/App/RemoteViews.swift | Built, untested |
| RMT-042 | TV remote keys | Up, Down, Left, Right, Select, Home, Menu, Back and volume keys | Android TV | Android app | RemoteScreens.kt | Built, untested |
| RMT-043 | Your remote devices | You, Remote control: every device the account may steer; open each remote | all | Android app | RemoteScreens.kt, YouScreens.kt | Built, untested |

### Watch together

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| WTG-001 | Accept or decline a party invitation | Accept / decline a room invite | all | Android app | player/RemoteHub.kt | Built, untested |
| WTG-002 | Host controls: make another person host, remove a person from the party, change "Everyone can play, pause and seek" and "Wait for everyone" | Per-person menu (Make host, Remove) | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-003 | Invite people from this server to the party (listed as Invite / Invited) | Only when the host can list profiles | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-004 | Join a party | Type the code (letters and digits, capitals, spaces and dashes ignored; two halves shown); join from list of rooms invited to or already seated in | all (Apple TV uses a code pad) | Apple kit | WittyKit/SyncPlay.swift, WittyKit/InputRules.swift | Built, untested |
| WTG-005 | Join a party by typed code or from the list of open parties; sitting back down in a party after the app was closed (seat kept about two minutes) | Join by code or by room | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Built, untested |
| WTG-006 | Join a party by typing its code (letters and numbers, length set by server; Apple TV uses an on-screen letter pad) or from "Your watch parties" (Go back in / Join) | Code boxes; wrong-code shake | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-007 | Join a watch party | Join by code or invitation | all | Android app | PartyScreens.kt | Built, untested |
| WTG-008 | Leave a party; the host can end it for everyone | Leave; End party (host only) | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Built, untested |
| WTG-009 | Leave or end a party | Leave (seat kept for two minutes); host or administrator ends it for everyone; party over messages | all | Apple kit | WittyKit/SyncPlay.swift | Built, untested |
| WTG-010 | Leave party; End party for everyone (host, with confirmation) | Confirmation dialog | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-011 | Party control | Host only, or everyone can play and pause | all | Apple kit | WittyKit/SyncPlay.swift | Built, untested |
| WTG-012 | Party ends for everyone when it is over; the closing reason shown | Message from the server | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Built, untested |
| WTG-013 | Party invitations | Invitation banner over any screen with Accept and Decline | all | Android app | PartyScreens.kt | Built, untested |
| WTG-014 | Party members and queue | Members list with "You"; queue of items with next up | all | Apple kit | WittyKit/SyncPlay.swift | Built, untested |
| WTG-015 | Party panel | People list; Queue; How it runs (host settings); Leave; End for everyone; Go back in | all | Android app | PartyScreens.kt | Built, untested |
| WTG-016 | Party playback rules | Host setting: Everyone can play, pause and seek, or only the host; Wait for everyone (pauses for anyone still loading, up to 15 seconds) | all | Android app | PartyScreens.kt | Built, untested |
| WTG-017 | Party players keep in step: clock sync, small speed nudges and jumps when far behind; players pause and play together; a stall waits for others | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Built, untested |
| WTG-018 | Party queue | Play now; Move up; Move down; Take out; Previous; Next; Play on another device | all | Android app | PartyScreens.kt | Built, untested |
| WTG-019 | Party queue: tap an item to jump to it (host or allowed viewers); "Watch this in the party" adds the current title | Queue list with playing-now marker | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-020 | Party room screen: large party code with Copy (phone/tablet), people with Host and You badges and their state, drift line ("In step" or seconds behind/ahead) | Copy the code button | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-021 | Party steers this player: playback follows the party's position, and a player that drifts is pulled back; leaving the party is announced | Drift shown for the room panel | all | Apple app | apple/App/RemoteHub.swift | Built, untested |
| WTG-022 | Party sync | Players follow the server's clock; small drift nudged, large drift jumped; waits for members still loading; member states ready, loading, buffering, lagging, away, blocked | all | Apple kit | WittyKit/SyncPlay.swift | Built, untested |
| WTG-023 | Start a watch party | From a film or episode: start one, with a name (optional) | all | Android app | PartyScreens.kt | Built, untested |
| WTG-024 | Start a watch party | From a title or from an episode with the rest of its season as the queue; party code shown | all | Apple kit | WittyKit/SyncPlay.swift | Built, untested |
| WTG-025 | Start a watch party from a title: name it, everyone can play/pause/seek (or host only), wait for everyone when someone stalls; whole-season option that queues the rest of the season | Switches: Everyone can play/pause/seek; Wait for everyone; Carry on with rest of season | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-026 | Start a watch party from a title: party shared with people on the same server; the host's play, pause, seek, speed and next are followed by everyone | Start options via SyncStart (see party views) | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Built, untested |
| WTG-027 | Viewers without control are told only the host can do this; a viewer's own play/pause/seek is sent to the party when allowed | "Only the host can do that" notice | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/WatchParty.swift | Built, untested |
| WTG-028 | Watch parties turned off | Message when turned off for the profile or the server | all | Android app | PartyScreens.kt | Built, untested |
| WTG-029 | Watch parties turned off message (administrator setting) | Message only | all | Apple app | apple/App/WatchPartyViews.swift | Built, untested |
| WTG-030 | Watch party | Start a watch party from More menu (movies only); join; host or guest; play/pause/seek sync across people; "Catching up" and "Loading"/"Buffering" status; "Leave" with "You left the watch party"; "Stay in step" follows room; "Can't watch this one" when account can't watch | all | Android app | player/WatchParty.kt, net/syncplay/*.kt, player/PlayerScreen.kt | Built, untested |
| WTG-031 | Watch party | Settings row "Watch party" (native) on the server's sharing page, when parties are on | Desktop | Desktop app | shared/data/settingsmenu.json (watchParty) | Built, untested |
| WTG-032 | Watch party button on the player (people icon, filled when in a party, shows member count) and on title pages | Shown only when the server supports watch parties and the item is playable | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/RemoteViews.swift | Built, untested |
| WTG-033 | Watch party from the player's menu (Apple TV "Watch party" item) | Opens the party sheet | Apple TV, iPhone, iPad | Apple app | apple/App/RemoteHub.swift | Built, untested |
| WTG-034 | Watch party panel | Panel beside the picture (party list, members, leave) | all | Android app | ui/PartyPanel (referenced from player/PlayerScreen.kt) | Built, untested |

### Settings

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| SET-001 | Activity (background tasks) | Tasks by library; pause, resume, cancel, retry; finished tasks (all or only failed) | all | Apple kit | WittyKit/ServerPages.swift, WittyKit/WittyClient.swift | Built, untested |
| SET-002 | Appearance: looks and themes | Built-in themes: default, midnight, cinema, evergreen, oled, light, paper, contrast, aeroday, aeroaurora, aeromeadow, aerosunset, cable, satellite, teletext; own imported themes by name (up to 26 MB); look choice; "Choose another server" | all | Apple app | App/AppearanceViews.swift, App/LookKit.swift | Built, untested |
| SET-003 | Apple TV colour choice by swatches suited to each colour kind (backgrounds, text, borders, accents), plus "The theme's" to clear | Preset swatches per kind (background, text, border, accent) | Apple TV | Apple app | apple/App/PersonalColoursView.swift | Built, untested |
| SET-004 | Automatic skip choices | Per kind: Recaps, Intros, Adverts, Other parts someone named, Previews, Credits; file-level auto skip | all | Android app | player/ExtrasPrefs.kt, player/SkipRules.kt | Built, untested |
| SET-005 | Automatic theme follows device | Theme set to Automatic follows device light or dark | all | Android app | YouScreens.kt, App.kt | Built, untested |
| SET-006 | Away from home (From away screen) | Settings row, when reaching this server away from home is possible: shows how it is reached now, state Ready / Not set up / Off, the device's name on the server's list; Stop connecting away from home (asks first) or Connect away from home again | Desktop | Desktop app | shared/data/settingsmenu.json (away), desktop/main.js (awayInfo, awayChoice) | Built, untested |
| SET-007 | Change password | Current password, new password, repeat new password; password-too-short and passwords-differ errors | all | Android app | YouScreens.kt | Done: Settings, Password: length and match checked before asking, a wrong current password told, secrets never spoken (test: a_password_is_changed_and_a_wrong_one_is_told) |
| SET-008 | Game settings | Quick save slot number; touch controls show/hide; "Defaults only" option; consoles and cores on the website | iPhone, iPad, Apple TV | Apple app | App/GamePlayer.swift, App/GamePage.swift | Built, untested |
| SET-009 | Grouped settings lists with coloured icon tiles, values, detail text, "This device" badge and destructive rows in red | Row kinds: value, detail, badge, chevron, destructive | all | Apple app | apple/App/SettingsKit.swift | Built, untested |
| SET-010 | Karaoke voice and Mix defaults | Voice levels saved per person and server; Sing never kept for another day | all | Apple kit | WittyKit/KaraokeStems.swift, WittyKit/VoiceFx.swift | Built, untested |
| SET-011 | Layout settings and modules | Layout (see Home); module settings choices | all | Apple app | App/LayoutEditor.swift, App/LayoutModulesSettings.swift | Built, untested |
| SET-012 | Legal notices | Short notices with links to the Legal page | all | Apple kit | WittyKit/TitlePage.swift, WittyKit/WittyClient.swift | Built, untested |
| SET-013 | Licences | Licences text page | all | Android app | Shell.kt | Done: Settings, About and licences opens Open-source credits (also in the sign-in footer): a searchable list of every crate and native library with its licence text, a copy button and the source in the browser (test: the_settings_reach_the_credits_through_about; a_known_crate_is_found_and_its_licence_text_opens) |
| SET-014 | Licences | Native row "Licences" showing the licence list | Desktop | Desktop app | shared/data/settingsmenu.json (licences), shared/data/NOTICE.txt | Done: Settings, About and licences opens Open-source credits (also in the sign-in footer): a searchable list of every crate and native library with its licence text, a copy button and the source in the browser (test: the_settings_reach_the_credits_through_about; a_known_crate_is_found_and_its_licence_text_opens) |
| SET-015 | Licences screen listing open-source licence notes (plus connect-from-away library notices when available) | Read-only text | all | Apple app | apple/App/Shell.swift | Done: Settings, About and licences opens Open-source credits (also in the sign-in footer): a searchable list of every crate and native library with its licence text, a copy button and the source in the browser (test: the_settings_reach_the_credits_through_about; a_known_crate_is_found_and_its_licence_text_opens) |
| SET-016 | Live TV settings: channel sets, channels per page, Look (theme, preview, logos), Help | Look panel: theme choice, preview on/off and size, preview sound, logos; channels per page from the Channels menu | Android TV | Android app | tv/TvSheets.kt, net/TvLook.kt, tv/TvGuide.kt | Partly: theme, channels per page, preview, sound and logos are there; the module offers no Help page |
| SET-017 | Logs and diagnoser pages on the server | Server log and diagnoser pages reached through the server's website (administrator) | all | Android app | OnAComputer.kt | Built, untested |
| SET-018 | Module settings | Each module's settings page: switches, choice chips, number with minus and plus, secret fields, text fields, read-only info; changes saved as made; refusal keeps old value and says why | all | Android app | ModuleSettingsScreens.kt | Built, untested |
| SET-019 | Module settings | Settings from installed modules shown in app | all | Android app | net/ModuleSettings.kt | Built, untested |
| SET-020 | Modules menu entries | Module pages added to the menus | all | Apple kit | WittyKit/ShellLook.swift, WittyKit/Models.swift | Built, untested |
| SET-021 | Music and sound settings | Gapless, crossfade, ReplayGain, equaliser, visualizer, shuffle interval, karaoke voice settings (see Playback) | iPhone, iPad, Mac, Vision Pro | Apple app | App/MusicPanels.swift, App/MusicShowViews.swift | Built, untested |
| SET-022 | Name and logo | Server name; logo upload; mark kind (Letter, Initials, Your own, Logo); colour (fixed or follows theme) | all | Apple app | App/BrandEditor.swift | Built, untested |
| SET-023 | Name and logo (brand editor) | Native row "Name and logo" for admins (part app.brand-editor) | Desktop | Desktop app | shared/data/settingsmenu.json (nameAndLogo) | Not needed: the editor is in Settings for the app, not a part |
| SET-024 | Notices | Server notices page | all | Android app | App.kt | Built, untested; dead until the server has the routes |
| SET-025 | Notification choices | Choose which kinds to receive: new episodes, recordings, failed scans, module updates, server updates, and more | all | Apple kit | WittyKit/Notes.swift | Built, untested; dead until the server has the routes |
| SET-026 | Notifications: choose kinds | New episodes; Recordings (finished or failed); Failed scans; Module updates; Server updates; on or off | Android phone, Android tablet | Android app | net/Notes.kt, AndroidManifest.xml (POST_NOTIFICATIONS) | Built, untested; dead until the server has the routes |
| SET-027 | Personal colour picker on phone, tablet and Mac: system colour picker per colour | System colour picker | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PersonalColoursView.swift | Built, untested |
| SET-028 | Picture-in-picture and rotation settings | Playing here: which parts skip automatically; artwork may move; canvas caption | all | Android app | YouPlaying.kt | Built, untested |
| SET-029 | Playback quality preset for live TV | Auto quality with ladder limits | Android TV | Android app | net/LiveAuto.kt | Built, untested |
| SET-030 | Playback settings | Maximum speed from server; streaming mode; viewer choices | all | Apple kit | WittyKit/PlayerLook.swift | Built, untested |
| SET-031 | Profiles and limits are applied by the server everywhere; admins see everyone, others see only the Kids profiles they look after | — | all | Apple app | apple/App/ProfileSettings.swift | Built, untested |
| SET-032 | Recording options (keep, start early, end late) | Chosen per recording; choices listed under Recording options (see Live TV row) | Android TV | Android app | net/GuideSets.kt, tv/TvRecordOptions.kt | Built, untested |
| SET-033 | Remember per server and per person | Stream and sound choices kept on the device; live-TV channel set chosen per server and account | all | Apple kit | WittyKit/ChannelSets.swift, WittyKit/SoundLook.swift | Built, untested |
| SET-034 | Remote access (away from home) setup | Connect a device with a code or QR code; remove a device from the remote list | all | Apple kit | WittyKit/PeerRoute.swift, WittyKit/PeerConnect.swift | Built, untested |
| SET-035 | Remote and "Let other devices control" | On/off choice | all | Android app | player/RemoteHub.kt | Built, untested |
| SET-036 | Saved servers first | Switch: saved servers listed before found ones | all | Android app | ConnectScreens.kt, ServerScreens.kt | Done: a button on the server list, on by default (test: saved_servers_can_go_below_the_found_ones_and_that_is_kept_on_the_device) |
| SET-037 | Saved servers preferences | "Saved servers first" toggle; "Show saved servers first"; "Removing old servers" (stale days); "Remove all servers" | all | Apple app | App/ManageServersViews.swift | Done: on the server list: saved servers first, remove those not reached for a time, remove all with Undo (test: saved_servers_can_go_below_the_found_ones_and_that_is_kept_on_the_device; long_unreached_servers_are_marked_and_can_be_removed_but_not_on_a_guess; removing_all_servers_can_be_taken_back_and_otherwise_stands) |
| SET-038 | Server details | Server fingerprint; Change server; Sign out | all | Android app | YouScreens.kt, ConnectScreens.kt | Built, untested |
| SET-039 | Server name and mark (administrators) | Name up to 80 characters; each letter coloured (text, accent, theme token, fixed colour or gradient); bold; presets (for example rainbow); mark for small spaces: letter, initials, text or image; logo PNG or JPEG up to 2 MB (16 to 4096 px); back to app icon; contrast warnings | all | Apple kit | WittyKit/BrandEditing.swift, WittyKit/BrandAPI.swift | Built, untested |
| SET-040 | Server settings on the server's website | Settings pages opened in the web view; on TV a QR card to open the page on a computer or phone | all | Android app | OnAComputer.kt, YouScreens.kt, App.kt | Built, untested |
| SET-041 | Servers on this device | Settings row opens the list of remembered servers (Manage servers); Remove and Back to server | Desktop | Desktop app | shared/data/settingsmenu.json (servers), desktop/main.js (settings-open) | Built, untested |
| SET-042 | Settings for installed modules | Each module's settings page with rows; secrets never shown; server rows for administrators | all | Apple kit | WittyKit/SDUI/SDUIModules.swift | Built, untested |
| SET-043 | Settings menu | Groups and rows drawn from server; rows show when the condition holds (not TV, notOff, etc.); TV rows open a card or are desktop-only | all | Android app | net/SettingsMenu.kt, net/ModuleSettings.kt | Built, untested |
| SET-044 | Settings menu | Groups and rows as the Android app and web order them | all | Apple kit | WittyKit/SettingsMenu.swift | Built, untested |
| SET-045 | Settings rows the app adds to the server's Settings page | Rows added only on the desktop: Servers on this device, Away from home, This app's log; shown only on the server page reached in this app | Desktop | Desktop app | desktop/preload.js (settings), desktop/main.js (settings-info) | Built, untested |
| SET-046 | Settings screen with title, description and a width cap on large screens | Phone full width; Apple TV up to 1100 pt | all | Apple app | apple/App/SettingsKit.swift | Built, untested |
| SET-047 | Settings-style screens pushed from the navigation stack: notices, logs, names, password, two-step sign-in, devices, sign in on TV, family, theme, away-from-home, servers, media extras, personal colours, modules, layout editor, brand editor, module settings, top menu | Each is a settings screen (see the Settings rows in other files) | all (top menu: Apple TV) | Apple app | apple/App/Shell.swift | Built, untested |
| SET-048 | Show or hide settings TV-only rows | Rows marked desktop-only are hidden on TV | Android TV | Android app | net/SettingsMenu.kt, net/TvLevels.kt | Built, untested |
| SET-049 | Signed-in devices | Active now list; Sign out this device (confirmation); Sign out other devices (confirmation) | all | Android app | YouScreens.kt | Built, untested |
| SET-050 | Sound panel | Volume; mute; equaliser; leveling; crossfade; gapless | all | Apple kit | WittyKit/SoundLook.swift | Built, untested |
| SET-051 | Sound settings | Equaliser preset (Flat, More bass, More treble, Clear voices, Classical, Quiet room, Speech); loudness levelling (Off, Each song the same, Keep each album's balance); crossfade; pitch shift | all | Android app | player/SoundRules.kt, player/SoundShaper.kt, player/Crossfade.kt | Built, untested |
| SET-052 | Streaming choice (video) | Stream mode: auto or other choice kept per device | all | Android app | player/ViewPrefs.kt | Built, untested |
| SET-053 | Subtitle size | Small, Medium, Large, Extra large | all | Android app | player/ViewPrefs.kt | Built, untested |
| SET-054 | This app's log | Settings row opens the logs folder | Desktop | Desktop app | shared/data/settingsmenu.json (appLog), desktop/main.js (openLogs) | Done: Settings, Help and diagnostics, This app's log with Open logs folder (test: the_log_is_reached_from_settings_read_copied_and_filtered_and_back_returns_to_where_it_was) |
| SET-055 | Two-step sign-in | Turn on (scan QR key or type key; code check; codes left); turn off with confirmation; open the server's page instead when unavailable | all | Android app | YouScreens.kt | Built, untested |
| SET-056 | Typeface set | Typeface sets: System, Rounded, Humanist, Serif, Mono; Dynamic type sizes; "Free to choose" | all | Apple app | App/LookKit.swift, App/Kit.swift | Built, untested |
| SET-057 | Version tag | "WittyMediaServer" version and stage (for example ALPHA) on every page | all | Apple kit | WittyKit/ShellLook.swift | Partly: the app's and server's version in About (no test); missing: a tag on every page |
| SET-058 | You tab rows | Profile; account (username, password, two-step); this device (names, theme, top menu, look, playing here, from away, devices); this server (server admin pages, Change server, Sign out); Notices; Log; Licences | all | Android app | YouRules.kt, YouScreens.kt, Shell.kt | Built, untested |
| SET-059 | Your account settings | Names, username, password, two-step sign-in, sign-in devices, own colours | all | Apple kit | WittyKit/Account.swift | Built, untested |
| SET-060 | Your colours (personal theme colours): change any theme colour just for you, grouped, following you to every device | Per-colour row shows "Yours" or "The theme's" and its hex value; Save; Reset per colour; Reset all (back to the theme's colours) | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PersonalColoursView.swift | Built, untested |

### Accessibility

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| A11-001 | Activity button and task rows labelled for VoiceOver with the task state | Labels | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Built, untested |
| A11-002 | Colour-contrast refusal: the server refuses a colour pair that is too close, and shows which pair, how far apart and what is needed; nothing is saved | Refusal notes per colour pair | all | Apple app | apple/App/PersonalColoursView.swift | Built, untested |
| A11-003 | Contrast checks | Brand colour and personal colour changes refused when text is hard to read | all | Apple kit | WittyKit/BrandEditing.swift, WittyKit/Theme.swift | Built, untested |
| A11-004 | Focus memory | Returns to the last item used in each group and zone | all | Apple kit | WittyKit/InputRules.swift, WittyKit/SDUI/SDUIFocus.swift | Built, untested |
| A11-005 | Focus ring and large targets on TV | Focus ring, scaled buttons, minimum target size | Android TV | Android app | tv/TvStyle.kt, ui (referenced) | Built, untested |
| A11-006 | High contrast and forced colours | CSS for prefers-contrast: more and forced-colors: active; High contrast theme | Desktop | Desktop app | shared/connect/connect.css, shared/data/themes.json | Built, untested |
| A11-007 | Keyboard focus and Escape | Focus always visible; Escape or GoBack goes back a screen; Escape on the title bar returns focus to the page | Desktop | Desktop app | shared/connect/connect.js, desktop/titlebar/titlebar.js | Built, untested |
| A11-008 | Keyboard shortcuts for moving layout items | Left, right, up, down arrows; Return to drop; Escape to cancel | Mac, iPad (hardware keyboard) | Apple app | App/LayoutEditor.swift | Built, untested |
| A11-009 | Keyboard shortcuts sheet listing every player shortcut; game controllers and TV remotes work (D-pad moves, A or OK chooses, B goes back) | Shown from the player | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/PlayerRemote.swift | Built, untested |
| A11-010 | Keyboard shortcuts: Cmd+K, Ctrl+K, Cmd+F open Search; Ctrl+[ and Ctrl+] move to previous/next tab; Cmd+[ goes Back | Shortcuts (iPad/Mac keyboard) | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellShortcuts.swift | Built, untested |
| A11-011 | Keys and key legend | Select, arrows, Options, Long OK, Ctrl letters; legend shown with a pad or remote in use | all | Apple kit | WittyKit/InputRules.swift | Built, untested |
| A11-012 | Large TV layout | TV mode connect screen sized for across the room (words on the left, actions on the right); larger type on the server's TV mode address | Desktop (TV mode) | Desktop app | shared/connect/connect.js (tv class), shared/connect/connect.css, desktop/tv.js (tenFootAddress) | Built, untested |
| A11-013 | Layout editor described by spoken words | Spoken words for each move ("Arrows move it between its places", "OK drops it", "Back puts it back") | all | Android app | net/LayoutEditor.kt | Built, untested |
| A11-014 | Layout editor with keys | Pick up, move with arrows, drop or cancel; drags with a finger work too | all | Android app | LayoutEditorScreen.kt | Built, untested |
| A11-015 | Profile tiles and server cards read aloud with name, Kids/Guest status, Last used and stale state; headings marked for VoiceOver | — | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| A11-016 | Rail menu opens on hover, or from the "." key; Escape closes the drawer, then the rail | Keyboard shortcut "." (open/close), Escape (close) | Mac, iPad with keyboard | Apple app | apple/App/ShellFrame.swift | Built, untested |
| A11-017 | Reduce Motion | Visualizer calm mode follows the system setting or is set on or off; canvas video held still when wanted | all | Apple kit | WittyKit/SoundLook.swift, WittyKit/MediaCanvas.swift | Built, untested |
| A11-018 | Reduce Transparency and modest devices | Fewer effects (glass, gloss, glow, texture, bevel) a step lower; only first scene layer drawn | all | Apple kit | WittyKit/ExperienceLook.swift | Built, untested |
| A11-019 | Reduced motion | Follows the system's animation setting: no focus grow, no slide, no pop; scroll jumps; screens dim instead of moving | all | Android app | App.kt, Controls.kt, ExperienceFrames.kt, Karaoke.kt, NowPlayingPanels.kt | Built, untested |
| A11-020 | Reduced motion | Live album canvas off when reduce-motion is on | all | Android app | player/CanvasRules.kt | Built, untested |
| A11-021 | Reduced motion | Wrong-code shake skipped when reduced motion is set; CSS for prefers-reduced-motion | Desktop | Desktop app | shared/connect/connect.js (reduceMotion), shared/connect/connect.css | Not needed: there is no wrong-code shake to skip |
| A11-022 | Reduced transparency and reduced motion honoured; low-power mode lightens visuals on iOS | Reduce transparency, reduce motion, Low Power Mode (iOS only) | all | Apple app | apple/App/WittyMediaApp.swift | Built, untested |
| A11-023 | Reduced-motion and text scaling | Scale factor on small pills and labels; Dynamic type through PageType sizes | all | Apple app | App/PageKit.swift, App/Kit.swift | Built, untested |
| A11-024 | Remote and controller input labels | Key legend shows OK, Back, Menu, Search (remote); Enter, Esc, Options, Search (keyboard); tap hides legend | all | Android app | net/InputRules.kt, MainActivity.kt | Built, untested |
| A11-025 | Remote and keyboard focus | Focus starts on the right control per screen; focus remembered when returning; Back and Options keys mapped; Up from the top of a page goes to the bar (TV) | all | Android app | KeyActions.kt, WindowClasses.kt, WebPlayer.kt, TvTabs.kt | Built, untested |
| A11-026 | Remote and pad focus | Zones: Stage, Bar, Dock, layer; Back goes layer, then Dock, then Stage, then Bar, then Home; Page Up and Page Down; jump to a letter in long lists | Apple TV, iPad, Mac | Apple kit | WittyKit/InputRules.swift, WittyKit/SDUI/SDUIFocus.swift | Built, untested |
| A11-027 | Remote-control focus for layout moves | Press to pick up, then move with arrows; Press to drop | Apple TV | Apple app | App/LayoutEditor.swift | Built, untested |
| A11-028 | Screen reader announcements and labels | Live region announces each screen title; labels on icon buttons, code boxes spoken in words, PIN spoken digit by digit | Desktop | Desktop app | shared/connect/connect.js (announcer, aria-label), shared/connect/index.html | Built, untested |
| A11-029 | Screen reader labels | Every control named; announcements when a player's skip appears and when layout moves are made; live regions; headings; merged code-entry description | all | Android app | SkipOverlay.kt, LayoutEditorScreen.kt, SignInKit.kt, Kit.kt | Built, untested |
| A11-030 | Screen reader labels | Battery readings spoken; cards read in order; Markdown links read by their text; scene and bonus names spoken; "Play scene N" and similar | all | Apple kit | WittyKit/Battery.swift (WittyKit/Batteries.swift), WittyKit/SDUI/SDUIMarkdown.swift, WittyKit/SDUI/SDUIScreen.swift, WittyKit/TitlePage.swift | Built, untested |
| A11-031 | Screen reader labels on controls | Labels: Position "x of y", "Playing now", "In use", "Selected", "Next episode in N seconds", "Back 10 seconds", "Forward 10 seconds"; live announcements for changes | all | Android app | player/PlayerScreen.kt, tv/TvGuide.kt, net/LayoutEditor.kt | Built, untested |
| A11-032 | Search announces the result count to assistive tech ("Nothing found" or "N found") | Announcement | all | Apple app | apple/App/ShellParts.swift | Built, untested |
| A11-033 | Subtitle size and video controls | Subtitle size S / M / L / XL; controls shown on any touch | all | Android app | VideoPlayer.kt | Built, untested |
| A11-034 | Subtitle text size and system caption style | Four sizes; subtitles keep system caption style | all | Android app | player/PlayerScreen.kt, player/ViewPrefs.kt | Built, untested |
| A11-035 | Text size | Text roles sized from the default text size; lines per text part; long text cut with an ellipsis | all | Apple kit | WittyKit/SDUI/SDUILayout.swift, WittyKit/SDUI/SDUIScreen.swift | Built, untested |
| A11-036 | Touch-sized targets | CSS for hover:none (touch) layouts | Desktop | Desktop app | shared/connect/connect.css | Built, untested |
| A11-037 | TV focus ring and text | Focus ring colour, stronger text at distance, hero scrim strength | Apple TV | Apple kit | WittyKit/Theme.swift, WittyKit/TvGeometry.swift | Built, untested |
| A11-038 | VoiceOver labels on controls and rows | Labels on play, skip, queue, layout and rows; "Less" / "More"; "Move \(name)" for accessibility; "unread" notes label | all | Apple app | App/Kit.swift, App/LayoutEditor.swift, App/NotesViews.swift, App/MusicShowViews.swift | Built, untested |

### Notifications

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| NTF-001 | Bell list | Each profile's notifications, unread count, link to the page each one is about | all | Apple kit | WittyKit/Notes.swift | Built, untested; dead until the server has the routes |
| NTF-002 | Choose what you are told about | Toggle per notification kind ("What you're told about") | all | Apple app | App/NotesViews.swift | Built, untested; dead until the server has the routes |
| NTF-003 | Clear one notification | "Clear <title>" per note | all | Apple app | App/NotesViews.swift | Built, untested; dead until the server has the routes |
| NTF-004 | Download notifications | System notification when a download is done | all | Android app | WebPlayer.kt | Built, untested |
| NTF-005 | Mark notifications read | Mark some or all; read ones removed from unread count | all | Apple kit | WittyKit/Notes.swift | Built, untested; dead until the server has the routes |
| NTF-006 | New server notifications in the phone's own list | Notifications shown while app is open; off until turned on | Android phone, Android tablet | Android app | net/Notes.kt, AndroidManifest.xml | Built, untested; dead until the server has the routes |
| NTF-007 | Notifications | None in the desktop code (no system notifications); server's Notifications settings page is shown in the app | Desktop | Desktop app | shared/data/settingsmenu.json (notifications) | Built, untested; dead until the server has the routes |
| NTF-008 | Notifications list | "Notifications, N unread"; "Mark all read"; "Clear all"; "Show more"; "Nothing new"; "New episodes, finished recordings and updates show up here." | all | Apple app | App/NotesViews.swift | Built, untested; dead until the server has the routes |
| NTF-009 | Notifications page | Notifications from your server; Mark all read; Clear all; Show more; Nothing new; read or unread per item | all | Android app | Notes.kt | Built, untested; dead until the server has the routes |
| NTF-010 | Notifications tab | Notifications tab with unread count (phone and TV) | all | Android app | Shell.kt, TvTabs.kt | Built, untested; dead until the server has the routes |
| NTF-011 | On this phone choices | Choices for what to notify about on this device (toggles) | all | Android app | Notes.kt | Built, untested; dead until the server has the routes |
| NTF-012 | Reminder alert on TV | Alert when a reminded programme starts | Android TV | Android app | tv/TvRecordings.kt (TvReminderAlert), tv/TvStores.kt | Built, untested |
| NTF-013 | Reminder for a programme | Comes up before it starts | all | Apple kit | WittyKit/GuideRules.swift | Built, untested |
| NTF-014 | Screen time warnings | Shown on screen at 10, 5, 2 and 1 minutes left | all | Apple kit | WittyKit/Household.swift | Built, untested |
| NTF-015 | Skip notice with Undo | Said for a few seconds after an automatic skip, with a way back | all | Apple kit | WittyKit/MediaSkips.swift | Done: 'Skipped … Undo' for 8 s after an automatic skip, said to a screen reader (test: the_video_controls_skip_filter_mark_scenes_ask_for_another_size_and_play_in_the_corner, a_skip_can_be_undone_for_a_while_and_is_not_made_again_by_itself) |
| NTF-016 | Tap notification to open now playing | Tap opens the player's own screen | Android phone, Android tablet | Android app | MainActivity.kt (OPEN_NOW_PLAYING), player/ListeningService.kt | Built, untested |
| NTF-017 | Watch party and news overlay | Hub's news line over every screen; invitation banners | all | Android app | PartyScreens.kt | Built, untested |

### System integration

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| SYS-001 | Android TV home screen channel and Watch Next | App publishes a channel and Watch Next entries; card opens the title or plays it on the server signed in | Android TV | Android app | data/TvHome.kt, MainActivity.kt | Built, untested |
| SYS-002 | Android TV Top Shelf | Shown only when the server enables the Top Shelf feature (sdui-topshelf), on TV | Android TV | Android app | App.kt | Built, untested |
| SYS-003 | Background audio with foreground service | Music keeps playing with screen off and app left | all | Android app | player/ListeningService.kt, AndroidManifest.xml | Built, untested |
| SYS-004 | Background sound | Playback keeps sound while in background; video does not play behind the lock screen | iPhone, iPad, Mac | Apple kit | WittyKit/PlayerTouch.swift, WittyKit/PeerManager.swift | Built, untested |
| SYS-005 | Camera | Camera permission for QR scanning (asked only when needed) | Android phone, Android tablet, Android TV | Android app | QrScanner.kt, ConnectScreens.kt | Done: the camera is asked for only to scan a QR code, and a refusal offers typing the code (test: a_camera_that_is_not_allowed_says_so_and_the_code_can_be_typed_instead, a_scanned_code_signs_in_at_the_server_it_names) |
| SYS-006 | Clipboard | Copy the connection check details; Copy invite | all | Android app | ConnectCheckScreen.kt, AwayScreens.kt | Built, untested |
| SYS-007 | Double-click title bar | Mac: follows System Settings (Zoom, Minimize or none); other systems: maximise or restore | Desktop | Desktop app | desktop/mac.js (doubleClickAction), desktop/titlebar/titlebar.js | Built, untested |
| SYS-008 | Downloads and external links | Web and mail links open in the system's browser or mail app (5 per 30 s); other links are refused; the server page can only save from its own address | Desktop | Desktop app | desktop/main.js (openOutside), desktop/guards.js (outsideAddress) | Built, untested |
| SYS-009 | FreeBSD start script and uninstall | Starts in the system's Electron; plays sound through a sound server, starting one if needed; uninstall with --uninstall | Desktop | Desktop app | desktop/build/freebsd/wittymediaclient.sh, desktop/build/freebsd/uninstall.sh | Not yet |
| SYS-010 | Full screen | Window full screen (Mac menu); HTML full screen for video | Desktop | Desktop app | desktop/main.js (layout), desktop/mac.js | Built, untested |
| SYS-011 | Fullscreen Karaoke | Hides system bars during karaoke; swipe to show them | Android phone, Android tablet | Android app | Karaoke.kt | Built, untested |
| SYS-012 | Guide key on remote | Guide key invokes a registered handler (what it opens is set by the app's guide handler, not in these files) | Android TV | Android app | MainActivity.kt | Built, untested |
| SYS-013 | Help menu | Manage servers…, Away from home… (when offered), Open logs folder, Copy diagnostic info; note "F6 moves between the page and this bar" | Desktop | Desktop app | desktop/main.js (showHelpMenu) | Built, untested |
| SYS-014 | Helper program for away-from-home connections | Bundled helper started for connections away from home; missing helper gives a message to reinstall | Desktop | Desktop app | desktop/p2p.js (helperPath), desktop/scripts/build-wittyconnect.mjs | Built, untested |
| SYS-015 | Links into the app | Server links open the matching screen: home, library, detail, album, artist, settings section, profiles, guide, live player, reader, now playing, pair, collections, downloads, share, play on, watch party, remote, help | all | Android app | App.kt | Built, untested |
| SYS-016 | Links into the app | wittymedia item or route links open a screen (sign-in first if needed); pairing links from QR codes | all | Apple kit | WittyKit/DeepLink.swift, WittyKit/Pairing.swift | Built, untested |
| SYS-017 | Linux packages | .deb, .rpm, Flatpak, Snap; desktop entry and mime database updated on removal | Desktop | Desktop app | desktop/package.json, desktop/scripts/package-snap.mjs, desktop/build/linux/after-remove.sh | Partly: built, untested; part is missing (see LEFT list) |
| SYS-018 | Local network and shared app storage | Local network permission explained; shared app group for Top Shelf | all | Apple kit | WittyKit/ServerFinder.swift, WittyKit/TopShelf.swift | Partly: the iPhone and iPad app says why it asks for the local network (no test); missing: shared app group for Top Shelf |
| SYS-019 | Logo for light or dark look | Logo variant chosen for the page colour | all | Apple kit | WittyKit/LogoLook.swift | Built, untested |
| SYS-020 | Mac menu bar | App menu, Edit, View (Actual Size Cmd+0, Zoom In Cmd+Plus or Cmd+=, Zoom Out Cmd+-, full screen), Server (Change server, Manage Servers…, Away from Home…), Window, Help (Open logs folder, Copy diagnostic info) | Mac | Desktop app | desktop/mac.js (menu) | Built, untested |
| SYS-021 | Mac window buttons | Red, yellow and green buttons in the app's own title bar; hidden with the bar when a video fills the window | Mac | Desktop app | desktop/mac.js, desktop/main.js (layout) | Built, untested |
| SYS-022 | macOS uninstaller command | Lists what it found and asks before removing; keeps settings, sign-ins, logs and caches; --dry-run lists only | Mac | Desktop app | desktop/build/mac/Uninstall WittyMediaClient.command | Partly: built, untested; part is missing (see LEFT list) |
| SYS-023 | Media session for system controls | Now-playing card, media keys, voice control, headphone buttons | all | Android app | player/PlayerScreen.kt, player/ListeningService.kt | Built, untested |
| SYS-024 | Controllers with A and B swapped | Buttons from a controller whose maker swaps A and B mapped to the matching keys | all | Android app | MainActivity.kt, net/InputRules.kt | Built, untested |
| SYS-025 | Open help, licences and logs | Help sheet; "Licenses of what this app ships" (notices); "Logs" (from You) | all | Apple app | App/HelpSheet.swift, App/AppModel.swift | Done: Help and diagnostics (help, log, connection check, crash reports), licences under About and licences (test: the_log_is_reached_from_settings_read_copied_and_filtered_and_back_returns_to_where_it_was, the_settings_reach_the_credits_through_about) |
| SYS-026 | Open links in the browser | Web links that leave the server open in the browser (phone and tablet); no script bridge | Android phone, Android tablet | Android app | WebPlayer.kt, WhereToWatch.kt | Built, untested |
| SYS-027 | Open this on a phone or computer | "Open this on a phone or computer"; "This page is made for a phone, tablet or computer."; open in browser | iPhone, iPad, Mac | Apple app | App/ModulePages.swift, App/MediaSkips.swift | Built, untested |
| SYS-028 | Opens links from outside the app (scheme deep links) | Only Apple TV registers the URL scheme (for Top Shelf) | Apple TV | Apple app | apple/App/WittyMediaApp.swift | Built, untested |
| SYS-029 | PDF booklet from album | Album booklet opened in another app (PDF reader) | Android phone, Android tablet | Android app | AndroidManifest.xml, res/xml/shared_files.xml | Built, untested |
| SYS-030 | Permissions granted to pages | Full screen and clipboard write allowed for any page; pointer lock only for the server's address; camera, location and others refused | Desktop | Desktop app | desktop/moonlight.js (permissionAllowed), desktop/main.js | Built, untested |
| SYS-031 | Picture in picture | Film shrinks to a small window when Home is pressed | Android phone, Android tablet | Android app | MainActivity.kt, ui/Pip.kt | Built, untested |
| SYS-032 | Right-to-left and mixed text | Titles and file names kept in order in a right-to-left language | all | Apple kit | WittyKit/Bidi.swift | Built, untested |
| SYS-033 | Share | Share the connection check details; share a sign-in or away invite | Android phone, Android tablet | Android app | ConnectCheckScreen.kt, AwayScreens.kt | Built, untested |
| SYS-034 | Share and open a web link (no deep links) | No outside web link opens a screen; only the home-screen card can open a title | all | Android app | AndroidManifest.xml | Built, untested |
| SYS-035 | Single window | A second launch brings the one window to the front | Desktop | Desktop app | desktop/main.js (requestSingleInstanceLock) | Built, untested |
| SYS-036 | Siri Remote and AirPlay Now Playing | Now Playing info; "Watch the video" link | Apple TV, iPhone, iPad, Mac | Apple app | App/NowPlaying.swift, App/MusicPlayerUI.swift | Built, untested |
| SYS-037 | Siri, shortcuts, widgets | Not found in this code | — | Android app | — | Not yet |
| SYS-038 | Title bar with window controls | Minimise, maximise or restore, close; Change server button shown when a server is in use; Help menu; path text for away connections | Desktop | Desktop app | desktop/titlebar/index.html, desktop/titlebar/titlebar.js | Built, untested |
| SYS-039 | Top Shelf (Apple TV) | Continue watching and Recently added rows; poster, wide or square pictures; progress bar; selecting opens the item, show, or plays it; signed-out clears the shelf | Apple TV | Apple kit | TopShelf/ContentProvider.swift, WittyKit/TopShelf.swift, WittyKit/SDUI/SDUIClient.swift | Not yet |
| SYS-040 | Top Shelf entries cleared on forget | Top Shelf cleared when a server is forgotten or signed out | Apple TV | Apple app | App/ForgetServerModel.swift | Not yet |
| SYS-041 | TV menu | Back to WittyMediaClient, Change server, Manage servers, Stop or Connect again away from home, Quit WittyMediaClient; arrows, OK, Back, or a controller (D-pad or left stick, A, B) | Desktop (TV mode) | Desktop app | desktop/titlebar/tvmenu.html, desktop/titlebar/tvmenu.js | Built, untested |
| SYS-042 | TV mode (Plasma Bigscreen or --tv) | Starts full screen with no title bar and the server's big-screen mode; --no-tv turns it off; Plasma Bigscreen detected by its session settings; Back at top level opens a TV menu | Desktop (TV mode) | Desktop app | desktop/tv.js, desktop/main.js (TV, openTvMenu) | Built, untested |
| SYS-043 | Wake from sleep reconnects away-from-home link | On resume the away connection is checked again | Desktop | Desktop app | desktop/main.js (powerMonitor resume) | Built, untested |
| SYS-044 | Web join and sign-in from a web page | Joining a server from a web address | all | Android app | net/WebJoin.kt | Built, untested |
| SYS-045 | Window size remembered | Size kept between runs (100 to 32768 px) | Desktop | Desktop app | desktop/main.js (createWindow), desktop/state.js | Built, untested |
| SYS-046 | Windows installer and uninstaller | Uninstall removes installed files; asks whether to remove settings (silent install keeps them unless /RemoveData); upgrades never remove them | Desktop | Desktop app | desktop/build/installer.nsh, desktop/build/after-pack.js | Not yet |
| SYS-047 | Zoom the page | Zoom in, zoom out, actual size, in half steps (Mac menu or keys) | Mac | Desktop app | desktop/main.js (zoomPage), desktop/mac.js | Built, untested |

### Away from home

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| AWY-001 | Automatic return to home server address | "Back on the server's own address" when back home | all | Android app | p2p/PeerManager.kt | Built, untested |
| AWY-002 | Away invite: create, share, join with code | "Create the invite", "Share the invite", "Show a QR code", "Works once. Send it the way you'd send a password."; invite time-limit (minutes); code from authenticator app | iPhone, iPad, Mac, Vision Pro | Apple app | App/AwayViews.swift | Built, untested |
| AWY-003 | Away status | Away: On or Off; At home now; Ready; Not set up; Not here; No way to connect | all | Android app | AwayScreens.kt | Built, untested |
| AWY-004 | Away-from-home connection | Connect away from home; Reach server away; Stop connecting from away; "This device can now reach its server from away"; "From away, peer to peer" | iPhone, iPad, Mac, Vision Pro | Apple app | App/AwayModel.swift, App/AwayViews.swift | Built, untested |
| AWY-005 | Away-from-home connection stays alive: network change is reported so the connection is re-established; the connection ends when signed out or left | Automatic | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/PeerLibrary.swift | Built, untested |
| AWY-006 | Code for a TV away from home | A TV that shows a code: type or scan the code on the server page to sign it in | Desktop (server page) | Desktop app | shared/data/strings.en.json (awayCodeTitle, awayCodeScan) | Built, untested |
| AWY-007 | Connect away from home | Start or stop away connection; "Stop connecting from away" (confirmation); admin password to start; two-step code at start | all | Android app | AwayScreens.kt, App.kt | Built, untested |
| AWY-008 | Connect away from home (peer to peer) | Works through a private connection with nothing set up on the router; first found by the saved connection or an invite; stays signed in | Desktop | Desktop app | desktop/p2p.js, desktop/main.js (openTunnel, reachFromAway) | Built, untested |
| AWY-009 | Connect from away without opening a port | Automatic: home address first, then away; returns home by itself; stops when the screen leaves | all | Apple kit | WittyKit/PeerManager.swift, WittyKit/PeerRoute.swift | Built, untested |
| AWY-010 | Connect through a private network | Private connection status words: same network, direct, through a relay (with limits), reconnecting; server reached from away after waiting | all | Android app | net/PeerRules.kt, p2p/PeerManager.kt, p2p/PeerBridge.kt | Built, untested |
| AWY-011 | Connect to your server from away without opening it to the internet: device key created on this device, server enrolment by typed join code (code valid 15 minutes), connection state shown; "Away from home" server cards | Join code for a device with no keyboard; enrolment; connection states (online/offline paths); Apple TV uses a smaller memory budget | iPhone, iPad, Vision Pro, Apple TV (only in builds that include the connect-away library) | Apple app | apple/App/PeerLibrary.swift, apple/App/SignInKit.swift | Built, untested |
| AWY-012 | Connection ended in background and restarted when app becomes active again | Automatic (scene phase) | all | Apple app | apple/App/WittyMediaApp.swift | Built, untested |
| AWY-013 | Connection status text | Connecting, offline, local, direct or relayed; relay limits in Mbit/s and picture height in words | all | Apple kit | WittyKit/PeerConnect.swift, WittyKit/PeerManager.swift | Built, untested |
| AWY-014 | Invite a device | Settings page on the server creates an invite link (valid 15 minutes, once) shown as a QR code, copy, or share; admins type their password again | Desktop (server page) | Desktop app | shared/data/strings.en.json (awayInviteMake, awayInviteQr, awayAdminPassword) | Built, untested |
| AWY-015 | Lower quality from away | Start live TV at 720p and 3 Mbit/s until learned; robust streaming choice; canvas video held back on slow links | all | Apple kit | WittyKit/LiveAuto.swift, WittyKit/MediaCanvas.swift | Built, untested |
| AWY-016 | Make an invite | Make an invite; QR code and link; Copy or Share the invite (copied state); invite expires; invite ready message | all | Android app | AwayScreens.kt | Built, untested |
| AWY-017 | Notices on the licences screen for the away-from-home library | Shown only when that library is included | iPhone, iPad, Vision Pro, Apple TV | Apple app | apple/App/Shell.swift, apple/App/PeerLibrary.swift | Not yet |
| AWY-018 | Path status in the title bar | Private connection · same network / direct / through a relay (with relay limits, such as 4 Mbit/s or 720p) / connecting / reconnecting | Desktop | Desktop app | desktop/p2p.js (pathWords), desktop/titlebar/titlebar.js (route) | Built, untested |
| AWY-019 | Reach a server that is not at home | When the home address fails, the app tries the away connection automatically, with a "Reaching your server away from home" screen | Desktop | Desktop app | desktop/main.js (startUp, openIfCompatible), shared/connect/connect.js (awayConnecting) | Built, untested |
| AWY-020 | Remember this server away | Saved servers reached through a private connection show "Private connection" | all | Android app | ConnectAnywhere.kt, SignInKit.kt | Built, untested |
| AWY-021 | Remote access devices list | Devices allowed to reach the server from away; remove device | all | Apple kit | WittyKit/PeerRoute.swift | Built, untested |
| AWY-022 | Remove a device from away access | "Only people you invite can join. You can end an invite or remove a device at any time." | iPhone, iPad, Mac, Vision Pro | Apple app | App/AwayViews.swift | Built, untested |
| AWY-023 | Stop or connect again away from home | Stop asks first and takes this device off the server's list; Connect away from home again puts it back on | Desktop | Desktop app | desktop/main.js (stopAway, startAway), shared/connect/connect.js (fromAwayScreen) | Built, untested |
| AWY-024 | Watch away with sign-in kept | Connection key kept; re-made if it can't be opened (connect at home once) | all | Android app | p2p/PeerManager.kt | Built, untested |

### Diagnostics

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| DGN-001 | "This app's log" screen showing the last 200 lines of the app's client log | Shows "Nothing has been logged yet." when empty | all | Apple app | apple/App/Shell.swift | Built, untested |
| DGN-002 | Connecting log | Per-step log of the connection attempt (noted) | all | Android app | ConnectingScreen.kt | Done: the connection steps log under `connecting`, with Show only connecting (test: the_log_is_reached_from_settings_read_copied_and_filtered_and_back_returns_to_where_it_was; only_the_connecting_lines_are_kept_when_asked in diagnostics/view.rs) |
| DGN-003 | Connection and sync errors with retry | "Try again"; "The server sent an answer this app can't read. Updating the server or this app may help."; "This copy of the app isn't signed" | all | Apple app | App/AppModel.swift, App/BrowseViews.swift | Built, untested |
| DGN-004 | Connection check | Step-by-step check with failure codes; Try again; Copy details; Share details | all | Android app | ConnectCheckScreen.kt | Done: the check page with failure codes, Try again, Copy, Save or Share (test: the_connection_check_follows_every_step_to_the_server_and_its_report_is_copied_without_a_key; a_server_that_is_away_stops_the_check_at_reaching_it_and_says_what_to_try) |
| DGN-005 | Connection check report | Copyable text report with time, app, device, server kind, failed step and next step | all | Android app | net/ConnectSteps.kt | Done: Copy on the check page (test: the_connection_check_follows_every_step_to_the_server_and_its_report_is_copied_without_a_key) |
| DGN-006 | Connection check with copy and share | Failed connection from away shows the step, cause, next step and details to copy or save | Desktop | Desktop app | shared/connect/connect.js (checkScreen), desktop/main.js (connect-check) | Done: Copy; Save as a file or Share, on the check (test: a_server_that_is_away_stops_the_check_at_reaching_it_and_says_what_to_try; the_connection_check_follows_every_step_to_the_server_and_its_report_is_copied_without_a_key) |
| DGN-007 | Copy diagnostic info | Help menu and Mac Help menu: copies app version, device, log folder and the latest log lines, with secrets removed | Desktop | Desktop app | desktop/main.js (copyDiagnostics), desktop/clientlog.js (diagnostics) | Built, untested |
| DGN-008 | Crash handling | Page crashes reload the page (at most once a second); a failed title bar reloads; reports the crash | Desktop | Desktop app | desktop/main.js (watchContents, child-process-gone) | Not needed: pages are not web views; panics and native crashes are reported |
| DGN-009 | Crash report | Crash recorded and sent in the next report | all | Android app | diag/ClientLog.kt, WittyApp.kt | Built, untested |
| DGN-010 | Crash reports | Saved and sent at next start | all | Apple kit | WittyKit/ClientLog.swift | Done: Crash reports page; sent when the person agreed (test: a_crash_is_found_read_and_sent_to_the_server_only_once_the_person_agreed) |
| DGN-011 | Design gallery page (developer) | "App screens"; "Press for the next choice" | Apple TV, iPhone, iPad, Mac | Apple app | App/DesignPage.swift | Built, untested |
| DGN-012 | Errors reported to the server | Errors and warnings sent to the connected server (5 s batches, 25 per request, 30 per minute, held after failures); repeats counted once | Desktop | Desktop app | desktop/clientlog.js, desktop/main.js (postReport) | Built, untested |
| DGN-013 | Local app log | Small size-limited log file in caches | all | Apple kit | WittyKit/ClientLog.swift | Done: logs/client.log, 2 MB, three files, 120 lines a minute, secrets removed (test: a_full_file_is_passed_on_and_only_so_many_are_kept; a_line_is_written_without_its_secrets_and_not_too_long; a_busy_minute_lets_so_many_lines_through_and_says_how_many_it_left_out, in diagnostics/logfile.rs) |
| DGN-014 | Local app log | client.log kept in the app's data folder, 2 MB per file, three files kept; 120 lines a minute; secrets removed | Desktop | Desktop app | desktop/clientlog.js | Done: logs/client.log, 2 MB, three files, 120 lines a minute, secrets removed (test: a_full_file_is_passed_on_and_only_so_many_are_kept; a_line_is_written_without_its_secrets_and_not_too_long; a_busy_minute_lets_so_many_lines_through_and_says_how_many_it_left_out, in diagnostics/logfile.rs) |
| DGN-015 | Open logs folder | Help menu, Mac Help menu, connect screen footer, Settings row | Desktop | Desktop app | desktop/main.js (openLogs) | Built, untested |
| DGN-016 | Playback failure note | Notes on the player for connection failure, reconnect and stream ended | all | Android app | player/VideoSession.kt, player/PlayerScreen.kt | Built, untested |
| DGN-017 | Problem messages with what to do | Offline; server not answering; sign-in no longer accepted; unreadable answer; retry where it can help | all | Apple kit | WittyKit/Problem.swift | Built, untested |
| DGN-018 | Reading text on Apple TV or selecting it elsewhere (text selection on non-TV) | Selectable text on phone/tablet/Mac; focusable on Apple TV | all | Apple app | apple/App/Shell.swift | Not yet |
| DGN-019 | Section failed with Retry | "Couldn't load this" with Retry on a page section | all | Apple kit | WittyKit/SDUI/SDUIPatch.swift | Built, untested |
| DGN-020 | Send error reports to the server | Reports sent only to the connected server, redacted of tokens and passwords, rate limited; queue drops newest when full | all | Apple kit | WittyKit/ClientLog.swift | Built, untested |
| DGN-021 | Send logs to the server | Redacted log events sent in reports; "Reports to the server were dropped" logged | all | Android app | diag/ClientLog.kt | Built, untested |
| DGN-022 | Server features check | Features from server hide optional things it lacks | all | Apple kit | WittyKit/Models.swift, WittyKit/WittyClient.swift | Built, untested |
| DGN-023 | This app's log | Last lines of the app's own log on this device; nothing leaves the device | all | Android app | Shell.kt, App.kt, YouScreens.kt | Done: This app's log stays on the device until the person copies, saves or sends it (test: the_log_is_reached_from_settings_read_copied_and_filtered_and_back_returns_to_where_it_was) |

### Other

| ID | Feature | Options and variants | Today on | Old app | Where | Rust client |
|---|---|---|---|---|---|---|
| OTH-001 | Activity button showing the server's background work (scans and other jobs) with a progress ring and count of busy tasks | Hidden when the server says so or nothing is shown; polls every 3 s while busy, every 20 s when idle; "Reconnecting" state | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Built, untested |
| OTH-002 | Activity settings shortcut for administrators (opens the server's activity page) | Shown only when not read-only | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Built, untested |
| OTH-003 | Activity sheet with "Now" and "History" tabs | Now shows tasks grouped by name with average percent; History filtered All / Failed | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Built, untested |
| OTH-004 | Alert "That can only be played on an iPhone or iPad." when a web-only item is opened on Apple TV | Message only | Apple TV | Apple app | apple/App/Shell.swift | Done: shown on a television for a web-only page (test: a_web_page_is_a_code_for_a_phone_where_no_web_view_can_be_had) |
| OTH-005 | Alert and notice close action | "Close this notice"; "Try again" | all | Apple app | App/Parts.swift | Built, untested |
| OTH-006 | Animated artwork (canvas) on pages | Loop of short video behind title and home art; blocked with reduced motion and in some conditions | all | Android app | CanvasLoop.kt, TitleAdmin.kt | Not yet |
| OTH-007 | Apple TV focus ring and lift: the focused tile is outlined and enlarged with a shadow; reduced motion removes the lift | Focus ring width and gap from design tokens | Apple TV | Apple app | apple/App/TvFocus.swift | Built, untested |
| OTH-008 | Apple TV note that the page can only be opened on a phone, tablet or computer | Message only | Apple TV | Apple app | apple/App/Shell.swift | Done: shown on a television for a module's view, a book or a web page (test: a_module_view_says_so_on_a_television) |
| OTH-009 | Apple TV screens without a web view | Server pages shown as cards with what is set now; QR address to open on a computer | Apple TV | Apple kit | WittyKit/TvLevels.swift, WittyKit/ServerPages.swift | Built, untested |
| OTH-010 | Apple TV Top Shelf: the home screen's picks shown on the Apple TV home screen, from the app's home or the server's own Top Shelf document; posters cached, old ones removed | Shelf sections and items from the server | Apple TV | Apple app | apple/App/TopShelfWriter.swift | Built, untested |
| OTH-011 | Copy text to the clipboard | Phone/tablet/Vision Pro only | iPhone, iPad, Vision Pro | Apple app | apple/App/SettingsKit.swift | Built, untested |
| OTH-012 | Dark/light/auto theme follows system appearance when set to auto | Theme choice: auto, plus fixed schemes; system scheme tracked | all | Apple app | apple/App/WittyMediaApp.swift | Built, untested |
| OTH-013 | Data extraction rules: no cloud or device backup | Backup disabled; device transfer off | all | Android app | AndroidManifest.xml, res/xml/data_extraction_rules.xml | Built, untested |
| OTH-014 | Debug-only touch preview screen | Enabled by a debug-only defaults key; iOS debug builds only | iPhone, iPad (debug) | Apple app | apple/App/WittyMediaApp.swift | Not yet |
| OTH-015 | Each tab keeps its own navigation stack; Back on a tab's first screen returns to the bar | — | all | Apple app | apple/App/Shell.swift | Built, untested |
| OTH-016 | Error and empty states with actions | Try again; Back to home; Back to library; Undo for removals; Retry; Open library settings; Choose another server; Check again | all | Android app | WebPages.kt, ServerScreens.kt, PostUpdateScreen.kt, WebHome.kt | Built, untested |
| OTH-017 | Footer with server version number and stage tag (e.g. pre-release badge) and legal notice links | Legal notices (general, search results) open their server page | iPhone, iPad, Vision Pro, Mac | Apple app | apple/App/ShellParts.swift | Built, untested |
| OTH-018 | Help link and About | Help and about group: Help, About this server, Legal, Licences | Desktop (server page) | Desktop app | shared/data/settingsmenu.json (help, aboutServer, legal, licences) | Built, untested |
| OTH-019 | Help sheet | Help sheet with platform-specific help (iOS and visionOS) | iPhone, iPad, Vision Pro | Apple app | App/HelpSheet.swift | Built, untested |
| OTH-020 | Input in use indicator on Apple TV (controller in use) | Shows input device in use | Apple TV | Apple app | App/InputInUse.swift | Built, untested |
| OTH-021 | Legal text on the connect screen | Footer text on the connect screen about the server being the owner's | Desktop | Desktop app | shared/data/strings.en.json (legalConnect), shared/connect/connect.js (legal) | Built, untested |
| OTH-022 | Mini player sits above the tab bar while something plays; video dock keeps a video playing across the app | — | iPhone, iPad, Vision Pro | Apple app | apple/App/Shell.swift | Done: a playing song has a bar over the pages and a player view or film can stay in a corner (test: music_shows_the_visualizer_and_nothing_ticks_after_it_stops; a_film_kept_in_the_corner_still_shows_its_picture) |
| OTH-023 | Mobile tab bar and side menu | Tabs; "Close the menu"; swipe-back gesture (BackSwipe) | iPhone, iPad, Mac (menu bar on Mac) | Apple app | App/MobileShell.swift | Built, untested |
| OTH-024 | Network security config | Network security config file present (its contents were not read in this sweep) | all | Android app | res/xml/network_security.xml | Built, untested |
| OTH-025 | Notices at the top of the screen for remote and party events (e.g. now playing on another device, party ended, you left the party), announced to VoiceOver; cleared after 4 s | Automatic | all | Apple app | apple/App/RemoteHub.swift | Not yet |
| OTH-026 | Page opened in the browser when it has no native screen ("Open in your browser") | Shown for web-only pages | iPhone, iPad, Vision Pro, Mac, Apple TV (Apple TV: note only, with address) | Apple app | apple/App/Shell.swift | Built, untested |
| OTH-027 | Pages refresh while open | Refreshed again while a library scan is running; quiet refresh | all | Apple kit | WittyKit/SDUI/SDUIModels.swift, WittyKit/SDUI/SDUIScreen.swift | Built, untested |
| OTH-028 | Pause, Resume and Cancel buttons on a running task | Shown only when the task allows each action; hidden for read-only users | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Built, untested |
| OTH-029 | Phone bottom bar | Home, TV guide, Search, Menu, You; Back on pages | Android phone, Android tablet | Android app | PhoneShell.kt | Built, untested |
| OTH-030 | Phone menu sheet | Menu sheet lists libraries, Collections and server-added pages; "No libraries yet" | Android phone, Android tablet | Android app | PhoneShell.kt, App.kt | Partly: the server's menu opens as a list on a phone, with its libraries, Collections and added pages; missing: the words for a server with no libraries |
| OTH-031 | Post-update wait screen: "update in progress" with a Check button and an "Other" button; checks again every 15 seconds; admins see a QR code and address to finish the update on the server | Check, Other (other action); admin-only finish instructions and QR | all | Apple app | apple/App/PostUpdateView.swift | Built, untested |
| OTH-032 | Record a programme: start early and finish late (On time, or padding minutes); record every airing of a series with options: new episodes only, any channel, keep all or the newest N | Padding choices; keep choices (All, newest N); options saved as "Record" | Apple TV | Apple app | apple/App/TvSets.swift | Built, untested |
| OTH-033 | Retry screen when a server page fails to open ("This page couldn't open…") with Try again and Back | — | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Done: a page that fails shows Retry, and Back returns (test: a_page_that_fails_says_why_and_can_be_tried_again) |
| OTH-034 | Screen saver blocked during playback | Keeps screen on while picture plays (phone and TV) | all | Android app | player/PlayerScreen.kt, tv/LiveTv.kt | Built, untested |
| OTH-035 | Screen stays awake while a server page or game is open | Automatic | iPhone, iPad, Vision Pro | Apple app | apple/App/WebPlayerView.swift | Built, untested |
| OTH-036 | Server identity warning and removal | Identity changed warning with Trust or Remove | all | Android app | App.kt, ConnectScreens.kt | Done: changed-key warning with trust or remove (test: a_server_that_shows_another_key_is_not_signed_in_to_until_it_is_trusted_again) |
| OTH-037 | Server pages in a web view | Books, disc menus, the TV guide settings and other server pages open in the app on iPhone and iPad | iPhone, iPad | Apple kit | WittyKit/ServerPages.swift, WittyKit/Rigs.swift | Built, untested |
| OTH-038 | Server pages inside the app | Server's own pages open with the app's bar (Back) and sign-in cookie kept to that server | all | Android app | WebPages.kt, WebPlayer.kt | Built, untested |
| OTH-039 | Server unreachable and lost contact | "Server out of reach" with Try again; "Lost contact with your server" messages; retries | all | Android app | App.kt, ConnectScreens.kt, WebHome.kt | Built, untested |
| OTH-040 | Server-defined menus, pages and modules (SDUI) render inside the shell | Server menu order and layout | all | Apple app | apple/App/Shell.swift | Built, untested |
| OTH-041 | Server-driven pages | Pages rendered by the server for this profile and device; rows, cards, hero, dock, tabs, focus order | all | Apple kit | WittyKit/SDUI/SDUIScreen.swift, WittyKit/SDUI/SDUIClient.swift | Built, untested |
| OTH-042 | Settings and You are one menu entry at the end; hidden entries follow the household's and server's placement rules | — | all | Apple app | apple/App/ShellFrame.swift | Built, untested |
| OTH-043 | Shared shake-on-error animation honours Reduce Motion (no shake when reduced) | — | all | Apple app | apple/App/SignInKit.swift | Not needed: nothing shakes |
| OTH-044 | Shell re-drawn per server and per person (switching server or profile starts a fresh first screen) | — | all | Apple app | apple/App/WittyMediaApp.swift, apple/App/Shell.swift | Built, untested |
| OTH-045 | Sign-in background glow and Apple TV backdrop image | Apple TV has a backdrop image | all | Apple app | apple/App/SignInKit.swift | Built, untested |
| OTH-046 | Try again and "Scan again" on failed history items, with the error and suggested fix shown | Retry (scan tasks are labelled "Scan again") | iPhone, iPad, Vision Pro | Apple app | apple/App/ShellParts.swift | Built, untested |
| OTH-047 | Watch-on-device pause when screen is off | Pauses film on leaving; resumes on return only if asked | all | Android app | player/PlayerScreen.kt | Built, untested |
| OTH-048 | Watch-party and remote item links | Items open from links with sign-in first | all | Apple kit | WittyKit/DeepLink.swift | Built, untested |
| OTH-049 | Web player for server pages opened in-app (games page, pages under the strip) | Opened in-app on iPhone/iPad/Vision Pro | iPhone, iPad, Vision Pro | Apple app | apple/App/Shell.swift, apple/App/WebPlayerView.swift | Built, untested |


| OTH-050 | Up next and autoplay | Server answers `next` with the playback; a card near the end with Play now and Cancel when `autoplay` and `countdownSec` > 0; goes straight on at 0 (songs) | all | Web app | web/src/app/player/MediaPlayer.tsx | Built, untested |
| OTH-051 | Continue from another device | `listQueues` shows the other sign-ins of the account; the bar says "Continue from <device>" with the current title; `startQueue {from}` takes it over | all | Web app | web/src/app/player/queue.ts | Done in Rust, made-up server only |
