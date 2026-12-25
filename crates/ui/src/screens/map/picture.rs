//! The calm message that stands in place of a picture that is not shown: none yet, being
//! read, not on this device, removed, damaged, or not read this time. Pure mapping, then the view.

use leptos::prelude::{
    ClassAttribute, ElementChild, GlobalAttributes, IntoView, With, component, view,
};
use wa_api::PictureState;

use super::state::{MapState, Picture};
use super::words::{FAILED, NO_PICTURE, READING, picture_note};
use crate::components::Icon;

/// The message for a picture that is not shown (`None` when it is shown).
pub const fn note(picture: &Picture) -> Option<&'static str> {
    match picture {
        Picture::Shown(_) => None,
        Picture::Absent => Some(NO_PICTURE),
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

/// The message in place of the picture.
#[component]
pub fn PictureNote(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    move || {
        state.picture.with(|picture| {
            let name = icon(picture);
            note(picture).map(|text| {
                view! {
                    <div class="wa-map__absent" role="status">
                        <Icon name=name />
                        <p>{text}</p>
                    </div>
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PictureState;

    use super::{icon, note};
    use crate::screens::map::state::{Bitmap, Picture};

    #[test]
    fn a_shown_picture_has_no_note() {
        let shown = Picture::Shown(Bitmap {
            url: String::new(),
            width: 1,
            height: 1,
        });
        assert_eq!(note(&shown), None);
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
