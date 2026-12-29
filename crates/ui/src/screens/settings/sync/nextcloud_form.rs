//! Connecting Nextcloud: its address, then "Grant access" in the browser while this waits;
//! or an app password.

use core::time::Duration;

use leptos::ev::{self, SubmitEvent};
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoAny, IntoView, Memo,
    OnAttribute, PropAttribute, RwSignal, Set, Signal, component, on_cleanup,
    set_interval_with_handle, view, window_event_listener,
};

use wa_api::RemoteKind;

use super::attempt::AttemptError;
use super::choose::{BackToList, Entry};
use super::guide::Address;
use super::webdav::{ERROR, WebDavForm};
use crate::clock;
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::platform::focus;
use crate::state::connecting::ADDRESS;
use crate::state::connecting::nextcloud::{self, time_left};
use crate::state::{use_app, use_connecting};

/// How often the app asks whether access was granted.
const ASK_EVERY: Duration = Duration::from_secs(3);

/// The step the sign-in is at: waiting for the browser, the app password, or the address.
#[component]
pub fn NextcloudForm(
    /// How the writer came here.
    way: Entry,
) -> impl IntoView {
    let connecting = use_connecting();
    let waiting = Memo::new(move |_| connecting.page.get().is_some());
    move || {
        if waiting.get() {
            view! { <Waiting /> }.into_any()
        } else if connecting.by_password.get() {
            view! { <WebDavForm service=RemoteKind::Nextcloud way=way /> }.into_any()
        } else {
            view! { <AddressStep way=way /> }.into_any()
        }
    }
}

/// The address and "Open Nextcloud".
#[component]
fn AddressStep(way: Entry) -> impl IntoView {
    let app = use_app();
    let connecting = use_connecting();
    let busy = connecting.attempt.busy;
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        nextcloud::begin(&connecting, app);
    };
    view! {
        <form class="wa-connect__form" on:submit=submit>
            <p class="wa-connect__text">
                "Type the address you open in your browser. Nextcloud then asks if Writer Aid may use it. You do not give your password to Writer Aid."
            </p>
            <TextField
                label="Address of your Nextcloud"
                value=connecting.address
                kind=FieldKind::Exact
                autocomplete="off"
                autofocus=way.focuses()
                class=ADDRESS
                error=Signal::derive(move || connecting.refused.get())
                described_by=Signal::derive(move || connecting.attempt.error.get().map(|_why| ERROR.to_owned()))
            />
            <AttemptError attempt=connecting.attempt id=ERROR />
            <div class="wa-connect__actions">
                <Button submit=true attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Opening…" } else { "Open Nextcloud" }}
                </Button>
                {way.has_back().then(|| view! { <BackToList /> })}
            </div>
            <div class="wa-connect__other">
                <span>"No browser sign-in?"</span>
                <Button
                    variant=ButtonStyle::Text
                    on:click=move |_| connecting.use_password(true)
                    attr:disabled=move || busy.get()
                >
                    "Use an app password instead"
                </Button>
            </div>
        </form>
    }
}

/// What to do in the browser, while the app asks every few seconds whether it was done.
#[component]
fn Waiting() -> impl IntoView {
    let app = use_app();
    let connecting = use_connecting();
    let busy = connecting.attempt.busy;
    let now = keep_asking();
    focus::later(".wa-connect__wait".to_owned());
    let left = move || time_left(connecting.until.get(), now.get()).map(|left| format!(" {left}."));
    view! {
        <div class="wa-connect__form wa-connect__wait" tabindex="-1">
            <ol class="wa-steps">
                <li>"Sign in on the page that opened in your browser."</li>
                <li>"Press "<strong>"Grant access"</strong>"."</li>
                <li>"Come back here. The rest is automatic."</li>
            </ol>
            <p class="wa-connect__text">
                <span role="status">"Waiting for Nextcloud…"</span>
                {left}
            </p>
            <AttemptError attempt=connecting.attempt id=ERROR />
            <div class="wa-connect__actions">
                <Button variant=ButtonStyle::Text icon="ios_share" on:click=move |_| nextcloud::open_again(&connecting, app)>
                    "Open the page again"
                </Button>
                <Button
                    variant=ButtonStyle::Text
                    on:click=move |_| nextcloud::cancel(&connecting, app)
                    attr:disabled=move || busy.get()
                >
                    "Cancel"
                </Button>
            </div>
            <details class="wa-guide" prop:open=move || connecting.unopened.get()>
                <summary>"The browser did not open?"</summary>
                <p class="wa-connect__text">"Open this address in any browser:"</p>
                {move || connecting.page.get().map(|url| view! { <Address url=url /> })}
            </details>
        </div>
    }
}

/// Asks every few seconds while the step shows, and at once when the writer comes back to
/// the app. Answers the time of the last tick.
fn keep_asking() -> RwSignal<wa_domain::Timestamp> {
    let app = use_app();
    let connecting = use_connecting();
    let now = RwSignal::new(clock::now());
    let ask = move || {
        now.set(clock::now());
        nextcloud::ask(&connecting, app);
    };
    let timer = set_interval_with_handle(ask, ASK_EVERY).ok();
    let back = window_event_listener(ev::visibilitychange, move |_| ask());
    on_cleanup(move || {
        if let Some(timer) = timer {
            timer.clear();
        }
        back.remove();
    });
    now
}
