//! The add-a-picture dialog, one step at a time, and the older-devices question it may lead to.

use leptos::prelude::{
    AddAnyAttr, AnyView, AriaAttributes, Callback, ClassAttribute, ElementChild, Get, IntoAny,
    IntoView, Signal, With, component, view,
};

use wa_api::PictureState;

use super::super::state::Loaded;
use super::flow::{choose, go_anyway};
use super::step::Step;
use super::{ImportFlow, words};
use crate::components::{Button, ButtonStyle, Dialog};
use crate::screens::older_devices::OlderDevicesDialog;

/// The dialog for a picture change, and the older-devices question when a device is behind.
#[component]
pub fn ImportDialog(
    /// The flow whose steps this shows.
    flow: ImportFlow,
) -> impl IntoView {
    let devices = Signal::derive(move || match flow.step.get() {
        Step::Older(devices) => devices,
        Step::Closed
        | Step::Ask
        | Step::Preparing
        | Step::Refused(_)
        | Step::Gone
        | Step::Failed(_) => Vec::new(),
    });
    view! {
        <Dialog open=flow.open headline=move || headline(flow) icon="image">
            {move || body(flow)}
        </Dialog>
        <OlderDevicesDialog
            open=flow.older
            devices=devices
            confirm=words::ANYWAY
            on_confirm=Callback::new(move |()| go_anyway(flow))
        />
    }
}

/// The headline: "Change picture" for the change note or a map with a picture that is here, else
/// "Add a picture".
fn headline(flow: ImportFlow) -> &'static str {
    let asked = matches!(flow.step.get(), Step::Ask);
    let has = flow.state().loaded.with(|loaded| {
        matches!(loaded, Loaded::Found(view) if view.picture.is_some_and(|picture| picture.state != PictureState::Removed))
    });
    if asked || has {
        words::CHANGE
    } else {
        words::ADD
    }
}

/// The body and actions of the current step.
fn body(flow: ImportFlow) -> AnyView {
    match flow.step.get() {
        Step::Ask => view! {
            <p class="wa-dialog__body">{words::CHANGE_NOTE}</p>
            {actions(flow, Some(words::CHOOSE), words::CANCEL)}
        }
        .into_any(),
        Step::Preparing => view! {
            <p class="wa-dialog__body">{words::PREPARING}</p>
            <p class="wa-dialog__body">{words::PREPARING_WAIT}</p>
            <progress class="wa-import__bar" aria-label=words::PREPARING></progress>
            {actions(flow, None, words::CANCEL)}
        }
        .into_any(),
        Step::Refused(reason) => view! {
            <p class="wa-dialog__body">{words::refusal(reason)}</p>
            {actions(flow, Some(words::CHOOSE_ANOTHER), words::CANCEL)}
        }
        .into_any(),
        Step::Gone => view! {
            <p class="wa-dialog__body">{words::GONE}</p>
            {actions(flow, Some(words::CHOOSE), words::CANCEL)}
        }
        .into_any(),
        Step::Failed(text) => view! {
            <p class="wa-dialog__body">{text}</p>
            {actions(flow, None, words::CLOSE)}
        }
        .into_any(),
        Step::Closed | Step::Older(_) => ().into_any(),
    }
}

/// The dialog's buttons: an optional step forward, and the way out.
fn actions(flow: ImportFlow, next: Option<&'static str>, dismiss: &'static str) -> impl IntoView {
    view! {
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| flow.cancel()>{dismiss}</Button>
            {next.map(|label| view! {
                <Button attr:disabled=move || flow.busy.get() on:click=move |_| choose(flow)>{label}</Button>
            })}
        </div>
    }
}
