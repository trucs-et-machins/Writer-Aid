use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::PageId;

use super::{moved_stub, moved_stub_onward, open_previous, rekey};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::format::Format;
use crate::header::v3::Moved;
use crate::header::{Header, Profile};
use crate::kdf::KdfParams;
use crate::vault::Vault;

pub(super) const OLD: &str = "synthetic passphrase: the old lighthouse";
pub(super) const NEW: &str = "synthetic passphrase: the new harbour wall";
pub(super) const FAST: KdfParams = KdfParams::fast_insecure();

pub(super) fn pass(text: &str) -> SecretString {
    SecretString::from(text)
}

pub(super) fn page(byte: u8) -> PageId {
    PageId::from_bytes([byte; 16])
}

/// A format 2 vault in `dir/v2` with two pages and a device state.
pub(super) fn written(dir: &Path) -> Vault {
    let (vault, _) = Vault::create(&dir.join("v2"), &pass(OLD), Profile::Synthetic, FAST).unwrap();
    let pages = [(1, b"Synthetic chapter one.".to_vec()), (2, vec![7; 5000])];
    for (byte, body) in pages {
        vault.write(ObjectKind::Page, &page(byte), &body).unwrap();
    }
    let device = b"{\"unknown\":true}";
    vault.write(ObjectKind::Device, &page(3), device).unwrap();
    vault
}

pub(super) fn read(vault: &Vault, kind: ObjectKind, byte: u8) -> Vec<u8> {
    vault.read(kind, &page(byte)).unwrap().unwrap().to_vec()
}

fn file(vault: &Vault, byte: u8) -> std::path::PathBuf {
    vault.dir().join("pages").join(format!("{}.wa", page(byte)))
}

#[test]
fn a_rekey_copies_every_object_under_a_new_key_and_leaves_the_old_vault() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let root = dir.path().join("v3");
    let (new, phrase) = rekey(&old, &root, &pass(NEW), FAST).unwrap();
    assert_eq!(new.format(), Format::V3);
    assert_ne!(new.vault_id(), old.vault_id(), "a vault of its own");
    let words = phrase.to_master_key();
    assert_ne!(words.as_bytes(), old.master.as_bytes(), "new words");
    let all = [
        (ObjectKind::Page, 1),
        (ObjectKind::Page, 2),
        (ObjectKind::Device, 3),
    ];
    for (kind, byte) in all {
        assert_eq!(
            read(&new, kind, byte),
            read(&old, kind, byte),
            "copied exactly"
        );
    }
    assert!(
        fs::read(file(&new, 1)).unwrap().starts_with(b"WAV3"),
        "format 3"
    );
    let unlocked = Vault::unlock(&root, &pass(NEW)).unwrap();
    assert_eq!(
        read(&unlocked, ObjectKind::Page, 1),
        b"Synthetic chapter one."
    );
    let refused = Vault::unlock(&root, &pass(OLD));
    assert!(
        matches!(refused, Err(VaultError::BadSecret)),
        "old passphrase"
    );
    let again = Vault::unlock(&dir.path().join("v2"), &pass(OLD)).unwrap();
    assert_eq!(
        read(&again, ObjectKind::Page, 1),
        b"Synthetic chapter one.",
        "kept"
    );
}

#[test]
fn the_stub_tells_where_the_vault_went() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let root = dir.path().join("v3");
    rekey(&old, &root, &pass(NEW), FAST).unwrap();
    let stub = moved_stub(&old).unwrap();
    assert!(
        matches!(Header::parse(&stub), Err(VaultError::Moved)),
        "never a header"
    );
    let moved = Moved::parse(&stub).unwrap();
    assert_eq!(moved.vault_id(), old.vault_id());
    let header = Vault::read_header(&root).unwrap();
    assert!(moved.leads_to(&header), "followed");
    let other = written(&dir.path().join("other"));
    let theirs = Moved::parse(&moved_stub(&other).unwrap()).unwrap();
    assert!(!theirs.leads_to(&header), "another vault's stub");
    assert!(
        Moved::parse(b"{\"format\": 2}").is_none(),
        "a header is no stub"
    );
}

#[test]
fn every_older_generation_stays_readable_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let first = written(dir.path());
    let (second, _) = rekey(&first, &dir.path().join("b"), &pass(NEW), FAST).unwrap();
    first
        .write(ObjectKind::Page, &page(9), b"A stale device's late line.")
        .unwrap();
    let (third, _) = rekey(&second, &dir.path().join("c"), &pass(OLD), FAST).unwrap();
    let stale = open_previous(&third, &dir.path().join("v2"), first.vault_id()).unwrap();
    assert_eq!(
        read(&stale, ObjectKind::Page, 9),
        b"A stale device's late line."
    );
    let middle = open_previous(&third, &dir.path().join("b"), second.vault_id()).unwrap();
    assert_eq!(read(&middle, ObjectKind::Page, 2), vec![7; 5000]);
    let write = stale.write(ObjectKind::Page, &page(9), b"x");
    assert!(matches!(write, Err(VaultError::Retired)), "never written");
    let again = rekey(&stale, &dir.path().join("d"), &pass(NEW), FAST);
    assert!(matches!(again, Err(VaultError::Retired)), "nor re-keyed");
    let header = third.header.clone();
    assert!(
        header.follows(first.vault_id(), first.header.key_check()),
        "two back"
    );
    let backwards = open_previous(&first, &dir.path().join("c"), third.vault_id());
    assert!(
        matches!(backwards, Err(VaultError::BadSecret)),
        "never forwards"
    );
}

#[test]
fn a_rekey_needs_a_folder_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let own = rekey(&old, &dir.path().join("v2"), &pass(NEW), FAST);
    assert!(matches!(own, Err(VaultError::RekeyPlace)), "never in place");
    let root = dir.path().join("v3");
    rekey(&old, &root, &pass(NEW), FAST).unwrap();
    let twice = rekey(&old, &root, &pass(NEW), FAST);
    assert!(
        matches!(twice, Err(VaultError::AlreadyExists)),
        "never over one"
    );
    assert!(Vault::unlock(&root, &pass(NEW)).is_ok(), "the first stays");
}

/// The header alone is refused before anything is copied next to it; objects alone are an
/// unfinished re-key, never mixed with another.
#[test]
fn a_rekey_refuses_a_folder_with_only_a_header_or_only_objects() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let header = dir.path().join("header");
    Vault::create(&header, &pass(NEW), Profile::Synthetic, FAST).unwrap();
    let objects = dir.path().join("objects");
    rekey(&old, &objects, &pass(NEW), FAST).unwrap();
    fs::remove_file(objects.join(crate::HEADER_FILE)).unwrap();
    for root in [&header, &objects] {
        let refused = rekey(&old, root, &pass(NEW), FAST);
        assert!(
            matches!(refused, Err(VaultError::AlreadyExists)),
            "{root:?}"
        );
    }
    assert!(!header.join("pages").exists(), "nothing copied");
    assert!(!Vault::exists(&objects), "still no vault");
}

#[test]
fn the_stub_of_a_format_3_generation_names_the_next_ones_folder() {
    let dir = tempfile::tempdir().unwrap();
    let first = written(dir.path());
    let (second, _) = rekey(&first, &dir.path().join("b"), &pass(NEW), FAST).unwrap();
    let (third, _) = rekey(&second, &dir.path().join("c"), &pass(OLD), FAST).unwrap();
    let stub = moved_stub_onward(&second.header, third.vault_id()).unwrap();
    assert!(
        matches!(Header::parse(&stub), Err(VaultError::Moved)),
        "0.5.2 reads any format 3 `moved` as a stub, and stops"
    );
    let moved = Moved::parse(&stub).unwrap();
    assert_eq!(moved.onward_id(), Some(third.vault_id()));
    assert_eq!(moved.vault_id(), second.vault_id());
    assert!(moved.leads_to(&third.header));
    let first_stub = Moved::parse(&moved_stub(&first).unwrap()).unwrap();
    assert_eq!(first_stub.onward_id(), None, "v3/vault.json");
    let odd = br#"{"format":3,"moved":"v3/../x","vault_id":"5anananananananananananana","key_check":"80f5838a5cc683cd67242ded09f765f5"}"#;
    assert!(Moved::parse(odd).is_none(), "only a generation's folder");
    let refused = moved_stub_onward(&first.header, third.vault_id());
    assert!(
        matches!(refused, Err(VaultError::BadHeader)),
        "format 2: v2/"
    );
}
