//! Two things an app asks the system for: opening an address in the browser, and putting words on the clipboard. Both
//! run only when asked, and keep nothing between asks, so an app that doesn't ask costs nothing.

use winit::event_loop::ActiveEventLoop;

/// Whether this system has a browser to open an address in.
pub const CAN_OPEN: bool = cfg!(not(target_os = "tvos"));
/// Whether this system has a clipboard to copy to.
pub const CAN_COPY: bool = cfg!(not(target_os = "tvos"));

#[cfg_attr(not(target_os = "android"), expect(unused_variables))]
pub fn open_link(event_loop: &dyn ActiveEventLoop, url: &str) -> bool {
    // Only a web address: what a person was shown as a source, never something that starts a program.
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return false;
    }
    #[cfg(target_os = "android")]
    return crate::activity::open_link(event_loop, url);
    #[cfg(target_os = "ios")]
    return apple::open_link(url);
    // An Apple TV has no browser to open an address in.
    #[cfg(target_os = "tvos")]
    return false;
    #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "tvos")))]
    match opener::open_browser(url) {
        Ok(()) => true,
        Err(error) => {
            log::warn!("The browser wouldn't open {url}: {error}");
            false
        }
    }
}

#[cfg_attr(not(target_os = "android"), expect(unused_variables))]
pub fn copy(event_loop: &dyn ActiveEventLoop, words: &str) -> bool {
    #[cfg(target_os = "android")]
    return crate::activity::copy(event_loop, words);
    #[cfg(target_os = "ios")]
    return apple::copy(words);
    #[cfg(target_os = "tvos")]
    return false;
    #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "tvos")))]
    desktop::copy(words)
}

#[cfg(not(any(target_os = "android", target_os = "ios", target_os = "tvos")))]
mod desktop {
    use std::sync::Mutex;

    /// Where the clipboard is held: on X11 and Wayland what was copied is lost when this goes, so it stays once made.
    static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

    pub fn copy(words: &str) -> bool {
        let mut held = CLIPBOARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.is_none() {
            match arboard::Clipboard::new() {
                Ok(clipboard) => *held = Some(clipboard),
                Err(error) => {
                    log::warn!("There is no clipboard: {error}");
                    return false;
                }
            }
        }
        let Some(clipboard) = held.as_mut() else { return false };
        match clipboard.set_text(words) {
            Ok(()) => true,
            Err(error) => {
                log::warn!("The clipboard wouldn't take the words: {error}");
                false
            }
        }
    }
}

#[cfg(target_os = "ios")]
mod apple {
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDictionary, NSString, NSURL};
    use objc2_ui_kit::{UIApplication, UIPasteboard};

    pub fn open_link(url: &str) -> bool {
        let Some(mtm) = MainThreadMarker::new() else { return false };
        let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else { return false };
        UIApplication::sharedApplication(mtm).openURL_options_completionHandler(&url, &NSDictionary::new(), None);
        true
    }

    pub fn copy(words: &str) -> bool {
        UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(words)));
        true
    }
}
