//! WittyMediaClient: one app for every device. See docs/RUST-REBUILD.md.
#![cfg_attr(vega, allow(dead_code))] // What only a desk or a phone has.

mod activity;
mod colour;
mod design;
mod features;
mod address;
mod api;
mod app;
mod artwork;
mod authenticator;
mod away;
mod brand;
mod built;
mod command;
mod connect;
mod corner;
mod credits;
mod credits_screens;
mod customise;
mod device;
mod diagnostics;
mod disc;
mod discover;
mod downloads;
pub mod engine;
mod events;
mod finish;
mod first;
mod frame;
mod front;
mod gallery;
mod gameworld;
mod games;
mod given;
mod habits;
pub mod host;
mod here;
mod keep;
mod keys_page;
mod languages;
mod libraries;
mod livetv;
mod looks;
mod modform;
mod modroutes;
mod modview;
mod music;
mod ops;
mod party;
pub mod notes;
mod people;
mod photo;
mod picker;
mod prefs;
mod queue;
mod recognise;
mod range;
mod readers;
mod remote;
mod roll;
mod router;
mod screens;
pub use screens::{comfortable, heavy};
mod search;
mod servers;
#[cfg(not(vega))]
mod system;
/// Public on Vega, where the engine and the platform are another crate's.
#[cfg(vega)]
pub mod system;
mod settings;
mod settings_home;
mod settings_icons;
mod style;
mod settings_screens;
mod shelves;
#[cfg(test)]
mod shots;
mod spectrum;
mod titles;
mod tracks;
mod typefaces;
mod updates;
mod words;
mod vault;
mod watching;
mod wipe;
#[doc(hidden)]
pub mod version;
mod video;
mod visualizer;
mod work;

pub use app::Client;
pub use app::GameNow;
pub use games::shelf::{Shelf, ShelfGame};
pub use app::outside::{
    ChannelNow, FilmNow, LyricNow, MemberNow, MusicNow, Now, PartyNow, Place, Run, Stereo3d, picture_nodes,
};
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
/// bundled FFmpeg is all the app needs. `--version` says the version and opens nothing: packages are checked with it.
pub fn main() -> i32 {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_ref().is_some_and(|first| first == "--version") {
        println!("WittyMediaClient {}", built::VERSION);
        return 0;
    }
    if first.is_some_and(|first| first == "--selftest-play") {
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
    // On Android and Vega the app is a library that something else starts; the program only runs the check above.
    #[cfg(not(any(target_os = "android", vega)))]
    if let Err(error) = start() {
        log::error!("{error}");
        return 1;
    }
    0
}

/// The program, for a C `main` to call: what the relink kit of iPhone, iPad and Apple TV links FFmpeg to again
/// (packaging/ios/relink-kit.sh), as the LGPL asks of an app that has FFmpeg linked in.
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
#[unsafe(no_mangle)]
pub extern "C" fn witty_client_main() -> i32 {
    main()
}

/// Opens the app, and returns when it's closed.
#[cfg(not(any(target_os = "android", vega)))]
pub fn start() -> Result<(), String> {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    if diagnostics::crash::native::run_if_monitor() {
        return Ok(());
    }
    let folder = keep::folder();
    // Another start of the app gives what it was opened with to the one that runs, and is gone.
    #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
    {
        let links: Vec<String> = std::env::args().skip(1).filter(|one| system::links::read(one).is_some()).collect();
        let mut opened: Vec<String> = witty_shell::arguments().iter().map(|path| witty_shell::address(path)).collect();
        opened.extend(links.iter().cloned());
        // The first start of a new install has no folder yet, and one app is kept to by a name in it.
        if let Some(folder) = &folder {
            let _ = std::fs::create_dir_all(folder);
        }
        if folder.as_deref().is_some_and(|folder| witty_shell::handed_over(folder, &opened, witty_shell::opened)) {
            return Ok(());
        }
        // The shell gives this one its files.
        links.into_iter().for_each(|one| system::Inbox::shared().put(system::Heard::Open(one)));
    }
    diagnostics::start(folder.as_deref());
    #[cfg(any(target_os = "ios", target_os = "visionos"))]
    if let Some(folder) = folder.clone() {
        notes::system::look_while_asleep(folder);
    }
    // `--tv` starts as a television and `--no-tv` as a computer, whatever was chosen before; the last one counts.
    let forced = std::env::args_os().skip(1).filter_map(|arg| match arg.to_str() {
        Some("--tv") => Some(true),
        Some("--no-tv") => Some(false),
        _ => None,
    });
    let forced = forced.last();
    let options = system::prefs::Prefs::load(folder.as_deref()).options();
    let (framed, full) = (options.own_frame, options.fullscreen);
    let result = witty_shell::run(TITLE, options, move |waker| {
        let mut client = Client::new(&waker, engine(), folder);
        client.set_framed(framed);
        client.opened_full(full);
        if let Some(on) = forced {
            client.force_tv(on);
        }
        client.set_player_maker(engine);
        client.set_sound(witty_sound::Sound::new());
        #[cfg(any(windows, target_os = "macos", target_os = "linux", target_os = "freebsd"))]
        client.look_for_updates(updates::ask);
        if let Some(camera) = connect::camera::of_system() {
            client.set_camera(camera);
        }
        Box::new(client)
    });
    diagnostics::flush();
    result
}

/// Opens the app on Vega OS, on a window, a remote and speakers its own program brings, and returns when it is over.
#[cfg(vega)]
pub fn vega_main(host: Box<dyn witty_shell::Host>, folder: std::path::PathBuf) -> Result<(), String> {
    diagnostics::start(Some(&folder));
    let ended = witty_shell::run(TITLE, witty_shell::Options::default(), host, |waker| {
        let mut client = Client::new(&waker, engine(), Some(folder));
        client.set_player_maker(engine);
        client.set_sound(witty_sound::Sound::new());
        Box::new(client)
    });
    diagnostics::flush();
    ended
}

#[cfg(all(target_os = "android", feature = "android-main"))]
#[unsafe(no_mangle)]
fn android_main(android: witty_shell::AndroidApp) {
    // The library that starts the app leaves the Application as "the context", and every call into the app's Java classes
    // (and the web views') needs the Activity, so that is put in its place.
    // SAFETY: the VM, and the activity's global reference, which live as long as this function runs.
    unsafe {
        ndk_context::release_android_context();
        ndk_context::initialize_android_context(android.vm_as_ptr(), android.activity_as_ptr());
    }
    // The app's own folder, which no other app can read.
    let folder = android.internal_data_path();
    diagnostics::start(folder.as_deref());
    if let Err(error) = witty_shell::run(TITLE, witty_shell::Options::default(), android, |waker| {
        let mut client = Client::new(&waker, engine(), folder);
        client.set_player_maker(engine);
        client.set_sound(witty_sound::Sound::new());
        if let Some(camera) = connect::camera::of_system() {
            client.set_camera(camera);
        }
        Box::new(client)
    }) {
        log::error!("{error}");
    }
    diagnostics::flush();
}

/// What the Java class that holds the module views calls (`packaging/android/java/.../Views.java`). They are here, in
/// the library the system loads, so that it finds them by name.
#[cfg(target_os = "android")]
mod views_java {
    use jni::EnvUnowned;
    use jni::errors::LogErrorAndDefault;
    use jni::objects::{Global, JByteArray, JClass, JObject, JString};
    use jni::sys::{jboolean, jlong};

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Views_heard<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        id: jlong,
        message: JString<'local>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            witty_webview::android::heard(id, message.try_to_string(env)?);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Views_back<'local>(
        _: EnvUnowned<'local>,
        _: JClass<'local>,
        id: jlong,
    ) {
        witty_webview::android::back(id);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Views_serve<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        id: jlong,
        shell: jboolean,
        path: JString<'local>,
    ) -> JByteArray<'local> {
        env.with_env(|env| -> jni::errors::Result<JByteArray<'local>> {
            let served = witty_webview::android::serve(id, u8::from(shell) != 0, &path.try_to_string(env)?);
            env.byte_array_from_slice(&served)
        })
        .resolve::<LogErrorAndDefault>()
    }

    /// The check for notices with no window (`NotesJob.java`), in a process that has nothing else running.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Notices_check<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        context: JObject<'local>,
        folder: JString<'local>,
    ) {
        /// The context every call into the app's Java classes takes, kept for as long as the process lives.
        static CONTEXT: std::sync::OnceLock<Option<Global<JObject<'static>>>> = std::sync::OnceLock::new();
        env.with_env(|env| -> jni::errors::Result<()> {
            let vm = env.get_java_vm()?;
            CONTEXT.get_or_init(|| {
                let kept = env.new_global_ref(&context).ok()?;
                // SAFETY: the VM, and a global reference that lives in the static; only this process's job does this,
                // and no window ever starts in it.
                unsafe { ndk_context::initialize_android_context(vm.get_raw().cast(), kept.as_raw().cast()) };
                Some(kept)
            });
            crate::notes::background::check(std::path::Path::new(&folder.try_to_string(env)?));
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// The downloads carried on with no window (`FetchJob.java`), in a process that has nothing else running.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_FetchJob_run<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        context: JObject<'local>,
        folder: JString<'local>,
    ) {
        /// The context every call into the app's Java classes takes, kept for as long as the process lives.
        static CONTEXT: std::sync::OnceLock<Option<Global<JObject<'static>>>> = std::sync::OnceLock::new();
        env.with_env(|env| -> jni::errors::Result<()> {
            let vm = env.get_java_vm()?;
            CONTEXT.get_or_init(|| {
                let kept = env.new_global_ref(&context).ok()?;
                // SAFETY: the VM, and a global reference that lives in the static; only this process's job does this,
                // and no window ever starts in it.
                unsafe { ndk_context::initialize_android_context(vm.get_raw().cast(), kept.as_raw().cast()) };
                Some(kept)
            });
            crate::downloads::closed::run(std::path::Path::new(&folder.try_to_string(env)?));
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// A notice swiped away, put off or opened (`Notices.java`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Notices_did<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        folder: JString<'local>,
        id: jlong,
        what: jni::sys::jint,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            use crate::notes::{outbox, system};
            outbox::set_folder(std::path::Path::new(&folder.try_to_string(env)?));
            let what = match what {
                1 => system::Acted::Later,
                2 => system::Acted::Open,
                _ => system::Acted::Dismiss,
            };
            system::acted(id, what, String::new());
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// What the system says of what plays (`Playing.java`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Playing_heard<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        what: JString<'local>,
        value: jlong,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            crate::system::android::heard(&what.try_to_string(env)?, value);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// The link the app was opened with.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Playing_handed<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        fd: jni::sys::jint,
        name: JString<'local>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            let name = name.try_to_string(env)?;
            if fd >= 0 {
                // SAFETY: `Main.java` detached this descriptor for us; nothing else holds or closes it.
                let file = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(fd) };
                crate::system::android::opened(witty_player::hand(file, &name));
            }
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Playing_opened<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        link: JString<'local>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            crate::system::android::opened(link.try_to_string(env)?);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// What the speech service heard (`Main.java`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_Main_spoken<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        kind: jlong,
        words: JString<'local>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            witty_shell::speech::heard(i32::try_from(kind).unwrap_or(3), words.try_to_string(env)?);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// What the chooser of a picture says (`PickImage.java`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_PickImage_picked<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        kind: JString<'local>,
        data: JByteArray<'local>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            crate::picker::picked(&kind.try_to_string(env)?, env.convert_byte_array(&data)?);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// What the camera that reads a QR code says (`QrCamera.java`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_QrCamera_said<'local>(
        _: EnvUnowned<'local>,
        _: JClass<'local>,
        what: jni::sys::jint,
    ) {
        crate::connect::camera::android::said(what);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_QrCamera_frame<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        width: jni::sys::jint,
        height: jni::sys::jint,
        luma: JByteArray<'local>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            crate::connect::camera::android::frame(width, height, env.convert_byte_array(&luma)?);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }

    /// What the chooser of a theme's file says.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_wittywilla_wittymediaclient_next_PickImage_brought<'local>(
        mut env: EnvUnowned<'local>,
        _: JClass<'local>,
        name: JString<'local>,
        data: JByteArray<'local>,
        large: jni::sys::jboolean,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            crate::picker::brought(name.try_to_string(env)?, env.convert_byte_array(&data)?, large);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    }
}
