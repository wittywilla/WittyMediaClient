// witty_vega.h on top of the Vega OS native interfaces.
//
// SPDX-License-Identifier: GPL-3.0-only

#include "witty_vega.h"

#include "vegaplat.h"
#include "vegaplat_internal.h"

#include <apmf/apmf_base.h>
#include <apmf/array.h>
#include <apmf/array_view.h>
#include <apmf/component.h>
#include <apmf/data_object.h>
#include <apmf/process.h>
#include <apmf/ptr.h>
#include <apmf/string.h>
#include <apmf/string_view.h>

#include <apmf/iface/com/amazon/apmf/IError.h>
#include <apmf/iface/com/amazon/apmf/ISubscription.h>
#include <apmf/iface/com/amazon/apmf/MonotonicDuration.h>
#include <apmf/iface/com/amazon/apmf/RealTimeInstant.h>
#include <apmf/iface/com/amazon/kepler/a11y/settings/IAccessibilitySettings.h>
#include <apmf/iface/com/amazon/kepler/a11y/settings/IEnabledStateListener.h>
#include <apmf/iface/com/amazon/kepler/graphics/IDisplayController.h>
#include <apmf/iface/com/amazon/kepler/graphics/IGraphicsModule.h>
#include <apmf/iface/com/amazon/kepler/graphics/IMediaSurface.h>
#include <apmf/iface/com/amazon/kepler/graphics/IMediaSurface2.h>
#include <apmf/iface/com/amazon/kepler/graphics/IWindow.h>
#include <apmf/iface/com/amazon/kepler/graphics/IWindow3.h>
#include <apmf/iface/com/amazon/kepler/graphics/IWindow5.h>
#include <apmf/iface/com/amazon/kepler/graphics/ScalingMode.h>
#include <apmf/iface/com/amazon/kepler/graphics/ZorderPosition.h>
#include <apmf/iface/com/amazon/kepler/media/control/Action.h>
#include <apmf/iface/com/amazon/kepler/media/control/Artist.h>
#include <apmf/iface/com/amazon/kepler/media/control/Artwork.h>
#include <apmf/iface/com/amazon/kepler/media/control/Capabilities.h>
#include <apmf/iface/com/amazon/kepler/media/control/Control.h>
#include <apmf/iface/com/amazon/kepler/media/control/IActionResponseListener.h>
#include <apmf/iface/com/amazon/kepler/media/control/IGetMediaSessionStateResponseListener.h>
#include <apmf/iface/com/amazon/kepler/media/control/IGetMetadataResponseListener.h>
#include <apmf/iface/com/amazon/kepler/media/control/IMediaControlHandlerAsync.h>
#include <apmf/iface/com/amazon/kepler/media/control/IMediaControlServerAsync.h>
#include <apmf/iface/com/amazon/kepler/media/control/IMediaControlServerComponentAsync.h>
#include <apmf/iface/com/amazon/kepler/media/control/MediaInfo.h>
#include <apmf/iface/com/amazon/kepler/media/control/MediaMetadata.h>
#include <apmf/iface/com/amazon/kepler/media/control/MediaSessionId.h>
#include <apmf/iface/com/amazon/kepler/media/control/MediaSessionState.h>
#include <apmf/iface/com/amazon/kepler/media/control/PlaybackPosition.h>
#include <apmf/iface/com/amazon/kepler/media/control/PlaybackState.h>
#include <apmf/iface/com/amazon/kepler/media/control/PlaybackStatus.h>
#include <apmf/iface/com/amazon/kepler/media/control/RepeatMode.h>
#include <apmf/iface/com/amazon/kepler/media/control/Track.h>
#include <apmf/iface/com/amazon/kepler/media/types/MediaId.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoColorMatrix.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoColorPrimaries.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoColorRange.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoColorTransfer.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoContentLightLevel.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoMasteringDisplayCoordinates.h>
#include <apmf/iface/com/amazon/kepler/media_descriptor/VideoMasteringDisplayLuminance.h>
#include <apmf/iface/com/amazon/kepler/tts/IAsyncClient.h>
#include <apmf/iface/com/amazon/kepler/tts/ITtsAsyncClientService2.h>
#include <apmf/iface/com/amazon/kepler/tts/IUtterance.h>
#include <apmf/iface/com/amazon/kepler/tts/IUtteranceBuilder2.h>
#include <apmf/iface/com/amazon/kepler/tts/IUtteranceContext.h>
#include <apmf/iface/com/amazon/kepler/tts/InputFormatType.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/AudioContentType.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/AudioStreamFormat.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/AudioUsage.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/EventSource.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IAudioParams.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IConfig.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IConfigBuilder.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IConfigBuilder3.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IEventInfo.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IHtmlMediaElement.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IHtmlMediaElement2.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IHtmlMediaElementDeInitStatusListener.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IHtmlMediaElementEventListener.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IHtmlMediaElementInitStatusListener.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaError.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaParams.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaSample.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaSampleSource.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaSampleSourceQueueListener.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaSampleSourceQueueReturn.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaSampleSourceTrack2.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IMediaSampleSourceTrack3.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IVideoParams.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IVideoParams2.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IW3CMedia.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/IW3CMedia2.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/PlayerMode.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/QueueMediaSampleStatus.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/Resolution.h>
#include <apmf/iface/com/amazon/kepler/w3cmedia/VideoPlaybackQuality.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <deque>
#include <functional>
#include <memory>
#include <mutex>
#include <shared_mutex>
#include <stdexcept>
#include <string>
#include <thread>
#include <type_traits>
#include <utility>
#include <vector>

#ifndef VEGA_PACKAGE_ID
#error "VEGA_PACKAGE_ID must be defined (the package id from manifest.toml)"
#endif

using namespace apmf;
namespace am = apmf::iface::com::amazon::apmf;
namespace kg = apmf::iface::com::amazon::kepler::graphics;
namespace wm = apmf::iface::com::amazon::kepler::w3cmedia;
namespace md = apmf::iface::com::amazon::kepler::media_descriptor;
namespace mc = apmf::iface::com::amazon::kepler::media::control;
namespace mt = apmf::iface::com::amazon::kepler::media::types;
namespace tts = apmf::iface::com::amazon::kepler::tts;
namespace a11y = apmf::iface::com::amazon::kepler::a11y::settings;

using Clock = std::chrono::steady_clock;

namespace {

// Constants of the interfaces are declared in the generated headers but defined nowhere in the SDK, so they are made
// from the value the documentation gives.
template <typename T>
T idlConst(const char* value) {
    return T{String(value)};
}

// Runs something of the platform's. What it throws becomes a line in the log, and false.
template <typename F>
bool tried(const char* what, F&& f) {
    try {
        f();
        return true;
    } catch (const std::exception& e) {
        vp_log("%s: %s", what, e.what());
    } catch (...) {
        vp_log("%s: failed", what);
    }
    return false;
}

// Fills in a field that may be left out. The documentation doesn't say how C++ passes one, so any of the ways will do.
template <typename Set, typename T>
void fill(Set set, const T& value) {
    if constexpr (std::is_invocable_v<Set, const T&>) set(value);
    else if constexpr (std::is_invocable_v<Set, const T*>) set(&value);
    else set(UniquePtr<T>(new T(value)));
}
#define WV_FILL(builder, field, value) \
    fill([&](auto&& v) -> decltype(builder->field(std::forward<decltype(v)>(v))) { \
        return builder->field(std::forward<decltype(v)>(v)); }, value)

const char* orEmpty(const char* words) { return words ? words : ""; }

// ---------------------------------------------------------------------------------------------------------------------
// A film
// ---------------------------------------------------------------------------------------------------------------------

constexpr int64_t kNeedMs = 1000;    // below this much in a track it asks for more
constexpr int64_t kEnoughMs = 4000;  // above this much it has enough
constexpr auto kInitTime = std::chrono::seconds(10);
constexpr auto kReleaseTime = std::chrono::seconds(3);

// Whoever listens to the film. After shut() returns nobody is told anything any more.
class Voice {
public:
    Voice(wv_film_heard heard, void* user) : heard_(heard), user_(user) {}

    void say(wv_film_event event, int detail = 0, const char* words = "") {
        {
            std::lock_guard<std::mutex> lock(mu_);
            if (over_ || !heard_) return;
            ++inside_;
        }
        ++depth_;
        heard_(user_, event, detail, words);
        --depth_;
        {
            std::lock_guard<std::mutex> lock(mu_);
            --inside_;
        }
        left_.notify_all();
    }

    void shut() {
        std::unique_lock<std::mutex> lock(mu_);
        over_ = true;
        // Called out of a callback, which it shouldn't be, it doesn't wait for that one.
        left_.wait(lock, [this] { return inside_ <= depth_; });
    }

private:
    static thread_local int depth_;
    wv_film_heard const heard_;
    void* const user_;
    std::mutex mu_;
    std::condition_variable left_;
    int inside_ = 0;
    bool over_ = false;
};
thread_local int Voice::depth_ = 0;

struct Picture {
    std::string mime;
    int width = 0, height = 0;
    double rate = 0;
    std::vector<uint8_t> config;
    wv_light light = WV_SDR;
    bool wide = false, full = false, mastered = false;
    int maxLight = 0, averageLight = 0;
    double mastering[10] = {};
};

struct Sound {
    std::string mime;
    int rate = 0, channels = 0;
    std::vector<uint8_t> config;
};

std::vector<uint8_t> bytesOf(const uint8_t* data, size_t size) {
    return data && size ? std::vector<uint8_t>(data, data + size) : std::vector<uint8_t>();
}

Sound soundOf(const wv_sound& s) { return {orEmpty(s.mime), s.rate, s.channels, bytesOf(s.config, s.config_size)}; }

// The platform's own names for some kinds of picture.
std::string systemMime(const std::string& mime) {
    if (mime == "video/x-vnd.on2.vp9") return "video/vp9";
    if (mime == "video/x-vnd.on2.vp8") return "video/vp8";
    return mime;
}

int32_t rounded(double v) { return static_cast<int32_t>(std::lround(v)); }

int16_t lightLevel(int v) { return static_cast<int16_t>(std::clamp(v, 0, 32767)); }

Ptr<wm::IVideoParams> videoParams(const Ptr<wm::IW3CMedia>& media, const Picture& p) {
    auto params = media->makeVideoParams(systemMime(p.mime));
    params->disableEncryption();
    params->disableSecureVideo();
    params->setVideoResolution(wm::Resolution{p.width, p.height});
    if (p.rate > 0) params->setVideoFrameRate(p.rate);
    if (!p.config.empty()) params->setCodecSpecificConfigData(Array<uint8_t>(p.config.begin(), p.config.end()));

    // A plain film says nothing about its colours: the decoder knows them, and guessing could be wrong.
    if (p.light == WV_SDR && !p.wide && !p.full) return params;
    auto colours = params.TryQueryInterface<wm::IVideoParams2>();
    if (!colours) return params;
    tried("film: colours", [&] {
        // BT.2020 is 9 and BT.709 is 1, for the primaries and the matrix. Of the curves BT.709 is 1, PQ 16, HLG 18.
        const auto space = static_cast<uint8_t>(p.wide ? 9 : 1);
        const auto curve = static_cast<uint8_t>(p.light == WV_PQ ? 16 : p.light == WV_HLG ? 18 : 1);
        colours->setVideoColorPrimaries(md::VideoColorPrimaries{space});
        colours->setVideoColorMatrix(md::VideoColorMatrix{space});
        colours->setVideoColorTransfer(md::VideoColorTransfer{curve});
        colours->setVideoColorRange(idlConst<md::VideoColorRange>(p.full ? "FULL" : "LIMITED"));
        if (p.maxLight > 0 || p.averageLight > 0)
            colours->setVideoContentLightLevel(
                md::VideoContentLightLevel{lightLevel(p.maxLight), lightLevel(p.averageLight)});
        if (p.mastered) {
            // SMPTE ST 2086 counts places in steps of 0.00002, and light in steps of 0.0001 cd/m2.
            const auto place = [&](int i) { return rounded(p.mastering[i] * 50000.0); };
            colours->setVideoMasteringDisplayCoordinates(md::VideoMasteringDisplayCoordinates{
                place(0), place(1), place(2), place(3), place(4), place(5), place(6), place(7)});
            colours->setVideoMasteringDisplayLuminance(md::VideoMasteringDisplayLuminance{
                rounded(p.mastering[8] * 10000.0), rounded(p.mastering[9] * 10000.0)});
        }
    });
    return params;
}

Ptr<wm::IAudioParams> audioParams(const Ptr<wm::IW3CMedia>& media, const Sound& s) {
    auto params = media->makeAudioParams(s.mime);
    params->disableEncryption();
    params->setAudioChannelCount(s.channels);
    params->setAudioSampleRate(s.rate);
    if (s.mime == "audio/mp4a-latm" || s.mime == "audio/aac")  // with no set-up data each sample has its own header
        params->setAudioStreamFormat(s.config.empty() ? wm::AudioStreamFormat::ADTS : wm::AudioStreamFormat::RAW_AAC);
    if (!s.config.empty()) params->setCodecSpecificConfigData(Array<uint8_t>(s.config.begin(), s.config.end()));
    return params;
}

// Listener objects outlive their registration: the film keeps them until the player is gone.
struct OnInit;
struct OnRelease;
struct OnEvent;
struct OnQueue;

// The bytes of a sample stay ours for as long as the platform may read them.
struct Given {
    Array<uint8_t> bytes;
    Ptr<wm::IMediaSample> sample;
    int64_t end;
};

struct Track {
    bool there = false;
    Ptr<wm::IMediaSampleSourceTrack3> track;
    Ptr<OnQueue> listener;
    Ptr<am::ISubscription> sub;

    std::mutex one;  // one sample at a time
    // Changed with `one` and `gate` held, or with `gate` alone.
    std::deque<Given> given;
    std::deque<std::pair<Clock::time_point, std::deque<Given>>> old;  // from before a seek, with its time

    // Under Film::mu.
    bool away = false;    // a sample was turned away, so room has to be told
    bool giving = false;  // a sample is on its way in
    bool need = false;    // room was made meanwhile
};

// What was asked for and not yet done.
struct Wishes {
    bool play = false, playing = false;
    bool speed = false, volume = false, place = false;
    double speedTo = 1, volumeTo = 1;
    int x = 0, y = 0, width = 0, height = 0;
    bool any() const { return play || speed || volume || place; }
};

// Three locks. `knobs` is held by whoever carries out wishes. `gate` is held shared while samples go in and alone while
// the tracks are set up, sought in or taken down. `mu` guards the small state and is never held in a call to the
// platform, so its callbacks never wait for a call of ours. They are taken in this order.
struct Film : std::enable_shared_from_this<Film> {
    Voice voice;
    bool hasPicture = false;
    Picture picture;
    Sound sound;  // under `gate`

    std::mutex knobs;
    std::shared_mutex gate;
    std::mutex mu;
    std::condition_variable changed;

    // Under `mu`.
    bool initialized = false, released = false, closing = false, ready = false, failed = false;
    bool seekWish = false;
    int64_t seekTo = 0;
    bool endWish[2] = {false, false};
    Wishes wishes;

    std::atomic<double> position{-1};
    std::thread setup;

    // Made in open() and dropped in close().
    Ptr<wm::IW3CMedia> media;
    Ptr<wm::IHtmlMediaElement> element;
    Ptr<wm::IMediaSampleSource> source;
    Ptr<kg::IWindow> window;
    Ptr<kg::IMediaSurface> surface;
    Ptr<OnInit> onInit;
    Ptr<OnRelease> onRelease;
    Ptr<OnEvent> onEvent;
    Ptr<am::ISubscription> initSub, eventSub, releaseSub;
    Track tracks[2];

    Film(wv_film_heard heard, void* user) : voice(heard, user) {}

    void open();
    void prepare();
    void fail(int code, const char* words);
    void heard(const std::string& name);
    void needs(int track);
    void nudge();
    int give(int track, const uint8_t* data, size_t size, int64_t show, int64_t decode, int64_t length, bool key);
    void end(int track);
    void seek(int64_t ms);
    void seekNow(int64_t ms);
    bool resound(const wv_sound& s);
    template <typename F>
    void wish(F&& change);
    void settle();
    void carryOut(const Wishes& w);
    double where();
    bool shown(int64_t* shown, int64_t* dropped);
    void close();
};

struct OnInit : ApmfBase<OnInit, wm::IHtmlMediaElementInitStatusListener> {
    std::weak_ptr<Film> film;
    explicit OnInit(std::weak_ptr<Film> f) : film(std::move(f)) {}
    void onInitialized() {
        if (auto f = film.lock()) {
            std::lock_guard<std::mutex> lock(f->mu);
            f->initialized = true;
            f->changed.notify_all();
        }
    }
};

struct OnRelease : ApmfBase<OnRelease, wm::IHtmlMediaElementDeInitStatusListener> {
    std::weak_ptr<Film> film;
    explicit OnRelease(std::weak_ptr<Film> f) : film(std::move(f)) {}
    void onDeinitialized() {
        if (auto f = film.lock()) {
            std::lock_guard<std::mutex> lock(f->mu);
            f->released = true;
            f->changed.notify_all();
        }
    }
};

struct OnEvent : ApmfBase<OnEvent, wm::IHtmlMediaElementEventListener> {
    std::weak_ptr<Film> film;
    explicit OnEvent(std::weak_ptr<Film> f) : film(std::move(f)) {}
    void onEvent(StringView name, wm::EventSource, View<wm::IEventInfo>) {
        auto f = film.lock();
        if (f) tried("film: event", [&] { f->heard(std::string(name.data(), name.size())); });
    }
};

struct OnQueue : ApmfBase<OnQueue, wm::IMediaSampleSourceQueueListener> {
    std::weak_ptr<Film> film;
    int track;
    OnQueue(std::weak_ptr<Film> f, int t) : film(std::move(f)), track(t) {}
    void onNeedData(int64_t) {
        if (auto f = film.lock()) f->needs(track);
    }
    void onEnoughData() {}  // queueing says so itself
};

// Throws when it can't start.
void Film::open() {
    media = GetProcessObject()->getComponent("/com.amazon.kepler.w3cmedia").QueryInterface<wm::IW3CMedia>();
    auto builder = media->makeConfigBuilder();
    builder->playerMode(wm::PlayerMode::MSSE);
    builder->audioContentType(wm::AudioContentType{3});  // MOVIE
    builder->audioUsage(wm::AudioUsage{1});              // MEDIA
    if (auto more = builder.TryQueryInterface<wm::IConfigBuilder3>()) more->renderFrameBeforePlay(true);
    element = media->makeHtmlMediaElement(builder->build());

    if (hasPicture) {
        auto graphics = vp_internal_graphics();
        auto display = vp_internal_display();
        auto app = vp_internal_window();
        if (!graphics || !display || !app) throw std::runtime_error("there is no window yet");
        // 0 by 0 is the whole screen. It lies under the app's window, which is see-through where nothing is drawn.
        window = app->createChildWindow(0, 0, 0, 0, "film", app, kg::ZorderPosition{2});  // BELOW_ZPOS
        // A new window takes the keys: they stay with the app's.
        tried("film: keys", [&] {
            if (auto w = window.TryQueryInterface<kg::IWindow5>()) w->disableKeyboardFocus();
            if (auto w = app.TryQueryInterface<kg::IWindow3>()) w->setKeyboardFocus();
        });
        surface = graphics->createMediaSurface(display, window->getHandle());
        tried("film: scaling", [&] {
            if (auto s = surface.TryQueryInterface<kg::IMediaSurface2>())
                s->setScalingMode(kg::ScalingMode{2});  // FIT_TO_DST_RECT: the whole picture fills the window
        });
    }

    const std::weak_ptr<Film> self = weak_from_this();
    onInit = Ptr<OnInit>::Make(self);
    onRelease = Ptr<OnRelease>::Make(self);
    onEvent = Ptr<OnEvent>::Make(self);
    initSub = element->initializeAsync(onInit);
    // It ends before close() does, which waits for it.
    setup = std::thread([this] { tried("film: start", [this] { prepare(); }); });
}

// On a thread of its own: waits for the player and gives it what it plays.
void Film::prepare() {
    {
        std::unique_lock<std::mutex> lock(mu);
        const bool came = changed.wait_for(lock, kInitTime, [this] { return initialized || closing; });
        if (closing) return;
        if (!came) {
            lock.unlock();
            fail(0, "the system's player did not start");
            return;
        }
    }
    std::string error;
    {
        std::lock_guard<std::mutex> one(knobs);
        std::unique_lock<std::shared_mutex> alone(gate);
        try {
            eventSub = element->addEventListener(onEvent);
            source = media->makeMediaSampleSource(element);
            for (int i = 0; i < 2; ++i) {
                Track& t = tracks[i];
                if (!t.there) continue;
                t.track = i == WV_VIDEO ? media->makeMediaSampleSourceTrackForVideo(videoParams(media, picture))
                                              .QueryInterface<wm::IMediaSampleSourceTrack3>()
                                        : media->makeMediaSampleSourceTrackForAudio(audioParams(media, sound))
                                              .QueryInterface<wm::IMediaSampleSourceTrack3>();
                t.listener = Ptr<OnQueue>::Make(weak_from_this(), i);
                t.track->setQueueThresholds(kNeedMs, kEnoughMs);
                t.sub = t.track->addQueueListener(t.listener);
                t.track->start();
                source->addTrack(t.track);
            }
            if (surface) element->setVideoSurface(surface);
            element->setMediaSampleSource(source);
            // What was asked for meanwhile. The rest of it is carried out below.
            for (;;) {
                int64_t to;
                {
                    std::lock_guard<std::mutex> lock(mu);
                    if (!seekWish) {
                        ready = true;
                        break;
                    }
                    seekWish = false;
                    to = seekTo;
                }
                seekNow(to);
            }
        } catch (const std::exception& e) {
            error = e.what()[0] ? e.what() : "the system's player refused it";
        } catch (...) {
            error = "the system's player refused it";
        }
    }
    if (!error.empty()) {
        fail(0, error.c_str());
        return;
    }
    settle();
    voice.say(WV_READY);
    for (int i = 0; i < 2; ++i) {
        bool over;
        {
            std::lock_guard<std::mutex> lock(mu);
            over = std::exchange(endWish[i], false);
        }
        if (over) end(i);
    }
    nudge();
}

// Said once.
void Film::fail(int code, const char* words) {
    {
        std::lock_guard<std::mutex> lock(mu);
        if (failed || closing) return;
        failed = true;
    }
    vp_log("film: failed (%d): %s", code, words);
    voice.say(WV_FAILED, code, words);
}

// An event of the player's, named as in HTML.
void Film::heard(const std::string& name) {
    if (name == "playing") {
        voice.say(WV_MOVING);
    } else if (name == "waiting") {
        voice.say(WV_WAITING);
    } else if (name == "seeked") {
        voice.say(WV_SEEKED);
    } else if (name == "ended") {
        voice.say(WV_ENDED);
    } else if (name == "error") {
        int code = 0;
        std::string words = "the system's player stopped";
        // `element` stays from before the first event until the film is closed, which waits for `gate`.
        std::shared_lock<std::shared_mutex> in(gate, std::try_to_lock);
        if (in.owns_lock() && element) {
            tried("film: error", [&] {
                if (auto e = element->getError()) {
                    code = static_cast<int>(e->getCode());
                    const auto message = e->getMessage();
                    if (message.size()) words.assign(message.data(), message.size());
                }
            });
        }
        if (in.owns_lock()) in.unlock();
        fail(code, words.c_str());
    }
}

// The platform says that a track has room.
void Film::needs(int track) {
    {
        std::lock_guard<std::mutex> lock(mu);
        Track& t = tracks[track];
        if (t.giving) {
            t.need = true;
            return;
        }
        if (!t.away) return;
        t.away = false;
    }
    voice.say(WV_WANTS, track);
}

// Tells of the tracks that turned a sample away while they were being worked on.
void Film::nudge() {
    for (int i = 0; i < 2; ++i) {
        bool say;
        {
            std::lock_guard<std::mutex> lock(mu);
            say = ready && std::exchange(tracks[i].away, false);
        }
        if (say) voice.say(WV_WANTS, i);
    }
}

int Film::give(int track, const uint8_t* data, size_t size, int64_t show, int64_t decode, int64_t length, bool key) {
    Track& t = tracks[track];
    if (!t.there || !data || !size) return -1;
    std::lock_guard<std::mutex> one(t.one);
    {
        std::lock_guard<std::mutex> lock(mu);
        if (failed || closing) return -1;
        // Set before trying, so that room made at any moment from here on is noticed.
        t.away = true;
        if (!ready) return 0;
        t.giving = true;
        t.need = false;
    }
    int taken = 0;
    std::shared_lock<std::shared_mutex> in(gate, std::try_to_lock);
    if (in.owns_lock()) {
        try {
            const double now = element->getCurrentTimeSecs() * 1000.0;
            while (!t.given.empty() && static_cast<double>(t.given.front().end) + 1000.0 < now) t.given.pop_front();
            while (!t.old.empty() && Clock::now() - t.old.front().first > std::chrono::seconds(2)) t.old.pop_front();

            Given g{Array<uint8_t>(data, data + size), nullptr, show + std::max<int64_t>(length, 0)};
            g.sample = media->makeMediaSample(g.bytes);
            g.sample->setPresentationTimestamp(show);
            if (decode != INT64_MIN) g.sample->setDecodingTimestamp(decode);
            if (length > 0) g.sample->setDuration(length);
            if (key) g.sample->setSyncFrame();
            for (int tries = 0; tries < 3 && !taken; ++tries) {
                auto said = t.track->queueMediaSampleAsync(g.sample);
                if (said->queueMediaSampleStatus() == wm::QueueMediaSampleStatus::QUEUED) {
                    taken = 1;
                    break;
                }
                std::lock_guard<std::mutex> lock(mu);
                if (!std::exchange(t.need, false)) {
                    t.giving = false;  // from here on room is told
                    return 0;
                }
            }
            if (taken) t.given.push_back(std::move(g));
        } catch (const std::exception& e) {
            vp_log("film: sample refused: %s", e.what());
            taken = -1;
        } catch (...) {
            vp_log("film: sample refused");
            taken = -1;
        }
    }
    bool room = false;
    {
        std::lock_guard<std::mutex> lock(mu);
        t.giving = false;
        if (taken) t.away = false;
        else if (t.need) room = std::exchange(t.away, false);
    }
    if (room) voice.say(WV_WANTS, track);
    return taken;
}

void Film::end(int track) {
    Track& t = tracks[track];
    if (!t.there) return;
    {
        std::lock_guard<std::mutex> lock(mu);
        if (failed || closing) return;
        if (!ready) {
            endWish[track] = true;
            return;
        }
    }
    std::shared_lock<std::shared_mutex> in(gate);
    if (t.track) tried("film: end", [&] { t.track->end(); });
}

// `gate` is held alone.
void Film::seekNow(int64_t ms) {
    for (Track& t : tracks) {
        if (!t.track) continue;
        t.track->flushMediaSamples();
        if (!t.given.empty()) t.old.emplace_back(Clock::now(), std::exchange(t.given, {}));
    }
    for (Track& t : tracks)
        if (t.track) t.track->seek(ms);
}

void Film::seek(int64_t ms) {
    ms = std::max<int64_t>(ms, 0);
    {
        std::lock_guard<std::mutex> lock(mu);
        if (failed || closing) return;
        endWish[0] = endWish[1] = false;
        if (!ready) {
            seekWish = true;
            seekTo = ms;
            return;
        }
    }
    {
        std::lock_guard<std::mutex> one(knobs);
        std::unique_lock<std::shared_mutex> alone(gate);
        if (!element) return;
        tried("film: seek", [&] { seekNow(ms); });
    }
    settle();
    nudge();
}

bool Film::resound(const wv_sound& s) {
    if (!tracks[WV_SOUND].there) return false;
    Sound next = soundOf(s);
    bool done = false;
    {
        std::lock_guard<std::mutex> one(knobs);
        std::unique_lock<std::shared_mutex> alone(gate);
        if (next.mime != sound.mime) return false;
        auto& track = tracks[WV_SOUND].track;
        if (!track) {  // not set up yet: it starts with this one
            std::lock_guard<std::mutex> lock(mu);
            if (failed || closing) return false;
            sound = std::move(next);
            return true;
        }
        done = tried("film: another sound", [&] {
            auto more = media.QueryInterface<wm::IW3CMedia2>();
            track->reconfigure(more->makeMediaParamsFromAudioParams(audioParams(media, next)));
            sound = std::move(next);
        });
    }
    settle();
    nudge();
    return done;
}

template <typename F>
void Film::wish(F&& change) {
    {
        std::lock_guard<std::mutex> lock(mu);
        if (closing) return;
        change(wishes);
    }
    settle();
}

// Carries out what was asked for, unless another thread is at it: that one sees the new wishes before it leaves.
void Film::settle() {
    std::unique_lock<std::mutex> one(knobs, std::try_to_lock);
    if (!one.owns_lock()) return;
    for (;;) {
        Wishes w;
        {
            std::lock_guard<std::mutex> lock(mu);
            if (!ready || failed || closing || !wishes.any()) {
                one.unlock();
                return;
            }
            w = std::exchange(wishes, Wishes{});
        }
        carryOut(w);
    }
}

void Film::carryOut(const Wishes& w) {
    if (!element) return;
    if (w.place && window) {
        tried("film: place", [&] {
            if (w.width <= 0 || w.height <= 0) {
                window->hide();
                return;
            }
            window->setPos(w.x, w.y);
            window->setSize(w.width, w.height);
            window->show();
        });
    }
    if (w.volume) tried("film: volume", [&] { element->setVolumeLevel(w.volumeTo); });
    if (w.speed) tried("film: speed", [&] { element->setPlaybackRate(w.speedTo); });
    if (w.play) {
        tried("film: play", [&] {
            if (w.playing) element->play();
            else element->pause();
        });
    }
}

double Film::where() {
    std::shared_lock<std::shared_mutex> in(gate, std::try_to_lock);
    if (in.owns_lock() && element) {
        bool now;
        {
            std::lock_guard<std::mutex> lock(mu);
            now = ready;
        }
        if (now) {
            try {
                position = element->getCurrentTimeSecs();
            } catch (...) {  // asked many times a second: no line in the log
            }
        }
    }
    return position;
}

bool Film::shown(int64_t* shown, int64_t* dropped) {
    std::shared_lock<std::shared_mutex> in(gate, std::try_to_lock);
    if (!in.owns_lock() || !element) return false;
    try {
        auto more = element.TryQueryInterface<wm::IHtmlMediaElement2>();
        if (!more) return false;
        auto quality = more->getVideoPlaybackQuality();
        if (!quality) return false;
        const int64_t all = quality->totalFrames(), lost = quality->droppedFrames();
        if (shown) *shown = std::max<int64_t>(all - lost, 0);
        if (dropped) *dropped = lost;
        return true;
    } catch (...) {
        return false;
    }
}

void Film::close() {
    voice.shut();
    {
        std::lock_guard<std::mutex> lock(mu);
        closing = true;
        changed.notify_all();
    }
    if (setup.joinable()) setup.join();

    std::lock_guard<std::mutex> one(knobs);
    std::unique_lock<std::shared_mutex> alone(gate);
    const auto leave = [](Ptr<am::ISubscription>& sub) {
        if (sub) tried("film: leaving", [&] { sub->unsubscribe(); });
        sub = nullptr;
    };
    if (element && initSub) {
        for (Track& t : tracks) leave(t.sub);
        leave(eventSub);
        leave(initSub);
        tried("film: pause", [&] { element->pause(); });
        if (surface) tried("film: surface", [&] { element->clearVideoSurface(surface); });
        bool gone = false;
        if (tried("film: release", [&] { releaseSub = element->deinitializeAsync(onRelease); })) {
            std::unique_lock<std::mutex> lock(mu);
            gone = changed.wait_for(lock, kReleaseTime, [this] { return released; });
        }
        if (!gone) {
            // The player may still use all of it, so it is kept for good rather than pulled from under it.
            vp_log("film: the system's player did not let go in time");
            if (window) tried("film: hide", [&] { window->hide(); });
            new std::shared_ptr<Film>(shared_from_this());
            return;
        }
        leave(releaseSub);
    }
    for (Track& t : tracks) {
        t.track = nullptr;
        t.given.clear();
        t.old.clear();
    }
    source = nullptr;
    element = nullptr;
    surface = nullptr;
    if (window) tried("film: hide", [&] { window->hide(); });
    window = nullptr;
    for (Track& t : tracks) t.listener = nullptr;
    onInit = nullptr;
    onRelease = nullptr;
    onEvent = nullptr;
    media = nullptr;
}

}  // namespace

struct wv_film {
    std::shared_ptr<Film> film;
};

extern "C" wv_film* wv_film_open(const wv_picture* picture, const wv_sound* sound, wv_film_heard heard, void* user) {
    if (!picture && !sound) return nullptr;
    std::shared_ptr<Film> film;
    std::unique_ptr<wv_film> handle;
    const bool opened = tried("film: open", [&] {
        handle = std::make_unique<wv_film>();
        film = std::make_shared<Film>(heard, user);
        if (picture) {
            Picture& p = film->picture;
            p.mime = orEmpty(picture->mime);
            p.width = picture->width;
            p.height = picture->height;
            p.rate = picture->rate;
            p.config = bytesOf(picture->config, picture->config_size);
            p.light = picture->light;
            p.wide = picture->wide_colour;
            p.full = picture->full_range;
            p.maxLight = picture->max_light;
            p.averageLight = picture->average_light;
            p.mastered = picture->mastered;
            std::copy(std::begin(picture->mastering), std::end(picture->mastering), p.mastering);
            film->hasPicture = film->tracks[WV_VIDEO].there = true;
        }
        if (sound) {
            film->sound = soundOf(*sound);
            film->tracks[WV_SOUND].there = true;
        }
        film->open();
    });
    if (!opened) {
        if (film) tried("film: close", [&] { film->close(); });
        return nullptr;
    }
    handle->film = std::move(film);
    return handle.release();
}

extern "C" int wv_film_give(wv_film* film, wv_track track, const uint8_t* data, size_t size, int64_t show_ms,
                            int64_t decode_ms, int64_t length_ms, bool key) {
    if (!film || (track != WV_VIDEO && track != WV_SOUND)) return -1;
    int taken = -1;
    tried("film: give", [&] { taken = film->film->give(track, data, size, show_ms, decode_ms, length_ms, key); });
    return taken;
}

extern "C" void wv_film_end(wv_film* film, wv_track track) {
    if (film && (track == WV_VIDEO || track == WV_SOUND)) tried("film: end", [&] { film->film->end(track); });
}

extern "C" void wv_film_seek(wv_film* film, int64_t ms) {
    if (film) tried("film: seek", [&] { film->film->seek(ms); });
}

extern "C" bool wv_film_sound(wv_film* film, const wv_sound* sound) {
    bool done = false;
    if (film && sound) tried("film: sound", [&] { done = film->film->resound(*sound); });
    return done;
}

extern "C" void wv_film_play(wv_film* film) {
    if (film) tried("film: play", [&] { film->film->wish([](Wishes& w) { w.play = w.playing = true; }); });
}

extern "C" void wv_film_pause(wv_film* film) {
    if (!film) return;
    tried("film: pause", [&] {
        film->film->wish([](Wishes& w) {
            w.play = true;
            w.playing = false;
        });
    });
}

extern "C" void wv_film_speed(wv_film* film, double speed) {
    if (!film || !(speed > 0)) return;
    tried("film: speed", [&] {
        film->film->wish([speed](Wishes& w) {
            w.speed = true;
            w.speedTo = speed;
        });
    });
}

extern "C" void wv_film_volume(wv_film* film, double volume) {
    if (!film || std::isnan(volume)) return;
    tried("film: volume", [&] {
        film->film->wish([volume](Wishes& w) {
            w.volume = true;
            w.volumeTo = std::clamp(volume, 0.0, 1.0);
        });
    });
}

extern "C" double wv_film_position(wv_film* film) {
    double at = -1;
    if (film) tried("film: position", [&] { at = film->film->where(); });
    return at;
}

extern "C" bool wv_film_shown(wv_film* film, int64_t* shown, int64_t* dropped) {
    bool known = false;
    if (film) tried("film: shown", [&] { known = film->film->shown(shown, dropped); });
    return known;
}

extern "C" void wv_film_place(wv_film* film, int x, int y, int width, int height) {
    if (!film) return;
    tried("film: place", [&] {
        film->film->wish([=](Wishes& w) {
            w.place = true;
            w.x = x;
            w.y = y;
            w.width = width;
            w.height = height;
        });
    });
}

extern "C" void wv_film_close(wv_film* film) {
    if (!film) return;
    tried("film: close", [&] { film->film->close(); });
    delete film;
}

// ---------------------------------------------------------------------------------------------------------------------
// What plays, for the system
// ---------------------------------------------------------------------------------------------------------------------
namespace {

constexpr uint32_t kSessionId = 1;  // there is one

am::MonotonicDuration durationOf(int64_t ms) {
    am::MonotonicDuration d;
    d.time.seconds = ms / 1000;
    d.time.nanoseconds = static_cast<int32_t>((ms % 1000) * 1000000);
    return d;
}

int64_t msOf(const am::MonotonicDuration& d) { return d.time.seconds * 1000 + d.time.nanoseconds / 1000000; }

am::RealTimeInstant instantNow() {
    using namespace std::chrono;
    const auto ns = duration_cast<nanoseconds>(system_clock::now().time_since_epoch()).count();
    am::RealTimeInstant i;
    i.time.seconds = ns / 1000000000;
    i.time.nanoseconds = static_cast<int32_t>(ns % 1000000000);
    return i;
}

struct Refusal : ApmfBase<Refusal, am::IError> {
    const char* type;
    const char* words;
    Refusal(const char* t, const char* w) : type(t), words(w) {}
    String getTypes() { return String(type); }
    String getMessage() { return String(words); }
};

Ptr<am::IError> notSupported() {
    return Ptr<Refusal>::Make("com.amazon.apmf.NotSupportedError", "This app doesn't do that.");
}

struct Session {
    std::mutex mu;
    wv_asked heard = nullptr;
    void* user = nullptr;
    Ptr<mc::IMediaControlServerAsync> server;
    Ptr<mc::IMediaControlHandlerAsync> handler;  // outlives its registration
    Ptr<mc::MediaSessionState> state;
    Ptr<mc::MediaMetadata> about;
};

// Never taken down: the platform may ask until the process is gone.
Session& session() {
    static auto* s = new Session;
    return *s;
}

struct OnAsk : ApmfBase<OnAsk, mc::IMediaControlHandlerAsync> {
    using Answer = View<mc::IActionResponseListener>;
    using Id = View<mc::MediaSessionId>;

    static void ask(Answer answer, wv_ask what, int64_t value = 0) {
        tried("session: ask", [&] {
            wv_asked heard;
            void* user;
            {
                std::lock_guard<std::mutex> lock(session().mu);
                heard = session().heard;
                user = session().user;
            }
            if (!heard) {
                refuse(answer);
                return;
            }
            heard(user, what, value);
            if (answer) answer->onSuccess();
        });
    }
    static void refuse(Answer answer) {
        tried("session: refuse", [&] {
            if (answer) answer->onError(notSupported());
        });
    }

    void handlePlay(Answer a, Id) { ask(a, WV_ASK_PLAY); }
    void handlePause(Answer a, Id) { ask(a, WV_ASK_PAUSE); }
    void handleTogglePlayPause(Answer a, Id) { ask(a, WV_ASK_TOGGLE); }
    void handleStop(Answer a, Id) { ask(a, WV_ASK_STOP); }
    void handleStartOver(Answer a, Id) { ask(a, WV_ASK_SEEK_TO, 0); }
    void handleNext(Answer a, Id) { ask(a, WV_ASK_NEXT); }
    void handlePrevious(Answer a, Id) { ask(a, WV_ASK_PREVIOUS); }
    void handleSkipForward(Answer a, am::MonotonicDuration by, Id) { ask(a, WV_ASK_SEEK_BY, msOf(by)); }
    void handleSkipBackward(Answer a, am::MonotonicDuration by, Id) { ask(a, WV_ASK_SEEK_BY, -msOf(by)); }
    void handleSeek(Answer a, am::MonotonicDuration to, Id) { ask(a, WV_ASK_SEEK_TO, msOf(to)); }

    // Not offered in the capabilities or the manifest.
    void handleFastForward(Answer a, Id) { refuse(a); }
    void handleRewind(Answer a, Id) { refuse(a); }
    void handleSetPlaybackSpeed(Answer a, float, Id) { refuse(a); }
    void handleSetAudioVolume(Answer a, float, Id) { refuse(a); }
    void handleSetAudioTrack(Answer a, View<mc::Track>, Id) { refuse(a); }
    void handleEnableTextTrack(Answer a, View<mc::Track>, Id) { refuse(a); }
    void handleDisableTextTrack(Answer a, Id) { refuse(a); }
    void handleEnableShuffle(Answer a, bool, Id) { refuse(a); }
    void handleSetRepeatMode(Answer a, mc::RepeatMode, Id) { refuse(a); }
    void handleSetRating(Answer a, View<mt::MediaId>, float, Id) { refuse(a); }
    void handleCustomAction(Answer a, mc::Action, Id) { refuse(a); }

    void handleGetMetadataInfo(View<mc::IGetMetadataResponseListener> answer, View<mt::MediaId>) {
        tried("session: about", [&] {
            Ptr<mc::MediaMetadata> about;
            {
                std::lock_guard<std::mutex> lock(session().mu);
                about = session().about;
            }
            if (about) answer->onResponse(about);
            else answer->onError(Ptr<Refusal>::Make("com.amazon.kepler.media.control.NotAvailableError", "Nothing plays."));
        });
    }
    void handleGetSessionState(View<mc::IGetMediaSessionStateResponseListener> answer, Id) {
        tried("session: state", [&] {
            Array<Ptr<mc::MediaSessionState>> states;
            {
                std::lock_guard<std::mutex> lock(session().mu);
                if (session().state) states.push_back(session().state);
            }
            answer->onResponse(states);
        });
    }
};

Ptr<mc::MediaSessionState> stateOf(const wv_playing* p, const Ptr<mt::MediaId>& id) {
    auto capabilities = MakeBuilderFor<mc::Capabilities>();
    Array<mc::Action> actions;
    const auto can = [&](const char* name) { actions.push_back(idlConst<mc::Action>(name)); };
    if (p) {
        for (const char* name : {"PLAY", "PAUSE", "TOGGLE_PLAY_PAUSE", "STOP"}) can(name);
        if (p->can_next) can("NEXT");
        if (p->can_previous) can("PREVIOUS");
        if (p->can_seek)
            for (const char* name : {"SEEK", "SKIP_FORWARD", "SKIP_BACKWARD", "START_OVER"}) can(name);
    }
    capabilities->actions(actions);
    capabilities->speeds(Array<float>{1.0f});
    capabilities->ratings(Array<float>{});
    // Empty: any step will do.
    capabilities->forwardSkipSteps(Array<am::MonotonicDuration>{});
    capabilities->backwardSkipSteps(Array<am::MonotonicDuration>{});

    auto playback = MakeBuilderFor<mc::PlaybackState>();
    playback->playbackStatus(idlConst<mc::PlaybackStatus>(!p ? "NOT_PLAYING" : p->paused ? "PAUSED" : "PLAYING"));
    playback->playbackSpeed(p && p->speed > 0 ? static_cast<float>(p->speed) : 1.0f);
    if (p && p->position_ms >= 0) {
        auto position = MakeBuilderFor<mc::PlaybackPosition>();
        position->updatedAtTime(instantNow());
        position->position(durationOf(p->position_ms));
        playback->position(position->build().QueryInterface<mc::PlaybackPosition>());
    }

    auto sessionId = MakeBuilderFor<mc::MediaSessionId>();
    sessionId->id(kSessionId);

    auto state = MakeBuilderFor<mc::MediaSessionState>();
    state->id(sessionId->build().QueryInterface<mc::MediaSessionId>());
    state->playbackState(playback->build().QueryInterface<mc::PlaybackState>());
    state->capabilities(capabilities->build().QueryInterface<mc::Capabilities>());
    state->controls(Array<mc::Control>{});
    if (p) {
        auto info = MakeBuilderFor<mc::MediaInfo>();
        info->id(id);
        info->hasVideo(p->video);
        info->availableAudioTracks(Array<Ptr<mc::Track>>{});
        info->availableTextTracks(Array<Ptr<mc::Track>>{});
        if (p->length_ms >= 0) {
            WV_FILL(info, duration, durationOf(p->length_ms));
            if (p->can_seek) {
                WV_FILL(info, seekRangeStart, durationOf(0));
                WV_FILL(info, seekRangeEnd, durationOf(p->length_ms));
            }
        }
        state->mediaInfo(info->build().QueryInterface<mc::MediaInfo>());
    }
    return state->build().QueryInterface<mc::MediaSessionState>();
}

Ptr<mc::MediaMetadata> aboutOf(const wv_playing& p, const Ptr<mt::MediaId>& id) {
    Array<Ptr<mc::Artist>> artists;
    if (*orEmpty(p.artist)) {
        auto artist = MakeBuilderFor<mc::Artist>();
        artist->name(String(p.artist));
        artists.push_back(artist->build().QueryInterface<mc::Artist>());
    }
    Array<Ptr<mc::Artwork>> pictures;
    if (*orEmpty(p.picture)) {
        auto picture = MakeBuilderFor<mc::Artwork>();
        picture->url(String(p.picture));
        pictures.push_back(picture->build().QueryInterface<mc::Artwork>());
    }
    const String title(orEmpty(p.title)), album(orEmpty(p.album));
    auto about = MakeBuilderFor<mc::MediaMetadata>();
    about->mediaId(id);
    WV_FILL(about, title, title);
    about->authors(Array<Ptr<mc::Artist>>{});
    about->artists(artists);
    about->composers(Array<Ptr<mc::Artist>>{});
    if (!album.empty()) WV_FILL(about, album, album);
    about->artwork(pictures);
    return about->build().QueryInterface<mc::MediaMetadata>();
}

}  // namespace

extern "C" void wv_session_listen(wv_asked heard, void* user) {
    Session& s = session();
    tried("session: listen", [&] {
        {
            std::lock_guard<std::mutex> lock(s.mu);
            s.heard = heard;
            s.user = user;
            if (s.server) return;
        }
        auto instance = vp_internal_instance();
        if (!instance) throw std::runtime_error("the app has not started yet");
        auto server = GetProcessObject()
                          ->getComponent("/com.amazon.kepler.media.control.server")
                          .QueryInterface<mc::IMediaControlServerComponentAsync>()
                          ->getOrMakeServer();
        Ptr<mc::IMediaControlHandlerAsync> handler = Ptr<OnAsk>::Make();
        {
            // Before it is registered, which may bring the first question at once.
            std::lock_guard<std::mutex> lock(s.mu);
            s.handler = handler;
            if (!s.state) s.state = stateOf(nullptr, nullptr);
        }
        server->setHandlerForComponent(handler, instance);
        Array<Ptr<mc::MediaSessionState>> states;
        {
            std::lock_guard<std::mutex> lock(s.mu);
            s.server = server;
            states.push_back(s.state);
        }
        server->updateMediaSessionStates(states);
    });
}

extern "C" void wv_session_tell(const wv_playing* playing) {
    Session& s = session();
    tried("session: tell", [&] {
        Ptr<mt::MediaId> id;
        Ptr<mc::MediaMetadata> about;
        if (playing) {
            // The same words are the same thing; they also tell the system when to ask about it again.
            auto made = MakeBuilderFor<mt::MediaId>();
            const std::string name = std::string(orEmpty(playing->artist)) + "\n" + orEmpty(playing->album) + "\n" +
                                     orEmpty(playing->title);
            made->contentId(String(std::to_string(std::hash<std::string>{}(name))));
            made->catalogName(String(VEGA_PACKAGE_ID));
            id = made->build().QueryInterface<mt::MediaId>();
            about = aboutOf(*playing, id);
        }
        auto state = stateOf(playing, id);
        Ptr<mc::IMediaControlServerAsync> server;
        {
            std::lock_guard<std::mutex> lock(s.mu);
            s.state = state;
            s.about = about;
            server = s.server;
        }
        if (server) server->updateMediaSessionStates(Array<Ptr<mc::MediaSessionState>>{state});
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// Reading out
// ---------------------------------------------------------------------------------------------------------------------
namespace {

struct Reader {
    std::mutex mu;
    std::condition_variable changed;
    bool running = false, fresh = false;
    std::string words;
};

Reader& reader() {
    static auto* r = new Reader;
    return *r;
}

std::atomic<bool> gReads{false};

struct OnReads : ApmfBase<OnReads, a11y::IEnabledStateListener> {
    void onEnabledStateChanged(bool enabled) { gReads = enabled; }
};

// Only the newest words are read. Talking to the service may take a while, so it happens here and not in wv_read().
void readOut() {
    Ptr<tts::ITtsAsyncClientService2> service;
    Ptr<tts::IAsyncClient> client;
    Ptr<tts::IUtteranceContext> reading;
    for (;;) {
        std::string words;
        {
            Reader& r = reader();
            std::unique_lock<std::mutex> lock(r.mu);
            r.changed.wait(lock, [&] { return r.fresh; });
            r.fresh = false;
            words.swap(r.words);
        }
        if (words.empty() && !client) continue;
        const bool done = tried("reading out", [&] {
            if (!client) {
                service = GetProcessObject()
                              ->getComponent("/com.amazon.kepler.tts")
                              .QueryInterface<tts::ITtsAsyncClientService2>();
                client = service->getOrMakeAsyncClient();
            }
            client->cancelAll();
            reading = nullptr;
            if (words.empty()) return;
            auto builder = service->makeUtteranceBuilder();
            builder->inputText(words);
            builder->inputFormatType(idlConst<tts::InputFormatType>("TEXT_PLAIN"));
            reading = client->speak(builder->build(), nullptr);
        });
        if (!done) client = nullptr;  // the service may have gone: a new one next time
    }
}

}  // namespace

extern "C" bool wv_reads(void) {
    static std::once_flag once;
    tried("screen reader", [] {
        std::call_once(once, [] {
            // Kept for good: the listener outlives its registration.
            static auto* settings = new Ptr<a11y::IAccessibilitySettings>;
            static auto* listener = new Ptr<OnReads>;
            static auto* sub = new Ptr<am::ISubscription>;
            tried("screen reader", [] {
                *settings = GetProcessObject()
                                ->getComponent("/com.amazon.kepler.a11y.settings")
                                .QueryInterface<a11y::IAccessibilitySettings>();
                *listener = Ptr<OnReads>::Make();
                tried("screen reader: changes", [] { *sub = (*settings)->addScreenReaderStateListener(*listener); });
                gReads = (*settings)->isScreenReaderEnabled();
            });
        });
    });
    return gReads;
}

extern "C" void wv_read(const char* words) {
    tried("reading out", [&] {
        Reader& r = reader();
        std::lock_guard<std::mutex> lock(r.mu);
        r.words = orEmpty(words);
        r.fresh = true;
        if (!r.running) {
            std::thread(readOut).detach();
            r.running = true;
        }
        r.changed.notify_all();
    });
}
