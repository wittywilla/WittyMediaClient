#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let mut args = std::env::args().skip(1);
    // `--selftest-play <clip>`: plays a clip in silence, with no window, and says whether pictures came and the clock
    // ran. Release checks run it on a clean machine to prove the bundled FFmpeg is all the app needs.
    if args.next().as_deref() == Some("--selftest-play") {
        let Some(clip) = args.next() else {
            eprintln!("--selftest-play needs a clip to play");
            std::process::exit(2);
        };
        match witty_client::selftest_play(std::path::Path::new(&clip)) {
            Ok(said) => println!("{said}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    // On Android the app is the library the system starts; this program only runs the check above.
    #[cfg(not(target_os = "android"))]
    if let Err(error) = witty_client::start() {
        log::error!("{error}");
        std::process::exit(1);
    }
}
