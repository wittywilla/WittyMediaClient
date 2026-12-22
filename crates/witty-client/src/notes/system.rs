//! The system's own notifications. Nothing is shown while tests run.

/// Whether this system has any. A television shows none.
pub const THERE: bool = cfg!(not(target_os = "tvos"));

/// Asks for the system's leave, where one is needed. The person answers the system, not the app.
pub fn ask() {
    if !cfg!(test) {
        imp::ask();
    }
}

/// Shows one. It never waits.
pub fn show(title: &str, body: &str) {
    if !cfg!(test) {
        imp::show(title, body);
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "freebsd"))]
mod imp {
    pub fn ask() {}

    pub fn show(title: &str, body: &str) {
        let (title, body) = (title.to_owned(), body.to_owned());
        // The desktop's service may take its time to answer, or not be there.
        let show = move || {
            let mut note = notify_rust::Notification::new();
            note.appname("WittyMediaClient").summary(&title).body(&escaped(&body));
            if let Err(error) = note.show() {
                log::warn!("A notification couldn't be shown: {error}");
            }
        };
        if let Err(error) = std::thread::Builder::new().name("witty-note".into()).spawn(show) {
            log::warn!("A notification couldn't be shown: {error}");
        }
    }

    /// Linux desktops read the body as markup: a title of the server's is words, whatever is in it.
    fn escaped(body: &str) -> String {
        if cfg!(windows) {
            return body.to_owned();
        }
        body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod imp {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest, UNUserNotificationCenter,
    };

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

    pub fn show(title: &str, body: &str) {
        let Some(centre) = centre() else { return };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        // The same words again take the place of the earlier ones.
        let id = NSString::from_str(&format!("{title}\n{body}"));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
        centre.addNotificationRequest_withCompletionHandler(&request, None);
    }
}

#[cfg(target_os = "android")]
mod imp {
    pub fn ask() {
        witty_webview::android::ask_to_notify();
    }

    pub fn show(title: &str, body: &str) {
        witty_webview::android::notify(title, body);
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
    pub fn ask() {}
    pub fn show(_: &str, _: &str) {}
}
