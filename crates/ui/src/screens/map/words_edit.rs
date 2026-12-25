//! Every sentence the pin editing says (placing, moving, the form, conflicts). Plain, calm English.

/// The button that starts a new pin.
pub const ADD_PIN: &str = "Add pin";
/// Said beside the add button when the map has no picture to place pins on.
pub const NO_PICTURE_PINS: &str = "Pins can be placed and moved once the map has its picture here.";
/// Said while placing a pin.
pub const PLACING_HINT: &str = "Tap the picture where the pin goes.";
/// The bar's words after a tap outside the picture while placing or moving.
pub const TAP_ON_PICTURE: &str = "Tap on the picture.";
/// The keyboard half of the placing hint: shown to fine pointers, read by screen readers.
pub const PLACING_KEYS: &str = "Arrows move the cross; Enter places it.";
/// Said while moving a pin.
pub const MOVING_HINT: &str = "Drag the pin, or tap a new place.";
/// The keyboard half of the moving hint: shown to fine pointers, read by screen readers.
pub const MOVING_KEYS: &str = "Arrows nudge it; Enter saves.";
/// Cancels placing, moving or the form.
pub const CANCEL: &str = "Cancel";
/// Saves a move or a form.
pub const SAVE: &str = "Save";
/// The card's button that changes a pin's page or label.
pub const EDIT: &str = "Edit";
/// The card's button that moves a pin.
pub const MOVE: &str = "Move";
/// The card's button that removes a pin.
pub const REMOVE: &str = "Remove";
/// Why a pin cannot be moved yet.
pub const MOVE_NEEDS_PICTURE: &str = "Moving needs the picture here.";
/// Shown after a pin is removed, with an Undo button.
pub const PIN_REMOVED: &str = "Pin removed";
/// The toast's button that brings a removed pin back.
pub const UNDO: &str = "Undo";
/// Shown after a pin is added.
pub const PIN_ADDED: &str = "Pin added";
/// Shown after a pin is saved.
pub const PIN_SAVED: &str = "Pin saved";
/// Shown after a copy is kept.
pub const PIN_KEPT: &str = "Pin kept";
/// Shown after a copy is removed.
pub const COPY_REMOVED: &str = "Copy removed";
/// Shown after "Keep this one" removes the other pin.
pub const OTHER_REMOVED: &str = "Other pin removed";
/// The form's heading for a new pin.
pub const FORM_NEW: &str = "Add a pin";
/// The form's heading for a pin being changed.
pub const FORM_EDIT: &str = "Edit pin";
/// The field for the page a pin points at.
pub const PAGE: &str = "Page";
/// Button that picks the page of a pin.
pub const PICK_PAGE: &str = "Pick a page";
/// Button that picks another page.
pub const CHANGE_PAGE: &str = "Change page";
/// The label field.
pub const LABEL: &str = "Label (optional)";
/// The count under the label: "n of 80".
pub fn label_count(count: usize) -> String {
    format!("{count} of 80")
}
/// Said when a label is over the limit.
pub const LABEL_OVER: &str = "Shorten the label to 80 characters or fewer.";
/// Neutral help while no page is chosen, before Save is pressed.
pub const PAGE_HINT: &str = "Pick the page this pin points at, then save.";
/// Said in red when no page is chosen and Save was pressed.
pub const NO_PAGE_YET: &str = "Choose the page the pin points at.";
/// Said after a save that met a changed pin; the map is read again.
pub const CHANGED: &str = "This pin changed on another device; here is how it is now.";
/// Said in the form after a conflict; the typed words stay.
pub const CHANGED_FORM: &str = "This pin changed on another device; here is how it is now. Your words are kept: check them, then save again.";
/// The older-devices question's confirm button.
pub const ANYWAY_PIN: &str = "Add the pin anyway";
/// The copy's choice to keep the copy.
pub const KEEP_THIS: &str = "Keep this one";
/// The copy's choice to keep the other pin.
pub const KEEP_OTHER: &str = "Keep the other";
/// The copy's choice to keep both.
pub const KEEP_BOTH: &str = "Keep both";
/// The heading of a conflict copy's choice.
pub const WHICH: &str = "Which one is right?";
/// Said on the original's card while its copy waits.
pub const COPY_WAITS: &str = "A copy of this pin waits. Its card has the choice.";
/// The original's button that opens the waiting copy.
pub const OPEN_COPY: &str = "Open the copy";
/// The accessible name of the cross while placing.
pub const CROSS: &str = "Where the pin goes";
/// The accessible name of a pin being placed or moved.
pub const DRAFT: &str = "New pin here";
