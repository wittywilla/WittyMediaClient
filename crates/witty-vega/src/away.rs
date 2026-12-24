//! Whether somebody sees the app. The system says so on a thread of its own, and the window's thread may be waiting for
//! the screen by then, so what plays is stopped from here and not by the app.

use std::ffi::c_void;
use std::sync::{Condvar, Mutex, PoisonError};

static AWAY: Mutex<bool> = Mutex::new(false);
static BACK: Condvar = Condvar::new();

pub fn listen() {
    // SAFETY: the function stays, and takes nothing.
    unsafe { crate::ffi::vp_set_lifecycle_callback(changed, std::ptr::null_mut()) };
}

extern "C" fn changed(foreground: bool, _: *mut c_void) {
    *AWAY.lock().unwrap_or_else(PoisonError::into_inner) = !foreground;
    crate::film::away(!foreground);
    BACK.notify_all();
}

pub fn is_away() -> bool {
    *AWAY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits until somebody sees the app.
pub fn wait() {
    let away = AWAY.lock().unwrap_or_else(PoisonError::into_inner);
    drop(BACK.wait_while(away, |away| *away).unwrap_or_else(PoisonError::into_inner));
}
