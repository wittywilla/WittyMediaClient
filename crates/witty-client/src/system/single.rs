//! One app however often it is started: the second gives the first what it was opened with, over a socket (a named pipe
//! on Windows) that only this person's own programs reach, and is gone.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

#[cfg(not(windows))]
use interprocess::local_socket::GenericFilePath;
#[cfg(windows)]
use interprocess::local_socket::GenericNamespaced;
use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{ListenerOptions, Name, Stream};

use super::{Heard, Inbox};

/// The most that is read from another start of the app.
const MOST: u64 = 64 * 1024;

/// A name of this person's: the app's own folder is.
#[cfg(not(windows))]
fn name(folder: &Path) -> std::io::Result<Name<'static>> {
    folder.join("one.sock").to_fs_name::<GenericFilePath>().map(Name::into_owned)
}

#[cfg(windows)]
fn name(folder: &Path) -> std::io::Result<Name<'static>> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    folder.hash(&mut hash);
    format!("witty-media-client-{:016x}", hash.finish()).to_ns_name::<GenericNamespaced>().map(Name::into_owned)
}

/// Whether the app runs already, and was given `opened`. Otherwise this one is the app, and listens for others.
pub fn handed_over(folder: &Path, opened: &[String]) -> bool {
    let Ok(at) = name(folder) else { return false };
    if let Ok(mut stream) = Stream::connect(at.clone()) {
        let mut said = String::from("front\n");
        for one in opened.iter().filter(|one| !one.contains(['\n', '\r'])) {
            said.push_str("open ");
            said.push_str(one);
            said.push('\n');
        }
        return stream.write_all(said.as_bytes()).and_then(|()| stream.flush()).is_ok();
    }
    // Nobody answers there, so what is left of the name is of an app that ended badly.
    #[cfg(not(windows))]
    let _ = std::fs::remove_file(folder.join("one.sock"));
    match ListenerOptions::new().name(at).create_sync() {
        Ok(listener) => {
            let started = std::thread::Builder::new().name("one-window".into()).spawn(move || {
                for stream in listener.incoming().filter_map(Result::ok) {
                    hear(stream);
                }
            });
            if let Err(error) = started {
                log::warn!("Another start of the app won't be heard: {error}");
            }
        }
        Err(error) => log::warn!("Another start of the app won't be heard: {error}"),
    }
    false
}

fn hear(stream: Stream) {
    for line in BufReader::new(stream.take(MOST)).lines().map_while(Result::ok) {
        if line == "front" {
            Inbox::shared().put(Heard::Front);
        } else if let Some(link) = line.strip_prefix("open ") {
            Inbox::shared().put(Heard::Open(link.to_owned()));
        }
    }
}
