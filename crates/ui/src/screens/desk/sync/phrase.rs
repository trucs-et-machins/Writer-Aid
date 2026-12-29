//! The words of the sync status: what sync is doing, what waits, what did not sync, and what
//! the writer has to settle. Plain and calm.

use wa_api::{SyncPhase, SyncStatus};

use super::super::super::search::kit::count;
use super::super::super::settings::sync::paused::is_paused;
use super::super::super::settings::sync::problem::problem_line;
use crate::state::attempt::sentence;

/// What sync is doing, in calm sentences: the phase, what waits, what did not sync, and
/// what the writer has to settle below.
pub fn phase_line(status: &SyncStatus) -> String {
    let main = main_line(status);
    let line = [main, settle_line(status)]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if line.is_empty() {
        "Up to date.".to_owned()
    } else {
        line
    }
}

/// The phase in words; a problem sync can name comes first, whatever the phase.
fn main_line(status: &SyncStatus) -> String {
    if let Some(line) = problem_line(status) {
        return format!("{line} Your words are safe on this device.");
    }
    match &status.phase {
        SyncPhase::Idle => idle_line(status),
        SyncPhase::Syncing => "Syncing now…".to_owned(),
        SyncPhase::Offline => "Offline. Changes wait safely on this device.".to_owned(),
        SyncPhase::Error(_) if is_paused(status) => "Paused.".to_owned(),
        SyncPhase::Error(why) => format!(
            "The last sync did not finish. {} Your words are safe on this device.",
            sentence(why)
        ),
    }
}

/// What an idle sync says about files it could not sync and changes waiting; empty if neither.
fn idle_line(status: &SyncStatus) -> String {
    let mut parts = Vec::new();
    if !status.failed_files.is_empty() {
        let files = count(status.failed_files.len(), "file", "files");
        parts.push(format!("{files} could not be synced."));
    }
    if status.pending > 0 {
        let waiting = usize::try_from(status.pending).unwrap_or(usize::MAX);
        parts.push(format!(
            "{} waiting to go up.",
            count(waiting, "change", "changes")
        ));
    }
    parts.join(" ")
}

/// The conflicts to settle, listed below the status; empty if there are none.
fn settle_line(status: &SyncStatus) -> String {
    match status.conflicts {
        0 => String::new(),
        conflicts => {
            let open = usize::try_from(conflicts).unwrap_or(usize::MAX);
            format!(
                "{} to settle, listed below.",
                count(open, "conflict", "conflicts")
            )
        },
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::phase_line;

    fn status(phase: SyncPhase, pending: u32) -> SyncStatus {
        SyncStatus {
            remote: RemoteKind::Dropbox,
            phase,
            pending,
            conflicts: 0,
            last_success: None,
            problem: None,
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        }
    }

    #[test]
    fn phases_read_calmly() {
        let idle = phase_line(&status(SyncPhase::Idle, 0));
        assert_eq!(idle, "Up to date.", "idle");
        let pending = phase_line(&status(SyncPhase::Idle, 2));
        assert_eq!(pending, "2 changes waiting to go up.", "pending");
        let mut full = status(SyncPhase::Error("any wording".to_owned()), 2);
        full.problem = Some(SyncProblem::Full);
        let full = phase_line(&full);
        assert!(full.contains("no room") && full.contains("safe"), "{full}");
        assert!(!full.contains("wording"), "its own words: {full}");
        let failed = phase_line(&status(SyncPhase::Error("the disk is full".to_owned()), 0));
        assert!(
            failed.contains("safe") && failed.contains("The disk is full."),
            "the reason: {failed}"
        );
    }

    #[test]
    fn a_full_place_is_said_even_between_rounds() {
        let mut full = status(SyncPhase::Idle, 0);
        full.problem = Some(SyncProblem::Full);
        let line = phase_line(&full);
        assert!(line.contains("no room"), "{line}");
    }

    #[test]
    fn what_waits_failed_and_to_settle_are_all_said() {
        let mut all = status(SyncPhase::Idle, 2);
        all.conflicts = 2;
        all.failed_files = vec!["pages/0000000000000000000000000z.wa".to_owned()];
        assert_eq!(
            phase_line(&all),
            "1 file could not be synced. 2 changes waiting to go up. 2 conflicts to settle, listed below.",
        );
        let mut settle = status(SyncPhase::Idle, 0);
        settle.conflicts = 1;
        assert_eq!(phase_line(&settle), "1 conflict to settle, listed below.");
    }
}
