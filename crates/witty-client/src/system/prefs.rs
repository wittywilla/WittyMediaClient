//! What this device likes of the window and the tray, and where the window was, in a file of their own.

use std::path::Path;

use serde::{Deserialize, Serialize};
use witty_shell::{Geometry, Options};

const FILE: &str = "window.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub size: Option<(f32, f32)>,
    pub position: Option<(i32, i32)>,
    pub fullscreen: bool,
    /// An icon in the tray.
    pub tray: bool,
    /// Closing the window leaves the app in the tray, so that downloads and music go on.
    pub stay: bool,
    /// The system's title bar rather than the app's own.
    pub system_bar: bool,
    /// The app doesn't ask whether there is a newer version of it.
    pub no_update_check: bool,
}

impl Prefs {
    pub fn load(folder: Option<&Path>) -> Self {
        folder
            .and_then(|folder| std::fs::read(folder.join(FILE)).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, folder: Option<&Path>) {
        let Some(folder) = folder else { return };
        let part = folder.join(format!("{FILE}.part"));
        let kept = serde_json::to_vec(self)
            .map_err(std::io::Error::from)
            .and_then(|bytes| std::fs::write(&part, bytes))
            .and_then(|()| std::fs::rename(&part, folder.join(FILE)));
        if let Err(error) = kept {
            log::warn!("Where the window was isn't kept: {error}");
        }
    }

    /// How the window opens: as it was closed.
    pub fn options(&self) -> Options {
        Options {
            size: self.size.filter(|(w, h)| (100.0..=32_768.0).contains(w) && (100.0..=32_768.0).contains(h)),
            position: self.position,
            fullscreen: self.fullscreen,
            own_frame: !self.system_bar && cfg!(all(any(windows, target_os = "macos", target_os = "linux"), not(vega))),
            ..Options::default()
        }
    }

    pub fn closed(&mut self, at: &Geometry) {
        // A minimized window on Windows says it is nowhere and no size: what was last known is kept then.
        if at.size.0 >= 100.0 && at.size.1 >= 100.0 && at.position.is_none_or(|(x, y)| x > -30_000 && y > -30_000) {
            (self.size, self.position) = (Some(at.size), at.position);
        }
        self.fullscreen = at.fullscreen;
    }
}
