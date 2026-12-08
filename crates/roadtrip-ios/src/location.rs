// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The position: `CLLocationManager`, also with the screen locked (background mode
//! `location`, `allowsBackgroundLocationUpdates`), with iOS's blue indicator.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_core_location::{
    kCLLocationAccuracyBestForNavigation, CLActivityType, CLAuthorizationStatus, CLLocation,
    CLLocationManager, CLLocationManagerDelegate,
};
use objc2_foundation::{NSArray, NSError};

use crate::device::events;
use crate::reason;

define_class!(
    /// Receives the positions and the user's answer.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RoadtripLocation"]
    struct Receiver;

    unsafe impl NSObjectProtocol for Receiver {}

    unsafe impl CLLocationManagerDelegate for Receiver {
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn did_update(&self, _manager: &CLLocationManager, locations: &NSArray<CLLocation>) {
            for l in locations.iter() {
                send(&l);
            }
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn did_fail(&self, _manager: &CLLocationManager, error: &NSError) {
            // kCLErrorLocationUnknown (0): no position yet; iOS keeps trying.
            if error.code() != 0 {
                if let Some(e) = events() {
                    e.gps_error(&error.localizedDescription().to_string());
                }
            }
        }

        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn did_change(&self, manager: &CLLocationManager) {
            follow(manager);
        }
    }
);

impl Receiver {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

struct Gps {
    manager: Retained<CLLocationManager>,
    _receiver: Retained<Receiver>,
}

thread_local! {
    static GPS: RefCell<Option<Gps>> = const { RefCell::new(None) };
}

fn send(l: &CLLocation) {
    let Some(e) = events() else { return };
    let c = unsafe { l.coordinate() };
    let t_ms = (unsafe { l.timestamp() }.timeIntervalSince1970() * 1000.0).max(0.0) as u64;
    let speed = unsafe { l.speed() };
    let course = unsafe { l.course() };
    e.fix(
        t_ms,
        c.latitude,
        c.longitude,
        (speed >= 0.0).then_some(speed),
        (course >= 0.0).then_some(course),
    );
}

/// Follows the position once the user allowed it; says a refusal.
fn follow(manager: &CLLocationManager) {
    match unsafe { manager.authorizationStatus() } {
        CLAuthorizationStatus::AuthorizedWhenInUse | CLAuthorizationStatus::AuthorizedAlways => unsafe {
            manager.startUpdatingLocation();
        },
        CLAuthorizationStatus::NotDetermined => unsafe { manager.requestWhenInUseAuthorization() },
        _ => {
            if let Some(e) = events() {
                e.gps_error(reason::LOCATION_REFUSED);
            }
        }
    }
}

pub(crate) fn start(mtm: MainThreadMarker) {
    GPS.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_some() {
            return;
        }
        let manager = unsafe { CLLocationManager::new() };
        let receiver = Receiver::new(mtm);
        unsafe {
            manager.setDelegate(Some(ProtocolObject::from_ref(&*receiver)));
            manager.setDesiredAccuracy(kCLLocationAccuracyBestForNavigation);
            manager.setActivityType(CLActivityType::AutomotiveNavigation);
            manager.setPausesLocationUpdatesAutomatically(false);
            // The ride goes on with the screen locked (I7); iOS shows its indicator.
            manager.setAllowsBackgroundLocationUpdates(true);
            manager.setShowsBackgroundLocationIndicator(true);
        }
        // iOS also calls the receiver once at its creation, with the current answer.
        follow(&manager);
        *g = Some(Gps {
            manager,
            _receiver: receiver,
        });
    });
}

pub(crate) fn stop(_mtm: MainThreadMarker) {
    GPS.with(|g| {
        if let Some(gps) = g.borrow_mut().take() {
            unsafe {
                gps.manager.stopUpdatingLocation();
                gps.manager.setDelegate(None);
            }
        }
    });
}
