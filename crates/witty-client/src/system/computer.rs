//! Windows, macOS, Linux and FreeBSD.

use std::path::{Path, PathBuf};
use std::time::Duration;

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use raw_window_handle::RawWindowHandle;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection,
};

use super::{Has, Heard, Inbox, Now, System, tray};

const NAME: &str = "WittyMediaClient";
const ID: &str = "com.wittywilla.wittymediaclient";

/// How the app came to this computer, for what depends on it.
#[derive(Debug, Default, PartialEq)]
enum Package {
    /// Installed, or run from its folder.
    #[default]
    Plain,
    /// A single file that unpacks itself somewhere else at each start, which is the one to start.
    AppImage(PathBuf),
    /// A Flatpak or a Snap. It can't add to what the computer starts, and its store brings it up to date.
    Sandbox,
}

/// What another app's package left in the environment, say a terminal's, says nothing of this one.
fn package(
    flatpak: bool,
    snap: Option<&str>,
    appimage: Option<&str>,
    unpacked: Option<&str>,
    program: &Path,
) -> Package {
    if flatpak || snap == Some("wittymediaclient") {
        return Package::Sandbox;
    }
    match (appimage, unpacked) {
        (Some(file), Some(folder)) if !folder.is_empty() && program.starts_with(folder) => {
            Package::AppImage(file.into())
        }
        _ => Package::Plain,
    }
}

#[derive(Default)]
pub struct Computer {
    package: Package,
    controls: Option<MediaControls>,
    said: Option<Now>,
    #[cfg(not(target_os = "freebsd"))]
    awake: Option<(bool, keepawake::KeepAwake)>,
    tray: Option<tray::Tray>,
    launch: Option<AutoLaunch>,
    #[cfg(target_os = "macos")]
    bar: Option<super::menubar::Bar>,
}

impl Computer {
    pub fn new() -> Self {
        let program = std::env::current_exe().ok();
        let package = if cfg!(any(target_os = "linux", target_os = "freebsd")) {
            let said = |name: &str| std::env::var(name).ok();
            package(
                Path::new("/.flatpak-info").exists(),
                said("SNAP_NAME").as_deref(),
                said("APPIMAGE").as_deref(),
                said("APPDIR").as_deref(),
                program.as_deref().unwrap_or(Path::new("")),
            )
        } else {
            Package::Plain
        };
        let starts = match &package {
            Package::Plain => program,
            Package::AppImage(file) => Some(file.clone()),
            Package::Sandbox => None,
        };
        let launch = starts.and_then(|program| {
            AutoLaunchBuilder::new()
                .set_app_name(NAME)
                .set_app_path(&program.to_string_lossy())
                .build()
                .map_err(|error| log::info!("The app can't start with the computer here: {error}"))
                .ok()
        });
        Self { package, launch, ..Self::default() }
    }
}

fn heard(event: MediaControlEvent) -> Option<Heard> {
    let way = |direction, by: Duration| match direction {
        SeekDirection::Forward => by.as_secs_f64(),
        SeekDirection::Backward => -by.as_secs_f64(),
    };
    Some(match event {
        MediaControlEvent::Play => Heard::Play,
        MediaControlEvent::Pause => Heard::Pause,
        MediaControlEvent::Toggle => Heard::PlayPause,
        MediaControlEvent::Next => Heard::Next,
        MediaControlEvent::Previous => Heard::Previous,
        MediaControlEvent::Stop => Heard::Stop,
        MediaControlEvent::Seek(SeekDirection::Forward) => Heard::On,
        MediaControlEvent::Seek(SeekDirection::Backward) => Heard::Back,
        MediaControlEvent::SeekBy(direction, by) => Heard::Step(way(direction, by)),
        MediaControlEvent::SetPosition(MediaPosition(at)) => Heard::Seek(at.as_secs_f64()),
        MediaControlEvent::OpenUri(link) => {
            witty_shell::opened(vec![link]);
            return None;
        }
        MediaControlEvent::Raise => Heard::Front,
        MediaControlEvent::Quit => Heard::Quit,
        _ => return None,
    })
}

impl System for Computer {
    fn has(&self) -> Has {
        Has {
            tray: true,
            starts: self.launch.is_some(),
            updates: self.package != Package::Sandbox && !cfg!(feature = "store"),
            frame: cfg!(not(target_os = "freebsd")),
            ..Has::default()
        }
    }

    fn attach(&mut self, window: RawWindowHandle) {
        #[cfg(target_os = "macos")]
        if self.bar.is_none() {
            self.bar = super::menubar::Bar::new().map_err(|error| log::warn!("The menu bar: {error}")).ok();
        }
        if self.controls.is_some() {
            return;
        }
        let hwnd = match window {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut std::ffi::c_void),
            _ => None,
        };
        let made = MediaControls::new(PlatformConfig { display_name: NAME, dbus_name: "wittymediaclient", hwnd })
            .and_then(|mut controls| {
                controls.attach(|event| {
                    if let Some(heard) = heard(event) {
                        Inbox::shared().put(heard);
                    }
                })?;
                Ok(controls)
            });
        match made {
            Ok(controls) => self.controls = Some(controls),
            Err(error) => log::info!("The system's media controls aren't there: {error:?}"),
        }
    }

    fn now(&mut self, now: Option<&Now>) {
        if let Some(controls) = &mut self.controls {
            let same = |a: &Now, b: &Now| {
                (&a.title, &a.line, &a.album, &a.picture, a.duration)
                    == (&b.title, &b.line, &b.album, &b.picture, b.duration)
            };
            let result = match now {
                None => controls.set_playback(MediaPlayback::Stopped),
                Some(now) => {
                    let place = Some(MediaPosition(Duration::from_secs_f64(now.position.clamp(0.0, 1e8))));
                    let picture =
                        now.picture.as_ref().and_then(|path| url::Url::from_file_path(path).ok()).map(String::from);
                    let told = if self.said.as_ref().is_some_and(|said| same(said, now)) {
                        Ok(())
                    } else {
                        controls.set_metadata(MediaMetadata {
                            title: Some(&now.title),
                            artist: Some(&now.line).filter(|line| !line.is_empty()).map(String::as_str),
                            album: Some(&now.album).filter(|album| !album.is_empty()).map(String::as_str),
                            cover_url: picture.as_deref(),
                            duration: now.duration.map(|all| Duration::from_secs_f64(all.clamp(0.0, 1e8))),
                        })
                    };
                    told.and_then(|()| {
                        controls.set_playback(if now.playing {
                            MediaPlayback::Playing { progress: place }
                        } else {
                            MediaPlayback::Paused { progress: place }
                        })
                    })
                }
            };
            if let Err(error) = result {
                log::info!("The system wasn't told what plays: {error:?}");
            }
        }
        if let Some(tray) = &mut self.tray {
            tray.now(now);
        }
        self.said = now.cloned();
    }

    #[cfg_attr(target_os = "freebsd", expect(unused_variables))]
    fn awake(&mut self, on: bool, screen: bool) {
        #[cfg(not(target_os = "freebsd"))]
        {
            if self.awake.as_ref().map(|(screen, _)| *screen) == on.then_some(screen) {
                return;
            }
            self.awake = None;
            if on {
                let keep = |idle: bool| {
                    keepawake::Builder::default()
                        .display(screen)
                        .idle(idle)
                        .reason("Playing")
                        .app_name(NAME)
                        .app_reverse_domain(ID)
                        .create()
                };
                // A sandbox may not reach the system's lock against sleep: the screen's own still keeps a film on.
                match keep(true).or_else(|error| if screen { keep(false) } else { Err(error) }) {
                    Ok(kept) => self.awake = Some((screen, kept)),
                    Err(error) => log::info!("The computer may go to sleep while playing: {error}"),
                }
            }
        }
    }

    fn tray(&mut self, on: bool) -> bool {
        if !on {
            self.tray = None;
        } else if self.tray.is_none() {
            match tray::Tray::new() {
                Ok(mut tray) => {
                    tray.now(self.said.as_ref());
                    self.tray = Some(tray);
                }
                Err(error) => log::info!("There is no tray: {error}"),
            }
        }
        self.tray.is_some()
    }

    fn starts(&self) -> bool {
        self.launch.as_ref().is_some_and(|launch| launch.is_enabled().unwrap_or(false))
    }

    fn set_starts(&mut self, on: bool) -> Result<(), String> {
        let launch = self.launch.as_ref().ok_or("This computer starts no apps by itself.")?;
        if on { launch.enable() } else { launch.disable() }.map_err(|error| error.to_string())
    }
}

/// The app's mark for the tray: a light triangle in a disc, drawn here so that no file is needed. RGBA.
pub(super) fn mark(side: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    let middle = side as f32 / 2.0;
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = ((x as f32 + 0.5 - middle) / middle, (y as f32 + 0.5 - middle) / middle);
            let disc = ((1.0 - (dx * dx + dy * dy).sqrt()) * middle).clamp(0.0, 1.0);
            let inside = dx > -0.3 && dx < 0.5 && dy.abs() < (0.5 - dx) * 0.6;
            let [r, g, b] = if inside { [255, 255, 255] } else { [92, 107, 242] };
            out.extend([r, g, b, (disc * 255.0) as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_image_starts_by_its_file_and_a_sandbox_not_at_all() {
        let inside = Path::new("/tmp/.mount_x/usr/lib/witty-client");
        let file = Some("/home/sam/w.AppImage");
        assert_eq!(
            package(false, None, file, Some("/tmp/.mount_x"), inside),
            Package::AppImage("/home/sam/w.AppImage".into())
        );
        // Started from another app's AppImage or Snap, which left its words behind.
        let installed = Path::new("/usr/bin/wittymediaclient");
        assert_eq!(package(false, Some("code"), file, Some("/tmp/.mount_y"), installed), Package::Plain);
        assert_eq!(package(false, Some("wittymediaclient"), None, None, installed), Package::Sandbox);
        assert_eq!(package(true, None, None, None, installed), Package::Sandbox);
    }
}
