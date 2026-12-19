//! The one engine, `wmp-media`, as the app's [`Engine`]. The engine decodes and plays; how the picture sits and what the
//! subtitles look like are drawn by the client from what is kept here, so they are the same on every platform.

use witty_paint::{Eyes, Fit as Drawn, Hdr, Overlay, Pixels, Placement, Planes, Primaries, Transfer, Video};
use witty_player::Player;

use super::{
    Aspect, Chapter, Cue, Engine, Features, Fit, Kind, Picture, Snapshot, Stats, Status, SubtitleLook, ThreeD, Track,
};

pub struct Wmp {
    player: Player,
    picture: Picture,
    three_d: ThreeD,
    look: SubtitleLook,
    /// The snapshot last read by [`Engine::changed`].
    seen: Option<Snapshot>,
    /// The subtitles that are pictures, as the last frame was drawn with them.
    overlays: Vec<Overlay>,
}

impl Wmp {
    pub fn new(player: Player) -> Self {
        Self {
            player,
            picture: Picture { fit: Fit::Whole, zoom: 100, aspect: Aspect::Auto },
            three_d: ThreeD::Stored,
            look: SubtitleLook::default(),
            seen: None,
            overlays: Vec::new(),
        }
    }

    /// How the subtitles are to look, as last chosen.
    pub fn look(&self) -> SubtitleLook {
        self.look
    }
}

/// Where a frame's part goes, from what the viewer chose. `whole` is the shape of the whole frame.
pub fn placement(picture: Picture, three_d: ThreeD, whole: f32) -> Placement {
    // Red and cyan mix a pair stored side by side or over-under. Which it is the file doesn't say: a frame narrower
    // than about square holds two eyes over each other (full over-under), anything else two side by side (full or half).
    let pair = if whole < 1.2 { Eyes::OverUnder } else { Eyes::SideBySide };
    let anaglyph = (three_d == ThreeD::Anaglyph).then_some(pair);
    // One eye of a 3D picture is half of it, shown in the shape of the whole: a half-width or half-height pair. The
    // mixed red and cyan picture is drawn into the left eye's half.
    let (source, half) = match (three_d, anaglyph) {
        (ThreeD::SideBySide, _) | (_, Some(Eyes::SideBySide)) => ([0.0, 0.0, 0.5, 1.0], true),
        (ThreeD::OverUnder, _) | (_, Some(Eyes::OverUnder)) => ([0.0, 0.0, 1.0, 0.5], true),
        (ThreeD::Stored | ThreeD::Anaglyph | ThreeD::Flat, None) => ([0.0, 0.0, 1.0, 1.0], false),
    };
    let shape = match picture.aspect {
        // TODO(WittyMediaPlayer #42, not merged yet): an anamorphic file's display shape. When `VideoFrame::sar` lands,
        // Auto is the frame's width times its sample aspect over its height (and a 3D half keeps that shape).
        Aspect::Auto => None,
        Aspect::Square => Some(4.0 / 3.0),
        Aspect::Wide => Some(16.0 / 9.0),
        Aspect::Cinema => Some(21.0 / 9.0),
    };
    Placement {
        source,
        shape: shape.or(half.then_some(whole)),
        fit: match picture.fit {
            Fit::Whole => Drawn::Contain,
            Fit::Fill => Drawn::Cover,
            Fit::Stretch => Drawn::Stretch,
        },
        zoom: f32::from(picture.zoom.max(1)) / 100.0,
        anaglyph,
    }
}

impl Engine for Wmp {
    fn features(&self) -> Features {
        Features { picture: true, subtitle_look: true, three_d: true, disc_menu: false, buffered: true }
    }

    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        self.seen = None;
        self.player.open(url, start)
    }

    fn stop(&mut self) {
        self.player.stop();
    }

    fn status(&self) -> Status {
        self.player.status()
    }

    fn snapshot(&self) -> Snapshot {
        self.player.snapshot()
    }

    fn changed(&mut self) -> bool {
        let now = self.player.snapshot();
        let changed = self.seen.as_ref() != Some(&now);
        self.seen = Some(now);
        changed
    }

    fn play(&mut self) {
        self.player.play();
    }

    fn pause(&mut self) {
        self.player.pause();
    }

    fn seek(&mut self, seconds: f64) {
        self.player.seek(seconds);
    }

    fn mute(&mut self, muted: bool) {
        self.player.mute(muted);
    }

    fn tracks(&self, kind: Kind) -> Vec<Track> {
        self.player.tracks(kind)
    }

    fn select(&mut self, kind: Kind, track: Option<i64>) {
        self.player.select(kind, track);
    }

    fn speed(&self) -> f64 {
        self.player.speed()
    }

    fn set_speed(&mut self, speed: f64) {
        self.player.set_speed(speed);
    }

    fn volume(&self) -> f64 {
        self.player.volume()
    }

    fn set_volume(&mut self, volume: f64) {
        self.player.set_volume(volume);
    }

    fn chapters(&self) -> Vec<Chapter> {
        self.player.chapters()
    }

    fn wake_with(&mut self, wake: Box<dyn Fn() + Send + Sync>) {
        self.player.wake_with(wake);
    }

    fn waiting(&self) -> bool {
        self.player.waiting()
    }

    fn frame(&mut self) -> Option<Video<'_>> {
        let (picture, three_d) = (self.picture, self.three_d);
        // The picture subtitles showing now, drawn over the frame by the painter.
        self.overlays = self
            .player
            .cues()
            .into_iter()
            .filter_map(|cue| {
                let image = cue.image?;
                // The cue's number, and which picture it is, so a new film's first cue isn't taken for the last one's.
                let key = cue.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ std::sync::Arc::as_ptr(&image.rgba) as u64;
                Some(Overlay { width: image.width, height: image.height, rgba: image.rgba, rect: image.rect, key })
            })
            .collect();
        let frame = self.player.frame()?;
        let placement = placement(picture, three_d, frame.width as f32 / frame.height.max(1) as f32);
        fn planes(planes: &witty_player::Planes) -> Planes<'_> {
            let witty_player::Planes { y, y_stride, uv, uv_stride } = planes;
            Planes { y, y_stride: *y_stride, uv, uv_stride: *uv_stride }
        }
        Some(Video {
            width: frame.width,
            height: frame.height,
            pixels: match &frame.pixels {
                witty_player::Pixels::Rgba(rgba) => Pixels::Rgba(rgba),
                witty_player::Pixels::Nv12(two) => Pixels::Nv12(planes(two)),
                witty_player::Pixels::P010(two) => Pixels::P010(planes(two)),
            },
            hdr: frame.hdr.map(|hdr| Hdr {
                transfer: match hdr.transfer {
                    witty_player::Transfer::Pq => Transfer::Pq,
                    witty_player::Transfer::Hlg => Transfer::Hlg,
                },
                primaries: match hdr.primaries {
                    witty_player::Primaries::Bt2020 => Primaries::Bt2020,
                },
                peak_nits: hdr.peak_nits,
            }),
            full_range: frame.full_range,
            serial: frame.serial,
            placement,
            subtitles: &self.overlays,
        })
    }

    fn cues(&self) -> Vec<Cue> {
        self.player
            .cues()
            .into_iter()
            .filter_map(|cue| match cue.image {
                Some(image) => Some(Cue::Picture {
                    width: image.width,
                    height: image.height,
                    rgba: image.rgba,
                    rect: image.rect,
                    id: cue.id,
                }),
                None => Some(cue.text.trim().to_owned()).filter(|words| !words.is_empty()).map(Cue::Words),
            })
            .collect()
    }

    fn stats(&self) -> Option<Stats> {
        let stats = self.player.stats();
        Some(Stats {
            shown: stats.frames_shown,
            dropped: stats.frames_dropped,
            width: stats.width,
            height: stats.height,
            video_codec: stats.video_codec,
            audio_codec: stats.audio_codec,
            hardware: stats.hw_decode,
            hardware_note: stats.hw_note,
        })
    }

    fn set_picture(&mut self, picture: Picture) -> bool {
        self.picture = picture;
        true
    }

    fn set_subtitle_look(&mut self, look: SubtitleLook) -> bool {
        self.look = look;
        true
    }

    fn set_three_d(&mut self, mode: ThreeD) -> bool {
        // Every way is drawn: one eye by the placement, red and cyan by the painter's shader.
        self.three_d = mode;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_chosen_places_the_picture() {
        let plain = Picture { fit: Fit::Whole, zoom: 100, aspect: Aspect::Auto };
        assert_eq!(placement(plain, ThreeD::Stored, 2.0), Placement::default());
        let eye = placement(Picture { fit: Fit::Fill, zoom: 150, aspect: Aspect::Auto }, ThreeD::SideBySide, 2.0);
        assert_eq!((eye.source, eye.shape), ([0.0, 0.0, 0.5, 1.0], Some(2.0)));
        assert_eq!((eye.fit, eye.zoom), (Drawn::Cover, 1.5));
        let wide = placement(Picture { aspect: Aspect::Wide, ..plain }, ThreeD::OverUnder, 2.0);
        assert_eq!((wide.source, wide.shape), ([0.0, 0.0, 1.0, 0.5], Some(16.0 / 9.0)));
        assert_eq!(wide.anaglyph, None);
    }

    // Was: red and cyan were refused, and the picture shown as stored.
    #[test]
    fn red_and_cyan_mix_the_pair_into_one_eye() {
        let plain = Picture { fit: Fit::Whole, zoom: 100, aspect: Aspect::Auto };
        let wide = placement(plain, ThreeD::Anaglyph, 32.0 / 9.0);
        assert_eq!(
            (wide.source, wide.shape, wide.anaglyph),
            ([0.0, 0.0, 0.5, 1.0], Some(32.0 / 9.0), Some(Eyes::SideBySide))
        );
        let half = placement(plain, ThreeD::Anaglyph, 16.0 / 9.0);
        assert_eq!(half.anaglyph, Some(Eyes::SideBySide), "half side by side has the shape of an ordinary film");
        let tall = placement(plain, ThreeD::Anaglyph, 1920.0 / 2160.0);
        assert_eq!((tall.source, tall.anaglyph), ([0.0, 0.0, 1.0, 0.5], Some(Eyes::OverUnder)));
    }
}
