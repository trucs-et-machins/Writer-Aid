//! Old metadata that cannot be opened, for an image that exists on one device only (point 6
//! of the PR 88 fix list): the blob alone cannot be carried, so remove-old lists the image for
//! confirmation instead of refusing for ever.

use std::fs;

use wa_api::{ApiError, ConfirmRemoveOldVault, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;

use super::super::remote::Cloud;
use super::images::{IMAGE, rekeyed, without_sync_place};

#[test]
fn an_image_whose_old_metadata_cannot_open_is_listed_not_refused_for_ever() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    without_sync_place(&laptop);
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    let old = laptop.manager.paths.older()[0].vault();
    wa_vault::fsx::write_atomic(&old.join("attachments").join(&name), b"damaged metadata").unwrap();
    let vault = laptop.manager.paths.vault();
    fs::remove_file(vault.join("attachments").join(&name)).unwrap();
    fs::remove_file(vault.join("blobs").join(&name)).unwrap();
    let id = Id::<()>::from_bytes(IMAGE).to_string();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) =
        laptop.ask(&RemoveOldVault).unwrap_err()
    else {
        panic!("an image whose old metadata cannot open is lost, to be confirmed");
    };
    assert_eq!(
        images.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        [id.as_str()]
    );
    let removed = laptop
        .ask(&ConfirmRemoveOldVault {
            acknowledge: vec![id],
        })
        .unwrap();
    assert!(!removed.old_folder);
}
