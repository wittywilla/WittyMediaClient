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
mod diagnostics;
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
mod vault;
mod video;
mod visualizer;
mod work;

pub use app::Client;
pub use connect::camera::{Camera, CameraEvent, CameraSink};
pub use connect::scan::Frame;
pub use corner::{CornerView, ViewHost};
/// What the app asks of the system (the clipboard, the share sheet), which a test replaces to hear it and not do it.
#[doc(hidden)]
pub use diagnostics::{Outside, outside::replace as replace_outside};
#[doc(hidden)]
pub use discover::Rules as FindRules;
#[cfg(not(target_vendor = "apple"))]
#[doc(hidden)]
pub use discover::announcement;

const TITLE: &str = "WittyMediaClient";

/// The one engine, heard on this device's sound output.
fn engine() -> Result<Box<dyn engine::Engine>, String> {
    Ok(Box::new(engine::Wmp::new(witty_player::Player::new())))
}

/// Plays a clip in silence, with no window, until pictures have come and the clock has run a second: what the release
/// checks run on a clean machine. Says what played.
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

/// The whole program, from its arguments to its exit code. `--selftest-play <clip>` plays a clip in silence, with no
/// window, and says whether pictures came and the clock ran: release checks run it on a clean machine to prove the
/// bundled FFmpeg is all the app needs.
pub fn main() -> i32 {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|first| first == "--selftest-play") {
        let Some(clip) = args.next() else {
            eprintln!("--selftest-play needs a clip to play");
            return 2;
        };
        return match selftest_play(std::path::Path::new(&clip)) {
            Ok(said) => {
                println!("{said}");
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    // On Android the app is the library the system starts; the program only runs the check above.
    #[cfg(not(target_os = "android"))]
    if let Err(error) = start() {
        log::error!("{error}");
        return 1;
    }
    0
}

/// The program, for a C `main` to call: what the relink kit of iPhone, iPad and Apple TV links FFmpeg to again
/// (packaging/ios/relink-kit.sh), as the LGPL asks of an app that has FFmpeg linked in.
#[cfg(any(target_os = "ios", target_os = "tvos"))]
#[unsafe(no_mangle)]
pub extern "C" fn witty_client_main() -> i32 {
    main()
}

/// Opens the app, and returns when it's closed.
#[cfg(not(target_os = "android"))]
pub fn start() -> Result<(), String> {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    if diagnostics::crash::native::run_if_monitor() {
        return Ok(());
    }
    let folder = keep::folder();
    diagnostics::start(folder.as_deref());
    let result = witty_shell::run(TITLE, witty_shell::Options::default(), |waker| {
        Box::new(Client::new(&waker, engine(), folder))
    });
    diagnostics::flush();
    result
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: witty_shell::AndroidApp) {
    // The app's own folder, which no other app can read.
    let folder = android.internal_data_path();
    diagnostics::start(folder.as_deref());
    if let Err(error) = witty_shell::run(TITLE, witty_shell::Options::default(), android, |waker| {
        Box::new(Client::new(&waker, engine(), folder))
    }) {
        log::error!("{error}");
    }
    diagnostics::flush();
}
