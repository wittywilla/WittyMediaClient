//! The system's own notifications. Nothing is shown while tests run.

/// Whether this system has any. A television shows none.
pub const THERE: bool = cfg!(not(any(target_os = "tvos", vega)));

/// Asks for the system's leave, where one is needed. The person answers the system, not the app.
pub fn ask() {
    if !cfg!(test) {
        imp::ask();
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
    Open,
    Play,
    Later,
    Accept,
    Dismiss,
}

/// One button of a notice, with the server's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub action: Action,
    pub label: String,
    /// What `Play` starts.
    pub item: Option<String>,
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
    pub use super::plain::{badge, permission, post, withdraw};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, ProtocolObject};
    use objc2::{AnyThread, define_class, msg_send};
    use objc2_foundation::{NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions,
        UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    /// What goes between a notification's own name and the link it opens.
    const LINK: char = '\u{1f}';

    define_class!(
        // SAFETY: NSObject asks nothing of a subclass, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "WittyNoteDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            // Without this the system shows none while the app is in front.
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
                let id = response.notification().request().identifier().to_string();
                super::pressed(id.rsplit_once(LINK).map(|(_, link)| link.to_owned()).unwrap_or_default());
                then.call(());
            }
        }
    );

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
            if !given.as_bool() {
                log::info!("The system was told not to show this app's notifications.");
            }
        });
        centre.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &answered);
    }

    pub fn show(title: &str, body: &str, link: &str) {
        let Some(centre) = centre() else { return };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        // The same words again take the place of the earlier ones.
        let id = NSString::from_str(&format!("{title}\n{body}{LINK}{link}"));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
        centre.addNotificationRequest_withCompletionHandler(&request, None);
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
                Action::Open | Action::Dismiss => 0,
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
        target_os = "ios",
        target_os = "android"
    ))
))]
mod imp {
    pub use super::plain::{badge, permission, post, withdraw};

    pub fn ask() {}
    pub fn show(_: &str, _: &str, _: &str) {}
}
