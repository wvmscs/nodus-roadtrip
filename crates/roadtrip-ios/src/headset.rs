// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The headset's buttons: iOS gives them to the app that plays sound, through
//! `MPRemoteCommandCenter`. Play or pause: talk (or take a call); next or previous track:
//! a voice command, as on Android.

use std::cell::Cell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_foundation::{NSDictionary, NSString};
use objc2_media_player::{
    MPMediaItemPropertyTitle, MPNowPlayingInfoCenter, MPRemoteCommand, MPRemoteCommandCenter,
    MPRemoteCommandEvent, MPRemoteCommandHandlerStatus,
};

use crate::device::events;

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

fn on(command: &MPRemoteCommand, next: bool) {
    let handler = RcBlock::new(move |_event: NonNull<MPRemoteCommandEvent>| {
        if let Some(e) = events() {
            e.headset(next);
        }
        MPRemoteCommandHandlerStatus::Success
    });
    unsafe {
        command.setEnabled(true);
        // The center keeps the handler; the returned target is only to remove it.
        let _ = command.addTargetWithHandler(&handler);
    }
}

pub(crate) fn start(_mtm: MainThreadMarker) {
    if STARTED.replace(true) {
        return;
    }
    let center = unsafe { MPRemoteCommandCenter::sharedCommandCenter() };
    unsafe {
        on(&center.togglePlayPauseCommand(), false);
        on(&center.playCommand(), false);
        on(&center.pauseCommand(), false);
        on(&center.nextTrackCommand(), true);
        on(&center.previousTrackCommand(), true);
    }
    // iOS gives the buttons to the app it shows as playing.
    let title = NSString::from_str("Roadtrip");
    let info: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_retained_objects(
        &[unsafe { MPMediaItemPropertyTitle }],
        &[title.into()],
    );
    unsafe { MPNowPlayingInfoCenter::defaultCenter().setNowPlayingInfo(Some(&info)) };
}
