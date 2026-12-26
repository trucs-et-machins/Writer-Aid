//! Pictures and what is still owed from an older key generation (WB-71): none is purged while a
//! page that may name it is still to come, and none waits for ever.

use wa_api::{
    ApiError, ConfirmRemoveOldVault, DiscardImage, LockVault, RemoveOldRefusal, RemoveOldVault,
};
use wa_vault::fsx;

use super::super::image_purge::{image, inner, readable, store};
use super::super::join::unlock;
use super::flow::{confirm, start};
use super::left_out::{alone, page_file};
use super::{NEW, relock};
use crate::attachments::queue::{FILE, PurgeQueue};

#[test]
fn release_without_sync_waits_for_owed_pages() {
    let device = alone();
    store(&device, 44);
    start(&device).unwrap();
    confirm(&device);
    let local = device.manager.paths.local();
    fsx::write_atomic(&local.join("stale.json"), b"unreadable note").unwrap();
    inner(&device, &DiscardImage { id: image(44) }).unwrap();
    assert!(readable(&device, 44), "an owed page may name it");
}

#[test]
fn release_keeps_a_picture_not_here_yet_in_the_queue() {
    let device = alone();
    let local = device.manager.paths.local();
    {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().unwrap();
        open.purges.add([[45; 16]]);
    }
    fsx::write_atomic(&local.join("stale.json"), b"x").unwrap();
    fsx::write_atomic(&local.join("stale-pages.done"), b"").unwrap();
    store(&device, 46);
    inner(&device, &DiscardImage { id: image(46) }).unwrap();
    let waiting = PurgeQueue::load(local.join(FILE)).waiting();
    assert!(waiting.contains(&[45; 16]), "it may still come over");
}

#[test]
fn a_restored_page_leaves_nothing_that_blocks_picture_purges() {
    let device = alone();
    store(&device, 48);
    start(&device).unwrap();
    confirm(&device);
    device.ask(&LockVault).unwrap();
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
    unlock(&device, NEW).unwrap();
    let refused = device.ask(&RemoveOldVault).unwrap_err();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) = refused else {
        panic!("listed: {refused:?}");
    };
    let acknowledge = vec![images[0].id.clone()];
    device.ask(&ConfirmRemoveOldVault { acknowledge }).unwrap();
    relock(&device, NEW).unwrap();
    inner(&device, &DiscardImage { id: image(48) }).unwrap();
    assert!(!readable(&device, 48), "waits for ever");
}
