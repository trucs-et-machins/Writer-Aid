//! Where a field's input reads and writes its value: the sheet of the page on screen, or a
//! form that is saved later.

use leptos::either::EitherOf5;
use leptos::prelude::{
    Callable, Callback, Get, IntoView, Memo, RwSignal, Set, With, component, view,
};
use wa_domain::{FieldKey, FieldType, FieldValue};

use super::super::session::PageState;
use super::field::{ChoiceValue, NumberValue, TextValue, put};
use super::links::LinkValues;
use crate::state::AppState;

/// The place of one value.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    value: Memo<Option<FieldValue>>,
    set: Callback<(Option<FieldValue>, bool)>,
    wrong: Callback<bool>,
    form: bool,
}

impl Place {
    /// The value under `key` on the sheet on screen, saved as it changes.
    pub fn of(app: AppState, state: PageState, key: FieldKey) -> Self {
        let shown = key.clone();
        Self {
            value: Memo::new(move |_| state.meta.with(|meta| meta.fields.get(&shown).cloned())),
            set: Callback::new(move |(value, delayed)| {
                let key = key.clone();
                state.edit(app, delayed, move |meta| put(meta, key, value));
            }),
            wrong: Callback::new(|_wrong| ()),
            form: false,
        }
    }

    /// A value held by a form; `wrong` is true while something is typed that cannot be saved.
    pub fn held(value: RwSignal<Option<FieldValue>>, wrong: RwSignal<bool>) -> Self {
        Self {
            value: Memo::new(move |_| value.get()),
            set: Callback::new(move |(new, _delayed)| value.set(new)),
            wrong: Callback::new(move |is| wrong.set(is)),
            form: true,
        }
    }

    /// The value there.
    pub const fn value(self) -> Memo<Option<FieldValue>> {
        self.value
    }

    /// Whether a form holds it: its inputs must not move while a button is pressed.
    pub const fn in_form(self) -> bool {
        self.form
    }

    /// Puts `value` there; typed text (`delayed`) is saved after a pause.
    pub fn put(self, value: Option<FieldValue>, delayed: bool) {
        self.wrong.run(false);
        self.set.run((value, delayed));
    }

    /// What is typed cannot be saved; the value stays as it was.
    pub fn refuse(self) {
        self.wrong.run(true);
    }
}

/// The input for a field of type `ty`.
#[component]
pub fn ValueInput(
    /// Where the value is.
    place: Place,
    /// What the field holds.
    ty: FieldType,
    /// The field's name.
    label: String,
    /// A hint shown while it is empty.
    help: String,
) -> impl IntoView {
    match ty {
        FieldType::Text => EitherOf5::A(view! { <TextValue place=place label=label help=help /> }),
        FieldType::Number => {
            EitherOf5::B(view! { <NumberValue place=place label=label help=help /> })
        },
        FieldType::Choice { options } => {
            EitherOf5::C(view! { <ChoiceValue place=place label=label options=options /> })
        },
        FieldType::Link { kind } => {
            EitherOf5::D(view! { <LinkValues place=place label=label kind=kind many=false /> })
        },
        FieldType::Links { kind } => {
            EitherOf5::E(view! { <LinkValues place=place label=label kind=kind many=true /> })
        },
    }
}
