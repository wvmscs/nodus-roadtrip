// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Apple's map when stopped (docs/ios.md, I16 to I21): an `MKMapView`, online, put in the
//! scroll view of dioxus's web view over the page's map area, so that it scrolls with the
//! page. Main thread only.

use std::cell::RefCell;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{extern_class, extern_methods, msg_send, MainThreadMarker, MainThreadOnly, Message};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_location::CLLocationCoordinate2D;
use objc2_foundation::{NSArray, NSString};
use objc2_map_kit::{MKAnnotation, MKCoordinateRegion, MKPointAnnotation};
use objc2_ui_kit::{UIApplication, UIResponder, UIScrollView, UIView, UIWindowScene};

use crate::pins::{frame, pins, Pin};
use crate::reason;

/// The width of the map at the rider's first position, in metres (I17).
const FIRST_SPAN_M: f64 = 20_000.0;

// `objc2-map-kit` 0.3.2 declares `MKMapView` for macOS only (on AppKit's `NSView`): on
// iOS it is a `UIView`, declared here with the four methods used (MapKit's
// `MKMapView.h`).
extern_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MKMapView"]
    struct MKMapView;
);

#[allow(non_snake_case)]
impl MKMapView {
    extern_methods!(
        #[unsafe(method(initWithFrame:))]
        fn initWithFrame(this: Allocated<Self>, frame: CGRect) -> Retained<Self>;

        #[unsafe(method(setRegion:animated:))]
        unsafe fn setRegion_animated(&self, region: MKCoordinateRegion, animated: bool);

        #[unsafe(method(addAnnotations:))]
        unsafe fn addAnnotations(&self, annotations: &NSArray<ProtocolObject<dyn MKAnnotation>>);

        #[unsafe(method(removeAnnotations:))]
        unsafe fn removeAnnotations(&self, annotations: &NSArray<ProtocolObject<dyn MKAnnotation>>);
    );
}

struct Map {
    view: Retained<MKMapView>,
    pins: Vec<(Pin, Retained<MKPointAnnotation>)>,
    centred: bool,
}

thread_local! {
    static MAP: RefCell<Option<Map>> = const { RefCell::new(None) };
}

/// The web view of dioxus (I21): the windows of the connected scenes, then their views,
/// depth first, to the first `WKWebView`.
fn web_view(mtm: MainThreadMarker) -> Option<Retained<UIView>> {
    let class = AnyClass::get(c"WKWebView")?;
    fn find(view: &UIView, class: &AnyClass) -> Option<Retained<UIView>> {
        if view.isKindOfClass(class) {
            return Some(view.retain());
        }
        view.subviews().iter().find_map(|v| find(&v, class))
    }
    let app = UIApplication::sharedApplication(mtm);
    app.connectedScenes().iter().find_map(|scene| {
        let scene = scene.downcast::<UIWindowScene>().ok()?;
        scene.windows().iter().find_map(|w| find(&w, class))
    })
}

fn rect(f: (f64, f64, f64, f64)) -> CGRect {
    CGRect::new(CGPoint::new(f.0, f.1), CGSize::new(f.2, f.3))
}

/// Puts the map over the area at `left, top, width, height` of the page scrolled by
/// `scroll_x, scroll_y`; a reason when the web view is not found.
pub(crate) fn open(mtm: MainThreadMarker, area: [f64; 6]) -> Result<(), String> {
    let at = rect(frame(area[0], area[1], area[2], area[3], area[4], area[5]));
    MAP.with_borrow_mut(|map| {
        if let Some(m) = map {
            m.view.setFrame(at);
            return Ok(());
        }
        let web = web_view(mtm).ok_or_else(|| reason::WEB_VIEW_NOT_FOUND.to_string())?;
        let scroll: Retained<UIScrollView> = unsafe { msg_send![&web, scrollView] };
        let view = MKMapView::initWithFrame(MKMapView::alloc(mtm), at);
        scroll.addSubview(&view);
        *map = Some(Map {
            view,
            pins: Vec::new(),
            centred: false,
        });
        Ok(())
    })
}

/// Shows the pins of `view` (the app's `View`, as JSON); the first position of the rider
/// centres the map once.
pub(crate) fn show(view: &str) {
    let (new, me) = pins(view);
    MAP.with_borrow_mut(|map| {
        let Some(m) = map else { return };
        let same = m.pins.len() == new.len()
            && m.pins
                .iter()
                .zip(&new)
                .all(|((p, _), n)| p.title == n.title);
        if same {
            // Moves the pins: no blink.
            for ((p, a), n) in m.pins.iter_mut().zip(new) {
                unsafe {
                    a.setCoordinate(CLLocationCoordinate2D {
                        latitude: n.lat,
                        longitude: n.lon,
                    })
                };
                *p = n;
            }
        } else {
            let old: Vec<Retained<ProtocolObject<dyn MKAnnotation>>> = m
                .pins
                .drain(..)
                .map(|(_, a)| ProtocolObject::from_retained(a))
                .collect();
            unsafe {
                m.view
                    .removeAnnotations(&NSArray::from_retained_slice(&old))
            };
            for n in new {
                let a = unsafe { MKPointAnnotation::new() };
                unsafe {
                    a.setCoordinate(CLLocationCoordinate2D {
                        latitude: n.lat,
                        longitude: n.lon,
                    });
                    if !n.title.is_empty() {
                        a.setTitle(Some(&NSString::from_str(&n.title)));
                    }
                }
                m.pins.push((n, a));
            }
            let added: Vec<Retained<ProtocolObject<dyn MKAnnotation>>> = m
                .pins
                .iter()
                .map(|(_, a)| ProtocolObject::from_retained(a.clone()))
                .collect();
            unsafe { m.view.addAnnotations(&NSArray::from_retained_slice(&added)) };
        }
        if let (false, Some((lat, lon))) = (m.centred, me) {
            m.centred = true;
            let centre = CLLocationCoordinate2D {
                latitude: lat,
                longitude: lon,
            };
            let region =
                unsafe { MKCoordinateRegion::with_distance(centre, FIRST_SPAN_M, FIRST_SPAN_M) };
            unsafe { m.view.setRegion_animated(region, false) };
        }
    });
}

/// Takes the map away (the stopped screen closes).
pub(crate) fn close() {
    MAP.with_borrow_mut(|map| {
        if let Some(m) = map.take() {
            m.view.removeFromSuperview();
        }
    });
}
