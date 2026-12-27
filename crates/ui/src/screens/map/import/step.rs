//! Where the add-a-picture dialog stands, and the step an answer leads to. Pure.

use wa_api::{ApiError, OldDevice, PictureRefusal};

use super::words;

/// One state of the dialog. `Closed` shows nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// No dialog.
    Closed,
    /// The change note, before the picker opens.
    Ask,
    /// The picture is read and cleaned.
    Preparing,
    /// The picture was refused: why, and "Choose another picture".
    Refused(PictureRefusal),
    /// The picked picture is no longer held.
    Gone,
    /// Older devices would refuse the picture: "Add the picture anyway" goes on.
    Older(Vec<OldDevice>),
    /// Something else stopped the change, in these words.
    Failed(&'static str),
}

impl Step {
    /// Whether this step is shown in the dialog (the older-devices question is its own).
    pub const fn in_dialog(&self) -> bool {
        matches!(
            self,
            Self::Ask | Self::Preparing | Self::Refused(_) | Self::Gone | Self::Failed(_)
        )
    }
}

/// The step an answer with this error leads to.
pub fn of_error(error: &ApiError) -> Step {
    match error {
        ApiError::Picture(reason) => Step::Refused(*reason),
        ApiError::TokenGone => Step::Gone,
        ApiError::OldDevices { devices } => Step::Older(devices.clone()),
        ApiError::PictureNotHere => Step::Failed(words::NOT_HERE),
        ApiError::PictureRemoved => Step::Failed(words::REMOVED_PICK),
        ApiError::PictureDamaged => Step::Failed(words::DAMAGED_PICK),
        ApiError::Unsupported(_) => Step::Failed(words::UNSUPPORTED),
        ApiError::Locked | ApiError::NoVault | ApiError::Conflict => Step::Closed,
        ApiError::BadSecret
        | ApiError::NotFound
        | ApiError::Invalid(_)
        | ApiError::UnknownCall(_)
        | ApiError::Storage(_)
        | ApiError::Sync(_)
        | ApiError::RemoveOld(_)
        | ApiError::Pin(_)
        | ApiError::Scene(_) => Step::Failed(words::FAILED),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{ApiError, PictureRefusal};

    use super::{Step, of_error};
    use crate::screens::map::import::words;

    #[test]
    fn a_refusal_keeps_its_reason() {
        let step = of_error(&ApiError::Picture(PictureRefusal::Svg));
        assert_eq!(step, Step::Refused(PictureRefusal::Svg));
        assert!(step.in_dialog());
    }

    #[test]
    fn a_gone_token_asks_for_the_picture_again() {
        assert_eq!(of_error(&ApiError::TokenGone), Step::Gone);
    }

    #[test]
    fn a_lock_closes_quietly_and_other_failures_say_so() {
        assert_eq!(of_error(&ApiError::Locked), Step::Closed);
        assert_eq!(
            of_error(&ApiError::PictureNotHere),
            Step::Failed(words::NOT_HERE)
        );
        assert_eq!(
            of_error(&ApiError::Storage("x".to_owned())),
            Step::Failed(words::FAILED)
        );
    }

    #[test]
    fn only_the_dialog_steps_are_in_the_dialog() {
        assert!(!Step::Closed.in_dialog());
        assert!(!Step::Older(Vec::new()).in_dialog());
        assert!(Step::Preparing.in_dialog());
        assert!(Step::Ask.in_dialog());
    }
}
