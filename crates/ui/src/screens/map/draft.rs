//! What a pin being placed or moved looks like: a provisional pin where it would go, and the
//! cross that the arrows move while placing.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CustomAttribute, ElementChild, Get, IntoView, Memo,
    StyleAttribute, component, view,
};

use super::pin::{MARK, anchor};
use crate::view::camera::Point;

/// The provisional pin at a stage point, if there is one.
#[component]
pub fn Draft(
    /// Where the pin's tip is on the stage, if it is shown.
    spot: Memo<Option<Point>>,
) -> impl IntoView {
    move || {
        spot.get().map(|at| {
            let (x, y) = anchor(at);
            view! {
                <span class="wa-map__pin wa-map__pin--draft" style=format!("left:{x}px;top:{y}px") aria-hidden="true">
                    <svg class="wa-map__mark" viewBox="0 0 48 48" focusable="false">
                        <path d=MARK />
                        <circle class="wa-map__halo" cx="24" cy="19" r="14" />
                        <circle cx="24" cy="19" r="14" />
                    </svg>
                </span>
            }
        })
    }
}

/// The cross at a stage point, while placing.
#[component]
pub fn Cross(
    /// Where the cross is on the stage, if it is shown.
    spot: Memo<Option<Point>>,
) -> impl IntoView {
    move || {
        spot.get().map(|(x, y)| {
            view! {
                <span class="wa-map__cross" style=format!("left:{x}px;top:{y}px") aria-hidden="true"></span>
            }
        })
    }
}
