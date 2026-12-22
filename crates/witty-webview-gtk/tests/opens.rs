//! The app's side opens the library, and only when a view does.

#![cfg(target_os = "linux")]

use std::sync::Arc;

use raw_window_handle::{RawWindowHandle, XlibWindowHandle};
use witty_webview::{Host, Library};

fn webkit_is_here() -> bool {
    std::fs::read_to_string("/proc/self/maps").unwrap().contains("libwebkit2gtk")
}

#[test]
fn webkit_comes_with_the_first_view_and_not_before() {
    // With no display GTK can't start, which it says from inside the library.
    // SAFETY: this is the only test of the program, and no other thread runs yet.
    unsafe {
        std::env::set_var("DISPLAY", "");
        std::env::set_var("WAYLAND_DISPLAY", "");
        std::env::set_var("GDK_BACKEND", "x11");
    }
    let mut host = Library::new(Arc::new(|| {}));
    assert!(!host.available(), "there is no window yet");
    host.attach(RawWindowHandle::Xlib(XlibWindowHandle::new(1)));
    assert!(host.available());
    assert!(host.pump(std::time::Instant::now()).is_empty());
    assert!(!webkit_is_here());
    let failed = host.open_page("page", "http://127.0.0.1:1", "/", "made-up", (0, 0, 0, 255), None);
    assert!(webkit_is_here(), "{failed:?}");
    assert!(failed.is_err_and(|words| words.starts_with("The system's web view can't start")));
}
