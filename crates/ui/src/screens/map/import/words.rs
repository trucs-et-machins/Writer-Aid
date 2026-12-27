//! Every sentence of the add-a-picture flow. Plain, calm English; never a file name or content.

use wa_api::PictureRefusal;

/// Starts a first picture.
pub const ADD: &str = "Add a picture";
/// Starts a new picture for a map that has one.
pub const CHANGE: &str = "Change picture";
/// Removes the picture; the pins stay.
pub const REMOVE: &str = "Remove picture";
/// The question before a removal.
pub const REMOVE_QUESTION: &str = "Remove the picture?";
/// Label of the picture menu.
pub const MENU: &str = "Picture options";
/// Opens the picker after the change note.
pub const CHOOSE: &str = "Choose a picture";
/// Opens the picker again after a refusal.
pub const CHOOSE_ANOTHER: &str = "Choose another picture";
/// Closes a dialog without a change.
pub const CANCEL: &str = "Cancel";
/// Closes a message.
pub const CLOSE: &str = "Close";
/// Goes on past the older-devices question.
pub const ANYWAY: &str = "Add the picture anyway";
/// Shown on an empty map: what the picture may be.
pub const ACCEPTS: &str = "PNG, JPEG or WebP, up to 25 MB. It is kept encrypted with the vault.";
/// Heading of the empty map.
pub const EMPTY_TITLE: &str = "No picture yet";
/// The empty map, before the pins sentence.
pub const NO_PICTURE: &str = "Add the drawing or photo your pins belong on.";
/// Added to the empty map's sentence when it has pins.
pub const NO_PICTURE_PINS: &str = "Its pins are listed below.";
/// Shown while the picture is read and cleaned.
pub const PREPARING: &str = "Preparing the picture…";

/// The progress line: how far the cleaning is, in tens, so a screen reader is not flooded.
pub fn preparing(percent: Option<u8>) -> String {
    match percent.map(|percent| percent / 10 * 10) {
        None => PREPARING.to_owned(),
        Some(0) => format!("{PREPARING} Less than 10% done."),
        Some(tens) => format!("{PREPARING} {tens}% done."),
    }
}

/// Said under the progress line.
pub const PREPARING_WAIT: &str = "A large photo can take 25 seconds or more. Keep this open.";
/// The change note, before the picker opens.
pub const CHANGE_NOTE: &str = "Pins keep their relative places. If the new picture has another shape, the pins may need moving.";
/// The picked picture is no longer held.
pub const GONE: &str = "The app no longer has the picture you chose. Choose it again.";
/// The new picture's bytes are not on this device yet.
pub const NOT_HERE: &str =
    "That picture is not on this device yet, so it cannot be set. Sync brings it; then try again.";
/// The new picture was removed before it could be set.
pub const REMOVED_PICK: &str =
    "That picture was removed before it could be set. Choose another picture.";
/// The new picture does not read back.
pub const DAMAGED_PICK: &str =
    "That picture could not be read back from the vault. Choose another picture.";
/// This build cannot take pictures.
pub const UNSUPPORTED: &str = "Pictures are not available in this version yet.";
/// Any other failure of the change.
pub const FAILED: &str =
    "The picture could not be added just now. Nothing was changed. Try again in a moment.";
/// Toast when the map changed on another device during a change.
pub const CHANGED: &str =
    "The map changed on another device, so its picture was not changed. It is shown as it is now.";
/// Toast when the map changed on another device during a removal.
pub const REMOVE_CHANGED: &str =
    "The map changed on another device, so the picture was not removed. It is shown as it is now.";
/// The removal question: what stays and what goes.
pub const REMOVE_BODY: &str = "The pins stay. The picture is deleted for good on every device, unless another map still uses it.";

/// The sentence for a refused picture, with what to do.
pub const fn refusal(reason: PictureRefusal) -> &'static str {
    match reason {
        PictureRefusal::TooBig => {
            "This picture is larger than 25 MB, so it cannot be kept. Choose a smaller one."
        },
        PictureRefusal::NotAPicture => {
            "This file is not a PNG, JPEG or WebP picture. Choose another file."
        },
        PictureRefusal::Svg => {
            "Vector drawings (SVG) cannot be kept. Save the drawing as PNG or JPEG, then choose that."
        },
        PictureRefusal::Animated => "Animated pictures cannot be kept. Choose a still picture.",
        PictureRefusal::Cmyk => {
            "This JPEG uses CMYK colours, which cannot be kept. Save a copy in RGB, then choose that."
        },
        PictureRefusal::TooLargeDecoded => {
            "This picture is too large to open safely. Choose a smaller one."
        },
        PictureRefusal::TransparentTooBig => {
            "This picture has see-through parts and is too large to keep that way. Choose a smaller one, or one without transparency."
        },
        PictureRefusal::Unreadable => {
            "This picture is damaged, or in a form the app cannot read. Choose another one."
        },
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PictureRefusal;

    use super::{preparing, refusal};

    #[test]
    fn the_progress_line_moves_in_tens() {
        assert_eq!(preparing(None), "Preparing the picture…");
        assert_eq!(
            preparing(Some(4)),
            "Preparing the picture… Less than 10% done."
        );
        assert_eq!(preparing(Some(45)), "Preparing the picture… 40% done.");
        assert_eq!(preparing(Some(100)), "Preparing the picture… 100% done.");
    }

    #[test]
    fn every_refusal_says_what_to_do() {
        let all = [
            PictureRefusal::TooBig,
            PictureRefusal::NotAPicture,
            PictureRefusal::Svg,
            PictureRefusal::Animated,
            PictureRefusal::Cmyk,
            PictureRefusal::TooLargeDecoded,
            PictureRefusal::TransparentTooBig,
            PictureRefusal::Unreadable,
        ];
        for reason in all {
            let text = refusal(reason);
            assert!(text.ends_with('.'), "{text}");
            assert!(text.contains("Choose") || text.contains("Save"), "{text}");
        }
        assert_ne!(refusal(PictureRefusal::Svg), refusal(PictureRefusal::Cmyk));
    }
}
