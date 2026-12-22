//! What the stage follows: its own size (fitting until the writer moves the view), the
//! panel opening beside it, requests to glide to a page, and the session memory of the view.

use leptos::ev;
use leptos::prelude::{
    Callable, Callback, Effect, Get, GetValue, Set, Update, With, on_cleanup,
    request_animation_frame, window_event_listener,
};
use wa_domain::{KindKey, PageId};

use super::listen::focus;
use super::memory::{Shot, keep_camera};
use super::scene::{Goto, Scene};
use super::stage::{Stage, phone};
use crate::view::stage::measure;

/// The share of a phone's stage left above the panel's sheet.
const SHEET_FREE: f64 = 0.36;

/// Fits once the stage is laid out (unless a remembered view came back), and again on a
/// resize unless the writer moved the view.
pub fn keep_fitted(at: Stage) {
    Effect::new(move |_| {
        if at.node.get().is_some() {
            request_animation_frame(move || {
                if at.fitted.get_value() {
                    at.fit(false);
                } else if let Some(size) = measure(at.node) {
                    at.size.set(size);
                }
            });
        }
    });
    let resize = window_event_listener(ev::resize, move |_| {
        if at.fitted.get_value() {
            at.fit(false);
        } else {
            at.remeasure();
        }
    });
    on_cleanup(move || resize.remove());
}

/// Keeps where the writer moved this graph to, for the rest of the session.
pub fn remember(at: Stage, shot: Shot) {
    Effect::new(move |_| {
        let camera = at.camera.get();
        if !at.fitted.get_value() {
            keep_camera(shot.clone(), camera);
        }
    });
}

/// Follows the panel opening and closing: the dots stay where they were on screen.
///
/// Beside the stage, the panel changes its width; the open dot is brought into view if it
/// was covered. On a phone the sheet covers the lower part, so the dot goes above it.
pub fn follow_panel(at: Stage, scene: Scene) {
    Effect::new(move |was: Option<Option<PageId>>| {
        let open = scene.pick.with(|pick| pick.open);
        if was != Some(open) {
            request_animation_frame(move || {
                at.remeasure();
                let depth = if phone() { SHEET_FREE } else { 1.0 };
                let hidden = open
                    .and_then(|id| at.index(id))
                    .filter(|n| !at.visible(*n, 24.0, depth));
                if let Some(n) = hidden {
                    at.show_at(n, depth / 2.0, f64::MAX, || ());
                }
            });
        }
        open
    });
}

/// Glides to a page asked for by the search or the panel; for "Centre graph here", then
/// draws the graph around it (`recentre`).
pub fn follow_goto(at: Stage, scene: Scene, recentre: Callback<PageId>) {
    Effect::new(move |_| {
        let Some(asked) = scene.goto.get() else {
            return;
        };
        scene.goto.set(None);
        match asked {
            Goto::Show(id) => {
                if let Some(n) = at.index(id) {
                    at.show(n, move || focus(at, n));
                    scene.pick.update(|pick| pick.hold(Some(id)));
                }
            },
            Goto::Centre(id) => match at.index(id) {
                Some(n) => at.show(n, move || recentre.run(id)),
                None => recentre.run(id),
            },
        }
    });
}

/// The key a graph's view is remembered under (hops only count around a centre).
pub fn shot_of(centre: Option<PageId>, hops: Option<u8>, hidden: &[KindKey]) -> Shot {
    (centre, hops.filter(|_| centre.is_some()), hidden.to_vec())
}
