//! The television's own player. It takes a film's coded picture and sound, and shows it under the window, which is clear
//! where the film is.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};

use wmp_media::Transfer;
use wmp_media::renderer::{Film, Given, Heard, Hears, Picture, Renderer, Sample, Sound, Track};

use crate::ffi;

/// The chip decodes no more than this many pixels of a picture (4K).
const MOST: u32 = 4096 * 2304;

/// What the system calls the picture's codec.
fn picture_kind(codec: &str) -> Option<&'static CStr> {
    Some(match codec {
        "h264" => c"video/avc",
        "hevc" => c"video/hevc",
        "av1" => c"video/av01",
        "vp9" => c"video/x-vnd.on2.vp9",
        "vp8" => c"video/x-vnd.on2.vp8",
        "mpeg2video" => c"video/mpeg2",
        "mpeg4" => c"video/mp4v-es",
        _ => return None,
    })
}

/// The same for sound. What isn't here is decoded by the app and given as PCM.
fn sound_kind(sound: &Sound) -> Option<&'static CStr> {
    Some(match sound.codec.as_str() {
        "aac" if !sound.config.is_empty() => c"audio/mp4a-latm",
        "mp3" => c"audio/mpeg",
        "ac3" => c"audio/ac3",
        "eac3" => c"audio/eac3",
        "pcm_s16le" => c"audio/raw",
        _ => return None,
    })
}

#[derive(Debug)]
pub struct Television;

impl Renderer for Television {
    fn takes_picture(&self, picture: &Picture) -> bool {
        // Its decoders have 4:2:0 at 8 bits, and the newer ones at 10.
        let depth = if matches!(picture.codec.as_str(), "hevc" | "av1" | "vp9") { 10 } else { 8 };
        // 4:2:2 and 4:4:4 are profiles of their own in H.264 (122, 244), and HEVC's extensions (4).
        let layout = match picture.codec.as_str() {
            "h264" => !matches!(picture.profile, 110 | 122 | 244 | 44),
            "hevc" => picture.profile != 4,
            "vp9" => picture.profile <= 0 || picture.profile == 2,
            _ => true,
        };
        picture_kind(&picture.codec).is_some()
            && picture.depth <= depth
            && layout
            && picture.width > 0
            && picture.width.saturating_mul(picture.height) <= MOST
    }

    fn takes_sound(&self, sound: &Sound) -> bool {
        sound_kind(sound).is_some()
    }

    fn open(&self, picture: &Picture, sound: Option<&Sound>, hears: Hears) -> Result<Arc<dyn Film>, String> {
        let mime = picture_kind(&picture.codec).ok_or("no such decoder")?;
        let light = picture.hdr.map_or(0, |hdr| match hdr.transfer {
            Transfer::Pq => 1,
            Transfer::Hlg => 2,
        });
        let coded = ffi::Picture {
            mime: mime.as_ptr(),
            width: picture.width as c_int,
            height: picture.height as c_int,
            rate: picture.rate,
            config: config(&picture.config),
            config_size: picture.config.len(),
            light,
            wide_colour: picture.wide_colour,
            full_range: picture.full_range,
            max_light: picture.light.0 as c_int,
            average_light: picture.light.1 as c_int,
            mastered: picture.mastering.is_some(),
            mastering: picture.mastering.unwrap_or_default(),
        };
        let heard = match sound {
            None => None,
            Some(sound) => Some(ffi::Sound {
                mime: sound_kind(sound).ok_or("no such decoder")?.as_ptr(),
                rate: sound.rate as c_int,
                channels: sound.channels as c_int,
                config: config(&sound.config),
                config_size: sound.config.len(),
            }),
        };
        let hears = Box::into_raw(Box::new(hears));
        let sound = heard.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
        // SAFETY: all it points to stays for the call. `hears` stays until the film is closed, after which nothing is
        // heard of it any more.
        let film = unsafe { ffi::wv_film_open(&coded, sound, hear, hears.cast()) };
        if film.is_null() {
            // SAFETY: made above, and nothing else has it: no film was made.
            drop(unsafe { Box::from_raw(hears) });
            return Err("the system has no player for it".into());
        }
        let shown = Arc::new(Shown {
            open: RwLock::new(Some(Open { film, hears })),
            wants: Mutex::new(false),
            placed: Mutex::new([0; 4]),
        });
        let mut films = FILMS.lock().unwrap_or_else(PoisonError::into_inner);
        films.retain(|film| film.strong_count() > 0);
        films.push(Arc::downgrade(&shown));
        Ok(shown)
    }
}

fn config(bytes: &[u8]) -> *const u8 {
    if bytes.is_empty() { std::ptr::null() } else { bytes.as_ptr() }
}

extern "C" fn hear(user: *mut c_void, event: c_uint, detail: c_int, words: *const c_char) {
    // SAFETY: what `wv_film_open` was given, which stays for as long as this is called.
    let hears = unsafe { &*user.cast::<Hears>() };
    hears(match event {
        1 => Heard::Ready,
        2 => Heard::Wants,
        3 => Heard::There,
        4 => Heard::Moving,
        6 => Heard::Ended,
        // SAFETY: the layer gives words that end, or null.
        7 => Heard::Failed(format!("{} ({detail})", unsafe { ffi::read(words) })),
        _ => return,
    });
}

/// Every film that is open, for when the app goes out of sight.
static FILMS: Mutex<Vec<Weak<Shown>>> = Mutex::new(Vec::new());
static AWAY: AtomicBool = AtomicBool::new(false);

/// Stops what plays while nobody sees the app, and lets it go on after.
pub fn away(away: bool) {
    AWAY.store(away, Ordering::Release);
    let films: Vec<_> =
        FILMS.lock().unwrap_or_else(PoisonError::into_inner).iter().filter_map(Weak::upgrade).collect();
    for film in films {
        film.move_or_not(&film.wants());
    }
}

struct Open {
    film: *mut ffi::Film,
    hears: *mut Hears,
}

// SAFETY: the layer's films and what hears of them may be used from any thread; closing one has the lock to itself.
unsafe impl Send for Open {}
// SAFETY: as above.
unsafe impl Sync for Open {}

struct Shown {
    open: RwLock<Option<Open>>,
    /// Whether the app wants it to play.
    wants: Mutex<bool>,
    placed: Mutex<[c_int; 4]>,
}

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shown").finish_non_exhaustive()
    }
}

impl Shown {
    fn with<T>(&self, does: impl FnOnce(*mut ffi::Film) -> T) -> Option<T> {
        self.open.read().unwrap_or_else(PoisonError::into_inner).as_ref().map(|open| does(open.film))
    }

    fn wants(&self) -> MutexGuard<'_, bool> {
        self.wants.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Plays when it is wanted to and somebody sees it.
    fn move_or_not(&self, wants: &bool) {
        let moves = *wants && !AWAY.load(Ordering::Acquire);
        // SAFETY: the film is open for as long as `with` runs.
        self.with(|film| unsafe { if moves { ffi::wv_film_play(film) } else { ffi::wv_film_pause(film) } });
    }
}

fn ms(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

fn track(track: Track) -> c_uint {
    match track {
        Track::Picture => 0,
        Track::Sound => 1,
    }
}

// SAFETY (all below): the film is open for as long as `with` runs, and what is pointed to stays for the call.
impl Film for Shown {
    fn place(&self, [left, top, right, bottom]: [f32; 4]) {
        let (x, y) = (left.round() as c_int, top.round() as c_int);
        let place = [x, y, right.round() as c_int - x, bottom.round() as c_int - y];
        let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
        if std::mem::replace(&mut *placed, place) != place {
            let [x, y, width, height] = place;
            self.with(|film| unsafe { ffi::wv_film_place(film, x, y, width, height) });
        }
    }

    fn give(&self, of: Track, sample: Sample<'_>) -> Given {
        let decoded = sample.decoded.map_or(i64::MIN, ms);
        let given = self.with(|film| unsafe {
            let (data, size) = (sample.data.as_ptr(), sample.data.len());
            ffi::wv_film_give(film, track(of), data, size, ms(sample.shown), decoded, ms(sample.length), sample.key)
        });
        match given {
            Some(1) => Given::Taken,
            Some(0) => Given::Full,
            _ => Given::Refused,
        }
    }

    fn end(&self, of: Track) {
        self.with(|film| unsafe { ffi::wv_film_end(film, track(of)) });
    }

    fn seek(&self, sec: f64) {
        self.with(|film| unsafe { ffi::wv_film_seek(film, ms(sec)) });
    }

    fn pause(&self, paused: bool) {
        let mut wants = self.wants();
        *wants = !paused;
        self.move_or_not(&wants);
    }

    fn speed(&self, speed: f64) {
        self.with(|film| unsafe { ffi::wv_film_speed(film, speed) });
    }

    fn volume(&self, volume: f64) {
        self.with(|film| unsafe { ffi::wv_film_volume(film, volume.clamp(0.0, 1.0)) });
    }

    fn position(&self) -> f64 {
        self.with(|film| unsafe { ffi::wv_film_position(film) }).unwrap_or(-1.0)
    }

    fn counts(&self) -> Option<(i64, i64)> {
        let (mut shown, mut dropped) = (0, 0);
        let said = self.with(|film| unsafe { ffi::wv_film_shown(film, &mut shown, &mut dropped) });
        (said == Some(true)).then_some((shown, dropped))
    }

    fn close(&self) {
        let Some(open) = self.open.write().unwrap_or_else(PoisonError::into_inner).take() else { return };
        // SAFETY: nobody else has either any more, and nothing is heard of the film once this has returned.
        unsafe {
            ffi::wv_film_close(open.film);
            drop(Box::from_raw(open.hears));
        }
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.close();
    }
}
