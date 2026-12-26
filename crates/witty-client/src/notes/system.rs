//! The system's own notifications. Nothing is shown while tests run.

/// Whether this system has any. A television shows none.
pub const THERE: bool = cfg!(not(any(target_os = "tvos", vega)));

/// Asks for the system's leave, where one is needed. The person answers the system, not the app.
pub fn ask() {
    if !cfg!(test) {
        imp::ask();
    }
}

/// Asks the system anew whether notices are allowed: a person may have changed that in its settings meanwhile.
pub fn look_again() {
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "visionos"))]
    if !cfg!(test) {
        imp::look_again();
    }
}

/// Has the system wake the app now and then to look for news. To be called before the app has finished starting.
#[cfg(any(target_os = "ios", target_os = "visionos"))]
pub fn look_while_asleep(folder: std::path::PathBuf) {
    if !cfg!(test) {
        imp::background::register(folder);
    }
}

/// Hears which are pressed, from when the app starts.
pub fn listen() {
    #[cfg(any(target_os = "macos", any(target_os = "ios", target_os = "visionos")))]
    if !cfg!(test) {
        imp::listen();
    }
}

/// Shows one. Pressing it brings the app to the front, at `route` when it is one the app follows. It never waits.
pub fn show(title: &str, body: &str, route: Option<&str>) {
    if !cfg!(test) {
        imp::show(title, body, &link(route.unwrap_or_default()));
    }
}

/// What can be done from a notice without opening the app first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    Play,
    Later,
    Accept,
    Dismiss,
    /// Sends `answer` to the server. Only in the app's own card: the system's buttons open the app instead.
    Answer,
}

/// One button of a notice, with the server's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub action: Action,
    pub label: String,
    /// What `Play` starts.
    pub item: Option<String>,
    /// What `Answer` sends.
    pub answer: Option<String>,
}

/// One notice, the same on every device. A device's part shows as much of it as its system has room for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    /// The server's id: the same on every device, so it can be taken away again ([`withdraw`]).
    pub id: i64,
    /// The kind (`episodes`, `recordings`…): a channel or category where the system lets a person switch them off.
    pub category: String,
    pub title: String,
    pub body: String,
    /// The server's page it opens. Never another place's address.
    pub route: Option<String>,
    /// Up to three, the main one first.
    pub actions: Vec<Button>,
    /// A picture already on this device.
    pub picture: Option<std::path::PathBuf>,
    /// May be shown over a film (TV and VR cards).
    pub urgent: bool,
    /// What a locked screen shows instead. `None`: everything may be shown. Empty: nothing.
    pub lock_title: Option<String>,
    /// With the system's sound, where nothing plays.
    pub sound: bool,
    /// How many things it stands for.
    pub count: u32,
    /// Take it away then (RFC 3339).
    pub expires: Option<String>,
    /// The saved server's id and the account's: a press opens the page there. Empty when not known.
    pub server: String,
    pub profile: String,
}

impl Notice {
    /// The page it opens, saying whose it is.
    fn whose_route(&self) -> String {
        let route = self.route.as_deref().unwrap_or("/notifications");
        let plain = |id: &str| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        let mut out = route.to_owned();
        for (name, id) in [("server", &self.server), ("profile", &self.profile)] {
            if plain(id) {
                out.push(if out.contains('?') { '&' } else { '?' });
                out.push_str(&format!("{name}={id}"));
            }
        }
        out
    }
}

/// The person swiped one away: it is read on the server, at the next connection where there is none now. A device's
/// part may call this from any thread.
pub fn dismissed(id: i64) {
    if !cfg!(test) {
        super::outbox::did(id, super::outbox::Did::Dismiss);
    }
}

/// What the system has this app's notices as: `notAsked`, `allowed` or `denied`; `None` where it doesn't say.
pub fn permission() -> Option<&'static str> {
    if cfg!(test) { None } else { imp::permission() }
}

/// What a person did with a notice, in the system's own list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acted {
    Open,
    Play,
    Accept,
    Later,
    Dismiss,
}

/// A device's part says so, from any thread. The server hears of it now or at the next connection.
pub fn acted(id: i64, what: Acted, link: String) {
    if cfg!(test) {
        return;
    }
    match what {
        Acted::Open | Acted::Play | Acted::Accept => {
            super::outbox::did(id, super::outbox::Did::Read);
            pressed(link);
        }
        Acted::Later => super::outbox::did(id, super::outbox::Did::Later),
        Acted::Dismiss => dismissed(id),
    }
}

/// Shows one. No sound, and nothing takes the focus.
pub fn post(notice: &Notice) {
    if !cfg!(test) {
        imp::post(notice, &link(&notice.whose_route()));
    }
}

/// Takes one away: it was read, opened or dismissed on another device.
pub fn withdraw(id: i64) {
    if !cfg!(test) {
        imp::withdraw(id);
    }
}

/// How many are unread, on the app's icon.
pub fn badge(unread: i64) {
    if !cfg!(test) {
        imp::badge(unread.max(0));
    }
}

/// What a system without its own part does: the plain notice, nothing to take back and no count. A device's part
/// replaces the `use` of this in its `imp` with its own three functions.
mod plain {
    pub fn post(notice: &super::Notice, link: &str) {
        // These systems may show it on a locked screen and can't say so, so the locked screen's words are kept to.
        let title = match notice.lock_title.as_deref() {
            None => notice.title.as_str(),
            Some("") => "Something new",
            Some(words) => words,
        };
        let body = if notice.lock_title.is_some() { "" } else { notice.body.as_str() };
        super::imp::show(title, body, link);
    }

    pub fn withdraw(_id: i64) {}

    pub fn badge(_unread: i64) {}

    pub fn permission() -> Option<&'static str> {
        None
    }
}

/// A route as a link the app may be opened with: it is looked at as any other link is, and no more is done with it.
fn link(route: &str) -> String {
    if route.is_empty() {
        return String::new();
    }
    let route: String = route.bytes().map(|byte| format!("%{byte:02X}")).collect();
    format!("{}://route/{route}", crate::system::links::SCHEME)
}

/// One was pressed.
#[cfg_attr(any(target_os = "android", vega), allow(dead_code, reason = "Android opens the app with the link; Vega has none"))]
fn pressed(link: String) {
    use crate::system::{Heard, Inbox};
    Inbox::shared().put(Heard::Front);
    if !link.is_empty() {
        Inbox::shared().put(Heard::Open(link));
    }
}

#[cfg(test)]
mod tests {
    use crate::system::links::{Link, read};

    #[test]
    fn a_notification_opens_its_page_and_never_another_address() {
        assert_eq!(read(&super::link("/item/12")), Some(Link::Route("/item/12".into())));
        assert_eq!(read(&super::link("//elsewhere.example/x")), None);
        assert_eq!(read(&super::link("https://elsewhere.example")), None);
    }
}

#[cfg(windows)]
mod imp {
    pub use super::plain::{badge, permission, post, withdraw};

    use tauri_winrt_notification::Toast;

    pub fn ask() {}

    pub fn show(title: &str, body: &str, link: &str) {
        let link = link.to_owned();
        // A program without an installer has no name of its own here; the system's own is what it takes instead.
        let toast = Toast::new(Toast::POWERSHELL_APP_ID).title(title).text1(body).sound(None).on_activated(move |_| {
            super::pressed(link.clone());
            Ok(())
        });
        if let Err(error) = toast.show() {
            log::warn!("A notification couldn't be shown: {error}");
        }
    }
}

#[cfg(all(any(target_os = "linux", target_os = "freebsd"), not(vega)))]
mod imp {
    pub use super::plain::{badge, permission, post, withdraw};

    pub fn ask() {}

    pub fn show(title: &str, body: &str, link: &str) {
        let (title, body, link) = (title.to_owned(), body.to_owned(), link.to_owned());
        // The desktop's service may take its time to answer, or not be there. The thread sleeps until the notification
        // is pressed or gone.
        let show = move || {
            let mut note = notify_rust::Notification::new();
            note.appname("WittyMediaClient")
                .icon("com.wittywilla.wittymediaclient")
                .hint(notify_rust::Hint::DesktopEntry("com.wittywilla.wittymediaclient".into()))
                .summary(&title).body(&escaped(&body)).action("default", "Open");
            match note.show() {
                Ok(shown) => shown.wait_for_action(|action| {
                    if action == "default" {
                        super::pressed(link);
                    }
                }),
                Err(error) => log::warn!("A notification couldn't be shown: {error}"),
            }
        };
        if let Err(error) = std::thread::Builder::new().name("witty-note".into()).spawn(show) {
            log::warn!("A notification couldn't be shown: {error}");
        }
    }

    /// Desktops read the body as markup: a title of the server's is words, whatever is in it.
    fn escaped(body: &str) -> String {
        body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }
}

#[cfg(any(target_os = "macos", any(target_os = "ios", target_os = "visionos")))]
mod imp {
    use std::cell::RefCell;
    use std::path::Path;
    use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, ProtocolObject};
    use dispatch2::DispatchQueue;
    use objc2::{AnyThread, MainThreadMarker, define_class, msg_send, sel};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSMutableDictionary, NSObject, NSObjectProtocol, NSSet, NSString, NSURL};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
        UNNotificationAction, UNNotificationActionOptions, UNNotificationAttachment, UNNotificationCategory,
        UNNotificationCategoryOptions, UNNotificationPresentationOptions, UNNotificationRequest,
        UNNotificationResponse, UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    use super::{Action, Button};

    /// What a notice with a number of the server's is called, before the number.
    const NAME: &str = "witty.note.";

    /// What the system was last heard to say of the leave: 0 not heard, 1 not asked, 2 allowed, 3 denied.
    static LEAVE: AtomicU8 = AtomicU8::new(0);

    /// How many notices are on their way to the system.
    static PENDING: AtomicUsize = AtomicUsize::new(0);

    thread_local! {
        /// The buttons this run registered, on the main thread: setting the system's categories replaces them all.
        static OURS: RefCell<Vec<Retained<UNNotificationCategory>>> = const { RefCell::new(Vec::new()) };
    }

    /// Runs on the main thread, where the system is talked to: at once when this is it.
    fn on_main(work: impl FnOnce() + Send + 'static) {
        if MainThreadMarker::new().is_some() {
            work();
        } else {
            DispatchQueue::main().exec_async(work);
        }
    }

    /// Categories on their way to the main thread.
    struct Carried(Vec<Retained<UNNotificationCategory>>);
    // SAFETY: a category can't be changed once made, and only the main thread uses these after.
    unsafe impl Send for Carried {}

    pub fn permission() -> Option<&'static str> {
        match LEAVE.load(Ordering::Relaxed) {
            1 => Some("notAsked"),
            2 => Some("allowed"),
            3 => Some("denied"),
            _ => None,
        }
    }

    fn word(action: Action) -> &'static str {
        match action {
            Action::Open => "open",
            Action::Play => "play",
            Action::Later => "later",
            Action::Accept => "accept",
            Action::Dismiss => "dismiss",
            Action::Answer => "answer",
        }
    }

    /// A category's name: its kind, and its buttons with their words. The system keeps categories between runs, so
    /// notices left from an earlier run keep their buttons.
    fn category_name(kind: &str, buttons: &[Button]) -> String {
        let mut name = format!("witty.{kind}");
        for button in buttons {
            name.push_str(&format!(".{}={}", word(button.action), button.label));
        }
        name
    }

    fn category(name: &str, buttons: &[Button]) -> Retained<UNNotificationCategory> {
        let buttons: Vec<_> = buttons
            .iter()
            .map(|button| {
                let options = match button.action {
                    // Neither of these opens the app.
                    Action::Later => UNNotificationActionOptions::empty(),
                    Action::Dismiss => UNNotificationActionOptions::Destructive,
                    Action::Open | Action::Play | Action::Accept | Action::Answer => UNNotificationActionOptions::Foreground,
                };
                UNNotificationAction::actionWithIdentifier_title_options(
                    &NSString::from_str(word(button.action)),
                    &NSString::from_str(&button.label),
                    options,
                )
            })
            .collect();
        let none: Retained<NSArray<NSString>> = NSArray::new();
        UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
            &NSString::from_str(name),
            &NSArray::from_retained_slice(&buttons),
            &none,
            // A swipe that takes it away is heard, to take it away everywhere.
            UNNotificationCategoryOptions::CustomDismissAction,
        )
    }

    /// What the screen says of the leave is drawn again.
    fn told() {
        crate::system::Inbox::shared().put(crate::system::Heard::Notices);
    }

    pub fn look_again() {
        on_main(|| {
            if let Some(centre) = centre() {
                read_leave(&centre);
            }
        });
    }

    fn read_leave(centre: &UNUserNotificationCenter) {
        let answered = RcBlock::new(|settings: std::ptr::NonNull<UNNotificationSettings>| {
            // SAFETY: the system gives the settings for as long as the block runs.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let heard = match status {
                UNAuthorizationStatus::NotDetermined => 1,
                UNAuthorizationStatus::Denied => 3,
                _ => 2,
            };
            if LEAVE.swap(heard, Ordering::Relaxed) != heard {
                told();
            }
        });
        centre.getNotificationSettingsWithCompletionHandler(&answered);
    }

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "WittyNoteDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            // Without this the system shows none while the app is in front. One has a sound only where the app said
            // nothing plays.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn presents(
                &self,
                _: &UNUserNotificationCenter,
                _: &UNNotification,
                then: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                then.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn pressed(
                &self,
                _: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                then: &block2::DynBlock<dyn Fn()>,
            ) {
                let what = match &*response.actionIdentifier().to_string() {
                    "open" => super::Acted::Open,
                    "play" => super::Acted::Play,
                    "accept" => super::Acted::Accept,
                    // Neither of these opens the app.
                    "later" => super::Acted::Later,
                    "dismiss" | "com.apple.UNNotificationDismissActionIdentifier" => super::Acted::Dismiss,
                    _ => super::Acted::Open,
                };
                let note = response.notification();
                let name = note.request().identifier().to_string();
                let link = link_of(&note);
                match name.strip_prefix(NAME).and_then(|id| id.parse().ok()) {
                    Some(id) => super::acted(id, what, link),
                    // One shown by words alone, which the server knows nothing of by number.
                    None if what != super::Acted::Dismiss => super::pressed(link),
                    None => {}
                }
                then.call(());
            }
        }
    );

    /// The link a notice carries.
    fn link_of(note: &UNNotification) -> String {
        let info = note.request().content().userInfo();
        let key = NSString::from_str("link");
        // SAFETY: the dictionary this module filled: a string under "link", or nothing.
        let link: Option<Retained<NSString>> = unsafe { msg_send![&*info, objectForKey: &*key] };
        link.map(|link| link.to_string()).unwrap_or_default()
    }

    /// Hears what is pressed. The system keeps its listener weakly, so this one is kept for good. One that was pressed
    /// while the app wasn't running is told as soon as there is a listener, so it is called when the app starts.
    pub fn listen() {
        use std::sync::Once;
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let Some(centre) = centre() else { return };
            // SAFETY: NSObject's `init` takes nothing and gives the object back.
            let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
            centre.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            std::mem::forget(delegate);
            read_leave(&centre);
        });
    }

    /// The system's centre. A program that isn't in an app's bundle has none, and asking for it stops the program.
    fn centre() -> Option<Retained<UNUserNotificationCenter>> {
        NSBundle::mainBundle().bundleIdentifier()?;
        Some(UNUserNotificationCenter::currentNotificationCenter())
    }

    pub fn ask() {
        on_main(|| {
            let Some(centre) = centre() else { return };
            let answered = RcBlock::new(|given: Bool, _: *mut NSError| {
                LEAVE.store(if given.as_bool() { 2 } else { 3 }, Ordering::Relaxed);
                told();
                if !given.as_bool() {
                    log::info!("The system was told not to show this app's notifications.");
                }
            });
            centre.requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Badge | UNAuthorizationOptions::Sound,
                &answered,
            );
        });
    }

    /// Hands one to the system, which is then no longer on its way. Main thread.
    fn send(centre: &UNUserNotificationCenter, id: &str, content: &UNMutableNotificationContent, link: &str) {
        if !link.is_empty() {
            let info = NSMutableDictionary::<NSString, AnyObject>::new();
            let (key, value) = (NSString::from_str("link"), NSString::from_str(link));
            // SAFETY: a string under a string, which is what the property list asks for.
            let () = unsafe { msg_send![&*info, setObject: &*value, forKey: &*key] };
            // SAFETY: the dictionary holds only strings.
            let () = unsafe { msg_send![content, setUserInfo: &*info] };
        }
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(id), content, None);
        let taken = RcBlock::new(|error: *mut NSError| {
            if !error.is_null() {
                log::info!("The system didn't take a notification.");
            }
            PENDING.fetch_sub(1, Ordering::Relaxed);
        });
        centre.addNotificationRequest_withCompletionHandler(&request, Some(&taken));
    }

    /// Waits, off the main thread, until what was posted is with the system: the app may sleep right after.
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    fn settle() {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            // Behind everything this thread queued before.
            DispatchQueue::main().exec_sync(|| {});
            if PENDING.load(Ordering::Relaxed) == 0 || std::time::Instant::now() >= until {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Looking for news while the app sleeps (iPhone and iPad): the system wakes the app now and then, when it sees
    /// fit, and the app asks its server what is new. Until Apple's push is set up, this is how a closed app hears.
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    pub mod background {
        use std::path::PathBuf;
        use std::ptr::NonNull;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        use block2::RcBlock;
        use objc2::rc::Retained;
        use objc2::runtime::{AnyClass, AnyObject, Bool};
        use objc2::msg_send;
        use objc2_foundation::NSString;

        #[link(name = "BackgroundTasks", kind = "framework")]
        unsafe extern "C" {}

        /// Also in Info.plist, under BGTaskSchedulerPermittedIdentifiers.
        const TASK: &str = "com.wittywilla.wittymediaclient.news";
        /// The soonest the system is asked to wake the app again.
        const AGAIN_SECONDS: f64 = 15.0 * 60.0;

        fn scheduler() -> Option<Retained<AnyObject>> {
            let class = AnyClass::get(c"BGTaskScheduler")?;
            // SAFETY: the class's one shared object.
            unsafe { msg_send![class, sharedScheduler] }
        }

        /// Has to be called before the app has finished starting: the system takes no later registration.
        pub fn register(folder: PathBuf) {
            let Some(scheduler) = scheduler() else { return };
            let run = RcBlock::new(move |task: NonNull<AnyObject>| {
                // Asked for again first: a look that is cut off still leaves the next one coming.
                schedule();
                // SAFETY: the task the system gives, kept until it is told the work is done.
                let Some(task) = (unsafe { Retained::retain(task.as_ptr()) }) else { return };
                // Told once that it is done: when the look ends, or when the system says the time is up.
                let done = Arc::new(AtomicBool::new(false));
                let (ended, late) = (done.clone(), Task(task.clone()));
                let over = RcBlock::new(move || late.complete(&ended, false));
                // SAFETY: a BGTask's own property; it copies the block and lets it go when the task is done.
                let () = unsafe { msg_send![&*task, setExpirationHandler: &*over] };
                let task = Task(task);
                let folder = folder.clone();
                std::thread::spawn(move || {
                    let task = task;
                    crate::notes::check_in_background(&folder);
                    super::settle();
                    task.complete(&done, true);
                });
            });
            let name = NSString::from_str(TASK);
            // SAFETY: the registration's own signature: a name, no queue of our own, and the block the system keeps.
            let taken: Bool = unsafe {
                msg_send![
                    &*scheduler,
                    registerForTaskWithIdentifier: &*name,
                    usingQueue: std::ptr::null::<AnyObject>(),
                    launchHandler: &*run,
                ]
            };
            if taken.as_bool() {
                schedule();
            } else {
                log::info!("The system took no background task for notices.");
            }
        }

        struct Task(Retained<AnyObject>);
        // SAFETY: a BGTask is handed to one thread, which calls only its completion, as the system allows.
        unsafe impl Send for Task {}

        impl Task {
            fn complete(&self, done: &AtomicBool, well: bool) {
                if !done.swap(true, Ordering::Relaxed) {
                    // SAFETY: a BGTask's own method, which may be called from any thread.
                    let () = unsafe { msg_send![&*self.0, setTaskCompletedWithSuccess: Bool::new(well)] };
                }
            }
        }

        fn schedule() {
            let (Some(scheduler), Some(class), Some(date)) =
                (scheduler(), AnyClass::get(c"BGAppRefreshTaskRequest"), AnyClass::get(c"NSDate"))
            else {
                return;
            };
            // SAFETY: the request's initialiser and properties, and the scheduler's submission.
            unsafe {
                let request: objc2::rc::Allocated<AnyObject> = msg_send![class, alloc];
                let request: Retained<AnyObject> =
                    msg_send![request, initWithIdentifier: &*NSString::from_str(TASK)];
                let soonest: Retained<AnyObject> = msg_send![date, dateWithTimeIntervalSinceNow: AGAIN_SECONDS];
                let () = msg_send![&*request, setEarliestBeginDate: &*soonest];
                let _: Bool = msg_send![
                    &*scheduler,
                    submitTaskRequest: &*request,
                    error: std::ptr::null_mut::<*mut AnyObject>(),
                ];
            }
        }
    }

    pub fn show(title: &str, body: &str, link: &str) {
        let (title, body, link) = (title.to_owned(), body.to_owned(), link.to_owned());
        PENDING.fetch_add(1, Ordering::Relaxed);
        on_main(move || {
            let Some(centre) = centre() else {
                PENDING.fetch_sub(1, Ordering::Relaxed);
                return;
            };
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&title));
            content.setBody(&NSString::from_str(&body));
            // The same words again take the place of the earlier ones.
            send(&centre, &format!("{title}\n{body}\n{link}"), &content, &link);
        });
    }

    fn name(id: i64) -> String {
        format!("{NAME}{id}")
    }

    /// The picture as the system takes one: a copy of its own (it moves the file away), with an ending it knows.
    fn attachment(picture: &Path, id: i64) -> Option<Retained<UNNotificationAttachment>> {
        let start = std::fs::read(picture).ok()?;
        let ending = match start.get(..4)? {
            [0xFF, 0xD8, ..] => "jpg",
            [0x89, b'P', b'N', b'G'] => "png",
            [b'G', b'I', b'F', b'8'] => "gif",
            _ => return None,
        };
        let copy = std::env::temp_dir().join(format!("note-{id}.{ending}"));
        std::fs::write(&copy, &start).ok()?;
        let url = NSURL::fileURLWithPath(&NSString::from_str(copy.to_str()?));
        // SAFETY: a file address and no options.
        unsafe {
            UNNotificationAttachment::attachmentWithIdentifier_URL_options_error(
                &NSString::from_str("picture"),
                &url,
                None,
            )
        }
        .map_err(|error| log::info!("A notification's picture wasn't taken: {error}"))
        .ok()
    }

    pub fn post(notice: &super::Notice, link: &str) {
        let (notice, link) = (notice.clone(), link.to_owned());
        PENDING.fetch_add(1, Ordering::Relaxed);
        on_main(move || {
            let Some(centre) = centre() else {
                PENDING.fetch_sub(1, Ordering::Relaxed);
                return;
            };
            let kind = category_name(&notice.category, &notice.actions);
            let ours = category(&kind, &notice.actions);
            OURS.with_borrow_mut(|all| {
                all.retain(|one| one.identifier().to_string() != kind);
                all.push(ours);
            });
            // The buttons are registered before the notice is sent: the system's set is asked for, those of earlier
            // runs are kept, and this run's added. The answer comes on a thread of the system's.
            let add = RcBlock::new(move |known: std::ptr::NonNull<NSSet<UNNotificationCategory>>| {
                // SAFETY: the system gives the set for as long as the block runs.
                let known = Carried(unsafe { known.as_ref() }.iter().collect());
                let (notice, link) = (notice.clone(), link.clone());
                DispatchQueue::main().exec_async(move || deliver(known, &notice, &link));
            });
            centre.getNotificationCategoriesWithCompletionHandler(&add);
        });
    }

    /// Main thread.
    fn deliver(known: Carried, notice: &super::Notice, link: &str) {
        let Some(centre) = centre() else {
            PENDING.fetch_sub(1, Ordering::Relaxed);
            return;
        };
        let mut all = OURS.with_borrow(Clone::clone);
        for one in known.0 {
            let name = one.identifier().to_string();
            if !all.iter().any(|ours| ours.identifier().to_string() == name) {
                all.push(one);
            }
        }
        centre.setNotificationCategories(&NSSet::from_retained_slice(&all));
        let content = UNMutableNotificationContent::new();
        // The system can't say one thing on a locked screen and another off it, so the locked screen's words are kept
        // to.
        let hidden = notice.lock_title.is_some();
        let title = match notice.lock_title.as_deref() {
            None => notice.title.as_str(),
            Some("") => "Something new",
            Some(words) => words,
        };
        content.setTitle(&NSString::from_str(title));
        if !hidden {
            content.setBody(&NSString::from_str(&notice.body));
        }
        if notice.sound {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        }
        content.setThreadIdentifier(&NSString::from_str(&notice.category));
        if !hidden && let Some(picture) = notice.picture.as_deref().and_then(|picture| attachment(picture, notice.id)) {
            content.setAttachments(&NSArray::from_retained_slice(&[picture]));
        }
        let kind = category_name(&notice.category, &notice.actions);
        content.setCategoryIdentifier(&NSString::from_str(&kind));
        send(&centre, &name(notice.id), &content, link);
    }

    pub fn withdraw(id: i64) {
        on_main(move || {
            let Some(centre) = centre() else { return };
            let ids = NSArray::from_retained_slice(&[NSString::from_str(&name(id))]);
            centre.removeDeliveredNotificationsWithIdentifiers(&ids);
            centre.removePendingNotificationRequestsWithIdentifiers(&ids);
        });
    }

    pub fn badge(unread: i64) {
        on_main(move || {
            let Some(centre) = centre() else { return };
            // Not on macOS before 13.
            // SAFETY: NSObject's own question.
            let can: Bool =
                unsafe { msg_send![&*centre, respondsToSelector: sel!(setBadgeCount:withCompletionHandler:)] };
            if can.as_bool() {
                centre.setBadgeCount_withCompletionHandler(unread as isize, None);
            }
        });
    }
}

#[cfg(target_os = "android")]
mod imp {
    pub use super::plain::permission;

    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};

    use super::{Action, Notice};
    use crate::system::android::with_class;

    const CLASS: &str = "com.wittywilla.wittymediaclient.next.Notices";

    pub fn ask() {
        witty_webview::android::ask_to_notify();
    }

    pub fn show(title: &str, body: &str, link: &str) {
        witty_webview::android::notify(title, body, link);
    }

    pub fn post(notice: &Notice, link: &str) {
        let mut actions = 0;
        for action in &notice.actions {
            actions |= match action.action {
                Action::Play => 1,
                Action::Later => 2,
                Action::Accept => 4,
                // Pressing the notice opens it, and a swipe dismisses it.
                Action::Open | Action::Dismiss | Action::Answer => 0,
            };
        }
        // Play goes straight to playing when the notice is about a title.
        let play = notice
            .actions
            .iter()
            .find_map(|one| one.item.as_deref().filter(|_| one.action == Action::Play))
            .map(|item| format!("{}://play/{item}", crate::system::links::SCHEME))
            .unwrap_or_default();
        let picture = notice.picture.as_ref().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
        let expires = notice.expires.as_deref().unwrap_or_default();
        with_class(CLASS, |env, activity, class| {
            let expires = env.new_string(expires)?;
            // No words at all is null to Java: a locked screen may show everything.
            let lock = match notice.lock_title.as_deref() {
                Some(words) => JObject::from(env.new_string(words)?),
                None => JObject::null(),
            };
            let category = env.new_string(&notice.category)?;
            let title = env.new_string(&notice.title)?;
            let body = env.new_string(&notice.body)?;
            let link = env.new_string(link)?;
            let play = env.new_string(&play)?;
            let picture = env.new_string(&picture)?;
            env.call_static_method(
                class,
                jni_str!("post"),
                jni_sig!("(Landroid/content/Context;JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;ZLjava/lang/String;ILjava/lang/String;)V"),
                &[
                    JValue::Object(activity),
                    JValue::Long(notice.id),
                    JValue::Object(&category),
                    JValue::Object(&title),
                    JValue::Object(&body),
                    JValue::Object(&link),
                    JValue::Object(&play),
                    JValue::Int(actions),
                    JValue::Object(&picture),
                    JValue::Bool(notice.sound),
                    JValue::Object(&lock),
                    JValue::Int(i32::try_from(notice.count).unwrap_or(i32::MAX)),
                    JValue::Object(&expires),
                ],
            )
            .map(drop)
        });
    }

    pub fn withdraw(id: i64) {
        number("withdraw", id);
    }

    pub fn badge(unread: i64) {
        number("badge", unread);
    }

    fn number(method: &str, value: i64) {
        with_class(CLASS, |env, activity, class| {
            let args = [JValue::Object(activity), JValue::Long(value)];
            let sig = jni_sig!("(Landroid/content/Context;J)V");
            let method = if method == "badge" { jni_str!("badge") } else { jni_str!("withdraw") };
            env.call_static_method(class, method, sig, &args).map(drop)
        });
    }
}

#[cfg(any(
    vega,
    not(any(
        windows,
        target_os = "linux",
        target_os = "freebsd",
        target_os = "macos",
        any(target_os = "ios", target_os = "visionos"),
        target_os = "android"
    ))
))]
mod imp {
    pub use super::plain::{badge, permission, post, withdraw};

    pub fn ask() {}
    pub fn show(_: &str, _: &str, _: &str) {}
}
