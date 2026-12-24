//! The headset, through OpenXR.

mod gpu;
mod input;
mod session;

pub use gpu::{Chain, Gpu};
pub use session::{Start, run};

use openxr as xr;

use crate::space::{Fov, Pose};
use glam::{Quat, Vec3};

pub(crate) fn pose(pose: xr::Posef) -> Pose {
    let (q, p) = (pose.orientation, pose.position);
    Pose::new(Vec3::new(p.x, p.y, p.z), Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize())
}

pub(crate) fn posef(pose: &Pose) -> xr::Posef {
    let (q, p) = (pose.turn, pose.at);
    xr::Posef {
        orientation: xr::Quaternionf { x: q.x, y: q.y, z: q.z, w: q.w },
        position: xr::Vector3f { x: p.x, y: p.y, z: p.z },
    }
}

pub(crate) fn fov(fov: xr::Fovf) -> Fov {
    Fov { left: fov.angle_left, right: fov.angle_right, up: fov.angle_up, down: fov.angle_down }
}

/// What went wrong, in words a person can do something with where there are any.
pub(crate) fn words(what: &str, error: xr::sys::Result) -> String {
    use xr::sys::Result as R;
    match error {
        R::ERROR_RUNTIME_UNAVAILABLE | R::ERROR_RUNTIME_FAILURE => {
            "No headset software is running. Start SteamVR (or another OpenXR runtime), then start this again.".into()
        }
        R::ERROR_FORM_FACTOR_UNAVAILABLE => "No headset is connected. Connect it and put it on.".into(),
        R::ERROR_FORM_FACTOR_UNSUPPORTED => "The headset software that is running has no headset.".into(),
        other => format!("{what}: {other}"),
    }
}
