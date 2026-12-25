//! The engine playing the made-up clips: from a file, from a server by ranges, and from the server's HLS. Every player
//! here is silent (`Player::silent`): nothing is ever heard.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::*;
use crate::remote::tests::Server;

fn clip() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/clip.mkv")
}

/// A silent player, and what its waker says.
fn player() -> (Player, mpsc::Receiver<()>) {
    let (send, woken) = mpsc::channel();
    let mut player = Player::silent();
    player.wake_with(Box::new(move || {
        let _ = send.send(());
    }));
    (player, woken)
}

/// Waits, woken by the player, until something holds.
fn until(woken: &mpsc::Receiver<()>, mut holds: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if holds() {
            return true;
        }
        let _ = woken.recv_timeout(Duration::from_millis(250));
    }
    holds()
}

#[test]
fn a_copy_plays_with_its_pictures_tracks_and_chapters() {
    let (mut player, woken) = player();
    let address = url::Url::from_file_path(clip()).unwrap();
    player.open(address.as_str(), 0.0).unwrap();
    assert!(until(&woken, || player.status().state == State::Playing && player.status().position > 0.3));
    assert!(until(&woken, || player.waiting()));
    let frame = player.frame().expect("a picture");
    assert_eq!((frame.width, frame.height), (160, 90));
    assert!(!player.waiting());

    let now = player.snapshot();
    assert!((now.duration.unwrap() - 3.0).abs() < 0.2, "{now:?}");
    assert_eq!(now.audio.len(), 1);
    assert!(now.audio[0].selected);
    assert_eq!(now.chapters.len(), 2);
    assert_eq!(now.chapters[1].title.as_deref(), Some("The End"));
    assert!((now.chapters[1].start - 1.5).abs() < 0.01);
    assert!(now.error.is_none());

    player.pause();
    assert!(until(&woken, || player.status().state == State::Paused));
    player.set_speed(1.5);
    assert_eq!(player.speed(), 1.5);
    player.mute(true);
    player.set_volume(0.4);
    assert_eq!(player.volume(), 0.4);
    player.stop();
    assert!(player.frame().is_none());
}

#[test]
fn a_file_plays_from_the_server_and_seeks() {
    let server = Server::start(true);
    let (mut player, woken) = player();
    player.open(&server.url("clip.mkv"), 1.0).unwrap();
    assert!(until(&woken, || player.status().state == State::Playing && player.status().position >= 1.0));
    player.seek(2.2);
    assert!(until(&woken, || player.status().position >= 2.2), "{:?}", player.status());
    assert!(until(&woken, || player.status().state == State::Ended));
}

#[test]
fn hls_plays_from_its_segments_and_seeks_across_them() {
    let server = Server::start(true);
    let (mut player, woken) = player();
    player.open(&server.url("hls/index.m3u8"), 2.5).unwrap();
    assert!(until(&woken, || player.status().state == State::Playing && player.status().position >= 2.5));
    let status = player.status();
    assert_eq!(status.duration, Some(6.0));
    assert!(status.position < 6.0, "{status:?}");
    assert!(until(&woken, || player.waiting()));
    assert!(player.frame().is_some());

    // Back into the first segment: a new stream from there.
    player.seek(0.5);
    assert!(until(&woken, || {
        let status = player.status();
        status.state == State::Playing && (0.5..2.0).contains(&status.position)
    }));
}

#[test]
fn what_cannot_be_played_says_why() {
    let server = Server::start(true);
    let (mut player, woken) = player();
    player.open(&server.url("nothing.mkv"), 0.0).unwrap();
    assert!(until(&woken, || player.status().state == State::Failed));
    assert!(player.snapshot().error.unwrap().contains("404"));
    assert!(player.open("not an address", 0.0).is_err());
}

// Was: a server that went away mid-film looked like the film's end, and what comes next played.
#[test]
fn a_film_whose_server_goes_away_has_failed_and_not_ended() {
    let server = Server::start(true);
    let half = std::fs::read(clip()).unwrap().len() / 2;
    server.gone_from.store(half, std::sync::atomic::Ordering::Relaxed);
    let (mut player, woken) = player();
    player.open(&server.url("clip.mkv"), 0.0).unwrap();
    assert!(until(&woken, || matches!(player.status().state, State::Failed | State::Ended)));
    let now = player.snapshot();
    assert_eq!(now.state, State::Failed, "{now:?}");
    assert!(now.error.is_some(), "{now:?}");
}

// Was: the engine's own words for a read that failed, which say nothing of the server.
#[test]
fn a_part_the_server_could_not_make_says_what_it_answered() {
    let server = Server::start(true);
    let (mut player, woken) = player();
    player.open(&server.url("broken/index.m3u8"), 0.0).unwrap();
    assert!(until(&woken, || player.status().state == State::Failed));
    let error = player.snapshot().error.unwrap();
    assert!(error.contains("500 for a part of the movie"), "{error}");
}
