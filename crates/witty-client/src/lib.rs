//! WittyMediaClient: one app for every device. See docs/RUST-REBUILD.md.

mod address;
mod api;
mod app;
mod artwork;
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
mod engine;
mod events;
mod first;
mod frame;
mod habits;
mod here;
mod keep;
mod languages;
mod looks;
mod modform;
mod modview;
mod ops;
mod photo;
mod picker;
mod prefs;
mod queue;
mod range;
mod router;
mod screens;
mod servers;
mod settings;
mod settings_screens;
mod tracks;
mod typefaces;
mod vault;
#[doc(hidden)]
pub mod version;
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
        let mut client = Client::new(&waker, witty_player::new(), folder);
        client.set_player_maker(witty_player::new);
        Box::new(client)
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
    let player = witty_player::new(android.clone());
    let maker = android.clone();
    if let Err(error) = witty_shell::run(TITLE, witty_shell::Options::default(), android, |waker| {
        let mut client = Client::new(&waker, Ok(player), folder);
        client.set_player_maker(move || Ok(witty_player::new(maker.clone())));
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
    use jni::objects::{JByteArray, JClass, JString};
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
}
