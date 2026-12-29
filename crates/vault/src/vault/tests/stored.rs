//! Reading, sealing and naming single objects, and what a vault shows in a log.

use std::fs;

use wa_domain::PageId;

use super::{CANARY, synthetic, tempdir};
use crate::envelope::ObjectKind;
use crate::hex;
use crate::{named_vault, open_object, read_kept, read_stored, seal_object, stored_ids};

#[test]
fn stored_objects_are_listed_and_read_and_a_missing_one_is_none() {
    let dir = tempdir();
    let (vault, _) = synthetic(dir.path());
    let (page, absent) = (PageId::from_bytes([7; 16]), PageId::from_bytes([8; 16]));
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    assert_eq!(stored_ids(&vault, ObjectKind::Page).unwrap(), [[7; 16]]);
    let found = read_stored(&vault, ObjectKind::Page, &page).unwrap();
    assert_eq!(found.unwrap().as_slice(), CANARY, "in the folder");
    let missing = read_stored(&vault, ObjectKind::Page, &absent).unwrap();
    assert!(missing.is_none(), "no such file");
    let aside = dir.path().join("aside");
    fs::copy(dir.path().join(format!("pages/{page}.wa")), &aside).unwrap();
    let kept = read_kept(&vault, ObjectKind::Page, &page, &aside).unwrap();
    assert_eq!(kept.unwrap().as_slice(), CANARY, "set aside");
}

#[test]
fn an_object_sealed_without_a_file_opens_as_itself() {
    let dir = tempdir();
    let (vault, _) = synthetic(dir.path());
    let page = PageId::from_bytes([7; 16]);
    let sealed = seal_object(&vault, ObjectKind::Page, &page, CANARY).unwrap();
    let opened = open_object(&vault, ObjectKind::Page, &page, &sealed).unwrap();
    assert_eq!(opened.as_slice(), CANARY);
}

#[test]
fn a_vault_in_a_log_names_itself_and_never_its_key() {
    let dir = tempdir();
    let (vault, words) = synthetic(dir.path());
    let shown = format!("{vault:?}");
    assert!(shown.contains(&format!("{:?}", vault.vault_id())), "which");
    let key = vault.master.as_bytes();
    for secret in [
        format!("{key:?}"),
        hex::encode(key),
        words.words().to_string(),
    ] {
        assert!(!shown.contains(&secret), "no key in any form");
    }
    assert!(shown.contains(".."), "says that it leaves something out");
}

#[test]
fn an_envelope_names_its_vault_without_a_key_and_other_bytes_name_none() {
    let dir = tempdir();
    let (vault, _) = synthetic(dir.path());
    let page = PageId::from_bytes([7; 16]);
    let sealed = seal_object(&vault, ObjectKind::Page, &page, CANARY).unwrap();
    assert_eq!(named_vault(&sealed), Some(vault.vault_id()));
    assert_eq!(named_vault(b"not an envelope"), None);
}

/// Files in the way of a folder. Windows tells them apart less well: as "not found" or "exists".
#[cfg(unix)]
mod in_the_way {
    use super::*;
    use crate::error::VaultError;
    use crate::fsx::write_atomic;
    use crate::write_new_object;

    /// A file where the vault was.
    #[test]
    fn a_disk_error_is_never_told_as_an_object_that_exists() {
        let dir = tempdir();
        let home = dir.path().join("vault");
        let (vault, _) = synthetic(&home);
        fs::remove_dir_all(&home).unwrap();
        write_atomic(&home, b"in the way").unwrap();
        let page = PageId::from_bytes([7; 16]);
        let refused = write_new_object(&vault, ObjectKind::Blob, &page, CANARY);
        assert!(matches!(refused, Err(VaultError::Io(_))), "{refused:?}");
    }

    /// A file in the place of the folder: it is there, but no page can be reached in it.
    #[test]
    fn a_folder_that_cannot_be_read_is_an_error_and_never_an_empty_one() {
        let dir = tempdir();
        let (vault, _) = synthetic(dir.path());
        let page = PageId::from_bytes([7; 16]);
        let empty = vault.list(ObjectKind::Page).unwrap();
        assert!(empty.is_empty(), "no folder yet, so no page");
        write_atomic(&dir.path().join("pages"), b"in the way").unwrap();
        let listed = vault.list(ObjectKind::Page);
        assert!(matches!(listed, Err(VaultError::Io(_))), "{listed:?}");
        let read = read_stored(&vault, ObjectKind::Page, &page);
        assert!(matches!(read, Err(VaultError::Io(_))), "not told as absent");
    }
}
