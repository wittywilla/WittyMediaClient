//! Apple's own player, over the app: it has the AirPlay button, and sends picture and sound to a television.

use std::ffi::c_void;

use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSString, NSURL};
use objc2_ui_kit::UIApplication;

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: CoreMedia's own struct, field for field.
unsafe impl Encode for CMTime {
    const ENCODING: Encoding =
        Encoding::Struct("?", &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING]);
}
// SAFETY: a pointer to the above.
unsafe impl RefEncode for CMTime {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

#[link(name = "AVKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMTimeMakeWithSeconds(seconds: f64, timescale: i32) -> CMTime;
    fn CMTimeGetSeconds(time: CMTime) -> f64;
}

pub(super) struct Airing {
    player: Retained<AnyObject>,
    screen: Retained<AnyObject>,
    started: f64,
}

impl Airing {
    /// Presents the player and starts it. On the main thread.
    #[allow(deprecated, reason = "the key window is the one the app is in")]
    pub(super) fn start(url: &str, at: f64, muted: bool) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let window = UIApplication::sharedApplication(mtm).keyWindow()?;
        let over = window.rootViewController()?;
        let url = NSURL::URLWithString(&NSString::from_str(url))?;
        let player_class = AnyClass::get(c"AVPlayer")?;
        let screen_class = AnyClass::get(c"AVPlayerViewController")?;
        // SAFETY: each call is the class's own, with the kinds of argument it takes.
        unsafe {
            let player: Retained<AnyObject> = msg_send![player_class, playerWithURL: &*url];
            let () = msg_send![&*player, setMuted: Bool::new(muted)];
            let screen: Retained<AnyObject> = msg_send![screen_class, new];
            let () = msg_send![&*screen, setPlayer: &*player];
            // It would take the player off the screen, which here means closed.
            let () = msg_send![&*screen, setAllowsPictureInPicturePlayback: Bool::NO];
            let () = msg_send![&*player, seekToTime: CMTimeMakeWithSeconds(at, 600)];
            let () = msg_send![&*over, presentViewController: &*screen, animated: true,
                completion: std::ptr::null::<c_void>().cast::<block2::DynBlock<dyn Fn()>>()];
            let () = msg_send![&*player, play];
            Some(Self { player, screen, started: at })
        }
    }

    /// Once the person has closed it: where it got to, and it is silent.
    pub(super) fn closed_at(&self) -> Option<f64> {
        // SAFETY: properties of the two objects made above, on the main thread.
        unsafe {
            let over: Option<Retained<AnyObject>> = msg_send![&*self.screen, presentingViewController];
            let going: Bool = msg_send![&*self.screen, isBeingDismissed];
            if over.is_some() || going.as_bool() {
                return None;
            }
            let time: CMTime = msg_send![&*self.player, currentTime];
            let () = msg_send![&*self.player, pause];
            let at = CMTimeGetSeconds(time);
            Some(if at.is_finite() && at > 0.0 { at } else { self.started })
        }
    }
}

impl Drop for Airing {
    fn drop(&mut self) {
        // SAFETY: the player made above.
        let () = unsafe { msg_send![&*self.player, pause] };
    }
}
