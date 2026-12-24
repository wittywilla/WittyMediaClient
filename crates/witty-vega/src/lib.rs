//! WittyMediaClient on Vega OS, Amazon's system for the Fire TVs that aren't Android (see vega/README.md). The app is the
//! same one as everywhere; this gives it a window, a remote, controllers, speakers and the television's own film player,
//! all through the thin C layer in vega/glue. Nothing of Amazon's is linked here: vega/build.sh joins the two.
#![cfg(vega)]

mod away;
mod ffi;
mod film;
mod keys;
mod run;
mod session;
mod speakers;
mod window;

use std::path::PathBuf;
use std::sync::Arc;

/// Where the app keeps what it knows, unless it is said otherwise (which only happens on a desk).
const DATA: &str = "/data";

/// The program. The glue calls it on a thread of its own once the app is first in front, and the app ends when it returns.
#[unsafe(no_mangle)]
extern "C" fn vega_app_main(_: i32, _: *mut *mut std::ffi::c_char) -> i32 {
    let ended = std::panic::catch_unwind(|| {
        away::listen();
        let folder = std::env::var_os("WITTY_DATA").map_or_else(|| PathBuf::from(DATA), PathBuf::from);
        wmp_media::renderer::set_system(Arc::new(film::Television));
        wmp_media::set_speakers(Box::new(speakers::Speakers::default()));
        session::listen();
        witty_client::system::vega::set(Box::new(session::Session::default()));
        witty_client::vega_main(Box::new(run::Vega), folder)
    });
    match ended {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => {
            ffi::say(&error);
            1
        }
        // What went wrong is in the app's own log, from the hook that hears of every panic.
        Err(_) => 101,
    }
}
