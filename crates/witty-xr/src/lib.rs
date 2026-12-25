//! WittyMediaClient in a headset. The design is in this crate's README.md.

pub mod around;
pub mod bar;
pub mod board;
pub mod cinema;
pub mod consoles;
#[cfg(any(windows, target_os = "linux"))]
pub mod desk;
pub mod film;
pub mod gaze;
pub mod hands;
pub mod keyboard;
#[cfg(not(target_os = "android"))]
pub mod look;
pub mod menu;
pub mod plate;
pub mod prefs;
pub mod render;
pub mod rooms;
pub mod sampler;
pub mod sets;
pub mod sheet;
pub mod space;
pub mod stage;
pub mod tv;
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
pub mod xr;

/// The whole program on a computer, from its arguments to its exit code. `--look <folder> [files…]` draws what the eyes would
/// see to pictures, with no headset, no window and no sound. `--version` says the version.
#[cfg(not(target_os = "android"))]
pub fn main() -> i32 {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    if witty_client::host::was_helper() {
        return 0;
    }
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_ref().is_some_and(|first| first == "--version") {
        println!("WittyMediaClient {}", witty_client::host::VERSION);
        return 0;
    }
    let result = if first.as_ref().is_some_and(|first| first == "--budget") {
        // `--budget [pixels to a degree]`
        let density = args.next().and_then(|text| text.to_str()?.parse().ok()).unwrap_or(stage::QUEST_DENSITY);
        look::measure(density).map(|rows| println!("{}", look::table(&rows)))
    } else if first.is_some_and(|first| first == "--look") {
        match args.next() {
            Some(folder) => look::run(folder.as_ref(), args.map(Into::into).collect()),
            None => Err("--look needs a folder to put the pictures in.".into()),
        }
    } else {
        start()
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            log::error!("{error}");
            eprintln!("{error}");
            1
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn start() -> Result<(), String> {
    // A folder of its own: the desktop app may be running, and two can't keep their things in one place.
    let folder = witty_client::host::folder().map(|folder| folder.join("headset"));
    // Another start gives way to the one that runs: two can't keep their things in one place.
    let opened: Vec<String> = witty_shell::arguments().iter().map(|path| witty_shell::address(path)).collect();
    if folder.as_deref().is_some_and(|folder| witty_shell::handed_over(folder, &opened, witty_shell::opened)) {
        return Ok(());
    }
    witty_client::host::begin(folder.as_deref());
    let language =
        ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()));
    let language = language.unwrap_or_default();
    let result = desk::beside(move |desk| {
        let start = xr::Start { folder: folder.clone(), language, desk };
        xr::run(start, move |waker| witty_client::host::make(&waker, folder))
    });
    witty_client::host::end();
    result
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
fn start() -> Result<(), String> {
    Err("There is no headset software for this system. --look <folder> draws what the app looks like.".into())
}

/// On Android the app is the library the system starts.
#[cfg(target_os = "android")]
pub fn main() -> i32 {
    0
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: witty_shell::AndroidApp) {
    // The app's own folder, which no other app can read.
    let folder = android.internal_data_path();
    witty_client::host::begin(folder.as_deref());
    let config = android.config();
    let language = [config.language(), config.country()].into_iter().flatten().collect::<Vec<_>>().join("-");
    let start = xr::Start { android, folder: folder.clone(), language };
    if let Err(error) = xr::run(start, move |waker| witty_client::host::make(&waker, folder)) {
        log::error!("{error}");
    }
    witty_client::host::end();
}
