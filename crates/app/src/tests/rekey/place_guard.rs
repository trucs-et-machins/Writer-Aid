//! Remove-old on a device with no older folder (point 1 of the PR 88 fix list): the place's older folders
//! go, so an image that only they hold is refused, never deleted with them.

use std::fs;

use wa_api::{ApiError, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;

use super::super::join::unlock;
use super::super::remote::Cloud;
use super::images::{IMAGE, rekeyed};
use super::{NEW, sync};

#[test]
fn a_fresh_device_refuses_remove_old_while_an_image_only_the_old_scope_holds() {
    let cloud = Cloud::default();
    let (_laptop, phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    let older = phone.manager.paths.older()[0].vault();
    for kind in ["attachments", "blobs"] {
        let bytes = fs::read(older.join(kind).join(&name)).unwrap();
        cloud.store_raw(&format!("v2/{kind}/{name}"), &bytes);
    }
    let vault = phone.manager.paths.vault();
    fs::remove_file(vault.join("attachments").join(&name)).unwrap();
    fs::remove_file(vault.join("blobs").join(&name)).unwrap();
    for slot in phone.manager.paths.older() {
        fs::remove_dir_all(slot.vault()).unwrap();
    }
    let new_scope: Vec<String> = cloud
        .raw()
        .into_keys()
        .filter(|path| path.starts_with("v3/") && path.ends_with(&name))
        .collect();
    for path in &new_scope {
        cloud.discard_raw(path);
    }
    assert_eq!(
        new_scope.len(),
        2,
        "the image's two files left the new folder"
    );
    unlock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    let res = phone.ask(&RemoveOldVault);
    let ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count }) = res.unwrap_err() else {
        panic!("an image only in the old scope of the place is refused, not removed");
    };
    assert_eq!(count, 1);
    assert!(
        cloud
            .raw()
            .keys()
            .any(|path| path.ends_with(&format!("blobs/{name}"))),
        "the old copy in the place is still there"
    );
}
