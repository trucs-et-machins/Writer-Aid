//! Joining the vault of another device: choosing the place it syncs with, as in Settings.
//! Once connected, [`super::finish`] takes over until the vault has arrived.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, Effect, ElementChild, Get, IntoView, Set, Show, component, view,
};

use wa_api::RemoteKind;

use super::flow::Flow;
use super::title::StepTitle;
use crate::backend;
use crate::screens::settings::sync::choose::{Chooser, Entry};
use crate::screens::settings::sync::names;
use crate::state::connecting::nextcloud;
use crate::state::{use_app, use_connecting, use_linking};

/// The list of places, or the form of the chosen one; the arrow goes back to the list first.
#[component]
pub fn Join(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let connecting = use_connecting();
    if backend::preview().as_deref() == Some("empty") {
        Effect::new(move |_| {
            connecting.choice.set(Some(RemoteKind::Dropbox));
            linking.code.set("preview".to_owned());
            linking.finish(app);
        });
    } else {
        linking.resume(app);
    }
    nextcloud::resume(&connecting, app);
    let choosing = move || connecting.choice.get().is_none();
    let title = move || {
        connecting
            .choice
            .get()
            .map_or("Join my existing vault", names::connect)
    };
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-join-title">
            <StepTitle flow=flow id="wa-join-title" title=title />
            <Show when=choosing>
                <p class="wa-unlock__text">
                    "Your other device must say Synced first. Then choose the same place here, with the same account."
                </p>
            </Show>
            <div class:wa-settings__card=choosing>
                <Chooser way=Entry::Join />
            </div>
        </section>
    }
}
