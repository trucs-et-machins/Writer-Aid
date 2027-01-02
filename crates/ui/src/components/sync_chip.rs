//! The sync status chip: synced, syncing, waiting, offline, or a problem.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, GlobalAttributes, IntoView, Memo, With, component, view,
};
use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

use super::Icon;
use crate::clock;
use crate::state::use_app;

/// How the chip looks for one status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncLook {
    /// Class modifier: `synced`, `syncing`, `pending`, `offline`, `conflict` or `problem`.
    pub variant: &'static str,
    /// Icon name.
    pub icon: &'static str,
    /// The words on the chip.
    pub label: String,
}

impl SyncLook {
    /// The look for a status; `None` means sync is not set up.
    pub fn of(status: Option<&SyncStatus>) -> Self {
        let look = |variant, icon, label: &str| Self {
            variant,
            icon,
            label: label.to_owned(),
        };
        let Some(status) = status.filter(|status| status.remote != RemoteKind::None) else {
            return look("offline", "cloud_off", "Not syncing");
        };
        let resting = matches!(status.phase, SyncPhase::Error(_) | SyncPhase::Idle);
        match status.problem {
            Some(SyncProblem::SignIn) if resting => {
                return look("problem", "sync_problem", "Connect again");
            },
            Some(SyncProblem::Full) if resting => {
                return look("problem", "sync_problem", "No room left");
            },
            Some(SyncProblem::NoAccess) if resting => {
                return look("problem", "sync_problem", "Sync off: no access");
            },
            Some(
                SyncProblem::SignIn
                | SyncProblem::Full
                | SyncProblem::NoAccess
                | SyncProblem::LocationMissing,
            )
            | None => {},
        }
        let unsynced = status.failed_files.len();
        match (&status.phase, status.conflicts, status.pending) {
            (SyncPhase::Error(_), _, _) => look("problem", "sync_problem", "Sync problem"),
            (SyncPhase::Idle, _, _) if unsynced > 0 => {
                look("problem", "sync_problem", &unsynced_label(unsynced))
            },
            (_, 1, _) => look("conflict", "sync_problem", "1 conflict"),
            (_, conflicts @ 2.., _) => look(
                "conflict",
                "sync_problem",
                &format!("{conflicts} conflicts"),
            ),
            (SyncPhase::Syncing, _, _) => look("syncing", "sync", "Syncing"),
            (SyncPhase::Offline, _, _) => look("offline", "cloud_off", "Offline"),
            (SyncPhase::Idle, _, 0) => look("synced", "cloud_done", "Synced"),
            (SyncPhase::Idle, _, 1) => look("pending", "sync", "1 change waiting"),
            (SyncPhase::Idle, _, pending) => {
                look("pending", "sync", &format!("{pending} changes waiting"))
            },
        }
    }
}

/// The chip's words for files a round could not sync: "1 file not synced".
fn unsynced_label(files: usize) -> String {
    match files {
        1 => "1 file not synced".to_owned(),
        more => format!("{more} files not synced"),
    }
}

/// When the last sync finished, as a phrase: "Synced 2 minutes ago".
pub fn last_synced(status: Option<&SyncStatus>) -> Option<String> {
    let then = status?.last_success?;
    Some(format!("Synced {}", clock::ago(clock::now(), then)))
}

/// The tooltip of a sync button: when the last sync finished, or what waits, if anything does.
pub fn sync_tip(status: Option<&SyncStatus>) -> String {
    let look = SyncLook::of(status);
    let unsettled = status.is_some_and(|status| !status.failed_files.is_empty());
    if matches!(look.variant, "pending" | "conflict") || unsettled {
        return look.label;
    }
    last_synced(status).unwrap_or(look.label)
}

/// The chip, linking to the sync screen. `compact` shows only the icon (for the rail).
#[component]
pub fn SyncChip(
    /// Icon only, with the words for screen readers and as a tooltip.
    #[prop(optional)]
    compact: bool,
) -> impl IntoView {
    let app = use_app();
    let look = Memo::new(move |_| app.sync.with(|status| SyncLook::of(status.as_ref())));
    let tip = move || app.sync.with(|status| sync_tip(status.as_ref()));
    let class = move || {
        let size = if compact { " wa-sync--compact" } else { "" };
        format!("wa-sync wa-sync--{}{size}", look.get().variant)
    };
    view! {
        <a class=class href="/sync" title=tip>
            <Icon name=move || look.get().icon />
            <span class="wa-sync__label">{move || look.get().label}</span>
        </a>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::{SyncLook, sync_tip};

    fn status(phase: SyncPhase, pending: u32, conflicts: u32) -> SyncStatus {
        SyncStatus {
            remote: RemoteKind::Dropbox,
            phase,
            pending,
            conflicts,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        }
    }

    #[test]
    fn a_waiting_image_is_never_shown_as_synced() {
        let mut waiting = status(SyncPhase::Idle, 1, 0);
        waiting.failed_files = vec!["blobs/0123456789abcdefghjkmnpqrs.wa".to_owned()];
        waiting.last_success = Some(wa_domain::Timestamp::from_millis(1));
        let look = SyncLook::of(Some(&waiting));
        assert_eq!((look.variant, look.icon), ("problem", "sync_problem"));
        assert_eq!(look.label, "1 file not synced");
        assert_eq!(sync_tip(Some(&waiting)), "1 file not synced", "the tooltip");
    }

    #[test]
    fn a_file_not_synced_or_a_conflict_is_never_shown_as_synced() {
        let mut unsynced = status(SyncPhase::Idle, 0, 0);
        unsynced.failed_files = vec!["pages/0000000000000000000000000z.wa".to_owned()];
        unsynced.last_success = Some(wa_domain::Timestamp::from_millis(1));
        let look = SyncLook::of(Some(&unsynced));
        assert_eq!(
            (look.variant, &*look.label),
            ("problem", "1 file not synced")
        );
        assert_eq!(
            sync_tip(Some(&unsynced)),
            "1 file not synced",
            "the tooltip"
        );
        let settle = status(SyncPhase::Idle, 0, 1);
        let settling = SyncLook::of(Some(&settle));
        assert_eq!(
            (settling.variant, &*settling.label),
            ("conflict", "1 conflict")
        );
    }

    #[test]
    fn problems_with_a_way_out_say_which() {
        let mut full = status(SyncPhase::Error("any wording".to_owned()), 2, 0);
        full.remote = RemoteKind::Koofr;
        full.problem = Some(SyncProblem::Full);
        let look = SyncLook::of(Some(&full));
        assert_eq!((look.variant, &*look.label), ("problem", "No room left"));
        full.problem = Some(SyncProblem::NoAccess);
        let off = SyncLook::of(Some(&full));
        assert_eq!(
            (off.variant, &*off.label),
            ("problem", "Sync off: no access")
        );
        full.phase = SyncPhase::Idle;
        assert_eq!(
            SyncLook::of(Some(&full)).label,
            "Sync off: no access",
            "never synced"
        );
        full.phase = SyncPhase::Error("any wording".to_owned());
        full.problem = Some(SyncProblem::SignIn);
        assert_eq!(SyncLook::of(Some(&full)).label, "Connect again");
        full.phase = SyncPhase::Syncing;
        assert_eq!(SyncLook::of(Some(&full)).label, "Syncing", "a new try");
    }

    #[test]
    fn looks_follow_the_status() {
        let label = |status: &SyncStatus| SyncLook::of(Some(status)).label;
        assert_eq!(SyncLook::of(None).label, "Not syncing", "no remote");
        assert_eq!(label(&status(SyncPhase::Idle, 0, 0)), "Synced", "idle");
        assert_eq!(
            label(&status(SyncPhase::Idle, 3, 0)),
            "3 changes waiting",
            "pending"
        );
        assert_eq!(
            label(&status(SyncPhase::Syncing, 3, 0)),
            "Syncing",
            "running"
        );
        assert_eq!(
            label(&status(SyncPhase::Offline, 0, 0)),
            "Offline",
            "offline"
        );
        assert_eq!(
            label(&status(SyncPhase::Idle, 0, 2)),
            "2 conflicts",
            "conflicts first"
        );
        let failed = status(SyncPhase::Error("timeout".to_owned()), 0, 1);
        assert_eq!(SyncLook::of(Some(&failed)).variant, "problem", "error");
    }
}
