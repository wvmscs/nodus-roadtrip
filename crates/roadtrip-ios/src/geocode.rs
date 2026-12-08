// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The place of a city typed by the rider (docs/map-download.md, M9): Core Location's
//! geocoder, `CLGeocoder` (iOS 5 and later; deprecated in iOS 26 for MapKit's
//! `MKGeocodingRequest`, which iOS 15 does not have). It sends the name typed to Apple.

// CLGeocoder and CLPlacemark are deprecated in iOS 26 only: iOS 15 has no replacement.
#![allow(deprecated)]

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_core_location::{CLGeocoder, CLPlacemark};
use objc2_foundation::{NSArray, NSError, NSString};

use crate::device::answer;

/// The answer of `geocode`: « {"lat":…,"lon":…,"label":"…"} », or the reason.
const METHOD: &str = "geocode";

pub(crate) fn find(_mtm: MainThreadMarker, name: &str) {
    let geocoder = unsafe { CLGeocoder::new() };
    let keep = geocoder.clone();
    let done = RcBlock::new(
        move |found: *mut NSArray<CLPlacemark>, _error: *mut NSError| {
            // The geocoder lives until its answer.
            let _ = &keep;
            let first = unsafe { found.as_ref() }.and_then(|list| list.firstObject());
            let result = match first.and_then(|p| unsafe { p.location() }.map(|l| (p, l))) {
                Some((place, location)) => {
                    let c = unsafe { location.coordinate() };
                    let label = unsafe { place.locality() }
                        .or_else(|| unsafe { place.name() })
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    Ok(serde_json::json!({ "lat": c.latitude, "lon": c.longitude, "label": label }).to_string())
                }
                // No place, or an error of the geocoder (`error`): the same line for the rider.
                None => Err(crate::reason::PLACE_NOT_FOUND.to_string()),
            };
            answer(METHOD, result);
        },
    );
    unsafe {
        geocoder.geocodeAddressString_completionHandler(
            &NSString::from_str(name),
            &*done as *const _ as *mut _,
        );
    }
}
