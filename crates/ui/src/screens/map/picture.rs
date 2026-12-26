//! What stands in place of a map's picture: the empty map with "Add a picture", or a calm note
//! for a picture that is not shown, with the one action its state allows.

use leptos::prelude::{
    AddAnyAttr, AnyView, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoAny, IntoView,
    With, component, view,
};
use wa_api::PictureState;

use super::import::{ImportFlow, current_picture, words};
use super::state::{MapState, Picture};
use super::words::{FAILED, READING, picture_note};
use crate::components::{Button, ButtonStyle, EmptyState, Icon};

/// The message for a picture that is not shown (`None` when it is shown, or the map is empty).
pub const fn note(picture: &Picture) -> Option<&'static str> {
    match picture {
        Picture::Shown(_) | Picture::Absent => None,
        Picture::Reading => Some(READING),
        Picture::Missing(state) => picture_note(*state),
        Picture::Failed => Some(FAILED),
    }
}

/// The icon that goes with the message.
pub const fn icon(picture: &Picture) -> &'static str {
    match picture {
        Picture::Shown(_) | Picture::Absent | Picture::Reading => "location_on",
        Picture::Missing(PictureState::Removed) => "delete",
        Picture::Missing(PictureState::Damaged) | Picture::Failed => "sync_problem",
        Picture::Missing(PictureState::NotYet | PictureState::Here) => "cloud_off",
    }
}

/// Whether the bar with Add pin shows: once there is a picture or a pin. An empty map shows
/// only its empty state.
pub const fn bar_shown(has_picture: bool, pins: usize) -> bool {
    has_picture || pins > 0
}

/// Whether pins with no picture to sit on are listed (the list shows then, whatever the writer chose).
pub const fn listed_without_picture(has_picture: bool, pins: usize) -> bool {
    !has_picture && pins > 0
}

/// The empty map: what to do, what is accepted, and whether its pins are listed below.
#[component]
pub fn PictureEmpty(
    /// The map's state: its pins.
    state: MapState,
    /// The picture flow of the map.
    flow: ImportFlow,
) -> impl IntoView {
    move || {
        let body = if state.pins().is_empty() {
            words::NO_PICTURE.to_owned()
        } else {
            format!("{} {}", words::NO_PICTURE, words::NO_PICTURE_PINS)
        };
        view! {
            <EmptyState icon="image" title=words::EMPTY_TITLE body=body>
                <Button attr:disabled=move || flow.busy.get() on:click=move |_| flow.start(None)>
                    {words::ADD}
                </Button>
                <p class="wa-map__accepts">{words::ACCEPTS}</p>
            </EmptyState>
        }
    }
}

/// The message in place of the picture, with the action its state allows.
#[component]
pub fn PictureNote(
    /// The map's state.
    state: MapState,
    /// The picture flow of the map.
    flow: ImportFlow,
) -> impl IntoView {
    move || {
        state.picture.with(|picture| {
            let name = icon(picture);
            note(picture).map(|text| {
                view! {
                    <div class="wa-map__absent" role="status">
                        <Icon name=name />
                        <p>{text}</p>
                        {action(state, flow, picture)}
                    </div>
                }
            })
        })
    }
}

/// The one action a note offers: a removed picture can be replaced, a damaged one changed.
fn action(state: MapState, flow: ImportFlow, picture: &Picture) -> Option<AnyView> {
    match picture {
        Picture::Missing(PictureState::Removed) => Some(
            view! {
                <Button variant=ButtonStyle::Tonal on:click=move |_| flow.start(current_picture(state))>
                    {words::ADD}
                </Button>
            }
            .into_any(),
        ),
        Picture::Missing(PictureState::Damaged) => Some(
            view! {
                <Button variant=ButtonStyle::Tonal on:click=move |_| flow.ask(current_picture(state))>
                    {words::CHANGE}
                </Button>
            }
            .into_any(),
        ),
        Picture::Shown(_)
        | Picture::Absent
        | Picture::Reading
        | Picture::Missing(PictureState::Here | PictureState::NotYet)
        | Picture::Failed => None,
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PictureState;

    use super::{bar_shown, icon, listed_without_picture, note};
    use crate::screens::map::state::{Bitmap, Picture};

    #[test]
    fn a_shown_picture_has_no_note() {
        let shown = Picture::Shown(Bitmap {
            url: String::new(),
            width: 1,
            height: 1,
        });
        assert_eq!(note(&shown), None);
        assert_eq!(
            note(&Picture::Absent),
            None,
            "the empty map has its own view"
        );
    }

    #[test]
    fn an_empty_map_shows_only_its_empty_state() {
        assert!(!bar_shown(false, 0));
        assert!(!listed_without_picture(false, 0));
        assert!(
            bar_shown(false, 2),
            "pins without a picture keep the explanation"
        );
        assert!(listed_without_picture(false, 2));
        assert!(
            !listed_without_picture(true, 2),
            "with a picture the list is beside it"
        );
    }

    #[test]
    fn each_missing_state_has_its_own_icon_and_note() {
        assert_eq!(icon(&Picture::Missing(PictureState::Removed)), "delete");
        assert_eq!(
            icon(&Picture::Missing(PictureState::Damaged)),
            "sync_problem"
        );
        assert_eq!(icon(&Picture::Missing(PictureState::NotYet)), "cloud_off");
        assert!(note(&Picture::Missing(PictureState::Removed)).is_some());
        assert!(note(&Picture::Failed).is_some());
    }
}
