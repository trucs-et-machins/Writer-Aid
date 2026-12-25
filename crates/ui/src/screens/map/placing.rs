//! Placing a new pin: the cross sits in the middle of the view and moves with a tap or the
//! arrows; a tap or Enter places it, which opens the pin form at that point.

use leptos::prelude::Set;

use super::edit::{Editing, Mode};
use super::form::Form;

/// Starts placing: the cross is in the middle of the view until it is moved.
pub fn start(edit: Editing) {
    edit.missed.set(false);
    edit.at.set(None);
    edit.mode.set(Mode::Placing);
}

/// Places the pin at `(x, y)`: the form opens for it, with the point kept.
pub fn place(edit: Editing, (x, y): (u32, u32)) {
    edit.at.set(None);
    edit.mode.set(Mode::Still);
    edit.form.set(Form::new_at(x, y));
    edit.form_open.set(true);
}
