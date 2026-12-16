use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_av_foundation::{
    AVLayerVideoGravityResizeAspect, AVMediaCharacteristicAudible, AVMediaCharacteristicLegible, AVMediaSelectionGroup,
    AVPlayer, AVPlayerItem, AVPlayerItemStatus, AVPlayerLayer, AVPlayerTimeControlStatus,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_media::CMTime;
use objc2_foundation::{NSString, NSURL};
use objc2_quartz_core::{CALayer, CATransaction};
use raw_window_handle::RawWindowHandle;

use crate::{Kind, Player, State, Status, Track};

/// Fine enough for any frame rate people use.
const TIMESCALE: i32 = 600;

pub struct Apple {
    main: MainThreadMarker,
    player: Retained<AVPlayer>,
    layer: Retained<AVPlayerLayer>,
    /// The window's own layer, which ours goes into.
    window: Option<Retained<CALayer>>,
    item: Option<Retained<AVPlayerItem>>,
    /// Whether the system counts down from the top, as everything here does. On a Mac it may not.
    flipped: bool,
    speed: f64,
    volume: f64,
}

impl Apple {
    pub fn new() -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("The player has to be made on the main thread.")?;
        // SAFETY: plain constructors, on the main thread.
        let (player, layer) = unsafe {
            let player = AVPlayer::new(main);
            let layer = AVPlayerLayer::playerLayerWithPlayer(Some(&player));
            if let Some(fit) = AVLayerVideoGravityResizeAspect {
                layer.setVideoGravity(fit);
            }
            (player, layer)
        };
        Ok(Self { main, player, layer, window: None, item: None, flipped: true, speed: 1.0, volume: 1.0 })
    }
}

fn time(seconds: f64) -> CMTime {
    // SAFETY: makes a value from two numbers.
    unsafe { CMTime::with_seconds(seconds.max(0.0), TIMESCALE) }
}

fn seconds(time: CMTime) -> Option<f64> {
    // SAFETY: reads a value.
    let seconds = unsafe { time.seconds() };
    seconds.is_finite().then_some(seconds)
}

impl Apple {
    /// The options the film offers of one kind, which are there once it's ready.
    fn group(&self, kind: Kind) -> Option<Retained<AVMediaSelectionGroup>> {
        let item = self.item.as_ref()?;
        let characteristic = match kind {
            Kind::Audio => unsafe { AVMediaCharacteristicAudible },
            Kind::Subtitles => unsafe { AVMediaCharacteristicLegible },
        }?;
        // SAFETY: reads, on the main thread. The asynchronous way needs a block for what's ready by now.
        #[allow(deprecated)]
        unsafe {
            item.asset().mediaSelectionGroupForMediaCharacteristic(characteristic)
        }
    }
}

impl Player for Apple {
    fn attach(&mut self, window: RawWindowHandle) {
        self.window = match window {
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(handle) => {
                // SAFETY: the window's own view, which is alive, on the main thread.
                let view: &objc2_app_kit::NSView = unsafe { handle.ns_view.cast().as_ref() };
                view.setWantsLayer(true);
                let layer = view.layer();
                self.flipped = view.isFlipped() || layer.as_ref().is_some_and(|layer| layer.contentsAreFlipped());
                layer
            }
            #[cfg(any(target_os = "ios", target_os = "tvos"))]
            RawWindowHandle::UiKit(handle) => {
                // SAFETY: the window's own view, which is alive, on the main thread.
                let view: &objc2_ui_kit::UIView = unsafe { handle.ui_view.cast().as_ref() };
                Some(view.layer())
            }
            _ => None,
        };
    }

    fn open(&mut self, url: &str, start: f64) -> Result<(), String> {
        debug_assert!(self.main == MainThreadMarker::new().expect("used from the main thread"));
        let window = self.window.as_ref().ok_or("There's no window to play in yet.")?;
        let url = NSURL::URLWithString(&NSString::from_str(url)).ok_or("That address can't be played.")?;
        // SAFETY: on the main thread, with objects made here.
        unsafe {
            let item = AVPlayerItem::initWithURL(AVPlayerItem::alloc(self.main), &url);
            self.player.replaceCurrentItemWithPlayerItem(Some(&item));
            if start > 0.0 {
                self.player.seekToTime(time(start));
            }
            self.item = Some(item);
        }
        // At the very bottom, so the app draws over it.
        window.insertSublayer_atIndex(&self.layer, 0);
        self.play();
        Ok(())
    }

    fn place(&mut self, x: f64, y: f64, width: f64, height: f64, _: f64) {
        let Some(window) = &self.window else { return };
        let y = if self.flipped { y } else { window.bounds().size.height - y - height };
        // The system would glide it there otherwise, behind a window that has already changed.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.setFrame(CGRect::new(CGPoint::new(x, y), CGSize::new(width, height)));
        CATransaction::commit();
    }

    fn play(&mut self) {
        // SAFETY: on the main thread.
        unsafe { self.player.play() };
    }

    fn pause(&mut self) {
        // SAFETY: on the main thread.
        unsafe { self.player.pause() };
    }

    fn seek(&mut self, seconds: f64) {
        // SAFETY: on the main thread.
        unsafe { self.player.seekToTime(time(seconds)) };
    }

    fn mute(&mut self, muted: bool) {
        // SAFETY: on the main thread.
        unsafe { self.player.setMuted(muted) };
    }

    fn tracks(&self, kind: Kind) -> Vec<Track> {
        let (Some(item), Some(group)) = (&self.item, self.group(kind)) else { return Vec::new() };
        // SAFETY: reads, on the main thread.
        unsafe {
            let chosen = item.currentMediaSelection().selectedMediaOptionInMediaSelectionGroup(&group);
            group
                .options()
                .iter()
                .enumerate()
                .map(|(at, option)| Track {
                    id: at as i64,
                    language: option.extendedLanguageTag().map(|tag| tag.to_string()),
                    title: Some(option.displayName().to_string()),
                    selected: chosen.as_ref() == Some(&option),
                })
                .collect()
        }
    }

    fn select(&mut self, kind: Kind, track: Option<i64>) {
        let (Some(item), Some(group)) = (&self.item, self.group(kind)) else { return };
        // SAFETY: on the main thread, with what the asset itself gave.
        unsafe {
            match track {
                Some(at) => {
                    let options = group.options();
                    let option = usize::try_from(at).ok().and_then(|at| options.iter().nth(at));
                    if option.is_some() {
                        item.selectMediaOption_inMediaSelectionGroup(option.as_deref(), &group);
                    }
                }
                None if kind == Kind::Subtitles => item.selectMediaOption_inMediaSelectionGroup(None, &group),
                None => item.selectMediaOptionAutomaticallyInMediaSelectionGroup(&group),
            }
        }
    }

    fn speed(&self) -> f64 {
        self.speed
    }

    fn set_speed(&mut self, speed: f64) {
        self.speed = crate::within(speed);
        // SAFETY: on the main thread. A rate is only changed when it's going, so that it doesn't start by itself.
        unsafe {
            self.player.setDefaultRate(self.speed as f32);
            if self.player.rate() != 0.0 {
                self.player.setRate(self.speed as f32);
            }
        }
    }

    fn volume(&self) -> f64 {
        self.volume
    }

    fn set_volume(&mut self, volume: f64) {
        self.volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
        // SAFETY: on the main thread.
        unsafe { self.player.setVolume(self.volume as f32) };
    }

    fn stop(&mut self) {
        self.pause();
        // SAFETY: on the main thread.
        unsafe { self.player.replaceCurrentItemWithPlayerItem(None) };
        self.item = None;
        self.layer.removeFromSuperlayer();
    }

    fn status(&self) -> Status {
        let Some(item) = &self.item else { return Status::default() };
        // SAFETY: reads, on the main thread.
        let (position, duration, ready, control) = unsafe {
            (
                seconds(self.player.currentTime()),
                seconds(item.duration()),
                item.status(),
                self.player.timeControlStatus(),
            )
        };
        let position = position.unwrap_or(0.0);
        let over = duration.is_some_and(|duration| duration > 0.0 && position >= duration - 0.05);
        let state = match (ready, control) {
            (AVPlayerItemStatus::Failed, _) => State::Failed,
            (AVPlayerItemStatus::Unknown, _) => State::Loading,
            (_, AVPlayerTimeControlStatus::Paused) if over => State::Ended,
            (_, AVPlayerTimeControlStatus::Paused) => State::Paused,
            (_, AVPlayerTimeControlStatus::Playing) => State::Playing,
            _ => State::Loading,
        };
        Status { position, duration, state }
    }
}

impl Drop for Apple {
    fn drop(&mut self) {
        self.stop();
    }
}
