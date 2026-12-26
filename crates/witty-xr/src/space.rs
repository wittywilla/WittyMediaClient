//! Places in the room, the shapes that show a picture, and where a ray meets them.
//!
//! Metres; right-handed, as OpenXR has it: x to the right, y up, and -z ahead.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};

/// Somewhere in the room, and which way it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
}

impl Default for Pose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Pose {
    pub const IDENTITY: Self = Self { at: Vec3::ZERO, turn: Quat::IDENTITY };

    pub const fn new(at: Vec3, turn: Quat) -> Self {
        Self { at, turn }
    }

    /// What `inner` is in the room when it was given from this place.
    pub fn then(&self, inner: &Self) -> Self {
        Self { at: self.point(inner.at), turn: (self.turn * inner.turn).normalize() }
    }

    pub fn inverse(&self) -> Self {
        let turn = self.turn.inverse();
        Self { at: turn * -self.at, turn }
    }

    pub fn point(&self, inner: Vec3) -> Vec3 {
        self.at + self.turn * inner
    }

    /// Where it looks.
    pub fn ahead(&self) -> Vec3 {
        self.turn * Vec3::NEG_Z
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.turn, self.at)
    }

    /// Between this and another: 0 is this.
    pub fn towards(&self, other: &Self, share: f32) -> Self {
        Self { at: self.at.lerp(other.at, share), turn: self.turn.slerp(other.turn, share) }
    }

    /// Which way it looks along the floor, as a turn about the upright. Lying on one's back and looking straight up, the way
    /// the top of the head doesn't point.
    pub fn heading(&self) -> f32 {
        let ahead = self.ahead();
        let flat = if ahead.y.abs() < 0.95 { ahead } else { self.turn * Vec3::Y * -ahead.y.signum() };
        (-flat.x).atan2(-flat.z)
    }

    /// Which way everything is turned for somebody whose head is like this: upright and towards where they look. Resting,
    /// it is also turned up or down to that, and round to the side for a head on a pillow.
    pub fn rest(&self, lying: bool) -> Quat {
        let turn = Quat::from_rotation_y(self.heading());
        if !lying {
            return turn;
        }
        let turn = turn * Quat::from_rotation_x(self.pitch());
        let left = turn.inverse() * self.turn;
        let roll = (2.0 * left.z.atan2(left.w) + PI).rem_euclid(TAU) - PI;
        // A head that is only a little aslant doesn't mean it.
        if roll.abs() > 0.4 { (turn * Quat::from_rotation_z(roll)).normalize() } else { turn }
    }

    /// Where the seat goes, for a head seen from it, so that the person is turned this far to the left in the room and
    /// their head stays where it is.
    pub fn turned(&self, head: &Self, left: f32) -> Self {
        let after = Self { at: head.at, turn: Quat::from_rotation_y(left) * head.turn };
        self.then(head).then(&after.inverse())
    }

    /// How far up it looks, in radians.
    pub fn pitch(&self) -> f32 {
        self.ahead().y.clamp(-1.0, 1.0).asin()
    }
}

/// How far an eye sees to each side, in radians: left and down are below 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fov {
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

impl Fov {
    /// The same to every side, for a given height and shape.
    pub fn even(height: f32, shape: f32) -> Self {
        let up = height / 2.0;
        let right = (up.tan() * shape).atan();
        Self { left: -right, right, up, down: -up }
    }

    /// The projection to wgpu's clip space (depth 0 near to 1 far).
    pub fn projection(&self, near: f32, far: f32) -> Mat4 {
        let (l, r, u, d) = (self.left.tan(), self.right.tan(), self.up.tan(), self.down.tan());
        let (w, h) = ((r - l).max(1e-4), (u - d).max(1e-4));
        Mat4::from_cols_array(&[
            2.0 / w,
            0.0,
            0.0,
            0.0,
            0.0,
            2.0 / h,
            0.0,
            0.0,
            (r + l) / w,
            (u + d) / h,
            -far / (far - near),
            -1.0,
            0.0,
            0.0,
            -far * near / (far - near),
            0.0,
        ])
    }
}

/// One eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub pose: Pose,
    pub fov: Fov,
}

/// Which part of a texture is shown: x, y, width and height, in parts of it.
pub type Part = [f32; 4];
/// All of it.
pub const WHOLE: Part = [0.0, 0.0, 1.0, 1.0];

/// The shape of a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// `size` metres along the surface and up, bent about an upright axis `radius` in front of its middle (towards who looks). A radius
    /// of `f32::INFINITY` is flat. The pose is the middle of the surface, looking at the person along its +z.
    Panel { size: Vec2, radius: f32 },
    /// The inside of a sphere about the pose: `across` radians wide about -z, from `down` to `up` above the horizon.
    Sphere { radius: f32, across: f32, up: f32, down: f32 },
}

impl Shape {
    pub const FULL: Self = Self::Sphere { radius: 40.0, across: TAU, up: FRAC_PI_2, down: -FRAC_PI_2 };
    pub const HALF: Self = Self::Sphere { radius: 40.0, across: PI, up: FRAC_PI_2, down: -FRAC_PI_2 };

    pub fn is_flat(&self) -> bool {
        matches!(self, Self::Panel { radius, .. } if !radius.is_finite())
    }

    /// The point of the surface at `u` and `v` (0 to 1, from its top left), before its pose.
    pub fn point(&self, u: f32, v: f32) -> Vec3 {
        match *self {
            Self::Panel { size, radius } => {
                let (along, up) = ((u - 0.5) * size.x, (0.5 - v) * size.y);
                if radius.is_finite() {
                    let angle = along / radius;
                    Vec3::new(radius * angle.sin(), up, radius * (1.0 - angle.cos()))
                } else {
                    Vec3::new(along, up, 0.0)
                }
            }
            Self::Sphere { radius, across, up, down } => {
                let (turn, rise) = ((u - 0.5) * across, up + (down - up) * v);
                Vec3::new(turn.sin() * rise.cos(), rise.sin(), -turn.cos() * rise.cos()) * radius
            }
        }
    }
}

/// Where a ray met a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    /// From 0 to 1, from the top left of the surface.
    pub uv: Vec2,
    /// How far along the ray, in metres.
    pub far: f32,
    pub at: Vec3,
}

/// Where a ray from `ray` straight ahead meets a surface placed at `pose`.
pub fn meet(ray: &Pose, pose: &Pose, shape: &Shape) -> Option<Met> {
    let inner = pose.inverse();
    let from = inner.point(ray.at);
    let along = inner.turn * ray.ahead();
    let Shape::Panel { size, radius } = *shape else { return None };
    if size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let (far, u) = if radius.is_finite() {
        // The axis is upright through (0, radius) in x and z.
        let (ox, oz) = (from.x, from.z - radius);
        let a = along.x * along.x + along.z * along.z;
        if a < 1e-9 {
            return None;
        }
        let b = ox * along.x + oz * along.z;
        let c = ox * ox + oz * oz - radius * radius;
        let root = (b * b - a * c).max(-1.0);
        if root < 0.0 {
            return None;
        }
        // The far side of the circle is the surface, seen from inside it.
        let far = (-b + root.sqrt()) / a;
        let hit = from + along * far;
        let angle = hit.x.atan2(radius - hit.z);
        (far, angle * radius / size.x + 0.5)
    } else {
        if along.z.abs() < 1e-6 {
            return None;
        }
        let far = -from.z / along.z;
        (far, (from.x + along.x * far) / size.x + 0.5)
    };
    let v = 0.5 - (from.y + along.y * far) / size.y;
    let uv = Vec2::new(u, v);
    (far > 0.0 && (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then(|| Met {
        uv,
        far,
        at: ray.at + ray.ahead() * far,
    })
}

/// A fingertip near a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub uv: Vec2,
    /// How far in front of it the tip is, in metres. Below 0 it went through.
    pub before: f32,
    /// A ray that meets the surface just there, from a little in front of it.
    pub ray: Pose,
}

/// Where a fingertip is on a surface placed at `pose`, however far in front of it or behind.
pub fn touch(tip: Vec3, pose: &Pose, shape: &Shape) -> Option<Touch> {
    let Shape::Panel { size, radius } = *shape else { return None };
    if size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }
    let at = pose.inverse().point(tip);
    let (along, before, out) = if radius.is_finite() {
        // From the upright axis it is bent about.
        let (x, z) = (at.x, radius - at.z);
        let from = x.hypot(z);
        if from < 1e-4 {
            return None;
        }
        (x.atan2(z) * radius, radius - from, Vec3::new(-x / from, 0.0, z / from))
    } else {
        (at.x, at.z, Vec3::Z)
    };
    let uv = Vec2::new(along / size.x + 0.5, 0.5 - at.y / size.y);
    let on = (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y);
    on.then(|| {
        let start = shape.point(uv.x, uv.y) + out * 0.03;
        let ray = Pose::new(pose.point(start), pose.turn * Quat::from_rotation_arc(Vec3::NEG_Z, -out));
        Touch { uv, before, ray }
    })
}

/// What a surface is, so that its layer and texture are kept from one frame to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Which {
    /// In this order from the back to the front.
    Film,
    /// The visualizer's guarded picture.
    Music,
    App,
    /// The row of buttons under the app's panel.
    Bar,
    Menu,
    Keyboard,
}

/// A picture somewhere in the room.
#[derive(Clone, Debug)]
pub struct Surface {
    pub which: Which,
    pub pose: Pose,
    pub shape: Shape,
    /// The colours in it are as a screen is sent them (sRGB, in a plain Unorm texture), multiplied by alpha.
    pub view: wgpu::TextureView,
    /// Its size in pixels.
    pub size: (u32, u32),
    /// What the left and the right eye see of it.
    pub parts: [Part; 2],
    /// Nothing behind it shows.
    pub opaque: bool,
    /// How round its corners are, in metres. Only for a panel.
    pub corner: f32,
    /// From 0, unseen, to 1.
    pub seen: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_what_it_points_at() {
        for radius in [f32::INFINITY, 3.0, 1.6] {
            let shape = Shape::Panel { size: Vec2::new(2.0, 1.2), radius };
            let pose = Pose::new(Vec3::new(0.3, 1.4, -2.0), Quat::from_rotation_y(0.2));
            for (u, v) in [(0.5, 0.5), (0.1, 0.2), (0.9, 0.75)] {
                let to = pose.point(shape.point(u, v));
                let from = Vec3::new(-0.2, 1.1, 0.1);
                let ray = Pose::new(from, Quat::from_rotation_arc(Vec3::NEG_Z, (to - from).normalize()));
                let met = meet(&ray, &pose, &shape).unwrap();
                assert!((met.uv - Vec2::new(u, v)).length() < 1e-3, "{radius} {u} {v}: {met:?}");
            }
        }
    }

    #[test]
    fn a_fingertip_is_where_its_ray_meets() {
        for radius in [f32::INFINITY, 1.4] {
            let shape = Shape::Panel { size: Vec2::new(1.2, 0.8), radius };
            let pose = Pose::new(Vec3::new(0.1, 1.0, -0.5), Quat::from_rotation_y(0.3) * Quat::from_rotation_x(-0.4));
            for uv in [Vec2::new(0.5, 0.5), Vec2::new(0.05, 0.9), Vec2::new(0.95, 0.2)] {
                let on = pose.point(shape.point(uv.x, uv.y));
                let found = touch(on, &pose, &shape).unwrap();
                assert!((found.uv - uv).length() < 1e-3 && found.before.abs() < 1e-3, "{radius} {uv}: {found:?}");
                let met = meet(&found.ray, &pose, &shape).unwrap();
                assert!((met.uv - uv).length() < 1e-3 && (met.far - 0.03).abs() < 1e-3, "{radius} {uv}: {met:?}");
                let front = touch(on - found.ray.ahead() * 0.05, &pose, &shape).unwrap();
                assert!((front.before - 0.05).abs() < 1e-3, "{front:?}");
            }
        }
    }

    #[test]
    fn resting_turns_everything_to_the_head() {
        let head = |x: f32, z: f32| {
            let turn = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
            Pose::new(Vec3::Y, turn)
        };
        let sees = |head: Pose, lying| (head.turn.inverse() * head.rest(lying)).normalize();
        // On one's back, on one's side, and both.
        for (up, side) in [(1.2, 0.0), (0.0, 1.5), (0.3, -1.4)] {
            assert!(sees(head(up, side), true).angle_between(Quat::IDENTITY) < 1e-2, "{up} {side}");
        }
        // A little aslant is level, and so is everyone who sits.
        assert!((head(0.5, 0.2).rest(true) * Vec3::X).y.abs() < 1e-4);
        assert!((head(0.9, 1.0).rest(false) * Vec3::Y).distance(Vec3::Y) < 1e-4);
    }

    #[test]
    fn a_turn_goes_about_the_head() {
        let seat = Pose::new(Vec3::new(0.4, 0.0, 1.0), Quat::from_rotation_y(0.3));
        let head = Pose::new(Vec3::new(0.1, 1.2, -0.2), Quat::from_rotation_y(-0.2));
        let after = seat.turned(&head, 0.5);
        let world = seat.then(&head);
        let now = after.inverse().then(&world);
        assert!(now.at.distance(head.at) < 1e-4, "{now:?}");
        assert!((now.heading() - (head.heading() + 0.5)).abs() < 1e-4, "{now:?}");
        assert!((after.turn * Vec3::Y).distance(Vec3::Y) < 1e-4);
    }

    #[test]
    fn heading_follows_the_head() {
        let pose = Pose::new(Vec3::ZERO, Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.3));
        assert!((pose.heading() - 0.7).abs() < 1e-4);
    }
}
