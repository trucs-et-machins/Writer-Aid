//! How the survey reads one picture's metadata: a gone marker is never listed, whatever its
//! fields; a live record with a field that does not read stays listed by its name.

use std::fs;

use secrecy::SecretString;
use wa_domain::Id;
use wa_vault::{KdfParams, ObjectKind, Profile, Vault};

use super::{folder_present, image_of};

fn vault_in(dir: &std::path::Path) -> Vault {
    let pass = SecretString::from("synthetic passphrase: survey".to_owned());
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .expect("synthetic vault")
        .0
}

fn put(vault: &Vault, id: [u8; 16], bytes: &[u8]) {
    vault
        .write(ObjectKind::Attachment, &Id::<()>::from_bytes(id), bytes)
        .unwrap();
}

#[test]
fn a_gone_marker_is_not_listed_whatever_its_fields() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    put(&vault, [1; 16], br#"{"state":"gone","deleted":"x"}"#);
    assert!(image_of(&vault, &[1; 16]).unwrap().is_none());
}

#[test]
fn a_live_record_with_a_bad_field_is_listed_by_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    put(
        &vault,
        [2; 16],
        br#"{"state":"live","width":"x","name":"n"}"#,
    );
    let listed = image_of(&vault, &[2; 16]).unwrap().expect("listed");
    assert_eq!(listed.name.as_deref(), Some("n"));
}

#[test]
fn an_older_folder_that_cannot_be_read_refuses_instead_of_being_skipped() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        !folder_present(&dir.path().join("attachments")).unwrap(),
        "absent is no"
    );
    let folder = dir.path().join("blobs");
    fs::create_dir_all(&folder).unwrap();
    assert!(folder_present(&folder).unwrap(), "a folder is yes");
    let file = dir.path().join("attachments");
    wa_vault::fsx::write_atomic(&file, b"a file where the folder should be").unwrap();
    assert!(
        folder_present(&file).is_err(),
        "a file in its place refuses"
    );
}
