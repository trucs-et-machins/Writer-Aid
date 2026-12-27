//! The gate's rules about what counts as the first picture and what a listed device may do
//! during an import: a device listed during cleaning, and a removed first picture that asks again.

use wa_api::{ApiError, GetImage, ImportImage};
use wa_domain::{AttachmentRecord, AttachmentTombstone, Extra, Timestamp};

use super::Device;
use super::image_gate::{created_current, import_with_choice, old_device};
use super::image_import::{blob_count, import_now, pick, png, rewrite_record};
use crate::attachments::calls::{get, import, import_with, old_builds};
use crate::attachments::import::prepare;
use crate::error::AppError;

#[test]
fn a_device_listed_during_cleaning_does_not_lose_the_picture() {
    let (device, _words) = created_current();
    let token = pick(&device, png());
    let imported = import_with(
        &device.manager,
        &ImportImage {
            token,
            anyway: false,
        },
        |raw, report| {
            old_device(&device, "Late desk", Some("0.6.1"));
            prepare(raw, report)
        },
    )
    .expect("the check ran before the picture was taken");
    assert_eq!(blob_count(&device), 1, "the picture is written");
    get(&device.manager, &GetImage { id: imported.id }).expect("and reads back");
}

#[test]
fn a_removed_first_picture_asks_again_unless_remembered() {
    let (device, _words) = created_current();
    let first = import_now(&device);
    let removed = AttachmentRecord::Gone(Box::new(AttachmentTombstone {
        id: Some(first.id),
        deleted: Timestamp::from_millis(2),
        extra: Extra::new(),
    }));
    rewrite_record(&device, *first.id.as_bytes(), &removed);
    old_device(&device, "Old phone", Some("0.6.1"));
    assert_eq!(
        old_builds(&device.manager).expect("listed").len(),
        1,
        "asked again"
    );
    let token = pick(&device, png());
    let refused = import(
        &device.manager,
        &ImportImage {
            token: token.clone(),
            anyway: false,
        },
    )
    .expect_err("asked again");
    assert!(matches!(
        refused,
        AppError::Api(ApiError::OldDevices { devices }) if !devices.is_empty()
    ));
    import_with_choice(&device, token, true).expect("the choice passes it");
    assert_eq!(
        old_builds(&device.manager).expect("listed"),
        Vec::new(),
        "remembered now"
    );
}

#[test]
fn old_builds_without_an_open_vault_is_locked() {
    let device = Device::new(crate::fence::Fence::Dev);
    assert!(matches!(
        old_builds(&device.manager),
        Err(AppError::Api(ApiError::Locked))
    ));
}
