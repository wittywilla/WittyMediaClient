# WittyMediaClient as one Rust app

The design of WittyMediaClient for 0.10.0-alpha: one Rust code base for every device, in place of the Electron, Swift
and Kotlin apps. For the owner, and for the sessions building the client, the server, the module SDK and the SDUI SDK.

**Status on 2026-12-15:** design written; the first slice is being built on the branch `rust-rebuild`.
[What's built](#whats-built) says what has actually been run. Nothing here is released.

- [The decisions in short](#the-decisions-in-short)
- [The UI toolkit](#the-ui-toolkit)
- [How the app is put together](#how-the-app-is-put-together)
- [Running on low-end hardware](#running-on-low-end-hardware)
- [Video and audio](#video-and-audio)
- [Server-driven pages](#server-driven-pages)
- [Modules in the app](#modules-in-the-app)
- [The client API](#the-client-api)
- [Accessibility](#accessibility)
- [Remotes, controllers, touch and keyboards](#remotes-controllers-touch-and-keyboards)
- [What each system provides](#what-each-system-provides)
- [The platform code that's left](#the-platform-code-thats-left)
- [Packaging, signing and stores](#packaging-signing-and-stores)
- [Versions and channels](#versions-and-channels)
- [Testing and CI](#testing-and-ci)
- [How leading apps do it](#how-leading-apps-do-it)
- [Changes to the UI, and why](#changes-to-the-ui-and-why)
- [Moving over](#moving-over)
- [Risks](#risks)
- [Decisions for the owner](#decisions-for-the-owner)
- [What's built](#whats-built)
- [Windows handoff](#windows-handoff)

## The decisions in short

| Question | Decision |
|---|---|
| UI toolkit | **No widget framework.** A thin shell of our own on `winit` (windows and input), `vello_gpu` on `wgpu` (drawing with the GPU), `vello_cpu` (drawing without one), `parley` (text) and AccessKit (screen readers) |
| Who lays pages out | The SDUI SDK's `witty-screens` crate makes a *scene*: positioned boxes, text, pictures, focus and accessibility. The app paints it. The app's own screens make the same kind of scene |
| Playback | **One engine everywhere:** WittyMediaPlayer's `wmp-media` (FFmpeg, LGPL build, bundled). The client draws the picture, its controls and the subtitles, so every platform looks the same. See [One engine](#one-engine-wittymediaplayers-wmp-media-2026-12-18) |
| Networking | `witty-client-api`, generated from the server's OpenAPI, over HTTPS or peer to peer |
| Platform code | Rust wherever the system can be called from Rust. Small pieces of Kotlin and Swift only where the system demands a class or an extension written in them |
| The old apps | Each is deleted in the change that replaces it |

## The UI toolkit

### What it has to do

Draw the same on ten kinds of device, including Apple TV, where there is no web view and few toolkits run at all. Be
spoken by each system's own screen reader. Be driven with four arrows and OK. Shape every script, right to left
included. Start fast and sit idle on a cheap TV box. Be allowed in every store. And take its layout from the SDUI
crate, because that's how layout stays the same everywhere.

### The options

Versions and claims were checked on 2026-12-15 from each project's own pages and crates. "Not stated" means we found
no claim either way, not that it's missing.

| Option | Apple TV | Android and iOS | Screen readers | Verdict |
|---|---|---|---|---|
| **Own shell: winit, Vello, Parley, AccessKit** | `winit-uikit` covers tvOS, and all of it **compiles for tvOS** here | Yes, both | AccessKit has Windows, macOS, Linux and FreeBSD, Android and iOS adapters | **Chosen** |
| **Slint** 1.19 | Not stated | Yes | Through AccessKit on desktop; we couldn't confirm mobile | Its own layout language and its own layout: pages would be laid out twice. Licence is GPL, royalty-free with attribution, or paid |
| **egui** 0.38 | No | Android | AccessKit | Redraws in immediate mode: costly on weak hardware, and hard to make look like a finished TV app |
| **iced** 0.14 | No | No | None stated | Desktop only |
| **Masonry and Xilem** 0.5 | No | Android, early | AccessKit | The same foundations as ours plus a widget tree we wouldn't use. Calls itself experimental |
| **Dioxus Native (Blitz)** 0.3 beta | No | Android | AccessKit, in part | An HTML and CSS engine. Beta, and heavier than we need |
| **Makepad** 1.0 | **Yes** | Yes | **None stated** | The only full toolkit that claims tvOS. Without screen readers it's out |
| **GPUI** 0.3, **Freya** 0.6 alpha | No | No | Partial | Desktop only |
| **Tauri**, or any web view | No web view exists | Yes | The browser's | Ruled out: the owner wants no web page in a frame |
| **Qt or Flutter with Rust beneath** | Community ports at best | Yes | Yes | Not a Rust app: the UI would be in another language, with a large runtime |

**Why our own shell wins.** A toolkit gives you three things: widgets, layout and a way to paint. SDUI already decides
the first two. What's left is painting boxes, text and pictures, which Vello and Parley do, and telling the system what's
on the screen, which AccessKit does. Any full toolkit would bring a second layout engine to fight and megabytes we don't
use, on the weakest devices we support. Our shell is a few thousand lines that we own.

**What it costs.** We build text fields, scrolling physics and animation ourselves. And the foundations are young:
`vello_gpu` (called `vello_hybrid` until 0.3) calls itself slightly less mature than its CPU sibling, and `winit` 0.31 is a beta (the one with tvOS).
Both are pinned, and [Risks](#risks) has the ways out.

### Drawing without a GPU

`vello_gpu` needs OpenGL ES 3, Vulkan, Metal or Direct3D 12. Some old PCs have no working driver, and the cheapest old
TV sticks have GPUs that stop at OpenGL ES 2. There the app draws with `vello_cpu`, through the **same painting
function**, so the picture is the same. Tests draw this way too.

## How the app is put together

```
witty-client      the app: screens, navigation, sign-in, the queue, settings
  ├─ witty-shell     window, input, focus, accessibility, when to draw
  │    └─ witty-paint    scene → pixels, on the GPU or in memory
  ├─ witty-page      page → scene, and a row's items as they're needed
  │    └─ witty-screens  lays pages out (from WittyMediaSDK, as all but the app, the player and the calls)
  ├─ witty-player    the one engine (wmp-media), fed from the server
  └─ witty-client-api  typed calls (from the WittyMediaServer repository)
witty-text        fonts, and measuring and shaping words
witty-scene       what a screen is: the types all of the above share
witty-mock-server a made-up server for tests, with made-up titles
```

| Crate | Knows nothing about |
|---|---|
| `witty-scene` | GPUs, windows, the network. Plain data, so any tool can make or check one |
| `witty-paint` | Windows and input. The SDUI previewer and Studio draw with it |
| `witty-text` | Windows and GPUs, so the SDUI editor can measure words the way the app does |
| `witty-page` | The server. It says which addresses it needs, and is given the answers |
| `witty-shell` | The server, pages and playback. Studio uses it for its window |
| `witty-player` | Pages. It's given an address and a surface |

`witty-shell`, `-scene`, `-paint`, `-text`, `-page`, `-webview`, `-webview-system`, `-webview-gtk`, `-visualizer`,
`-mock-server`, `-credits` and `-screens` are in [WittyMediaSDK](https://github.com/wittywilla/WittyMediaSDK) (its
`docs/app`), all at one commit set in `Cargo.toml`; a path like `witty-shell/src` below is there, in `crates/`. To change
one, change it there, send it, and move the commit here. `witty-client-api` is in WittyMediaServer. Here are `witty-client`,
`-player`, `-game`, `-sound` and `-away`, and two that only make programs of the SDK's crates: `web-view-library`
(`libwitty_webview_gtk.so`) and `tools` (`witty-credits`, `witty-mock-server`).

**Text measuring** lives in `witty-text` for now. WittyMediaSDK has another, `witty-screens-text`, so the editor breaks lines
where the app does. We move to it once it uses the same parley as the rest of the app and can lay out lines for painting, so measuring and
drawing can't disagree.

**A module's own views** hold no sign-in. A view asks the app over a message port (JSON-RPC, `view-bridge.json` in
WittyMediaSDK), and the app makes the call as the person who is signed in, only to that module's routes. Apple TV has no
web view, so it says the view isn't available there.

**Signing in with a code** uses the server's pairings: the app shows a code, and asks every 3 seconds whether someone
signed in elsewhere has approved it.

**Threads.** The window thread draws and handles input, and never waits for anything. Network, picture decoding and files
run on a small pool and send messages back. Each message wakes the window once.

## Running on low-end hardware

The owner: efficiency is a **major priority**, and "even a garbage PC" must run most of what we offer. This is part of
the 0.10.0-alpha release gate.

### The devices we design for

| | Reference low-end device |
|---|---|
| **PC** | Two 64-bit cores from about 2010, 4 GB of memory, 1366×768, **no usable GPU** |
| **TV box** | Four small 32-bit ARM cores, 1 GB of memory shared with the system, 1080p, OpenGL ES 2 or 3, Android 6 or later |
| **Phone** | Four to eight small ARM cores, 2 GB of memory, Android 6 or later |
| **Apple** | The oldest devices on iOS and tvOS 16 |

### Budgets

Memory is the app's own, without the GPU driver's share, which we can't control and report separately.

| | PC | TV box | Phone | How it's measured |
|---|---|---|---|---|
| Memory on Home, idle | 90 MB | 70 MB | 80 MB | Resident memory, 10 seconds after Home is drawn |
| Memory playing a film | 160 MB | 130 MB | 130 MB | The same, after a minute of 1080p |
| Frames drawn while idle | **0** | **0** | **0** | A counter in the shell |
| CPU while idle | Under 0.5% | Under 1% | Under 1% | Over 30 seconds |
| Start to first picture on the screen | 0.7 s | 2.0 s | 1.2 s | A log line at the first frame |
| A key press to focus having moved | 50 ms | 80 ms | 80 ms | The shell times each input to its frame |
| Decoded pictures kept | 64 MB | 32 MB | 32 MB | A hard limit in the cache |
| Download size, one processor | 45 MB | 25 MB | 25 MB | The package itself: reported, never failing |

These are targets, not results. CI measures them on fixed runners and prints the change from the last build. **Features
come first** (the owner, 2026-12-18): no feature is dropped, shrunk, stubbed or put off to meet a number here. Idle
(frames, CPU and memory with nothing happening) fails a build. The busy numbers are alarms: when a feature needs more, its
pull request raises the number with a one-line reason and keeps the feature. Size is measured and reported only, and
builds are made for speed, never for size. Real reference devices are checked by hand before a release.

**Rust is a new chapter** (the owner, 2026-12-18). The client talks only to the 0.10.0 Rust server and keeps nothing of
the old apps: no reading their settings, downloads or caches, no migrations, no aliases or old field names, and no
fallbacks for a server missing a call (a call the server hasn't built yet shows its problem's words like any other).
Each feature is built the most efficient Rust way; the old apps' formats and shapes are not targets.

### How they're met

- **Nothing is drawn unless something changed.** No timer redraws the screen. A still Home costs nothing.
- **Pictures are asked for at the size they're shown**, so the server does the shrinking, and are decoded once at that
  size. The cache has a limit in bytes: the least recently seen go first, and go from the GPU at the same time.
- **Rows and grids hold only what's on screen,** and a little more. A library of 50,000 titles costs what 50 do.
- **Moving focus never lays the page out again.** It repaints.
- **Video isn't copied through the UI.** It has a layer of its own, which the system or the TV's video hardware puts
  under ours.
- **Motion follows the device.** With software drawing, or when frames are late, transitions become cuts. "Reduce motion"
  does the same.
- **One small async runtime, few threads, no garbage collector, no script engine.**

## Video and audio

### One engine: WittyMediaPlayer's `wmp-media` (2026-12-18)

`wmp-media` (WittyMediaPlayer, pinned by commit in `Cargo.toml`) is the one engine on every platform. libmpv, AVPlayer
and Android's MediaPlayer are gone, with all of their code. Two engines per platform meant two sets of bugs, two ways to
draw, and a different picture and sound from one device to the next; one engine we own is the same everywhere. Conditions
on it, set by the coordinator:

1. **LGPL only.** The FFmpeg that ships is built LGPL-only (no `--enable-gpl`, no `--enable-nonfree`), by WittyMediaPlayer's
   own scripts (`scripts/ffmpeg-components.sh` there), as shared libraries that sit beside the app and can be replaced.
   Where FFmpeg is linked statically (iOS and tvOS), each release also ships what the LGPL asks for relinking.
2. **Everything the licence allows.** Every decoder, demuxer, parser and filter that the build's licence allows is enabled.
   CI prints a size line per platform, as a report only.
3. **Picture in picture and casting are in the player API**, not in each app, when they come.

**What plays where (2026-12-19).** Every platform has the engine: there is no build without a player any more (the
`engine` feature and `--no-default-features` are gone).

| Platform | FFmpeg | Hardware decoding | Sound | Proven in CI by |
|---|---|---|---|---|
| Windows (x86-64), macOS | `scripts/ffmpeg.sh` (WittyMediaPlayer's scripts at the pinned commit), bundled beside the app by `scripts/bundle-ffmpeg.sh`, on Windows with the MinGW thread library it needs | D3D11VA; VideoToolbox | WASAPI; Core Audio | `clean`: `--selftest-play` with only the system's own libraries |
| Linux | The same, with its own libva, built inside Ubuntu 22.04 (`scripts/linux-baseline.sh`) | VA-API, with the system's drivers | ALSA | `clean-linux`: built in Ubuntu 22.04, played in a bare Ubuntu 22.04 container |
| iPhone, iPad, Apple TV | WittyMediaPlayer's `setup-toolchain-cross.sh`, static, store profile (LGPL only) | VideoToolbox | Core Audio (tvOS too) | `apple`: device and simulator builds; the simulators play a clip, and so does the app linked again from its relink kit |
| Android (64- and 32-bit ARM, x86-64) | The same, shared libraries in the APK, store profile, built with the NDK | MediaCodec (NDK, buffer output) | AAudio | `android`: the x86-64 build plays a clip in an emulator |
| FreeBSD (x86-64) | The same, cross-built from Linux against FreeBSD 14.5's base system, bundled beside the app | None yet: VA-API would need libva bundled, as Linux has it | OSS (cpal's main line) | `freebsd`: plays a clip in a FreeBSD 14.5 machine |
| Windows on ARM | The same, cross-built from Linux with llvm-mingw, bundled | D3D11VA | WASAPI | `windows-arm`: built on x86-64 Windows, its libraries checked, played on an ARM64 Windows machine |

*State on 2026-12-22:* every row's job has passed but the Apple ones. The app builds and links for iPhone and Apple TV with
this engine; linking it again from its relink kit failed there. The cause was cargo's coloured output: the code that ends
the colour was stuck to the last library's name (`-lm`), so the linker looked for a library called that. `relink-kit.sh`
now asks cargo for no colour and takes any codes out. Nothing has played on an iPhone, iPad, Apple TV or their simulators
with this engine in CI yet.

The oldest iPhone and Apple TV system the app is for is 16.0, as its FFmpeg's. A build for one of them sets
`IPHONEOS_DEPLOYMENT_TARGET=16.0` or `TVOS_DEPLOYMENT_TARGET=16.0` (only its own; CI's `apple` job and `relink-kit.sh`
do). They were in `.cargo/config.toml`, which set both for every build, and the C compiler then refused to build for
macOS ("conflicting deployment targets"): the macOS jobs failed on it.

**How it is split.**

- `witty-player` is the client's side of the engine, and small: `remote` reads what the server sends (a file by HTTP
  `Range` requests, `Ranged`; the server's HLS by its playlist, `Hls`, with `m3u8-rs`), and `Player` wraps
  `wmp_media::Player` and says what plays in the client's words (`Status`, `Snapshot`, `Track`, `Chapter`).
- `witty-client`'s `engine::Engine` is the one trait the app plays through, and `engine::Wmp` is the engine's. Tests give
  the app engines of their own that play nothing.

**Decisions, with their reasons.**

1. **The network stays out of the engine.** WittyMediaPlayer is built with no network code (`--disable-network`, only the
   `file` protocol). The client feeds it bytes instead (`MediaSource::Stream`), so the player keeps its guarantee and the
   client keeps one HTTP stack (ureq and rustls, as its API calls). A file is read by one open response, with short gaps
   forward read through and anything else asked for again from there.
   A connection that breaks is asked for again from where it stopped, three times with a longer wait each time (a part
   of HLS likewise); an answer that asking again won't change (a 404) is not. The engine takes any read that failed
   for the end of the film, so a source that gives up keeps why (`remote::Trouble`), and `Player` says Failed, not
   Ended, when the engine ends after that: a server that went away mid-film must not start what comes next.
2. **HLS is read by the client.** The server converts into fragmented-MP4 HLS (a VOD playlist written ahead, or one that
   grows). `Hls` hands the engine the init segment and then the segments in turn as one stream, holding one segment at a
   time; seeking back into what was read fetches that piece again. A far seek opens a new stream from the segment the
   time falls in, and the engine's time is offset by where that stream starts. A ladder plays its best rung; a growing
   playlist is read again every half segment until the next segment is listed. Nothing else in the app knows HLS exists.
3. **Opening never waits on the network.** `Player::open` asks the server what the address is (file or playlist) on a
   thread of its own, then hands the engine its source; until then the state is Loading, and a stop or another open in
   the meantime drops the answer.
4. **The engine and the sound device exist only while something plays.** An open sound device plays silence all the
   time, which an app with nothing playing mustn't cost: the engine is made on `open` and let go on `stop`, on a thread
   of its own so the window never waits. Idle and paused cost nothing: no timer runs, the window is woken by the engine's
   waker (state changes, at most four a second while playing) and its frame event (a new picture).
5. **The client draws the picture and the subtitles.** Each frame comes as YUV planes or RGBA (`VideoFrame`) and is drawn
   by `witty-paint` where the scene has its video, so how it sits is the client's: `witty_paint::Placement` (the part of
   the frame shown, its shape, contain, cover or stretch, zoom), made from what the viewer chose (fit, zoom, shape, one eye
   of a side-by-side or over-under 3D picture, or both eyes in red and cyan). Subtitle words come from the engine's cues
   and are drawn by the player screen with the viewer's look (size, colour, outline, shadow or box), the same on every
   platform; the scene is made again only when the words change. Picture subtitles (PGS, DVD, DVB, XSUB) come from the
   engine as RGBA with a place in the frame, and go to the painter with the frame (`Video::subtitles`, `Overlay`): they
   are placed with the same transform as the picture (so a zoom, a crop or one eye moves them too), cut to it, sent to
   the GPU once per cue and let go when the cue ends. So the device says it draws them, and the server burns none in.
6. **What the device says it plays is the engine's list,** the same everywhere (`device::plays`): the build's containers,
   H.264, HEVC, AV1 and VP9 to 10 bits with HDR10 and HLG (tone-mapped by the client's shader), VP8, MPEG-2, MPEG-4, VC-1,
   and every sound codec it decodes, mixed down to what the device plays.
7. **Not yet:** disc menus (the server sends titles, not menus), surround passthrough, and hardware decoding on FreeBSD.
   Anamorphic video (a DVD, many broadcasts) is shown in its own shape: `VideoFrame::sar` goes into `Placement::shape`.
8. **Red and cyan** are mixed where the frame is turned into colour: `Placement::anaglyph` makes the shader (and the
   CPU's `Video::to_rgba`, its reference) put the left eye's red with the right eye's green and blue into the left eye's
   half, which the placement then shows. Plain SDR RGBA frames go through the converter too while it is on. The file
   doesn't say how its pair is stored: a frame narrower than about square is taken as over-under, any other as side by
   side. An eye of a squeezed (half) pair is shown in the frame's shape, one of a full pair in its half's.
9. **iPhone, iPad and Apple TV link FFmpeg statically**, so each build makes a relink kit (`packaging/ios/relink-kit.sh`):
   the app as a static library without FFmpeg (WittyMediaPlayer's `ffmpeg-sys-next` links FFmpeg `static:-bundle`
   there), a three-line `main` and the link command. CI links the kit again with the same FFmpeg and plays a clip with
   the result, so the kit is known to work. Dynamic frameworks would also do, but a static app is what was asked for and
   the kit is the LGPL's own way for it.
10. **Android's hardware decoding** is MediaCodec through FFmpeg's own `*_mediacodec` decoders, on the NDK's AMediaCodec
   (no Java VM hookup), with the pictures in ordinary memory; the engine falls back to software in the middle of a
   stream as on the others.

**Clean-machine check.** `witty-client --selftest-play <clip>` plays a clip with no window and no sound, and fails unless
pictures came and the clock ran. CI's `clean` job builds the release app, bundles FFmpeg, and runs it: on Linux in a bare
Ubuntu 22.04 container with no FFmpeg, mpv or VLC (only the system's sound library, and no web view), on macOS after checking `otool -L` loads
nothing from Homebrew, and on Windows after checking `llvm-objdump` lists only Windows' own DLLs and the bundled ones. The
clip is made up (a test pattern and a tone, in `crates/witty-player/tests/data`), as are the HLS segments the tests serve. A
Linux program needs a C library at least as new as the one it was built with, so Linux releases are built inside Ubuntu
22.04 (`scripts/linux-baseline.sh`, docker or podman, nothing installed on the machine) and the check plays it in a bare
Ubuntu 22.04: it runs there and on everything newer. The other systems' jobs play the same clip where CI has a machine
for them (table above).

### HDR and YUV frames

`witty_paint::Video` is what an app hands over for the `Paint::Video` node, as the engine makes it:

```rust
pub struct Video<'a> {
    pub width: u32, pub height: u32,
    pub pixels: Pixels<'a>,
    pub hdr: Option<Hdr>,        // None = SDR
    pub full_range: bool,        // YUV only: all codes rather than 16-235 (64-940 in 10 bits)
    pub serial: u64,             // changes when the picture does; the GPU takes bytes only then
    pub placement: Placement,    // the part shown, its shape, contain/cover/stretch, zoom
}
pub enum Pixels<'a> {
    Rgba(&'a [u8]),              // 8-bit, tight rows, opaque
    Nv12(Planes<'a>),            // 8-bit 4:2:0, Y then interleaved UV
    P010(Planes<'a>),            // 10-bit 4:2:0, little-endian u16, code << 6
    Held(&'a dyn Held),          // NV12 or P010 in the graphics card's memory, as the system's decoder left it
}
pub struct Planes<'a> { pub y: &'a [u8], pub y_stride: usize, pub uv: &'a [u8], pub uv_stride: usize } // strides in bytes
pub struct Hdr { pub transfer: Transfer /* Pq | Hlg */, pub primaries: Primaries /* Bt2020 */, pub peak_nits: Option<f32> }
```

Decisions, with reasons:

1. **The frame is converted into the film's own RGBA texture by one render pass, and the scene draws that like before.**
   Vello's drawing path doesn't change, so nothing else could drift. The converter (pipeline, uniform) is only made when
   a frame is not plain SDR RGBA; those frames are copied straight in, as they always were, so the low-end budgets are
   untouched.
2. **The shader is the player's `video.wgsl`**: `pq_to_light`, the Reinhard roll-off (white at 400 nits), the
   BT.2020 to BT.709 matrix, and the `yuv2rgb` matrix uniform (column by column). Changes: the plane textures are read with
   `textureLoad` and chroma is smoothed by hand, so 10-bit works on GPUs and APIs without 16-bit normalised textures
   (P010's samples are uploaded as pairs of bytes in R8 and Rgba8 textures, and put together in the shader). HLG was added
   (inverse curve, system gamma 1.2 adjusted for the screen's peak, then the same roll-off).
3. **Matrices:** BT.709 for SDR and BT.2020 for HDR, limited or full range per `full_range`, built by one function
   (`yuv_matrix`) that both the shader's uniform and the CPU use. `peak_nits` sets HLG's screen peak (1000 when unknown);
   PQ is mapped as the player does and doesn't need it. Chroma is centre-sited, which is close enough for 4:2:0.
4. **Without a GPU** (`render`, vello_cpu) the same conversion runs on the CPU (`Video::to_rgba`): correct, slower, and it
   is the reference the GPU test compares with. A frame whose bytes are shorter than its size says is not drawn.
5. **Tests:** the WGSL is parsed and validated with naga; the PQ and HLG curves, the matrices, NV12 and P010 are checked
   on made-up pixels with known values; a GPU test (skipped without a GPU) compares the shader with the CPU on six
   frame kinds.

6. **On Apple's systems a picture stays where VideoToolbox put it** (`system/surface.rs`): its planes become Metal textures
   through the system's texture store, and the converter reads those. When that fails once, or the processor decoded the
   picture, the planes are copied as everywhere else. A test on a Mac decodes HEVC it encodes itself and compares the two
   ways pixel by pixel. The small window gets the decoder's own buffer, or a copy when subtitles have to be drawn in it.

7. **HDR on Apple's screens that have it, and ten bits:** while a film of ten bits is on, the window is drawn in
   `Rgba16Float` (`witty-shell`'s `bright.rs`), as sRGB writes colours. With HDR, on a screen that can be brighter than
   white, white is 203 nits (ITU-R BT.2408) and brighter light goes on past 1, bent to what the screen gives at that moment
   (ITU-R BT.2390). On other screens the film is tone-mapped as in 2, without being cut to eight bits. The window is as it
   was once the film is gone. An Apple TV is asked for the film's frame rate and range (`system/display.rs`).

Tests never make a sound: the engine's tests (`witty-player`) play the made-up clips on `wmp-media`'s null sink, from a
file, from a small HTTP server by ranges, and as HLS, and check pictures, tracks, chapters, seeking and failures.

### The player's controls, tracks and what's kept

`Player` also does what the controls need, each method with a default that does nothing, so an engine says only what it
can: `step` (go on or back by seconds), `tracks` and `select` (sound and subtitles, as the engine numbers them), `speed`
and `set_speed` (0.5 to 2, held in range by the engine), `volume` and `set_volume` (0 to 1, apart from `mute`) and
`chapters`. The engine's tracks are `wmp-media`'s stream indexes; choosing one switches its decoder in place.

**The server names the tracks, the engine switches them.** The playback answer lists the sound and subtitle tracks, with
language, channels and forced. The app shows those, in words ("English · 5.1"), and matches each to the engine's track
at the same place when both have as many, and else by language. A track the engine has no match for isn't offered, as it
would do nothing. Where the server lists none, the engine's own list is used. Nothing here asks the server for another
stream, so a transcode that only holds one sound track offers only that one; choosing another track of it needs a new
playback, which is not built.

**The screen.** Back and a Settings button at the top, a seek bar with the time and what's left, and Play or Pause,
back 10 s and on 30 s below it (the steps can be changed in the kept file). Left and right step when the controls are
away, and on the seek bar. The bar is a hundred parts that can be pressed, because a press says what it hit and not
where; there's no dragging yet. Settings is a sheet with Audio, Subtitles (Off first) and Speed, and a list that scrolls.
It, the buttons and the bar are all stops for focus, so a remote, keyboard, touch and mouse each reach them, and Back
closes the sheet before it leaves the film. They look the same on every system, as they're one scene.

**Idle.** The controls go after 4 s of playing with no input, and any press, tap or move of focus brings them back. The
clock ticks once a second only while they're shown. Hidden, or under the sheet, the app is woken only when the film's
place is next due to be kept (every 10 s) or when it will end, and nothing is redrawn.

**What's kept.** `playing.json`, beside the sign-in and in the same folder: the language of the sound, the language of
subtitles or off, the speed, and the two steps. Speed goes to the engine as the film opens; the languages once the
engine says it has loaded and knows its tracks. When someone never chose, the server's choice stands. Tested with the
made-up server and a player that says it has two sounds and two subtitles; the engine's own tests set speed, volume and
tracks on a real clip.

### Video controls

Everything the viewer sees and presses over a film that is not the picture itself. Written against `crates/witty-client/src/engine.rs` (the `Engine` trait: a `Snapshot` to read, a few commands, and `Features` saying what an engine can do beyond playing), so that moving to the shared engine is one new implementation and no change here. Today's `Today` wraps the `Player` of each system and says it can do none of the extras. The logic is in `crates/witty-client/src/video/` and looks at no clock and draws nothing (it is given the film's place and the instant): `quality` (the ladder and the guard), `segments` (skipping), `filters` (content filters), `viewing` (what is kept), `pages` (the sheet's pages as lines), `shortcuts` (the one table of keys), `info`. `app/viewing.rs` puts it to the engine and the server; `screens/video.rs` draws what is over the picture.

**The settings sheet** keeps its Audio, Subtitles and Speed tabs and has a **More** tab beside them. More is a list of pages (Quality, Picture, Subtitle look, Scenes, Skipping, Content filters, 3D when the title is, How this is playing, Viewing settings, Keys), each with "‹ More" first. A line is a radio, a switch, a link, or words only, and says so to a screen reader. *Why a tab and not a menu:* the tabs, the list, the focus order and the reading are already one thing that keys, remote, touch and screen reader all reach; a second kind of menu would be a second thing to keep the same on every system.

**What is kept, and for whom.** `viewing.json`, beside the sign-in. Picture (fit, zoom, shape), the look of subtitles, quality and 3D are the device's, and a title may have its own (More says "Everything" or "This title" at the head of those pages, and has "Put this title's choices back"; the most kept titles is 200). Skipping and the two switches under Viewing settings are the device's only. Content filters are the profile's, kept on the server.

**Quality.** Auto, Original, 1080p, 720p, 480p, 360p, 240p (`h720-b4000` and the like in `PlaybackRequest.quality`; Auto is left out). The server doesn't list sizes, so the ladder is fixed here. Choosing one asks the server for the playback again at the place the film has got to (`Done::Replayed`), opens it there, and ends the old playing; the film goes on until the answer comes, and a refusal is said and changes nothing. The **guard** goes down one size after two stalls inside a minute, tries one size up after five good minutes, and gives up going up when a stall comes within 90 seconds of it. It reads `Snapshot.stalls` and is armed only when the engine says `Features.buffered`, because only then does the engine wake the app on its own: polling for it would cost the idle budget. It can be turned off under Viewing settings, and the lowered size is said in "How this is playing".

**Skipping.** Each part a title marks (`Playback.segments`) is a Skip button over the picture while it plays, and the viewer chooses per kind: as the title says (its `action`), a button, by itself, or off. By itself skips at once when the film is playing and within three seconds of the start of the part, once per part, and says "Skipped the intro. Undo" for eight seconds (said to a screen reader too). The next time a part begins or ends, or the undo goes, is the app's due time, so a film that is playing with nothing marked near costs nothing. The button is a stop for focus and, with the controls away, is the default one, so Enter or OK on a remote takes it.

**Content filters** (`Playback.filters`): the server sends everything, to a child too, and the app does the filtering by the profile's own `contentFilters` (off, warn, mute or skip for each kind, from a strength). A mark's own `action` and `label` are never gone by or shown. It is a parental control, so it fails closed: filters that couldn't be read skip every marked part, a kind or an action this app doesn't know is "other" and "skip", and the picture of a skipped part isn't drawn even before the player has left it. They are read again as each marked title starts, and on the server's word. A seek, a resume and another device's remote never land in a skipped part. A copy on the device keeps its title's marks and the account's last known filters; one without marks isn't played for a child whose filters would need them. Discs have no filters, so a child's isn't opened when it has such parts. In a watch party the player waits past the part until the others are there. Only grown-ups see the choices (the player's sheet, While watching in the settings); a child's are on the server's page about the profile. Live TV and modules' streams have no marks. The logic is `video/filters.rs`, and `app/filtering.rs` puts it to the player.

**Scenes** (`Playback.chapters`): ticks on the seek bar, the part marked for skipping shaded, the scene's name read with the seek bar's place, and More, Scenes as a list that goes to the scene pressed. *Not done:* pictures of the scenes, which the server gives (`PlaybackChapter.picture`) and a grid would show.

**What plays next** is offered from where the server says (`NextUp.showAtMs`, the start of the credits) and counted down only in the last seconds, as before. The queue's own controls are the queue's.

**How this is playing** (More, or I): how the server sends it (direct, rewrapped, converted) and why (`Playback.method`, `reasons`, `route`), the quality asked and the one in use, the shape and 3D, the place, and from the engine what it says it is doing. The engine's numbers (frames dropped, the codecs, the buffer) come with the shared engine; until then the lines it has no value for are left out.

**Keys** are one table (`shortcuts.rs`): the keys read it and the Keys page lists it, so they can't differ, and each line of the page can be pressed too. Space or K, J and L, 0 to 9, M, C, A, [ and ], `\`, S, comma and full stop, N and P, Z, X, V, W, F, I and ? or H; Up and Down are volume and Left and Right the steps, as the shell gives them.

**The corner.** Mini (or U) keeps the film playing in a card over the foot of the page: the picture, and Play or Pause, Open and Stop. With "Back keeps a film playing in the corner" on (off by default, so Back still stops a film) Back does the same. *Not the module-view corner of the frame:* that one is the frame's, for a module's own view; this one is the film, so it is in the bar's place and draws no frame buttons.

**The remote** is a card of the keys of a disc's menu (Top, Menu, Return, the four arrows, OK, Angle); while it is up the arrow keys go to the disc. It is offered only where the engine says `Features.disc_menu`.

**What an engine that can't do it does.** Picture, subtitle look and the engine's 3D ways are kept and put to the engine when it says it can (`Features.picture`, `subtitle_look`, `three_d`); the sheet says "This player can't do this yet. Your choice is kept, and applies when it can" and the lines still work. 3D as **One eye, made by the server** needs nothing of the engine: it asks the server again with `flatten3d`.

**Owed by the shared engine (`wmp-media`):** `Snapshot` with `stalls` and `buffered`, `Features`, `changed()` (so a quiet engine wakes the app and the app need not poll), `set_picture` (fit, zoom, shape), `set_subtitle_look`, `set_three_d` (side by side, over-under, red and cyan), `disc_key`, and per-playing stats. Tested: the logic by unit tests on given instants (nothing looks at a clock), the screens' scenes for reachability and names, and one journey (`the_video_controls_…`) on the made-up server, which serves a title with scenes, parts to skip, filters, 3D and credits for it. Not tried on a device, with a real engine, or with a screen reader.

### Discs

A DVD or Blu-ray is played by its module on the server; `crates/witty-client/src/disc` is the player for it. The route is `/play/disc/<module>/<item>`, and its query says how to start (`mode`, `menu`, `ttn`, `chapter`, `episode`, `t`, `resume`, `fx`, `angle`, `audio`, `subtitle`).

- **What decides is pure.** `show.rs` takes the module's answers, the player's state, the time and the viewer's keys, and gives orders back (open this stream, seek, send this action, play that sound). `plan.rs`, `subs.rs`, `stall.rs`, `remote.rs`, `route.rs` and `prefs.rs` hold the other rules. `mod.rs` (`Deck`) carries the orders out, and `draw.rs` draws plain values.
- **`stage.rs` is the only file that touches the engine**: it opens the stream and passes the 3D choice on. The picture goes where the scene has its video.
- **Sessions.** Opening waits 60 seconds. A disc that opens after the viewer left is closed as soon as it has; leaving, signing out, playing something else and closing the app close it too.
- **Menus.** The module's overlay and highlight pictures are layers of the scene over the picture, asked for in the pixels they are seen in. Each button is a node named "Menu option N of M", and the arrows follow the disc's links. An arrow that leads nowhere goes to the controls. The highlights next to the lit one are fetched ahead.
- **A disc's own programs** (Blu-ray Java) are polled on a thread of their own, only while they are on screen. The arrows and Enter go to them while focus is on the picture; Tab, a tap or the remote reaches the controls.
- **Idle.** A menu on a still picture sets no alarm and asks for nothing. `Deck::wake` compares what is seen before and after, and the scene is only made again when it differs.
- **Sounds beside the film** (a gallery's song, a menu's clicks, the drive going in) have small players of their own, made when first heard (`Client::set_player_maker`). The drive's sounds are made in `sound.rs`, not shipped.
- **Choices** are in `viewing.json` under `discs`: for every disc on this device or for one, except 3D, which is always for one disc. The tracks picked on a disc are remembered for it.

### The visualizer

The module ships effects as data (`effects.json`, WGSL files, `transitions.json`, `guard.json`, `palettes.json`); no module code runs in the app. `witty-visualizer` reads them (`Pack`), listens and decides with `witty-visualizer-core` (same `449fadc` rev as every other WittyMediaSDK crate, so there is one in Cargo.lock), and draws with wgpu.

- **Where the files come from.** The client asks the server for the module's assets the first time music plays (`/api/modules/wittyvisualizer/assets/<file>`). That route is a guess: the SDK says the host serves the files "as module assets" but the client API has no call for it, so the path is one constant in `crates/witty-client/src/visualizer.rs`. Without the module, or on a server that doesn't have it, there is simply no visualizer. Tests use a made-up pack of two effects in `crates/witty-visualizer/tests/pack`, and, with `WITTY_VISUALIZER_DIST` set to the module's `dist/`, the real 18.
- **Each effect is checked with naga when the files load.** One that doesn't compile is left out with a log line, so a bad file can't take the driver down or hide the others.
- **Drawing.** One effect pass into a texture of its own (a second one for an effect that reads its last picture), then, while one effect gives way to the next (1.5 s), the other effect and the transition's pass over the two: that is the two targets. Then the module's flash guard (`guard` then `present`) always, with no setting that skips it. The result is a plain `Rgba8Unorm` texture, handed to the painter as `View::Texture` in the scene node `Paint::View { slot: "visualizer.<effect>" }`. The picture is drawn at most 1280 px on its longer side and stretched; the core's `Budget` lowers it further under load.
- **Slots.** `Paint::View` is the one new scene paint: the app fills a `Views` map by slot name on every frame (`App::views`, asked only when the scene has a view node). The shell passes the GPU's device and queue (`Handles`) when it has them. A texture is only drawn on the GPU path.
- **No GPU, or a weak machine (VIS-022).** The same listening feeds `skyline::rects`: up to 64 bars as plain rectangles, one colour, drawn by our own painting as `View::Bars`. On the memory path this is all there is; effects need a GPU. The `"visualizer"` capability is sent in both cases, so the server offers it.
- **Idle is nothing.** `Session::set_playing(false)` turns the tap off, drops the clock and leaves no alarm: `tick` returns `None`, `next_frame_in` is `None`, and the client drops the whole show when the player screen goes. Paused music stops drawing instead of using the core's 5 fps quiet mode, which would only keep a still picture alive.
- **The sound: decoded again beside the player, by its position (`Follower`).** Chosen when three engines played and none handed over what it played. Now that `wmp-media` is the one engine, its own tap of what is heard (`AudioOutput::tap`) can replace this; that is the next step for the visualizer. Until then one pure-Rust way serves: a thread opens the playback address by `Range` requests (`RangeSource`), decodes it with Symphonia (MP3, AAC, ALAC, FLAC, Vorbis, WAV, in MP4, MKV and Ogg), and writes into the core's `SampleTap` only as far as 0.25 s past the player's position. The client says the player's position on every frame; a jump forward or back moves the decoder (`seek`), a pause or a tap nobody wants stops it (it parks; nothing is decoded), and the tap's delay is that 0.25 s, so what the core reads is what is being heard. Not followed, and said so (`Hearing::Pattern(reason)`, the core's moving pattern): HLS or any stream the server makes on the fly (there is no file to read in pieces, and no length), a server that doesn't do ranges, Opus (Symphonia 0.5 has no Opus decoder; the day it has, it is one more feature flag), anything not sound. Accepted by the owner as the one way for every engine, because three native taps (libav by `libloading`, `MTAudioProcessingTap`, Android `Visualizer`) would each be a second, different way to the same numbers, and Android's needs RECORD_AUDIO. The cost is a second read of the file and a little decoding while the visualizer shows, for audio only. The libav-by-`libloading` route was not taken: hand-declared libav structs differ between ffmpeg majors, and the copies that libmpv's builds carry are static and export nothing.
- **Where the files come from.** `GET /api/v2/modules/wittyvisualizer/files/<path>` (the id, `wittyvisualizer`, is the one in the module's own `witty.json`; id and route are one constant each in `visualizer.rs`). `?v=<version>` is left off: the client doesn't read installed modules' versions yet (the module list isn't asked for), and the server answers without the long cache until it does.
- **Music is told by the playback answer's `hasVideo`** (and `kind`, kept). The generated `Playback` doesn't have them yet, so `api.rs` reads them out of the answer itself (`PlaybackExtra`): the one place to delete when the types do.
- **Settings.** `visualizer::load` reads the module's settings page (`GET /api/v2/modules/wittyvisualizer/settings/main`, through the forms code's `Api::module_settings`) with the files and turns its values into the core's `Settings` with `Settings::from_loose`; if the page can't be had, the core's defaults, with the visualizer on. They are read once, when the files are fetched.
- **The flashing note.** The first time, the player screen shows a card ("Show it" / "Not now") and the visualizer draws nothing until it is accepted; "Not now" turns it off for that track. That it was read is a device-scope row (`wittyvisualizer` / `flashingNoticeRead`) in `device.json` (`here.rs`), never sent to the server.
- **The theme accent** goes to the session as `#rrggbb` and is the palette when the setting `colour` is `theme`.
- **Proven on:** Vulkan and Direct3D 12 on an NVIDIA laptop GPU (Windows, `WGPU_BACKEND=dx12`): all 18 of the module's effects draw, a transition runs, and a black-and-white strobe in the sound can't swing the picture by 0.1 of the light in a third of a second. Not proven: Metal (the Mac was too busy to build), GL ES, lavapipe, a low-end machine's frame times.

### Everything else that plays

| | How |
|---|---|
| **Live TV** | HLS in either engine. Time shift moves in the playlist's window; "go to live" is its end. Changing channel keeps the last picture until the next one is ready |
| **Discs and their menus** | The server plays the disc and sends the picture, highlights and buttons. The app draws the highlights as a scene and sends key presses back |
| **Music** | The one engine (`wmp-media`). The visualizer is drawn with the GPU, or as plain bars where there is none (see "The visualizer") |
| **Karaoke, audiobooks, podcasts, radio** | The same player, with stems, speed and chapters |
| **Books, comics, photos** | Drawn by us. Photos are decoded at screen size; comics keep three pages in memory |
| **Game streaming** | WebRTC in Rust, with the video handed to the system's decoder and shown at once, without the player's buffering |

## Server-driven pages

`witty-screens` owns the document, the catalogue, the checks and the layout. The app owns drawing, input and playing.

| The app gives | The crate gives back |
|---|---|
| The page, the window's size in points, its scale, safe area, text size, direction, reduced motion and contrast, and a way to measure text | A scene: every box, text and picture in its place, what scrolls, where focus goes, what each thing does and what a screen reader says |

- Colours arrive resolved from the theme, so the app has no theme logic to get wrong.
- A focus move repaints; only a change of window, text size or page lays out again.
- The conformance suite compares scenes, so it finds a difference before any pixels are looked at.
- The app's own screens (connecting, the player, readers) make scenes by hand. There is one painter.
- **The server's coloured name** is a run of coloured text in a scene. It has a snapshot test in every theme.
- **The frame** (the main menu and the regions around a page) is WittyScreens' `Frame`: see [The frame](#the-frame).

### Asked of WittyScreens

For the session that works on `witty-screens`. Each is something the app can't do alone.

- **A gradient in the server's name has an angle.** The server sends `angle` (90 is left to right) beside a gradient's
  `stops`, and `NameColour` has no field for it, so every gradient is drawn left to right, a letter at a time. Add
  `angle` to `NameColour`, and draw by it.
- **The badge can be the app's picture.** The server's `mark` has a kind (`letter`, `initials`, `text`, `image`) and what
  it `shown`; `ServerName::mark` is only the text. For `image` the app gives an empty mark, so the frame draws the
  name's first letter, and not the app's own picture. Add a kind (or an `image` flag) so the frame leaves a place for it.
- **Part colours come with `accent` and `color` both.** The app sends `color` only (kind `accent` for the theme's accent),
  and leaves `accent` false, as the server has one way to say it.

### Module settings and whole-page presets

A module only describes its settings (witty-screens' `SettingsPage`); this app draws them (`screens::module_settings`,
the model is `modform.rs`). Rows: `bool`, `enum`, `int`, `string`, `secret`, `info`, and the two new ones. A `colour`
row opens a picker with a grid of sixteen named swatches and a field for the code (`#rrggbb`, the `#` optional); a
`folder` row opens a list-and-descend picker over the server's folders, and is **not drawn for anyone who isn't an
administrator**, and nor is anything on an `admin` page. A `server` row is shown to everyone but only changed by an
administrator. Every control is reachable by keys, remote, touch and mouse, has a name for a screen reader, and looks the
same on every system.

**The contract the client asks of the server.** It isn't in the pinned `witty-client-api`, so the client reads and writes
these addresses by hand (`Api::module_settings`, `keep_setting`, `folders`); the made-up server implements them.

- `GET /api/v2/modules/{module}/settings/{page}` returns `{"page": <witty-screens SettingsPage>, "values": {key: value}}`: server-scope and this account's profile-scope values; never device-scope ones. A `secret` row's entry is `true` (set) or `false` (not set), never the value.
- `PUT /api/v2/modules/{module}/settings/{page}` takes `{"scope": "server"|"profile", "values": {key: value}}` and answers 204. The server validates each with `witty_screens::check_setting`. It is applied all or nothing. 422 for a bad value, an unknown key, or scope `device`, and the problem names the bad key; 403 for scope `server` from a non-administrator.
- `GET /api/v2/fs?path=<percent-encoded>` is the server's `listFolder`, used through the generated client (`FolderListing`, `ListFolderQuery`; no hand-written types). Administrators only. No path returns `places` (library folders first, then home and mounted drives); an absolute path returns `entries` (folders first, by name, no dot-files), `parent` (left out at a root), `sep`, and `more` (set past 5000 entries). A relative path or a file is 400, a missing folder 404, an unreadable one 403, each with words the picker shows as they are. When `more` is set the picker says the list is cut off. The mock matches this exactly.
- The route `/settings/{module}/{page}` opens the settings screen; a server page links to it with a navigate action.
- Device-scope rows are kept only in `device.json` (0600) in the app's data folder, as `{module: {key: value}}`, and are never sent.

**Why it's built this way.**
- Each change is kept as it is made (one key per `PUT`), as the other apps do, so a refusal belongs to one row: the row goes back to what the server has and shows the server's words under it.
- A secret is only sent when a new one is typed and Return is pressed. What is typed is never read back, and the screen says only "Set" or "Not set".
- A device's values live in their own file beside `sign-in.json` and `playing.json`, so no call can carry them; there is no request that takes `scope: device`. Without a data folder they last until the app closes.
- The folder picker shows only folders, starts at the server's places when nothing is chosen, and "Use this folder" is only offered once a folder is open, so what comes back is always a whole path.

**Presets.** The page editor offers whole-page presets (`kind: "page"`) of the page's own kind (`pageKinds`; none named means any page): the catalogue's stock ones, and any that `Customise::open` is given. Choosing one is the same change as moving and hiding by hand (Undo, kept with Done through `PersonalChange`): the sections it names come first in its order, the others are hidden, pins are cleared. **A profile's arrangement can't add a section,** so what a preset has that the page doesn't isn't added, and the screen says how many. Module page presets (SDK 7c16b38) are therefore only ordering, and the server has to list them for the app: the client has nowhere to get them yet, and passes none. Applying one as the page itself belongs to the administrators' page editing.

**Not tried on a real server or any device:** the server doesn't have these addresses yet.

### Commands from a page

Every action of kind `command` on a page is sent to the server as it is: `POST /api/v2/commands/{op}`, the generated `runCommand`, with `{screen, section?, item?, params?}`. The app has no table of ops (a module's are `<module>:<op>`); the server knows them, runs one only if the page named by `screen` offers it to this person, and answers WittyScreens' Answer, or 204 for nothing more to say. The client keeps one exception: `customise` is the page's own arrangement editor, which only this app can open.

- `screen` is the page's id (the document's `page.id`), `section` is the top-level section the pressed node is in (found when the page is put into a scene, `witty_page::action(action, section)`), `item` and `params` are the action's.
- **Asking first.** An action with `confirm` shows the question with Yes and No (focus starts on No); Yes sends it with `params.confirm = true`, No sends nothing.
- **Reading the reply.** The Answer is carried out in the web app's order, and `errors` stop everything else: `errors` (said by control: "name: Give it a name."), `set`, `replace`, `refresh`, `go` (the same as any action), `close` (Back), then `message` with its `tone` (over the page for five seconds and spoken; warning and error are drawn in the danger colour). The app's pages have no controls of the server's to put `set` or `replace` on, so those, like `refresh`, ask for the page again. A failure shows the server's title, detail and fix; a 422 that names its field says "field: words" (the last part of the pointer); 501 says "This server can't run that yet. It may need an update."
- **The Answer type** isn't in the WittyScreens this app is built with: it is written once, in `crates/witty-client/src/command.rs`, from the web app's rules, and goes when WittyScreens has it.
- **Uploads.** An action that declares `params.upload` needs a file, and no platform has a picker here yet: it says "Choosing a file isn't something this app can do yet." and sends nothing. With a picker, the file goes to `/api/v2/uploads?action=...` first and its id rides in `params.upload`; the SDK's params-based `copy`, `download` and `upload` shapes are small changes in `Pending` (`command.rs`) and `witty_page::action`.
- **The made-up server** has `quiet` (204), `refresh`, `fields` (an Answer with errors), `refuse` (a 422 with a field), `ask` (wants `params.confirm`), `guide:greet` (a module's), `later` (501), `admin` (403 for anyone else) and a 404 for the rest; the journeys each press one. The real server answers 501 until RS5, so these journeys are made-up-server only.

### The frame

`witty_page::Chrome` holds WittyScreens' `Frame` and what it shows. The app asks for it, and doesn't place any piece of it.

- **The menu** is `POST /api/v2/menu` (`renderMenu`, with the same request as a page), answered as WittyScreens' `Menu`. A
  menu that fails is logged and asked for again after sign-in, on every `me`, `server`, `libraries` and `resync` event, and when the window changes shape.
- **The server's name** is `GET /api/v2/server`: `nameParts` (a colour each: `fg`, `accent`, `token`, `static`, `gradient`;
  an unknown kind is drawn as `fg`) and `mark`, put into `ServerName`. A `server` event asks for it again. What the
  contract has that `ServerName` hasn't is under [Asked of WittyScreens](#asked-of-wittyscreens). The Settings fields
  `nameColouring`, `nameSpans` and `nameMark`, and `getNetwork`, `changePort` and `restartServer`, belong to the settings
  screens and aren't built.
- **A page has a frame when its document has `layout.shell`.** The page is laid out in `frame.page(doc)`, from the screen's
  top left, and the frame's scene is painted over it in the same scene (IDs start with `frame/`). The frame is made again
  only when the menu, the name, the window or the theme change, and its scene only when its state does.
- **Focus.** Moving the page's way off its last stop goes into the menu (`edge()`: up, down, left or right, mirrored for a
  language read from the right) to the current entry (`enter`); moving the other way out of the menu goes to the page's
  nearest stop. On a television Back from a page goes to the menu first (`back_to_menu()`), and a second Back goes back.
  Using an entry asks the frame (`pick`): an entry opens its route through the router, and More, a group or a drawer only
  opens. A rail opens while focus or the pointer is in it. The shell's focus memory and the accessibility tree cover the
  frame's nodes: the current entry is `selected`, and More, a group or a rail says whether it is `expanded`.
- **What it shows.** The current entry comes from the page on screen. The clock is only there where the look puts one (a
  television) or a page's status bar has one: one timer wakes the app on the minute, and nothing is drawn between. `scrolled`
  comes from the page's offset, and only a look whose bar lies over the page cares.
- **The page's dock.** A bar at the foot or a sheet is drawn by the page (`Page::add_dock`). When the look puts the dock
  at the side (`DockScene::side`), it is a column at the end edge: the frame already keeps the page's window clear of it
  (`page_insets`), `Chrome::dock_at` says where it goes (WittyScreens' `Frame::dock_at(doc, width, height)`), and
  `Page::place_side_dock` adds it there, after the page and under the frame. The frame needs the page's `Dock` node for
  that, so `Chrome` keeps the page's Dock nodes beside its regions. Its buttons are ordinary stops of the page (prefix
  `dock/`), so keys and the screen reader reach them as they do the bar's. `Page::dock_height` is 0 for a column or a
  sheet: only a bar lifts the corner, as `corner_at` expects.
- **A module's view in the corner.** The frame places the corner and draws its card and its two stops (Open, Close;
  `FrameState::corner`, `corner_at`). Nothing on the wire says which module view plays in a corner, so the app keeps it:
  a host calls `Client::play_in_corner(CornerView { view, label, to })` when it leaves the view's page, and the corner
  stays through every page and every new frame (the app re-gives it to the frame each time it draws, so the frame being
  made again can't lose it). Close stops the view through `ViewHost::stop`; Open and arriving on `to` any other way take
  the view out of the corner and leave it playing, on its page; another view in the corner stops the first; signing out
  stops it. The corner's place is `Chrome::corner_view`, where the app draws an empty ground (node `frame/corner/view`,
  after the frame's scene, so over it) until a host draws the view there. `moduleViews` stays out of the capabilities until
  a host exists. `play_in_corner` refuses on Apple TV (`corner::SUPPORTED`), which can't host a web view: the one place
  the corner isn't the same everywhere, because there the view can't exist.
- **Tested** with the made-up server's four looks (a bar along the top, a sidebar, a rail, a rail that opens a drawer) on a
  desktop, a phone and a television: focus walks from the page into the menu and back for top, side, rail, bottom and
  television menus; Back on a television goes to the menu first; a library in the menu opens its page; the name's colours
  reach the painted scene; the right-to-left mirror; a change of look redraws.
  **Not tried on a real server or on any device's screen reader.**

### The app's own settings

Settings, from the menu's Settings entry (`native:settings`) or Ctrl+comma. Everything the server's own pages hold (modules, devices, profiles, notifications, away from home) stays on those pages and comes through WittyScreens. The app draws only what the server can't: your account, this device, and for an administrator the server's name, badge and network.

- **One view model, one renderer.** `settings.rs` says what each page holds (`Item`s) and what a press does (`Effect`s), without drawing: it is tested without a window. `settings_screens.rs` lays the items out the same way on every platform. Every button and line is numbered in page order, so keys, a remote and a screen reader reach exactly the same things.
- **Confirm-me is generic.** Any call that answers 403 `confirm_needed` becomes a "Confirm it's you" page; the password (and a code, when the account has two-step sign-in) goes to `confirmMe`, and the call that was refused is tried again. A confirmation lasts 10 minutes on the server, so one prompt covers what follows.
- **The name preview is the frame's.** `brand::runs` applies the frame's rules (text, accent, theme token, fixed, gradient letter by letter) to the draft, so what the editor shows is what the frame draws. A journey saves a name and compares the colours of the preview's letters with the frame's. The editor always sends serverName, nameColouring, nameSpans and nameMark together, so the server never sees half a change. WittyScreens keeps its own gradient mixing private; asking it to expose the runs would let this duplicate go.
- **Quick colouring.** "Every second word", "All plain" and "Letter by letter" map to `nameColouring` `auto`, `one` and spans. Choosing letters first narrows a colour to them; with none chosen a colour goes on the whole name. Contrast is checked against the frame's background and badge surface and only warns.
- **Network.** Changing the port warns that every other app and TV needs the new address; neither it nor the restart asks for the password (the server only confirms two-step sign-in, creating, deleting and resetting accounts, and approving a pairing, as an administrator: the client's confirm-me is generic, so it follows whatever the server asks). A restart waits for the server by its id, at the same address and at the new port, and the app follows it (the sign-in is kept at the new address). A server set by flag or variable can't change its port here.
- **This device** (`prefs.rs`, `device.json` key `app`, never sent): where the app opens (any menu place the app can open), text size, reduce motion, stronger contrast, bold text, each also "as the system sets it". They shadow the system's comfort settings in `Client::scene`, so every screen follows. **While watching** edits `playing.json` (speed, skip steps, subtitles, sound language): the same file the player writes.
- **Not here, and why:** logo upload (the generated API has no call for it: the badge's Picture option is shown disabled, spoken as "needs a newer server", until core adds it), the server's fingerprint, the device list and sign-out of other devices (server pages), the TV top menu (the server's own pages).

- **Look and theme** (`looks.rs`). The look comes drawn into the menu and every page. The theme's colours, corners and weights are fetched with the menu, whenever the menu is: `looks::theme` finds which is in force by the server's own rules (required, chosen with the look for this kind of device, chosen for every device, the look's own). Every screen draws with it, and it is kept in `device.json` so the next start is in it from the first picture. The page chooses for this kind of device or every device, and an administrator for everyone. A choice goes to `PUT /looks/current`, and what is chosen is then read back rather than assumed. A look or theme
  is tried on first: the server draws a made-up Home and menu in it (`GET /setup/look-preview`), and the app shows that
  page made small (`Scene::embed`), as this window would have it. Nothing is chosen until Use this is pressed. Somebody
  who never chose is asked once on each device, after their first Home (`first.rs`): every look drawn as this window would
  have it, then the picked look in every theme. What an administrator requires isn't asked, and the choice counts on every
  device. A theme's
  typefaces are fetched with it, unpacked from WOFF or WOFF2 (`wuff`), and worn by all text (`typefaces.rs`,
  `witty_text::Text::wear`). Of the families a theme names only those it brings and the app's own are used, since a system's
  are other ones on each system. A guide's narrow, mono and serif letters are WittyScreens' own. A preview is set in the
  typefaces that are worn, not in those of the theme it shows; and the app starts in its own until the server has answered.

### Search

Search is a screen of the app's own, the same on every device: the server's `search` page isn't asked for. It opens from the menu's Search entry, any `/search` address (`/search?q=tin%20moon` searches at once) and a controller's Search button.

- **A place in the trail.** It is an `Entry` like a page, with no page of the server's. Its words, results and scrolling are kept by the entry's number (`app/searching.rs`), so opening a title and coming back finds it as it was left, without asking again. It covers the menu, as Settings does, and has a Back button of its own.
- **Three files.** `search.rs` is the model, with no drawing and no asking: when words are searched for, which answer counts, the groups and what is said. `screens/search.rs` draws it and says where the arrows go. `app/searching.rs` asks on the worker and puts answers back.
- **As you type.** `searchItems` is asked 300 ms after the last key, or at once on Return. Every change of the words has a new number; an answer to another number is ignored, and a job whose number is old when its turn comes isn't sent. What was found stays on the screen until the next answer. A hundred titles come at a time, and "More results" fetches the rest.
- **Groups.** An item says it is a track, not whether it is a song or an audiobook, so the group comes from the kind of library it is in (`listLibraries`, asked once and again when a title is in a library not seen before), then from its own kind. An extra is always a video. Discs are Films, and anime is Shows.
- **Recent searches** show while nothing is typed. A search is kept when a title is opened from it, not with every pause in typing.
- **What there is to type with.** On a television, or once a controller's own button is pressed, a keyboard is drawn on the screen, beside the results where the window is wide and over them where it isn't. Typing on a real keyboard goes straight in from anywhere on the screen, and puts that keyboard away; a button brings it back. For this the shell asks `App::types_into` where typing goes when no field has focus; Space still presses a title that has focus.
- **Focus** goes by where things are, not by the reading order, as the keyboard and the results are grids side by side.
- **Spoken:** the field's value, each on-screen key's result, the number of results (`Ask::announce`), headings, and each title's place in its list. A failure is an alert.
- **From the right.** The screen is laid out from the left and turned round. The app has no language yet that is read from the right, so this is only tested on the drawing.
- **Not tried:** a real server, a real television, phone or controller, the system's keyboard over the field, and any screen reader. The field has no cursor to move: typing goes at its end, as in the app's other fields.

### Downloads and offline

**What today's apps had.** Nothing offline. Their "downloads" were the server's web pages handing a file to the system's
download manager (Android `DownloadManager`, Apple `WKDownload` into Files, the desktop shell's `will-download`), and
there was no queue, no size to choose and no playing without the server. The rows are in
[PARITY.md](PARITY.md#downloads-and-offline). The Rust client keeps the useful part of each and does more: a title is
kept **inside the app**, and plays with no server.

**What the person sees.** A *Download* button on a title's page (the server's `download` button of `DetailHeader`: the
page says which titles have it, and `witty-page` turns the `native` action into `native:download/<item>`). It opens the
choice of a size (skipped when there's only one), then the **Downloads** list: room used and free on the device, and for
each title its progress, with Pause, Resume, Cancel, Play and Delete. The list opens from a menu entry that is a `native`
screen `downloads` (or the route `/downloads`), on every device including televisions: it is the server's menu that
carries the entry, as it does Profiles. Everything on both screens is the app's own pieces, the same on every system,
reachable by keys, remote, touch and pointer, and named for a screen reader (a button says what it does to which title:
"Pause Film 1"; progress is a `Progress` with a percentage).

**Where it lives.** `crates/witty-client/src/downloads/` (`mod.rs` the queue, `store.rs` what is kept, `transfer.rs` one
file, `remote.rs` what is asked of the server, `screen.rs` the two screens) and `app/keeping.rs`, which is how the app
puts it to use. Files are in `downloads/` inside the app's own data folder (`here.rs`'s sibling `keep::folder()`; the
app's private folder on Android), named by a hash of the server, account and title and never by the server, beside an
`index.json` (0600) that says what each is. Nothing is written in the person's own folders: that is a change from the
Apple app's "visible in Files", made so that one profile's downloads can't be reached through another's and so that
deleting is the app's to do.

**Low-end.** One transfer at a time, on a thread that exists only while there is something to fetch: an idle app has no
thread and no timer for downloads (tested: the thread has ended when the last title is kept, and none starts with no
server). A transfer holds one 64 KiB buffer and appends to `<file>.part`, so memory doesn't grow with the file's size. The
window is woken at most four times a second, and only while the list is showing. The index is written when something's
state changes, never per chunk: how much is there is the part file's length, so a stop of any kind (pause, a cut, the
app closing, a crash) goes on from where it was with a `Range` request. A server that ignores ranges (answers 200) is
started again from nothing, a `416` for a file that is whole counts as done, and a file whose length changed on the server
starts over. A cut connection is asked again three times (2, 5 and 10 seconds), then says why and offers Resume.

**What the server is asked.** The generated calls only (`witty-client-api` at WittyMediaServer 20c2420c4; nothing is written by hand any more, and the "as it is" fallback for a server without them is gone, as nothing older is supported): `get_offline_sizes` (the sizes: `quality`, `label`, `bytes`, `ready`), `keep_offline` with the size (an `OfflineCopy`: `ready` with the file's address, or `making` with its progress, or `queued` with its place in line), `get_offline_file_path` (the file, read in pieces with `Range`, with the account's own `Authorization` sent only to the server's own address), and `renew_offline` (a new end, or `revoked`, which deletes the copy). Whether downloads are on for the profile is `getLimits` as before.

**A copy the server is still making** waits in the list as "The server is making it · 40%", or "Waiting for the server to make it · 2 in line" (or "· next"), with nothing running on the device. It is not polled: the app asks again when the server says `offline` on its event stream, and once at each sign-in. When it is ready, the copy goes on as any other, and its file is named for what the server said it is (`Content-Type`), not guessed.

**Licences, kids, and who sees what.** A copy has the end the server gave (`expiresAt`, or `expiresDays` from when it was
asked for) and says "Expires in N days"; after it, the copy stays listed as Expired, can only be deleted, and isn't
played. The app asks about every copy it holds whenever it signs in (which is also on every start with a server and every
"Try again"), so a new end or a taking back arrives then. Downloads belong to a server and an account: another profile of
the device sees none of them and can't play them, and signing out keeps them. A profile whose downloads are turned off
(`features.downloads`, kept per account so it holds offline too) sees "Downloads are turned off for this profile.", can't
add or play any, and gets them back if the server turns them on. Forgetting a server (Change server on the sign-in form)
deletes everything kept from it. **Not done:** screen-time rules and age limits that change while the device is away
can't be applied before the next sign-in; the next `renew` is what removes a title a profile may no longer have.

**Playing a copy.** `file://` address through the same `Engine::open` as a stream (the engine opens it as a file), from where this device left it (the server's place at the time it was kept, then its own),
and from the start when it was left past 92%. Where it gets to is kept in the index at once and sent with `save_progress`
when the server is there: at once if signed in, else at the next sign-in (the list says "Place not sent yet" until then).
Its own place wins over the server's: this device is the one that was playing. Back from a copy returns to the list. The
visualizer isn't drawn for downloaded music (the module's files and the reader that follows the sound come from the
server).

**Starting with no server.** A kept sign-in whose check fails for any reason but "the sign-in is over" opens the
Downloads list instead of a connection error, with the server's words, **Try again** and **Sign in**; the app asks again
by itself every 30 seconds while that list is the screen (and only then: no timer elsewhere). When the server answers, the
app goes to Home as after any sign-in; if a copy is playing it waits. Back on this list leaves the app: there is nothing
to go back to. With nothing kept it says so and offers the same two buttons.

**Tested** (`downloads::tests`, against the made-up server over real sockets, and `tests/downloads.rs` through the whole app):
a title coming whole into a file of the app's own and still there after a restart; a smaller size; pause stopping part
way and resume asking for the rest with a `Range`; cancel and delete leaving only the index; a server with none of the
calls offering the title as it is, and refusing a smaller size in words; ends of licences, a taking back, downloads turned
off, account separation, forgetting a server, room (`There isn't room for it`), no thread with no server or when done; and,
through the app, asking from a title's page, the sizes, the list, playing a copy with the server gone, the place sent when
it comes back, the menu entry, and every control named and reachable. **Not tried:** a real server (only the made-up one answers the calls), a real player (the tests' plays nothing), a device's own storage folders and free-space calls (`statvfs`,
`GetDiskFreeSpaceExW` compile on Linux and Windows in CI, **not yet on Apple or Android targets**), and downloads running
while the app is in the background (there is no background service: a transfer goes on while the app is running, and on a
phone the system may stop it, and it goes on from where it was at the next start). Not built: pictures in the list, a
notification when a title is done.

### Diagnostics

Code: `crates/witty-client/src/diagnostics/`, the screen's glue in `app/diagnosing.rs`, the clipboard/share/file-manager calls in `witty-shell/src/system.rs`.

- **The log.** `tracing` + `tracing-subscriber` + `tracing-appender`; `log`'s lines come through the same subscriber (`tracing-log`), so nothing in the app changed. `env_logger` and `android_logger` are gone (Android uses `tracing-android`). Lines go to `logs/client.log` in the app's data folder through a non-blocking writer (the window's thread never waits for the disk). `tracing-appender`'s own rolling is by time, not size, so the file under it is ours: 2 MB per file, three files, a line is never split between files. Every line is redacted (`redact.rs`) and at most 120 a minute are written, the rest counted and said once. Reading the log reads only the end of the files. The terminal still gets the lines on a computer, and `RUST_LOG` still works.
- **Redaction** is a small scanner, not a regex crate: bearer tokens, `token=`/`password=`/`pin=`-style pairs in any of the ways they are written, the user and password in front of an address's `@`, and any 32-letters-and-digits run that has both. The server's name and address stay, because someone helping needs them. Everything that is copied, saved, shown in a report or sent is redacted again on its way out.
- **Screens** are the settings pages' items (`settings::Item`), drawn by `settings_screens::page`, so they look and read the same on every system. The screen sits over the screen it was opened from (`Screen::Diagnostics` holds it) and Back returns there. Ways in: Settings, Help and diagnostics; routes `native:diagnostics`, `native:log`, `native:connection-check`; `Client::open_diagnostics(page)` for the connect screen to call. The check itself is `diagnostics::connection_check(server, sign_in, tick)`.
- **Connection check** steps: address (DNS with a time limit), reach (TCP), secure (a real rustls handshake against the web PKI roots, for https only), server (`GET /api/v2/server`), sign-in (`GET /api/v2/me`), live updates (the stream opens). A failed step skips the later ones that depend on it; each failure says what went wrong and what to try. The same steps are logged under `witty_client::connecting`, which is the connecting log (the log page's "Show only connecting").
- **Copy, share, folder.** Computers: `arboard` (clipboard) and `open` (file manager). Android: JNI to ClipboardManager and an `ACTION_SEND` chooser. iPhone and iPad: UIPasteboard and UIActivityViewController. Apple TV has no clipboard, no share sheet and no folder, so those buttons are not offered there. A computer has no share sheet, so "Save as a file" writes in the app's own `exports` folder and shows it: the app never writes in the person's own folders. Tests replace the lot with `witty_client::replace_outside`.
- **Crashes.** A panic hook writes `crashes/crash-<time>.txt` (what, where, backtrace, facts, last log lines) before the app goes on. Faults a hook can't see (memory faults, signals, exceptions) on Windows, macOS and Linux: the app starts itself as a helper (`--crash-monitor`, `crash-handler` in the app, `minidumper` in the helper, both MIT/Apache) which writes a minidump and a text report beside it. The helper sleeps until it is told something and ends with the app; `WITTY_NO_CRASH_MONITOR` turns it off. Phones: the system's own crash reports are the only ones (no library for it that suits).
- **Reports to the server.** The server's `POST /api/v2/logs/client` (reportClientErrors, any signed-in account) is not in the pinned `witty-client-api` (20c2420c4; it arrives with the next pin), so `Api::post_client_log` carries it by hand with the contract's body (messages cut at 1000, stacks at 4000, 25 events and 64 KiB at most); the swap to the generated call is one function. Off until the person chooses; the choice is per device (`diagnostics.json`). Only to the server this device is signed in to. Grouped repeats, 800 ms to let a burst group, 25 events a request, 20 a minute, a queue of 50 that drops what comes when full, the `Retry-After` of a 429 honoured (60 s when it gives none), dropped on any other failure (and logged), forgotten at sign-out. The sender thread sleeps on a condition variable until something is due: no timers, idle is zero. Crashes found at the start are sent when the person turns reports on and a server is there; the log is sent, in redacted parts, only when asked.
- **Not done here:** the connect screen's footer button and "Choose a server" on a failed check (the connect screen is another package's), a native crash helper on phones, and sending dumps (the server takes text only).

## Accessibility

The scene has a role, a name, a value and an order for everything that can be used, and the shell turns it into an
AccessKit tree. What's drawn and what's spoken come from the same node, so they can't disagree.

| System | Screen reader | Through |
|---|---|---|
| Windows | Narrator, NVDA, JAWS | AccessKit, UI Automation |
| macOS | VoiceOver | AccessKit, NSAccessibility |
| Linux, FreeBSD | Orca | AccessKit, AT-SPI |
| Android, Android TV | TalkBack | AccessKit, `AccessibilityNodeProvider` |
| iPhone, iPad | VoiceOver | AccessKit's iOS adapter, 0.3: new this year |
| Apple TV | VoiceOver | **No adapter claims tvOS.** The iOS one is built on the same UIKit classes, so we expect to adapt it, and to offer the change upstream |

### What the screen reader is given

`witty-shell/src/access.rs` builds the tree from the scene, on every frame that's drawn.

- **Every node that can be focused or used is in the tree** with a role and a name. One that has no words from the page is
  still there, as a button with no name, and the tests fail for any such node on Home, a title's page and a library.
- **Focus moves are announced** by the system, because the tree names the focused node (`TreeUpdate::focus`). A screen
  reader's own cursor moving asks the shell to move focus, and the ring follows.
- **Rows are lists** named by their title, and each card is a list item that says its place in the row ("2 of 6"), as
  WittyScreens' scene gives it: row titles are headings of level 2, and a page's title level 1. The menu is a
  navigation, its current entry selected, and More, a group or an open rail says whether it is expanded.
- **Live changes.** The window holds an announcer, a polite live region that is always in the tree. The shell puts the
  title of every new screen in it, and an app can say anything else with `Ask::announce` (a toast, a result). The same
  words twice in a row are told apart by an invisible mark, as a screen reader only speaks what changed. An error
  (`Role::Alert`) is a polite live region too.
- **Roles and states.** `witty_scene::Access` carries what a screen reader needs, and `access.rs` hands each to AccessKit:
  `checked` (`Checked::Yes`, `No` or `Mixed`, as `Toggled`), `selected`, `expanded`, `disabled` (no Click action is
  offered either), `range` (min, max, now, and a step when arrows move it: numeric values), `place` (position and size
  of the set) and a heading's `level`. AccessKit's Windows, macOS, Linux, Android and iOS adapters read these from the
  same node; the Android one maps Mixed to checked, as `AccessibilityNodeInfo` has no third state.

  | Ours | AccessKit | State it carries | Where it comes from |
  |---|---|---|---|
  | Checkbox | CheckBox | checked, mixed | SDUI `checkbox`: a track's tick |
  | Switch | Switch | checked, disabled | a form row whose control is a switch |
  | Radio, RadioGroup | RadioButton, RadioGroup | checked, disabled, place | the app's own choices: scope, density, card size, a module form's On/Off and options, the playback sheet's tracks, colour swatches |
  | ComboBox | ComboBox | value, expanded, disabled | a form row that picks from a list; a filter bar's sort and fields |
  | Tab, TabList | Tab, TabList | selected, place | SDUI `tab` and `tablist` (selected is read from the tab's props, not from its label) |
  | Slider | Slider | range, value in words | the seek bar |
  | Progress | ProgressIndicator | range (percent) | SDUI `progressbar` and `meter`; none is emitted yet, a card's watched progress is a description of it |
  | Region, Form, Status, SearchField | Region, Form, Status, SearchInput | none | SDUI `region`, `form`, `status`, `searchbox` |
  | Group | Group | none | only what SDUI says is a group: a hero slide, a banner that does nothing, a module's view |
  | Alert | Alert (polite live) | none | SDUI `alert`, errors |

  `witty_page::role_of` is the one table from SDUI's role words to ours, and a test lists every word WittyScreens
  says (revision 86125d3) and checks none collapses to a group but `group`. A word it doesn't know is a group and a
  warning in the log. A row that is a switch or a menu is found by looking up the page's own node (`Nodes`, made only
  when a page has something to look up), because WittyScreens' accessibility entry for a row says only "button". A
  switch is not drawn two ways: the module forms keep their On and Off buttons (one look on every platform), told as the
  two choices of a radio group named for the row.
- **Tested:** the tree is built from real pages (Home, a title's page and a library, at phone, desktop and TV sizes) and
  from the sign-in screen, and the tests check roles, names, values, levels, places in lists, focus and the announcer
  (WittyMediaSDK's `crates/witty-shell/tests/reading.rs`, `crates/witty-client/tests/comfort.rs`).
- **Not checked:** nothing here can be heard, so no real screen reader (VoiceOver, TalkBack, Narrator, NVDA, Orca) has
  been tried, on any system. Apple TV has no adapter, so it says nothing yet.

### Done to every screen

`witty_scene::ease` runs over each screen once it's drawn: a control with no words takes those drawn on it, the chosen
one of several gets an outline as well as its colour, a centred line too long for its button is made a little smaller,
see-through panels are made solid when asked, and a Windows contrast theme's colours replace ours. A pointer's target is
at least 44 points (`Scene::hit`). `Status` and `Alert` nodes are polite live regions: that is the one way changes are
said, beside the announcer. Settings has a page of every key, and the arranging screen can also be dragged.

### What the system's settings change

`witty-shell/src/comfort.rs` reads them when the app starts and again whenever it comes to the front (or its scale
changes), which is when someone has just been in Settings. A change lays everything out again. They reach the app as
`Viewport::comfort`.

| Setting | Apple (iOS, tvOS) | macOS | Android | Windows | GNOME | KDE |
|---|---|---|---|---|---|---|
| Text size | Content size category | none | `font_scale` | Text size (`TextScaleFactor`) | `text-scaling-factor` | `forceFontDPI` |
| Reduce motion | `UIAccessibility` | `NSWorkspace` | `animator_duration_scale` is 0 | Client-area animation off | `enable-animations` | `AnimationDurationFactor` 0 |
| Increase contrast | Darker colours | `NSWorkspace` | High contrast text | High contrast on | `high-contrast` | none |
| Bold text | `UIAccessibility` | none | `font_weight_adjustment` | none | none | none |

Text size is kept between half and twice the usual. What each does:

- **Text size, contrast, bold and motion** go into WittyScreens' `Window` (`text_scale`, `high_contrast`, `bold_text`,
  `reduce_motion`) through `Space`, so pages and the frame are laid out and drawn for them: secondary text as strong as the
  rest, a thicker focus ring, every weight a step heavier and measured so. A change lays everything out again. Under
  reduce motion `Scene.still` is true, and the page jumps to what it reveals: the app never glides, so it always does. The
  app's own screens (sign-in, the player, arranging a page) follow the text size only: contrast and bold aren't applied
  to them since the app's own versions were removed in favour of the crate's.
- **The focus ring is a line around the node**, never only a colour, and shows from the first key press or remote button
  until the next tap or click (always on a TV).

Also read: reduce transparency (macOS, iOS with Low Power Mode, Windows), captions on (iOS, Android), the caption
text size and audio description (Android), the caption style's colour and edge (Android, Windows), and the contrast theme's colours (Windows). Each can be set for the app alone
under Settings > This device. A device that asks for captions or description starts a film with them.

Not checked: only the tests of the readers' parts (text sizes, GNOME's and KDE's files) and compiling for every target.
No setting has been changed on a real system and watched. Linux's reading starts `gsettings` each time the window
comes to the front, which costs a process; if it shows in the budgets it moves to the desktop portal.

## Remotes, controllers, touch and keyboards

Every device becomes the same few actions (`shared/data/input-map.json`): four directions, confirm, back, play and pause,
skip. Nothing above the shell knows what was pressed.

| | Where it comes from |
|---|---|
| Keyboards, and Android and Linux TV remotes | `winit` |
| Apple TV's remote, and keyboards on iPad | `winit` doesn't report these, so a recogniser for `UIPress` in the shell |
| Game controllers | `gilrs` on desktop; the system's controller API on Apple and Android |
| HDMI-CEC | The system turns it into keys |
| Touch, mouse, trackpad | `winit`, with our own fling and edge behaviour |

**Customise** is one more action: C on a keyboard, and Menu or Options held down on a remote (`Event::Customise`).

**Keys, the window and options (for apps that are not browsing a page).** `witty_shell::run(title, Options, make)`:

- `Event::Key { key: Key, ctrl, shift, alt }` is every key the shell has no event of its own for (`Key` is `Char(char)`,
  lower case, or `Named(NamedKey)`: PageUp, PageDown, Home, End, Space, Backspace, Delete, Insert, F1-F24, the media
  keys, volume keys). `ctrl` is the platform's command key: Control, and Command on a Mac. Anything pressed with it is
  always a `Key`, even in a text field; text typed into a field is `Event::Type`.
- `Options::own_keys` stops the shell taking Space (select) and C (customise), and the play/pause key, for itself: the
  app gets them as `Key`. Enter, arrows, Tab and Escape keep moving focus and going back.
- `Options::size` and `Options::position` open the window there (logical points); a position on a screen that has gone is
  moved onto the main one, and sizes are kept between 320x200 and the biggest screen. `App::closing(&Geometry)` is told
  the size, position and whether it was fullscreen (the windowed place) once, before the window closes.
- `Ask::fullscreen(bool)` (borderless, current screen) and `Ask::title(String)`; neither does anything on phones and TVs. `Options::fullscreen` opens it full screen, with `size` and `position` as the windowed place to go back to.

Focus moves by the SDUI rules: left and right stay in a row, up and down change rows and return to where you were.

**Typing.** Desktop text fields are ours, with the system's input methods through `winit`. On phones, tablets and TVs, the
field you're typing in is the system's own, placed over ours, because autofill, dictation, password managers and
a TV's keyboard work only with a real one.

## What each system provides

| | Apple | Android | Windows | Linux, FreeBSD |
|---|---|---|---|---|
| Sign-in kept in | A file in the app's own folder, for now: see [Staying signed in](#staying-signed-in). It can move to the Keychain | The same, in the app's files folder. It can move to the Keystore | The same, in `%APPDATA%`. It can move to Credential Manager | The same, in `$XDG_DATA_HOME` or `~/.local/share` |
| Background sound, lock screen, media keys | `MPNowPlayingInfoCenter` | `MediaSessionService` | System Media Transport Controls | MPRIS |
| Finding servers | `NWBrowser` | `NsdManager` | `mdns-sd` | `mdns-sd` |
| Casting out | AirPlay | The system's output picker | The server's remote control | The server's remote control |
| Being controlled | The server's remote-control API, on every system | | | |
| Notifications | Local ones, from the server's events while connected. No push service, as that would mean a third party | | | |
| Links (`witty://`, and invite links) | Universal links, URL scheme | Intent filter | Registry | Desktop entry |
| Home screen extras | Top Shelf | Watch Next, channels | Jump list | None |

## The platform code that's left

Rust calls Apple's systems through `objc2`, and Android's through JNI. What can't be Rust:

| | What | Language | About |
|---|---|---|---|
| Android | The activity with two surfaces, the media session service, the Media3 bridge, the text field | Kotlin | 800 lines |
| iPhone, iPad | Widgets and Live Activities, if we want them | Swift | Later |
| Apple TV | The Top Shelf extension, which must be its own small program | Rust, or Swift if it fails | 150 lines |
| Windows, macOS, Linux, FreeBSD | None | | 0 |

No logic lives there. A shim passes a call on, and is too thin to need its own tests.

## Packaging, signing and stores

| | Package | Signing |
|---|---|---|
| Windows | Installer (x64, ARM64), portable zip | A code-signing certificate: **a purchase** |
| macOS | Notarised `.dmg`, universal | Developer ID |
| Linux | `.deb`, `.rpm`, Arch, Flatpak, AppImage | Repository keys |
| FreeBSD | `.pkg`, and a port | Repository key |
| Plasma Bigscreen | The Linux packages, with its launcher entry | |
| Android, TV, Fire TV | App bundle, and an APK for each of four processors, in 16 KB pages | Today's key, so the app updates in place |
| iPhone, iPad, Apple TV | App Store and TestFlight | Distribution certificate |

**Will stores take it?** Apps that draw their own UI are accepted by both big stores, many games and well-known apps among
them. What reviewers check is that system behaviour is kept: the back gesture, text entry, accessibility, the safe area.

**The licence: decided (2026-12-18).** The client is GPL-3.0, and app stores' terms are widely read as incompatible
with the GPL unless the copyright holder allows it. The owner has allowed it: `LICENSE` ends with an additional permission
under GPL-3.0 section 7 to convey the app through app stores whose terms add restrictions, as long as the Corresponding
Source stays available. It covers only our own code; FFmpeg keeps its LGPL terms (see the playback conditions above).

## Versions and channels

Five channels: nightly, testing, alpha, beta and stable. `crates/witty-client/src/version.rs` has every rule below, with
their tests.

| Channel | Version | Shown as | Is offered |
|---|---|---|---|
| Stable | `0.10.0` | `0.10.0` | Stable |
| Beta | `0.10.0-beta`, `-beta.1` to `-beta.39` | The same | Beta, stable |
| Alpha | `0.10.0-alpha`, `-alpha.1` to `-alpha.39` | The same | Alpha, beta, stable |
| Testing | `2026.12.22-testing.1` | `Testing 2026.12.22.1 (in-progress build)` | Testing only |
| Nightly | `2026.12.22-nightly.2` | `Nightly 2026.12.22.2 (in-progress build)` | Nightly only |

A dated version is the UTC date and that channel's build of the day, 1 to 99, with no leading zeros (5 January is
`2027.1.5-testing.1`). It is never a release, and is **never compared** with a numbered one, nor nightly with testing:
moving between those is installing another app, not an update. It also carries the release line it works towards (`0.10`),
which is separate and never shown as its version; diagnostics say "Working towards: 0.10".

**Building one.** Cargo.toml's `version` stays as it is. Set `WITTY_VERSION` (and, when it isn't Cargo's major.minor,
`WITTY_RELEASE_LINE`) when building; unset or empty means Cargo's version. A value that isn't a version fails the build.

```sh
WITTY_VERSION=2026.12.22-testing.1 packaging/android/build.sh
```

`build.rs` gives the app its version, and writes the numbers below to `witty-version.env` beside what it built
(`target/<triple>/<profile>/`). The packaging scripts read that file, so a package can't disagree with its app. Requests
(the user agent) and error reports send the version itself; About, Settings and diagnostics show the words.

**The stores' numbers.** *d* is the days since 1 January 2026 (22 December 2026 is 355), *n* the build of the day, and *s*
the stage: an alpha's number (0 without one), 40 plus a beta's, or 99 for stable.

| | Dated build | Release `M.m.p` |
|---|---|---|
| Android `versionCode` | *d* × 100 + *n* | (*M* × 10000 + *m* × 100 + *p*) × 100 + *s* |
| Apple `CFBundleShortVersionString` | `year.month.day` | `M.m.p` |
| Apple `CFBundleVersion` | (*d* ÷ 100 + 1)`.`(*d* mod 100)`.`*n* | ((*M* + 1) × 100 + *m*)`.`*p*`.`*s* |
| Windows MSI `ProductVersion` | (year − 2000)`.`month`.`(day × 100 + *n*) | `M.m.`(*p* × 100 + *s*) |

| Version | `versionCode` | Apple short, build | MSI |
|---|---|---|---|
| `2026.12.22-testing.1` | 35501 | `2026.12.22`, `4.55.1` | `26.12.2201` |
| `2027.1.5-nightly.2` | 36902 | `2027.1.5`, `4.69.2` | `27.1.502` |
| `0.10.0-alpha` | 100000 | `0.10.0`, `110.0.0` | `0.10.0` |
| `1.2.3` | 1020399 | `1.2.3`, `202.3.99` | `1.2.399` |

- **Within one package the numbers only rise.** Releases and dated builds don't share a scale, so **each channel that is
  installed over itself needs its own package** (application ID, bundle ID, MSI upgrade code): a dated build installed
  over the release's package, or the other way round, would be refused as older or never be replaced.
- **Limits.** Dated builds last until the end of 2255 (the MSI's major number stops at 255); Android's and Apple's numbers
  have room beyond it. Releases go to `98.99.99`. At most 99 builds a day in each channel.
- **The app today** uses `versionCode` (*M* × 10000 + *m* × 100 + *p*) × 100, so these releases carry on from it.

**Not built:** an updater. Nothing in the app fetches a list of versions (the server's "check for updates" setting is about
the server): there is only the decision, `version::offer`, from what is installed, the channel followed and the versions on
offer. Also not built: the channels' separate package IDs, names and icons; anything that picks a day's build number; and
the Windows, macOS and Linux packages, so nothing reads `MSI_PRODUCT_VERSION` yet. Apple shows its short version, a date
with no "in-progress" words, in the system's own lists.

## Testing and CI

| Level | What | Where |
|---|---|---|
| Unit | Focus, scrolling, addresses, redaction, player states | Every system |
| SDUI conformance | The SDUI SDK's fixtures, compared as scenes | Linux, every change |
| Snapshots | Each screen drawn in memory at phone, tablet, TV and desktop sizes, light, dark, high contrast, right to left and large text | Linux, every change. The letters are our own font, so the pixels don't depend on the machine |
| GPU and CPU agree | The same scene drawn both ways, compared with a small tolerance | macOS, every change |
| Journeys | Connect, sign in, Home, play, seek, stop, sign out, against `witty-mock-server`, driven through the accessibility tree as a screen reader would | Desktop on every change; emulators and simulators on merges |
| Budgets | [The numbers above](#budgets) | Fixed runners |
| Real server | The same journeys against the Rust server | Nightly |

**The journeys against a real server.** With `WITTY_SERVER` set (`http://127.0.0.1:<port>`, no slash at the end), `crates/witty-client/tests/journey.rs`
starts no made-up server: each person signs in to that one, the made-up Sam as `WITTY_E2E_ADMIN` and Kim as
`WITTY_E2E_ADULT` (with their `..._PASSWORD`), keeping what the app saves under `WITTY_DATA`. A server nothing answers at
fails the run at once, saying so. A journey that needs the made-up server's own control (its look, its events, what it was
asked, its made-up films) starts with `mock_only!()` and ends there with a printed note. `WITTY_E2E_FILMS` (the scanned
titles, one a line) is read into `film()`, the title a journey uses, but no journey runs on a real film yet: every one that
names a film is `mock_only!()`. Everything else runs on both. Kept by the end-to-end harness of the server repository
(`scripts/e2e/scenarios/client.py`), which runs `cargo test --locked -p witty-client --test journey -- --test-threads=1`.
Only what needs control the real server can't give is `mock_only!()`: two-factor (no seeding yet), forcing a look, sending
events and cutting the stream, inspecting request bodies and what was asked, a made-up film, the made-up module's settings
and the mock's dock injection. Everything else runs on both: sign-in (each account), a wrong password, the kept sign-in
and sign-out, Home, a menu entry opening its page and Back, focus walks between page and menu on a desktop, a phone and a
television, arranging a page (for me, for everyone, put back), the errors a page can show, and the corner's view. A journey
that checks both shared and made-up details is split into a shared one and a `mock_only!()` one. Kids' tap sign-in has no screen in the app yet, so it has no journey.

Builds in CI: Windows x64 and ARM64, macOS, Linux x64 and ARM64, FreeBSD in a virtual machine, Android's four processors,
iOS and tvOS for devices and simulators. Tests play with the sound off and never use port 9797.

## How leading apps do it

| | What the best cross-platform media apps do | Us |
|---|---|---|
| Drawing | The largest streaming services ship their own small renderer to TVs, because toolkits differ and cheap TVs are slow. Others keep a native app per platform, and pay for each feature several times | Our own renderer, on every device |
| Layout | Sent by the server, so a page changes without an app update | The same: SDUI |
| Logic | Shared in one compiled core | All of it, in Rust |
| Playing | The system's player on phones and TVs, for HDR, surround and battery; a wide-format engine on desktop | The same, with the wide-format engine as a second choice on mobile too |
| Accessibility | The weak point of apps that draw themselves | Built in from the first screen, from the same data as the picture |
| Low-end devices | Separate light versions, or old devices dropped | One app that measures itself against a weak device |

## Changes to the UI, and why

The owner has said the app may improve on today's, not only copy it. Each change is listed here.

| Change | Why |
|---|---|
| The hero shows one title and never takes more than 72% of the window's height | The top of the next row is always in sight, so it's plain there's more below. And no picture carousel runs while the app is idle |
| One focus ring everywhere, in place of cards that grow | It's clear from a sofa, costs no layout, and works without a GPU |
| The player has Pause, −10 s, +10 s and Back as plain buttons | They work the same by touch, mouse, remote and screen reader |
| The sign-in form sits high on the screen | The on-screen keyboard doesn't cover it |
| Every TV is 1920×1080 points, with a safe edge | Android TV and Apple TV look the same, and nothing is cut off |
| The page's buttons name their title to a screen reader ("Play, Film 1") | "Play" alone, read out of context, says nothing |

Changes that touch SDUI components are agreed with the SDUI SDK session first.

## Moving over

No app is kept beside its replacement. Each step ends with a deletion.

| Step | What | Done when | Deleted |
|---|---|---|---|
| **C0** | Workspace, painter, shell, mock server, CI | Home draws on desktop, Android, iOS and tvOS | |
| **C1** | Sign-in and pairing, identity, secure storage, finding servers | The connection cases pass; a code signs a TV in | `shared/connect` |
| **C2** | `witty-screens` and `witty-client-api` in, navigation, libraries, search, settings | The conformance suite passes | The stand-ins in `witty-scene` and `witty-client` |
| **C3** | The player: the engine, tracks, subtitles, next episode, live TV, music in the background | The playback journeys pass on each system | |
| **C4** | Desktop complete: discs, books, photos, module views, packages | At least what the desktop app does today | `desktop/` |
| **C5** | Android complete: media session, TV launcher, text entry | At least what the Android app does today | `android/`, but for the shim |
| **C6** | iPhone, iPad, Apple TV complete: Top Shelf, picture in picture, AirPlay | At least what the Apple apps do today | `apple/` |
| **C7** | Games, away from home, budgets met, stores | The 0.10.0-alpha gate | |

C4, C5 and C6 can run at the same time, one session each.

## Risks

| Risk | What we do |
|---|---|
| `vello_gpu` is young, and some failures panic | Pinned. The canvas between it and our painter is ten operations, so another renderer is a one-file change. `vello_cpu` is the fallback at run time |
| `winit` 0.31 is a beta | Pinned exactly. Only `witty-shell` uses it |
| Transparent layering over video differs by system | Tried early on each. The fallback copies frames |
| tvOS accessibility has no adapter | Worked on in C0 to C2, not at the end |
| Android text entry through `winit` is weak | The system's own field, in the shim |
| Very old TV boxes have no OpenGL ES 3 | Software drawing at 720p, scaled up by the display. If that misses the budget, we say so plainly and set a floor |
| The server's API arrives later than the app | The mock server, and the contract's planned operations |

### Staying signed in

The server's address, the account's name and the session's token are kept in one small file, `sign-in.json`, in the app's
own data folder: Application Support on Apple, the app's files folder on Android, `%APPDATA%` on Windows, and
`$XDG_DATA_HOME` or `~/.local/share` on Linux and FreeBSD. It's written with owner-only permissions where the system has
them. `WITTY_DATA` names another folder, which is what tests use: they never touch the real one.

**Why a file, and not each system's secret store:** iOS, tvOS and Android already keep each app's folder private. Desktop
systems' secret stores differ a lot, and Linux's needs a desktop service that a cheap PC may not have. It can move to the
Keychain and Credential Manager later.

At start, a kept token is checked with `me`, and Home follows without typing. A 401 forgets it and shows the sign-in
screen. If the server just doesn't answer, it stays kept. Signing out deletes the file and ends the session on the server.
`WITTY_ADDRESS`, `WITTY_NAME` and `WITTY_PASSWORD` still work for tests, and win over what's kept.

## Decisions for the owner

1. **The toolkit: our own thin shell** on winit, Vello, Parley and AccessKit. *Recommended.* The alternative is Slint,
   which has ready-made widgets, but we found no Apple TV support and it would lay pages out a second time.
2. **Playback engine: decided (2026-12-18).** One engine everywhere: WittyMediaPlayer's `wmp-media`, shared with the
   player module, in place of the two-engine plan. See "Playback" above for the conditions.
3. **App-store permission: decided (2026-12-18).** Added to `LICENSE` as a GPL-3.0 section 7 additional permission, by
   the owner as copyright holder.
4. **Apple minimum: iOS and tvOS 16.** Android stays at 6. Older Apple devices would keep the browser.
5. **A Windows code-signing certificate.** A purchase. Without it, Windows warns people about the installer.
6. **Apple Vision Pro:** left out of 0.10.0-alpha, as it wasn't in the list. The stack compiles for similar targets, so it
   can come later.

## Resume here

Updated 2026-12-18, ahead of the weekly usage reset on Dec 23.

- **In flight:** the integration branch `rust-rebuild-integrate` has the six finished branches merged onto `rust-rebuild` (WittyModule `rev = "6c277c9"`, `witty-client-api` at the library branch `lib/playroutes`, 4976973d1): server folders (`fs`), page commands (`commands`), the app's own settings (`settings`), choosing a server (`servers`), downloads (`downloads`) and the play queue (`queue`). Its CI is run by the main session; it has not been looked at on a device.
- **SDUI forms (sdk/witty-0.10), built:** whole-page module presets and the `colour`, `folder` and device-scope settings rows. See [Module settings and whole-page presets](#module-settings-and-whole-page-presets). Owed by the server: the three addresses there, and a list of module presets for the editor.
- **Owed to WittyMediaPlayer:** HDR video and YUV planes are in (branch `rust-rebuild-hdr`; API under "HDR and YUV frames" in the video section). Send the player the rev when it's merged.
- **Next 3:**
  1. The server's side of the SDUI forms (agreed with core: module settings, `/api/v2/fs`, a list of module page presets).
  2. The visualizer: built, see "The visualizer". Left: each engine's sound tap, the settings page and the first-time flashing notice (in progress).
  3. The remaining layouts, menu personalisation and "opens on tab", keeping `docs/PARITY.md` current. Settings, downloads, servers and the queue are built (see What's built); the badge's picture waits for the server's upload route.
- **Plans kept in the repo:** the parity audit, the play queue's contract and next steps, and the re-pin notes. They were removed in the old-docs clean-up; git history keeps them.
- **Done:** WittyMediaPlayer's `wmp-media` is the one engine: see [One engine](#one-engine-wittymediaplayers-wmp-media-2026-12-18). It is on every platform: "What plays where" there says what CI plays.
- **Open PRs:** this one, #277 (draft, `rust-rebuild` → `testing`).

## What's built

**Release gate:** every feature of today's apps, with every layout and view option, works here before 0.10.0-alpha.
[PARITY.md](PARITY.md) lists them, about 1,100 rows, and says which work.

Checked on 2026-12-15, against `witty-mock-server`, with a silent test pattern.

| | State |
|---|---|
| iPhone simulator (iOS 27.2) | Sign-in with a code, Home, a film playing. Typing and seeking were checked before the new API |
| Apple TV simulator | Home, the remote down to rows that arrive as they're reached, a film, Back |
| Android phone emulator | Sign-in by typing, Home upright and on its side, clear of the bars and the camera |
| Android TV emulator | Sign-in, Home to its last row, a film, Back, leaving the app |
| macOS | Signs in and gets Home. **Its window and video haven't been looked at** |
| Windows, Linux, FreeBSD | CI builds them, or checks that they compile. Video goes through `wmp-media` with FFmpeg bundled; its tests play made-up clips from a file, by ranges and as HLS. **Not yet looked at on a screen** |
| Pages | `witty-screens` lays out every page. Rows fetch their items when near. A module's own views and QR codes of addresses aren't drawn yet |
| Moving between pages | A button or card that opens a route is looked up in WittyScreens' routes table (`router.rs`) and asked for with `render_screen`: the page's name in the path and what it's about in the body's `params` (`item`, `show`, `library`, `collection`, `person`, `album`, `artist`, `name`, `q`). A route's parameter the contract has no name for is logged as a warning and left out. Routes for screens the app draws itself, commands and addresses are logged and do nothing. Back (Escape, Backspace, the system's Back, the Apple TV remote's Menu) returns to the page before with its scroll and focus as left: eight pages stay in memory as their document and view; older ones are only a route and are asked for again when reached. While a page is on its way the old one stays; a page that fails shows the server's words with Retry and Back. Playing works from every page. Tested against the made-up server (an item page and a library page, from Home's cards and See all), and every page it makes is walked to its end and back by remote at TV, desktop and phone sizes. **Not tried on a real server or any device yet** |
| Server API | v2, through `witty-client-api`. Only tried on the made-up server: the real one doesn't answer pages or playback yet |
| Live events | `GET /api/v2/events` on a thread of its own, started at sign-in and stopped at sign-out. It blocks on the socket, with a read timeout of 46 s (the server sends a line every 30 s), and reconnects from the last event after a pause of 1 s doubling to 30 s. `resync`, `libraries`, `me` and `server` mark every kept page out of date: the one on screen is asked for again now, the others when they're shown, each keeping its scroll and focus as a page that is replaced does. `accounts` and `tasks` are logged at debug. A 401 goes to the sign-in screen. Tested against the made-up server, which pushes events, drops the stream and revokes the sign-in |
| Staying signed in | Kept between starts and checked with `me`: see [Staying signed in](#staying-signed-in). Tested with a folder of its own. There's no Sign out button, as Home is the server's page and has no place for one: `Client::sign_out` is what a later screen will call. Android's folder and the other systems' folders are written from the docs of each, and **haven't been run** |
| Player controls | Play and pause, steps back and on, a seek bar with time and time left, and a sheet for sound, subtitles and speed, kept per device: see [The player's controls, tracks and what's kept](#the-players-controls-tracks-and-whats-kept). Tested on the made-up server with a player that makes no sound. The engine's tests set speed, volume and tracks on a real clip and read its chapters. Subtitle words are drawn by the client. No volume control on the screen |
| Two-factor sign-in | An account that wants a code answers the password with 401 `code_needed`. The app then shows a second step, "Enter the six digits from your authenticator app, or a recovery code", and sends the credentials again with `code`. 403 `code_wrong` says the code was wrong or had already been used, and the same step is shown empty to try again; Cancel goes back to the form with the address and name kept. The password stays in memory only until the sign-in completes or is left. The kept sign-in works afterwards, with no code. The client doesn't use `ProfileSwitch`, so there's nothing to do there. Tested against the made-up server (Robin, code `123456`, recovery code `made-up-recovery`, which works once). **Not tried on a real server** |
| Customising a page | `getPagePersonal`, `savePagePersonal` and `resetPagePersonal`, with witty-screens' `Personal`. Opened by C on a keyboard, a long press of Menu or Options on a remote (tvOS: a long-press recogniser on Menu, which swallows the Back that its release would make; Android: the Menu key held), a page's own Customise action (a `command` with op `customise`, or `native:customise`), or, on phones, a "Customise" button on the page. The page has to say it's editable. In it every section can move up and down, hide or show, pin to the top (after the others pinned, and a pinned section never passes an unpinned one), and, where the section has cards, be Small, Medium or Large; the page's density is Compact, Comfortable or Spacious; Undo steps back through changes; Reset puts the page back for the scope; Done keeps it; Back leaves without keeping. Administrators choose "For me" or "For everyone", others aren't offered it (the server refuses it too). Nothing is sent until Done, and what's sent is what the server kept, changed (so the first tab, the view and the rest aren't lost) with only changed card sizes added. Saving or resetting asks for the page again, as the `me` or `server` event also does. A server that answers 501 gets "This server can't do that yet." in the screen, which stays usable. Drawn with the app's own pieces (`screens::customise`), the same everywhere; every button can be reached by keys, remote, touch or mouse and has a name for screen readers; focus follows a section that moves. Tested against the made-up server, which keeps each account's arrangement and everyone's, validates it with witty-screens, and applies it to Home. **The main menu's own arrangement isn't built. Not tried on a real server or any device, and the long press on Apple TV and Android remotes is not tried at all** |
| The frame | The main menu and the regions around a page are drawn by WittyScreens' `Frame` from the server's `renderMenu` and the server's coloured name: see [The frame](#the-frame). Tested against the made-up server; the iPhone and Apple TV simulators were run against it. **Not tried on a real server, an Android device or a real Apple TV.** The server's own picture for the badge and a gradient's angle aren't drawn: asked of WittyScreens |
| Settings (account, server name, network, this device) | Password, two-step sign-in with QR and recovery codes, the server name and badge editor with a live preview, port and restart with reconnect, and device-only preferences: see [The app's own settings](#the-apps-own-settings). Tested against the made-up server (journeys in `tests/journey/settings_journeys.rs`). **Not tried on a real server or any device; the real server's `/me/confirm` and `/network` behaviour is unchecked** |
| Downloads and offline | A title is kept on the device at a size the server offers, with a queue, progress, pause, resume, cancel, delete, room used and free, expiry and taking back, and plays through the ordinary player with no server; where it was left is sent when the server is back; with no server the app starts on the list: see [Downloads and offline](#downloads-and-offline). Tested against the made-up server. **Nothing was tried on a real server or a device's storage** |
| Not started | The server's theme, arranging the main menu, pages that open as a layer, the app's own screens for routes such as settings |
| Screen readers | The tree is built from real pages and the sign-in screen and tested in memory: roles, names, values, levels, places in rows, focus, and a polite announcer for new screens and for `Ask::announce`. **Not tried with any screen reader on any device**, and tvOS has no adapter. Row titles are headings and cards list items, from WittyScreens 7a24d53 |
| System settings | Text size, reduce motion, increase contrast and bold text are read on every system's own API (see [What the system's settings change](#what-the-systems-settings-change)) and reach WittyScreens' window, so pages and the frame follow them; the app's own screens follow the text size only. **None has been changed on a real system and watched**; Windows, Linux and FreeBSD only compile; nothing animates, so reduce motion has nothing to stop |
| iroh, for away from home | 1.7 opens an endpoint on the Apple TV simulator, and links for a real Apple TV (with `-lresolv`) and 32-bit Android. Not in the app yet |

Measured on emulators and simulators on a fast Mac, so not proof for the [reference devices](#the-devices-we-design-for):

| | Memory on Home | CPU while idle |
|---|---|---|
| iPhone, before `witty-screens` | 26 to 29 MB, 47 MB playing | 0.01 s in 20 s |
| Apple TV, before `witty-screens` | 28 MB | 0.01 s in 15 s |
| Android phone | 50 to 63 MB | None in 10 s |
| Android TV | 44 to 57 MB | None in 10 s, in the background |

`scripts/budgets.py` measures the PC's limits in CI on every change: two processors, 1366×768, drawing without a GPU. CI also
fails when an Android package is over its 25 MB. Memory while playing, and all the limits for TV boxes and phones, aren't
measured by CI yet.

### How it looks different from today's apps

| Change | Why |
|---|---|
| Signing in with a code is offered next to the password, on every device | Typing with a remote is slow. It was only on some apps |
| One set of icons, from `witty-screens`, on every platform | Each app had its own. Some shapes are Google's Material Icons (Apache 2.0) |
| The slate and violet theme, from `witty-screens`, until a server says which is worn | It's what the server's pages are designed with |
| Going to the first line of stops shows the top of the page, by `witty-screens` | Otherwise the title stays cut off above the button |
| iPhone, iPad and Apple TV start dark | A white flash came before the first drawing |

The owner's coloured server name stays, on every screen that shows it.

### What we learned

- **iOS and tvOS 27 close an app that doesn't use scenes**, and winit doesn't. `witty-shell/src/scenes.rs` does it.
- **Each picture is its own GPU texture.** Vello's shared atlas took 64 MB at a time, and panics when full.
- **Android skips our drawing over a video** unless a view is there, so an empty one covers it.
- **NativeActivity handles on-screen keyboards badly.** Only key presses were tried. The system's own field is needed.
- **winit doesn't say what Android's bars and camera cover.** `witty-shell/src/activity.rs` asks the system.
- **The test package needs Android 8.** The plan says 6, so that has to be lowered or decided.

## Credits

*Decided 2026-12-18 (owner: "include what we can, and give credit. Especially GPL code").* The app lists everything it is
built from, with each licence's full text, from data the build makes: nothing about a dependency is typed by hand.

**What holds it** (all in `crates/witty-client/credits`):

- `crates.json` is made by `cargo run -p tools --bin witty-credits -- generate`, which runs **cargo-about** (MIT or Apache) once for each
  of the seven targets (Windows, Linux, macOS, iOS, tvOS, Android, FreeBSD; `about.toml` has the list of accepted licences)
  and merges the answers: a crate lists the targets it is built for, none listed meaning all, and each licence text is kept
  once, under an id made of the licence and a hash of the words. `generate --check` is what CI runs: it fails when cargo-about
  fails (a crate under a licence nobody accepted, or with no text) or when the committed file is out of date.
- `native.toml` is written by hand, for what cargo doesn't list: native libraries and assets (a font, the icon shapes), each
  with name, version, licence, the full text as a file in `licenses/`, and its source address. FFmpeg and each external
  library it is built with are added there by the build that bundles them. Its `[[linked]]` list answers, crate by crate,
  for every crate of the build that links a native library (`links` in its manifest): `own = true` where the library is the
  crate's own code (credited by cargo-about), or `native = "..."` naming its entry. `witty-credits check-native` fails in CI
  on a crate that links something not answered for, on an answer for a crate that isn't there, and on an entry with no
  licence text.
- `witty-client`'s `build.rs` reads both, keeps what its target has, checks every credit has a licence, a text and a source
  address (a build that doesn't fails, so an incomplete list can't ship), and embeds the result deflated (`miniz_oxide`, pure
  Rust). The app inflates it only when the credits screen is opened, and lets it go when it is closed: nothing is in
  memory otherwise.

**Why these choices.** One merged `crates.json` instead of seven files: it is far smaller (most crates are in every target and
the texts are shared), a person can see in one diff what changed, and the build still keeps only its own target's. Committed
instead of made in `build.rs`: a build must work offline and must not need cargo-about, and CI proves the file is current.
Deflate and not zstd: zstd's Rust crate wraps C; the credits are read once in a while and size doesn't matter.

**The screen** (`credits.rs`, `credits_screens.rs`, `app/credits.rs`): Settings, About and licences, "Open-source credits", and
a button in the footer of the sign-in screen. A search field (name, version, licence; every word has to match), a count, and
the list: one button for each part, named and spoken as "name version, licence". The list is virtualised on the scene's own
mechanism: rows have a fixed height, only those within a screen of what is in sight are drawn, and the scroller's `covers`
makes the shell ask for another scene when it is scrolled past them; focus kept on a row that has left the scene stays
(`outgrown_by`). A part's page has its kind, licence, source address as text, "Open source page" and "Copy licence text"
buttons, and the licence text as paragraphs (lines broken for eighty columns are joined again, indented lines and list items
keep theirs). Each paragraph can take focus, so keys, a remote and a screen reader scroll through it; the measuring of the
paragraphs is kept between scenes, so scrolling past what a scene holds doesn't measure the text again. Back goes from the
page to the list (with its search) and from the list to where it was opened.

*Selectable text.* The scene has no text selection, so "selectable/copyable" is done as a "Copy licence text" button, which is
the same on every platform and works with keys and a remote.

**Shell: opening and copying** (`witty-shell::system`, the one place for both, used by the credits and the diagnostics;
`can_open`, `can_copy`). An app asks with `Ask::open_link` and `Ask::copy`; the shell does it. Desktop uses **open** (MIT) and
**arboard** (MIT/Apache; kept alive between copies, as X11 and Wayland need). Android calls `ACTION_VIEW` and
`ClipboardManager` through the JNI the shell already has. iOS uses `UIApplication` and `UIPasteboard`. An Apple TV has neither,
so its page shows the address and has no buttons. Only `http` and `https` addresses are opened. Copying says "Copied." to a
screen reader.

**After changing dependencies** (a new crate, a new version, `Cargo.lock` regenerated by a merge), one command brings the
credits up to date; commit what it changes:

    cargo run --locked -p tools --bin witty-credits -- generate

It needs cargo-about once: `cargo install --locked cargo-about --features cli`. Until it's run, the `credits` job in CI fails:
`generate --check` compares the committed `crates.json` with what the dependencies make, so a crate with no entry is a
failure. A crate that links a native library also needs its answer in `native.toml` (`check-native` says which).

**CI and licences** (`rust.yml`, job `credits`): `generate --check`, `check-native`, and **cargo-deny** twice: `deny.toml` for
desktop (any open-source licence, GPL and AGPL included) and `deny-store.toml` with `--features store` (permissive and LGPL
only). `store` is a feature of `witty-client` that changes no code yet: it is the switch the store builds will use, and the
second check is what keeps a GPL or AGPL dependency from getting into them.

**NOTICE.** The Rust client's hand-kept list is gone from `NOTICE`, replaced by a pointer to the screen; the project's own
header stays and is what About shows. The other apps' lists stay in it (they ship it, and an Android test requires
`shared/data/NOTICE.txt` to be byte-for-byte the same), until those apps are removed.

## Windows handoff

For carrying on from the owner's Windows machine, with nothing from the Mac. The whole project's handoff is
`docs/plans/HANDOFF-WINDOWS.md` on WittyMediaServer's branch `independent-modules`.

**Branches.** All of this is on `rust-rebuild` in WittyMediaClient, from `v0.9.0-alpha`, with a draft pull request. Don't
merge it, and don't touch `v0.9.0-alpha`. Related: `sdk/sdui-0.10` and `sdk/witty-0.10` in WittyModule.

**Set up:** Rust from rustup (`rust-toolchain.toml` picks the version), and Visual Studio's Build Tools with the C++
workload.

```powershell
git clone https://github.com/wittywilla/WittyMediaClient
cd WittyMediaClient
git switch rust-rebuild
cargo test --workspace
```

To look at the pages the tests draw:

```powershell
$env:WITTY_SNAPSHOTS = "$env:TEMP"; cargo test -p witty-paint
```

**Only on a Mac:** building or running for iPhone, iPad, Apple TV and macOS. Everything else can be done on
Windows, with Linux and FreeBSD in virtual machines.

**Where builds go:** on the Mac, set `CARGO_TARGET_DIR` to a folder on the WittyDev disk. The packaging scripts follow it.

**Next step:** look at the engine's video on a Windows or Linux screen, then the parity list ([PARITY.md](PARITY.md)). On Windows, start with
`cargo run -p tools --bin witty-mock-server` and `cargo run -p witty-client`: it has only been built there. Then the first unfinished step in
[Moving over](#moving-over). Pull requests go to `testing` once that branch exists.

### The play queue

- The queue is the server's: one per sign-in, changed with `?version=<n>` (`428` without it, `412 stale_queue` with `current` when old), at most 1000 entries and 100 played. The client never works out an order; the server's shuffle, repeat and next-up answers are drawn as they come. Writes go one at a time (`edits` in the client), each at the version the one before made. A stale answer redraws the queue from `Problem.current` and sends the edit again once if the entry it is about is still there; otherwise the screen says the queue changed.
- `witty-client-api` is pinned to the library branch with the queue (`lib/playroutes`); move it back to `rust-server-0.10` when the library PRs merge.
- A title ends: if it is the queue's current entry the client asks `advanceQueue {next, from: entryId}`; `from` is what stops two players at the end from moving the queue twice (the second gets the queue unchanged and stops quietly). Otherwise the server's `Playback.next` plays when its `autoplay` is set. Previous within the first 3 s goes back an entry, later it restarts the title.
- The countdown card shows in the last `countdownSec` seconds when `autoplay` and `countdownSec > 0` (Play now, Cancel); 0 (songs) goes straight on. Cancel stops it going on and ends the player when the title ends.
- Words and layout follow the web player: the Up next pill left of Settings opens the sheet with Up next as its first tab (Shuffle switch, "Repeat: off/all/one" button, rows "Play ...", "Now playing: ..." with no buttons, "Move ... up/down", "Remove ...", "Nothing plays after this."). Music has no separate screen: Back from music leaves it playing in a bar over the page (Previous, Play/Pause, Next, Open, Stop); a film stops. The same slot offers "Continue from <device>" when nothing plays here and another sign-in has a queue.
- Page actions: `play` takes `params.queue` (the titles in order) to make the list the queue and start at the item; `params.start` says where it starts (otherwise where the item is in the list). The commands `queue.next` and `queue.add` take an item and are ordinary page commands, sent through `runCommand` like any other: the client has no special case for them, and the server changes the queue and says so on the queue's event (and in the Answer).
- A paused title in the bar is looked at every 30 s, and nothing ticks after it stops. The journeys for all of this run only against the made-up server (`mock_only!`).

### Who's watching and profiles

- A name left empty asks the server for its profiles (`GET /profiles`); when it lists them they are tiles (`Who's watching?`), when it doesn't the form asks for a name and password. A tile of a profile that needs no password signs in with a tap (`POST /sessions` without a password); one with a password asks for it on its own screen, and a wrong one is asked again. Back goes a step: password, list, form.
- The frame's profile button is a menu entry the server marks `native` with screen `profiles`; it arrives as the route `native:profiles`. It lists the same profiles for a device that is signed in and moves it with `POST /sessions/switch`, which ends the old session. A kids profile that takes the parents' PIN to leave answers 403 `parents_pin`: the PIN is asked for and sent as `parentsPin`.
- Kids' restrictions are the server's: pages, search and playback arrive already filtered, and nothing is filtered on the device. The tiles are a wrapping grid (picture, name, a padlock or "Current" under it), sized by the window and shrunk when there are many; focus starts on the profile this device last signed in as (`last-profile.json`, left by signing out). "Change server" opens the list of servers. Not yet: the screen-time ask-a-parent sign-off.
- Signing out: the profiles list (opened from the frame) has Sign out, unless `GET /accounts/{id}/limits` says `keptOnDevice` (asked with the profiles, with the id from `getMe`). A kids profile kept on its device is left by switching with the parents' PIN. If the server still answers `DELETE /sessions/current` with 403 `parents_pin` (the limits were stale), the screen says so and stops offering Sign out.

### Choosing a server

- The list ("Choose a server") has what was used before (up to 8, newest first, one entry per server by its id or its address, in `servers.json`), what was found on the network, "Enter an address", and Remove servers (one by one, or those not reached for 30, 90, 180 or 365 days; a server with no known time is never picked). Saved servers go above found ones unless the device setting says otherwise. A device that has used a server starts at the list when no sign-in is kept; a first run starts at the form, with a "Find servers" button.
- What is kept for a server is in a folder of its own, `servers/<hash of its address>/` (`sign-in.json`, `last-profile.json`); removing a server, or a new address taking its place, deletes the folder.
- Finding servers is a reader of our own in `discover.rs`, with no crate: one UDP socket on an ordinary port asks the multicast group (224.0.0.251:5353) for `_wittymedia._tcp` with the unicast-answer bit, so servers reply straight to that port and nothing joins the group (so no Android multicast lock is needed). It asks every 5 seconds, asks for the service, text and address of an instance that came without them, and forgets a server after 20 seconds of silence. The thread exists only while the list is on screen: leaving it drops the browser, which stops the thread. What is heard is checked as in the 0.9 apps: a 32-digit id, a port, a private IPv4 address that is not this machine, a name of at most 80 printable characters, at most 32 servers. The 0.9 desktop app's extra UDP probe on port 9797 is not ported.
- Apple (iOS, tvOS, macOS): `discover/apple.rs` uses the system's own DNS-SD from libSystem through plain C (`DNSServiceBrowse`, then `DNSServiceResolve` and `DNSServiceGetAddrInfo` for each server found), with the sockets of those calls polled on the same single discovery thread together with the packet that wakes it to stop, so nothing runs while nothing is heard. The system says when a server has gone, so nothing times servers out there. It needs only `NSBonjourServices` (`_wittymedia._tcp`) and `NSLocalNetworkUsageDescription`, both in `packaging/ios/Info.plist`, and not the Multicast Networking entitlement that asking the group from our own socket would. Everything else (the list, its look, the validation in `make`, the idle behaviour) is shared; only how answers arrive differs, and the Linux, Windows and Android code (`discover/multicast.rs`) is unchanged. The Apple file is `cfg(target_vendor = "apple")` and was written without a build on this machine: CI's Apple job is its first compile, and it has not run against a real network.
- Tests: the parsing is unit-tested, and (not on Apple) a journey runs a small announcer on a local port standing in for the group, so no test uses the real network.

### Connecting: reaching, trusting, codes

Where it lives: `connect/` (rules with no screen: `reach`, `backoff`, `trust`, `scan`, `pad`, `camera`), `api/connect.rs` (the calls), `screens/reaching.rs` (the scenes), `app/connecting.rs` (what the app does), `vault.rs` (secrets).

- **Reaching a server** always goes through one status screen: `GET /api/v2/server` with a 6 s limit, then the key challenge, then what was asked (sign in, a code, a pairing). It shows three steps and names the trouble when there is one: offline, no answer, certificate (unknown maker, run out, not yet valid, wrong name), not one of ours, server too old (it says API 1), app too old (API 3 or more), set-up needed (with a QR code of the address to finish in a browser), updating (503), updated and waiting for an administrator (503 with `update_pending`, `finish_update` or `update_needs_admin`). The old "server updated" notice screens are not kept: the two 503 screens say the same and check again by themselves.
- **Asking again** uses waits of 3, 6, 12, 25, 50, 100 s and then 300 s, from `connect/backoff.rs`, as due times (`alarm()`), never a timer. The same ladder is the offline start's. A button asks at once ("Try again", "Check now" for updates). Nothing asks again for a certificate, a server of another kind, or an app that is too old.
- **The secret of a sign-in** is in the system's store (`keyring`: Keychain, Credential Manager, Secret Service), by server. On iOS the app names the Keychain store itself (`keyring-core` with `apple-native-keyring-store`), as `keyring` sets up none there and did not compile. `sign-in.json` has only the server and the name. When the folder isn't the app's own (tests, `WITTY_DATA`), or on Android and tvOS, a file `secret` (mode 0600) in the server's folder holds it. No migration (alpha). Android Keystore is native glue still to write: until then Android uses the file in the app's private folder.
- **Server identity**: the server shows `fingerprint` in `GET /server`; the app asks `POST /api/v2/identity {nonce}` and checks an Ed25519 signature over `WittyMediaServer identity v1\n<serverId>\n<nonce>` against the key, so a server that shows a fingerprint it can't sign for is refused before anything is sent. Pins are in `trusted.json`, by server id. First time: "Is this your server?" with the fingerprint in groups. Changed key: "This isn't the server you used before" with "This is my server, trust it", "Don't connect" and "Remove this server from this device". A kept sign-in is checked before its token is sent. A server with no fingerprint is used unchecked.
- **Codes**: six digits typed in one field (so a keyboard, a paste and a screen reader's typing all work) with a number pad under it (digits, erase, clear) for a remote; the last digit sends it. A scanned QR code (`wms://pair?v=1&u=<server>&c=<code>`, or an `http(s)://host/pair?code=` link) signs in when no one is signed in and is approved when someone is. A signed-in device approves another from Settings, "Sign in another device": the code is typed or scanned, the device is shown with its address, then "Sign it in" or "Refuse".
- **Camera** is a trait (`Camera`) the system's glue implements and installs with `Client::set_camera`; it sends `Started`, `Denied`, `Missing` and brightness frames through a `CameraSink` that keeps only the newest two. The app reads at most four a second with `rqrr` and shows the last as the preview. Apple (`AVCaptureSession`) and Android (CameraX) glue and their permission entries are not written here.
- **The list of servers** has a logo (fetched only when the server's mark is a picture, from `GET /api/v2/server/logo` with `If-None-Match`, kept in the server's folder) or the first letter, says "Not answering" for a server that doesn't answer and asks again with the same waits while the list is open, and has "Remove all servers". A removal comes off the list at once and is kept for 10 s ("Undo"); `removing.json` makes it stand if the app stops first.

**Routes the server must have** (the pinned contract has none of them, so they are written by hand): `POST /api/v2/identity`, `POST /api/v2/pairings/redeem {code, device, platform}` answering the sign-in (problem codes `wrong_code`, `expired`, `used`, `too_many_tries`), `GET /api/v2/server/logo`, and `fingerprint` in `GET /api/v2/server`. The rotating PIN of secure pairing needs a route as well.

## Module views

A module's own view (a static web app the module ships) runs in the system's web view. Apple TV has none and says so.
The code is the crate `witty-webview` (the host and the bridge) and `witty-client`'s `modview.rs`, `app/modules.rs`,
`app/photos.rs`, `photo.rs` and `api/views.rs`.

**Web view.** [`wry`](https://crates.io/crates/wry) 0.58 (MIT/Apache-2.0) as a child of the app's own window: WKWebView
on macOS and iOS, WebView2 on Windows, WebKitGTK on Linux and FreeBSD. Not Electron, and the window stays winit's. Why
`wry` and not our own: three system web views have three sets of rules, and `wry` is what Tauri ships on all of them.
- **X11** holds the view as a child window (`build_as_child`). **Wayland** can't (a client can't place a foreign
  child surface), so each view gets a GTK toplevel of its own, built with `build_gtk`, maximised and shown while the app
  would show the view; closing it is Back, and Escape in the page is too. A view in a slot of a page therefore covers
  the page on Wayland instead of sitting in it. GTK has to be started (`gtk::init`) and its loop pumped, so while a
  view is open `due()` asks for a wake every 16 ms; with none open the app is idle as before.
- **Android** (`android.rs`): `jni` 0.22 (MIT/Apache-2.0) and the class `packaging/android/java/.../Views.java`, which
  `packaging/android/build.sh` compiles with `javac` and `d8` into the APK's `classes.dex` (the manifest says
  `hasCode="true"`). A `WebView` is added as a child of the activity's content (`addContentView`). Page, bridge, IPC
  (`window.ipc.postMessage` is a `@JavascriptInterface`), content rules and lockdown are `runtime`/`serve`/`page`
  again: `shouldInterceptRequest` asks Rust for the files of the two custom origins (`http://witty-host.app`,
  `http://witty-view.app`), every other navigation is refused, no windows, files, geolocation or permissions. Pages of
  the server carry the sign-in as a header and save through `DownloadManager`. The three functions Java calls back
  (`heard`, `serve`, `back`) are exported from `witty-client`'s library. Android phones send `moduleViews`; Android TV
  does not, and shows the hand-off. Built by CI's `android` job; nothing compiles it on the PC.
- The iOS child web view is in `wry`'s `wkwebview` and is compiled on the Mac; nothing here checks it.

**The page and the frame.** The bridge (WittyMediaSDK `docs/VIEWS.md`, `schemas/7/view-bridge.json`) wants a view with an
opaque origin, no token, and a `MessagePort`. So the web view's page is a *shell* (custom protocol `witty-host`) that
holds one `sandbox="allow-scripts"` frame (no `allow-same-origin`) with the view's own page (custom protocol
`witty-view`), and offers the frame a `MessageChannel` (`{witty: 7}` with port2, re-offered every 200 ms up to 50 times
until the view says `hello`). The shell relays between the port and `window.ipc`. Every message to Rust starts with a
nonce that only the shell knows, so a view can't forge the shell's messages (it can't reach `window.ipc` at all). The
sign-in never reaches the page: the view's files and every bridge call are made by the app, on its own threads, with
the sign-in.
- **Files** are fetched by the app with `GET /api/v2/modules/{module}/views/{view}/{path}` and served from Rust memory.
  This is a choice against loading the signed `files` URL in the frame: the page never sees a token, there is nothing
  to re-sign before it lapses, and the content rules stay ours. They are `default-src 'none'`; scripts, styles and fonts
  from the view itself; images and media from the view, `{server}/api/v2/modules/{module}/` and
  `{server}/api/v2/items/`, `data:` and `blob:`; sockets to `ws(s)://{server}/api/v2/modules/{module}/` (a reader
  also `/api/reader/`); `frame-ancestors` the shell; no `unsafe-eval`; `nosniff`, `no-store`. A path with `..`,
  backslash, NUL or a control character is refused, also percent-encoded.
- **Back keys.** Escape, GoBack, BrowserBack, XF86Back and Alt+Left in the view post to the shell, which tells the app.
  The app sends the view `back` and waits 1 s; a view that doesn't answer true is left. Remote and keyboard focus go to
  the web view when it is ready (`focus()`), and the bar over it is the app's own scene with Back, so a screen reader
  and the focus order still reach it.
- **Binary**: an `ArrayBuffer` or `Blob` in a call or save is sent as base64 with its length (64 MB cap, as the
  contract); bytes the server answers are turned back into an `ArrayBuffer` in the shell.
- **Limits** are the contract's (params 4 and 16 KB, close result 64 KB, settings 64 KB, a message 128 MB at most);
  each is a unit test of `wire.rs` or `session.rs`. At most 16 server calls are in flight for a view; the 17th is
  answered WM5010.
- **Theme and colours.** Design tokens from the app's own theme (`modview::look`), dark by the background's luminance;
  `theme.changed` goes to open views when the look changes (the owner's coloured server name is in the theme, so it
  stays).
- **Nothing leaves.** The navigation handler allows only the shell, the view's origin and `about:blank`; new windows,
  permissions and downloads are refused; developer tools are off. `open-url` is the view's `navigate` and `play`, which
  the app acts on; an address is never opened by the view.

**The server's view host** (WittyMediaServer #1191, `docs/plans/VIEW-HOST.md`, `api/client/modules.yaml`). The client
and the mock follow its contract; the hand-written routes of the first draft are gone.
- Descriptions come from `GET /api/v2/views` (`listViews`); there is no per-view route. `players` says which views keep
  playing and `readers` which read a book.
- `call` goes to the module's own route (the method, path and query come from the view's listed operations, with
  `{name}` parts filled from the call; bytes go as `{"$bytes": base64}`); `socket`, `media` and `image` ask
  `POST .../views/{view}/sign {kind}` for a URL (a socket's lasts 60 s and works once); `storage` is the module's
  storage routes (64 KiB a value, 1 MiB a person and module), `settings` the module's settings with `scope=person`.
  `hello.person.id` is a string.
- Hand-written, to be replaced when the shared `witty-client-api` pin has them: all of the above (`api/views.rs` makes
  the calls by hand, to exactly the contract's shapes, over `exchange_raw`), plus three the contract does not have:
  `GET /api/v2/items/{id}/reader` and `POST .../reader/bridge` (the book reader, until core sends the readers' paths),
  `GET /api/v2/items/{id}/neighbours?in=library|album` answering `{previous?, next?}` (shaped as a source so the
  photos library can build a `neighbours` source), and `POST /api/v2/logos` answering `{ref}` for a chosen picture.
- The contract has no `keepsPlaying` flag, no `images` hosts per view and no item picture route: a view keeps playing
  if it is in the module's `players`; pictures come from the signed `image` URL or the item's route.
- Events: `module` reads `listViews` again for that module's open views and closes those no longer listed;
  `moduleSettings` reads the person's settings again and the views hear `on('settings')`.
- Until core has them: a logo upload answered 404 is "nothing chosen" (`pickImage` answers `null`, after the picker has
  been up), and a reader call answered 404 or 501 is WM4015.
- A settings address the app has no screen for (`/settings/appearance`, and any other address of the settings menu) opens
  the server's web page for it, as `/web/` does. A television follows the table in witty-screens (`tvLevels.json`): a page
  or a part it keeps for a computer is a card with its address as a code, and the words are the table's own. Arranging a
  page stays possible with a remote, though the table keeps it for a computer: the app's screen for it works with one.
- A view whose display is `dialog` is a card over its page, with Close; on a phone it fills the screen.
- On Linux and FreeBSD the web view is a library of its own, `libwitty_webview_gtk.so` (`witty-webview-gtk`), which the app
  opens with the first view (`witty_webview::Library`). Linked in, WebKitGTK brought 135 libraries and 33 MB to every
  start, and the app didn't start where there was no WebKitGTK. Both must come from one build (`cargo build -p witty-client
  -p web-view-library`): the app refuses a library of another. A package puts it beside the app or in
  `lib/wittymediaclient`. The host of every other system is in `witty-webview-system`.
- Not done from the contract: a view's `fallback` page is not shown where web views can't be (a television says so
  instead), because the app has no route to a module's page yet; and Play doesn't yet open a module's player for the
  kinds its `players` claim.

**Native pieces.**
- **A view in a page** (`NativeView`): `witty_page::paint` places `Paint::View` as the slot `native:<view>?library=<id>`;
  the shell tells the app each frame where such slots are (`App::placed`, drawn only while there is one or was), and
  `Client::modules_placed` opens a web view per slot, puts it at the slot's rect cut to what is visible, and closes
  it when the page is gone. A page shows the view like any content: it is sized and focused with it.
- **The corner**: a view the module lists as a player moves its web view into the corner card
  (`modules_corner`); Open moves it back, Close closes it.
- **Photos** (`/photo/<item>`): `photo.rs` draws (the picture, a bar, the info panel), `app/photos.rs` runs it. The
  picture is asked at screen size (`?w=&h=`, 2x when zoomed past 1.5x, at most 3840) and decoded once; Left and Right
  fall through the focus walk (the picture is the last stop and has none beside it), so they and the Siri Remote's
  arrows reach the neighbours; touch swipes come from the shell (`App::dragged`). The slideshow is one due time.
- **Web games and pages** (`/web/<path>`): controllers (`pads.rs`, `gilrs` 0.11, MIT/Apache-2.0, a `navigator.getGamepads`
  shim, polled only while a page is open: 16 ms with a pad, 1 s looking for one), downloads, and, with no web view,
  a QR code (`witty-paint`'s `qrcodegen`) plus "Open in browser" (`open` 5, MIT) on computers.
- **What the app answers itself**: `save` writes to the downloads folder under the name given and never over a file
  (`name (1).ext`); `pickImage` asks the system for a picture (`picker.rs`: `rfd` 0.18, MIT, on computers; `PHPicker`
  through `objc2-photos-ui` on iOS; on Android the system's chooser from `PickImage.java`, a see-through activity of its
  own because only an activity is told what another chose) and uploads it off the window's thread, so the view is
  answered when the person has chosen; `cast` answers `{cancelled: true}`.
- **Tested without a window**: `witty_webview::Host` is what the app asks of a web view; the journeys stand in for it
  and check that a page's view is opened, placed, focused, moved to the corner and closed.

**Not done.** `cast` has no picker: it belongs to the casting work. A TV's remote can't reach a web view in a page slot
on Android TV (it sends no `moduleViews`).

**Checked where.** Clippy and tests run on Linux, Windows and FreeBSD, and the `android` job builds the app. macOS
and iOS are only compiled and tested by CI's `apple` and macOS jobs; nothing has been tried on an iPhone, an iPad or
an Android device.