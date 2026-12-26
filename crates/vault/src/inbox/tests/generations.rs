//! The inbox key across passphrase changes, recovery and re-keys (ADR 0030).

use secrecy::SecretString;

use super::{opens, sealed_text};
use crate::inbox::InboxKey;
use crate::{KdfParams, Profile, Vault, VaultError, open_previous, rekey};

const FAST: KdfParams = KdfParams::fast_insecure();

fn words(text: &str) -> SecretString {
    SecretString::from(text)
}

#[test]
fn the_key_survives_a_passphrase_change_and_recovery_but_not_a_rekey() {
    let root = tempfile::tempdir().unwrap();
    let old_dir = root.path().join("v2");
    let (mut vault, phrase) = Vault::create(
        &old_dir,
        &words("synthetic first passphrase"),
        Profile::Synthetic,
        FAST,
    )
    .unwrap();
    let before = InboxKey::of(&vault).unwrap();
    let sealed = sealed_text(&before, 1, b"kept");

    vault
        .change_passphrase(&words("synthetic second passphrase"), FAST)
        .unwrap();
    assert_eq!(
        InboxKey::of(&vault).unwrap(),
        before,
        "after a passphrase change"
    );

    let recovered = Vault::recover(
        &old_dir,
        &phrase,
        &words("synthetic third passphrase"),
        FAST,
    )
    .unwrap();
    assert_eq!(InboxKey::of(&recovered).unwrap(), before, "after recovery");
    assert_eq!(opens(&recovered, 1, &sealed).unwrap(), b"kept");

    let (new, _) = rekey(
        &recovered,
        &root.path().join("v3"),
        &words("synthetic fourth passphrase"),
        FAST,
    )
    .unwrap();
    assert_ne!(
        InboxKey::of(&new).unwrap(),
        before,
        "a re-key makes a new key"
    );
}

#[test]
fn a_capture_of_the_old_generation_opens_through_open_previous_only() {
    let root = tempfile::tempdir().unwrap();
    let old_dir = root.path().join("v2");
    let (old, _) = Vault::create(
        &old_dir,
        &words("synthetic first passphrase"),
        Profile::Synthetic,
        FAST,
    )
    .unwrap();
    let sealed = sealed_text(&InboxKey::of(&old).unwrap(), 2, b"from before the re-key");
    let (new, _) = rekey(
        &old,
        &root.path().join("v3"),
        &words("synthetic second passphrase"),
        FAST,
    )
    .unwrap();

    assert!(
        matches!(opens(&new, 2, &sealed), Err(VaultError::Damaged)),
        "not in the new vault"
    );
    let previous = open_previous(&new, &old_dir, old.vault_id()).unwrap();
    assert_eq!(
        opens(&previous, 2, &sealed).unwrap(),
        b"from before the re-key",
        "through the older generation"
    );
}
