//! What outlives a folder form on the phone: the vault may lock while the writer is in
//! Android's settings, and the screen that showed the form is then replaced.

use leptos::prelude::RwSignal;

/// Trips to Android's settings, kept in memory only.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhoneFolder {
    /// Left from the folder form: it opens again until Back, another place or a connection.
    pub went: RwSignal<bool>,
    /// Left from the "no access" notice: sync goes again on the way back.
    pub resync: RwSignal<bool>,
}
