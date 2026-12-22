//! The image tests that need a file made unreadable, which only Unix can do (ADR 0027): an
//! unreadable old blob keeps the pages going and the image waits for a later sync.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use wa_domain::Id;

use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::images::{IMAGE, new_image_opens, picture_on};
use super::{NEW, relock, sync};
use crate::session::follow::PAGES_DONE;
use crate::tests::PASSPHRASE;

/// Sets the mode of the file of the image in the old folder `dir`.
fn set_blob(dir: &std::path::Path, mode: u32) {
    let file = dir.join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
    fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn an_unreadable_old_blob_does_not_block_pages_and_comes_across_later() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    picture_on(&phone, "live");
    let old_blobs = phone.manager.paths.vault().join("blobs");
    set_blob(&old_blobs, 0o000);
    start(&laptop).unwrap();
    confirm(&laptop);
    sync(&phone, &cloud);
    unlock(&phone, PASSPHRASE).unwrap();
    relock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    assert!(
        phone.manager.paths.local().join(PAGES_DONE).is_file(),
        "pages came across"
    );
    assert!(!new_image_opens(&phone), "the unreadable image waits");
    set_blob(&old_blobs, 0o644);
    sync(&phone, &cloud);
    assert!(new_image_opens(&phone), "it comes across at the next sync");
}
