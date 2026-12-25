//! The choice a conflict copy's card offers, and what each choice does. The steps run in order;
//! a conflict stops them and reads the map again, so nothing is overwritten.

use leptos::prelude::{AddAnyAttr, CollectView, IntoView, component, view};
use leptos::task::spawn_local;
use wa_api::{ApiError, PinView};

use super::{Keep, Step, choices, other_of, remove_call, save_call, steps_for};
use crate::components::{Button, ButtonStyle};
use crate::screens::map::state::MapState;
use crate::screens::map::words_edit::{
    CHANGED, COPY_REMOVED, KEEP_BOTH, KEEP_OTHER, KEEP_THIS, PIN_KEPT,
};
use crate::screens::page::changes;
use crate::state::{AppState, use_app};

/// The buttons that settle a conflict copy, the ones that make sense for it.
#[component]
pub fn KeepChoices(
    /// The map's state.
    state: MapState,
    /// The copy the card shows.
    copy: PinView,
) -> impl IntoView {
    let app = use_app();
    let copy_for_view = copy.clone();
    let offered = move || {
        let pins = state.pins();
        choices(&copy_for_view, other_of(&pins, &copy_for_view))
    };
    move || {
        offered()
            .into_iter()
            .map(|keep| {
                let copy = copy.clone();
                let label = match keep {
                    Keep::This => KEEP_THIS,
                    Keep::Other => KEEP_OTHER,
                    Keep::Both => KEEP_BOTH,
                };
                view! {
                    <Button variant=ButtonStyle::Tonal on:click=move |_| run(app, state, keep, &copy)>
                        {label}
                    </Button>
                }
            })
            .collect_view()
    }
}

/// Runs the steps of `keep` for `copy`, with the other pin as it is now.
pub fn run(app: AppState, state: MapState, keep: Keep, copy: &PinView) {
    let pins = state.pins();
    let other = other_of(&pins, copy).cloned();
    let steps = steps_for(keep, state.id, copy, other.as_ref());
    spawn_local(async move {
        let mut outcome = Ok(());
        for step in steps {
            let sent = match step {
                Step::Save { id, draft } => app.call(&save_call(id, draft)).await.map(|_| ()),
                Step::Remove { id, base } => app.call(&remove_call(id, base)).await,
            };
            if let Err(error) = sent {
                outcome = Err(error);
                break;
            }
        }
        changes::bump();
        match outcome {
            Ok(()) if keep == Keep::Other => app.toasts.show(COPY_REMOVED),
            Ok(()) => app.toasts.show(PIN_KEPT),
            Err(ApiError::Conflict) => app.toasts.show(CHANGED),
            Err(error) => app.toasts.error(&error),
        }
    });
}
