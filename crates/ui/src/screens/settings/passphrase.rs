//! The passphrase rows of Security: "Change passphrase", a re-key to resume or to confirm,
//! and "Remove the old folder" once a re-key is done (ADR 0020). The removal's dialogs are in
//! [`remove_old`](super::remove_old).

use leptos::prelude::{AddAnyAttr, Get, IntoView, RwSignal, Set, Show, Signal, component, view};
use leptos::task::spawn_local;
use wa_api::{GetRekey, RekeyStatus, RekeyStep};

use super::keep_mine::KeepMine;
use super::rekey::{Flow, RekeyDialog, Stage};
use super::remove_old::{Refusals, RemoveDialogs, remove_old};
use super::row::Row;
use crate::components::{Button, ButtonStyle};
use crate::state::use_app;

/// The rows, and the dialogs they open.
#[component]
pub fn PassphraseRows() -> impl IntoView {
    let app = use_app();
    let status = RwSignal::new(RekeyStatus::default());
    let flow = Flow::new(status);
    let removing = RwSignal::new(false);
    let keeping = RwSignal::new(false);
    let refusals = Refusals::new();
    spawn_local(async move {
        if let Ok(found) = app.call(&GetRekey).await {
            status.set(found);
            match preview() {
                Some(Preview::Stage(stage)) => {
                    flow.rekey.set(found_again());
                    flow.show(stage);
                },
                Some(Preview::Keep) => keeping.set(true),
                Some(Preview::Confirm) => removing.set(true),
                Some(Preview::Refuse) => remove_old(app, status, refusals),
                None => {},
            }
        }
    });
    let step = move || status.get().step;
    let stopped =
        move || matches!(step(), RekeyStep::Copying | RekeyStep::Finishing) && !flow.open.get();
    let unconfirmed = move || step() == RekeyStep::Words && !flow.open.get();
    let old_folder = move || status.get().old_folder && step() == RekeyStep::Idle;
    view! {
        <Row title="Passphrase" detail="Change it, or re-key the vault so the old one opens nothing that syncs.">
            <Button variant=ButtonStyle::Tonal icon="lock" attr:disabled=move || step() != RekeyStep::Idle on:click=move |_| flow.show(Stage::Form)>"Change…"</Button>
        </Row>
        <KeepMine status=status open=keeping />
        <Show when=stopped>
            <Row title="A re-key stopped" detail=Signal::derive(move || stopped_detail(step() == RekeyStep::Finishing))>
                <Button variant=ButtonStyle::Tonal on:click=move |_| flow.show(Stage::Resume)>"Resume…"</Button>
            </Row>
        </Show>
        <Show when=unconfirmed>
            <Row title="Confirm your new recovery words" detail="The re-key is done. It ends once you type back three of its new words.">
                <Button variant=ButtonStyle::Tonal on:click=move |_| flow.show(Stage::Words)>"Show words"</Button>
            </Row>
        </Show>
        <Show when=old_folder>
            <Row title="Remove the old folder" detail="The copy under the old key stays until every device has followed. Removing it frees the space, here and in the sync place.">
                <Button variant=ButtonStyle::Tonal icon="delete" on:click=move |_| removing.set(true)>"Remove…"</Button>
            </Row>
        </Show>
        <RekeyDialog flow=flow />
        <RemoveDialogs open=removing status=status refusals=refusals />
    }
}

/// What the "re-key stopped" row says: once switched it can only be finished.
fn stopped_detail(switched: bool) -> String {
    if switched {
        "The sync place already uses the new key. Resume to finish and get your new recovery words."
            .to_owned()
    } else {
        "Resume it, or cancel it: your vault is unchanged until it ends.".to_owned()
    }
}

/// `?rekey=` previews, in the demo.
enum Preview {
    /// A step of the passphrase dialog.
    Stage(Stage),
    /// "Keep only your passphrase?".
    Keep,
    /// The first "Remove the old folder?" confirmation.
    Confirm,
    /// The removal is asked at once: the demo answers with what the address names.
    Refuse,
}

/// The preview `?rekey=` asks for.
fn preview() -> Option<Preview> {
    let search = crate::start::search();
    let (_key, value) = crate::start::pairs(&search).find(|(key, _value)| *key == "rekey")?;
    match value {
        "form" | "again" => Some(Preview::Stage(Stage::Form)),
        "lock" => Some(Preview::Stage(Stage::Lock)),
        "copying" => Some(Preview::Stage(Stage::Copying)),
        "stopped" => Some(Preview::Stage(Stage::Resume)),
        "words" | "skipped" => Some(Preview::Stage(Stage::Words)),
        "confirm" => Some(Preview::Stage(Stage::Confirm)),
        "keepmine" => Some(Preview::Keep),
        "remove" => Some(Preview::Confirm),
        "lost" | "lost-many" | "notcopied" => Some(Preview::Refuse),
        _ => None,
    }
}

/// `?rekey=again`: the form of a vault re-keyed before, with a new re-key ticked.
fn found_again() -> bool {
    let search = crate::start::search();
    crate::start::pairs(&search).any(|pair| pair == ("rekey", "again"))
}
