//! A join under way or cut short: progress, the way on, recover, stop.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoView,
    Memo, Set, Show, With, component, view,
};
use wa_api::{RemoteKind, SyncNow, SyncPhase, SyncProblem, SyncStatus};

use super::flow::{Flow, Step};
use super::link_again::LinkAgain;
use crate::components::{Button, ButtonStyle};
use crate::screens::settings::sync::attempt::AttemptError;
use crate::screens::settings::sync::disconnect::{DisconnectButton, Stopping};
use crate::screens::settings::sync::no_access::{NoAccessNotice, is_blocked};
use crate::screens::settings::sync::paused::{PausedNotice, is_paused};
use crate::screens::settings::sync::problem::problem_line;
use crate::state::attempt::{Attempt, connected, sentence};
use crate::state::connecting::nextcloud;
use crate::state::{use_app, use_connecting, use_linking};

/// The app's fixed reason when Dropbox has no access any more.
const NO_ACCESS: &str = "needs to be connected again";

/// What can finish the join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Waiting: files are arriving.
    Wait,
    /// Trying again.
    Retry,
    /// Signing in again: without access, trying again cannot work.
    Relink,
    /// Trying again once the sync location is back.
    Restore,
    /// Turning "All files access" on again.
    Access,
}

/// What can finish a join with this status.
pub fn way(status: &SyncStatus) -> Way {
    match &status.phase {
        SyncPhase::Syncing => Way::Wait,
        _ if is_blocked(status) => Way::Access,
        SyncPhase::Error(_) if is_paused(status) => Way::Restore,
        SyncPhase::Error(_) if status.problem == Some(SyncProblem::SignIn) => Way::Relink,
        SyncPhase::Error(why)
            if status.remote == RemoteKind::Dropbox && why.contains(NO_ACCESS) =>
        {
            Way::Relink
        },
        SyncPhase::Error(_) | SyncPhase::Offline | SyncPhase::Idle => Way::Retry,
    }
}

/// What stands between this device and the vault.
pub fn progress(phase: &SyncPhase) -> String {
    match phase {
        SyncPhase::Syncing => {
            "Bringing your encrypted files to this device. Keep the app open.".to_owned()
        },
        SyncPhase::Offline => {
            "The connection dropped. Try again once you are back online.".to_owned()
        },
        SyncPhase::Error(why) => sentence(why),
        SyncPhase::Idle => "Not everything has arrived yet. Try again.".to_owned(),
    }
}

/// The unfinished join. Files that already arrived are kept whatever the writer picks.
#[component]
pub fn FinishJoin(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let connecting = use_connecting();
    linking.resume(app);
    nextcloud::resume(&connecting, app);
    let attempt = Attempt::default();
    let path = Memo::new(move |_| app.sync.with(|s| s.as_ref().map_or(Way::Retry, way)));
    let relink = Memo::new(move |_| {
        path.get() == Way::Relink || linking.entering.get() || connecting.page.get().is_some()
    });
    let paused = Memo::new(move |_| path.get() == Way::Restore);
    let stopped = move || paused.get() || path.get() == Way::Access;
    let line = move || {
        app.sync.with(|s| {
            s.as_ref()
                .map(|s| problem_line(s).unwrap_or_else(|| progress(&s.phase)))
        })
    };
    let title = move || match path.get() {
        Way::Wait => "Joining your vault…",
        Way::Retry | Way::Relink | Way::Restore | Way::Access => "Finish joining",
    };
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-finish-title">
            <h2 class="wa-unlock__title" id="wa-finish-title" tabindex="-1">{title}</h2>
            <PausedNotice joining=true />
            <NoAccessNotice joining=true />
            <Show when=move || !stopped()>
                <p class="wa-unlock__text" role="status">
                    {line}
                    {move || (path.get() != Way::Wait).then_some(" Files that already arrived are kept.")}
                </p>
            </Show>
            <Show when=move || !relink.get() && path.get() != Way::Access>
                <div class="wa-unlock__actions"><Retry style=ButtonStyle::Filled path=path attempt=attempt /></div>
            </Show>
            <AttemptError attempt=attempt />
            <Show when=move || !stopped()><LinkAgain main=relink /></Show>
            <div class="wa-unlock__actions wa-unlock__actions--row">
                <Show when=move || relink.get() || path.get() == Way::Access><Retry style=ButtonStyle::Text path=path attempt=attempt /></Show>
                <Button variant=ButtonStyle::Text on:click=move |_| flow.step.set(Step::Recover)>
                    "Recover with 24 words"
                </Button>
                <DisconnectButton stopping=Stopping::Join />
            </div>
        </section>
    }
}

/// Another round of the sync that joins.
#[component]
fn Retry(style: ButtonStyle, path: Memo<Way>, attempt: Attempt) -> impl IntoView {
    let app = use_app();
    let busy = move || path.get() == Way::Wait || attempt.busy.get();
    let again = move |_| {
        attempt.run(app, &SyncNow, move |status| {
            if let Ok(status) = status {
                connected(app, status);
            }
        });
    };
    view! {
        <Button variant=style icon="sync" on:click=again attr:disabled=busy>
            {move || if busy() { "Joining…" } else { "Try again" }}
        </Button>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{Way, progress, way};

    fn failed(why: &str) -> SyncPhase {
        SyncPhase::Error(why.to_owned())
    }

    #[test]
    fn every_phase_says_what_to_do() {
        let lost = failed("Dropbox needs to be connected again");
        assert_eq!(
            progress(&lost),
            "Dropbox needs to be connected again.",
            "why"
        );
        assert!(progress(&SyncPhase::Offline).contains("Try again"), "retry");
        assert!(progress(&SyncPhase::Syncing).contains("Keep"), "wait");
    }

    #[test]
    fn the_main_action_is_the_one_that_can_work() {
        let with = |remote, phase, problem| {
            way(&SyncStatus {
                remote,
                phase,
                pending: 0,
                conflicts: 0,
                last_success: None,
                problem,
                other_versions: false,
                failed_files: Vec::new(),
                app_key: None,
            })
        };
        let on = |remote, phase| with(remote, phase, None);
        let dropbox = |phase| on(RemoteKind::Dropbox, phase);
        assert_eq!(dropbox(SyncPhase::Syncing), Way::Wait, "arriving");
        assert_eq!(dropbox(SyncPhase::Offline), Way::Retry, "offline");
        let lost = failed("Dropbox needs to be connected again");
        assert_eq!(dropbox(lost.clone()), Way::Relink, "no access");
        assert_eq!(on(RemoteKind::Folder, lost), Way::Retry, "no sign-in");
        let missing = Some(SyncProblem::LocationMissing);
        let gone = with(RemoteKind::Dropbox, failed("any wording"), missing);
        assert_eq!(gone, Way::Restore, "gone");
        let off = Some(SyncProblem::NoAccess);
        let shut = with(RemoteKind::Folder, failed("any"), off);
        assert_eq!(shut, Way::Access, "no access");
        assert_eq!(with(RemoteKind::Folder, SyncPhase::Idle, off), Way::Access);
        for remote in [RemoteKind::Nextcloud, RemoteKind::Koofr, RemoteKind::WebDav] {
            let refused = with(remote, failed("any"), Some(SyncProblem::SignIn));
            assert_eq!(refused, Way::Relink, "{remote:?}");
            let full = with(remote, failed("any"), Some(SyncProblem::Full));
            assert_eq!(full, Way::Retry, "{remote:?}");
        }
    }
}
