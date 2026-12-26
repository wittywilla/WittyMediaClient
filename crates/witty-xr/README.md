# witty-xr: WittyMediaClient in a headset

One app on [OpenXR](https://www.khronos.org/openxr/), for Meta Quest (Android, arm64) and for headsets on a Windows or
Linux computer (SteamVR, Monado, or whichever runtime the computer has). The screens are the app's own
(`witty-client`), so a headset shows what every other device shows; this crate gives them a room.

## Design

**Drawing.** The app draws with wgpu 30, and `witty_paint::Gpu` draws a scene onto any texture. On a headset OpenXR has
to make the graphics device, so `xr/gpu.rs` lets it (`XR_KHR_vulkan_enable2`) and hands that Vulkan device to wgpu
(`wgpu-hal`'s `from_raw`). The images of an OpenXR swapchain become wgpu textures the same way, so nothing is copied.
Vulkan is the one graphics API on all three systems: Quest has only it, SteamVR and Monado take it.

**Surfaces.** Everything flat or curved that shows a picture is a `space::Surface`: the app's panel, the cinema's
screen, the keyboard, the settings, the sphere of a 360° film. A surface has a texture, a place, a shape (a piece of a
cylinder, or of a sphere) and for 3D the part of the texture each eye sees.

| What | How it reaches the eyes |
|---|---|
| Surfaces, where the runtime can (`XR_KHR_composition_layer_cylinder`, `_equirect2`, quads always) | Its own layers, under the room. The compositor samples them once, at the display's own sharpness and rate, so words stay sharp and film stays smooth even if the room is late. |
| The same surfaces, where it can't | Drawn into the room by `render/`. |
| The room, hands, controllers, rays | The projection layer, on top, with a hole where a surface shows (so a hand in front covers the panel). |
| The real room | Under everything: passthrough (`XR_FB_passthrough`, or the alpha blend mode). |

**One loop, one thread.** `xr/session.rs` waits for the runtime's frame, reads the hands, tells the app, draws what changed
and hands in the layers. The app is a `witty_shell::App` in a `witty_shell::Hosted`, the shell without a window: a ray
is its pointer, and a panel that didn't change isn't drawn again. When the headset comes off, the session stops being
visible: film and music pause, and nothing is drawn.

**Video.** The client's one engine (FFmpeg, with MediaCodec, D3D11VA/NVDEC or VA-API). `film.rs` finds the shape (flat, side by
side, top and bottom, 180°, 360°) from what the server and the file's name and size say, or takes what was picked. The
picture is turned into colour once, straight into the screen's image. Controls and subtitles stay on the app's panel,
which then has no picture and stands a little in front of the screen, at a depth the person chooses.

**Look and pinch.** `gaze.rs`, "Look to point" under Comfort, off until chosen. The pointer is where the person looks, and
a pinch of either hand (or A, or the trigger) chooses it; held, the pointer moves as the hand does, so keys, sliders,
scrolling and carrying the panel work as with a hand's ray. The eyes where the headset follows them
(`XR_EXT_eye_gaze_interaction`; Quest asks the person as it is turned on), else where the head faces, with a dot.
Where someone looks is never kept or logged.

**Looking alone.** For somebody with no hand to pinch with, "Choose by looking alone" (Comfort, Hands and eyes; off until
chosen) presses what was looked at for 1, 1.5 or 2 seconds, once: something new that comes under the same look isn't pressed until
the pointer has moved. Keys, the ends of sliders and the TV's channel and volume go on while the look stays. The row under
the panel then has two buttons that scroll, and stays over a film while its controls are up; those come by looking at the
film's top edge.

**Either hand.** Both controllers do the same, whichever hand is the main one; the app's one pointer follows the hand that chose
last, or the only one that points at the app. The headset's menu comes by the menu button, by a thumbstick held in, by
the trigger or a pinch held on nothing, by the left palm and a pinch, or from the row under the panel. A bare finger can
also poke what is within reach. `xr/input.rs` lists the controllers; a test holds that each hand of each reaches back and the
menu.

**Flashing.** `around.rs`. The visualizer's guard works on 8 × 5 parts of a *panel*; blown up to the whole view one part
would be larger than the area that counts (a quarter of any 10° of sight). So its guarded picture stays on a panel of at
most 35°. What is around the person is made from it anew: averages of light over cells of under 3°, no saturated
red, each cell through the core's own `FlashGuard` at its *calm* limits, and nothing finer than a cell is ever added that moves.
The light the film throws on the walls goes through the same. If the guard can't prove itself there is no picture, and
nothing around either. Calm mode is on until the person turns it off.

**Rooms** are finished files in `rooms/` (shape and light, in a full form and a lighter one that Android uses), so they
are there at once. After changing anything in `src/rooms/`, write them again:
`cargo run -p witty-xr --example rooms -- --bake` (a test fails until you do). Without its file a room is built on the
device.

**Television sets** (`src/sets/`) are five sets to walk around, from 1955 to today, each with its remote. All of it is made in
code: the shapes, the wood and cloth and metal on them, the names, and the sounds a tube makes as it comes on. Their shapes
are files in `sets/`, with the soft shadows on them worked out ahead; what covers them is painted when one is loaded. After
changing a shape write them again: `cargo run --release -p witty-xr --example tv -- --bake` (a test fails until you do).
`--example tv -- <folder>` draws them to pictures. Nothing in the app puts one in a room yet.

**Comfort.** The person is never moved unless they ask: the thumbstick turns them in one step of 30° or 45° where that was
chosen. The panel's size, distance, height and tilt are sliders under Screen, and carrying it by hand is kept too. Sitting,
standing (the rooms' floor is then the real one) and lying down (everything turns to where they look, also to the side)
are kept, and recentering follows them. The lamps dim a room, and the real one has its own brightness. 72 Hz or more; fades, no
cuts between rooms; the view narrows a little while something is carried; a line of the smallest words is at least
1.2° of sight high and a button 64 mm at a metre or more (one point of the panel is 65/44 mm, so a finger's least target on a
phone is 65; `MM` in `stage.rs`), and words can be made larger. The panel is 1400 × 1000 mm at a metre (80° by 53°),
room for the layout of a tablet or a computer; no step is put on every word, so titles stay calm. A hand that is
still for three seconds goes away over a film, with its ray.

**Looking at it without a headset.** `witty-media-vr --look <folder>` draws what the eyes would see to pictures with
no OpenXR at all, on any computer (a Mac too). [Monado](https://monado.freedesktop.org/) has a simulated
headset (`SIMULATED_ENABLE=1 XRT_COMPOSITOR_NULL=1`), for the OpenXR loop itself; with
`P_OVERRIDE_ACTIVE_CONFIG=remote` its head and controllers are set by a program over TCP port 4242, and with
`XRT_COMPOSITOR_FORCE_XCB=1` on a virtual X display the wearer's view can be captured.

**What it costs on a Quest 2.** `witty-media-vr --budget` draws each room, alone and with the television, a console and
the window, as on Android, and says triangles, draw calls and card memory; a test holds them under the limits in
`look/budget.rs`. The app's panel and films are made at 26 pixels to a degree on Android (35 on a computer): a Quest 2's
display has about 21.

## The Physical TV

Menu, Place, "Physical TV" (or the TV tab, which also chooses the set and the remote). A set stands in the room and shows
live TV through the app's own live screen, so changing channels is the cable box's code and nothing else. While a hand
points at the set with a channel on: A OK, X info, left stick left or Y the small guide, right recent, up and down the
channel, B back, and the menu button the channel's options. With a film on, left and right go back and on in it. With
nothing on, the controllers' buttons are the headset's as ever, and no key ever reaches the app's page. Hold the set to
carry it, two hands resize it, a tap is a thump. Calm mode shows no static and no interference: a spoiled signal only dims
the picture.

Everything works from afar with a ray, and up close with a fingertip or a controller's front, which presses a key by going
into it. The remote is in the hand that doesn't point. Close that hand at nothing and it is put down on what is under it:
the set, the furniture or the floor (`tv/rest.rs`). Point at it and press to take it up again with either hand; pointing
near it shows its name.

Every knob does what it says: brightness, contrast, tone (bass or treble), focus and fine tuning on the 1950s set, color
and tint on the 1970s one, and behind the old sets the repairman's holds, height and width. A knob is turned with the
wrist or the stick, or pressed to step round, and stands where the channel, the volume or the color is. The 1970s remote's one key turns it on, then louder, then off; INPUT goes
between the channels and the console's game.

WittyPlay's world, where the server has it, shows on the window as it does on a television. A game started there takes the
controllers; the row under the window leaves it.

## On a computer

A small window takes the mouse and keyboard (`desk.rs`): a click gives the mouse to the headset, F12 gives it back, and
what is typed goes to the app. The headset app keeps its things in the folder `headset` inside the desktop app's, so
both can be open at once; you sign in to a server in each.

## Limits

- Live TV plays on the app's panel, not on the cinema's screen.
- The server doesn't say that a film is 180° or 360°. It is found from the title, the file's name and the picture's
  size; where that fails the shape is picked in the headset's menu.
- 3D films stored as two separate videos in one file (MVC) are shown to both eyes as one flat picture.
- Others in a watch party are a name and a colour on a seat, with no faces or movement: a room doesn't tell where a
  person looks.

## Where things are

| File | What |
|---|---|
| `space.rs` | Places, shapes, surfaces, and where a ray meets them |
| `xr/` | OpenXR: the device, the loop with its layers, the hands |
| `tv/`, `stage/telly.rs` | The Physical TV: a set of one of five times that stands in the room, with its remote, aerial and live channel |
| `stage.rs` | Everything that happens in the room, with no headset known: the same for `--look` |
| `desk.rs` | The computer's mouse and keyboard |
| `gaze.rs` | Look and pinch |
| `hands.rs`, `board.rs`, `sheet.rs` | What hands do, the headset's own screens, and what pictures are drawn on |
| `render/`, `rooms/` | The room as meshes and shaders, and the rooms |
| `sets/` | The television sets: their shapes, skins, light and sounds |
| `bar.rs`, `keyboard.rs`, `menu.rs`, `plate.rs` | The buttons under the panel, the keyboard, the headset's menu, names and hints |
| `film.rs`, `cinema.rs` | A film's shape, and the screen it is on |
| `around.rs` | Music's light around the person, behind the flash guard |
| `look.rs` | What the eyes would see, as pictures |
| `prefs.rs` | What is kept, in `headset.json` in the app's folder |
