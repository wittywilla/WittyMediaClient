//! What this device is, and what its player can play.

#[cfg(target_vendor = "apple")]
use witty_client_api::types::HdrFormat;
use witty_client_api::types::{AudioSupport, PlaybackDevice, VideoSupport};

/// The names the server's contract gives.
pub const PLATFORM: &str = if cfg!(target_os = "tvos") {
    "tvos"
} else if cfg!(target_os = "ios") {
    "ios"
} else if cfg!(target_os = "android") {
    "android"
} else {
    "desktop"
};

/// What a person sees in the list of devices that are signed in.
pub fn name() -> &'static str {
    match std::env::consts::OS {
        "macos" => "WittyMediaClient on a Mac",
        "windows" => "WittyMediaClient on Windows",
        "linux" => "WittyMediaClient on Linux",
        "freebsd" => "WittyMediaClient on FreeBSD",
        "android" => "WittyMediaClient on Android",
        "ios" => "WittyMediaClient on an iPhone or iPad",
        "tvos" => "WittyMediaClient on an Apple TV",
        _ => "WittyMediaClient",
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn video(codec: &str, depth: i32, level: i32) -> VideoSupport {
    VideoSupport {
        codec: codec.into(),
        profiles: None,
        max_level: Some(level),
        max_bit_depth: Some(depth),
        max_width: None,
        max_height: None,
        max_frames_per_second: None,
        hdr: None,
    }
}

fn audio(codecs: &[&str], channels: i32) -> Vec<AudioSupport> {
    let support =
        |codec: &&str| AudioSupport { codec: (*codec).to_owned(), max_channels: Some(channels), passthrough: None };
    codecs.iter().map(support).collect()
}

/// What AVPlayer plays on every device that has iOS or tvOS 16, or a Mac of the same age.
#[cfg(target_vendor = "apple")]
pub fn plays() -> PlaybackDevice {
    let mut hevc = video("hevc", 10, 153);
    hevc.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    PlaybackDevice {
        containers: names(&["mp4", "mov", "m4v"]),
        video: vec![video("h264", 8, 52), hevc],
        audio: audio(&["aac", "ac3", "eac3", "alac", "mp3"], 8),
        subtitles: names(&["webvtt"]),
        hls: true,
    }
}

/// What every Android device has to play. Asking the device for more comes with Media3.
#[cfg(not(target_vendor = "apple"))]
pub fn plays() -> PlaybackDevice {
    PlaybackDevice {
        containers: names(&["mp4"]),
        video: vec![video("h264", 8, 41)],
        audio: audio(&["aac", "mp3"], 2),
        subtitles: Vec::new(),
        hls: true,
    }
}
