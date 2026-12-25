//! What an iPhone, an iPad or an Apple TV says is playing, on the lock screen, in Control Center and on an iPhone's
//! remote, and the buttons there.

use std::path::PathBuf;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSArray, NSMutableDictionary, NSNumber, NSString};
use objc2_media_player::{
    MPChangePlaybackPositionCommandEvent, MPChangePlaybackRateCommandEvent, MPMediaItemPropertyAlbumTitle,
    MPMediaItemPropertyArtist, MPMediaItemPropertyArtwork, MPMediaItemPropertyComments,
    MPMediaItemPropertyPlaybackDuration, MPMediaItemPropertyTitle, MPNowPlayingInfoCenter,
    MPNowPlayingInfoPropertyDefaultPlaybackRate, MPNowPlayingInfoPropertyElapsedPlaybackTime,
    MPNowPlayingInfoPropertyIsLiveStream, MPNowPlayingInfoPropertyMediaType,
    MPNowPlayingInfoPropertyPlaybackQueueCount, MPNowPlayingInfoPropertyPlaybackQueueIndex,
    MPNowPlayingInfoPropertyPlaybackRate, MPNowPlayingPlaybackState, MPRemoteCommand, MPRemoteCommandCenter,
    MPRemoteCommandEvent, MPRemoteCommandHandlerStatus,
};

use super::{Heard, Inbox, Now};

/// The speeds a book offers.
const SPEEDS: [f64; 6] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    width: f64,
    height: f64,
}

// SAFETY: a CGSize is two doubles.
unsafe impl Encode for Size {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

#[derive(Default)]
pub struct Card {
    listens: bool,
    /// The picture last made into the system's kind, and its file.
    art: Option<(PathBuf, Retained<AnyObject>)>,
}

/// Listens to the buttons, once for as long as the app runs.
fn listen() {
    // SAFETY: the system's one centre, on the main thread, with handlers that touch only the inbox.
    unsafe {
        let centre = MPRemoteCommandCenter::sharedCommandCenter();
        let on = |command: &MPRemoteCommand, heard: Heard| {
            let handler = RcBlock::new(move |_: NonNull<MPRemoteCommandEvent>| {
                Inbox::shared().put(heard.clone());
                MPRemoteCommandHandlerStatus::Success
            });
            command.addTargetWithHandler(&handler);
        };
        on(&centre.playCommand(), Heard::Play);
        on(&centre.pauseCommand(), Heard::Pause);
        on(&centre.togglePlayPauseCommand(), Heard::PlayPause);
        on(&centre.stopCommand(), Heard::Stop);
        on(&centre.nextTrackCommand(), Heard::Next);
        on(&centre.previousTrackCommand(), Heard::Previous);
        on(&centre.skipForwardCommand(), Heard::On);
        on(&centre.skipBackwardCommand(), Heard::Back);
        let seek = RcBlock::new(|event: NonNull<MPRemoteCommandEvent>| {
            // The event lives for as long as the call.
            match event.as_ref().downcast_ref::<MPChangePlaybackPositionCommandEvent>() {
                Some(event) => {
                    Inbox::shared().put(Heard::Seek(event.positionTime()));
                    MPRemoteCommandHandlerStatus::Success
                }
                None => MPRemoteCommandHandlerStatus::CommandFailed,
            }
        });
        centre.changePlaybackPositionCommand().addTargetWithHandler(&seek);
        let rate = RcBlock::new(|event: NonNull<MPRemoteCommandEvent>| {
            // The event lives for as long as the call.
            match event.as_ref().downcast_ref::<MPChangePlaybackRateCommandEvent>() {
                Some(event) => {
                    Inbox::shared().put(Heard::Speed(f64::from(event.playbackRate())));
                    MPRemoteCommandHandlerStatus::Success
                }
                None => MPRemoteCommandHandlerStatus::CommandFailed,
            }
        });
        centre.changePlaybackRateCommand().addTargetWithHandler(&rate);
    }
}

fn numbers(values: &[f64]) -> Retained<NSArray<NSNumber>> {
    NSArray::from_retained_slice(&values.iter().map(|value| NSNumber::new_f64(*value)).collect::<Vec<_>>())
}

/// Which buttons work: songs step through the list, a book goes by seconds, as a step would lose its place, a channel
/// is changed, and a game is only held and let go.
fn buttons(now: &Now) {
    let film = now.film && !now.live;
    let music = !now.film && !now.spoken && !now.game;
    // SAFETY: the system's one centre and its own commands.
    unsafe {
        let centre = MPRemoteCommandCenter::sharedCommandCenter();
        centre.stopCommand().setEnabled(!now.game);
        centre.nextTrackCommand().setEnabled(!now.spoken && !now.game && now.next);
        centre.previousTrackCommand().setEnabled(now.live || music || film && now.previous);
        let skips = film || now.spoken;
        let (back, on) = (centre.skipBackwardCommand(), centre.skipForwardCommand());
        back.setEnabled(skips);
        on.setEnabled(skips);
        if skips {
            back.setPreferredIntervals(&numbers(&[now.skips.0]));
            on.setPreferredIntervals(&numbers(&[now.skips.1]));
        }
        centre.changePlaybackPositionCommand().setEnabled(!now.live && !now.game);
        let rate = centre.changePlaybackRateCommand();
        rate.setEnabled(now.spoken);
        if now.spoken {
            rate.setSupportedPlaybackRates(&numbers(&SPEEDS));
        }
    }
}

/// A picture's file as the system's kind of artwork.
fn artwork(path: &std::path::Path) -> Option<Retained<AnyObject>> {
    let image_class = AnyClass::get(c"UIImage")?;
    let artwork = AnyClass::get(c"MPMediaItemArtwork")?;
    let path = NSString::from_str(path.to_str()?);
    // SAFETY: UIKit's and MediaPlayer's own methods; the block holds the picture it gives for as long as it lives.
    unsafe {
        let image: Option<Retained<AnyObject>> = msg_send![image_class, imageWithContentsOfFile: &*path];
        let image = image?;
        let size: Size = msg_send![&*image, size];
        let give = RcBlock::new(move |_: Size| -> *mut AnyObject { Retained::as_ptr(&image).cast_mut() });
        let made: Allocated<AnyObject> = msg_send![artwork, alloc];
        msg_send![made, initWithBoundsSize: size, requestHandler: &*give]
    }
}

impl Card {
    /// Says what plays, or that nothing does.
    pub fn say(&mut self, now: Option<&Now>) {
        if now.is_some() && !std::mem::replace(&mut self.listens, true) {
            listen();
        }
        let art = now.and_then(|now| now.picture.as_ref());
        if self.art.as_ref().map(|(path, _)| path) != art {
            self.art = art.and_then(|path| Some((path.clone(), artwork(path)?)));
        }
        if let Some(now) = now {
            buttons(now);
        }
        // SAFETY: the system's own centre and its own names for what is in the dictionary, each with the kind it asks for.
        unsafe {
            let centre = MPNowPlayingInfoCenter::defaultCenter();
            let Some(now) = now else {
                centre.setNowPlayingInfo(None);
                centre.setPlaybackState(MPNowPlayingPlaybackState::Stopped);
                return;
            };
            let info = NSMutableDictionary::<NSString, AnyObject>::new();
            let put = |key: &NSString, value: Retained<AnyObject>| info.insert(key, &value);
            let number = |value: f64| Retained::<AnyObject>::from(NSNumber::new_f64(value));
            put(MPMediaItemPropertyTitle, NSString::from_str(&now.title).into());
            put(MPMediaItemPropertyArtist, NSString::from_str(&now.line).into());
            if !now.album.is_empty() {
                put(MPMediaItemPropertyAlbumTitle, NSString::from_str(&now.album).into());
            }
            if !now.description.is_empty() {
                put(MPMediaItemPropertyComments, NSString::from_str(&now.description).into());
            }
            if let Some((_, art)) = &self.art {
                put(MPMediaItemPropertyArtwork, art.clone());
            }
            // 1 is sound, 2 is a picture that moves.
            put(MPNowPlayingInfoPropertyMediaType, number(if now.film { 2.0 } else { 1.0 }));
            put(MPNowPlayingInfoPropertyIsLiveStream, number(f64::from(u8::from(now.live))));
            if let Some((at, all)) = now.queue {
                put(MPNowPlayingInfoPropertyPlaybackQueueIndex, number(f64::from(at)));
                put(MPNowPlayingInfoPropertyPlaybackQueueCount, number(f64::from(all)));
            }
            if let Some(all) = now.duration.filter(|_| !now.live) {
                put(MPMediaItemPropertyPlaybackDuration, number(all));
            }
            let speed = if now.speed > 0.0 { now.speed } else { 1.0 };
            put(MPNowPlayingInfoPropertyElapsedPlaybackTime, number(now.position));
            put(MPNowPlayingInfoPropertyDefaultPlaybackRate, number(speed));
            put(MPNowPlayingInfoPropertyPlaybackRate, number(if now.playing { speed } else { 0.0 }));
            centre.setNowPlayingInfo(Some(&info));
            centre.setPlaybackState(if now.playing {
                MPNowPlayingPlaybackState::Playing
            } else {
                MPNowPlayingPlaybackState::Paused
            });
        }
    }
}
