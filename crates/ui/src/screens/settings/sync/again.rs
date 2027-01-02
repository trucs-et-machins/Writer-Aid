//! Connecting the same place again after it refused the sign-in: for each service its own
//! form (shared with `screens/unlock/finish.rs`).

use leptos::prelude::{
    AnyView, ClassAttribute, ElementChild, Get, IntoAny, IntoView, Memo, With, component, view,
};
use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

use super::super::row::Row;
use super::choose::Entry;
use super::dropbox::DropboxLink;
use super::names;
use super::nextcloud_form::NextcloudForm;
use super::paused::is_paused;
use super::webdav::WebDavForm;
use crate::state::{Connecting, Linking, use_app, use_connecting, use_linking};

/// Whether the place may need a new sign-in: it refused the last one, or Dropbox failed.
///
/// (Dropbox also has no access before the first unlock.) Never while sync is paused or the
/// place is full: connecting again is no way out of that.
pub const fn needs_sign_in(status: &SyncStatus) -> bool {
    match (status.remote, status.problem) {
        (RemoteKind::None | RemoteKind::Folder, _)
        | (_, Some(SyncProblem::LocationMissing | SyncProblem::Full | SyncProblem::NoAccess))
        | (RemoteKind::Nextcloud | RemoteKind::Koofr | RemoteKind::WebDav, None) => false,
        (
            RemoteKind::Dropbox | RemoteKind::Nextcloud | RemoteKind::Koofr | RemoteKind::WebDav,
            Some(SyncProblem::SignIn),
        ) => true,
        (RemoteKind::Dropbox, None) => matches!(status.phase, SyncPhase::Error(_)),
    }
}

/// Whether the form shows now: from a refused sign-in until a sync works, so a retry never
/// takes away what the writer types.
pub fn stays(before: bool, status: Option<&SyncStatus>) -> bool {
    match status {
        Some(status) if needs_sign_in(status) => true,
        Some(status) if status.phase == SyncPhase::Idle || is_paused(status) => false,
        Some(_) | None => before,
    }
}

/// Whether a browser sign-in to `place` still waits (tracked).
pub fn sign_in_waits(place: RemoteKind, linking: Linking, connecting: Connecting) -> bool {
    match place {
        RemoteKind::Dropbox => linking.is_waiting(),
        RemoteKind::Nextcloud => connecting.page.get().is_some(),
        RemoteKind::Koofr | RemoteKind::WebDav | RemoteKind::Folder | RemoteKind::None => false,
    }
}

/// Said above the form.
pub const fn why(place: RemoteKind) -> &'static str {
    match place {
        RemoteKind::Dropbox => {
            "Sync cannot use Dropbox now. If Sync now keeps failing, link it again with the same Dropbox account as your other devices. Your pages stay here."
        },
        RemoteKind::Nextcloud | RemoteKind::Koofr | RemoteKind::WebDav => {
            "Use the same account as your other devices. Your pages stay here."
        },
        RemoteKind::Folder | RemoteKind::None => "",
    }
}

/// The form that connects `place` again. It never takes the focus by itself.
pub fn form(place: RemoteKind) -> AnyView {
    match place {
        RemoteKind::Dropbox => view! { <DropboxLink /> }.into_any(),
        RemoteKind::Nextcloud => view! { <NextcloudForm way=Entry::Again /> }.into_any(),
        RemoteKind::Koofr | RemoteKind::WebDav => {
            view! { <WebDavForm service=place way=Entry::Again /> }.into_any()
        },
        RemoteKind::Folder | RemoteKind::None => ().into_any(),
    }
}

/// "Connect … again", while it is needed or a sign-in waits.
#[component]
pub fn Reconnect(
    /// The place this device syncs with.
    place: RemoteKind,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let connecting = use_connecting();
    let failed = Memo::new(move |before: Option<&bool>| {
        let before = before.copied().unwrap_or(false);
        app.sync.with(|status| stays(before, status.as_ref()))
    });
    let needed = Memo::new(move |_| failed.get() || sign_in_waits(place, linking, connecting));
    move || {
        needed.get().then(|| {
            view! {
                <Row title=names::connect_again(place) detail=why(place) stack=true>
                    <div class="wa-connect">{form(place)}</div>
                </Row>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{needs_sign_in, stays, why};

    const SERVICES: [RemoteKind; 3] =
        [RemoteKind::Nextcloud, RemoteKind::Koofr, RemoteKind::WebDav];

    fn failed(remote: RemoteKind, problem: Option<SyncProblem>) -> SyncStatus {
        SyncStatus {
            remote,
            phase: SyncPhase::Error("any wording".to_owned()),
            pending: 0,
            conflicts: 0,
            last_success: None,
            problem,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        }
    }

    #[test]
    fn a_failed_dropbox_can_be_linked_again() {
        let mut status = failed(RemoteKind::Dropbox, None);
        assert!(needs_sign_in(&status), "Dropbox failed");
        status.problem = Some(SyncProblem::LocationMissing);
        assert!(!needs_sign_in(&status), "linking again would not help");
        status.problem = Some(SyncProblem::Full);
        assert!(!needs_sign_in(&status), "nor when it is full");
        status.problem = None;
        status.phase = SyncPhase::Offline;
        assert!(!needs_sign_in(&status), "offline passes by itself");
        let folder = failed(RemoteKind::Folder, None);
        assert!(!needs_sign_in(&folder), "a folder has no sign-in");
    }

    #[test]
    fn a_service_asks_again_only_when_it_refused_the_sign_in() {
        for remote in SERVICES {
            let refused = failed(remote, Some(SyncProblem::SignIn));
            assert!(needs_sign_in(&refused), "{remote:?}");
            assert!(!needs_sign_in(&failed(remote, None)), "{remote:?}");
            assert!(!why(remote).contains("Dropbox"), "{remote:?}");
        }
    }

    #[test]
    fn the_form_stays_until_a_sync_works() {
        let mut status = failed(RemoteKind::Koofr, Some(SyncProblem::SignIn));
        assert!(stays(false, Some(&status)), "refused");
        status.problem = None;
        status.phase = SyncPhase::Syncing;
        assert!(stays(true, Some(&status)), "a try is running");
        assert!(!stays(false, Some(&status)), "never needed");
        status.phase = SyncPhase::Idle;
        assert!(!stays(true, Some(&status)), "it works");
    }
}
