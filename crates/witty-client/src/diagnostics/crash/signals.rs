//! The crashes a panic hook can't see (a memory fault, an abort from the system) where no helper process may run: on an
//! iPhone, iPad, Apple TV or Vision Pro. The signal's own handler writes the signal and the stack into a file, using
//! only calls a handler may make, and the next start turns that file into a report.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

const RAW: &str = "signal.raw";
const SIGNALS: [(libc::c_int, &str); 6] = [
    (libc::SIGSEGV, "a memory fault"),
    (libc::SIGBUS, "a memory fault"),
    (libc::SIGILL, "an instruction it could not run"),
    (libc::SIGFPE, "a sum it could not do"),
    (libc::SIGTRAP, "a trap"),
    (libc::SIGABRT, "an abort"),
];

static PATH: OnceLock<CString> = OnceLock::new();
/// A panic has written its own report: the abort that may follow it says nothing more.
static PANICKED: AtomicBool = AtomicBool::new(false);

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn panicked() {
    PANICKED.store(true, Ordering::Relaxed);
}

/// Turns what the last run's handler left into a report, then watches this run.
pub fn start(app: &Path) {
    collect(app);
    let folder = super::folder_of(app);
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    let Ok(path) = CString::new(folder.join(RAW).as_os_str().as_bytes()) else { return };
    if PATH.set(path).is_err() {
        return;
    }
    // A handler needs a stack of its own, or running out of stack couldn't be told. An Apple TV allows none.
    #[cfg(not(target_os = "tvos"))]
    // SAFETY: the stack is never freed.
    unsafe {
        let stack: &'static mut [u8] = Vec::leak(vec![0; 64 * 1024]);
        let alt = libc::stack_t { ss_sp: stack.as_mut_ptr().cast(), ss_size: stack.len(), ss_flags: 0 };
        libc::sigaltstack(&alt, std::ptr::null_mut());
    }
    // SAFETY: the handler only makes calls a signal handler may.
    unsafe {
        // The first call of `backtrace` may load what it needs, which a handler can't.
        let mut frames = [std::ptr::null_mut(); 1];
        libc::backtrace(frames.as_mut_ptr(), 1);
        for (signal, _) in SIGNALS {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = caught as extern "C" fn(libc::c_int) as libc::sighandler_t;
            action.sa_flags = libc::SA_ONSTACK | libc::SA_RESETHAND;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

extern "C" fn caught(signal: libc::c_int) {
    if let Some(path) = PATH.get().filter(|_| signal != libc::SIGABRT || !PANICKED.load(Ordering::Relaxed)) {
        // SAFETY: open, write, backtrace_symbols_fd and close allocate nothing; the buffers are the handler's own.
        unsafe {
            let file = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o600);
            if file >= 0 {
                let mut said = *b"signal 00\n";
                said[7] += (signal / 10 % 10) as u8;
                said[8] += (signal % 10) as u8;
                libc::write(file, said.as_ptr().cast(), said.len());
                let mut frames = [std::ptr::null_mut(); 64];
                let found = libc::backtrace(frames.as_mut_ptr(), 64);
                libc::backtrace_symbols_fd(frames.as_ptr(), found, file);
                libc::close(file);
            }
        }
    }
    // The handler was taken off as it was called, so this ends the app as the system would have.
    // SAFETY: raise is one of the calls a handler may make.
    unsafe {
        libc::raise(signal);
    }
}

fn collect(app: &Path) {
    let raw = super::folder_of(app).join(RAW);
    let Ok(bytes) = std::fs::read(&raw) else { return };
    let _ = std::fs::remove_file(&raw);
    let text = String::from_utf8_lossy(&bytes);
    let (first, stack) = text.split_once('\n').unwrap_or((&text, ""));
    let Some(number) = first.strip_prefix("signal ").and_then(|n| n.trim().parse::<libc::c_int>().ok()) else { return };
    let what = SIGNALS.iter().find(|(signal, _)| *signal == number).map_or("a signal", |(_, words)| words);
    super::write(app, &format!("The app stopped: {what} (signal {number})"), &format!("Backtrace:\n{stack}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run again as a program of its own, which faults on purpose.
    #[test]
    fn a_fault_is_a_report_at_the_next_start() {
        if let Some(app) = std::env::var_os("WITTY_TEST_FAULT") {
            start(Path::new(&app));
            // SAFETY: the test is here to be ended by this.
            unsafe {
                libc::raise(libc::SIGSEGV);
            }
            return;
        }
        let app = std::env::temp_dir().join(format!("witty-signal-test-{}", std::process::id()));
        let name = "diagnostics::crash::signals::tests::a_fault_is_a_report_at_the_next_start";
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("WITTY_TEST_FAULT", &app)
            .output()
            .unwrap();
        assert!(!ran.status.success());
        collect(&app);
        let found = super::super::list(&app);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].what.contains("a memory fault"), "{}", found[0].what);
        let _ = std::fs::remove_dir_all(&app);
    }
}
