//! Android took "All files access" away, so sync cannot use the folder: a calm notice with
//! the way back. Nothing is changed anywhere.

use leptos::ev;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, GlobalAttributes, IntoView, Memo,
    Set, With, component, document, on_cleanup, view, window_event_listener,
};
use leptos::task::spawn_local;
use wa_api::{
    AskStorageAccess, GetStorageAccess, RemoteKind, StorageAccess, SyncNow, SyncProblem, SyncStatus,
};
use web_sys::VisibilityState;

use super::attempt::AttemptError;
use crate::components::{Button, ButtonStyle, Icon};
use crate::state::attempt::{Attempt, connected};
use crate::state::{AppState, Connecting, use_app, use_connecting};

/// Whether sync stopped for lack of access to the folder.
pub fn is_blocked(status: &SyncStatus) -> bool {
    status.remote != RemoteKind::None && status.problem == Some(SyncProblem::NoAccess)
}

/// "Synced …" as said for `status`: without access nothing is synced now, only last.
pub fn when_words(status: &SyncStatus, when: String) -> String {
    if is_blocked(status) {
        return when.replacen("Synced", "Last synced", 1);
    }
    when
}

/// The title and the explanation.
pub const fn words(joining: bool) -> (&'static str, &'static str) {
    if joining {
        (
            "Joining is paused: no access",
            "Android no longer lets Writer Aid use the sync folder, because All files access is off. Nothing was changed, here or there. Files that already arrived are kept.",
        )
    } else {
        (
            "Sync is off: no access to the folder",
            "Android no longer lets Writer Aid use the sync folder, because All files access is off. Nothing was changed, here or there. You can keep writing: your words are on this phone and wait.",
        )
    }
}

/// The notice; nothing while there is access.
#[component]
pub fn NoAccessNotice(
    /// The vault has not arrived here yet.
    #[prop(optional)]
    joining: bool,
) -> impl IntoView {
    let app = use_app();
    let blocked = Memo::new(move |_| app.sync.with(|s| s.as_ref().is_some_and(is_blocked)));
    view! {
        <div role="status">
            {move || blocked.get().then(|| view! { <Notice joining=joining /> })}
        </div>
    }
}

/// The words and the button, watching for the writer's return.
#[component]
fn Notice(joining: bool) -> impl IntoView {
    let (title, body) = words(joining);
    let app = use_app();
    let connecting = use_connecting();
    let (attempt, asking) = (Attempt::default(), Attempt::default());
    watch_return(app, connecting, asking);
    let open = move |_| {
        connecting.phone.resync.set(true);
        attempt.run(app, &AskStorageAccess, |_reply| {});
    };
    view! {
        <div class="wa-paused">
            <p class="wa-paused__title"><Icon name="sync_problem" />{title}</p>
            <p>{body}</p>
            <p>"Turn on “Allow access to manage all files”, then come back."</p>
            <AttemptError attempt=attempt />
            <div class="wa-connect__actions">
                <Button variant=ButtonStyle::Filled icon="folder" on:click=open attr:disabled=move || attempt.busy.get()>
                    "Open Android settings"
                </Button>
            </div>
        </div>
    }
}

/// Syncs again by itself once the writer is back with access on, also after a lock.
fn watch_return(app: AppState, connecting: Connecting, attempt: Attempt) {
    if connecting.phone.resync.get_untracked() {
        sync_if_allowed(app, connecting, attempt);
    }
    let back = window_event_listener(ev::visibilitychange, move |_| {
        if document().visibility_state() == VisibilityState::Visible {
            sync_if_allowed(app, connecting, attempt);
        }
    });
    on_cleanup(move || back.remove());
}

/// Asks about access and, if it is on, syncs now.
fn sync_if_allowed(app: AppState, connecting: Connecting, attempt: Attempt) {
    attempt.run(app, &GetStorageAccess, move |reply| {
        if reply == Ok(StorageAccess::On) {
            connecting.phone.resync.set(false);
            let sent = app.call(&SyncNow);
            spawn_local(async move {
                if let Ok(status) = sent.await {
                    connected_quietly(app, status);
                }
            });
        }
    });
}

/// Shows the new status; while joining, also asks where the session stands.
fn connected_quietly(app: AppState, status: SyncStatus) {
    if app.unlocked() {
        app.sync.set(Some(status));
    } else {
        connected(app, status);
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{is_blocked, when_words, words};

    #[test]
    fn only_lost_access_blocks() {
        let mut status = SyncStatus {
            remote: RemoteKind::Folder,
            phase: SyncPhase::Error("any wording".to_owned()),
            pending: 0,
            conflicts: 0,
            last_success: None,
            problem: Some(SyncProblem::NoAccess),
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        assert!(is_blocked(&status));
        let when = || "Synced 2 minutes ago".to_owned();
        assert_eq!(when_words(&status, when()), "Last synced 2 minutes ago");
        status.problem = Some(SyncProblem::LocationMissing);
        assert!(!is_blocked(&status));
        assert_eq!(when_words(&status, when()), when(), "as it was");
    }

    #[test]
    fn it_says_nothing_changed() {
        for joining in [true, false] {
            let (_, body) = words(joining);
            assert!(body.contains("Nothing was changed"), "{joining}");
        }
        assert!(words(false).1.contains("keep writing"));
        assert!(!words(true).1.contains("writing"), "no vault here yet");
    }
}
