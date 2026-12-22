//! The carry before remove-old refuses with `NotCopied` when it cannot read an older image
//! (point 7 of the PR 88 fix list), and leaves the older folder alone.

use std::fs;

use wa_api::{ApiError, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;

use super::super::remote::Cloud;
use super::images::{IMAGE, rekeyed, without_sync_place};

#[cfg(unix)]
#[test]
fn a_carry_that_cannot_read_an_older_blob_refuses_remove_old_with_not_copied() {
    use std::os::unix::fs::PermissionsExt;

    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    without_sync_place(&laptop);
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    let vault = laptop.manager.paths.vault();
    fs::remove_file(vault.join("attachments").join(&name)).unwrap();
    fs::remove_file(vault.join("blobs").join(&name)).unwrap();
    let old = laptop.manager.paths.older()[0]
        .vault()
        .join("blobs")
        .join(&name);
    fs::set_permissions(&old, fs::Permissions::from_mode(0o000)).unwrap();
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    fs::set_permissions(&old, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        refused,
        ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count: 2 }),
        "the blob read and the metadata waiting for it are two failed carries"
    );
    assert!(old.is_file(), "the older copy is left where it is");
}
