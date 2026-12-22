//! A damaged image on the device that re-keys is left out of the new folder, and the reply to
//! the start counts it (point 2 of the PR 88 fix list); the re-key itself goes on.

use wa_domain::Id;

use super::super::remote::Cloud;
use super::flow::{lock_others, start, three};
use super::images::{IMAGE, picture_on};
use super::sync;

#[test]
fn a_damaged_image_is_left_out_and_the_start_reply_counts_it() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    picture_on(&laptop, "live");
    let blob = laptop
        .manager
        .paths
        .vault()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
    wa_vault::fsx::write_atomic(&blob, b"damaged").unwrap();
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    let status = start(&laptop).unwrap();
    assert_eq!(
        status.skipped_images, 1,
        "the reply counts the image left out"
    );
}
