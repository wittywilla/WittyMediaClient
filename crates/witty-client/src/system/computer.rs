//! Windows, macOS, Linux and FreeBSD.

use std::time::Duration;

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use raw_window_handle::RawWindowHandle;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection,
};

use super::{Has, Heard, Inbox, Now, System, tray};

const NAME: &str = "WittyMediaClient";
const ID: &str = "com.wittywilla.wittymediaclient";

#[derive(Default)]
pub struct Computer {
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
        let launch = std::env::current_exe().ok().and_then(|program| {
            AutoLaunchBuilder::new()
                .set_app_name(NAME)
                .set_app_path(&program.to_string_lossy())
                .build()
                .map_err(|error| log::info!("The app can't start with the computer here: {error}"))
                .ok()
        });
        Self { launch, ..Self::default() }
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
            let same = |a: &Now, b: &Now| (&a.title, &a.line, &a.picture, a.duration) == (&b.title, &b.line, &b.picture, b.duration);
            let result = match now {
                None => controls.set_playback(MediaPlayback::Stopped),
                Some(now) => {
                    let place = Some(MediaPosition(Duration::from_secs_f64(now.position.clamp(0.0, 1e8))));
                    let picture = now
                        .picture
                        .as_ref()
                        .and_then(|path| url::Url::from_file_path(path).ok())
                        .map(String::from);
                    let told = if self.said.as_ref().is_some_and(|said| same(said, now)) {
                        Ok(())
                    } else {
                        controls.set_metadata(MediaMetadata {
                            title: Some(&now.title),
                            artist: Some(&now.line).filter(|line| !line.is_empty()).map(String::as_str),
                            album: None,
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
                let made = keepawake::Builder::default()
                    .display(screen)
                    .idle(true)
                    .reason("Playing")
                    .app_name(NAME)
                    .app_reverse_domain(ID)
                    .create();
                match made {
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
