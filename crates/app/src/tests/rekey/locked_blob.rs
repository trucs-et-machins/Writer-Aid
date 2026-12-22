//! A blob that only the place holds, seen by a locked device: the round goes on, the page
//! comes, and the blob waits for the unlock (PR 88 review: a locked vault cannot check it).

use std::path::PathBuf;

use wa_api::{LockVault, SyncPhase};
use wa_domain::Id;
use wa_workspace::demo_page_id;

use super::super::join::{save, unlock};
use super::super::remote::Cloud;
use super::flow::three;
use super::images::{IMAGE, picture_on};
use super::sync;
use crate::tests::PASSPHRASE;

/// The file the blob of the image has on `device`, whether or not it is there.
fn blob_file(device: &crate::tests::Device) -> PathBuf {
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    device.manager.paths.vault().join("blobs").join(name)
}

#[test]
fn a_blob_only_on_the_remote_waits_for_the_unlock_and_the_round_is_ok() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    picture_on(&laptop, "live");
    save(&laptop, "s_lamp", "Written while the phone was locked.");
    sync(&laptop, &cloud);
    phone.ask(&LockVault).unwrap();
    let status = sync(&phone, &cloud);
    assert_eq!(
        status.phase,
        SyncPhase::Idle,
        "a blob that must wait does not end the round"
    );
    let page = format!("{}.wa", demo_page_id("s_lamp"));
    assert!(
        phone
            .manager
            .paths
            .vault()
            .join("pages")
            .join(page)
            .is_file(),
        "the page arrived while locked"
    );
    let meta = phone
        .manager
        .paths
        .vault()
        .join("attachments")
        .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
    assert!(meta.is_file(), "the image metadata arrives while locked");
    assert!(!blob_file(&phone).exists(), "the blob waits while locked");
    unlock(&phone, PASSPHRASE).unwrap();
    sync(&phone, &cloud);
    assert!(
        blob_file(&phone).is_file(),
        "the blob came after the unlock"
    );
}
