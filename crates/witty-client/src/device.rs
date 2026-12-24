//! What this device is, and what its player can play.

use witty_client_api::types::{
    AudioSupport, ContainerSupport, HdrFormat, PlaybackDevice, SubtitleSupport, VideoSupport,
};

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

/// What the one engine plays, the same on every device: WittyMediaPlayer's FFmpeg, with the decoders and containers its
/// build has (its scripts/ffmpeg-components.sh), decoded in software where there is no hardware for it. HDR10 and HLG
/// are drawn by the client's own tone-mapping. Every sound is mixed down to what the device plays. Subtitles are drawn
/// by the client, words and pictures (Blu-ray's PGS, DVD's and DVB's, DivX's XSUB) alike, so the server never burns
/// them in.
pub fn plays() -> PlaybackDevice {
    let mut hevc = video("hevc", 10, 186);
    hevc.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    let mut av1 = video("av1", 10, 23);
    av1.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    let mut vp9 = video("vp9", 10, 62);
    vp9.hdr = Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]);
    let mut picture = vec![
        video("h264", 10, 62),
        hevc,
        av1,
        vp9,
        video("vp8", 8, 0),
        video("mpeg2video", 8, 0),
        video("mpeg4", 8, 0),
        video("vc1", 8, 0),
        video("wmv3", 8, 0),
    ];
    // An iPhone, iPad or Apple TV that can't decode HEVC or AV1 in hardware isn't fast enough for it in software.
    picture.retain(|one| apple::decodes(&one.codec));
    PlaybackDevice {
        containers: containers(&["mkv", "webm", "mp4", "mov", "m4v", "avi", "ts", "m2ts", "mpeg", "ogg", "flv", "asf"]),
        video: picture,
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
        surround: apple::surround(),
        switch_audio: None,
        // The screen is told apart from the decoder when the player can ask.
        display: None,
    }
}

/// What only an iPhone, iPad or Apple TV is asked: everything else plays what is listed above.
#[cfg(not(any(target_os = "ios", target_os = "tvos")))]
mod apple {
    pub fn decodes(_codec: &str) -> bool {
        true
    }

    pub fn surround() -> Option<bool> {
        None
    }
}

#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod apple {
    use objc2_avf_audio::AVAudioSession;

    #[link(name = "VideoToolbox", kind = "framework")]
    unsafe extern "C" {
        /// A `Boolean` of CoreFoundation's.
        fn VTIsHardwareDecodeSupported(codec: u32) -> u8;
    }

    pub fn decodes(codec: &str) -> bool {
        let kind = match codec {
            "hevc" => *b"hvc1",
            "av1" => *b"av01",
            _ => return true,
        };
        // SAFETY: takes a codec's four letters and says yes or no.
        unsafe { VTIsHardwareDecodeSupported(u32::from_be_bytes(kind)) != 0 }
    }

    /// Whether what is converted should keep 5.1: the output now has six channels. On an Apple TV the session is also
    /// asked for all the output has (up to 7.1), which it doesn't give by itself.
    pub fn surround() -> Option<bool> {
        // SAFETY: the app's one audio session, which may be asked from any thread.
        let (session, most) = unsafe {
            let session = AVAudioSession::sharedInstance();
            let most = session.maximumOutputNumberOfChannels();
            (session, most)
        };
        #[cfg(target_os = "tvos")]
        if most > 2 {
            // SAFETY: no more than the session said the output has.
            if let Err(error) = unsafe { session.setPreferredOutputNumberOfChannels_error(most.min(8)) } {
                log::info!("The television's channels weren't taken: {error}");
            }
        }
        #[cfg(not(target_os = "tvos"))]
        let _ = session;
        (most >= 6).then_some(true)
    }
}
