# vegaplat

The window, OpenGL ES, keys, controllers, sound and life of an app on Vega OS, in plain C.

From <https://github.com/mitulshah3882/firetv-native>, folder `engine/vegaplat`, under the MIT licence in `LICENSE`
(Copyright (c) 2026 Mitul Shah).

Changed here, each place marked with `Witty:`

- `VP_EVENT_LAUNCH`: the app was launched again with an address.
- The lower triggers of a controller come as axes too, when the platform has them: `ABS_HAT2X` right, `ABS_HAT2Y` left.
- The volume, mute, power and Home keys are given back to the system. All others stay the app's, Back too.
- Sound doesn't stop after three minutes without a key: music is listened to for longer.
- Log lines start with `[witty]`.
- `vegaplat_internal.h` is new: it gives the graphics module, the display, the window and the app's instance to our
  other C++ file.

The rest is as it was, the splash, the sound and its focus included.
