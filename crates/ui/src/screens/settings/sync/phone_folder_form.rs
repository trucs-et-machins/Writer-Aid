//! A folder on the phone (Android): the access it needs, then a browser of the phone's
//! folders. Shown in place of `FolderForm`, in Settings and while joining.

pub mod ask;
pub mod browse;
pub mod form;
pub mod new_folder;
pub mod words;

use leptos::ev;
use leptos::html;
use leptos::prelude::{
    ClassAttribute, Effect, ElementChild, Get, GlobalAttributes, IntoAny, IntoView, Memo, NodeRef,
    NodeRefAttribute, component, document, on_cleanup, request_animation_frame, view,
    window_event_listener,
};
use web_sys::VisibilityState;

use self::ask::{Ask, Checking, TooOld};
use self::browse::Browse;
use self::form::Form;
use self::words::{Step, step};
use super::choose::Entry;
use crate::platform::focus;

/// The step the phone is at: asking, explaining the permission, too old, or browsing.
#[component]
pub fn PhoneFolderForm(
    /// How the writer came here.
    way: Entry,
) -> impl IntoView {
    let form = Form::open();
    form.start();
    let back = window_event_listener(ev::visibilitychange, move |_| {
        if document().visibility_state() == VisibilityState::Visible {
            form.returned_to_app();
        }
    });
    on_cleanup(move || back.remove());
    let now = Memo::new(move |_| step(form.access.get(), form.returned.get()));
    let focuses = way.focuses() || form.went();
    view! {
        <div class="wa-connect__form wa-phone-folder">
            {move || match now.get() {
                Step::Asking => view! { <Checking form=form /> }.into_any(),
                Step::Ask(_) => view! { <Ask form=form way=way focuses=focuses /> }.into_any(),
                Step::TooOld => view! { <TooOld way=way focuses=focuses /> }.into_any(),
                Step::Browse => view! { <Browse form=form way=way focuses=focuses /> }.into_any(),
            }}
        </div>
    }
}

/// The heading of a step, which takes the focus when it appears if `focuses`.
pub fn heading(text: &'static str, focuses: bool) -> impl IntoView {
    let node = NodeRef::<html::H3>::new();
    Effect::new(move |_| {
        if focuses && let Some(heading) = node.get() {
            request_animation_frame(move || focus::go_top(&heading));
        }
    });
    view! { <h3 class="wa-phone-folder__heading" tabindex="-1" node_ref=node>{text}</h3> }
}
