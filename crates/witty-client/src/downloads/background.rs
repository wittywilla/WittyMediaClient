//! iPhone, iPad and Vision Pro: a file fetched by the system's own background transfer, which goes on while the app is
//! out of sight. It ends as [`transfer::fetch`] does, with the same `.part` file, and gives way to it (`None`) for an
//! address the system can't serve from outside the app.
//!
//! A cut or a pause keeps the system's "resume data" beside the part. What arrives while the app isn't running is put
//! in the part when the app next makes its session, and the server then says there is no more to send.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, define_class, msg_send};
use objc2_foundation::{
    NSArray, NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSObject, NSObjectProtocol, NSString, NSURL,
    NSURLSession, NSURLSessionConfiguration, NSURLSessionDelegate, NSURLSessionDownloadDelegate,
    NSURLSessionDownloadTask, NSURLSessionDownloadTaskResumeData, NSURLSessionTask, NSURLSessionTaskDelegate,
};

use super::transfer::{CANCEL, Outcome, RUN};

/// What a task's delegate says to whoever waits for it.
enum Said {
    /// Bytes this task has, and the bytes it was to have.
    Progress(u64, Option<u64>),
    Ended(Ended),
}

enum Ended {
    /// The part has all the server sent.
    Put,
    Status(u16),
    /// What went wrong, and the system's number for it.
    Cut(String, isize),
}

/// Who waits, by the part a task fills.
fn waiting() -> &'static Mutex<HashMap<String, Sender<Said>>> {
    static WAITING: OnceLock<Mutex<HashMap<String, Sender<Said>>>> = OnceLock::new();
    WAITING.get_or_init(Default::default)
}

fn tell(part: &str, said: Said) {
    if let Some(sender) = waiting().lock().unwrap_or_else(PoisonError::into_inner).get(part) {
        let _ = sender.send(said);
    }
}

fn beside(part: &Path, ending: &str) -> PathBuf {
    let mut name = part.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// What is kept beside a part while the system fetches it, to be deleted with it.
#[cfg(not(target_os = "macos"))]
pub const BESIDE: [&str; 2] = [".resume", ".kind"];

fn of(task: &NSURLSessionTask) -> Option<String> {
    task.taskDescription().map(|name| name.to_string())
}

define_class!(
    // SAFETY: NSObject may be subclassed, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[name = "WittyDownloadDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSURLSessionDelegate for Delegate {}

    unsafe impl NSURLSessionTaskDelegate for Delegate {
        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn completed(&self, _: &NSURLSession, task: &NSURLSessionTask, error: Option<&NSError>) {
            // Without an error it was told already, when the file arrived.
            let (Some(part), Some(error)) = (of(task), error) else { return };
            // SAFETY: the system's own key, whose value is data.
            let resume = error
                .userInfo()
                .objectForKey(unsafe { NSURLSessionDownloadTaskResumeData })
                .and_then(|data| data.downcast::<NSData>().ok());
            if let Some(resume) = resume {
                let _ = std::fs::write(beside(Path::new(&part), ".resume"), resume.to_vec());
            }
            tell(&part, Said::Ended(Ended::Cut(error.localizedDescription().to_string(), error.code())));
        }
    }

    unsafe impl NSURLSessionDownloadDelegate for Delegate {
        #[unsafe(method(URLSession:downloadTask:didWriteData:totalBytesWritten:totalBytesExpectedToWrite:))]
        fn wrote(&self, _: &NSURLSession, task: &NSURLSessionDownloadTask, _: i64, written: i64, expected: i64) {
            let Some(part) = of(task) else { return };
            let expected = u64::try_from(expected).ok().filter(|expected| *expected > 0);
            tell(&part, Said::Progress(u64::try_from(written).unwrap_or_default(), expected));
        }

        // The file is gone when this returns, so it is put in the part here.
        #[unsafe(method(URLSession:downloadTask:didFinishDownloadingToURL:))]
        fn finished(&self, _: &NSURLSession, task: &NSURLSessionDownloadTask, at: &NSURL) {
            let Some(part) = of(task) else { return };
            let response = task.response().and_then(|response| response.downcast::<NSHTTPURLResponse>().ok());
            let status = response.as_ref().map_or(0, |response| response.statusCode());
            if status != 200 && status != 206 {
                tell(&part, Said::Ended(Ended::Status(u16::try_from(status).unwrap_or_default())));
                return;
            }
            let header = |name: &str| {
                let value = response.as_ref()?.valueForHTTPHeaderField(&NSString::from_str(name))?;
                Some(value.to_string())
            };
            let Some(from) = at.path().map(|path| PathBuf::from(path.to_string())) else { return };
            let ended = match put(&from, Path::new(&part), status == 206, header("Content-Range").as_deref()) {
                Ok(()) => {
                    if let Some(kind) = header("Content-Type") {
                        let _ = std::fs::write(beside(Path::new(&part), ".kind"), kind);
                    }
                    Ended::Put
                }
                Err(why) => Ended::Cut(why, 0),
            };
            tell(&part, Said::Ended(ended));
        }
    }
);

/// Puts what arrived in the part: the whole of it in its place, or a range at its end if it goes on from there.
fn put(from: &Path, part: &Path, ranged: bool, range: Option<&str>) -> Result<(), String> {
    let said = |error: std::io::Error| format!("It couldn't be written: {error}");
    let have = std::fs::metadata(part).map_or(0, |found| found.len());
    let start = range.and_then(|range| range.strip_prefix("bytes ")?.split('-').next()?.parse::<u64>().ok());
    if !ranged || start == Some(0) {
        return std::fs::rename(from, part).map_err(said);
    }
    if start != Some(have) {
        return Err("The server sent another part than the one asked for.".into());
    }
    let mut to = std::fs::OpenOptions::new().append(true).open(part).map_err(said)?;
    std::io::copy(&mut std::fs::File::open(from).map_err(said)?, &mut to).map_err(said)?;
    to.flush().map_err(said)
}

/// The app's one session. A test has no app for the system to keep a background session for.
fn session() -> &'static NSURLSession {
    struct Kept(Retained<NSURLSession>);
    // SAFETY: NSURLSession is safe from any thread.
    unsafe impl Send for Kept {}
    // SAFETY: as above.
    unsafe impl Sync for Kept {}
    static SESSION: OnceLock<Kept> = OnceLock::new();
    let kept = SESSION.get_or_init(|| {
        let configuration = if cfg!(test) {
            NSURLSessionConfiguration::ephemeralSessionConfiguration()
        } else {
            NSURLSessionConfiguration::backgroundSessionConfigurationWithIdentifier(&NSString::from_str(
                "com.wittywilla.wittymediaclient.downloads",
            ))
        };
        // SAFETY: NSObject's own initialiser.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(Delegate::alloc().set_ivars(())), init] };
        // SAFETY: the delegate is safe from any thread, as it has nothing of its own; the session keeps it.
        Kept(unsafe {
            NSURLSession::sessionWithConfiguration_delegate_delegateQueue(
                &configuration,
                Some(ProtocolObject::from_ref(&*delegate)),
                None,
            )
        })
    });
    &kept.0
}

/// The task already filling this part, from before the app was last ended.
fn running(part: &str) -> Option<Retained<NSURLSessionDownloadTask>> {
    let (sender, receiver) = channel();
    let part = part.to_owned();
    let found = RcBlock::new(move |tasks: std::ptr::NonNull<NSArray<NSURLSessionTask>>| {
        // SAFETY: the system's array, which lives while the block runs.
        let tasks = unsafe { tasks.as_ref() };
        let found = tasks.iter().find(|task| of(task).as_deref() == Some(&part));
        let _ = sender.send(found.and_then(|task| task.downcast::<NSURLSessionDownloadTask>().ok()));
    });
    // SAFETY: the block takes the one argument it is given.
    unsafe { session().getAllTasksWithCompletionHandler(&found) };
    receiver.recv_timeout(Duration::from_secs(5)).ok().flatten()
}

/// Whether the system can fetch this from outside the app: not an address that only this app answers, as the way through
/// a relay is.
fn serves(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url) else { return false };
    let own = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]") | None);
    matches!(url.scheme(), "http" | "https") && (!own || cfg!(test))
}

/// The system refuses the address (plain HTTP away from home) or doesn't trust its certificate.
fn refused(code: isize) -> bool {
    code == -1022 || (-1206..=-1200).contains(&code)
}

fn start(url: &str, part: &Path, have: u64, auth: Option<&str>) -> Option<Retained<NSURLSessionDownloadTask>> {
    let kept = beside(part, ".resume");
    if let Ok(resume) = std::fs::read(&kept) {
        let _ = std::fs::remove_file(&kept);
        return Some(session().downloadTaskWithResumeData(&NSData::with_bytes(&resume)));
    }
    let url = NSURL::URLWithString(&NSString::from_str(url))?;
    let request = NSMutableURLRequest::requestWithURL(&url);
    let header = |name: &str, value: &str| {
        request.setValue_forHTTPHeaderField(Some(&NSString::from_str(value)), &NSString::from_str(name));
    };
    header("Accept-Encoding", "identity");
    if have > 0 {
        header("Range", &format!("bytes={have}-"));
    }
    if let Some(auth) = auth {
        header("Authorization", auth);
    }
    Some(session().downloadTaskWithRequest(&request))
}

/// Fetches `url` into `part` as [`super::transfer::fetch`] does, by the system. `None` leaves it to that one.
pub fn fetch(
    url: &str,
    part: &Path,
    total: Option<u64>,
    control: &AtomicU8,
    auth: Option<&str>,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Option<Outcome> {
    if !serves(url) {
        return None;
    }
    let name = part.to_str()?.to_owned();
    let length = || std::fs::metadata(part).map_or(0, |found| found.len());
    let (sender, receiver) = channel();
    waiting().lock().unwrap_or_else(PoisonError::into_inner).insert(name.clone(), sender);
    let have = length();
    let task = running(&name).or_else(|| start(url, part, have, auth));
    let outcome = task.and_then(|task| {
        task.setTaskDescription(Some(&NSString::from_str(&name)));
        task.resume();
        follow(&task, &receiver, part, have, total, control, progress)
    });
    waiting().lock().unwrap_or_else(PoisonError::into_inner).remove(&name);
    outcome
}

/// Waits for the task's end, telling how far it is, and stops it when asked.
fn follow(
    task: &NSURLSessionDownloadTask,
    receiver: &Receiver<Said>,
    part: &Path,
    have: u64,
    total: Option<u64>,
    control: &AtomicU8,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Option<Outcome> {
    let length = || std::fs::metadata(part).map_or(0, |found| found.len());
    // Read once: the note goes when the file is whole.
    let kind = || {
        let note = beside(part, ".kind");
        let kind = std::fs::read_to_string(&note).ok();
        let _ = std::fs::remove_file(note);
        kind
    };
    progress(have, total);
    loop {
        let asked = control.load(Ordering::Relaxed);
        if asked != RUN {
            stop(task, part, asked == CANCEL);
            return Some(Outcome::Asked(asked));
        }
        match receiver.recv_timeout(Duration::from_millis(200)) {
            Ok(Said::Progress(written, expected)) => {
                progress(have + written, total.or(expected.map(|expected| have + expected)));
            }
            Ok(Said::Ended(Ended::Put)) => {
                let now = length();
                if total.is_some_and(|total| now < total) {
                    return Some(Outcome::Retry("The connection was cut.".into()));
                }
                progress(now, Some(now));
                return Some(Outcome::Done(kind()));
            }
            Ok(Said::Ended(Ended::Status(status))) => {
                return Some(match status {
                    // There is no more: all of it arrived while the app wasn't running.
                    416 if total == Some(length()) => {
                        progress(length(), total);
                        Outcome::Done(kind())
                    }
                    416 => {
                        let _ = std::fs::remove_file(part);
                        Outcome::Retry("The part kept doesn't fit the file, so it starts again.".into())
                    }
                    401 | 403 => Outcome::Failed("The server won't give this file any more.".into()),
                    404 | 410 => Outcome::Failed("The server doesn't have this file any more.".into()),
                    500..=599 => Outcome::Retry(format!("The server answered {status}.")),
                    other => Outcome::Failed(format!("The server answered {other}.")),
                });
            }
            Ok(Said::Ended(Ended::Cut(why, code))) => {
                return if refused(code) { None } else { Some(Outcome::Retry(why)) };
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

/// Ends a task, keeping what it takes to go on unless the download is being thrown away.
fn stop(task: &NSURLSessionDownloadTask, part: &Path, throw: bool) {
    if throw {
        task.cancel();
        return;
    }
    let (sender, receiver) = channel();
    let kept = beside(part, ".resume");
    let keep = RcBlock::new(move |data: *mut NSData| {
        // SAFETY: the system's data or nil, alive while the block runs.
        if let Some(data) = unsafe { data.as_ref() } {
            let _ = std::fs::write(&kept, data.to_vec());
        }
        let _ = sender.send(());
    });
    // SAFETY: the block takes the one argument it is given.
    unsafe { task.cancelByProducingResumeData(&keep) };
    let _ = receiver.recv_timeout(Duration::from_secs(5));
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader};
    use std::net::TcpListener;

    use super::*;

    /// A server that answers each request from `body`, from where its `Range` says.
    fn server(body: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/film", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
                let mut from = 0;
                for line in lines.by_ref().take_while(|line| !line.is_empty()) {
                    if let Some(range) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        from = range.trim_end_matches('-').parse().unwrap();
                    }
                }
                let head = if from >= body.len() {
                    format!("HTTP/1.1 416 No\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\n", body.len())
                } else if from > 0 {
                    let range = format!("bytes {from}-{}/{}", body.len() - 1, body.len());
                    format!("HTTP/1.1 206 Part\r\nContent-Range: {range}\r\nContent-Length: {}\r\n", body.len() - from)
                } else {
                    format!("HTTP/1.1 200 Yes\r\nContent-Length: {}\r\n", body.len())
                };
                let _ = write!(stream, "{head}Content-Type: video/mp4\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(&body[from.min(body.len())..]);
            }
        });
        address
    }

    #[test]
    fn the_system_fetches_a_file_and_goes_on_from_a_part() {
        let url = server(b"0123456789abcdef");
        let folder = std::env::temp_dir().join(format!("witty-background-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let control = AtomicU8::new(RUN);
        for (name, had) in [("whole", &b""[..]), ("half", b"012345"), ("done", b"0123456789abcdef")] {
            let part = folder.join(name);
            std::fs::write(&part, had).unwrap();
            if had.len() == 16 {
                std::fs::write(beside(&part, ".kind"), "video/mp4").unwrap();
            }
            let outcome = fetch(&url, &part, Some(16), &control, None, &mut |_, _| {});
            assert_eq!(outcome, Some(Outcome::Done(Some("video/mp4".into()))), "{name}");
            assert_eq!(std::fs::read(&part).unwrap(), b"0123456789abcdef", "{name}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
