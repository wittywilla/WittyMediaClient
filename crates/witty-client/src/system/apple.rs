//! iPhone, iPad and Apple TV.

use std::sync::atomic::{AtomicUsize, Ordering};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::NSString;
use objc2_ui_kit::UIApplication;
use raw_window_handle::RawWindowHandle;

#[cfg(target_os = "tvos")]
use super::Format;
use super::apple_now::Card;
use super::{Has, Heard, Inbox, Now, System};

#[derive(Default)]
pub struct Phone {
    card: Card,
    said: Option<Now>,
    /// The kind of sound the session is set to, while it is.
    sounding: Option<Kind>,
    observes: bool,
    awake: bool,
    /// The app's view: what turns, and under which the small window's picture lies.
    view: Option<std::ptr::NonNull<std::ffi::c_void>>,
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    pip: Option<super::pip::Pip>,
    #[cfg(target_os = "ios")]
    airing: Option<super::airplay::Airing>,
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    sideways: bool,
    #[cfg(target_os = "tvos")]
    pictures: Option<std::path::PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Film,
    /// Speech: it pauses for what another app says, where music gets quieter.
    Speech,
    Plain,
}

/// Watches for one of the system's notifications, for as long as the app runs.
fn observe(name: &str, heard: impl Fn(&AnyObject) + 'static) {
    let Some(centre) = AnyClass::get(c"NSNotificationCenter") else { return };
    let heard = RcBlock::new(move |note: std::ptr::NonNull<AnyObject>| {
        // SAFETY: the notification the system gives, alive for the call.
        let info: Option<Retained<AnyObject>> = unsafe { msg_send![note.as_ref(), userInfo] };
        if let Some(info) = info {
            heard(&info);
        }
    });
    let name = NSString::from_str(name);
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

/// A number a notification carries.
fn said(info: &AnyObject, key: &str) -> Option<usize> {
    let key = NSString::from_str(key);
    // SAFETY: a dictionary's own method, whose values under these keys are numbers.
    unsafe {
        let number: Option<Retained<AnyObject>> = msg_send![info, objectForKey: &*key];
        number.map(|number| msg_send![&*number, unsignedIntegerValue])
    }
}

/// Says when a call or an alarm takes the sound and gives it back, and when headphones are pulled out.
fn hear_session() {
    observe("AVAudioSessionInterruptionNotification", |info| match said(info, "AVAudioSessionInterruptionTypeKey") {
        // 1 is began, 0 ended. It goes on only where the system says it may: option 1.
        Some(1) => Inbox::shared().put(Heard::Interrupted(true)),
        Some(0) if said(info, "AVAudioSessionInterruptionOptionKey").is_some_and(|options| options & 1 != 0) => {
            Inbox::shared().put(Heard::Interrupted(false));
        }
        _ => {}
    });
    // 2: the device that was heard through is gone. What played there doesn't go on out loud.
    observe("AVAudioSessionRouteChangeNotification", |info| {
        if said(info, "AVAudioSessionRouteChangeReasonKey") == Some(2) {
            Inbox::shared().put(Heard::Pause);
        }
    });
}

/// Sound that goes on with the app out of sight and the ringer off, as a player's does.
fn sound(kind: Option<Kind>) {
    use objc2_avf_audio::{
        AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayback, AVAudioSessionModeDefault,
        AVAudioSessionModeMoviePlayback, AVAudioSessionModeSpokenAudio,
    };
    // SAFETY: the app's one audio session, on the main thread, with the system's own names.
    let result = unsafe {
        let session = AVAudioSession::sharedInstance();
        if let Some(kind) = kind {
            let mode = match kind {
                Kind::Film => AVAudioSessionModeMoviePlayback,
                Kind::Speech => AVAudioSessionModeSpokenAudio,
                Kind::Plain => AVAudioSessionModeDefault,
            };
            if let (Some(category), Some(mode)) = (AVAudioSessionCategoryPlayback, mode)
                && let Err(error) =
                    session.setCategory_mode_options_error(category, mode, AVAudioSessionCategoryOptions::empty())
            {
                log::info!("The sound's kind wasn't taken: {error}");
            }
        }
        session.setActive_error(kind.is_some())
    };
    if let Err(error) = result {
        log::info!("The sound session: {error}");
    }
}

/// The task the system gave for finishing something once the app is left; 0 is none.
static TASK: AtomicUsize = AtomicUsize::new(0);

fn end_task() {
    let task = TASK.swap(0, Ordering::Relaxed);
    if task != 0
        && let Some(main) = MainThreadMarker::new()
    {
        let app = UIApplication::sharedApplication(main);
        // SAFETY: the application's own method, with what its begin gave.
        let () = unsafe { msg_send![&*app, endBackgroundTask: task] };
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
mod turn {
    //! Holding the screen on its side. The view controller is winit's, which answers what it supports from a setting
    //! only its own window reaches; its answer is put in front of with one of this module's.

    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{msg_send, sel};

    /// `UIInterfaceOrientationMask`: portrait, and either landscape.
    const PORTRAIT: usize = 1 << 1;
    const LANDSCAPE: usize = 1 << 3 | 1 << 4;

    /// What is supported while held; 0 leaves it to the window.
    static HELD: AtomicUsize = AtomicUsize::new(0);
    static BEFORE: OnceLock<Imp> = OnceLock::new();

    type Supported = unsafe extern "C-unwind" fn(&AnyObject, Sel) -> usize;

    unsafe extern "C-unwind" fn supported(this: &AnyObject, command: Sel) -> usize {
        match (HELD.load(Ordering::Relaxed), BEFORE.get()) {
            // SAFETY: the method this stands in front of, which has these arguments.
            (0, Some(&before)) => unsafe { std::mem::transmute::<Imp, Supported>(before)(this, command) },
            (0, None) => PORTRAIT | LANDSCAPE,
            (held, _) => held,
        }
    }

    /// `true` for a phone, the one device that turns for a film.
    pub fn phone() -> bool {
        let Some(device) = AnyClass::get(c"UIDevice") else { return false };
        // SAFETY: UIKit's own class method and property; 0 is a phone.
        unsafe {
            let device: Retained<AnyObject> = msg_send![device, currentDevice];
            let idiom: isize = msg_send![&*device, userInterfaceIdiom];
            idiom == 0
        }
    }

    fn put_in_front() {
        if BEFORE.get().is_some() {
            return;
        }
        let Some(class) = AnyClass::get(c"WinitUIViewController") else { return };
        // SAFETY: the same selector with the same kinds: no arguments, an unsigned word back.
        let before = unsafe {
            objc2::ffi::class_replaceMethod(
                std::ptr::from_ref(class).cast_mut(),
                sel!(supportedInterfaceOrientations),
                std::mem::transmute::<Supported, Imp>(supported),
                c"Q@:".as_ptr(),
            )
        };
        if let Some(before) = before {
            let _ = BEFORE.set(before);
        }
    }

    /// Turns the window of `view` on its side and holds it there, or lets it go and back upright.
    pub fn hold(view: &AnyObject, on: bool) {
        put_in_front();
        HELD.store(if on { LANDSCAPE } else { 0 }, Ordering::Relaxed);
        let Some(preferences) = AnyClass::get(c"UIWindowSceneGeometryPreferencesIOS") else { return };
        // SAFETY: each is UIKit's own property or method of iOS 16, which the app asks at least.
        unsafe {
            let window: Option<Retained<AnyObject>> = msg_send![view, window];
            let Some(window) = window else { return };
            let root: Option<Retained<AnyObject>> = msg_send![&*window, rootViewController];
            if let Some(root) = root {
                let () = msg_send![&*root, setNeedsUpdateOfSupportedInterfaceOrientations];
            }
            let scene: Option<Retained<AnyObject>> = msg_send![&*window, windowScene];
            let Some(scene) = scene else { return };
            let wanted: Allocated<AnyObject> = msg_send![preferences, alloc];
            let mask = if on { LANDSCAPE } else { PORTRAIT };
            let wanted: Option<Retained<AnyObject>> = msg_send![wanted, initWithInterfaceOrientations: mask];
            let Some(wanted) = wanted else { return };
            let () = msg_send![
                &*scene,
                requestGeometryUpdateWithPreferences: &*wanted,
                errorHandler: None::<&block2::DynBlock<dyn Fn(std::ptr::NonNull<AnyObject>)>>
            ];
        }
    }
}

impl System for Phone {
    fn has(&self) -> Has {
        #[cfg(any(target_os = "ios", target_os = "visionos"))]
        let (small, turns) = (super::pip::supported(), turn::phone());
        #[cfg(not(any(target_os = "ios", target_os = "visionos")))]
        let (small, turns) = (false, false);
        Has {
            hides: true,
            small,
            pip_button: small,
            airplay: cfg!(target_os = "ios"),
            turns,
            shelf: cfg!(target_os = "tvos"),
            session: true,
            ..Has::default()
        }
    }

    #[cfg(target_os = "tvos")]
    fn shelf_pictures(&mut self, folder: &std::path::Path) {
        self.pictures = Some(folder.to_path_buf());
    }

    #[cfg(target_os = "tvos")]
    fn shelf(&mut self, rows: &[super::Shelf]) {
        super::apple_shelf::put(self.pictures.as_deref(), rows);
    }

    fn attach(&mut self, window: RawWindowHandle) {
        if let RawWindowHandle::UiKit(handle) = window {
            self.view = Some(handle.ui_view);
        }
        if !std::mem::replace(&mut self.observes, true) {
            hear_session();
        }
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn sideways(&mut self, on: bool) {
        if self.sideways == on {
            return;
        }
        // SAFETY: the window's view, which lives as long as the window does, on the main thread.
        let view = self.view.and_then(|view| unsafe { view.cast::<AnyObject>().as_ptr().as_ref() });
        if let Some(view) = view {
            self.sideways = on;
            turn::hold(view, on);
        }
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn small_when_left(&mut self, shape: Option<(u32, u32)>) {
        match (shape, &self.pip) {
            (Some(_), None) => {
                self.new_pip();
            }
            // One that shows now, or is on its way, stays until it is closed.
            (None, Some(_)) if !super::pip::Pip::active() && !super::pip::Pip::wanted() => self.pip = None,
            _ => {}
        }
    }

    #[cfg(target_os = "ios")]
    fn air(&mut self, url: &str, at: f64, muted: bool) -> bool {
        self.airing = super::airplay::Airing::start(url, at, muted);
        self.airing.is_some()
    }

    #[cfg(target_os = "ios")]
    fn aired(&mut self) -> Option<f64> {
        let at = self.airing.as_ref()?.closed_at()?;
        self.airing = None;
        Some(at)
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn start_small(&mut self) -> bool {
        if self.pip.is_none() {
            self.new_pip();
        }
        let Some(pip) = &mut self.pip else { return false };
        pip.ask();
        true
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn goes_small(&self) -> bool {
        self.pip.is_some()
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn wants_pictures(&self) -> bool {
        self.pip.is_some()
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn picture(&mut self, picture: &witty_paint::Video<'_>) {
        if let Some(pip) = &mut self.pip {
            pip.show(picture);
        }
    }

    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn picture_words(&mut self, words: &[String]) {
        if let Some(pip) = &mut self.pip {
            pip.words(words);
        }
    }

    #[cfg(target_os = "tvos")]
    fn match_display(&mut self, format: Option<Format>) -> bool {
        super::display::match_to(format)
    }

    #[cfg(target_os = "tvos")]
    fn screen_rate(&self) -> Option<f64> {
        // SAFETY: the window's view, which lives as long as the window does, and its screen's own property.
        unsafe {
            let view = self.view?.cast::<AnyObject>().as_ptr().as_ref()?;
            let window: Option<Retained<AnyObject>> = msg_send![view, window];
            let screen: Option<Retained<AnyObject>> = msg_send![&*window?, screen];
            let rate: isize = msg_send![&*screen?, maximumFramesPerSecond];
            (rate > 0).then_some(rate as f64)
        }
    }

    fn now(&mut self, now: Option<&Now>) {
        if let Some(now) = now {
            let kind = if now.spoken {
                Kind::Speech
            } else if now.film {
                Kind::Film
            } else {
                Kind::Plain
            };
            // Set again when it goes on: a call or another app may have taken the session.
            let goes_on = now.playing && !self.said.as_ref().is_some_and(|said| said.playing);
            if self.sounding != Some(kind) || goes_on {
                sound(Some(kind));
                self.sounding = Some(kind);
            }
        } else {
            #[cfg(any(target_os = "ios", target_os = "visionos"))]
            if !super::pip::Pip::active() {
                self.pip = None;
            }
        }
        #[cfg(any(target_os = "ios", target_os = "visionos"))]
        if let (Some(pip), Some(now)) = (&self.pip, now) {
            tell_pip(pip, now);
        }
        // Nothing was said, nothing is taken back.
        if now.is_some() || self.said.is_some() {
            self.card.say(now);
        }
        if now.is_none() && self.sounding.take().is_some() {
            sound(None);
        }
        self.said = now.cloned();
    }

    fn holds(&mut self, on: bool) {
        end_task();
        let Some(main) = MainThreadMarker::new().filter(|_| on) else { return };
        let app = UIApplication::sharedApplication(main);
        // The system calls this when the time is up, and ends the app if the task isn't given back then.
        let over = RcBlock::new(end_task);
        let name = NSString::from_str("Fetching");
        // SAFETY: the application's own method, with a name and a block it keeps.
        let task: usize = unsafe { msg_send![&*app, beginBackgroundTaskWithName: &*name, expirationHandler: &*over] };
        TASK.store(task, Ordering::Relaxed);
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

#[cfg(any(target_os = "ios", target_os = "visionos"))]
fn tell_pip(pip: &super::pip::Pip, now: &Now) {
    pip.playing(now.playing);
    let rate = if now.playing { now.speed.max(0.0) } else { 0.0 };
    pip.clock(now.position, rate, now.duration.filter(|_| !now.live));
}

#[cfg(any(target_os = "ios", target_os = "visionos"))]
impl Phone {
    fn new_pip(&mut self) {
        self.pip = self.view.and_then(|view| super::pip::Pip::new(view.as_ptr()));
        if let (Some(pip), Some(now)) = (&self.pip, &self.said) {
            tell_pip(pip, now);
        }
    }
}
