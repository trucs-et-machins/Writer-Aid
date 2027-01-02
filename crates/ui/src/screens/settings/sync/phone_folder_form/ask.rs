//! What is said before Android's settings open, and on a phone too old for them.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, component, view,
};

use super::super::attempt::AttemptError;
use super::super::choose::{BackToList, Entry};
use super::form::Form;
use super::heading;
use super::words::{ASK_FACTS, ASK_INTRO, ASK_NEXT, STILL_OFF, TOO_OLD};
use crate::components::{Button, ButtonStyle};

/// While the phone is asked, or after it did not answer.
#[component]
pub fn Checking(
    /// The form.
    form: Form,
) -> impl IntoView {
    let failed = move || form.asking.error.get().is_some();
    view! {
        <p class="wa-connect__text" role="status">
            {move || (!failed()).then_some("Looking at this phone…")}
        </p>
        <AttemptError attempt=form.asking />
        {move || failed().then(|| view! {
            <div class="wa-connect__actions">
                <Button variant=ButtonStyle::Tonal on:click=move |_| form.check()>"Try again"</Button>
            </div>
        })}
    }
}

/// Why "All files access" is needed, what it allows, and what to do next.
#[component]
pub fn Ask(
    /// The form.
    form: Form,
    /// How the writer came here.
    way: Entry,
    /// Whether the heading takes the focus.
    focuses: bool,
) -> impl IntoView {
    let open = move |_| form.open_settings();
    let still_off = form.returned.get_untracked();
    view! {
        {heading("Writer Aid needs your permission", focuses)}
        <p class="wa-connect__text">{ASK_INTRO}</p>
        <ul class="wa-phone-folder__facts">
            {ASK_FACTS.iter().map(|fact| view! { <li>{*fact}</li> }).collect_view()}
        </ul>
        <p class="wa-connect__text">{ASK_NEXT}</p>
        <div class="wa-phone-folder__status" role="status">
            {still_off.then(|| view! { <p class="wa-phone-folder__note">{STILL_OFF}</p> })}
        </div>
        <AttemptError attempt=form.opening />
        <div class="wa-connect__actions">
            <Button icon="folder" on:click=open attr:disabled=move || form.opening.busy.get()>
                "Open Android settings"
            </Button>
            {way.has_back().then(|| view! { <BackToList /> })}
        </div>
    }
}

/// Android 10 has no such permission.
#[component]
pub fn TooOld(
    /// How the writer came here.
    way: Entry,
    /// Whether the heading takes the focus.
    focuses: bool,
) -> impl IntoView {
    view! {
        {heading("Not on this phone", focuses)}
        <p class="wa-connect__text" role="status">{TOO_OLD}</p>
        {way.has_back().then(|| view! { <div class="wa-connect__actions"><BackToList /></div> })}
    }
}
