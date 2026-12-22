//! A local I/O error on an image blob, unlike a refusal, stops the re-key before the switch:
//! the old generation stays in use and the place gets no new header.

use super::super::remote::Cloud;
use super::flow::{lock_others, start, three};
use super::images::picture_on;
use super::sync;

#[test]
fn an_io_error_on_a_blob_stops_the_re_key_before_the_switch() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    picture_on(&laptop, "live");
    cloud.fail_blob_uploads_with_io(true);
    sync(&laptop, &cloud);
    let slot = laptop.manager.paths.slot();
    let before = cloud.raw();
    assert!(
        start(&laptop).is_err(),
        "an I/O error on a blob stops the re-key"
    );
    assert_eq!(
        laptop.manager.paths.slot(),
        slot,
        "the old generation stays in use"
    );
    let headers: Vec<_> = cloud
        .raw()
        .into_keys()
        .filter(|path| path.ends_with("vault.json") && !before.contains_key(path))
        .collect();
    assert!(
        headers.is_empty(),
        "no new header reached the place: {headers:?}"
    );
}
