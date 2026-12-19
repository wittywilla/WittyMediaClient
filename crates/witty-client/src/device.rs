//! What this device is, and what its player can play.

#[cfg(target_vendor = "apple")]
use witty_client_api::types::HdrFormat;
#[cfg(target_vendor = "apple")]
use witty_client_api::types::SubtitleSupport;
use witty_client_api::types::{AudioSupport, ContainerSupport, PlaybackDevice, VideoSupport};

/// The name the server's contract gives this system. Android on a television is a platform of its own.
pub fn platform(tv: bool) -> &'static str {
    if cfg!(target_os = "android") && tv { "androidtv" } else { PLATFORM }
}

const PLATFORM: &str = if cfg!(target_os = "tvos") {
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

fn containers(list: &[&str]) -> Vec<ContainerSupport> {
    list.iter()
        .map(|name| ContainerSupport { name: (*name).to_owned(), video_codecs: None, audio_codecs: None })
        .collect()
}

#[cfg(target_vendor = "apple")]
fn subtitles(list: &[&str]) -> Vec<SubtitleSupport> {
    list.iter()
        .map(|format| SubtitleSupport {
            format: (*format).to_owned(),
            styled: Some(false),
            embedded: None,
            sidecar: None,
            hls: None,
        })
        .collect()
}

fn video(codec: &str, depth: i32, level: i32) -> VideoSupport {
    VideoSupport {
        codec: codec.into(),
        profiles: None,
        max_level: Some(level),
        max_bit_depth: Some(depth),
        modes: None,
        interlaced: Some(false),
        codec_tags: None,
        dolby_vision_profiles: None,
        hdr: None,
    }
}

fn audio(codecs: &[&str], channels: i32) -> Vec<AudioSupport> {
    let support = |codec: &&str| AudioSupport {
        codec: (*codec).to_owned(),
        decodes: None,
        passthrough: None,
        max_channels: Some(channels),
        max_sample_rate: Some(48_000),
        max_bit_depth: None,
        objects: None,
    };
    codecs.iter().map(support).collect()
}

/// What AVPlayer plays on every device that has iOS or tvOS 16, or a Mac of the same age.
#[cfg(target_vendor = "apple")]
pub fn plays() -> PlaybackDevice {
    let mut hevc = video("hevc", 10, 153);
    hevc.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    PlaybackDevice {
        containers: containers(&["mp4", "mov", "m4v"]),
        video: vec![video("h264", 8, 52), hevc],
        audio: audio(&["aac", "ac3", "eac3", "alac", "mp3"], 8),
        subtitles: subtitles(&["webvtt"]),
        hls: true,
        surround: None,
        switch_audio: None,
        // The screen is told apart from the decoder when the player can ask.
        display: None,
    }
}

/// What every Android device has to play. Asking the device for more comes with Media3.
#[cfg(not(target_vendor = "apple"))]
pub fn plays() -> PlaybackDevice {
    PlaybackDevice {
        containers: containers(&["mp4"]),
        video: vec![video("h264", 8, 41)],
        audio: audio(&["aac", "mp3"], 2),
        subtitles: Vec::new(),
        hls: true,
        surround: None,
        switch_audio: None,
        // The screen is told apart from the decoder when the player can ask.
        display: None,
    }
}
