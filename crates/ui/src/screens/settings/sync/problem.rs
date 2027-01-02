//! A refused sign-in and a full place, in plain words.

use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

use super::names;

/// What is wrong and what helps, for the problems the UI explains itself in one line; not
/// while a new try runs. A missing location has its own notice (`paused.rs`).
pub fn problem_line(status: &SyncStatus) -> Option<String> {
    let resting = matches!(status.phase, SyncPhase::Error(_) | SyncPhase::Idle);
    if !resting || status.remote == RemoteKind::None {
        return None;
    }
    let place = names::capital(names::in_words(status.remote));
    match status.problem? {
        SyncProblem::SignIn => Some(format!(
            "{place} did not accept the sign-in. Sync waits until you connect again."
        )),
        SyncProblem::Full => Some(format!(
            "{place} has no room for some files. They wait on this device, and the others sync. Make room there, then sync now."
        )),
        SyncProblem::NoAccess => Some("Sync is off: no access to the folder.".to_owned()),
        SyncProblem::LocationMissing => None,
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncPhase, SyncProblem, SyncStatus};

    use super::problem_line;

    #[test]
    fn it_names_the_place_and_never_repeats_the_error() {
        let mut status = SyncStatus {
            remote: RemoteKind::WebDav,
            phase: SyncPhase::Error("any wording".to_owned()),
            pending: 2,
            conflicts: 0,
            last_success: None,
            problem: Some(SyncProblem::Full),
            other_versions: false,
            failed_files: Vec::new(),
            app_key: None,
        };
        let full = problem_line(&status).unwrap();
        assert!(
            full.starts_with("Your WebDAV service has no room"),
            "{full}"
        );
        status.remote = RemoteKind::Koofr;
        status.problem = Some(SyncProblem::SignIn);
        let refused = problem_line(&status).unwrap();
        assert!(refused.starts_with("Koofr did not accept"), "{refused}");
        status.phase = SyncPhase::Syncing;
        assert_eq!(problem_line(&status), None, "a try is running");
        status.phase = SyncPhase::Idle;
        status.problem = Some(SyncProblem::NoAccess);
        assert!(problem_line(&status).unwrap().contains("no access"));
        status.problem = Some(SyncProblem::LocationMissing);
        assert_eq!(problem_line(&status), None, "has its own notice");
    }
}
