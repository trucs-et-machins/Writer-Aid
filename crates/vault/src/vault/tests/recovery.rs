use std::fs;

use wa_domain::{DeviceId, PageId, SnapshotId};

use super::{CANARY, FAST, PASS, pass, read, synthetic, tempdir};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::format::Format;
use crate::fsx::write_atomic;
use crate::header::Profile;
use crate::kdf::KdfParams;
use crate::recovery::RecoveryPhrase;
use crate::vault::Vault;
use crate::vault::rekey::rekey;

#[test]
fn recovery_replaces_a_forgotten_passphrase() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, phrase) = synthetic(dir.path());
    let page = PageId::from_bytes([3; 16]);
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    let typed = RecoveryPhrase::parse(&phrase.words()).unwrap();
    let recovered = Vault::recover(dir.path(), &typed, &pass("after"), FAST).unwrap();
    assert_eq!(recovered.profile(), Profile::Synthetic, "profile kept");
    assert_eq!(
        read(&recovered, ObjectKind::Page, &page),
        CANARY,
        "same key"
    );
    let old = Vault::unlock(dir.path(), &pass(PASS));
    assert!(
        matches!(old, Err(VaultError::BadSecret)),
        "old passphrase replaced"
    );
    assert_eq!(
        Vault::unlock(dir.path(), &pass("after"))
            .unwrap()
            .vault_id(),
        vault.vault_id(),
        "new"
    );
}

#[test]
fn recovery_rebuilds_a_deleted_header() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, phrase) = synthetic(dir.path());
    let snapshot = SnapshotId::from_bytes([4; 16]);
    vault
        .write(ObjectKind::Snapshot, &snapshot, CANARY)
        .unwrap();
    fs::remove_file(dir.path().join(crate::HEADER_FILE)).unwrap();
    let recovered = Vault::recover(dir.path(), &phrase, &pass("rebuilt"), KdfParams::default());
    let recovered = recovered.unwrap();
    assert_eq!(
        recovered.vault_id(),
        vault.vault_id(),
        "id taken from the objects"
    );
    assert_eq!(
        recovered.profile(),
        Profile::Synthetic,
        "rebuilt headers keep their profile"
    );
    assert_eq!(recovered.format(), Format::V2, "format 2 from the objects");
    let bytes = recovered
        .read(ObjectKind::Snapshot, &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(bytes.as_slice(), CANARY, "objects readable");
    let unlocked = Vault::unlock(dir.path(), &pass("rebuilt")).unwrap();
    assert_eq!(
        unlocked.vault_id(),
        vault.vault_id(),
        "the new header unlocks"
    );
}

#[test]
fn recovery_refuses_other_vaults_and_empty_folders() {
    let (dir, other, empty) = (tempdir(), tempdir(), tempdir());
    let (_, phrase) = synthetic(dir.path());
    let (stranger, stranger_phrase) = synthetic(other.path());
    stranger
        .write(ObjectKind::Device, &DeviceId::from_bytes([5; 16]), CANARY)
        .unwrap();
    let wrong = Vault::recover(other.path(), &phrase, &pass("x"), FAST);
    assert!(
        matches!(wrong, Err(VaultError::BadSecret)),
        "key check refuses the phrase"
    );
    fs::remove_file(other.path().join(crate::HEADER_FILE)).unwrap();
    let headerless = Vault::recover(other.path(), &phrase, &pass("x"), FAST);
    assert!(
        matches!(headerless, Err(VaultError::BadSecret)),
        "objects refuse the phrase"
    );
    let nothing = Vault::recover(empty.path(), &stranger_phrase, &pass("x"), FAST);
    assert!(
        matches!(nothing, Err(VaultError::NotFound)),
        "nothing to recover"
    );
}

#[test]
fn reread_header_follows_a_passphrase_changed_elsewhere() {
    let dir = tempdir();
    let (here, _phrase) = synthetic(dir.path());
    let mut there = Vault::unlock(dir.path(), &pass(PASS)).unwrap();
    there
        .change_passphrase(&pass("a new synthetic passphrase"), FAST)
        .unwrap();
    let fresh = here.reread_header().unwrap();
    assert_eq!(fresh.vault_id(), here.vault_id(), "same vault");
    let other = tempdir();
    let _stranger = synthetic(other.path());
    fs::copy(
        other.path().join("vault.json"),
        dir.path().join("vault.json"),
    )
    .unwrap();
    assert!(
        matches!(here.reread_header(), Err(VaultError::BadSecret)),
        "another vault's header is refused"
    );
}

/// A `vault.json` with this vault's id but another key would answer to a passphrase whose
/// key opens none of its objects.
#[test]
fn reread_header_refuses_this_vaults_id_with_another_key() {
    let (dir, other) = (tempdir(), tempdir());
    let (here, _) = synthetic(dir.path());
    let (stranger, _) = synthetic(other.path());
    let theirs = fs::read_to_string(other.path().join(crate::HEADER_FILE)).unwrap();
    let forged = theirs.replace(
        &stranger.vault_id().to_string(),
        &here.vault_id().to_string(),
    );
    write_atomic(&dir.path().join(crate::HEADER_FILE), forged.as_bytes()).unwrap();
    let header = Vault::read_header(dir.path()).unwrap();
    assert_eq!(header.vault_id(), here.vault_id(), "same id");
    assert!(
        matches!(here.reread_header(), Err(VaultError::BadSecret)),
        "another key"
    );
}

#[test]
fn recovery_rebuilds_a_deleted_format_3_header() {
    let dir = tempfile::tempdir().unwrap();
    let (old, _) = synthetic(dir.path());
    let page = PageId::from_bytes([5; 16]);
    old.write(ObjectKind::Page, &page, CANARY).unwrap();
    let root = dir.path().join("v3");
    let (new, phrase) = rekey(&old, &root, &pass("rekeyed"), FAST).unwrap();
    assert_eq!(new.format(), Format::V3);
    fs::remove_file(root.join(crate::HEADER_FILE)).unwrap();
    let recovered = Vault::recover(&root, &phrase, &pass("rebuilt"), FAST).unwrap();
    assert_eq!(recovered.format(), Format::V3, "format 3 from the objects");
    assert_eq!(recovered.vault_id(), new.vault_id(), "id from the objects");
    assert_eq!(
        read(&recovered, ObjectKind::Page, &page),
        CANARY,
        "readable"
    );
    let unlocked = Vault::unlock(&root, &pass("rebuilt")).unwrap();
    assert_eq!(unlocked.format(), Format::V3, "the new header unlocks");
}
