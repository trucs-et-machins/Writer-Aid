//! What Back does on each step; the on-screen Back and the system Back share it.

use wa_api::{RemoteKind, SessionState};

use super::flow::Step;

/// What surrounds the step when Back is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    /// Where the session stands.
    pub state: Option<SessionState>,
    /// The place this device syncs with, or is joining.
    pub remote: RemoteKind,
    /// A create, recover or connect call is running.
    pub busy: bool,
    /// What is open.
    pub open: Open,
}

/// What a place's form shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// No form: the list of places, or none.
    Nothing,
    /// The form of a place, or a browser sign-in that waits.
    Form,
    /// The code of a Dropbox sign-in.
    Code,
}

/// What Back does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// Shows this step.
    To(Step),
    /// From the Dropbox code to the App key; the sign-in keeps waiting.
    ToKey,
    /// From the open form to the list of places; a browser sign-in is dropped first.
    LeaveForm,
    /// Stays: a call is running, or the screen is about to change.
    Stay,
    /// Stays until the words are kept.
    KeepWords,
    /// Stays: the join is not finished.
    StillJoining,
    /// Leaves the app.
    Exit,
}

/// What Back does on `step`. Only the welcome and the locked vault leave the app.
pub const fn back(step: Step, around: Around) -> Back {
    if around.busy {
        return Back::Stay;
    }
    match step {
        Step::Words => Back::KeepWords,
        Step::Create | Step::Recover | Step::Capture => Back::To(Step::Start),
        Step::Start | Step::Join => match around.state {
            Some(SessionState::Locked) => Back::Exit,
            Some(SessionState::Unlocked) | None => Back::Stay,
            Some(SessionState::NoVault) => from_no_vault(step, around),
        },
    }
}

const fn from_no_vault(step: Step, around: Around) -> Back {
    match (around.remote, step) {
        (RemoteKind::Dropbox, _) | (RemoteKind::None, Step::Join)
            if matches!(around.open, Open::Code) =>
        {
            Back::ToKey
        },
        (RemoteKind::Nextcloud, _) | (RemoteKind::None, Step::Join)
            if matches!(around.open, Open::Form) =>
        {
            Back::LeaveForm
        },
        (RemoteKind::None, Step::Join) => Back::To(Step::Start),
        (RemoteKind::None, _) => Back::Exit,
        (
            RemoteKind::Dropbox
            | RemoteKind::Folder
            | RemoteKind::Nextcloud
            | RemoteKind::Koofr
            | RemoteKind::WebDav,
            _,
        ) => Back::StillJoining,
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SessionState};

    use super::super::flow::Step;
    use super::{Around, Back, Open, back};

    const EVERY: [Step; 6] = [
        Step::Start,
        Step::Create,
        Step::Words,
        Step::Join,
        Step::Recover,
        Step::Capture,
    ];
    const NEW: Around = Around {
        state: Some(SessionState::NoVault),
        remote: RemoteKind::None,
        busy: false,
        open: Open::Nothing,
    };

    #[test]
    fn a_new_vault_stays_until_its_words_are_kept() {
        assert!(!Step::Create.may_leave(), "create may still be running");
        assert!(!Step::Words.may_leave(), "the words are on screen");
        for step in [Step::Start, Step::Join, Step::Recover] {
            assert!(step.may_leave(), "{step:?}");
        }
        for state in [SessionState::Unlocked, SessionState::Locked] {
            let around = Around {
                state: Some(state),
                ..NEW
            };
            assert_eq!(back(Step::Words, around), Back::KeepWords, "{state:?}");
        }
    }

    #[test]
    fn a_running_call_is_never_interrupted() {
        let around = Around { busy: true, ..NEW };
        for step in EVERY {
            assert_eq!(back(step, around), Back::Stay, "{step:?}");
        }
    }

    #[test]
    fn each_step_goes_to_the_one_before() {
        for step in [Step::Create, Step::Join, Step::Recover, Step::Capture] {
            assert_eq!(back(step, NEW), Back::To(Step::Start), "{step:?}");
        }
        let code = Around {
            open: Open::Code,
            ..NEW
        };
        assert_eq!(back(Step::Join, code), Back::ToKey, "code, then key");
        let form = Around {
            open: Open::Form,
            ..NEW
        };
        assert_eq!(back(Step::Join, form), Back::LeaveForm, "form, then list");
        assert_eq!(back(Step::Start, form), Back::Exit, "not on the welcome");
        assert_eq!(back(Step::Start, code), Back::Exit, "the welcome has none");
    }

    #[test]
    fn only_the_welcome_and_the_locked_vault_leave() {
        for step in EVERY {
            let leaves = back(step, NEW) == Back::Exit;
            assert_eq!(leaves, step == Step::Start, "{step:?}");
        }
        let locked = Around {
            state: Some(SessionState::Locked),
            open: Open::Code,
            ..NEW
        };
        assert_eq!(back(Step::Start, locked), Back::Exit, "locked");
        for remote in [
            RemoteKind::Dropbox,
            RemoteKind::Folder,
            RemoteKind::Nextcloud,
            RemoteKind::Koofr,
            RemoteKind::WebDav,
        ] {
            let joining = Around { remote, ..NEW };
            assert_eq!(back(Step::Start, joining), Back::StillJoining, "{remote:?}");
        }
        let relinking = Around {
            remote: RemoteKind::Dropbox,
            open: Open::Code,
            ..NEW
        };
        assert_eq!(back(Step::Start, relinking), Back::ToKey, "linking again");
        let waiting = Around {
            remote: RemoteKind::Nextcloud,
            open: Open::Form,
            ..NEW
        };
        assert_eq!(back(Step::Start, waiting), Back::LeaveForm, "browser");
    }
}
