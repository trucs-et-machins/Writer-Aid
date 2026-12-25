//! Pins on the picture: where each sits, how it looks, and its button.
//!
//! The tip of a pin sits exactly on its point. A pin keeps its size on screen while the writer
//! zooms; only its position follows the picture.

use leptos::prelude::{
    AriaAttributes, Callable, Callback, ClassAttribute, CustomAttribute, ElementChild, IntoView,
    Memo, OnAttribute, StyleAttribute, Track, With, component, view,
};
use wa_api::PinView;
use wa_domain::PinId;

use super::labels::Side;
use super::words::{heading, pin_name};
use crate::view::camera::{Camera, Point};

/// The pin's touch target, in pixels (a square).
pub const TARGET: f64 = 48.0;
/// The tip of the pin inside its target: the point it marks.
pub const TIP: Point = (24.0, 40.0);
/// The head of the pin, drawn as a teardrop whose tip is [`TIP`].
pub const MARK: &str = "M24 40C20 34 14 28 14 19A10 10 0 0 1 34 19C34 28 28 34 24 40Z";

/// How a pin looks beyond the plain marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Its page cannot be opened: drawn muted.
    pub gone: bool,
    /// A copy kept from a conflict: drawn with a ring.
    pub conflict: bool,
    /// Whether it is one of the pins being chosen between, or the one being moved.
    pub focus: Focus,
}

/// What a pin is part of right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    /// Nothing special.
    #[default]
    Plain,
    /// One of the two pins a conflict is chosen between: highlighted.
    Pair,
    /// The pin being moved: drawn faded, its provisional copy is what moves.
    Moving,
}

/// A pin as drawn: where its tip is on the stage, what it says and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// The pin.
    pub id: PinId,
    /// The stage pixel its tip sits on.
    pub at: Point,
    /// The text beside it: its label, else its page's title.
    pub text: String,
    /// Its accessible name.
    pub name: String,
    /// How it looks.
    pub look: Look,
}

/// Where each pin is on a stage of `size` pixels, the picture being `extent` pixels.
pub fn spots(pins: &[PinView], camera: Camera, size: Point, extent: Point) -> Vec<Spot> {
    pins.iter()
        .map(|pin| {
            let x = f64::from(pin.x) / 10_000.0 * extent.0;
            let y = f64::from(pin.y) / 10_000.0 * extent.1;
            Spot {
                id: pin.id,
                at: camera.to_screen(x, y, size),
                text: heading(&pin.label, &pin.page_title),
                name: pin_name(&pin.label, &pin.page_title, pin.gone, pin.conflict),
                look: Look {
                    gone: pin.gone.is_some(),
                    conflict: pin.conflict,
                    ..Look::default()
                },
            }
        })
        .collect()
}

/// Marks the pins that are open with their partner (`pair`) or being moved (`moving`).
pub fn mark(
    spots: &mut [Spot],
    open: Option<PinId>,
    partner: Option<PinId>,
    moving: Option<PinId>,
) {
    for spot in spots {
        spot.look.focus = if Some(spot.id) == moving {
            Focus::Moving
        } else if partner.is_some() && (Some(spot.id) == partner || Some(spot.id) == open) {
            Focus::Pair
        } else {
            Focus::Plain
        };
    }
}

/// The top left corner of a pin's target, so that its tip sits on `at`.
pub fn anchor(at: Point) -> Point {
    (at.0 - TIP.0, at.1 - TIP.1)
}

/// The button of pin `n`: its marker, its label beside it when there is room, its name for
/// screen readers. `on_open` is told the pin's index when it is pressed.
#[component]
pub fn PinButton(
    /// The pin's index in the map's list.
    n: usize,
    /// Where every pin is drawn now.
    spots: Memo<Vec<Spot>>,
    /// Which side each label takes, if any.
    sides: Memo<Vec<Option<Side>>>,
    /// Opens the pin's card.
    on_open: Callback<usize>,
) -> impl IntoView {
    let spot = move || spots.with(|all| all.get(n).cloned());
    view! {
        <button
            type="button"
            class="wa-map__pin"
            data-n=n
            class:wa-map__pin--gone=move || spot().is_some_and(|s| s.look.gone)
            class:wa-map__pin--conflict=move || spot().is_some_and(|s| s.look.conflict)
            class:wa-map__pin--pair=move || spot().is_some_and(|s| s.look.focus == Focus::Pair)
            class:wa-map__pin--moving=move || spot().is_some_and(|s| s.look.focus == Focus::Moving)
            style=move || spot().map(|s| {
                let (x, y) = anchor(s.at);
                format!("left:{x}px;top:{y}px")
            })
            aria-label=move || spot().map_or_else(String::new, |s| s.name)
            on:click=move |_| on_open.run(n)
        >
            <svg class="wa-map__mark" viewBox="0 0 48 48" aria-hidden="true" focusable="false">
                <path d=MARK />
                <circle cx="24" cy="19" r="14" />
            </svg>
            {move || label(n, spots, sides)}
        </button>
    }
}

/// The label of pin `n`, when it has a side.
fn label(
    n: usize,
    spots: Memo<Vec<Spot>>,
    sides: Memo<Vec<Option<Side>>>,
) -> Option<impl IntoView> {
    sides.track();
    let side = sides.with(|all| all.get(n).copied().flatten())?;
    let text = spots.with(|all| all.get(n).map(|s| s.text.clone()))?;
    let class = match side {
        Side::Right => "wa-map__label",
        Side::Left => "wa-map__label wa-map__label--left",
    };
    Some(view! { <span class=class aria-hidden="true">{text}</span> })
}

#[cfg(test)]
mod tests {
    use wa_api::{PageGone, PinView};
    use wa_domain::{Id, PageId};

    use super::{TIP, anchor, spots};
    use crate::view::camera::Camera;

    fn pin(x: u16, y: u16, label: &str, gone: Option<PageGone>, conflict: bool) -> PinView {
        PinView {
            id: Id::from_bytes([1; 16]),
            x,
            y,
            label: label.to_owned(),
            page: PageId::from_bytes([2; 16]),
            page_title: "Maren".to_owned(),
            gone,
            conflict,
            of: None,
        }
    }

    #[test]
    fn the_tip_sits_exactly_on_the_point() {
        let (x, y) = anchor((300.0, 200.0));
        assert_eq!((x + TIP.0, y + TIP.1), (300.0, 200.0));
    }

    #[test]
    fn positions_are_fractions_of_the_picture_on_the_stage() {
        let camera = Camera {
            x: 600.0,
            y: 400.0,
            scale: 2.0,
        };
        let found = spots(
            &[pin(5_000, 5_000, "", None, false)],
            camera,
            (1200.0, 800.0),
            (1200.0, 800.0),
        );
        assert_eq!(
            found[0].at,
            (600.0, 400.0),
            "the middle of the picture is the middle of the view"
        );
        assert_eq!(found[0].text, "Maren", "no label: the page's title");
    }

    #[test]
    fn looks_follow_gone_and_conflict() {
        let found = spots(
            &[
                pin(1, 1, "Door", Some(PageGone::NotHere), true),
                pin(1, 1, "Door", None, false),
            ],
            Camera::default(),
            (100.0, 100.0),
            (100.0, 100.0),
        );
        assert!(found[0].look.gone && found[0].look.conflict);
        assert!(!found[1].look.gone && !found[1].look.conflict);
        assert!(found[0].name.contains("Conflict copy"));
    }
}
