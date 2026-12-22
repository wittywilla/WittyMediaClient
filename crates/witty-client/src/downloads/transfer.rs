//! One file fetched in pieces: appended to a `.part` file, so that a stop of any kind (paused, cut, closed) goes on from
//! where it was with a `Range` request, and never holds more than one small buffer in memory.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

use ureq::Agent;

/// What the window or the system asks of the transfer that is running. Looked at between pieces.
pub const RUN: u8 = 0;
pub const PAUSE: u8 = 1;
pub const CANCEL: u8 = 2;
/// Leave it as it is: the sign-in ended, or the app is closing.
pub const STOP: u8 = 3;

/// The size of a piece, and so of the memory a transfer uses.
const PIECE: usize = 64 * 1024;

/// How a transfer ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// All of the file is in the `.part` file. The kind of file the server said it is, when it said.
    Done(Option<String>),
    /// Asked to stop with one of the codes above, which is what is said.
    Asked(u8),
    /// It can't go on, and asking again won't help.
    Failed(String),
    /// It was cut, or the server was busy: asking again may help.
    Retry(String),
}

/// Fetches `url` into `part`, from where `part` ends. `total` is what the server said the length is, if it did.
/// `progress` is told how many bytes there are, and the whole length once it's known.
pub fn fetch(
    agent: &Agent,
    url: &str,
    part: &Path,
    total: Option<u64>,
    control: &AtomicU8,
    auth: Option<&str>,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Outcome {
    let mut have = std::fs::metadata(part).map_or(0, |found| found.len());
    // The sign-in goes only with `auth`, which the caller gives for an address of the server's own and for no other.
    let mut request = agent.get(url).header("Range", format!("bytes={have}-")).header("Accept-Encoding", "identity");
    if let Some(auth) = auth {
        request = request.header("Authorization", auth);
    }
    let answer = match request.call() {
        Ok(answer) => answer,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    let status = answer.status().as_u16();
    let header = |name: &str| answer.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
    let range = header("content-range");
    let kind = header("content-type");
    let whole_of =
        |range: &Option<String>| range.as_deref().and_then(|range| range.rsplit('/').next()?.parse::<u64>().ok());
    let mut length = match status {
        206 => {
            // It has to go on from where the file ends, or it would make a file of two halves of nothing.
            let from =
                range.as_deref().and_then(|range| range.strip_prefix("bytes ")?.split('-').next()?.parse::<u64>().ok());
            if from != Some(have) {
                discard(part);
                return Outcome::Retry("The server sent another part than the one asked for.".into());
            }
            whole_of(&range).or(total)
        }
        200 => {
            // A server that doesn't do ranges sends all of it, so it starts again.
            if have > 0 {
                discard(part);
                have = 0;
            }
            header("content-length").and_then(|length| length.parse().ok()).or(total)
        }
        416 => {
            if whole_of(&range).or(total) == Some(have) {
                progress(have, Some(have));
                return Outcome::Done(kind);
            }
            discard(part);
            return Outcome::Retry("The part kept doesn't fit the file, so it starts again.".into());
        }
        401 | 403 => return Outcome::Failed("The server won't give this file any more.".into()),
        404 | 410 => return Outcome::Failed("The server doesn't have this file any more.".into()),
        500..=599 => return Outcome::Retry(format!("The server answered {status}.")),
        other => return Outcome::Failed(format!("The server answered {other}.")),
    };
    // A copy that was made at another size is another file.
    if let (Some(was), Some(now)) = (total, length)
        && was != now
        && have > 0
    {
        discard(part);
        return Outcome::Retry("The file changed on the server, so it starts again.".into());
    }
    let mut file = match std::fs::OpenOptions::new().create(true).append(true).open(part) {
        Ok(file) => file,
        Err(error) => return Outcome::Failed(written(&error)),
    };
    let mut body = answer.into_body().into_reader();
    let mut buffer = vec![0_u8; PIECE];
    progress(have, length);
    loop {
        match control.load(Ordering::Relaxed) {
            RUN => {}
            asked => {
                let _ = file.flush();
                return Outcome::Asked(asked);
            }
        }
        let read = match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) => return Outcome::Retry(error.to_string()),
        };
        if let Err(error) = file.write_all(&buffer[..read]) {
            return Outcome::Failed(written(&error));
        }
        have += read as u64;
        // The length of a stream that said none is only known at its end.
        if length.is_some_and(|length| have > length) {
            length = Some(have);
        }
        progress(have, length);
    }
    if let Err(error) = file.sync_all() {
        return Outcome::Failed(written(&error));
    }
    match length {
        Some(length) if have < length => Outcome::Retry("The connection was cut.".into()),
        _ => {
            progress(have, Some(have));
            Outcome::Done(kind)
        }
    }
}

fn discard(part: &Path) {
    let _ = std::fs::remove_file(part);
}

fn written(error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::StorageFull {
        "There isn't room for it on this device.".into()
    } else {
        format!("It couldn't be written: {error}")
    }
}
