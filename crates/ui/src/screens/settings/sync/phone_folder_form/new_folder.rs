//! The name of a new folder, typed in place.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, IntoView, OnAttribute, Set, component, view,
};

use super::form::Form;
use crate::components::{Button, ButtonStyle, FieldKind, TextField};

/// The name field with "Make folder" and "Cancel".
#[component]
pub fn NewFolder(
    /// The form.
    form: Form,
    /// The folder it goes into.
    inside: String,
) -> impl IntoView {
    let busy = form.looking.busy;
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        form.make(inside.clone());
    };
    view! {
        <form class="wa-connect__form" on:submit=submit>
            <TextField label="Name of the new folder" value=form.name kind=FieldKind::Exact
                autocomplete="off" autofocus=true icon="folder" />
            <div class="wa-connect__actions">
                <Button submit=true attr:disabled=move || busy.get()>"Make folder"</Button>
                <Button variant=ButtonStyle::Text on:click=move |_| form.naming.set(false)>"Cancel"</Button>
            </div>
        </form>
    }
}
