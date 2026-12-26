//! Every sentence the map screen says, in one place. Plain, calm English; never a title,
//! a label or a position in the text itself (titles are shown on screen, never logged).

use wa_api::{PageGone, PictureState};

/// The small line above the map's title.
pub const OVERLINE: &str = "Map";
/// Shown while the map is read.
pub const LOADING: &str = "Opening the map…";
/// Title of the note for an unknown or trashed map.
pub const MISSING_TITLE: &str = "This map is not here";
/// Body of the note for an unknown or trashed map.
pub const MISSING_BODY: &str = "It may be in the trash, or it was never made on this device.";
/// Shown while the picture's bytes are read.
pub const READING: &str = "Opening the picture…";
/// The picture's bytes are not on this device yet.
pub const NOT_YET: &str = "The picture is not on this device yet. Sync brings it.";
/// The writer removed the picture.
pub const REMOVED: &str = "The picture was removed. The pins stay.";
/// The stored bytes do not match the record.
pub const DAMAGED: &str = "The picture cannot be opened. Sync may bring a good copy.";
/// The bytes could not be read this time.
pub const FAILED: &str = "The picture could not be shown just now. Try again in a moment.";
/// Shown with no pins on the map.
pub const NO_PINS: &str = "No pins on this map yet.";
/// Button and heading of the pin list.
pub const PINS: &str = "Pins";
/// The Pins button's name, with the map's pin count: "Pins, 60".
pub fn pins_button(count: usize) -> String {
    format!("{PINS}, {count}")
}
/// The accessible name of the button that goes to the previous pin on the same spot.
pub const PREVIOUS_PIN: &str = "Previous pin here";
/// The accessible name of the button that goes to the next pin on the same spot.
pub const NEXT_PIN: &str = "Next pin here";
/// Hint of the pin list when it is shown beside a picture.
pub const PINS_HINT: &str = "Choose a pin to see its page.";
/// The picture's alternative text.
pub const PICTURE_ALT: &str = "The map's picture";
/// The stage's accessible name.
pub const STAGE: &str = "Map. Arrow keys move the view or, from a pin, to the next pin. Enter opens the pin's card. + and − zoom, 0 fits.";
/// The map options menu's button and its label.
pub const MAP_OPTIONS: &str = "Map options";
/// The menu item and the dialog's headline that rename the map.
pub const RENAME_MAP: &str = "Rename map";
/// The title shown for a map with no title; tapping it renames the map.
pub const NAME_MAP: &str = "Name this map";
/// The rename dialog's field.
pub const NAME_LABEL: &str = "Title";
/// The top bar's link to the notes of the map.
pub const OPEN_NOTES: &str = "Open notes";
/// Closes the pin card.
pub const CLOSE: &str = "Close pin";
/// The card's link to the pin's page.
pub const OPEN_PAGE: &str = "Open page";
/// The zoom buttons and the fit.
pub const ZOOM_IN: &str = "Zoom in";
/// Zooms out.
pub const ZOOM_OUT: &str = "Zoom out";
/// Fits the picture again.
pub const FIT: &str = "Fit";
/// Said by a conflict copy's card.
pub const CONFLICT: &str = "Two devices moved this pin. This is the copy kept from the other one.";
/// Said in a pin's name for a conflict copy.
pub const CONFLICT_SHORT: &str = "Conflict copy";
/// Said when the page is not on this device yet.
pub const GONE_NOT_HERE: &str = "This page is not on this device yet; sync brings it.";
/// Said when the page is in the trash.
pub const GONE_TRASHED: &str = "This page is in the trash, so the pin cannot open it.";
/// Said when the page was purged.
pub const GONE_PURGED: &str = "This page was deleted, so the pin cannot open it.";
/// The name of a pin with no label and no page title.
pub const UNTITLED: &str = "Untitled";

/// Why a pin's page cannot be opened, in a sentence.
pub const fn gone(reason: PageGone) -> &'static str {
    match reason {
        PageGone::NotHere => GONE_NOT_HERE,
        PageGone::Trashed => GONE_TRASHED,
        PageGone::Purged => GONE_PURGED,
    }
}

/// The calm note that replaces a picture in this state (`None` for a picture that is here).
pub const fn picture_note(state: PictureState) -> Option<&'static str> {
    match state {
        PictureState::Here => None,
        PictureState::NotYet => Some(NOT_YET),
        PictureState::Removed => Some(REMOVED),
        PictureState::Damaged => Some(DAMAGED),
    }
}

/// What a pin shows as its name: its label, else its page's title.
pub fn heading(label: &str, page_title: &str) -> String {
    let label = label.trim();
    if !label.is_empty() {
        return label.to_owned();
    }
    let title = page_title.trim();
    if title.is_empty() {
        UNTITLED.to_owned()
    } else {
        title.to_owned()
    }
}

/// The accessible name of a pin button: its heading, then what is unusual about it.
pub fn pin_name(label: &str, page_title: &str, gone: Option<PageGone>, conflict: bool) -> String {
    let mut name = format!("Pin: {}", heading(label, page_title));
    if conflict {
        name.push_str(". ");
        name.push_str(CONFLICT_SHORT);
    }
    if let Some(reason) = gone {
        name.push_str(". ");
        name.push_str(gone_short(reason));
    }
    name
}

/// The short form of a gone reason, for the accessible name.
const fn gone_short(reason: PageGone) -> &'static str {
    match reason {
        PageGone::NotHere => "Page not on this device yet",
        PageGone::Trashed => "Page in the trash",
        PageGone::Purged => "Page deleted",
    }
}

/// "1 pin" or "3 pins".
pub fn pin_count(count: usize) -> String {
    if count == 1 {
        "1 pin".to_owned()
    } else {
        format!("{count} pins")
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{PageGone, PictureState};

    use super::{CONFLICT, NOT_YET, UNTITLED, gone, heading, picture_note, pin_count, pin_name};

    #[test]
    fn a_pin_is_named_by_its_label_then_its_page() {
        assert_eq!(heading("Maren's boat", "Maren"), "Maren's boat");
        assert_eq!(
            heading("   ", "Maren"),
            "Maren",
            "a blank label is no label"
        );
        assert_eq!(heading("", "  "), UNTITLED);
    }

    #[test]
    fn unusual_pins_say_so_in_their_name() {
        assert_eq!(pin_name("Door", "Archive", None, false), "Pin: Door");
        let copy = pin_name("Door", "Archive", None, true);
        assert!(copy.ends_with("Conflict copy"), "{copy}");
        let gone_name = pin_name("", "Harbour", Some(PageGone::Trashed), false);
        assert_eq!(gone_name, "Pin: Harbour. Page in the trash");
    }

    #[test]
    fn every_gone_reason_has_its_sentence() {
        assert_eq!(
            gone(PageGone::NotHere),
            "This page is not on this device yet; sync brings it."
        );
        assert!(gone(PageGone::Trashed).contains("trash"));
        assert!(gone(PageGone::Purged).contains("deleted"));
    }

    #[test]
    fn a_picture_that_is_here_has_no_note() {
        assert_eq!(picture_note(PictureState::Here), None);
        assert_eq!(picture_note(PictureState::NotYet), Some(NOT_YET));
        assert!(picture_note(PictureState::Removed).is_some());
        assert!(picture_note(PictureState::Damaged).is_some());
    }

    #[test]
    fn the_conflict_copy_sentence_is_the_agreed_one() {
        assert_eq!(
            CONFLICT,
            "Two devices moved this pin. This is the copy kept from the other one."
        );
    }

    #[test]
    fn pins_are_counted_in_plain_words() {
        assert_eq!(pin_count(0), "0 pins");
        assert_eq!(pin_count(1), "1 pin");
        assert_eq!(pin_count(4), "4 pins");
    }
}
