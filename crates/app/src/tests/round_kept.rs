//! A round that starts locked keeps its remote when the vault is opened during it: opening is
//! not a change of the vault, so the lock count does not move (ADR 0028).

use std::sync::Arc;

use wa_api::{GetSession, LockVault, SessionState, SyncPhase, UnlockVault};

use super::join::{save, unlock};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// A joined phone, locked, re-links while locked; the vault opens during that round.
fn relink_locked_and_open_during_round(with_upload: bool) {
    let (laptop, _words) = Device::created();
    let cloud = Cloud::default();
    cloud.link(&laptop).expect("the laptop links");
    let phone = Arc::new(Device::new(Fence::Dev));
    cloud.link(&phone).expect("the phone joins");
    unlock(&phone, PASSPHRASE).expect("the phone unlocks");
    if with_upload {
        save(&phone, "s_lamp", "Written on the phone, not sent yet.");
    }
    phone.ask(&LockVault).expect("the phone locks");
    let waiting = phone
        .ask(&GetSession)
        .expect("status")
        .sync
        .map_or(0, |sync| sync.pending);
    assert_eq!(
        waiting > 0,
        with_upload,
        "upload pending before the round: {waiting}"
    );

    let armed = Arc::clone(&phone);
    cloud.on_round_call(move || {
        let syncing = matches!(armed.manager.lock().sync.phase, SyncPhase::Syncing);
        if !syncing {
            return false;
        }
        armed
            .ask(&UnlockVault {
                passphrase: PASSPHRASE.to_owned(),
            })
            .expect("the vault opens during the round");
        true
    });
    let status = cloud.link(&phone).expect("the phone re-links while locked");
    assert_eq!(status.phase, SyncPhase::Idle, "the round ends: {status:?}");
    assert_eq!(status.pending, 0, "nothing waits after the round");
    assert_eq!(
        phone.state(),
        SessionState::Unlocked,
        "the hook opened the vault"
    );
    assert!(phone.manager.lock().live.is_some(), "the remote is kept");
}

#[test]
fn a_round_started_locked_keeps_its_remote_when_the_vault_opens_during_it() {
    relink_locked_and_open_during_round(false);
}

#[test]
fn the_same_round_with_an_upload_pending_loses_nothing() {
    relink_locked_and_open_during_round(true);
}
