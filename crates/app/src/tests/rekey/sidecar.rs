//! Removing the old folder takes the blob hashes of each older slot with it
//! (`rekey::old::remove_here`), beside the sync state they belong to.

use wa_api::RemoveOldVault;

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

/// A device that has followed the re-key, as in the end-to-end flow test.
fn follow(device: &Device, cloud: &Cloud) {
    sync(device, cloud);
    unlock(device, PASSPHRASE).unwrap();
    relock(device, NEW).unwrap();
    sync(device, cloud);
    sync(device, cloud);
}

#[test]
fn removing_the_old_folder_takes_each_older_slots_blob_hashes_with_it() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    for device in [&phone, &tablet] {
        follow(device, &cloud);
    }
    sync(&laptop, &cloud);
    let older = laptop.manager.paths.older();
    assert!(!older.is_empty(), "an older generation is here");
    let caches: Vec<_> = older
        .iter()
        .map(|slot| wa_sync::blob_cache_path(slot.sync_state()))
        .collect();
    for cache in &caches {
        wa_vault::fsx::write_atomic(cache, b"{}").unwrap();
    }
    laptop.ask(&RemoveOldVault).unwrap();
    for cache in &caches {
        assert!(!cache.exists(), "{} is gone", cache.display());
    }
}
