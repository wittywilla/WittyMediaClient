//! iPhone, iPad and Apple TV.

#[cfg(target_os = "ios")]
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_ui_kit::UIApplication;
#[cfg(target_os = "ios")]
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection,
};

#[cfg(target_os = "tvos")]
use super::Format;
use super::{Has, Now, System};
#[cfg(target_os = "ios")]
use raw_window_handle::RawWindowHandle;
#[cfg(target_os = "ios")]
use super::{Heard, Inbox};

#[derive(Default)]
pub struct Phone {
    #[cfg(target_os = "ios")]
    controls: Option<MediaControls>,
    #[cfg(target_os = "ios")]
    said: Option<Now>,
    awake: bool,
    /// The app's view, under which the small window's picture lies.
    #[cfg(target_os = "ios")]
    view: Option<std::ptr::NonNull<std::ffi::c_void>>,
    #[cfg(target_os = "ios")]
    pip: Option<super::pip::Pip>,
    #[cfg(target_os = "ios")]
    interruptions: bool,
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

/// Says when a call or an alarm takes the sound, and when it gives it back.
#[cfg(target_os = "ios")]
fn hear_interruptions() {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::msg_send;
    use objc2_foundation::NSString;
    let Some(centre) = AnyClass::get(c"NSNotificationCenter") else { return };
    let heard = block2::RcBlock::new(|note: std::ptr::NonNull<AnyObject>| {
        // SAFETY: the notification the system gives, whose `userInfo` says which way the sound went.
        let kind: usize = unsafe {
            let info: Option<Retained<AnyObject>> = msg_send![note.as_ref(), userInfo];
            let Some(info) = info else { return };
            let key = NSString::from_str("AVAudioSessionInterruptionTypeKey");
            let number: Option<Retained<AnyObject>> = msg_send![&*info, objectForKey: &*key];
            let Some(number) = number else { return };
            msg_send![&*number, unsignedIntegerValue]
        };
        // 1 is began, 0 ended.
        Inbox::shared().put(Heard::Interrupted(kind == 1));
    });
    let name = NSString::from_str("AVAudioSessionInterruptionNotification");
    // SAFETY: the centre's own methods; what it gives back is kept by it for as long as the app runs.
    unsafe {
        let centre: Retained<AnyObject> = msg_send![centre, defaultCenter];
        let watched: Retained<AnyObject> = msg_send![
            &*centre,
            addObserverForName: &*name,
            object: None::<&AnyObject>,
            queue: None::<&AnyObject>,
            usingBlock: &*heard,
        ];
        std::mem::forget(watched);
    }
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
        #[cfg(target_os = "ios")]
        let small = super::pip::supported();
        #[cfg(not(target_os = "ios"))]
        let small = false;
        Has { hides: true, small, shelf: cfg!(target_os = "tvos"), ..Has::default() }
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
    fn attach(&mut self, window: RawWindowHandle) {
        if let RawWindowHandle::UiKit(handle) = window {
            self.view = Some(handle.ui_view);
        }
        if !std::mem::replace(&mut self.interruptions, true) {
            hear_interruptions();
        }
    }

    #[cfg(target_os = "ios")]
    fn small_when_left(&mut self, shape: Option<(u32, u32)>) {
        match (shape, &self.pip) {
            (Some(_), None) => {
                self.pip = self.view.and_then(|view| super::pip::Pip::new(view.as_ptr()));
            }
            // One that shows now stays until it is closed.
            (None, Some(_)) if !super::pip::Pip::active() => self.pip = None,
            _ => {}
        }
    }

    #[cfg(target_os = "ios")]
    fn goes_small(&self) -> bool {
        self.pip.is_some()
    }

    #[cfg(target_os = "ios")]
    fn wants_pictures(&self) -> bool {
        self.pip.is_some()
    }

    #[cfg(target_os = "ios")]
    fn picture(&mut self, picture: &witty_paint::Video<'_>) {
        if let Some(pip) = &mut self.pip {
            pip.show(picture);
        }
    }

    #[cfg(target_os = "tvos")]
    fn match_display(&mut self, format: Option<Format>) -> bool {
        super::display::match_to(format)
    }

    #[cfg(target_os = "ios")]
    fn now(&mut self, now: Option<&Now>) {
        if let (Some(pip), Some(now)) = (&self.pip, now) {
            pip.playing(now.playing);
        }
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
