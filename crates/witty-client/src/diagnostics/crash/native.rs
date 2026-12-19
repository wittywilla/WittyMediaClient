//! The crashes a panic hook can't see: a memory fault, a signal, an exception. A small helper process, which is this same
//! program started with `--crash-monitor`, waits for the app to say it crashed and writes a minidump of it, because a process
//! that has crashed can't be trusted to write anything. The libraries are `crash-handler` (in the app) and `minidumper` (in
//! the helper), both MIT or Apache licensed.
//!
//! The helper sleeps until it is told something, and ends when the app does. A dump is a binary file for whoever fixes the
//! fault; the text report beside it says that it happened, and is what is shown and sent.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use crash_handler::{CrashEventResult, CrashHandler, make_crash_event};
use minidumper::{Client, LoopAction, MinidumpBinary, Server, ServerHandler, SocketName};

use super::super::now_ms;

/// The argument that makes this program the helper: `--crash-monitor <socket> <app folder>`.
pub const FLAG: &str = "--crash-monitor";
/// How many dumps are kept.
const DUMPS: usize = 5;

static HANDLER: Mutex<Option<CrashHandler>> = Mutex::new(None);

#[cfg(target_os = "linux")]
fn socket_name(name: &str) -> SocketName<'_> {
    SocketName::abstract_namespace(name)
}

#[cfg(not(target_os = "linux"))]
fn socket_name(name: &str) -> SocketName<'_> {
    SocketName::path(name)
}

/// If this program was started as the helper, runs it, and says so. Called first thing in `main`.
pub fn run_if_monitor() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let [_, flag, socket, folder] = &args[..] else { return false };
    if flag != FLAG {
        return false;
    }
    monitor(socket, Path::new(folder));
    true
}

struct Handler {
    folder: PathBuf,
}

impl ServerHandler for Handler {
    fn create_minidump_file(&self) -> Result<(std::fs::File, PathBuf), std::io::Error> {
        let folder = super::folder_of(&self.folder);
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(format!("native-{}.dmp", now_ms()));
        Ok((std::fs::File::create(&path)?, path))
    }

    fn on_minidump_created(&self, result: Result<MinidumpBinary, minidumper::Error>) -> LoopAction {
        let (what, detail) = match result {
            Ok(mut dump) => {
                let _ = std::io::Write::flush(&mut dump.file);
                let name = dump.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                let size = dump.file.metadata().map_or(0, |found| found.len());
                (
                    "The app crashed hard (a fault the app couldn't recover from)".to_owned(),
                    format!("A minidump of {size} bytes was kept as {name} beside this report, for whoever fixes it."),
                )
            }
            Err(error) => ("The app crashed hard".to_owned(), format!("The minidump couldn't be written: {error}.")),
        };
        super::write(&self.folder, &what, &detail);
        prune(&self.folder);
        LoopAction::Exit
    }

    fn on_message(&self, _: u32, _: Vec<u8>) {}

    fn on_client_disconnected(&self, num_clients: usize) -> LoopAction {
        if num_clients == 0 { LoopAction::Exit } else { LoopAction::Continue }
    }
}

fn prune(app: &Path) {
    let Ok(entries) = std::fs::read_dir(super::folder_of(app)) else { return };
    let mut dumps: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "dmp"))
        .collect();
    dumps.sort();
    let extra = dumps.len().saturating_sub(DUMPS);
    for old in dumps.drain(..extra) {
        let _ = std::fs::remove_file(old);
    }
}

fn monitor(socket: &str, folder: &Path) {
    let Ok(mut server) = Server::with_name(socket_name(socket)) else { return };
    let stop = AtomicBool::new(false);
    let _ = server.run(Box::new(Handler { folder: folder.to_path_buf() }), &stop, None);
}

/// Starts the helper and tells the crash handler to ask it for a dump. In the background: the app doesn't wait for it.
pub fn start(folder: PathBuf) {
    if std::env::var_os("WITTY_NO_CRASH_MONITOR").is_some() {
        return;
    }
    std::thread::spawn(move || {
        if let Err(why) = attach(&folder) {
            log::warn!("Crashes the app can't see won't be recorded: {why}");
        }
    });
}

fn attach(folder: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let name = format!("witty-client-crash-{}", std::process::id());
    let socket =
        if cfg!(target_os = "linux") { name } else { std::env::temp_dir().join(name).to_string_lossy().into_owned() };
    let mut helper = std::process::Command::new(exe)
        .arg(FLAG)
        .arg(&socket)
        .arg(folder)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut client = None;
    for _ in 0..40 {
        if let Ok(found) = Client::with_name(socket_name(&socket)) {
            client = Some(found);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let Some(client) = client else {
        let _ = helper.kill();
        return Err("the helper didn't start".into());
    };
    // SAFETY: the closure only talks to the helper through the connection, which is what the library is for.
    let handler = CrashHandler::attach(unsafe {
        make_crash_event(move |context: &crash_handler::CrashContext| {
            let _ = client.ping();
            CrashEventResult::Handled(client.request_dump(context).is_ok())
        })
    })
    .map_err(|error| error.to_string())?;
    // The helper is the one process that may look into this one.
    #[cfg(target_os = "linux")]
    handler.set_ptracer(Some(helper.id()));
    *HANDLER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(handler);
    // The helper ends when this process does; it is not waited for.
    Ok(())
}
