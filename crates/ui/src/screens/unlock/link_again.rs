//! Connecting to the same place again in an unfinished join, for a lost sign-in or a moved
//! folder.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, IntoAny, IntoView, Memo, Show, Signal, With, component, view,
};
use wa_api::{RemoteKind, SyncPhase, SyncStatus};

use crate::backend;
use crate::screens::settings::sync::again::{form, sign_in_waits};
use crate::screens::settings::sync::choose::Entry;
use crate::screens::settings::sync::dropbox::DropboxLink;
use crate::screens::settings::sync::folder_form::FolderForm;
use crate::screens::settings::sync::guide::FindKey;
use crate::screens::settings::sync::names;
use crate::screens::settings::sync::phone_folder_form::PhoneFolderForm;
use crate::state::{use_app, use_connecting, use_linking};

/// Whether a WebDAV form shows: from an error until a sync works. While joining, the app
/// password is only in memory, so any error can mean that it is gone.
fn offers(before: bool, status: Option<&SyncStatus>) -> bool {
    match status.map(|status| &status.phase) {
        Some(SyncPhase::Error(_)) => true,
        Some(SyncPhase::Idle) => false,
        Some(SyncPhase::Syncing | SyncPhase::Offline) | None => before,
    }
}

/// The form of the place being joined, if connecting to it again can help.
#[component]
pub fn LinkAgain(
    /// Whether it is the view's main action.
    #[prop(into)]
    main: Signal<bool>,
) -> impl IntoView {
    let app = use_app();
    let place = Memo::new(move |_| {
        app.sync
            .with(|s| s.as_ref().map_or(RemoteKind::None, |s| s.remote))
    });
    move || match place.get() {
        RemoteKind::Dropbox => view! { <DropboxAgain main=main /> }.into_any(),
        RemoteKind::Folder if backend::phone_folders() => view! {
            <h3 class="wa-unlock__subtitle">{names::connect_again(RemoteKind::Folder)}</h3>
            <PhoneFolderForm way=Entry::Again />
        }
        .into_any(),
        RemoteKind::Folder => view! {
            <h3 class="wa-unlock__subtitle">{names::connect_again(RemoteKind::Folder)}</h3>
            <FolderForm way=Entry::Again />
        }
        .into_any(),
        place @ (RemoteKind::Nextcloud | RemoteKind::Koofr | RemoteKind::WebDav) => {
            view! { <WebDavAgain place=place /> }.into_any()
        },
        RemoteKind::None => ().into_any(),
    }
}

/// Linking Dropbox again, with the same app.
#[component]
fn DropboxAgain(main: Signal<bool>) -> impl IntoView {
    let linking = use_linking();
    view! {
        <h3 class="wa-unlock__subtitle">"Link Dropbox again"</h3>
        <p class="wa-unlock__text">
            {move || if linking.uses_own() {
                "Needed if the app was closed during the join. Use the same App key."
            } else {
                "Needed if the app was closed during the join. Use the same Dropbox account."
            }}
        </p>
        <DropboxLink main=main />
        <Show when=move || !linking.entering.get() && linking.uses_own()><FindKey /></Show>
    }
}

/// The form of a WebDAV place.
#[component]
fn WebDavAgain(place: RemoteKind) -> impl IntoView {
    let app = use_app();
    let (linking, connecting) = (use_linking(), use_connecting());
    let failed = Memo::new(move |before: Option<&bool>| {
        let before = before.copied().unwrap_or(false);
        app.sync.with(|status| offers(before, status.as_ref()))
    });
    let needed = Memo::new(move |_| failed.get() || sign_in_waits(place, linking, connecting));
    move || {
        needed.get().then(|| {
            view! {
                <h3 class="wa-unlock__subtitle">{names::connect_again(place)}</h3>
                <p class="wa-unlock__text">
                    "Needed if the app was closed during the join, or if the app password was withdrawn. Use the same account as on your other device."
                </p>
                {form(place)}
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncStatus};

    use super::offers;

    #[test]
    fn the_form_stays_from_an_error_until_a_sync_works() {
        let status = |phase| SyncStatus {
            remote: RemoteKind::Koofr,
            phase,
            pending: 0,
            conflicts: 0,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        let error = status(SyncPhase::Error("any".to_owned()));
        assert!(offers(false, Some(&error)), "failed");
        assert!(offers(true, Some(&status(SyncPhase::Syncing))), "a try");
        assert!(!offers(false, Some(&status(SyncPhase::Offline))), "waits");
        assert!(!offers(true, Some(&status(SyncPhase::Idle))), "works");
    }
}
