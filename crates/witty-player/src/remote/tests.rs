//! Against a small HTTP server on this machine, with the made-up clips in tests/data.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

/// Serves tests/data, with `Range` or without. Counts the requests.
pub(crate) struct Server {
    pub address: String,
    pub asked: Arc<AtomicUsize>,
    /// The most one answer sends before its connection is cut, though it says it sends everything.
    pub cut: Arc<AtomicUsize>,
    /// Where every file stops being sent, though the server says its whole length.
    pub gone_from: Arc<AtomicUsize>,
}

impl Server {
    pub(crate) fn start(ranges: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let cut = Arc::new(AtomicUsize::new(usize::MAX));
        let gone_from = Arc::new(AtomicUsize::new(usize::MAX));
        let limits = (cut.clone(), gone_from.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                count.fetch_add(1, Ordering::Relaxed);
                let (cut, gone) = limits.clone();
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut stream = stream;
                    let mut first = String::new();
                    if reader.read_line(&mut first).is_err() {
                        return;
                    }
                    let mut range = None;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                            break;
                        }
                        let lower = line.to_ascii_lowercase();
                        if let Some(value) = lower.strip_prefix("range: bytes=") {
                            range = value.trim().trim_end_matches('-').parse::<u64>().ok();
                        }
                    }
                    let path = first.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_owned();
                    // A server that can't start its converter: the playlist is there, and no part of it.
                    if path.starts_with("broken/") && !path.ends_with(".m3u8") {
                        let _ = stream.write_all(
                            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                        return;
                    }
                    let path = path.replace("broken/", "hls/");
                    let Ok(bytes) = std::fs::read(data(&path)) else {
                        let _ = stream
                            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    };
                    let kind =
                        if path.ends_with(".m3u8") { "application/vnd.apple.mpegurl" } else { "video/x-matroska" };
                    let total = bytes.len() as u64;
                    let head = match range.filter(|_| ranges) {
                        Some(from) if from >= total => {
                            format!("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\n")
                        }
                        Some(from) => format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {from}-{}/{total}\r\nContent-Length: {}\r\n",
                            total - 1,
                            total - from
                        ),
                        None => format!("HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n"),
                    };
                    let from = range.filter(|from| ranges && *from < total).unwrap_or(0) as usize;
                    let body = if head.contains(" 416 ") { &[][..] } else { &bytes[from..] };
                    // A server that goes away mid-answer: it sends less than it said.
                    let end = bytes.len().min(gone.load(Ordering::Relaxed)).max(from);
                    let body = if body.is_empty() { body } else { &bytes[from..end] };
                    let body = &body[..body.len().min(cut.load(Ordering::Relaxed))];
                    let _ =
                        stream.write_all(format!("{head}Content-Type: {kind}\r\nConnection: close\r\n\r\n").as_bytes());
                    let _ = stream.write_all(body);
                });
            }
        });
        Self { address, asked, cut, gone_from }
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}/{path}", self.address)
    }
}

#[test]
fn a_file_reads_and_seeks_by_ranges() {
    let server = Server::start(true);
    let whole = std::fs::read(data("clip.mkv")).unwrap();
    let mut file = Ranged::new(agent(), &server.url("clip.mkv"));
    let mut start = [0; 4];
    file.read_exact(&mut start).unwrap();
    assert_eq!(start, whole[..4]);
    assert_eq!(file.size(), Some(whole.len() as u64));

    // To the end: read through on the same answer, as the clip is shorter than a skip.
    let asked = server.asked.load(Ordering::Relaxed);
    file.seek(SeekFrom::Start(whole.len() as u64 - 100)).unwrap();
    let mut end = Vec::new();
    file.read_to_end(&mut end).unwrap();
    assert_eq!(end, whole[whole.len() - 100..]);
    assert_eq!(server.asked.load(Ordering::Relaxed), asked);

    // Back: a new request from there. The length counts from the end.
    assert_eq!(file.seek(SeekFrom::End(-10)).unwrap(), whole.len() as u64 - 10);
    file.seek(SeekFrom::Start(1000)).unwrap();
    let mut middle = [0; 64];
    file.read_exact(&mut middle).unwrap();
    assert_eq!(middle, whole[1000..1064]);
    assert_eq!(server.asked.load(Ordering::Relaxed), asked + 1);

    // A short way on is read through, on the same answer.
    let asked = server.asked.load(Ordering::Relaxed);
    file.seek(SeekFrom::Current(5000)).unwrap();
    file.read_exact(&mut middle).unwrap();
    assert_eq!(middle, whole[6064..6128]);
    assert_eq!(server.asked.load(Ordering::Relaxed), asked);
}

#[test]
fn a_server_without_ranges_is_read_from_the_start() {
    let server = Server::start(false);
    let whole = std::fs::read(data("clip.mkv")).unwrap();
    let mut file = Ranged::new(agent(), &server.url("clip.mkv"));
    file.seek(SeekFrom::Start(2000)).unwrap();
    let mut some = [0; 32];
    file.read_exact(&mut some).unwrap();
    assert_eq!(some, whole[2000..2032]);
}

#[test]
fn a_missing_file_is_an_error() {
    let server = Server::start(true);
    let mut file = Ranged::new(agent(), &server.url("nothing.mkv"));
    let error = file.read(&mut [0; 8]).unwrap_err();
    assert!(error.to_string().contains("404"), "{error}");
}

// Was: a connection that broke was the end of the film to the engine, and what comes next played.
#[test]
fn a_connection_that_breaks_is_asked_for_again_from_where_it_stopped() {
    let server = Server::start(true);
    server.cut.store(1000, Ordering::Relaxed);
    let whole = std::fs::read(data("clip.mkv")).unwrap();
    let mut file = Ranged::new(agent(), &server.url("clip.mkv"));
    let mut read = vec![0; 3500];
    file.read_exact(&mut read).unwrap();
    assert!(read == whole[..3500]);
    assert!(server.asked.load(Ordering::Relaxed) >= 4);
    assert_eq!(file.trouble().said(), None);
}

#[test]
fn a_film_that_stays_away_says_so_after_a_few_tries() {
    let server = Server::start(true);
    server.gone_from.store(0, Ordering::Relaxed);
    let mut file = Ranged::new(agent(), &server.url("clip.mkv"));
    assert!(file.read(&mut [0; 8]).is_err());
    assert!(file.trouble().said().is_some());
    assert!(server.asked.load(Ordering::Relaxed) > AGAIN.len());
}

#[test]
fn a_playlist_is_known_by_its_type_or_name() {
    assert!(is_playlist(Some("application/vnd.apple.mpegurl"), "http://a/b"));
    assert!(is_playlist(Some("audio/x-mpegURL"), "http://a/b"));
    assert!(is_playlist(None, "http://a/b/index.m3u8?t=1"));
    assert!(!is_playlist(Some("video/mp4"), "http://a/b.mp4"));
}

#[test]
fn a_ladder_plays_its_best_rung() {
    let base = Url::parse("http://server/play/").unwrap();
    let ladder = b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000\nlow/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=5000000\nhigh/index.m3u8\n";
    let Ok(m3u8_rs::Playlist::MasterPlaylist(ladder)) = m3u8_rs::parse_playlist_res(ladder) else { panic!() };
    let best = ladder.variants.iter().max_by_key(|rung| rung.bandwidth).unwrap();
    assert_eq!(base.join(&best.uri).unwrap().as_str(), "http://server/play/high/index.m3u8");
}

#[test]
fn hls_is_the_init_and_the_segments_in_turn() {
    let server = Server::start(true);
    let playlist = Arc::new(Playlist::fetch(&agent(), &server.url("hls/index.m3u8")).unwrap());
    assert_eq!(playlist.segments.len(), 3);
    assert_eq!(playlist.total(), Some(6.0));
    assert_eq!(playlist.at(3.0), 1);
    assert_eq!(playlist.at(99.0), 2);
    assert!(playlist.init.as_ref().unwrap().as_str().ends_with("/hls/init.mp4"));

    let read = |name: &str| std::fs::read(data(&format!("hls/{name}"))).unwrap();
    let mut whole = read("init.mp4");
    whole.extend(read("seg0.m4s"));
    whole.extend(read("seg1.m4s"));
    whole.extend(read("seg2.m4s"));
    let mut stream = Hls::new(agent(), playlist.clone(), 0.0);
    let mut all = Vec::new();
    stream.read_to_end(&mut all).unwrap();
    assert!(all == whole, "{} bytes, not {}", all.len(), whole.len());

    // From the middle: the init, then the segment the time falls in.
    let mut stream = Hls::new(agent(), playlist, 2.5);
    assert_eq!(stream.starts_at(), 2.0);
    let mut later = read("init.mp4");
    later.extend(read("seg1.m4s"));
    later.extend(read("seg2.m4s"));
    let mut some = vec![0; 3000];
    stream.read_exact(&mut some).unwrap();
    assert!(some == later[..3000]);
    // Back into the init, and on into a later segment.
    stream.seek(SeekFrom::Start(10)).unwrap();
    stream.read_exact(&mut some[..10]).unwrap();
    assert_eq!(some[..10], later[10..20]);
    let far = later.len() as u64 - 50;
    stream.seek(SeekFrom::Start(far)).unwrap();
    let mut end = Vec::new();
    stream.read_to_end(&mut end).unwrap();
    assert_eq!(end, later[far as usize..]);
    assert!(stream.seek(SeekFrom::End(0)).is_err());
}

#[test]
fn a_stream_the_server_cant_make_is_said_at_once() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/index.m3u8", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            let body = r#"{"status":422,"code":"unplayable"}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 422 Unprocessable Entity\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let mut file = Ranged::new(agent(), &address);
    assert!(unplayable(&file.kind().unwrap_err().to_string()));
    assert!(unplayable(&Playlist::fetch(&agent(), &address).unwrap_err()));
}
