//! What already stands in the folder: a new vault never covers it, and a file far too long
//! to be an object is never read.

use std::fs;

use wa_domain::PageId;

use super::{CANARY, FAST, PASS, pass, synthetic, tempdir};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::header::Profile;
use crate::vault::Vault;

#[test]
fn a_vault_is_never_created_among_objects_whose_header_is_lost() {
    let dir = tempdir();
    let (vault, phrase) = synthetic(dir.path());
    let page = PageId::from_bytes([1; 16]);
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    fs::remove_file(dir.path().join(crate::HEADER_FILE)).unwrap();
    let again = Vault::create(dir.path(), &pass(PASS), Profile::Synthetic, FAST);
    assert!(matches!(again, Err(VaultError::AlreadyExists)), "refused");
    assert!(!Vault::exists(dir.path()), "no header written");
    Vault::recover(dir.path(), &phrase, &pass(PASS), FAST).expect("the words still open it");
}

#[test]
fn a_folder_in_the_place_of_the_header_is_told_as_existing() {
    let dir = tempdir();
    fs::create_dir_all(dir.path().join(crate::HEADER_FILE)).unwrap();
    let made = Vault::create(dir.path(), &pass(PASS), Profile::Synthetic, FAST);
    assert!(matches!(made, Err(VaultError::AlreadyExists)), "refused");
}

/// The file is unreadable and empty of data, so only a refusal by its length says `Damaged`.
/// Proves it only as a normal user: root may read it.
#[cfg(unix)]
#[test]
fn a_page_file_of_eighty_mib_is_refused_without_reading_it() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempdir();
    let (vault, _) = synthetic(dir.path());
    let page = PageId::from_bytes([1; 16]);
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    let path = dir.path().join("pages").join(format!("{page}.wa"));
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_len(80 << 20).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    let refused = vault.read(ObjectKind::Page, &page);
    assert!(matches!(refused, Err(VaultError::Damaged)), "by its length");
}
