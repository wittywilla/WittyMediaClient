Fixed
Group: WittyTV on a phone (#160)
- **A phone turns to landscape for a video** in the big player (films, episodes, Live TV full screen), and back to
  portrait at its end or when the player closes, even with the rotation lock on. A video taller than wide stays
  upright. A new **Rotate** button in the player turns it to portrait (or back) for that video. Tablets and TVs are
  never turned. On iPhone too (requestGeometryUpdate; built by the macOS CI only). Turning never restarts the video.
