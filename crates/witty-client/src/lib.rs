//! WittyMediaClient: one app for every device. See docs/RUST-REBUILD.md.

mod address;
mod api;
mod app;
mod artwork;
mod screens;
mod work;

pub use app::Client;

const TITLE: &str = "WittyMediaClient";

/// Opens the app, and returns when it's closed.
#[cfg(not(target_os = "android"))]
pub fn start() -> Result<(), String> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,witty_client=info,witty_shell=info"),
    )
    .init();
    witty_shell::run(TITLE, |waker| Box::new(Client::new(&waker)))
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: witty_shell::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("WittyMediaClient"),
    );
    if let Err(error) = witty_shell::run(TITLE, android, |waker| Box::new(Client::new(&waker))) {
        log::error!("{error}");
    }
}
