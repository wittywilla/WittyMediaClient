//! What the device says of itself that is worth holding back for: it is saving its battery, its connection is counted,
//! or it is short of memory. `None` where the system doesn't say.

/// All three, as they were when they were read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub saving_power: Option<bool>,
    /// The connection is counted by the byte, or the person asked for less to be used.
    pub metered: Option<bool>,
    pub short_of_memory: Option<bool>,
}

impl State {
    /// Why something that only decorates, and costs power and data, is left still.
    pub fn holds_back(self) -> Option<&'static str> {
        if self.saving_power == Some(true) {
            Some("Off while this device saves its battery")
        } else if self.metered == Some(true) {
            Some("Off while this connection is counted or saves data")
        } else if self.short_of_memory == Some(true) {
            Some("Off while this device is short of memory")
        } else {
            None
        }
    }
}

/// The system's answers. Some take a moment, so they are asked from a thread of work.
pub trait Conditions {
    fn read(&self) -> State;
}

/// This system's.
pub fn here() -> impl Conditions {
    Here
}

struct Here;

#[cfg(all(any(target_os = "linux", target_os = "freebsd"), not(vega)))]
impl Conditions for Here {
    fn read(&self) -> State {
        let bus = pollster::block_on(zbus::Connection::system()).ok();
        State {
            saving_power: bus.as_ref().and_then(saving_power),
            metered: bus.as_ref().and_then(metered),
            short_of_memory: std::fs::read_to_string("/proc/meminfo").ok().and_then(|words| short(&words)),
        }
    }
}

/// Vega says only how its memory is doing.
#[cfg(vega)]
impl Conditions for Here {
    fn read(&self) -> State {
        // The app's box may not see how much the whole television has; how much the app itself holds it always does.
        let words = std::fs::read_to_string("/proc/meminfo").ok().and_then(|words| short(&words));
        let held = || std::fs::read_to_string("/proc/self/status").ok().and_then(|words| swollen(&words));
        State { short_of_memory: words.or_else(held), ..State::default() }
    }
}

/// The power profile, as the desktop's own switch sets it.
#[cfg(all(any(target_os = "linux", target_os = "freebsd"), not(vega)))]
fn saving_power(bus: &zbus::Connection) -> Option<bool> {
    let ask = |name: &'static str, path: &'static str| {
        let proxy = pollster::block_on(zbus::Proxy::new(bus, name, path, name)).ok()?;
        pollster::block_on(proxy.get_property::<String>("ActiveProfile")).ok()
    };
    let profile = ask("org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles")
        .or_else(|| ask("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"))?;
    Some(profile == "power-saver")
}

/// What NetworkManager says of the connection in use.
#[cfg(all(any(target_os = "linux", target_os = "freebsd"), not(vega)))]
fn metered(bus: &zbus::Connection) -> Option<bool> {
    let proxy = pollster::block_on(zbus::Proxy::new(
        bus,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    ))
    .ok()?;
    // 1 and 3 are yes and probably yes, 2 and 4 no and probably not, 0 unknown.
    match pollster::block_on(proxy.get_property::<u32>("Metered")).ok()? {
        1 | 3 => Some(true),
        2 | 4 => Some(false),
        _ => None,
    }
}

/// Less than a tenth of the memory is to be had.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
fn short(meminfo: &str) -> Option<bool> {
    let number = |name: &str| -> Option<u64> {
        meminfo.lines().find_map(|line| line.strip_prefix(name)?.split_whitespace().next()?.parse().ok())
    };
    let (all, free) = (number("MemTotal:")?, number("MemAvailable:")?);
    Some(free < all / 10)
}

/// Whether the app holds nearly all the memory a Fire TV gives one (vega/README.md: 420 MB).
#[cfg(any(vega, test))]
fn swollen(status: &str) -> Option<bool> {
    let held: u64 = status.lines().find_map(|line| line.strip_prefix("VmRSS:")?.split_whitespace().next()?.parse().ok())?;
    Some(held > 360 * 1024)
}

#[cfg(windows)]
impl Conditions for Here {
    fn read(&self) -> State {
        use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut power = SYSTEM_POWER_STATUS::default();
        // SAFETY: the system fills the structure it is given.
        let saving_power = unsafe { GetSystemPowerStatus(&mut power) }.ok().map(|()| power.SystemStatusFlag == 1);
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: the same, with its length said.
        let short_of_memory = unsafe { GlobalMemoryStatusEx(&mut memory) }.ok().map(|()| memory.dwMemoryLoad >= 90);
        let metered = NetworkInformation::GetInternetConnectionProfile()
            .and_then(|profile| profile.GetConnectionCost())
            .and_then(|cost| {
                let kind = cost.NetworkCostType()?;
                Ok(kind == NetworkCostType::Fixed
                    || kind == NetworkCostType::Variable
                    || cost.Roaming()?
                    || cost.OverDataLimit()?)
            })
            .ok();
        State { saving_power, metered, short_of_memory }
    }
}

#[cfg(any(target_os = "macos", any(target_os = "ios", target_os = "visionos"), target_os = "tvos"))]
impl Conditions for Here {
    fn read(&self) -> State {
        State { saving_power: apple::saving_power(), metered: apple::metered(), short_of_memory: apple::short() }
    }
}

#[cfg(any(target_os = "macos", any(target_os = "ios", target_os = "visionos"), target_os = "tvos"))]
mod apple {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::time::{Duration, Instant};

    use block2::{Block, RcBlock};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send, sel};

    /// Low Power Mode. A Mac older than 12 has none.
    pub fn saving_power() -> Option<bool> {
        // SAFETY: the process's own description, asked only what it answers to.
        unsafe {
            let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            let info = info.as_ref()?;
            let answers: bool = msg_send![info, respondsToSelector: sel!(isLowPowerModeEnabled)];
            answers.then(|| msg_send![info, isLowPowerModeEnabled])
        }
    }

    #[link(name = "Network", kind = "framework")]
    unsafe extern "C" {
        fn nw_path_monitor_create() -> *mut c_void;
        fn nw_path_monitor_set_update_handler(monitor: *mut c_void, handler: &Block<dyn Fn(*mut c_void)>);
        fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: *mut c_void);
        fn nw_path_monitor_start(monitor: *mut c_void);
        fn nw_path_is_expensive(path: *mut c_void) -> bool;
        fn nw_path_is_constrained(path: *mut c_void) -> bool;
    }

    unsafe extern "C" {
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
    }

    /// 0 until the system has said, then 1 for a free connection and 2 for one to be sparing with.
    static PATH: AtomicU8 = AtomicU8::new(0);

    /// One monitor, for as long as the app runs, which says at once how the connection is and again when it changes.
    pub fn metered() -> Option<bool> {
        static STARTED: OnceLock<()> = OnceLock::new();
        STARTED.get_or_init(|| {
            let heard = RcBlock::new(|path: *mut c_void| {
                // SAFETY: the path the monitor hands to its handler, for as long as the handler runs.
                let sparing = unsafe { nw_path_is_expensive(path) || nw_path_is_constrained(path) };
                PATH.store(1 + u8::from(sparing), Ordering::Release);
            });
            // SAFETY: a monitor of our own, never cancelled, with the system's own queue. It keeps a copy of the block.
            unsafe {
                let monitor = nw_path_monitor_create();
                nw_path_monitor_set_update_handler(monitor, &heard);
                nw_path_monitor_set_queue(monitor, dispatch_get_global_queue(0, 0));
                nw_path_monitor_start(monitor);
            }
        });
        // The first answer comes at once, but not before the call returns.
        let until = Instant::now() + Duration::from_millis(200);
        while PATH.load(Ordering::Acquire) == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        match PATH.load(Ordering::Acquire) {
            0 => None,
            said => Some(said == 2),
        }
    }

    /// The system's own word for how its memory is doing: 1 is well, 2 and 4 are not.
    #[cfg(target_os = "macos")]
    pub fn short() -> Option<bool> {
        let mut level: libc::c_int = 0;
        let mut size = size_of::<libc::c_int>();
        // SAFETY: a number of the size said, under a name that ends in a zero.
        let done = unsafe {
            libc::sysctlbyname(
                c"kern.memorystatus_vm_pressure_level".as_ptr(),
                (&raw mut level).cast(),
                &raw mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        (done == 0).then(|| level > 1)
    }

    /// How much this app may still take before the system ends it.
    #[cfg(not(target_os = "macos"))]
    pub fn short() -> Option<bool> {
        unsafe extern "C" {
            fn os_proc_available_memory() -> usize;
        }
        // SAFETY: it takes nothing and gives a number.
        let free = unsafe { os_proc_available_memory() };
        (free > 0).then(|| free < 200 << 20)
    }
}

#[cfg(target_os = "android")]
impl Conditions for Here {
    fn read(&self) -> State {
        let Some(bits) = super::android::conditions() else { return State::default() };
        State {
            saving_power: Some(bits & 1 != 0),
            metered: Some(bits & 2 != 0),
            short_of_memory: Some(bits & 4 != 0),
        }
    }
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos",
    any(target_os = "ios", target_os = "visionos"),
    target_os = "tvos",
    target_os = "android"
)))]
impl Conditions for Here {
    fn read(&self) -> State {
        State::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_near_its_limit_is_short_of_memory() {
        assert_eq!(swollen("Name:\tapp\nVmRSS:\t  400000 kB\n"), Some(true));
        assert_eq!(swollen("VmRSS:\t 90000 kB\n"), Some(false));
        assert_eq!(swollen(""), None);
    }

    #[test]
    fn what_holds_back_is_said_and_nothing_unknown_does() {
        assert_eq!(State::default().holds_back(), None);
        let saving = State { saving_power: Some(true), metered: Some(true), ..State::default() };
        assert_eq!(saving.holds_back(), Some("Off while this device saves its battery"));
        assert_eq!(short("MemTotal: 1000 kB\nMemAvailable:   50 kB\n"), Some(true));
        assert_eq!(short("MemTotal: 1000 kB\n"), None);
    }
}
