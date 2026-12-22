//! Image blobs with no metadata in any older folder (ADR 0027): one that opens is carried
//! into the new folder before remove-old, and one that does not is listed for confirmation.
//! Neither is deleted unchecked.

use wa_api::{ApiError, ConfirmRemoveOldVault, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::remote::Cloud;
use super::images::{rekeyed, without_sync_place};
use crate::tests::PASSPHRASE;

/// The raw id of the blob with no metadata.
const STRAY: [u8; 16] = [5; 16];

/// The first older folder of the laptop, as a vault still open with the old passphrase.
fn old_vault(laptop: &super::super::Device) -> Vault {
    let older = laptop.manager.paths.older();
    let pass = wa_vault::SecretString::from(PASSPHRASE.to_owned());
    Vault::unlock(&older[0].vault(), &pass).unwrap()
}

fn stray_name() -> String {
    format!("{}.wa", Id::<()>::from_bytes(STRAY))
}

#[test]
fn an_orphan_blob_that_does_not_open_is_listed_before_remove_old_deletes_it() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    without_sync_place(&laptop);
    let folder = laptop.manager.paths.older()[0].vault().join("blobs");
    wa_vault::fsx::write_atomic(&folder.join(stray_name()), b"not a blob").unwrap();
    let stray = Id::<()>::from_bytes(STRAY).to_string();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) =
        laptop.ask(&RemoveOldVault).unwrap_err()
    else {
        panic!("an orphan blob that cannot be opened is listed as lost");
    };
    assert_eq!(
        images.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        [stray.as_str()]
    );
    assert!(folder.join(stray_name()).is_file(), "nothing deleted yet");
    let removed = laptop.ask(&ConfirmRemoveOldVault {
        acknowledge: vec![stray],
    });
    assert!(
        removed.is_ok(),
        "the writer's confirmation lets remove-old go on"
    );
}

#[test]
fn an_orphan_blob_that_opens_comes_across_before_remove_old() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    without_sync_place(&laptop);
    let stray = Id::<()>::from_bytes(STRAY);
    write_new_object(
        &old_vault(&laptop),
        ObjectKind::Blob,
        &stray,
        b"orphan bytes",
    )
    .unwrap();
    let removed = laptop.ask(&RemoveOldVault).unwrap();
    assert!(!removed.old_folder, "remove-old went on");
    let new = Vault::unlock(
        &laptop.manager.paths.vault(),
        &wa_vault::SecretString::from(super::NEW.to_owned()),
    )
    .unwrap();
    let bytes = read_stored(&new, ObjectKind::Blob, &stray).unwrap();
    assert_eq!(
        bytes.as_deref().map(Vec::as_slice),
        Some(&b"orphan bytes"[..])
    );
}
