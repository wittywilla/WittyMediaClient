//! The part of libmpv's C interface we use, declared by hand and found when the app starts.
//!
//! Nothing is linked, so the app builds with no libmpv installed, and runs without it too: it only can't play video.

use std::ffi::{c_char, c_int, c_ulong, c_void};

use libloading::Library;

/// What each system calls the library, newest first.
const NAMES: &[&str] = if cfg!(windows) {
    &["libmpv-2.dll", "mpv-2.dll"]
} else if cfg!(target_vendor = "apple") {
    &["libmpv.2.dylib", "/opt/homebrew/lib/libmpv.2.dylib", "/usr/local/lib/libmpv.2.dylib"]
} else {
    &["libmpv.so.2"]
};

/// Render API 1 is mpv 0.29's, and the oldest with a software target. Its client API's major version is 2.
const MAJOR: c_ulong = 2;

pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_DOUBLE: c_int = 5;

pub const EVENT_SHUTDOWN: c_int = 1;
pub const EVENT_END_FILE: c_int = 7;
pub const EVENT_FILE_LOADED: c_int = 8;
pub const END_FILE_ERROR: c_int = 4;

pub const PARAM_API_TYPE: c_int = 1;
pub const PARAM_SW_SIZE: c_int = 17;
pub const PARAM_SW_FORMAT: c_int = 18;
pub const PARAM_SW_STRIDE: c_int = 19;
pub const PARAM_SW_POINTER: c_int = 20;

/// Set in what `render_context_update` returns when there's a new picture.
pub const UPDATE_FRAME: u64 = 1;

pub enum Handle {}
pub enum RenderContext {}

#[repr(C)]
pub struct Event {
    pub id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

/// `mpv_event_end_file`: what an end-of-file event's data points to.
#[repr(C)]
pub struct EndFile {
    pub reason: c_int,
    pub error: c_int,
}

#[repr(C)]
pub struct Param {
    pub kind: c_int,
    pub data: *mut c_void,
}

pub type Callback = unsafe extern "C" fn(*mut c_void);

macro_rules! api {
    ($($name:ident($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// libmpv's functions. They're only valid while this is, since it keeps the library loaded.
        pub struct Api {
            $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
            _library: Library,
        }

        impl Api {
            fn bind(library: Library) -> Result<Self, String> {
                // SAFETY: each name is declared here with the types libmpv's header gives it.
                unsafe {
                    Ok(Self {
                        $($name: *library
                            .get::<unsafe extern "C" fn($($arg),*) $(-> $ret)?>(
                                concat!("mpv_", stringify!($name), "\0").as_bytes(),
                            )
                            .map_err(|error| error.to_string())?,)*
                        _library: library,
                    })
                }
            }
        }
    };
}

api! {
    client_api_version() -> c_ulong;
    create() -> *mut Handle;
    initialize(*mut Handle) -> c_int;
    set_option_string(*mut Handle, *const c_char, *const c_char) -> c_int;
    command(*mut Handle, *mut *const c_char) -> c_int;
    set_property_string(*mut Handle, *const c_char, *const c_char) -> c_int;
    get_property(*mut Handle, *const c_char, c_int, *mut c_void) -> c_int;
    get_property_string(*mut Handle, *const c_char) -> *mut c_char;
    free(*mut c_void);
    wait_event(*mut Handle, f64) -> *mut Event;
    set_wakeup_callback(*mut Handle, Option<Callback>, *mut c_void);
    terminate_destroy(*mut Handle);
    render_context_create(*mut *mut RenderContext, *mut Handle, *mut Param) -> c_int;
    render_context_render(*mut RenderContext, *mut Param) -> c_int;
    render_context_update(*mut RenderContext) -> u64;
    render_context_set_update_callback(*mut RenderContext, Option<Callback>, *mut c_void);
    render_context_free(*mut RenderContext);
    error_string(c_int) -> *const c_char;
}

impl Api {
    /// Finds libmpv, or says plainly that it isn't there.
    pub fn load() -> Result<Self, String> {
        let mut last = String::new();
        for name in NAMES {
            // SAFETY: loading a library runs its start-up code, which libmpv's is meant to allow.
            match unsafe { Library::new(name) } {
                Ok(library) => {
                    let api = Self::bind(library).map_err(|error| format!("libmpv is here but too old: {error}"))?;
                    // SAFETY: it takes no arguments.
                    let major = unsafe { (api.client_api_version)() } >> 16;
                    if major < MAJOR {
                        return Err(format!("libmpv is here but too old: its interface is version {major}"));
                    }
                    return Ok(api);
                }
                Err(error) => last = error.to_string(),
            }
        }
        Err(format!(
            "Video needs libmpv, and it isn't installed here. Install it ({}) and start the app again. ({last})",
            if cfg!(windows) {
                "put libmpv-2.dll next to the app"
            } else if cfg!(target_os = "freebsd") {
                "the package is multimedia/mpv"
            } else {
                "on Debian and Ubuntu, libmpv2"
            }
        ))
    }

    /// What libmpv says an error code means.
    pub fn explain(&self, code: c_int) -> String {
        // SAFETY: it returns a string that lives as long as the library.
        let text = unsafe { (self.error_string)(code) };
        if text.is_null() {
            return format!("error {code}");
        }
        // SAFETY: non-null, so it's a C string.
        unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy().into_owned()
    }
}
