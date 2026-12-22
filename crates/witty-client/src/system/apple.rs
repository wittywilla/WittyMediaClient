//! iPhone, iPad and Apple TV.

#[cfg(target_os = "ios")]
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_ui_kit::UIApplication;
#[cfg(target_os = "ios")]
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection,
};

use super::{Has, Now, System};
#[cfg(target_os = "ios")]
use super::{Heard, Inbox};

#[derive(Default)]
pub struct Phone {
    #[cfg(target_os = "ios")]
    controls: Option<MediaControls>,
    #[cfg(target_os = "ios")]
    said: Option<Now>,
    awake: bool,
    #[cfg(target_os = "tvos")]
    listens: bool,
    #[cfg(target_os = "tvos")]
    pictures: Option<std::path::PathBuf>,
}

#[cfg(target_os = "ios")]
fn heard(event: MediaControlEvent) -> Option<Heard> {
    Some(match event {
        MediaControlEvent::Play => Heard::Play,
        MediaControlEvent::Pause => Heard::Pause,
        MediaControlEvent::Toggle => Heard::PlayPause,
        MediaControlEvent::Next => Heard::Next,
        MediaControlEvent::Previous => Heard::Previous,
        MediaControlEvent::Stop => Heard::Stop,
        MediaControlEvent::Seek(SeekDirection::Forward) => Heard::On,
        MediaControlEvent::Seek(SeekDirection::Backward) => Heard::Back,
        MediaControlEvent::SeekBy(SeekDirection::Forward, by) => Heard::Step(by.as_secs_f64()),
        MediaControlEvent::SeekBy(SeekDirection::Backward, by) => Heard::Step(-by.as_secs_f64()),
        MediaControlEvent::SetPosition(MediaPosition(at)) => Heard::Seek(at.as_secs_f64()),
        _ => return None,
    })
}

/// Sound that goes on with the app out of sight and the ringer off, as a player's does.
fn sound(on: bool) {
    use objc2_avf_audio::{
        AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayback, AVAudioSessionModeMoviePlayback,
    };
    // SAFETY: the app's one audio session, on the main thread, with the system's own names.
    let result = unsafe {
        let session = AVAudioSession::sharedInstance();
        if on
            && let (Some(category), Some(mode)) = (AVAudioSessionCategoryPlayback, AVAudioSessionModeMoviePlayback)
            && let Err(error) = session.setCategory_mode_options_error(category, mode, AVAudioSessionCategoryOptions::empty())
        {
            log::info!("The sound's kind wasn't taken: {error}");
        }
        session.setActive_error(on)
    };
    if let Err(error) = result {
        log::info!("The sound session: {error}");
    }
}

impl System for Phone {
    fn has(&self) -> Has {
        Has { hides: true, shelf: cfg!(target_os = "tvos"), ..Has::default() }
    }

    #[cfg(target_os = "tvos")]
    fn shelf_pictures(&mut self, folder: &std::path::Path) {
        self.pictures = Some(folder.to_path_buf());
    }

    #[cfg(target_os = "tvos")]
    fn shelf(&mut self, rows: &[super::Shelf]) {
        super::apple_shelf::put(self.pictures.as_deref(), rows);
    }

    #[cfg(target_os = "ios")]
    fn now(&mut self, now: Option<&Now>) {
        let Some(now) = now else {
            if self.said.take().is_some() {
                self.controls = None;
                sound(false);
            }
            return;
        };
        if self.controls.is_none() {
            sound(true);
            let made = MediaControls::new(PlatformConfig { display_name: "", dbus_name: "", hwnd: None }).and_then(
                |mut controls| {
                    controls.attach(|event| {
                        if let Some(heard) = heard(event) {
                            Inbox::shared().put(heard);
                        }
                    })?;
                    Ok(controls)
                },
            );
            self.controls = made.map_err(|error| log::info!("No controls on the lock screen: {error:?}")).ok();
        }
        let Some(controls) = &mut self.controls else { return };
        let place = Some(MediaPosition(Duration::from_secs_f64(now.position.clamp(0.0, 1e8))));
        let same = self.said.as_ref().is_some_and(|said| {
            (&said.title, &said.line, &said.picture, said.duration) == (&now.title, &now.line, &now.picture, now.duration)
        });
        let picture =
            now.picture.as_ref().and_then(|path| url::Url::from_file_path(path).ok()).map(String::from);
        let told = if same {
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
        let result = told.and_then(|()| {
            controls.set_playback(if now.playing {
                MediaPlayback::Playing { progress: place }
            } else {
                MediaPlayback::Paused { progress: place }
            })
        });
        if let Err(error) = result {
            log::info!("The lock screen wasn't told what plays: {error:?}");
        }
        self.said = Some(now.clone());
    }

    #[cfg(target_os = "tvos")]
    fn now(&mut self, now: Option<&Now>) {
        sound(now.is_some());
        if now.is_some() && !std::mem::replace(&mut self.listens, true) {
            super::apple_now::listen();
        }
        super::apple_now::say(now);
    }

    fn awake(&mut self, on: bool, screen: bool) {
        let on = on && screen;
        if std::mem::replace(&mut self.awake, on) == on {
            return;
        }
        if let Some(main) = MainThreadMarker::new() {
            UIApplication::sharedApplication(main).setIdleTimerDisabled(on);
        }
    }
}
