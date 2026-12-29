//! The Dropbox form of the list of places, around the sign-in of `dropbox.rs`.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, GetUntracked, IntoAny, IntoView, Show, component, view,
};

use super::choose::{BackToList, Entry};
use super::dropbox::DropboxLink;
use super::guide::{FindKey, Guide};
use crate::platform::focus;
use crate::state::use_linking;

/// What the sign-in is for, the sign-in itself, and help with an App key.
#[component]
pub fn DropboxForm(
    /// How the writer came here.
    way: Entry,
) -> impl IntoView {
    let linking = use_linking();
    if !linking.entering.get_untracked() {
        focus::later(".wa-dropbox input, .wa-dropbox [type=\"submit\"]".to_owned());
    }
    let words = move || form_words(way, linking.uses_own());
    let at_key = move || !linking.entering.get();
    view! {
        <Show when=at_key><p class="wa-connect__text">{words}</p></Show>
        <DropboxLink main=true />
        <Show when=at_key>
            <Show when=move || linking.uses_own()>
                {if way.has_back() { view! { <Guide /> }.into_any() } else { view! { <FindKey /> }.into_any() }}
            </Show>
            {way.has_back().then(|| view! { <BackToList /> })}
        </Show>
    }
}

/// What the form says first: how the place is used, or what to sign in with when joining.
pub const fn form_words(way: Entry, own: bool) -> &'static str {
    match (way, own) {
        (Entry::List, true) => {
            "Through your own Dropbox app, limited to one folder. Dropbox sees only encrypted files."
        },
        (Entry::List, false) => {
            "Writer Aid uses only its own folder in your Dropbox. Dropbox sees only encrypted files."
        },
        (Entry::Join | Entry::Again, true) => {
            "Use the same App key as on your other device. Your browser opens Dropbox, which shows a code to paste here."
        },
        (Entry::Join | Entry::Again, false) => {
            "Sign in to the same Dropbox account as your other device. Your browser opens Dropbox, which shows a code to paste here. Does your other device use its own Dropbox app? Choose Use my own Dropbox app."
        },
    }
}
