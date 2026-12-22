//! `image.pick` in the open session: cancel, one token at a time, locks during the dialog,
//! and the webview's permissions. The dialog is a closure; the files are temporary.

use std::cell::Cell;
use std::fs;
use std::path::Path;

use tempfile::TempDir;
use wa_api::{ApiError, CreateVault, FORGET_WORD, ForgetVault, ImagePick, LockVault, SessionState};
use wa_vault::Zeroizing;

use super::join::unlock;
use super::{Device, PASSPHRASE};
use crate::session::Session;
use crate::session::SessionManager;
use crate::shell::pick_image::run;

/// The bytes of a small picture: a PNG signature and no more (the pick checks the kind only).
fn picture() -> Zeroizing<Vec<u8>> {
    Zeroizing::new(b"\x89PNG\r\n\x1a\nrest of a picture".to_vec())
}

/// A device with a new vault, open.
fn open_device() -> Device {
    let (device, _words) = Device::created();
    assert_eq!(device.state(), SessionState::Unlocked, "created open");
    device
}

/// The token of a pick that answered `Picked`.
fn token_of(pick: ImagePick) -> String {
    match pick {
        ImagePick::Picked { token } => token,
        ImagePick::Cancelled => panic!("expected a picture"),
    }
}

/// The token of the picture the open vault holds, if any.
fn held_token(manager: &SessionManager) -> Option<String> {
    let inner = manager.lock();
    match &inner.session {
        Session::Unlocked(open) => open.picked.as_ref().map(|p| p.token.clone()),
        Session::NoVault | Session::Locked => None,
    }
}

#[test]
fn a_cancelled_dialog_answers_cancelled_and_holds_nothing() {
    let device = open_device();
    let pick = run(&device.manager, || Ok(None)).expect("cancel is a reply");
    assert_eq!(pick, ImagePick::Cancelled);
    assert_eq!(held_token(&device.manager), None, "nothing held");
}

#[test]
fn a_picture_is_held_under_a_token_and_a_new_pick_replaces_it() {
    let device = open_device();
    let first = token_of(run(&device.manager, || Ok(Some(picture()))).expect("picked"));
    assert_eq!(held_token(&device.manager).as_deref(), Some(first.as_str()));
    let second = token_of(run(&device.manager, || Ok(Some(picture()))).expect("picked"));
    assert_ne!(first, second, "tokens are random");
    assert_eq!(
        held_token(&device.manager).as_deref(),
        Some(second.as_str())
    );
    assert_eq!(second.len(), 26, "same text form as the other ids");
    assert!(
        !second.contains('/') && !second.contains('.'),
        "no path in it"
    );
}

#[test]
fn the_dialog_never_opens_while_locked() {
    let device = open_device();
    device.ask(&LockVault).expect("locks");
    let asked = Cell::new(false);
    let refused = run(&device.manager, || {
        asked.set(true);
        Ok(Some(picture()))
    });
    assert_eq!(refused, Err(ApiError::Locked));
    assert!(!asked.get(), "the picker was not shown");
}

#[test]
fn a_lock_during_the_dialog_drops_the_picture_and_answers_locked() {
    let device = open_device();
    let refused = run(&device.manager, || {
        device.ask(&LockVault).expect("locks");
        Ok(Some(picture()))
    });
    assert_eq!(refused, Err(ApiError::Locked));
    assert_eq!(device.state(), SessionState::Locked);
    unlock(&device, PASSPHRASE).expect("unlocks again");
    assert_eq!(
        held_token(&device.manager),
        None,
        "the bytes did not survive"
    );
}

#[test]
fn a_lock_and_unlock_during_the_dialog_still_drops_the_picture() {
    let device = open_device();
    let refused = run(&device.manager, || {
        device.ask(&LockVault).expect("locks");
        unlock(&device, PASSPHRASE).expect("unlocks again");
        Ok(Some(picture()))
    });
    assert_eq!(
        refused,
        Err(ApiError::Locked),
        "the vault is not the one picked for"
    );
    assert_eq!(held_token(&device.manager), None);
}

#[test]
fn a_lock_during_a_cancel_is_still_reported_as_locked() {
    let device = open_device();
    let refused = run(&device.manager, || {
        device.ask(&LockVault).expect("locks");
        Ok(None)
    });
    assert_eq!(refused, Err(ApiError::Locked));
}

#[test]
fn forgetting_the_vault_during_the_dialog_drops_the_picture() {
    let device = open_device();
    let refused = run(&device.manager, || {
        device
            .ask(&ForgetVault {
                confirm: FORGET_WORD.to_owned(),
                lose_unsynced: true,
            })
            .expect("forgets");
        Ok(Some(picture()))
    });
    assert_eq!(refused, Err(ApiError::Locked));
    assert_eq!(held_token(&device.manager), None);
}

#[test]
fn the_held_bytes_are_the_picked_bytes() {
    let device = open_device();
    run(&device.manager, || Ok(Some(picture()))).expect("picked");
    let inner = device.manager.lock();
    let Session::Unlocked(open) = &inner.session else {
        panic!("open");
    };
    let held = open.picked.as_ref().expect("held");
    assert_eq!(held.bytes.as_slice(), picture().as_slice());
}

#[test]
fn creating_a_vault_again_during_the_dialog_still_drops_the_picture() {
    let device = open_device();
    let refused = run(&device.manager, || {
        device
            .ask(&ForgetVault {
                confirm: FORGET_WORD.to_owned(),
                lose_unsynced: true,
            })
            .expect("forgets");
        device
            .ask(&CreateVault {
                passphrase: PASSPHRASE.to_owned(),
            })
            .expect("creates");
        Ok(Some(picture()))
    });
    assert_eq!(refused, Err(ApiError::Locked), "the vault is a new one");
    assert_eq!(held_token(&device.manager), None);
}

#[test]
fn the_picker_runs_with_no_session_lock_held() {
    let device = open_device();
    run(&device.manager, || {
        assert!(
            device.manager.inner.try_lock().is_ok(),
            "the session lock is free"
        );
        Ok(Some(picture()))
    })
    .expect("picked");
}

#[test]
fn the_picked_picture_is_gone_after_a_lock() {
    let device = open_device();
    run(&device.manager, || Ok(Some(picture()))).expect("picked");
    device.ask(&LockVault).expect("locks");
    unlock(&device, PASSPHRASE).expect("unlocks again");
    assert_eq!(held_token(&device.manager), None);
}

#[test]
fn the_webview_is_granted_no_file_permission() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut checked = 0;
    for entry in fs::read_dir(dir).expect("capabilities folder") {
        let path = entry.expect("entry").path();
        let text = fs::read_to_string(&path).expect("readable");
        let capability: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        for permission in capability["permissions"].as_array().into_iter().flatten() {
            let name = permission.as_str().unwrap_or_default();
            assert!(
                !name.contains("fs:") && !name.contains("fs-"),
                "{name} is granted"
            );
        }
        checked += 1;
    }
    assert!(checked >= 1, "at least the UI capability was read");
}

#[test]
fn the_pick_answers_nothing_about_the_file_it_read() {
    let dir: TempDir = tempfile::tempdir().expect("temporary folder");
    let path = dir.path().join("private-name.png");
    wa_vault::fsx::write_atomic(&path, b"\x89PNG\r\n\x1a\nbody").expect("written");
    let device = open_device();
    let held = run(&device.manager, || {
        crate::shell::pick_image::read::from_path(&path)
            .map(Some)
            .map_err(ApiError::Picture)
    });
    let text = format!("{held:?}");
    assert!(!text.contains("private-name"), "no file name in the answer");
    assert!(
        !text.contains(dir.path().to_string_lossy().as_ref()),
        "no path in the answer"
    );
    assert!(held.is_ok(), "a PNG signature is accepted");
}
