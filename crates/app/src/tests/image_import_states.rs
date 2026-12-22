//! Picture states and the checks on read, plus the lock during cleaning: real sessions on
//! synthetic vaults. The helpers come from `image_import`.

use std::fs;

use wa_api::{ApiError, GetImage, LockVault};
use wa_domain::{AttachmentRecord, Extra, Id, STORED_MAX, Timestamp};
use wa_vault::{ObjectKind, fsx, write_new_object};

use super::Device;
use super::image_import::{blobs, import_now, pick, png, record_of, rewrite_record};
use crate::attachments::calls::{get, store_at};
use crate::attachments::import::prepare;
use crate::session::picked;

#[test]
fn a_lock_during_the_cleaning_writes_nothing() {
    let (device, _words) = Device::created();
    let token = pick(&device, png());
    let (mark, mut raw) = picked::take(&device.manager, &token).expect("taken");
    let prepared = prepare(std::mem::take(&mut *raw)).expect("cleaned");
    let folder = blobs(&device);
    device.ask(&LockVault).expect("locked");
    let late = store_at(&device.manager, mark, &prepared);
    assert!(matches!(
        late,
        Err(crate::error::AppError::Api(ApiError::Locked))
    ));
    assert_eq!(
        fs::read_dir(folder).map_or(0, Iterator::count),
        0,
        "no blob written"
    );
}

#[test]
fn a_crash_between_the_two_writes_reads_as_not_here_yet() {
    let (device, _words) = Device::created();
    let id = [7_u8; 16];
    {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().expect("open");
        write_new_object(
            open.vault(),
            ObjectKind::Blob,
            &Id::<()>::from_bytes(id),
            b"sealed",
        )
        .expect("blob written");
    }
    let asked = get(
        &device.manager,
        &GetImage {
            id: Id::from_bytes(id),
        },
    )
    .map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureNotHere)), "{asked:?}");
    let imported = import_now(&device);
    assert!(
        get(&device.manager, &GetImage { id: imported.id }).is_ok(),
        "a retry works"
    );
}

#[test]
fn bytes_that_do_not_match_the_record_are_damaged() {
    let (device, _words) = Device::created();
    let imported = import_now(&device);
    let mut record = record_of(&device, *imported.id.as_bytes());
    record.sha256 = "0".repeat(64);
    rewrite_record(
        &device,
        *imported.id.as_bytes(),
        &AttachmentRecord::Live(Box::new(record)),
    );
    let asked = get(&device.manager, &GetImage { id: imported.id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureDamaged)), "{asked:?}");
}

#[test]
fn a_record_over_the_stored_limit_is_damaged_without_a_read() {
    let (device, _words) = Device::created();
    let imported = import_now(&device);
    let mut record = record_of(&device, *imported.id.as_bytes());
    record.bytes = STORED_MAX + 1;
    rewrite_record(
        &device,
        *imported.id.as_bytes(),
        &AttachmentRecord::Live(Box::new(record)),
    );
    let asked = get(&device.manager, &GetImage { id: imported.id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureDamaged)), "{asked:?}");
}

#[test]
fn a_blob_that_does_not_open_is_damaged() {
    let (device, _words) = Device::created();
    let imported = import_now(&device);
    let name = format!("{}.wa", imported.id);
    fsx::write_atomic(&blobs(&device).join(name), b"junk").expect("overwritten");
    let asked = get(&device.manager, &GetImage { id: imported.id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureDamaged)), "{asked:?}");
}

#[test]
fn a_removed_picture_is_removed_not_damaged() {
    let (device, _words) = Device::created();
    let imported = import_now(&device);
    let marker = wa_domain::AttachmentTombstone {
        id: Some(imported.id),
        deleted: Timestamp::from_millis(9),
        extra: Extra::new(),
    };
    rewrite_record(
        &device,
        *imported.id.as_bytes(),
        &AttachmentRecord::Gone(Box::new(marker)),
    );
    let asked = get(&device.manager, &GetImage { id: imported.id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureRemoved)), "{asked:?}");
}
