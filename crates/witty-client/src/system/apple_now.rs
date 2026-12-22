//! What an Apple TV says is playing, for its own panel and an iPhone's remote, and the buttons there.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSMutableDictionary, NSNumber, NSString};
use objc2_media_player::{
    MPChangePlaybackPositionCommandEvent, MPMediaItemPropertyArtist, MPMediaItemPropertyPlaybackDuration,
    MPMediaItemPropertyTitle, MPNowPlayingInfoCenter, MPNowPlayingInfoPropertyElapsedPlaybackTime,
    MPNowPlayingInfoPropertyPlaybackRate, MPNowPlayingPlaybackState, MPRemoteCommand, MPRemoteCommandCenter,
    MPRemoteCommandEvent, MPRemoteCommandHandlerStatus,
};

use super::{Heard, Inbox, Now};

/// Listens to the buttons, once for as long as the app runs.
pub fn listen() {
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
    }
}

/// Says what plays, or that nothing does.
pub fn say(now: Option<&Now>) {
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
        if let Some(all) = now.duration {
            put(MPMediaItemPropertyPlaybackDuration, number(all));
        }
        put(MPNowPlayingInfoPropertyElapsedPlaybackTime, number(now.position));
        put(MPNowPlayingInfoPropertyPlaybackRate, number(if now.playing { now.speed } else { 0.0 }));
        centre.setNowPlayingInfo(Some(&info));
        centre.setPlaybackState(if now.playing {
            MPNowPlayingPlaybackState::Playing
        } else {
            MPNowPlayingPlaybackState::Paused
        });
    }
}
