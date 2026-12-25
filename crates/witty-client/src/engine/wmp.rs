//! The one engine, `wmp-media`, as the app's [`Engine`]. The engine decodes and plays; how the picture sits and what the
//! subtitles look like are drawn by the client from what is kept here, so they are the same on every platform.

use witty_paint::{Eyes, Fit as Drawn, Hdr, Overlay, Pixels, Placement, Planes, Primaries, Transfer, Video};
use witty_player::{Film, Player};

use super::{
    Aspect, Chapter, Cue, Engine, Features, Fit, Kind, LiveStart, LiveWindow, Picture, Snapshot, Stats, Status,
    SubtitleLook, ThreeD, Track,
};
use crate::system::Range;

pub struct Wmp {
    player: Player,
    picture: Picture,
    three_d: ThreeD,
    look: SubtitleLook,
    /// The snapshot last read by [`Engine::changed`].
    seen: Option<Snapshot>,
    /// The subtitles that are pictures, as the last frame was drawn with them.
    overlays: Vec<Overlay>,
    /// The film a television's own player shows, as the last frame was of one.
    shown: Option<Elsewhere>,
    /// The last frame, when it is in the graphics card's memory.
    #[cfg(target_vendor = "apple")]
    held: Option<crate::system::surface::Surface>,
    /// The range of the frame last handed over.
    range: Range,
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
            shown: None,
            #[cfg(target_vendor = "apple")]
            held: None,
            range: Range::Sdr,
        }
    }

    /// How the subtitles are to look, as last chosen.
    pub fn look(&self) -> SubtitleLook {
        self.look
    }
}

/// A film that is shown under the window, not drawn in it.
#[derive(Debug)]
struct Elsewhere(std::sync::Arc<dyn Film>);

impl witty_paint::Under for Elsewhere {
    fn at(&self, frame: [f32; 4]) {
        self.0.place(frame);
    }
}

/// A frame narrower than this holds two whole pictures over each other.
const FULL_OVER_UNDER: f32 = 1.2;
/// A frame wider than this holds two whole pictures side by side (the widest film is about 2.4).
const FULL_SIDE_BY_SIDE: f32 = 2.6;

/// Where a frame's part goes, from what the viewer chose. `size` is the frame's in pixels, and `sample` the shape of
/// one of them (width over height): not square in anamorphic video, such as a DVD's.
pub fn placement(picture: Picture, three_d: ThreeD, size: (u32, u32), sample: (u32, u32)) -> Placement {
    let stored = size.0 as f32 / size.1.max(1) as f32;
    let square = sample.0 == sample.1 || sample.0 == 0 || sample.1 == 0;
    let whole = if square { stored } else { stored * sample.0 as f32 / sample.1 as f32 };
    // Red and cyan mix a pair stored side by side or over-under. Which it is the file doesn't say: a frame narrower
    // than about square holds two eyes over each other (full over-under), anything else two side by side (full or half).
    let pair = if whole < FULL_OVER_UNDER { Eyes::OverUnder } else { Eyes::SideBySide };
    let anaglyph = (three_d == ThreeD::Anaglyph).then_some(pair);
    // One eye of a 3D picture is half of the frame. A pair squeezed into one picture's frame is shown in the shape of the
    // whole; a pair of whole pictures, in the shape of its half. The mixed red and cyan picture is drawn into the left
    // eye's half.
    let (source, eye) = match (three_d, anaglyph) {
        (ThreeD::SideBySide, _) | (_, Some(Eyes::SideBySide)) => {
            ([0.0, 0.0, 0.5, 1.0], Some(if whole > FULL_SIDE_BY_SIDE { whole / 2.0 } else { whole }))
        }
        (ThreeD::OverUnder, _) | (_, Some(Eyes::OverUnder)) => {
            ([0.0, 0.0, 1.0, 0.5], Some(if whole < FULL_OVER_UNDER { whole * 2.0 } else { whole }))
        }
        (ThreeD::Stored | ThreeD::Anaglyph | ThreeD::Flat, None) => ([0.0, 0.0, 1.0, 1.0], None),
    };
    let shape = match picture.aspect {
        Aspect::Auto => eye.or((!square).then_some(whole)),
        Aspect::Square => Some(4.0 / 3.0),
        Aspect::Wide => Some(16.0 / 9.0),
        Aspect::Cinema => Some(21.0 / 9.0),
    };
    Placement {
        source,
        shape,
        fit: match picture.fit {
            Fit::Whole => Drawn::Contain,
            Fit::Fill => Drawn::Cover,
            Fit::Stretch => Drawn::Stretch,
        },
        zoom: f32::from(picture.zoom.max(1)) / 100.0,
        anaglyph,
        effects: None,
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

    fn open_live(&mut self, url: &str, from: LiveStart) -> Result<(), String> {
        self.seen = None;
        self.player.open_live(url, from)
    }

    fn sign_in(&mut self, sign_in: Option<(&str, &str)>) {
        self.player.sign_in(sign_in);
    }

    fn live(&self) -> Option<LiveWindow> {
        self.player.live()
    }

    fn stop(&mut self) {
        self.player.stop();
    }

    fn seen(&mut self, seen: bool) {
        self.player.seen(seen);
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

    fn step_frame(&mut self, forward: bool) {
        self.player.step_frame(forward);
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

    fn set_equalizer(&mut self, equalizer: Option<witty_player::Equalizer>) {
        self.player.set_equalizer(equalizer);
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
        let placement = placement(picture, three_d, (frame.width, frame.height), frame.sar);
        self.range = match frame.hdr.map(|hdr| hdr.transfer) {
            None => Range::Sdr,
            Some(witty_player::Transfer::Pq) => Range::Pq,
            Some(witty_player::Transfer::Hlg) => Range::Hlg,
        };
        self.shown = match &frame.pixels {
            witty_player::Pixels::Elsewhere(film) => Some(Elsewhere(film.clone())),
            _ => None,
        };
        #[cfg(target_vendor = "apple")]
        {
            self.held = crate::system::surface::Surface::of(frame);
        }
        #[cfg(target_vendor = "apple")]
        let held = self.held.as_ref().map(|held| Pixels::Held(held));
        #[cfg(not(target_vendor = "apple"))]
        let held = None;
        fn planes(planes: &witty_player::Planes) -> Planes<'_> {
            let witty_player::Planes { y, y_stride, uv, uv_stride } = planes;
            Planes { y, y_stride: *y_stride, uv, uv_stride: *uv_stride }
        }
        Some(Video {
            width: frame.width,
            height: frame.height,
            pixels: match &frame.pixels {
                _ if let Some(held) = held => held,
                // `shown` was set from the same frame above.
                witty_player::Pixels::Elsewhere(_) => match &self.shown {
                    Some(shown) => Pixels::Under(shown),
                    None => Pixels::Rgba(&[]),
                },
                witty_player::Pixels::Rgba(rgba) => Pixels::Rgba(rgba),
                witty_player::Pixels::Nv12(two) => Pixels::Nv12(planes(two)),
                witty_player::Pixels::P010(two) => Pixels::P010(planes(two)),
                // Only with a renderer of the device's own, which the app gives the player none of.
                witty_player::Pixels::Elsewhere(_) => return None,
            },
            // What the frame itself says, as the player read it (standard definition is not HD's matrix).
            matrix: match frame.matrix {
                witty_player::Matrix::Bt601 => witty_paint::Matrix::Bt601,
                witty_player::Matrix::Bt709 => witty_paint::Matrix::Bt709,
                witty_player::Matrix::Bt2020 => witty_paint::Matrix::Bt2020,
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

    fn range(&self) -> Range {
        self.range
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

    const PLAIN: Picture = Picture { fit: Fit::Whole, zoom: 100, aspect: Aspect::Auto };
    const SQUARE: (u32, u32) = (1, 1);

    #[test]
    fn what_was_chosen_places_the_picture() {
        let size = (2000, 1000);
        assert_eq!(placement(PLAIN, ThreeD::Stored, size, SQUARE), Placement::default());
        let filled = Picture { fit: Fit::Fill, zoom: 150, aspect: Aspect::Auto };
        let eye = placement(filled, ThreeD::SideBySide, size, SQUARE);
        assert_eq!((eye.source, eye.shape), ([0.0, 0.0, 0.5, 1.0], Some(2.0)));
        assert_eq!((eye.fit, eye.zoom), (Drawn::Cover, 1.5));
        let wide = placement(Picture { aspect: Aspect::Wide, ..PLAIN }, ThreeD::OverUnder, size, SQUARE);
        assert_eq!((wide.source, wide.shape), ([0.0, 0.0, 1.0, 0.5], Some(16.0 / 9.0)));
        assert_eq!(wide.anaglyph, None);
    }

    // Was: a DVD was shown in the shape of its pixels, 3:2, whatever shape it said it is.
    #[test]
    fn an_anamorphic_picture_is_shown_in_its_own_shape() {
        let near = |shape: Option<f32>, want: f32| (shape.unwrap() - want).abs() < 0.001;
        assert!(near(placement(PLAIN, ThreeD::Stored, (720, 480), (32, 27)).shape, 16.0 / 9.0));
        assert!(near(placement(PLAIN, ThreeD::Stored, (720, 480), (8, 9)).shape, 4.0 / 3.0));
        // What the viewer chose wins, and an unknown sample shape is square.
        let chosen = placement(Picture { aspect: Aspect::Cinema, ..PLAIN }, ThreeD::Stored, (720, 480), (32, 27));
        assert!(near(chosen.shape, 21.0 / 9.0));
        assert_eq!(placement(PLAIN, ThreeD::Stored, (720, 480), (0, 1)).shape, None);
        // A squeezed pair that says it is twice as wide: each eye is an ordinary wide picture.
        assert!(near(placement(PLAIN, ThreeD::SideBySide, (1920, 1080), (2, 1)).shape, 16.0 / 9.0));
    }

    // Was: red and cyan were refused, and the picture shown as stored; an eye of a full pair was shown twice as wide.
    #[test]
    fn red_and_cyan_mix_the_pair_into_one_eye() {
        let wide = placement(PLAIN, ThreeD::Anaglyph, (3840, 1080), SQUARE);
        assert_eq!(
            (wide.source, wide.shape, wide.anaglyph),
            ([0.0, 0.0, 0.5, 1.0], Some(16.0 / 9.0), Some(Eyes::SideBySide))
        );
        let half = placement(PLAIN, ThreeD::Anaglyph, (1920, 1080), SQUARE);
        assert_eq!(half.anaglyph, Some(Eyes::SideBySide), "half side by side has the shape of an ordinary movie");
        assert_eq!(half.shape, Some(16.0 / 9.0));
        let tall = placement(PLAIN, ThreeD::Anaglyph, (1920, 2160), SQUARE);
        assert_eq!(
            (tall.source, tall.shape, tall.anaglyph),
            ([0.0, 0.0, 1.0, 0.5], Some(16.0 / 9.0), Some(Eyes::OverUnder))
        );
    }
}
