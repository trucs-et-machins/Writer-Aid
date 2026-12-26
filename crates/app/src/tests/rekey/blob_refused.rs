//! An image blob the place refuses does not stop a re-key (point 13 of the PR 88 fix list):
//! the device copies it into its new generation, and remove-old waits until the place takes it.

use wa_api::{ApiError, ImportImage, RemoveOldRefusal, RemoveOldVault};

use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::images::{new_image_opens, picture_on};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;
use crate::tests::image_import::{pick, png};

#[test]
fn an_import_the_place_refuses_shows_as_pending_and_does_not_stop_the_re_key() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    cloud.refuse_blobs(true);
    let token = pick(&laptop, png());
    let anyway = true;
    laptop.ask(&ImportImage { token, anyway }).unwrap();
    assert_eq!(sync(&laptop, &cloud).pending, 1, "the image waits");
    start(&laptop).unwrap();
}

#[test]
fn a_blob_the_place_refuses_does_not_stop_the_re_key() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    picture_on(&laptop, "live");
    cloud.refuse_blobs(true);
    sync(&laptop, &cloud);
    start(&laptop).unwrap();
    confirm(&laptop);
    assert!(
        new_image_opens(&laptop),
        "the image was copied into the new folder"
    );
    for device in [&phone, &tablet] {
        sync(device, &cloud);
        unlock(device, PASSPHRASE).unwrap();
        relock(device, NEW).unwrap();
        sync(device, &cloud);
        sync(device, &cloud);
    }
    sync(&laptop, &cloud);
    let ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count }) =
        laptop.ask(&RemoveOldVault).unwrap_err()
    else {
        panic!("the place does not hold the image yet: remove-old waits");
    };
    assert_eq!(count, 1);
    cloud.refuse_blobs(false);
    sync(&laptop, &cloud);
    laptop.ask(&RemoveOldVault).unwrap();
}
