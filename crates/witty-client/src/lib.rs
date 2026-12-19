//! WittyMediaClient: one app for every device. See docs/RUST-REBUILD.md.

mod address;
mod api;
mod app;
mod artwork;
mod brand;
mod command;
mod connect;
mod corner;
mod customise;
mod device;
mod discover;
mod downloads;
mod engine;
mod events;
mod frame;
mod habits;
mod here;
mod keep;
mod languages;
mod modform;
mod ops;
mod prefs;
mod queue;
mod range;
mod router;
mod screens;
mod servers;
mod settings;
mod settings_screens;
mod tracks;
mod video;
mod vault;
mod visualizer;
mod work;

pub use app::Client;
pub use connect::camera::{Camera, CameraEvent, CameraSink};
pub use connect::scan::Frame;
pub use corner::{CornerView, ViewHost};
#[doc(hidden)]
pub use discover::Rules as FindRules;
#[cfg(not(target_vendor = "apple"))]
#[doc(hidden)]
pub use discover::announcement;

const TITLE: &str = "WittyMediaClient";

/// Opens the app, and returns when it's closed.
#[cfg(not(target_os = "android"))]
pub fn start() -> Result<(), String> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,witty_client=info,witty_shell=info"),
    )
    .init();
    witty_shell::run(TITLE, witty_shell::Options::default(), |waker| {
        Box::new(Client::new(&waker, witty_player::new(), keep::folder()))
    })
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: witty_shell::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            // `adb shell setprop log.tag.WittyMediaClient DEBUG` shows more.
            .with_max_level(log::LevelFilter::Debug)
            .with_filter(
                android_logger::FilterBuilder::new().parse("warn,witty_client=debug,witty_shell=debug").build(),
            )
            .with_tag("WittyMediaClient"),
    );
    let player = witty_player::new(android.clone());
    // The app's own folder, which no other app can read.
    let folder = android.internal_data_path();
    if let Err(error) = witty_shell::run(TITLE, witty_shell::Options::default(), android, |waker| {
        Box::new(Client::new(&waker, Ok(player), folder))
    }) {
        log::error!("{error}");
    }
}
