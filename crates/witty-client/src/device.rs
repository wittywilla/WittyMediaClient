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
} else if cfg!(any(target_os = "ios", target_os = "visionos")) {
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
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    {
        static NAMED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        NAMED.get_or_init(|| called(&apple::own_name().unwrap_or_default()))
    }
    #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
    match std::env::consts::OS {
        "macos" => "WittyMediaClient on a Mac",
        "windows" => "WittyMediaClient on Windows",
        "linux" => "WittyMediaClient on Linux",
        "freebsd" => "WittyMediaClient on FreeBSD",
        "android" => "WittyMediaClient on Android",
        _ => "WittyMediaClient",
    }
}

/// How an Apple device is listed, from what the system calls it: its kind, or the name its owner gave it.
#[cfg(any(test, target_os = "ios", target_os = "visionos", target_os = "tvos"))]
fn called(own: &str) -> String {
    let own: String = own.chars().filter(|c| !c.is_control()).take(40).collect();
    let on = match own.trim() {
        "" => "an Apple device".to_owned(),
        kind @ ("iPhone" | "iPad" | "Apple TV" | "Apple Vision Pro") => format!("an {kind}"),
        name => name.to_owned(),
    };
    format!("WittyMediaClient on {on}")
}

/// Whether something that takes longer to get to a button is in use: VoiceOver or Switch Control.
pub fn assisted() -> bool {
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    return apple::assisted();
    #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
    false
}

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
mod apple {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_foundation::NSString;

    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        fn UIAccessibilityIsVoiceOverRunning() -> Bool;
        fn UIAccessibilityIsSwitchControlRunning() -> Bool;
    }

    pub fn assisted() -> bool {
        // SAFETY: UIKit's own questions, which take nothing and answer yes or no.
        unsafe { UIAccessibilityIsVoiceOverRunning().as_bool() || UIAccessibilityIsSwitchControlRunning().as_bool() }
    }

    /// `UIDevice.name`: "iPad" and the like, or the owner's own name where the system gives it.
    pub fn own_name() -> Option<String> {
        let device = AnyClass::get(c"UIDevice")?;
        // SAFETY: UIKit's own class method and property, which only reads.
        unsafe {
            let device: Retained<AnyObject> = msg_send![device, currentDevice];
            let name: Retained<NSString> = msg_send![&*device, name];
            Some(name.to_string())
        }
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

/// What can be handed to the system's player and on to a television: MP4 and HLS, with H.264 or HEVC, and the sound
/// every Apple TV takes.
pub fn for_airplay() -> PlaybackDevice {
    PlaybackDevice {
        containers: containers(&["mp4", "mov", "m4v"]),
        video: vec![video("h264", 8, 52), video("hevc", 10, 0)],
        audio: audio(&["aac", "ac3", "eac3"], 8),
        subtitles: Vec::new(),
        hls: true,
        ..plays()
    }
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

/// A Fire TV's own decoders play the picture; FFmpeg reads the files, and decodes the sounds the system can't. What
/// its decoders haven't got (VC-1, WMV) the server converts.
fn vega() -> PlaybackDevice {
    let hdr = |codec: &str, level: i32| VideoSupport {
        hdr: Some(vec![HdrFormat::Hdr10, HdrFormat::Hlg]),
        ..video(codec, 10, level)
    };
    let mpeg4 = VideoSupport {
        modes: Some(vec![VideoMode { width: 1920, height: 1080, frames_per_second: None }]),
        ..video("mpeg4", 8, 0)
    };
    let mut all = engine();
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

/// What this device's player can play: what the engine plays everywhere, on Android held to what the system says of the
/// device's decoders, screen and sound, and on Vega to what a Fire TV has.
pub fn plays() -> PlaybackDevice {
    if cfg!(vega) {
        return vega();
    }
    #[cfg(target_os = "android")]
    if let Some(found) = found::this_device() {
        return found::fitted(engine(), found, cfg!(target_arch = "arm"));
    }
    engine()
}

/// What the one engine plays, the same on every device: WittyMediaPlayer's FFmpeg, with the decoders and containers its
/// build has (its scripts/ffmpeg-components.sh), decoded in software where there is no hardware for it. HDR10 and HLG
/// are drawn by the client's own tone-mapping. Every sound is mixed down to what the device plays. Subtitles are drawn
/// by the client, words and pictures (Blu-ray's PGS, DVD's and DVB's, DivX's XSUB) alike, so the server never burns
/// them in.
fn engine() -> PlaybackDevice {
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
#[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
mod apple {
    pub fn decodes(_codec: &str) -> bool {
        true
    }

    pub fn surround() -> Option<bool> {
        None
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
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

/// Android's own account of the device (`Caps.java`), and what is left of the engine's list after it.
#[cfg(any(target_os = "android", test))]
mod found {
    use serde::Deserialize;
    use witty_client_api::types::{DisplaySupport, HdrFormat, PlaybackDevice, VideoMode};

    /// What `Caps.java` says. A part the system couldn't answer is left out.
    #[derive(Debug, Default, Deserialize)]
    #[serde(default)]
    pub struct Found {
        /// Only the codecs that have a hardware decoder. `None` when the decoders couldn't be asked.
        video: Option<Vec<Decoder>>,
        /// The screen's largest mode, long side first.
        width: i32,
        height: i32,
        hdr10plus: bool,
        channels: i32,
    }

    #[derive(Debug, Default, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Decoder {
        codec: String,
        width: i32,
        height: i32,
        fps: i32,
        /// As FFmpeg numbers it, or 0.
        level: i32,
        ten_bit: bool,
    }

    /// Asked once. `None`, and asked again next time, when the system can't be reached.
    #[cfg(target_os = "android")]
    pub fn this_device() -> Option<&'static Found> {
        static FOUND: std::sync::OnceLock<Found> = std::sync::OnceLock::new();
        if let Some(found) = FOUND.get() {
            return Some(found);
        }
        let said = crate::system::android::capabilities()?;
        let found = serde_json::from_str(&said)
            .map_err(|error| log::warn!("What the device plays couldn't be read: {error}"))
            .ok()?;
        Some(FOUND.get_or_init(|| found))
    }

    /// Without a hardware decoder that does better, a codec is decoded in software: up to 1080p in 8 bits, and on a
    /// 32-bit ARM device up to 720p for the codecs that are heavy to decode.
    pub fn fitted(mut device: PlaybackDevice, found: &Found, weak: bool) -> PlaybackDevice {
        if let Some(decoders) = &found.video {
            for video in &mut device.video {
                let hardware = decoders.iter().find(|one| one.codec == video.codec);
                let heavy = matches!(video.codec.as_str(), "hevc" | "av1" | "vp9");
                let (width, height) = if weak && heavy { (1280, 720) } else { (1920, 1080) };
                let mut modes = vec![VideoMode { width, height, frames_per_second: None }];
                if let Some(one) = hardware.filter(|one| one.width > 0 && one.height > 0) {
                    modes.push(VideoMode {
                        width: one.width,
                        height: one.height,
                        frames_per_second: (one.fps > 0).then_some(one.fps),
                    });
                }
                video.modes = Some(modes);
                let ten_bit = hardware.is_some_and(|one| one.ten_bit);
                video.max_bit_depth = Some(if ten_bit { 10 } else { 8 });
                if !ten_bit {
                    video.hdr = None;
                }
                // Files are often marked with a higher level than their size needs, so a decoder's level never goes
                // under what such files carry. The sizes above are what hold them back.
                let usual = match video.codec.as_str() {
                    "h264" | "vp9" => 51,
                    "hevc" => 153,
                    "av1" => 13,
                    _ => 0,
                };
                video.max_level = hardware.filter(|one| one.level > 0 && usual > 0).map(|one| one.level.max(usual));
            }
        }
        if found.width > 0 && found.height > 0 {
            // HDR10 and HLG are tone-mapped here for a screen that hasn't got them, so they are never left to the
            // server. A screen under 1080p still plays a 1080p picture well.
            let mut hdr = vec![HdrFormat::Hdr10, HdrFormat::Hlg];
            if found.hdr10plus {
                hdr.push(HdrFormat::Hdr10plus);
            }
            device.display = Some(DisplaySupport {
                width: Some(found.width.max(1920)),
                height: Some(found.height.max(1080)),
                frames_per_second: None,
                hdr: Some(hdr),
            });
        }
        // Converted sound stays 5.1 where the way out has the speakers for it. What is decoded here is mixed down.
        device.surround = (found.channels >= 6).then_some(true);
        device
    }

    #[cfg(test)]
    mod tests {
    #[test]
    fn an_apple_device_is_listed_by_its_kind_or_its_own_name() {
        assert_eq!(super::called("iPad"), "WittyMediaClient on an iPad");
        assert_eq!(super::called("Apple Vision Pro"), "WittyMediaClient on an Apple Vision Pro");
        assert_eq!(super::called("Living Room"), "WittyMediaClient on Living Room");
        assert_eq!(super::called(""), "WittyMediaClient on an Apple device");
    }

        use super::*;

        #[test]
        fn software_is_the_floor_and_hardware_raises_it() {
            let said = r#"{"video":[{"codec":"hevc","width":3840,"height":2160,"fps":60,"level":150,"tenBit":true}],
                "width":1280,"height":720,"channels":8}"#;
            let found: Found = serde_json::from_str(said).unwrap();
            let device = fitted(super::super::engine(), &found, false);
            let of = |codec: &str| device.video.iter().find(|one| one.codec == codec).unwrap();
            assert_eq!(of("hevc").max_bit_depth, Some(10));
            assert_eq!(of("hevc").max_level, Some(153));
            assert_eq!(of("hevc").modes.as_ref().map(Vec::len), Some(2));
            assert_eq!(of("av1").max_bit_depth, Some(8));
            assert_eq!(of("av1").max_level, None);
            assert_eq!(device.display.and_then(|screen| screen.height), Some(1080));
            assert_eq!(device.surround, Some(true));
        }
    }
}
