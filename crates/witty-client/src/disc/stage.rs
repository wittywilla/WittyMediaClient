//! The only place the disc player touches the engine: opening its stream, and how a 3D one is shown. Where the picture goes
//! is the scene's: the engine's frame is drawn into its `Paint::Video`.

use crate::engine::{Aspect, Engine, Fit, Picture, ThreeD};

/// Opens a stream of the disc's. Its picture fills its place in the scene, which already has the disc's own shape.
pub fn open(player: &mut dyn Engine, url: &str, at: f64, muted: bool, three_d: ThreeD) -> Result<(), String> {
    player.mute(muted);
    player.set_speed(1.0);
    shape(player, three_d);
    player.open(url, at)
}

/// Tells the engine how to show the picture.
pub fn shape(player: &mut dyn Engine, three_d: ThreeD) {
    player.set_picture(Picture { fit: Fit::Stretch, zoom: 100, aspect: Aspect::Auto });
    player.set_three_d(three_d);
}

/// Whether the engine can turn a 3D picture into one eye's, or red and cyan.
pub fn shows_3d(player: &dyn Engine) -> bool {
    player.features().three_d
}
