//! Sync: the status with Sync now, Move and Disconnect (and connecting again when the place
//! refuses the sign-in), or the list of places and the form of the chosen one.

pub mod again;
pub mod attempt;
pub mod choose;
pub mod disconnect;
pub mod dropbox;
pub mod dropbox_form;
pub mod folder_form;
pub mod guide;
pub mod moving;
pub mod names;
pub mod nextcloud_form;
pub mod no_access;
pub mod paused;
pub mod phone_folder_form;
pub mod problem;
pub mod webdav;

use core::fmt::Write as _;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, IntoAny, IntoView, Memo, RwSignal, Set, With,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{RemoteKind, SyncNow, SyncPhase, SyncStatus};

use self::again::Reconnect;
use self::choose::{Chooser, Entry};
use self::disconnect::DisconnectButton;
use self::moving::MoveButton;
use self::no_access::{NoAccessNotice, is_blocked, when_words};
use self::paused::{PausedNotice, is_paused};
use self::problem::problem_line;

use super::super::search::kit::count;
use super::row::Section;
use crate::components::{Button, ButtonStyle, SyncChip, last_synced};
use crate::state::attempt::sentence;
use crate::state::connecting::nextcloud;
use crate::state::{use_app, use_connecting, use_linking};

/// The sync section.
#[component]
pub fn SyncSection() -> impl IntoView {
    let app = use_app();
    let connecting = use_connecting();
    use_linking().resume(app);
    nextcloud::resume(&connecting, app);
    let place = Memo::new(move |_| {
        app.sync
            .with(|s| s.as_ref().map_or(RemoteKind::None, |s| s.remote))
    });
    let form = move || (place.get() == RemoteKind::None).then(|| connecting.choice.get())?;
    let heading = move || form().map_or("Sync", names::connect);
    view! {
        <Section id="sync" title=heading>
            {move || form().is_none().then(|| view! { <Status place=place.get() /> })}
            {move || match place.get() {
                RemoteKind::None => view! { <Chooser way=Entry::List /> }.into_any(),
                place @ (RemoteKind::Folder
                | RemoteKind::Dropbox
                | RemoteKind::Nextcloud
                | RemoteKind::Koofr
                | RemoteKind::WebDav) => view! {
                    <PausedNotice />
                    <NoAccessNotice />
                    <Reconnect place=place />
                    <Connected place=place />
                }.into_any(),
            }}
        </Section>
    }
}

/// The place and how sync is doing; or why to choose one.
#[component]
fn Status(place: RemoteKind) -> impl IntoView {
    let app = use_app();
    let left = use_connecting().moved_from;
    let syncs = place != RemoteKind::None;
    let title = move || match left.get() {
        Some(_) if !syncs => "Choose the new place",
        Some(_) | None => names::title(place),
    };
    let detail = move || app.sync.with(|s| describe(s.as_ref(), left.get()));
    view! {
        <div class="wa-setting">
            <div class="wa-setting__text">
                <span class="wa-setting__title">{title}</span>
                <span class="wa-setting__detail">{detail}</span>
            </div>
            {syncs.then(|| view! { <div class="wa-setting__control"><SyncChip /></div> })}
        </div>
    }
}

/// One line about the sync status; without a place, what to choose, or what to keep of the
/// place just `left`.
fn describe(status: Option<&SyncStatus>, left: Option<RemoteKind>) -> String {
    let Some(status) = status.filter(|status| status.remote != RemoteKind::None) else {
        return left.map_or_else(
            || "Your vault is on this device only. Choose where your other devices can find it. Only encrypted files go there.".to_owned(),
            |place| format!(
                "This device no longer syncs with {}. Keep everything there until every device has moved.",
                names::in_words(place)
            ),
        );
    };
    let when = last_synced(Some(status)).unwrap_or_else(|| "Not synced yet".to_owned());
    let mut line = when_words(status, when);
    if status.pending > 0 {
        let _written = write!(line, " · {} waiting", status.pending);
    }
    if let Some(problem) = problem_line(status) {
        let _written = write!(line, " · {problem}");
    } else if let SyncPhase::Error(why) = &status.phase
        && !is_paused(status)
        && !is_blocked(status)
    {
        let _written = write!(line, " · {}", sentence(why));
    }
    if !status.failed_files.is_empty() {
        let files = count(
            status.failed_files.len(),
            "file could not be synced",
            "files could not be synced",
        );
        let _written = write!(line, " · {files}");
    }
    if status.conflicts > 0 {
        let open = usize::try_from(status.conflicts).unwrap_or(usize::MAX);
        let _written = write!(
            line,
            " · {}",
            count(open, "conflict to settle", "conflicts to settle")
        );
    }
    line
}

/// Sync now, moving to another place, and Disconnect after a confirmation.
#[component]
fn Connected(place: RemoteKind) -> impl IntoView {
    let app = use_app();
    let busy = RwSignal::new(false);
    let sync_now = move |_| {
        busy.set(true);
        spawn_local(async move {
            match app.call(&SyncNow).await {
                Ok(status) => app.sync.set(Some(status)),
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
        });
    };
    view! {
        <div class="wa-setting wa-setting--actions">
            <Button variant=ButtonStyle::Tonal icon="sync" on:click=sync_now attr:disabled=move || busy.get()>
                "Sync now"
            </Button>
            <MoveButton place=place />
            <DisconnectButton />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::describe;

    #[test]
    fn a_failure_is_told_and_a_full_place_in_our_own_words() {
        let mut status = SyncStatus {
            remote: RemoteKind::Dropbox,
            phase: SyncPhase::Error("Dropbox needs to be connected again".to_owned()),
            pending: 0,
            conflicts: 0,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        let line = describe(Some(&status), None);
        assert!(line.contains("needs to be connected again."), "{line}");
        status.remote = RemoteKind::Nextcloud;
        status.problem = Some(SyncProblem::Full);
        let full = describe(Some(&status), None);
        assert!(full.contains("Nextcloud has no room"), "{full}");
        assert!(!full.contains("Dropbox"), "{full}");
    }

    #[test]
    fn without_access_nothing_reads_as_synced_now() {
        let status = SyncStatus {
            remote: RemoteKind::Folder,
            phase: SyncPhase::Error("any wording".to_owned()),
            pending: 1,
            conflicts: 0,
            last_success: None,
            problem: Some(SyncProblem::NoAccess),
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        let line = describe(Some(&status), None);
        assert!(line.starts_with("Not synced yet · 1 waiting"), "{line}");
        assert!(line.contains("Sync is off"), "{line}");
        assert!(!line.contains("any wording"), "{line}");
    }

    #[test]
    fn after_a_move_it_says_to_keep_the_old_place() {
        assert!(describe(None, None).contains("on this device only"));
        let line = describe(None, Some(RemoteKind::Koofr));
        assert!(line.contains("Koofr. Keep everything there"), "{line}");
    }
}
