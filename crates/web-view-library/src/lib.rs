//! WittyMediaSDK's `witty-webview-gtk` as the library that goes beside the app. It is built with the app, in one
//! `cargo build -p witty-client -p web-view-library`: the app refuses a library from another build.

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub use web_view::*;
