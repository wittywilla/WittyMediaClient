/* A Fire TV on a desk: what glue/ does with Vega OS, done with Mesa and nothing else, to look at the app and try its keys
 * on a Linux computer without Amazon's SDK. It is a tool for whoever works on the app and is in no package.
 *
 * It reads one command a line:
 *   key UP          a press of a key, by the system's name        hold OK     pressed until "release OK"
 *   pad BTN_A       a press of a controller's button              axis ABS_X 0.8
 *   wait 500        milliseconds                                  shot a.ppm  what was drawn last
 *   away / back     out of sight, and in front again              ask 2 0     as a voice request (wv_ask, value)
 *   quit
 * Where the window is clear, a shot has the film's place in blue and the rest in black. There is no sound. A film's
 * samples are counted, and with WITTY_DESK_DUMP=<folder> written to files that FFmpeg can check.
 *
 * SPDX-License-Identifier: GPL-3.0-only
 */
#define _GNU_SOURCE
#include "../glue/vegaplat/vegaplat.h"
#include "../glue/witty_vega.h"

#include <EGL/egl.h>
#include <GLES3/gl3.h>
#include <dlfcn.h>
#include <math.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define W 1920
#define H 1080

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec / 1e9;
}

void vp_log(const char *fmt, ...) {
    va_list args;
    va_start(args, fmt);
    vfprintf(stderr, fmt, args);
    va_end(args);
    fputc('\n', stderr);
}

/* ---- events ---- */
static pthread_mutex_t mu = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cv;
static vp_event queue[256];
static unsigned head, tail;
static bool woken, front = true, over;
static vp_lifecycle_fn lifecycle;
static void *lifecycle_user;

static void push(vp_event ev) {
    pthread_mutex_lock(&mu);
    if (tail - head < 256) queue[tail++ % 256] = ev;
    pthread_cond_broadcast(&cv);
    pthread_mutex_unlock(&mu);
}
static bool pop(vp_event *ev) {
    if (head == tail) return false;
    *ev = queue[head++ % 256];
    return true;
}
bool vp_poll_event(vp_event *ev) {
    pthread_mutex_lock(&mu);
    bool got = pop(ev);
    pthread_mutex_unlock(&mu);
    return got;
}
bool vp_wait_event(vp_event *ev, int ms) {
    struct timespec until;
    clock_gettime(CLOCK_MONOTONIC, &until);
    until.tv_sec += ms / 1000;
    until.tv_nsec += (ms % 1000) * 1000000l;
    if (until.tv_nsec >= 1000000000l) until.tv_sec++, until.tv_nsec -= 1000000000l;
    pthread_mutex_lock(&mu);
    while (head == tail && !woken) {
        if (ms < 0) pthread_cond_wait(&cv, &mu);
        else if (pthread_cond_timedwait(&cv, &mu, &until)) break;
    }
    woken = false;
    bool got = pop(ev);
    pthread_mutex_unlock(&mu);
    return got;
}
void vp_wake(void) {
    pthread_mutex_lock(&mu);
    woken = true;
    pthread_cond_broadcast(&cv);
    pthread_mutex_unlock(&mu);
}
bool vp_is_foreground(void) { return front; }
bool vp_quit_requested(void) { return over; }
void vp_set_lifecycle_callback(vp_lifecycle_fn fn, void *user) { lifecycle_user = user, lifecycle = fn; }
static void go(bool forward) {
    if (lifecycle) lifecycle(forward, lifecycle_user);
    pthread_mutex_lock(&mu);
    front = forward;
    pthread_cond_broadcast(&cv);
    pthread_mutex_unlock(&mu);
    push((vp_event){.type = forward ? VP_EVENT_FOREGROUND : VP_EVENT_BACKGROUND});
}

/* ---- window ---- */
static EGLDisplay display;
static EGLSurface surface;
static EGLContext context;
static unsigned char *shown; /* the last picture, bottom row first */
static unsigned frames;
static int film_at[4];

bool vp_video_init(vp_display_info *out) {
    if (out) *out = (vp_display_info){W, H, 60000, W, H};
    return true;
}
bool vp_window_create(void) { return true; }
void vp_window_size(int *w, int *h) { *w = W, *h = H; }
bool vp_gl_load(void) { return true; }
void *vp_gl_get_proc(const char *name) { return (void *)eglGetProcAddress(name); }
bool vp_gl_create_context(void) {
    setenv("EGL_PLATFORM", "surfaceless", 0); /* no screen is needed */
    display = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    if (!eglInitialize(display, NULL, NULL)) return false;
    eglBindAPI(EGL_OPENGL_ES_API);
    EGLint wants[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
                      EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE};
    EGLConfig config;
    EGLint count = 0;
    if (!eglChooseConfig(display, wants, &config, 1, &count) || !count) return false;
    EGLint size[] = {EGL_WIDTH, W, EGL_HEIGHT, H, EGL_NONE};
    surface = eglCreatePbufferSurface(display, config, size);
    EGLint version[] = {EGL_CONTEXT_MAJOR_VERSION, 3, EGL_CONTEXT_MINOR_VERSION, 1, EGL_NONE};
    context = eglCreateContext(display, config, EGL_NO_CONTEXT, version);
    shown = calloc(W * H, 4);
    return surface != EGL_NO_SURFACE && context != EGL_NO_CONTEXT;
}
void vp_gl_set_samples(int samples) { (void)samples; }
bool vp_gl_make_current(bool current) {
    return eglMakeCurrent(display, current ? surface : EGL_NO_SURFACE, current ? surface : EGL_NO_SURFACE,
                          current ? context : EGL_NO_CONTEXT);
}
unsigned vp_gl_framebuffer(void) { return 0; }
bool vp_gl_swap(void) {
    static double last;
    pthread_mutex_lock(&mu);
    while (!front && !over) pthread_cond_wait(&cv, &mu);
    pthread_mutex_unlock(&mu);
    unsigned char *next = malloc(W * H * 4);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    glPixelStorei(GL_PACK_ALIGNMENT, 4);
    glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, next);
    pthread_mutex_lock(&mu);
    free(shown);
    shown = next;
    frames++;
    pthread_mutex_unlock(&mu);
    double left = last + 1 / 60.0 - now();
    if (left > 0) usleep((useconds_t)(left * 1e6));
    last = now();
    return true;
}
float vp_gl_thread_busy(void) { return 0; }
void vp_gl_destroy_context(void) { eglDestroyContext(display, context), eglTerminate(display); }
void vp_fully_drawn_manual(void) {}
void vp_report_fully_drawn(void) { vp_log("desk: the first picture is shown"); }
void vp_video_quit(void) {}

static void shot(const char *path) {
    FILE *f = fopen(path, "wb");
    if (!f) return vp_log("desk: %s can't be written", path);
    pthread_mutex_lock(&mu);
    if (!shown) {
        pthread_mutex_unlock(&mu), fclose(f);
        return vp_log("desk: nothing was drawn yet");
    }
    fprintf(f, "P6\n%d %d\n255\n", W, H);
    size_t clear = 0;
    for (int y = 0; y < H; y++)
        for (int x = 0; x < W; x++) {
            const unsigned char *p = shown + ((H - 1 - y) * W + x) * 4;
            bool film = film_at[2] && x >= film_at[0] && y >= film_at[1] && x < film_at[0] + film_at[2] &&
                        y < film_at[1] + film_at[3];
            clear += p[3] == 0;
            const int under[3] = {film ? 20 : 0, film ? 60 : 0, film ? 140 : 0};
            for (int c = 0; c < 3; c++) {
                int v = p[c] + under[c] * (255 - p[3]) / 255;
                fputc(v > 255 ? 255 : v, f);
            }
        }
    vp_log("desk: %s after %u pictures, %zu%% clear, film at %d %d %dx%d", path, frames, clear * 100 / (W * H),
           film_at[0], film_at[1], film_at[2], film_at[3]);
    pthread_mutex_unlock(&mu);
    fclose(f);
}

/* ---- sound: as long as it takes, and silent ---- */
struct vp_audio { double due; int bytes_a_second; };
vp_audio *vp_audio_open(int rate, int channels, int *frames_per_buffer) {
    if (frames_per_buffer) *frames_per_buffer = 960;
    vp_audio *a = calloc(1, sizeof *a);
    a->bytes_a_second = rate * channels * 2;
    return a;
}
int vp_audio_write(vp_audio *a, const void *data, int bytes) {
    (void)data;
    double at = now();
    if (a->due < at) a->due = at;
    a->due += (double)bytes / a->bytes_a_second;
    if (a->due - at > 0.08) usleep((useconds_t)((a->due - at - 0.08) * 1e6));
    return bytes;
}
void vp_audio_set_paused(vp_audio *a, bool paused) { (void)a, (void)paused; }
int vp_audio_latency_ms(vp_audio *a) { (void)a; return 80; }
void vp_audio_close(vp_audio *a) { free(a); }

bool vp_launch_uri(const char *uri) { (void)uri; return false; }
const char *vp_launch_uri_received(void) { const char *link = getenv("WITTY_DESK_LINK"); return link ? link : ""; }
const char *vp_assets_dir(void) { return "/pkg/assets/"; }
const char *vp_data_dir(void) { return "/data/"; }

/* ---- a film: a clock, and what it was given ---- */
struct wv_film {
    pthread_mutex_t mu;
    pthread_t thread;
    wv_film_heard heard;
    void *user;
    bool has[2], ended[2], playing, moving, asked, seeking, closing, wants[2];
    double at, last, speed;
    int64_t until[2], given[2];
    FILE *dump[2];
};
static void *film_run(void *arg) {
    wv_film *f = arg;
    f->heard(f->user, WV_READY, 0, NULL);
    while (true) {
        usleep(10000);
        pthread_mutex_lock(&f->mu);
        if (f->closing) break;
        double at = now(), passed = (at - f->last) * f->speed;
        f->last = at;
        int says = 0, wants = -1;
        bool done = true;
        double have = 1e18;
        for (int i = 0; i < 2; i++) {
            if (!f->has[i]) continue;
            if (!f->ended[i]) done = false, have = fmin(have, f->until[i] / 1000.0);
        }
        double end = fmax(f->until[0], f->until[1]) / 1000.0;
        if (f->seeking && (done || have > f->at)) f->seeking = false, says = WV_SEEKED;
        else if (f->playing && !f->seeking && (done || have > f->at + (f->moving ? 0 : 0.5))) {
            if (!f->moving) f->moving = true, says = WV_MOVING;
            f->at += passed;
            if (done && f->at >= end) f->at = end, f->playing = f->moving = false, says = WV_ENDED;
        } else if (f->playing && f->moving) f->moving = false, says = WV_WAITING;
        for (int i = 0; i < 2; i++)
            if (f->wants[i] && f->until[i] / 1000.0 < f->at + 8) f->wants[i] = false, wants = i;
        pthread_mutex_unlock(&f->mu);
        if (says) {
            vp_log("desk: film event %d at %.2f (%lld pictures, %lld sounds given)", says, f->at, (long long)f->given[0],
                   (long long)f->given[1]);
            f->heard(f->user, says, 0, NULL);
        }
        if (wants >= 0) f->heard(f->user, WV_WANTS, wants, NULL);
    }
    pthread_mutex_unlock(&f->mu);
    return NULL;
}
static FILE *dump(const char *name, const uint8_t *config, size_t size) {
    static int number;
    const char *folder = getenv("WITTY_DESK_DUMP");
    if (!folder) return NULL;
    char path[512];
    snprintf(path, sizeof path, "%s/%d-%s.bin", folder, ++number, name);
    FILE *f = fopen(path, "wb");
    if (f && config) fwrite(config, 1, size, f);
    return f;
}
wv_film *wv_film_open(const wv_picture *p, const wv_sound *s, wv_film_heard heard, void *user) {
    wv_film *f = calloc(1, sizeof *f);
    pthread_mutex_init(&f->mu, NULL);
    f->heard = heard, f->user = user, f->has[0] = p, f->has[1] = s, f->speed = 1, f->last = now();
    if (p) {
        vp_log("desk: a film, %s %dx%d %.3f/s, set-up %zu bytes, light %d", p->mime, p->width, p->height, p->rate,
               p->config_size, p->light);
        f->dump[0] = dump("picture", p->config, p->config_size);
    }
    if (s) {
        vp_log("desk: its sound, %s %d Hz x%d, set-up %zu bytes", s->mime, s->rate, s->channels, s->config_size);
        f->dump[1] = dump("sound", NULL, 0);
    }
    pthread_create(&f->thread, NULL, film_run, f);
    return f;
}
int wv_film_give(wv_film *f, wv_track t, const uint8_t *data, size_t size, int64_t show, int64_t decode, int64_t length,
                 bool key) {
    (void)decode, (void)key;
    pthread_mutex_lock(&f->mu);
    int taken = f->until[t] / 1000.0 < f->at + 10;
    if (taken) {
        if (show + length > f->until[t]) f->until[t] = show + length;
        f->given[t]++;
        if (f->dump[t]) fwrite(data, 1, size, f->dump[t]);
    } else f->wants[t] = true;
    pthread_mutex_unlock(&f->mu);
    return taken;
}
void wv_film_end(wv_film *f, wv_track t) {
    pthread_mutex_lock(&f->mu), f->ended[t] = true, pthread_mutex_unlock(&f->mu);
}
void wv_film_seek(wv_film *f, int64_t ms) {
    vp_log("desk: to %.2f", ms / 1000.0);
    pthread_mutex_lock(&f->mu);
    f->at = ms / 1000.0, f->seeking = true, f->moving = false;
    for (int i = 0; i < 2; i++) f->until[i] = 0, f->ended[i] = false, f->wants[i] = false;
    pthread_mutex_unlock(&f->mu);
}
bool wv_film_sound(wv_film *f, const wv_sound *s) { (void)f, (void)s; return false; }
static void playing(wv_film *f, bool on) {
    pthread_mutex_lock(&f->mu);
    if (f->playing != on) vp_log("desk: %s at %.2f", on ? "plays" : "pauses", f->at);
    f->playing = on, f->moving = f->moving && on;
    pthread_mutex_unlock(&f->mu);
}
void wv_film_play(wv_film *f) { playing(f, true); }
void wv_film_pause(wv_film *f) { playing(f, false); }
void wv_film_speed(wv_film *f, double speed) { f->speed = speed; }
void wv_film_volume(wv_film *f, double volume) { (void)f, (void)volume; }
double wv_film_position(wv_film *f) {
    pthread_mutex_lock(&f->mu);
    double at = f->at;
    pthread_mutex_unlock(&f->mu);
    return at;
}
bool wv_film_shown(wv_film *f, int64_t *shown_, int64_t *dropped) { (void)f, (void)shown_, (void)dropped; return false; }
void wv_film_place(wv_film *f, int x, int y, int w, int h) {
    (void)f;
    vp_log("desk: the film goes to %d %d %dx%d", x, y, w, h);
    pthread_mutex_lock(&mu);
    film_at[0] = x, film_at[1] = y, film_at[2] = w, film_at[3] = h;
    pthread_mutex_unlock(&mu);
}
void wv_film_close(wv_film *f) {
    pthread_mutex_lock(&f->mu), f->closing = true, pthread_mutex_unlock(&f->mu);
    pthread_join(f->thread, NULL);
    vp_log("desk: the film is closed after %lld pictures and %lld sounds", (long long)f->given[0], (long long)f->given[1]);
    for (int i = 0; i < 2; i++)
        if (f->dump[i]) fclose(f->dump[i]);
    pthread_mutex_lock(&mu), memset(film_at, 0, sizeof film_at), pthread_mutex_unlock(&mu);
    free(f);
}

/* ---- what plays, and reading out ---- */
static wv_asked asked;
static void *asked_user;
void wv_session_listen(wv_asked heard, void *user) { asked = heard, asked_user = user; }
void wv_session_tell(const wv_playing *p) {
    static char last[256];
    char line[256] = "nothing plays";
    if (p) snprintf(line, sizeof line, "%s plays: %s (%s) of %lld ms%s", p->video ? "a film" : "sound", p->title, p->artist,
                    (long long)p->length_ms, p->paused ? ", paused" : "");
    if (strcmp(line, last)) vp_log("desk: %s", line), strcpy(last, line);
}
bool wv_reads(void) { return getenv("WITTY_DESK_READS") != NULL; }
void wv_read(const char *words) { vp_log("desk: says \"%s\"", words); }

/* ---- the commands ---- */
static void press(vp_event_type type, const char *name, bool down) {
    vp_event ev = {.type = type, .down = down};
    snprintf(ev.name, sizeof ev.name, "%s", name);
    push(ev);
}
static void *commands(void *arg) {
    (void)arg;
    char line[512], what[32], name[400];
    while (fgets(line, sizeof line, stdin)) {
        double value = 0;
        name[0] = 0;
        if (sscanf(line, "%31s %399s %lf", what, name, &value) < 1) continue;
        if (!strcmp(what, "key")) press(VP_EVENT_KEY, name, true), press(VP_EVENT_KEY, name, false), usleep(60000);
        else if (!strcmp(what, "hold")) press(VP_EVENT_KEY, name, true);
        else if (!strcmp(what, "release")) press(VP_EVENT_KEY, name, false);
        else if (!strcmp(what, "pad")) press(VP_EVENT_PAD_BUTTON, name, true), usleep(60000), press(VP_EVENT_PAD_BUTTON, name, false), usleep(60000);
        else if (!strcmp(what, "axis")) {
            vp_event ev = {.type = VP_EVENT_PAD_AXIS, .value = (float)value};
            snprintf(ev.name, sizeof ev.name, "%.20s", name);
            push(ev);
        } else if (!strcmp(what, "wait")) usleep((useconds_t)(atof(name) * 1000));
        else if (!strcmp(what, "shot")) shot(name);
        else if (!strcmp(what, "away")) go(false);
        else if (!strcmp(what, "back")) go(true);
        else if (!strcmp(what, "ask") && asked) asked(asked_user, (wv_ask)atoi(name), (int64_t)value);
        else if (!strcmp(what, "quit")) break;
        else vp_log("desk: no such command: %s", what);
    }
    over = true;
    push((vp_event){.type = VP_EVENT_QUIT});
    pthread_mutex_lock(&mu), pthread_cond_broadcast(&cv), pthread_mutex_unlock(&mu);
    return NULL;
}

int main(int argc, char **argv) {
    pthread_condattr_t clock;
    pthread_condattr_init(&clock);
    pthread_condattr_setclock(&clock, CLOCK_MONOTONIC);
    pthread_cond_init(&cv, &clock);
    pthread_t thread;
    pthread_create(&thread, NULL, commands, NULL);
    return vega_app_main(argc, argv);
}
