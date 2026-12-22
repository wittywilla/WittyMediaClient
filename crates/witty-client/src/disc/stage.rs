//! The only place the disc player touches the engine: opening its stream, where its picture goes, and how a 3D one is
//! shown.

use witty_player::Player;
use witty_scene::Rect;

use crate::engine::{Aspect, Engine, Fit, Picture, ThreeD, Today};

/// Opens a stream of the disc's. Its picture fills the place [`place`] gives it, which already has the disc's own shape.
pub fn open(player: &mut dyn Player, url: &str, at: f64, muted: bool, three_d: ThreeD) -> Result<(), String> {
    player.mute(muted);
    player.set_speed(1.0);
    shape(player, three_d);
    player.open(url, at)
}

/// Tells the engine how to show the picture.
pub fn shape(player: &mut dyn Player, three_d: ThreeD) {
    let mut engine = Today(player);
    engine.set_picture(Picture { fit: Fit::Stretch, zoom: 100, aspect: Aspect::Auto });
    engine.set_three_d(three_d);
}

/// Whether the engine can turn a 3D picture into one eye's, or red and cyan.
pub fn shows_3d(player: &mut dyn Player) -> bool {
    Today(player).features().three_d
}

pub fn place(player: &mut dyn Player, rect: Rect, scale: f32) {
    player.place(rect.x.into(), rect.y.into(), rect.w.into(), rect.h.into(), scale.into());
}
