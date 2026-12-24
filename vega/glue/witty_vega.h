/* What WittyMediaClient asks of Vega OS beyond a window, keys and plain sound, which vegaplat.h has: a film played by the
 * system's own decoders under the window, what plays told to the system, and words read out.
 *
 * Everything here may be called from any thread unless it says otherwise. No C++ exception leaves it. Callbacks come on
 * the system's threads: they do little and call nothing here that waits.
 *
 * SPDX-License-Identifier: GPL-3.0-only
 */
#ifndef WITTY_VEGA_H
#define WITTY_VEGA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---- a film --------------------------------------------------------------------------------------------------------
 * Coded samples go in, in decoding order, and the system decodes them, shows the picture on a surface under the app's
 * window and plays the sound in step with it. Times are milliseconds of the film. */

typedef struct wv_film wv_film;

typedef enum wv_track { WV_VIDEO = 0, WV_SOUND = 1 } wv_track;

typedef enum wv_light { WV_SDR = 0, WV_PQ = 1, WV_HLG = 2 } wv_light;

typedef struct wv_picture {
    const char *mime;      /* "video/avc", "video/hevc", "video/av01", "video/x-vnd.on2.vp9", ... */
    int width, height;     /* in pixels, as coded */
    double rate;           /* pictures a second, 0 when the film doesn't say */
    const uint8_t *config; /* the codec's own set-up data, or NULL */
    size_t config_size;
    wv_light light;
    bool wide_colour;      /* BT.2020 primaries */
    bool full_range;
    int max_light;         /* content light levels in cd/m2, 0 when the film doesn't say */
    int average_light;
    bool mastered;         /* the next ten are there */
    double mastering[10];  /* red x y, green x y, blue x y, white x y, darkest and brightest in cd/m2 */
} wv_picture;

typedef struct wv_sound {
    const char *mime;      /* "audio/mp4a-latm", "audio/ac3", "audio/eac3", "audio/opus", "audio/raw", ... */
    int rate;              /* in Hz */
    int channels;
    const uint8_t *config;
    size_t config_size;
} wv_sound;

typedef enum wv_film_event {
    WV_READY = 1,   /* samples are taken from now on */
    WV_WANTS,       /* a track that was full has room again: `detail` is the wv_track */
    WV_SEEKED,      /* the place asked for by wv_film_seek is reached */
    WV_MOVING,      /* it plays, or plays again after waiting for samples */
    WV_WAITING,     /* it waits for samples */
    WV_ENDED,       /* everything given was played, after wv_film_end on every track */
    WV_FAILED       /* it can't go on: `detail` is the system's code, `words` its message */
} wv_film_event;

typedef void (*wv_film_heard)(void *user, wv_film_event event, int detail, const char *words);

/* Either may be NULL, not both. It opens paused, and gives back NULL when it can't start at all. */
wv_film *wv_film_open(const wv_picture *picture, const wv_sound *sound, wv_film_heard heard, void *user);

/* Gives one sample. 1: taken (the bytes are copied); 0: the track is full, WV_WANTS says when it isn't; -1: refused.
 * Never waits. `decode_ms` may be INT64_MIN when it isn't known. */
int wv_film_give(wv_film *film, wv_track track, const uint8_t *data, size_t size, int64_t show_ms, int64_t decode_ms,
                 int64_t length_ms, bool key);
/* No more samples on this track, until a seek. */
void wv_film_end(wv_film *film, wv_track track);
/* Drops what was given and goes to a time; the samples from there on (from the key frame before it) are given next. */
void wv_film_seek(wv_film *film, int64_t ms);
/* Another sound from here on: false when it has to be opened again for that. */
bool wv_film_sound(wv_film *film, const wv_sound *sound);

void wv_film_play(wv_film *film);
void wv_film_pause(wv_film *film);
void wv_film_speed(wv_film *film, double speed);
void wv_film_volume(wv_film *film, double volume); /* 0 to 1 */
double wv_film_position(wv_film *film);            /* seconds; below 0 before it is known */
/* Pictures shown and dropped so far; false when the system doesn't say. */
bool wv_film_shown(wv_film *film, int64_t *shown, int64_t *dropped);
/* Where the whole picture goes, in pixels of the window. It may reach past the window's edges. A width of 0 hides it. */
void wv_film_place(wv_film *film, int x, int y, int width, int height);
/* Ends it and lets go of the surface. Nothing is heard of it after this returns. May take a moment. */
void wv_film_close(wv_film *film);

/* ---- what plays, for the system ------------------------------------------------------------------------------------
 * Voice requests ("pause", "skip ahead 30 seconds", "next episode") come as asks. */

typedef enum wv_ask {
    WV_ASK_PLAY = 1,
    WV_ASK_PAUSE,
    WV_ASK_TOGGLE,
    WV_ASK_STOP,
    WV_ASK_NEXT,
    WV_ASK_PREVIOUS,
    WV_ASK_SEEK_TO, /* `value` is in milliseconds */
    WV_ASK_SEEK_BY  /* the same, below 0 for back */
} wv_ask;

typedef void (*wv_asked)(void *user, wv_ask ask, int64_t value);

typedef struct wv_playing {
    const char *title;   /* UTF-8, never NULL */
    const char *artist;  /* or the show; may be "" */
    const char *album;   /* or the season; may be "" */
    const char *picture; /* an address, or "" */
    int64_t length_ms;   /* below 0 when it has none, as a live channel */
    int64_t position_ms;
    double speed;
    bool video;
    bool paused;
    bool can_next, can_previous, can_seek;
} wv_playing;

/* `heard` is kept from the first call on. */
void wv_session_listen(wv_asked heard, void *user);
/* NULL: nothing plays any more. */
void wv_session_tell(const wv_playing *playing);

/* ---- reading out --------------------------------------------------------------------------------------------------- */
/* Whether the system's screen reader is on. */
bool wv_reads(void);
/* Reads this out instead of whatever is being read. "" is silence. */
void wv_read(const char *words);

#ifdef __cplusplus
}
#endif
#endif /* WITTY_VEGA_H */
