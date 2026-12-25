//! The choice a conflict copy's card offers, and what each choice does.
//!
//! The steps run in order; a conflict stops them and reads the map again, so nothing is
//! overwritten. A choice that removes a pin says so with Undo, which brings that pin back as an
//! ordinary pin. On a phone the card closes, for it would cover that message.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetValue,
    GlobalAttributes, IntoView, Memo, Set, StoredValue, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, PinDraft, PinView};
use wa_domain::PageId;

use super::{Keep, Step, choices, other_of, remove_call, removed_draft, save_call, steps_for};
use crate::components::{Button, ButtonStyle};
use crate::screens::graph::stage::phone;
use crate::screens::map::edit::{self, Editing, restore, view_draft};
use crate::screens::map::state::MapState;
use crate::screens::map::words_edit::{
    CHANGED, COPY_REMOVED, KEEP_BOTH, KEEP_OTHER, KEEP_THIS, OTHER_REMOVED, PIN_KEPT, REMOVE, UNDO,
    WHICH,
};
use crate::screens::page::changes;
use crate::state::{AppState, use_app};

/// The choice of a conflict copy: the answers that make sense, under a heading. With only the
/// copy left, Remove is offered beside Keep.
#[component]
pub fn KeepChoices(
    /// The map's state.
    state: MapState,
    /// The copy the card shows.
    copy: PinView,
) -> impl IntoView {
    let app = use_app();
    let busy = state.edit.busy;
    let copy = StoredValue::new(copy);
    let offered = Memo::new(move |_| {
        let copy = copy.get_value();
        let pins = state.pins();
        choices(&copy, other_of(&pins, &copy))
    });
    view! {
        <div class="wa-map__choice" role="group" aria-label=WHICH>
            <p class="wa-map__choice-title">{WHICH}</p>
            <div class="wa-map__choice-buttons">
                {move || offered.get().into_iter().map(|keep| {
                    view! {
                        <Button variant=ButtonStyle::Tonal attr:disabled=move || busy.get() on:click=move |_| run(app, state, keep, &copy.get_value())>
                            {label(keep)}
                        </Button>
                    }
                }).collect_view()}
                {move || (offered.with(Vec::len) == 1).then(|| {
                    view! {
                        <Button variant=ButtonStyle::Outlined attr:disabled=move || busy.get() on:click=move |_| {
                            let copy = copy.get_value();
                            edit::remove(app, state.edit, copy.id, view_draft(state.id, &copy), state.id);
                        }>
                            {REMOVE}
                        </Button>
                    }
                })}
            </div>
        </div>
    }
}

/// The button's words for a choice.
const fn label(keep: Keep) -> &'static str {
    match keep {
        Keep::This => KEEP_THIS,
        Keep::Other => KEEP_OTHER,
        Keep::Both => KEEP_BOTH,
    }
}

/// Runs the steps of `keep` for `copy`, with the other pin as it is now.
pub fn run(app: AppState, state: MapState, keep: Keep, copy: &PinView) {
    if !state.edit.claim() {
        return;
    }
    let pins = state.pins();
    let other = other_of(&pins, copy).cloned();
    let steps = steps_for(keep, state.id, copy, other.as_ref());
    let removed = removed_draft(keep, state.id, copy, other.as_ref());
    spawn_local(async move {
        let mut outcome = Ok(());
        for step in steps {
            let sent = match step {
                Step::Save { id, draft } => app.call(&save_call(id, draft)).await.map(|_| ()),
                Step::Remove { id, base } => match app.call(&remove_call(id, base)).await {
                    Err(ApiError::NotFound) => Ok(()),
                    answer => answer,
                },
            };
            if let Err(error) = sent {
                outcome = Err(error);
                break;
            }
        }
        state.edit.release();
        changes::bump();
        match outcome {
            Ok(()) => {
                if phone() {
                    let _gone: Option<_> = state.peek.try_set(None);
                }
                finished(app, state.edit, state.id, keep, removed);
            },
            Err(ApiError::Conflict) => app.toasts.show(CHANGED),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Says what the choice did; when it removed a pin, Undo brings that pin back.
fn finished(app: AppState, edit: Editing, map: PageId, keep: Keep, removed: Option<PinDraft>) {
    let Some(draft) = removed else {
        app.toasts.show(PIN_KEPT);
        return;
    };
    let text = if keep == Keep::Other {
        COPY_REMOVED
    } else {
        OTHER_REMOVED
    };
    let undo = leptos::prelude::Callback::new(move |()| restore(app, edit, map, draft.clone()));
    app.toasts.with_action(text, UNDO, undo);
}
