use leptos::prelude::{GetUntracked, RwSignal, WithUntracked};
use wa_api::{ApiError, BackupCheck};
use wa_domain::ExportScope;

use super::super::gate::{Export, Write};
use super::Waiting;

const PICTURE: BackupCheck = BackupCheck {
    maps_without_image: 1,
    pins: 3,
    images: 0,
};

fn waiting() -> Waiting {
    Waiting {
        export: RwSignal::new(Export::default()),
        open: RwSignal::new(false),
    }
}

fn answered(
    gate: Waiting,
    check: Result<BackupCheck, ApiError>,
) -> Result<Option<Write>, ApiError> {
    gate.answered("~/backup".to_owned(), ExportScope::Vault, check)
}

fn checked_write(pins: u32) -> Write {
    Write {
        path: "~/backup".to_owned(),
        scope: ExportScope::Vault,
        pins,
    }
}

fn asks_nothing(gate: Waiting) -> bool {
    !gate.open.get_untracked() && gate.export.with_untracked(|g| g.words().is_none())
}

#[test]
fn nothing_left_out_writes_at_once_without_a_question() {
    let gate = waiting();
    let check = BackupCheck {
        pins: 2,
        ..BackupCheck::default()
    };
    assert_eq!(answered(gate, Ok(check)), Ok(Some(checked_write(2))));
    assert!(asks_nothing(gate));
}

#[test]
fn something_left_out_opens_the_question_and_yes_writes_once_what_was_checked() {
    let gate = waiting();
    assert_eq!(answered(gate, Ok(PICTURE)), Ok(None), "no write yet");
    assert!(gate.open.get_untracked(), "asked");
    assert_eq!(gate.yes(), Some(checked_write(3)));
    assert!(!gate.open.get_untracked(), "closed");
    assert_eq!(gate.yes(), None, "a second click writes nothing");
}

#[test]
fn cancel_closes_the_question_and_writes_nothing() {
    let gate = waiting();
    assert_eq!(answered(gate, Ok(PICTURE)), Ok(None));
    gate.no();
    assert!(asks_nothing(gate));
    assert_eq!(gate.yes(), None);
}

#[test]
fn a_failed_check_is_the_error_and_nothing_waits() {
    let gate = waiting();
    assert_eq!(
        answered(gate, Err(ApiError::NotFound)),
        Err(ApiError::NotFound)
    );
    assert!(asks_nothing(gate));
    assert_eq!(gate.yes(), None);
}

#[test]
fn the_write_call_carries_the_checked_folder_and_scope() {
    let call = checked_write(3).call();
    assert_eq!(call.path, "~/backup");
    assert_eq!(call.scope, ExportScope::Vault);
}
