//! The answer to one question: one big field for text and numbers, the sheet's own chips
//! and link pickers for the rest. Answers go into the sheet as they are typed.

use leptos::either::EitherOf5;
use leptos::html;
use leptos::prelude::{
    AriaAttributes, Callable, Callback, ClassAttribute, GlobalAttributes, IntoView, NodeRef,
    NodeRefAttribute, OnAttribute, PropAttribute, WithUntracked, component, event_target_value,
    view,
};
use wa_domain::{FieldKey, FieldType, FieldValue};
use wasm_bindgen::JsValue;
use web_sys::KeyboardEvent;

use super::flow::Question;
use crate::screens::page::session::PageState;
use crate::screens::page::sheet::field::{ChoiceValue, number_value, put, text_value};
use crate::screens::page::sheet::links::LinkValues;
use crate::state::use_app;

/// The field for `question`; Enter in a text or number field runs `next`.
#[component]
pub fn Answer(
    /// The page interviewed.
    state: PageState,
    /// The question on screen.
    question: Question,
    /// Moves on to the next question.
    next: Callback<()>,
) -> impl IntoView {
    let (key, label, help) = (question.key, question.label, question.help);
    match question.ty {
        FieldType::Text => EitherOf5::A(
            view! { <TypedAnswer state=state key=key label=label help=help number=false next=next /> },
        ),
        FieldType::Number => EitherOf5::B(
            view! { <TypedAnswer state=state key=key label=label help=help number=true next=next /> },
        ),
        FieldType::Choice { options } => {
            EitherOf5::C(view! { <ChoiceValue state=state key=key label=label options=options /> })
        },
        FieldType::Link { kind } => EitherOf5::D(
            view! { <LinkValues state=state key=key label=label kind=kind many=false /> },
        ),
        FieldType::Links { kind } => EitherOf5::E(
            view! { <LinkValues state=state key=key label=label kind=kind many=true /> },
        ),
    }
}

/// Whether a key press means "next": Enter without Shift (Shift+Enter starts a new line).
pub fn moves_on(key: &str, shift: bool) -> bool {
    key == "Enter" && !shift
}

/// The stored value as typed text.
fn shown(state: PageState, key: &FieldKey) -> String {
    state
        .meta
        .with_untracked(|meta| match meta.fields.get(key) {
            Some(FieldValue::Text(text)) => text.clone(),
            Some(FieldValue::Number(number)) => number.to_string(),
            _ => String::new(),
        })
}

/// A text (several lines, Shift+Enter for a new one) or a whole number, focused on arrival.
#[component]
fn TypedAnswer(
    state: PageState,
    key: FieldKey,
    label: String,
    help: String,
    number: bool,
    next: Callback<()>,
) -> impl IntoView {
    let app = use_app();
    let field = NodeRef::<html::Textarea>::new();
    field.on_load(|el| {
        let _focused: Result<(), JsValue> = el.focus();
        let end = el.value().len();
        let end = u32::try_from(end).unwrap_or(u32::MAX);
        let _placed: Result<(), JsValue> = el.set_selection_range(end, end);
    });
    let start = shown(state, &key);
    let input = move |event| {
        let text = event_target_value(&event);
        let value = if number {
            match number_value(&text) {
                Ok(value) => value,
                Err(_not_a_number) => return,
            }
        } else {
            text_value(&text)
        };
        let key = key.clone();
        state.edit(app, true, move |meta| put(meta, key, value));
    };
    let keys = move |event: KeyboardEvent| {
        if !event.is_composing() && moves_on(&event.key(), event.shift_key()) {
            event.prevent_default();
            next.run(());
        }
    };
    view! {
        <textarea
            class="wa-interview__input"
            class:wa-interview__input--number=number
            node_ref=field
            rows=if number { "1" } else { "3" }
            inputmode=if number { "numeric" } else { "text" }
            enterkeyhint="next"
            autocomplete="off"
            aria-label=label
            placeholder=help
            prop:value=start
            on:input=input
            on:keydown=keys
        ></textarea>
    }
}

#[cfg(test)]
mod tests {
    use super::moves_on;

    #[test]
    fn enter_moves_on_but_not_with_shift() {
        assert!(moves_on("Enter", false));
        assert!(!moves_on("Enter", true), "new line");
        assert!(!moves_on("a", false), "another key");
    }
}
