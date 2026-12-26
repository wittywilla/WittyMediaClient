# Vega OS

Amazon's own system for its newer Fire TVs. It isn't Android: those Fire TVs take the Android app.

**The way chosen: the same Rust app, drawing its own window.** Vega starts a native library as an app, gives it a window
with OpenGL ES 3.1, and needs no JavaScript for that. So every page, the player's controls, the remote's focus and the
look are the ones of every other device, with nothing written twice. React Native would have been a second app, and a
shell around the web app would have been slower on a stick with 1 GB of memory and would have looked different.

| Part | What it is |
| --- | --- |
| `crates/witty-vega` | Window loop, remote, controllers, sound, film and media session, in Rust |
| `vega/glue` | The C++ that calls Vega: `vegaplat` (MIT, not ours) and `witty_vega` for films, voice requests and reading out |
| `vega/build.sh`, `CMakeLists.txt`, `manifest.toml` | The package (`.vpkg`) |
| `vega/desk` | The app on a Linux computer, without Amazon's SDK: to look at it and press its keys |

**Films** go to the television's own player as they are in the file, picture and sound, and show under the window, which is
clear there. A stick can't decode 4K in software. FFmpeg (LGPL, shared libraries) still opens the files, reads the
subtitles, and decodes the sounds the television can't. What the television has no decoder for, such as VC-1, the server
converts (`device.rs`). Protected streams aren't supported anywhere in the app.

**Never run on a Fire TV or with Amazon's SDK**: the C++ glue has never been compiled, and nothing has been linked,
packaged or started on a device. Everything on screen was looked at with the desk program. To check first on a device: that
the film shows through the clear window and sits in place, seeking, HDR, the remote's keys, reading out, sound in and out of
sight, memory, and that the system's C library is new enough (the app is built for glibc 2.28).

**Notifications** are the app's own: the small card in the corner and the bell's list, as on every television. No system
notices: Amazon documents local ones for React Native apps only, and no push for Vega apps at all but its own device
messaging, which needs a developer account and a server that speaks it. While the app is closed nothing arrives.

**Memory**: Amazon ends an app over 420 MB in front and 150 MB out of sight. Ten seconds after it goes out of sight the
app gives back what it draws with, and what plays stops at once.

**To build** (the SDK is only for somebody who has accepted Amazon's terms):

    WITTY_FFMPEG=<folder> bash vega/build.sh armv7

The package may not hold the building computer's home folder or user name: the build maps them away and looks inside
the `.vpkg` at the end. Keep the FFmpeg folder outside the home folder, since FFmpeg records where it was built.

**To look at it on a desk**: `bash vega/desk/build.sh`, then give the program commands (top of `desk/desk.c`).

Not there: music that goes on when the app is out of sight, which on Vega needs a service of its own; the microphone, which
Vega gives to Alexa only (voice requests such as "pause" do arrive); links that open the app.
