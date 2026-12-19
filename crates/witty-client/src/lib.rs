//! WittyMediaClient: one app for every device. See docs/RUST-REBUILD.md.

mod address;
mod api;
mod app;
mod artwork;
mod brand;
mod command;
mod corner;
mod customise;
mod device;
mod discover;
mod downloads;
pub mod engine;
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
mod visualizer;
mod work;

pub use app::Client;
pub use corner::{CornerView, ViewHost};
#[doc(hidden)]
pub use discover::Rules as FindRules;
#[cfg(not(target_vendor = "apple"))]
#[doc(hidden)]
pub use discover::announcement;

const TITLE: &str = "WittyMediaClient";

/// The one engine, heard on this device's sound output.
#[cfg(feature = "engine")]
fn engine() -> Result<Box<dyn engine::Engine>, String> {
    Ok(Box::new(engine::Wmp::new(witty_player::Player::new())))
}

/// Plays a clip in silence, with no window, until pictures have come and the clock has run a second: what the release
/// checks run on a clean machine. Says what played.
#[cfg(feature = "engine")]
pub fn selftest_play(clip: &std::path::Path) -> Result<String, String> {
    use std::time::{Duration, Instant};
    let clip = std::fs::canonicalize(clip).map_err(|error| format!("{}: {error}", clip.display()))?;
    let address = url::Url::from_file_path(&clip).map_err(|()| "The clip's place can't be read.")?;
    let (send, woken) = std::sync::mpsc::channel();
    let mut player = witty_player::Player::silent();
    player.wake_with(Box::new(move || {
        let _ = send.send(());
    }));
    player.open(address.as_str(), 0.0)?;
    let (mut pictures, mut last) = (0, None);
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        let _ = woken.recv_timeout(Duration::from_millis(200));
        if let Some(frame) = player.frame().filter(|frame| Some(frame.serial) != last) {
            (pictures, last) = (pictures + 1, Some(frame.serial));
        }
        let now = player.snapshot();
        if let Some(error) = now.error {
            return Err(format!("It didn't play: {error}"));
        }
        if pictures >= 3 && now.position >= 1.0 {
            let stats = player.stats();
            return Ok(format!(
                "Played {pictures} pictures and {:.1} s: {} and {}.",
                now.position, stats.video_codec, stats.audio_codec
            ));
        }
    }
    Err(format!("Only {pictures} pictures came, and the clock is at {:.1} s.", player.status().position))
}

#[cfg(not(feature = "engine"))]
pub fn selftest_play(_: &std::path::Path) -> Result<String, String> {
    engine().map(|_| String::new())
}

/// A build for a system FFmpeg isn't made for yet has no engine, and says so when something is played.
#[cfg(not(feature = "engine"))]
fn engine() -> Result<Box<dyn engine::Engine>, String> {
    Err("This build of the app has no player: its FFmpeg isn't built for this system yet.".into())
}

/// Opens the app, and returns when it's closed.
#[cfg(not(target_os = "android"))]
pub fn start() -> Result<(), String> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,witty_client=info,witty_shell=info"),
    )
    .init();
    witty_shell::run(TITLE, witty_shell::Options::default(), |waker| {
        Box::new(Client::new(&waker, engine(), keep::folder()))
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
    // The app's own folder, which no other app can read.
    let folder = android.internal_data_path();
    if let Err(error) = witty_shell::run(TITLE, witty_shell::Options::default(), android, |waker| {
        Box::new(Client::new(&waker, engine(), folder))
    }) {
        log::error!("{error}");
    }
}
