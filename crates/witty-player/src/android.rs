//! Android's own MediaPlayer, in a SurfaceView under the window's drawing. Nothing here needs Java code in the app.
//!
//! It's a first engine, for what every device can play. Media3 takes its place; see docs/RUST-REBUILD.md.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use android_activity::AndroidApp;
use jni::errors::Result as Jni;
use jni::objects::{Global, JObject, JObjectArray, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};
use raw_window_handle::RawWindowHandle;

use crate::{Kind, Player, State, Status, Track};

/// How often the player is asked how far it is.
const ASK: Duration = Duration::from_millis(200);
/// How long Android gets to make the view the film is drawn in.
const VIEW: Duration = Duration::from_secs(5);
const CENTER: i32 = 17;
const FILL: i32 = -1;
const TRANSLUCENT: i32 = -3;

enum Order {
    Play,
    Pause,
    Seek(f64),
    /// Whether it's silent, and how loud it is otherwise.
    Sound(bool, f64),
    Speed(f64),
    Select(Kind, Option<i64>),
}

/// What the film has, which its thread reads from Android once it's ready.
#[derive(Default)]
struct Tracks {
    audio: Vec<Track>,
    subtitles: Vec<Track>,
}

/// One opened film. Its thread ends when this is dropped, and takes the view away.
struct Film {
    orders: Sender<Order>,
    status: Arc<Mutex<Status>>,
    tracks: Arc<Mutex<Tracks>>,
}

pub struct Android {
    app: AndroidApp,
    muted: bool,
    volume: f64,
    speed: f64,
    /// Where the picture goes, in pixels.
    size: Arc<Mutex<(f64, f64)>>,
    film: Option<Film>,
}

impl Android {
    pub fn new(app: AndroidApp) -> Self {
        Self { app, muted: false, volume: 1.0, speed: 1.0, size: Arc::default(), film: None }
    }

    fn order(&self, order: Order) {
        if let Some(film) = &self.film {
            // It has ended, or failed, if it isn't listening.
            let _ = film.orders.send(order);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_java<T>(app: &AndroidApp, work: impl FnOnce(&mut Env, &JObject) -> Jni<T>) -> Jni<T> {
    // SAFETY: the running activity's own virtual machine and object, which outlive the window.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let done = work(env, &activity);
        if done.is_err() {
            env.exception_clear();
        }
        // It isn't ours to let go of.
        let _ = activity.into_raw();
        done
    })
}

/// Views may only be touched on Android's main thread.
fn on_main(app: &AndroidApp, what: &'static str, work: impl FnOnce(&mut Env, &JObject) -> Jni<()> + Send + 'static) {
    let here = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        if let Err(error) = with_java(&here, work) {
            log::error!("{what}: {error}");
        }
    }));
}

/// The video's, then the one over it. Empty until Android has made them.
type View = Arc<Mutex<Vec<Global<JObject<'static>>>>>;

fn add(env: &mut Env, activity: &JObject, view: &JObject, (width, height): (i32, i32)) -> Jni<()> {
    let layout = layout(env, width, height)?;
    let signature = jni_sig!("(Landroid/view/View;Landroid/view/ViewGroup$LayoutParams;)V");
    let args = [JValue::Object(view), JValue::Object(&layout)];
    env.call_method(activity, jni_str!("addContentView"), signature, &args)?;
    Ok(())
}

fn add_view(app: &AndroidApp) -> View {
    let view = View::default();
    let made = view.clone();
    on_main(app, "No view for video", move |env, activity| {
        let args = [JValue::Object(activity)];
        let surface =
            env.new_object(jni_str!("android/view/SurfaceView"), jni_sig!("(Landroid/content/Context;)V"), &args)?;
        // One pixel until the film's shape is known.
        add(env, activity, &surface, (1, 1))?;
        // Android skips the window's own drawing over a video unless a view is there. This one draws nothing.
        let cover = env.new_object(jni_str!("android/view/View"), jni_sig!("(Landroid/content/Context;)V"), &args)?;
        add(env, activity, &cover, (FILL, FILL))?;
        *lock(&made) = vec![env.new_global_ref(&surface)?, env.new_global_ref(&cover)?];
        Ok(())
    });
    view
}

fn layout<'a>(env: &mut Env<'a>, width: i32, height: i32) -> Jni<JObject<'a>> {
    let args = [JValue::Int(width), JValue::Int(height), JValue::Int(CENTER)];
    env.new_object(jni_str!("android/widget/FrameLayout$LayoutParams"), jni_sig!("(III)V"), &args)
}

fn remove_view(app: &AndroidApp, view: View) {
    on_main(app, "The video's view stayed", move |env, _| {
        for view in lock(&view).drain(..) {
            let signature = jni_sig!("()Landroid/view/ViewParent;");
            let parent = env.call_method(&view, jni_str!("getParent"), signature, &[])?.l()?;
            if !parent.is_null() {
                let args = [JValue::Object(&view)];
                env.call_method(&parent, jni_str!("removeView"), jni_sig!("(Landroid/view/View;)V"), &args)?;
            }
        }
        Ok(())
    });
}

fn size_view(app: &AndroidApp, view: &View, (width, height): (i32, i32)) {
    let view = view.clone();
    on_main(app, "The video has the wrong size", move |env, _| {
        let held = lock(&view);
        let Some(view) = held.first() else { return Ok(()) };
        let layout = layout(env, width, height)?;
        let args = [JValue::Object(&layout)];
        env.call_method(
            view,
            jni_str!("setLayoutParams"),
            jni_sig!("(Landroid/view/ViewGroup$LayoutParams;)V"),
            &args,
        )?;
        Ok(())
    });
}

/// Waits for the view's surface, and gives it to the player.
fn give_surface(env: &mut Env, view: &View, player: &JObject) -> Jni<bool> {
    let until = Instant::now() + VIEW;
    while Instant::now() < until {
        if let Some(view) = lock(view).first() {
            let holder = jni_sig!("()Landroid/view/SurfaceHolder;");
            let holder = env.call_method(view, jni_str!("getHolder"), holder, &[])?.l()?;
            let surface =
                env.call_method(&holder, jni_str!("getSurface"), jni_sig!("()Landroid/view/Surface;"), &[])?.l()?;
            if !surface.is_null() && env.call_method(&surface, jni_str!("isValid"), jni_sig!("()Z"), &[])?.z()? {
                let args = [JValue::Object(&holder)];
                env.call_method(player, jni_str!("setDisplay"), jni_sig!("(Landroid/view/SurfaceHolder;)V"), &args)?;
                return Ok(true);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(false)
}

fn number(env: &mut Env, player: &JObject, name: &'static jni::strings::JNIStr) -> Jni<i32> {
    env.call_method(player, name, jni_sig!("()I"), &[])?.i()
}

fn sound(env: &mut Env, player: &JObject, muted: bool, volume: f64) -> Jni<()> {
    let volume = JValue::Float(if muted { 0.0 } else { volume as f32 });
    env.call_method(player, jni_str!("setVolume"), jni_sig!("(FF)V"), &[volume, volume])?;
    Ok(())
}

/// Plays faster or slower, without changing the pitch.
fn speed(env: &mut Env, player: &JObject, speed: f64) -> Jni<()> {
    let params = env.new_object(jni_str!("android/media/PlaybackParams"), jni_sig!("()V"), &[])?;
    let args = [JValue::Float(speed as f32)];
    let signature = jni_sig!("(F)Landroid/media/PlaybackParams;");
    env.call_method(&params, jni_str!("setSpeed"), signature, &args)?;
    let args = [JValue::Object(&params)];
    env.call_method(player, jni_str!("setPlaybackParams"), jni_sig!("(Landroid/media/PlaybackParams;)V"), &args)?;
    Ok(())
}

/// `MediaPlayer.TrackInfo`'s own numbers for the kinds of track.
const AUDIO: i32 = 2;
const TIMED_TEXT: i32 = 3;
const SUBTITLE: i32 = 4;

/// The sound and subtitle tracks, each with the number Android selects it by.
fn list(env: &mut Env, player: &JObject) -> Jni<Tracks> {
    let signature = jni_sig!("()[Landroid/media/MediaPlayer$TrackInfo;");
    let infos = env.call_method(player, jni_str!("getTrackInfo"), signature, &[])?.l()?;
    if infos.is_null() {
        return Ok(Tracks::default());
    }
    let infos = JObjectArray::<JObject>::cast_local(env, infos)?;
    let mut tracks = Tracks::default();
    for at in 0..infos.len(env)? {
        let info = infos.get_element(env, at)?;
        let of = env.call_method(&info, jni_str!("getTrackType"), jni_sig!("()I"), &[])?.i()?;
        let kind = match of {
            AUDIO => Kind::Audio,
            TIMED_TEXT | SUBTITLE => Kind::Subtitles,
            _ => continue,
        };
        let language = env.call_method(&info, jni_str!("getLanguage"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        let language = if language.is_null() {
            None
        } else {
            let language = env.cast_local::<JString>(language)?;
            Some(language.try_to_string(env)?).filter(|tag| !tag.is_empty() && tag != "und")
        };
        let chosen =
            env.call_method(player, jni_str!("getSelectedTrack"), jni_sig!("(I)I"), &[JValue::Int(of)])?.i()?;
        let track = Track { id: at as i64, language, title: None, selected: chosen == at as i32 };
        match kind {
            Kind::Audio => tracks.audio.push(track),
            Kind::Subtitles => tracks.subtitles.push(track),
        }
    }
    Ok(tracks)
}

/// Chooses a track by its number, or takes subtitles away.
fn choose(env: &mut Env, player: &JObject, kind: Kind, track: Option<i64>, listed: &Tracks) -> Jni<()> {
    let tracks = if kind == Kind::Audio { &listed.audio } else { &listed.subtitles };
    match track {
        Some(id) if tracks.iter().any(|track| track.id == id) => {
            let args = [JValue::Int(id as i32)];
            env.call_method(player, jni_str!("selectTrack"), jni_sig!("(I)V"), &args)?;
        }
        None if kind == Kind::Subtitles => {
            for track in tracks.iter().filter(|track| track.selected) {
                let args = [JValue::Int(track.id as i32)];
                env.call_method(player, jni_str!("deselectTrack"), jni_sig!("(I)V"), &args)?;
            }
        }
        // The film's own sound is what it started with, and Android has no way to ask for it again.
        _ => {}
    }
    Ok(())
}

fn seek(env: &mut Env, player: &JObject, seconds: f64) -> Jni<()> {
    let args = [JValue::Int((seconds.max(0.0) * 1000.0) as i32)];
    env.call_method(player, jni_str!("seekTo"), jni_sig!("(I)V"), &args)?;
    Ok(())
}

struct Opening {
    app: AndroidApp,
    url: String,
    start: f64,
    muted: bool,
    volume: f64,
    speed: f64,
    tracks: Arc<Mutex<Tracks>>,
    size: Arc<Mutex<(f64, f64)>>,
    status: Arc<Mutex<Status>>,
    orders: Receiver<Order>,
}

impl Opening {
    fn run(self) {
        let view = add_view(&self.app);
        let played = with_java(&self.app, |env, _| {
            let player = env.new_object(jni_str!("android/media/MediaPlayer"), jni_sig!("()V"), &[])?;
            let played = self.play(env, &player, &view);
            if played.is_err() {
                env.exception_clear();
            }
            env.call_method(&player, jni_str!("release"), jni_sig!("()V"), &[])?;
            played
        });
        if let Err(error) = played {
            log::warn!("The film stopped: {error}");
            lock(&self.status).state = State::Failed;
        }
        remove_view(&self.app, view);
    }

    fn play(&self, env: &mut Env, player: &JObject, view: &View) -> Jni<()> {
        let url = env.new_string(&self.url)?;
        let args = [JValue::Object(&url)];
        env.call_method(player, jni_str!("setDataSource"), jni_sig!("(Ljava/lang/String;)V"), &args)?;
        if !give_surface(env, view, player)? {
            log::warn!("Android made no view for the video");
        }
        sound(env, player, self.muted, self.volume)?;
        // Slow, as it asks the server. That's why this has a thread of its own.
        env.call_method(player, jni_str!("prepare"), jni_sig!("()V"), &[])?;
        if self.start > 0.0 {
            seek(env, player, self.start)?;
        }
        // Some of what Android has can't be listed, and that's no reason to stop the film.
        let listed = list(env, player).unwrap_or_else(|error| {
            env.exception_clear();
            log::warn!("Android wouldn't list the tracks: {error}");
            Tracks::default()
        });
        env.call_method(player, jni_str!("start"), jni_sig!("()V"), &[])?;
        if (self.speed - 1.0).abs() > f64::EPSILON && speed(env, player, self.speed).is_err() {
            env.exception_clear();
        }
        *lock(&self.tracks) = listed;

        let film = (number(env, player, jni_str!("getVideoWidth"))?, number(env, player, jni_str!("getVideoHeight"))?);
        let duration = Some(f64::from(number(env, player, jni_str!("getDuration"))?) / 1000.0).filter(|all| *all > 0.0);
        let mut shown = (0, 0);
        let mut wants = true;
        let mut last = 0.0;
        loop {
            let fits = fit(film, *lock(&self.size));
            if fits != shown {
                shown = fits;
                size_view(&self.app, view, fits);
            }
            let position = f64::from(number(env, player, jni_str!("getCurrentPosition"))?) / 1000.0;
            let playing = env.call_method(player, jni_str!("isPlaying"), jni_sig!("()Z"), &[])?.z()?;
            // At the end, some versions of Android say they're back at the start.
            if playing {
                last = position;
            }
            let over = !playing && duration.is_some_and(|all| last >= all - 1.0);
            let position = if over { duration.unwrap_or(position) } else { position };
            let state = match (playing, wants) {
                (true, _) => State::Playing,
                (false, true) if over => State::Ended,
                (false, true) => State::Loading,
                (false, false) => State::Paused,
            };
            *lock(&self.status) = Status { position, duration, state };

            match self.orders.recv_timeout(ASK) {
                Ok(Order::Play) => {
                    wants = true;
                    env.call_method(player, jni_str!("start"), jni_sig!("()V"), &[])?;
                }
                Ok(Order::Pause) => {
                    wants = false;
                    env.call_method(player, jni_str!("pause"), jni_sig!("()V"), &[])?;
                }
                Ok(Order::Seek(to)) => {
                    last = to;
                    seek(env, player, to)?;
                }
                Ok(Order::Sound(muted, volume)) => sound(env, player, muted, volume)?,
                Ok(Order::Speed(to)) => {
                    // A speed some phones refuse is no reason to stop the film.
                    if speed(env, player, to).is_err() {
                        env.exception_clear();
                    }
                    // Setting it can start what was paused.
                    if !wants {
                        env.call_method(player, jni_str!("pause"), jni_sig!("()V"), &[])?;
                    }
                }
                Ok(Order::Select(kind, track)) => {
                    let mut listed = lock(&self.tracks);
                    if choose(env, player, kind, track, &listed).is_err() {
                        env.exception_clear();
                    }
                    // What Android now says is chosen.
                    match list(env, player) {
                        Ok(now) => *listed = now,
                        Err(_) => env.exception_clear(),
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }
}

/// The largest size of the film's shape that fits.
fn fit((width, height): (i32, i32), (wide, high): (f64, f64)) -> (i32, i32) {
    if width <= 0 || height <= 0 {
        return (1, 1);
    }
    let scale = (wide / f64::from(width)).min(high / f64::from(height));
    ((f64::from(width) * scale) as i32, (f64::from(height) * scale) as i32)
}

impl Player for Android {
    fn attach(&mut self, _: RawWindowHandle) {
        static ONCE: AtomicBool = AtomicBool::new(false);
        if ONCE.swap(true, Ordering::Relaxed) {
            return;
        }
        // Lets what's under the window's drawing show where nothing is drawn.
        on_main(&self.app, "Video won't show", |env, activity| {
            let window =
                env.call_method(activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
            let args = [JValue::Int(TRANSLUCENT)];
            env.call_method(&window, jni_str!("setFormat"), jni_sig!("(I)V"), &args)?;
            Ok(())
        });
    }

    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        let (orders, receiver) = channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let tracks = Arc::new(Mutex::new(Tracks::default()));
        let opening = Opening {
            app: self.app.clone(),
            url: url.to_owned(),
            start,
            muted: self.muted,
            volume: self.volume,
            speed: self.speed,
            tracks: tracks.clone(),
            size: self.size.clone(),
            status: status.clone(),
            orders: receiver,
        };
        std::thread::spawn(move || opening.run());
        self.film = Some(Film { orders, status, tracks });
        Ok(())
    }

    fn place(&mut self, _: f64, _: f64, width: f64, height: f64, scale: f64) {
        *lock(&self.size) = (width * scale, height * scale);
    }

    fn play(&mut self) {
        self.order(Order::Play);
    }

    fn pause(&mut self) {
        self.order(Order::Pause);
    }

    fn seek(&mut self, seconds: f64) {
        self.order(Order::Seek(seconds));
    }

    fn mute(&mut self, muted: bool) {
        self.muted = muted;
        self.order(Order::Sound(muted, self.volume));
    }

    fn tracks(&self, kind: Kind) -> Vec<Track> {
        let Some(film) = &self.film else { return Vec::new() };
        let tracks = lock(&film.tracks);
        match kind {
            Kind::Audio => tracks.audio.clone(),
            Kind::Subtitles => tracks.subtitles.clone(),
        }
    }

    fn select(&mut self, kind: Kind, track: Option<i64>) {
        self.order(Order::Select(kind, track));
    }

    fn speed(&self) -> f64 {
        self.speed
    }

    fn set_speed(&mut self, speed: f64) {
        self.speed = crate::within(speed);
        self.order(Order::Speed(self.speed));
    }

    fn volume(&self) -> f64 {
        self.volume
    }

    fn set_volume(&mut self, volume: f64) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        self.order(Order::Sound(self.muted, self.volume));
    }

    fn stop(&mut self) {
        self.film = None;
    }

    fn status(&self) -> Status {
        self.film.as_ref().map(|film| *lock(&film.status)).unwrap_or_default()
    }
}
