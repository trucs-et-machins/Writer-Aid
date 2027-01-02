//! Where to sync: the list of places, or the form of the chosen one, in place. Shared by
//! Settings and joining (`screens/unlock/join.rs`).

use leptos::prelude::{
    AddAnyAttr, AnyView, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked,
    IntoAny, IntoView, Set, component, on_cleanup, view,
};
use wa_api::RemoteKind;

use super::super::row::Row;
use super::dropbox_form::DropboxForm;
use super::folder_form::FolderForm;
use super::nextcloud_form::NextcloudForm;
use super::phone_folder_form::PhoneFolderForm;
use super::webdav::WebDavForm;
use crate::backend;
use crate::components::{Button, ButtonStyle};
use crate::state::connecting::button_id;
use crate::state::{use_app, use_connecting, use_linking};

/// The places offered, in order.
pub const OFFERED: [RemoteKind; 5] = [
    RemoteKind::Nextcloud,
    RemoteKind::Koofr,
    RemoteKind::Dropbox,
    RemoteKind::Folder,
    RemoteKind::WebDav,
];

/// The name of `place` in the list, one line about it and its button; `phone` for the folder
/// of a phone.
pub const fn offer(place: RemoteKind, phone: bool) -> [&'static str; 3] {
    match place {
        RemoteKind::Nextcloud => [
            "Nextcloud",
            "Your own server, or one from a school, a club or a host.",
            "Connect",
        ],
        RemoteKind::Koofr => [
            "Koofr",
            "10 GB free, in Europe. No Dropbox needed.",
            "Connect",
        ],
        RemoteKind::Dropbox => [
            "Dropbox",
            "2 GB free. Writer Aid uses only its own folder.",
            "Connect",
        ],
        RemoteKind::Folder if phone => [
            "Folder on this phone",
            "A folder that Syncthing keeps in step. No account, no cloud.",
            "Use a folder…",
        ],
        RemoteKind::Folder => [
            "A folder",
            "Syncthing, a USB stick: any folder kept in step.",
            "Use a folder…",
        ],
        RemoteKind::WebDav => [
            "Other WebDAV",
            "For another service: its address, a user name and an app password.",
            "Connect",
        ],
        RemoteKind::None => ["", "", ""],
    }
}

/// How the writer came to a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// From the list in Settings, which Back returns to.
    List,
    /// From the list while joining, where the arrow beside the title goes back.
    Join,
    /// It showed by itself, because the place must be connected again.
    Again,
}

impl Entry {
    /// Whether the form has its own Back.
    pub const fn has_back(self) -> bool {
        matches!(self, Self::List)
    }

    /// Whether its first field takes the focus: only when the writer opened it.
    pub const fn focuses(self) -> bool {
        matches!(self, Self::List | Self::Join)
    }
}

/// The list, or the open form; a Dropbox code that waits opens its form. `joining`: on a device without a vault, where the arrow
/// beside the title goes back.
#[component]
pub fn Chooser(
    /// Where the list shows: [`Entry::List`] or [`Entry::Join`].
    way: Entry,
) -> impl IntoView {
    let connecting = use_connecting();
    let linking = use_linking();
    Effect::new(move |_| {
        if connecting.choice.get().is_none() && connecting.phone.went.get_untracked() {
            connecting.choice.set(Some(RemoteKind::Folder));
        }
    });
    Effect::new(move |_| {
        if connecting.choice.get().is_none() && linking.entering.get() {
            connecting.choice.set(Some(RemoteKind::Dropbox));
        }
    });
    on_cleanup(move || {
        connecting.choice.set(None);
        connecting.moved_from.set(None);
    });
    move || match connecting.choice.get() {
        None => list(),
        Some(place) => view! {
            <div class="wa-connect">{form(place, way)}</div>
        }
        .into_any(),
    }
}

/// One row for each place.
fn list() -> AnyView {
    let connecting = use_connecting();
    let phone = backend::phone_folders();
    OFFERED
        .into_iter()
        .map(|place| {
            let [title, detail, action] = offer(place, phone);
            view! {
                <Row title=title detail=detail>
                    <Button
                        variant=ButtonStyle::Outlined
                        on:click=move |_| connecting.open(place)
                        attr:id=button_id(place)
                        attr:aria-label=format!("{action} ({title})")
                    >
                        {action}
                    </Button>
                </Row>
            }
        })
        .collect_view()
        .into_any()
}

/// The form of `place`.
fn form(place: RemoteKind, way: Entry) -> AnyView {
    match place {
        RemoteKind::Nextcloud => view! { <NextcloudForm way=way /> }.into_any(),
        RemoteKind::Koofr | RemoteKind::WebDav => {
            view! { <WebDavForm service=place way=way /> }.into_any()
        },
        RemoteKind::Dropbox => view! { <DropboxForm way=way /> }.into_any(),
        RemoteKind::Folder if backend::phone_folders() => {
            view! { <PhoneFolderForm way=way /> }.into_any()
        },
        RemoteKind::Folder => view! { <FolderForm way=way /> }.into_any(),
        RemoteKind::None => ().into_any(),
    }
}

/// Back to the list.
#[component]
pub fn BackToList() -> impl IntoView {
    let app = use_app();
    let connecting = use_connecting();
    view! {
        <Button
            variant=ButtonStyle::Text
            on:click=move |_| connecting.leave(app)
            attr:disabled=move || connecting.attempt.busy.get()
        >
            "Back"
        </Button>
    }
}

/// Clears the app password when the form that holds it goes.
pub fn forget_on_leaving() {
    let connecting = use_connecting();
    on_cleanup(move || connecting.forget_password());
}

#[cfg(test)]
mod tests {
    use wa_api::RemoteKind;

    use super::{OFFERED, offer};

    #[test]
    fn every_place_has_words_and_a_phone_names_its_folder() {
        for place in OFFERED {
            for phone in [false, true] {
                let words = offer(place, phone);
                assert!(words.iter().all(|text| !text.is_empty()), "{place:?}");
                assert!(place == RemoteKind::Folder || words == offer(place, false));
            }
        }
        assert_eq!(offer(RemoteKind::Folder, true)[0], "Folder on this phone");
        assert_eq!(offer(RemoteKind::Folder, false)[0], "A folder");
    }
}
