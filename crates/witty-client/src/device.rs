//! What this device is, and what its player can play.

use witty_client_api::types::{
    AudioSupport, ContainerSupport, HdrFormat, PlaybackDevice, SubtitleSupport, VideoMode, VideoSupport,
};

/// The name the server's contract gives this system. Android on a television is a platform of its own.
pub fn platform(tv: bool) -> &'static str {
    if cfg!(target_os = "android") && tv { "androidtv" } else { PLATFORM }
}

const PLATFORM: &str = if cfg!(vega) {
    "firetv"
} else if cfg!(target_os = "tvos") {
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
    if cfg!(vega) {
        return "WittyMediaClient on Fire TV";
    }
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
        max_level: (level > 0).then_some(level),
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

/// What this device plays.
pub fn plays() -> PlaybackDevice {
    if cfg!(vega) { vega_plays() } else { engine_plays() }
}

/// A Fire TV's own decoders play the picture; FFmpeg reads the files, and decodes the sounds the system can't. What
/// its decoders haven't got (VC-1, WMV) the server converts.
fn vega_plays() -> PlaybackDevice {
    let hdr = |codec: &str, level: i32| VideoSupport {
        hdr: Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]),
        ..video(codec, 10, level)
    };
    let mpeg4 = VideoSupport {
        modes: Some(vec![VideoMode { width: 1920, height: 1080, frames_per_second: None }]),
        ..video("mpeg4", 8, 0)
    };
    let mut all = engine_plays();
    all.video = vec![
        video("h264", 8, 52),
        hdr("hevc", 153),
        hdr("av1", 13),
        hdr("vp9", 51),
        video("vp8", 8, 0),
        video("mpeg2video", 8, 0),
        mpeg4,
    ];
    for sound in &mut all.audio {
        sound.max_channels = Some(if matches!(sound.codec.as_str(), "ac3" | "eac3") { 8 } else { 6 });
    }
    all
}

/// What the one engine plays, the same on every device: WittyMediaPlayer's FFmpeg, with the decoders and containers its
/// build has (its scripts/ffmpeg-components.sh), decoded in software where there is no hardware for it. HDR10 and HLG
/// are drawn by the client's own tone-mapping. Every sound is mixed down to what the device plays. Subtitles are drawn
/// by the client, words and pictures (Blu-ray's PGS, DVD's and DVB's, DivX's XSUB) alike, so the server never burns
/// them in.
fn engine_plays() -> PlaybackDevice {
    let mut hevc = video("hevc", 10, 186);
    hevc.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    let mut av1 = video("av1", 10, 23);
    av1.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    let mut vp9 = video("vp9", 10, 62);
    vp9.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    PlaybackDevice {
        containers: containers(&["mkv", "webm", "mp4", "mov", "m4v", "avi", "ts", "m2ts", "mpeg", "ogg", "flv", "asf"]),
        video: vec![
            video("h264", 10, 62),
            hevc,
            av1,
            vp9,
            video("vp8", 8, 0),
            video("mpeg2video", 8, 0),
            video("mpeg4", 8, 0),
            video("vc1", 8, 0),
            video("wmv3", 8, 0),
        ],
        audio: audio(
            &[
                "aac", "ac3", "eac3", "dts", "truehd", "mp3", "mp2", "flac", "alac", "opus", "vorbis", "pcm", "wmav2",
                "wmapro",
            ],
            8,
        ),
        subtitles: subtitles(&[
            "subrip",
            "ass",
            "webvtt",
            "mov_text",
            "hdmv_pgs_subtitle",
            "dvd_subtitle",
            "dvb_subtitle",
            "xsub",
        ]),
        hls: true,
        surround: None,
        switch_audio: None,
        // The screen is told apart from the decoder when the player can ask.
        display: None,
    }
}
