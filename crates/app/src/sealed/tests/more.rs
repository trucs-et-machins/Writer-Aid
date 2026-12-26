//! Keys that cannot be used, and a capture sealed before a re-key.

use super::*;

#[test]
fn a_key_file_of_another_vault_is_not_usable() {
    let (device, _words) = Device::created();
    let (other, _other_words) = Device::created();
    device.ask(&LockVault).unwrap();
    other.ask(&LockVault).unwrap();
    fs::copy(
        other.manager.paths.inbox_key(),
        device.manager.paths.inbox_key(),
    )
    .unwrap();
    assert!(
        !device.ask(&GetSealedInbox).unwrap().ready,
        "another vault's key"
    );
    assert!(matches!(seal(&device, CANARY), Err(ApiError::Locked)));
}

#[test]
fn a_low_order_key_that_cannot_seal_is_not_usable() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let mut bytes = fs::read(device.manager.paths.inbox_key()).unwrap();
    let len = bytes.len();
    bytes[len - 32..].fill(0);
    fsx::write_atomic(&device.manager.paths.inbox_key(), &bytes).unwrap();
    assert!(!device.ask(&GetSealedInbox).unwrap().ready, "cannot seal");
    assert!(matches!(seal(&device, CANARY), Err(ApiError::Locked)));
    unlock(&device);
    assert!(
        device.ask(&GetSealedInbox).unwrap().ready,
        "rewritten at the unlock"
    );
}

#[test]
fn captures_sealed_before_a_rekey_are_filed_by_it_and_the_new_slot_seals() {
    let device = locked_with_one(CANARY);
    device
        .ask(&StartRekey {
            current: PASSPHRASE.to_owned(),
            new: "a second correct horse battery staple".to_owned(),
        })
        .unwrap();
    assert!(
        inbox_titles(&device)
            .iter()
            .any(|title| CANARY.starts_with(title.as_str()))
    );
    assert_eq!(
        device.ask(&GetSealedInbox).unwrap().waiting,
        0,
        "filed from the old slot"
    );
    device.ask(&LockVault).unwrap();
    let report = seal(&device, "sealed under the new key").unwrap();
    assert_eq!(
        (report.ready, report.waiting),
        (true, 1),
        "the new slot seals"
    );
}
