//! A labelled text box of the relationship dialog.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, IntoAny, IntoView, Memo, OnAttribute, PropAttribute,
    RwSignal, Update, With, component, event_target_value, view,
};

use super::form::Form;

/// Which text of the form a [`TextLine`] edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// What the other page is to this one.
    Role,
    /// What this page is to the other one.
    Reverse,
    /// The note.
    Note,
}

/// One labelled text box of the form; the note gets several lines.
#[component]
pub fn TextLine(
    /// The form.
    form: RwSignal<Form>,
    /// What the box is called.
    label: Memo<String>,
    /// The text it edits.
    part: Part,
) -> impl IntoView {
    let value = move || form.with(|form| field(form, part).clone());
    let set = move |text: String| form.update(|form| *field_mut(form, part) = text);
    let input = if part == Part::Note {
        view! {
            <textarea class="wa-sheet-field__input" rows="2" prop:value=value
                on:input=move |event| set(event_target_value(&event))></textarea>
        }
        .into_any()
    } else {
        view! {
            <input class="wa-sheet-field__input" autocomplete="off" prop:value=value
                on:input=move |event| set(event_target_value(&event)) />
        }
        .into_any()
    };
    view! {
        <label class="wa-sheet-field wa-sheet-field--wide">
            <span class="wa-sheet-field__label">{move || label.get()}</span>
            {input}
        </label>
    }
}

const fn field(form: &Form, part: Part) -> &String {
    match part {
        Part::Role => &form.role,
        Part::Reverse => &form.reverse,
        Part::Note => &form.note,
    }
}

const fn field_mut(form: &mut Form, part: Part) -> &mut String {
    match part {
        Part::Role => &mut form.role,
        Part::Reverse => &mut form.reverse,
        Part::Note => &mut form.note,
    }
}
