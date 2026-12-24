//! The system's own notifications. Nothing is shown while tests run.

/// Whether this system has any. A television shows none.
pub const THERE: bool = cfg!(not(target_os = "tvos"));

/// Asks for the system's leave, where one is needed. The person answers the system, not the app.
pub fn ask() {
    if !cfg!(test) {
        imp::ask();
    }
}

/// Has the system wake the app now and then to look for news. To be called before the app has finished starting.
#[cfg(target_os = "ios")]
pub fn look_while_asleep(folder: std::path::PathBuf) {
    if !cfg!(test) {
        imp::background::register(folder);
    }
}

/// Hears which are pressed, from when the app starts.
pub fn listen() {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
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
    Play,
    Later,
    Accept,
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
    pub actions: Vec<Action>,
    /// A picture already on this device.
    pub picture: Option<std::path::PathBuf>,
    /// May be shown over a film (TV and VR cards).
    pub urgent: bool,
    /// A locked screen shows no title.
    pub private: bool,
}

/// Shows one. No sound, and nothing takes the focus.
pub fn post(notice: &Notice) {
    if !cfg!(test) {
        imp::post(notice, &link(notice.route.as_deref().unwrap_or_default()));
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
        let title = if notice.private { "Something new" } else { notice.title.as_str() };
        let body = if notice.private { "" } else { notice.body.as_str() };
        super::imp::show(title, body, link);
    }

    pub fn withdraw(_id: i64) {}

    pub fn badge(_unread: i64) {}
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
#[cfg_attr(target_os = "android", allow(dead_code, reason = "there the system opens the app with the link"))]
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
    pub use super::plain::{badge, post, withdraw};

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

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod imp {
    pub use super::plain::{badge, post, withdraw};

    pub fn ask() {}

    pub fn show(title: &str, body: &str, link: &str) {
        let (title, body, link) = (title.to_owned(), body.to_owned(), link.to_owned());
        // The desktop's service may take its time to answer, or not be there. The thread sleeps until the notification
        // is pressed or gone.
        let show = move || {
            let mut note = notify_rust::Notification::new();
            note.appname("WittyMediaClient").summary(&title).body(&escaped(&body)).action("default", "Open");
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

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod imp {
    use std::path::Path;
    use std::sync::atomic::{AtomicU8, Ordering};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, ProtocolObject};
    use objc2::{AnyThread, define_class, msg_send, sel};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSMutableDictionary, NSObject, NSObjectProtocol, NSSet, NSString, NSURL};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
        UNNotificationAction, UNNotificationActionOptions, UNNotificationAttachment, UNNotificationCategory,
        UNNotificationCategoryOptions, UNNotificationPresentationOptions, UNNotificationRequest,
        UNNotificationResponse, UNNotificationSettings, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    use super::Action;

    /// The kinds the server sends (shared/NOTIFICATIONS.md), each a group of its own in the system's list.
    const KINDS: [&str; 10] =
        ["titles", "episodes", "recordings", "downloads", "invites", "signins", "scans", "modules", "server", "messages"];
    /// The action sets a notice may come with: every one is a category of its own, registered at the start so that
    /// notices left from an earlier run keep their buttons.
    const SETS: [&[Action]; 6] = [
        &[],
        &[Action::Play],
        &[Action::Play, Action::Later],
        &[Action::Accept],
        &[Action::Accept, Action::Later],
        &[Action::Later],
    ];

    /// What a notice with a number of the server's is called, before the number.
    const NAME: &str = "witty.note.";

    /// What the system was last heard to say of the leave: 0 not heard, 1 not asked, 2 allowed, 3 denied.
    static LEAVE: AtomicU8 = AtomicU8::new(0);

    /// The leave, as the server is told of it. `None` until the system has answered.
    #[allow(dead_code, reason = "the settings' report to the server reads it")]
    pub fn permission() -> Option<&'static str> {
        match LEAVE.load(Ordering::Relaxed) {
            1 => Some("notAsked"),
            2 => Some("allowed"),
            3 => Some("denied"),
            _ => None,
        }
    }

    fn category(kind: &str, actions: &[Action]) -> String {
        let letters: String = actions
            .iter()
            .map(|action| match action {
                Action::Play => 'p',
                Action::Later => 'l',
                Action::Accept => 'a',
            })
            .collect();
        format!("witty.{kind}.{letters}")
    }

    /// The set of buttons a notice's actions are, in the registered order.
    fn set_of(actions: &[Action]) -> &'static [Action] {
        SETS.iter()
            .copied()
            .find(|set| set.len() == actions.len() && set.iter().all(|one| actions.contains(one)))
            .unwrap_or(&[])
    }

    fn register(centre: &UNUserNotificationCenter) {
        let button = |action: Action| {
            let (id, title, options) = match action {
                Action::Play => ("play", "Play", UNNotificationActionOptions::Foreground),
                Action::Accept => ("accept", "Accept", UNNotificationActionOptions::Foreground),
                Action::Later => ("later", "Later", UNNotificationActionOptions::empty()),
            };
            UNNotificationAction::actionWithIdentifier_title_options(
                &NSString::from_str(id),
                &NSString::from_str(title),
                options,
            )
        };
        let none: Retained<NSArray<NSString>> = NSArray::new();
        let mut all = Vec::new();
        for kind in KINDS {
            for set in SETS {
                let actions: Vec<_> = set.iter().map(|one| button(*one)).collect();
                all.push(UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                    &NSString::from_str(&category(kind, set)),
                    &NSArray::from_retained_slice(&actions),
                    &none,
                    // A swipe that takes it away is heard, to take it away everywhere.
                    UNNotificationCategoryOptions::CustomDismissAction,
                ));
            }
        }
        centre.setNotificationCategories(&NSSet::from_retained_slice(&all));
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
            LEAVE.store(heard, Ordering::Relaxed);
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
            // Without this the system shows none while the app is in front. No sound: something may be playing.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn presents(
                &self,
                _: &UNUserNotificationCenter,
                _: &UNNotification,
                then: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                then.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn pressed(
                &self,
                _: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                then: &block2::DynBlock<dyn Fn()>,
            ) {
                let what = match &*response.actionIdentifier().to_string() {
                    "play" => super::Acted::Play,
                    "accept" => super::Acted::Accept,
                    // Neither of these opens the app.
                    "later" => super::Acted::Later,
                    "com.apple.UNNotificationDismissActionIdentifier" => super::Acted::Dismiss,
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
            register(&centre);
            read_leave(&centre);
        });
    }

    /// The system's centre. A program that isn't in an app's bundle has none, and asking for it stops the program.
    fn centre() -> Option<Retained<UNUserNotificationCenter>> {
        NSBundle::mainBundle().bundleIdentifier()?;
        Some(UNUserNotificationCenter::currentNotificationCenter())
    }

    pub fn ask() {
        let Some(centre) = centre() else { return };
        let answered = RcBlock::new(|given: Bool, _: *mut NSError| {
            LEAVE.store(if given.as_bool() { 2 } else { 3 }, Ordering::Relaxed);
            if !given.as_bool() {
                log::info!("The system was told not to show this app's notifications.");
            }
        });
        centre.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Badge,
            &answered,
        );
    }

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
        centre.addNotificationRequest_withCompletionHandler(&request, None);
    }

    /// Looking for news while the app sleeps (iPhone and iPad): the system wakes the app now and then, when it sees
    /// fit, and the app asks its server what is new. Until Apple's push is set up, this is how a closed app hears.
    #[cfg(target_os = "ios")]
    pub mod background {
        use std::path::PathBuf;
        use std::ptr::NonNull;

        use block2::RcBlock;
        use objc2::rc::Retained;
        use objc2::runtime::{AnyClass, AnyObject, Bool};
        use objc2::{AnyThread, msg_send};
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
                let task = Task(task);
                let folder = folder.clone();
                std::thread::spawn(move || {
                    let task = task;
                    crate::notes::check_in_background(&folder);
                    // SAFETY: a BGTask's own method, which may be called from any thread.
                    let () = unsafe { msg_send![&*task.0, setTaskCompletedWithSuccess: Bool::YES] };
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
        let Some(centre) = centre() else { return };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        // The same words again take the place of the earlier ones.
        send(&centre, &format!("{title}\n{body}\n{link}"), &content, link);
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
        let Some(centre) = centre() else { return };
        let content = UNMutableNotificationContent::new();
        let title = if notice.private { "Something new" } else { notice.title.as_str() };
        content.setTitle(&NSString::from_str(title));
        if !notice.private {
            content.setBody(&NSString::from_str(&notice.body));
        }
        content.setThreadIdentifier(&NSString::from_str(&notice.category));
        content.setCategoryIdentifier(&NSString::from_str(&category(&notice.category, set_of(&notice.actions))));
        if !notice.private
            && let Some(picture) = notice.picture.as_deref().and_then(|picture| attachment(picture, notice.id))
        {
            content.setAttachments(&NSArray::from_retained_slice(&[picture]));
        }
        send(&centre, &name(notice.id), &content, link);
    }

    pub fn withdraw(id: i64) {
        let Some(centre) = centre() else { return };
        let ids = NSArray::from_retained_slice(&[NSString::from_str(&name(id))]);
        centre.removeDeliveredNotificationsWithIdentifiers(&ids);
        centre.removePendingNotificationRequestsWithIdentifiers(&ids);
    }

    pub fn badge(unread: i64) {
        let Some(centre) = centre() else { return };
        // Not on macOS before 13.
        let can: Bool = unsafe { msg_send![&*centre, respondsToSelector: sel!(setBadgeCount:withCompletionHandler:)] };
        if can.as_bool() {
            centre.setBadgeCount_withCompletionHandler(unread as isize, None);
        }
    }
}

#[cfg(target_os = "android")]
mod imp {
    pub use super::plain::{badge, post, withdraw};

    pub fn ask() {
        witty_webview::android::ask_to_notify();
    }

    pub fn show(title: &str, body: &str, link: &str) {
        witty_webview::android::notify(title, body, link);
    }
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "android"
)))]
mod imp {
    pub use super::plain::{badge, post, withdraw};

    pub fn ask() {}
    pub fn show(_: &str, _: &str, _: &str) {}
}
