//! Picture states that change after the first read: a damaged blob stays damaged until a good
//! one arrives, and a sync round checks only the picture it changed.

use std::cell::Cell;

use std::collections::BTreeSet;

use serde_json::{Value, json};
use wa_api::{ApiError, GetImage};
use wa_domain::{Attachment, AttachmentRecord, Extra, Id, Timestamp};
use wa_vault::{ObjectKind, write_new_object};

use super::Device;
use super::image_gate::created_current;
use super::images_held::{file, live, relock_and_unlock};
use super::picture_facts::{call, installed_blob, junk, map, shown};
use crate::attachments::read::sha256_hex;
use crate::attachments::records::CHECKS;

/// A live picture record of `n` whose size and SHA-256 are those of `bytes`.
fn record_of(n: [u8; 16], bytes: &[u8]) -> Vec<u8> {
    let sha256 = sha256_hex(bytes);
    let picture = Attachment {
        id: Some(Id::from_bytes(n)),
        name: Some("Map".to_owned()),
        mime: "image/png".to_owned(),
        width: 1,
        height: 1,
        bytes: u64::try_from(bytes.len()).unwrap(),
        sha256,
        created: Timestamp::from_millis(0),
        extra: Extra::new(),
    };
    AttachmentRecord::Live(Box::new(picture)).write().unwrap()
}

/// Puts a sealed blob of `bytes` for picture `n` in place of what the blob file holds.
fn good_blob(device: &Device, n: [u8; 16], bytes: &[u8]) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let file = open
        .vault()
        .dir()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(n)));
    std::fs::remove_file(file).unwrap();
    write_new_object(
        open.vault(),
        ObjectKind::Blob,
        &Id::<()>::from_bytes(n),
        bytes,
    )
    .unwrap();
}

/// Sets `image` on the map `page`, which must be here.
fn set_image(device: &Device, page: &Value, n: [u8; 16]) -> Result<Value, ApiError> {
    call(
        device,
        "map.set_image",
        json!({"id": page, "base": null, "image": Id::<()>::from_bytes(n)}),
    )
}

#[test]
fn a_damaged_blob_stays_damaged_until_a_good_one_arrives() {
    let (device, _words) = created_current();
    let n = [16; 16];
    let bytes = b"picture bytes";
    file(&device, n, &record_of(n, bytes));
    junk(&device, n);
    relock_and_unlock(&device);
    let page = map(&device);
    let other = map(&device);
    set_image(&device, &page, n).unwrap();
    assert_eq!(shown(&device, &page)["state"], "here");
    let got = device.ask(&GetImage {
        id: Id::from_bytes(n),
    });
    assert!(
        matches!(got, Err(ApiError::PictureDamaged)),
        "the junk does not match"
    );
    assert_eq!(
        shown(&device, &page)["state"],
        "damaged",
        "map.get remembers it"
    );
    assert!(
        matches!(set_image(&device, &other, n), Err(ApiError::PictureDamaged)),
        "a damaged picture is not set on a map"
    );
    good_blob(&device, n, bytes);
    installed_blob(&device, n);
    assert_eq!(
        shown(&device, &page)["state"],
        "here",
        "a good blob arrived"
    );
}

#[test]
fn a_round_checks_only_the_pictures_it_changed() {
    let (device, _words) = created_current();
    let ids: Vec<[u8; 16]> = (20..25).map(|n| [n; 16]).collect();
    for id in &ids {
        file(&device, *id, &live(*id));
    }
    relock_and_unlock(&device);
    CHECKS.with(|checks| checks.set(0));
    for id in &ids {
        installed_blob(&device, *id);
    }
    let checks = CHECKS.with(Cell::get);
    assert_eq!(
        checks,
        ids.len(),
        "one check per blob, not every picture each time"
    );
}

#[test]
fn a_marked_picture_is_read_again_and_clears_when_the_file_reads() {
    let (device, _words) = created_current();
    let n = [21; 16];
    let bytes = b"picture bytes";
    file(&device, n, &record_of(n, bytes));
    junk(&device, n);
    relock_and_unlock(&device);
    let page = map(&device);
    set_image(&device, &page, n).unwrap();
    assert!(matches!(
        device.ask(&GetImage {
            id: Id::from_bytes(n)
        }),
        Err(ApiError::PictureDamaged)
    ));
    assert_eq!(shown(&device, &page)["state"], "damaged");
    good_blob(&device, n, bytes);
    device
        .ask(&GetImage {
            id: Id::from_bytes(n),
        })
        .expect("the file reads now");
    assert_eq!(
        shown(&device, &page)["state"],
        "here",
        "the read cleared the mark"
    );
}

#[test]
fn a_carry_that_rewrites_one_damaged_picture_clears_only_that_one() {
    let (device, _words) = created_current();
    let (a, b) = ([22; 16], [23; 16]);
    let bytes = b"picture bytes";
    for n in [a, b] {
        file(&device, n, &record_of(n, bytes));
        junk(&device, n);
    }
    relock_and_unlock(&device);
    let (page_a, page_b) = (map(&device), map(&device));
    for (page, n) in [(&page_a, a), (&page_b, b)] {
        set_image(&device, page, n).unwrap();
        let _refused = device.ask(&GetImage {
            id: Id::from_bytes(n),
        });
    }
    assert_eq!(shown(&device, &page_a)["state"], "damaged");
    assert_eq!(shown(&device, &page_b)["state"], "damaged");
    good_blob(&device, a, bytes);
    {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().unwrap();
        open.pass_done(1, &BTreeSet::from([a]));
    }
    assert_eq!(
        shown(&device, &page_a)["state"],
        "here",
        "the carry rewrote it"
    );
    assert_eq!(
        shown(&device, &page_b)["state"],
        "damaged",
        "the carry left it"
    );
}
