//! Where the film's screen stands, and how what belongs to it is laid out about the person.
//!
//! All places here are as the person sits: the floor under their seat is the middle, and they look towards -z with their
//! eyes [`EYES`] up.

use glam::{Quat, Vec2, Vec3};

use crate::film::{Layout, View};
use crate::prefs::{Place, Prefs};
use crate::rooms::{EYES, plan};
use crate::space::{Pose, Shape};

/// The eyes of somebody sitting.
pub const EYE: Vec3 = Vec3::new(0.0, EYES, 0.0);

/// The room as the person sits in it: its origin (the floor under the middle seat), seen from their own seat.
pub fn room(prefs: &Prefs) -> Pose {
    let plan = plan(prefs.room);
    let middle = plan.rows.len() as i32 / 2;
    let row = (middle + prefs.seat).clamp(0, plan.rows.len().max(1) as i32 - 1) as usize;
    let mut origin = plan.rows.get(row).unwrap_or(&plan.seat).inverse();
    origin.at.y -= prefs.lower();
    origin
}

/// The film's screen, for a picture `aspect` wide to 1 high.
pub fn screen(layout: &Layout, prefs: &Prefs, aspect: f32) -> (Pose, Shape) {
    if layout.view != View::Flat {
        return (Pose::new(EYE, Quat::IDENTITY), crate::film::surface(layout, prefs, aspect));
    }
    if prefs.place == Place::Real {
        // A wall that isn't there: straight ahead, a little up.
        let shape = crate::film::surface(layout, prefs, aspect);
        let up = 4.0_f32.to_radians().tan() * prefs.distance;
        return (Pose::new(EYE + Vec3::new(0.0, up, -prefs.distance), Quat::IDENTITY), shape);
    }
    let plan = plan(prefs.room);
    let mut prefs = prefs.clone();
    prefs.distance = plan.fit(Vec2::ONE, prefs.distance).1;
    let shape = match crate::film::surface(layout, &prefs, aspect) {
        Shape::Panel { size, radius } => Shape::Panel { size: plan.fit(size, prefs.distance).0, radius },
        other => other,
    };
    // The middle seat's screen: another seat sees the same one from nearer or further.
    let at = Vec3::new(0.0, plan.screen_high, -prefs.distance);
    (room(&prefs).then(&Pose::new(at, Quat::IDENTITY)), shape)
}

/// Where the controls and the subtitles go: as large to the eye as the screen, `depth` of the way nearer.
pub fn words(film: &Pose, shape: &Shape, depth: f32) -> (Pose, Shape) {
    let near = 1.0 - depth.clamp(0.0, 0.8);
    let pose = Pose::new(EYE + (film.at - EYE) * near, film.turn);
    let shape = match *shape {
        Shape::Panel { size, radius } => Shape::Panel { size: size * near, radius: radius * near },
        other => other,
    };
    (pose, shape)
}

/// A panel at a distance from the eyes, `turn` to the side and `rise` up (radians), facing them.
pub fn facing(turn: f32, rise: f32, far: f32) -> Pose {
    let look = Quat::from_rotation_y(turn) * Quat::from_rotation_x(rise);
    Pose::new(EYE + look * Vec3::NEG_Z * far, look)
}

/// A panel's shape: `wide` degrees to the eye from `far` away, bent about the person.
pub fn bent(wide: f32, aspect: f32, far: f32) -> Shape {
    let width = wide.to_radians() * far;
    Shape::Panel { size: Vec2::new(width, width / aspect), radius: far }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Stereo;
    use crate::rooms::Kind;

    #[test]
    fn every_seat_sees_the_screen_ahead() {
        for kind in Kind::ALL {
            for seat in -2..=2 {
                for wide in [30.0, 62.0, 110.0] {
                    let prefs = Prefs { room: kind, seat, screen: wide, ..Prefs::default() };
                    let layout = Layout { stereo: Stereo::Mono, ..Layout::default() };
                    let (pose, shape) = screen(&layout, &prefs, 16.0 / 9.0);
                    let to = pose.at - EYE;
                    // A place on a sofa may be a little to one side of the middle.
                    assert!(to.z < -1.5 && (to.x / to.z).abs() < 0.15, "{kind:?} {seat} {to}");
                    let rise = (to.y / -to.z).atan().to_degrees();
                    assert!(rise.abs() < 18.0, "{kind:?} {seat}: {rise} degrees up");
                    let Shape::Panel { size, .. } = shape else { panic!() };
                    assert!(size.x <= plan(kind).widest + 0.01);
                }
            }
        }
    }

    #[test]
    fn words_look_as_large_as_the_screen() {
        let film = Pose::new(EYE + Vec3::new(0.0, 0.7, -7.0), Quat::IDENTITY);
        let (pose, shape) = words(&film, &Shape::Panel { size: Vec2::new(8.0, 4.5), radius: 28.0 }, 0.25);
        let Shape::Panel { size, .. } = shape else { panic!() };
        let across = |size: f32, far: f32| size / far;
        assert!((across(size.x, (pose.at - EYE).length()) - across(8.0, (film.at - EYE).length())).abs() < 1e-4);
    }
}
