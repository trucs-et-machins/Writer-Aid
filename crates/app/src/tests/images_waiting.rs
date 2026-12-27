//! Images the place does not take: they show as pending, through locks and restarts, until it
//! does, and never count as writes, so nothing that waits for the last write waits for them.

use wa_api::{DisconnectRemote, GetSession, MapSetImage, SyncNow, SyncPhase, SyncStatus};
use wa_domain::PageId;
use wa_sync::{Expect, Remote, RemoteEntry, RemoteError, SyncError};

use super::Device;
use super::image_gate::created_current;
use super::image_import::{import_now, pending};
use super::image_purge::{inner, map};
use super::join::{save, unlock};
use super::remote::Cloud;
use crate::fence::Fence;
use crate::tests::PASSPHRASE;

/// Syncs `device` with `cloud`, whose handle a lock or a restart dropped.
fn sync(device: &Device, cloud: &Cloud) -> SyncStatus {
    device.manager.lock().live = Some(Box::new(cloud.clone()));
    device.ask(&SyncNow).unwrap()
}

/// A place that answers every image upload with a rate limit, which reads as offline.
struct Limited(Cloud);

impl Remote for Limited {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.0.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.0.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        if wa_sync::is_blob(path) {
            return Err(SyncError::Offline("synthetic rate limit".to_owned()));
        }
        self.0.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.0.delete(path, rev)
    }
}

/// [`sync`] while the place limits image uploads.
fn sync_limited(device: &Device, cloud: &Cloud) -> SyncStatus {
    device.manager.lock().live = Some(Box::new(Limited(cloud.clone())));
    device.ask(&SyncNow).unwrap()
}

/// The status shown without a round.
fn shown(device: &Device) -> SyncStatus {
    device.ask(&GetSession).unwrap().sync.unwrap()
}

/// Imports an image and sets it on the map `page`: one no map took is cleared after a restart
/// (WB-74).
fn import_on(device: &Device, page: PageId) {
    let call = MapSetImage {
        id: page,
        base: None,
        image: import_now(device).id,
    };
    inner(device, &call).unwrap();
}

/// A device in step with a place that then refuses the image it imports for a map.
fn refused(cloud: &Cloud) -> Device {
    let (device, _words) = created_current();
    let page = map(&device, "Harbour");
    assert_eq!(cloud.link(&device).unwrap().pending, 0, "all sent");
    cloud.refuse_blobs(true);
    import_on(&device, page);
    device
}

#[test]
fn an_import_waits_until_its_files_are_in_the_place() {
    let cloud = Cloud::default();
    let (device, _words) = created_current();
    cloud.link(&device).unwrap();
    import_now(&device);
    assert_eq!(shown(&device).pending, 3, "blob, record and device file");
    let status = sync(&device, &cloud);
    assert_eq!((status.phase, status.pending), (SyncPhase::Idle, 0));
}

#[test]
fn a_refused_image_shows_as_pending_until_the_place_takes_it() {
    let cloud = Cloud::default();
    let device = refused(&cloud);
    for _ in 0..2 {
        let status = sync(&device, &cloud);
        assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
        assert_eq!(status.pending, 1, "the image alone: {status:?}");
        assert_eq!(status.failed_files.len(), 1, "and it is named");
        assert_eq!(pending(&device), 0, "no write waits for it");
    }
    save(&device, "s_lamp", "A synthetic line.");
    save(&device, "s_lamp", "A synthetic line, longer.");
    let writes = pending(&device);
    assert!(writes >= 2, "each save is a write");
    assert_eq!(shown(&device).pending, writes + 1, "and the image");
    assert_eq!(sync(&device, &cloud).pending, 1, "the page went up");
    cloud.refuse_blobs(false);
    assert_eq!(sync(&device, &cloud).pending, 0, "taken");
}

#[test]
fn a_refused_image_still_shows_after_a_restart_before_and_after_a_round() {
    let cloud = Cloud::default();
    let device = refused(&cloud);
    sync(&device, &cloud);
    let device = device.restart(Fence::Dev);
    assert_eq!(shown(&device).pending, 1, "before the first round");
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(shown(&device).pending, 1, "after the unlock");
    assert_eq!(sync(&device, &cloud).pending, 1, "after a round");
    cloud.cut_after(0);
    let offline = sync(&device, &cloud);
    assert_eq!((offline.phase, offline.pending), (SyncPhase::Offline, 1));
    cloud.heal();
    cloud.refuse_blobs(false);
    assert_eq!(sync(&device, &cloud).pending, 0, "taken");
    let device = device.restart(Fence::Dev);
    assert_eq!(shown(&device).pending, 0, "nothing waits any more");
}

#[test]
fn an_image_not_reached_is_counted_once_and_after_a_restart_too() {
    let cloud = Cloud::default();
    let (device, _words) = created_current();
    let page = map(&device, "Harbour");
    cloud.link(&device).unwrap();
    import_on(&device, page);
    let status = sync_limited(&device, &cloud);
    assert_eq!((status.phase, status.pending), (SyncPhase::Idle, 1));
    assert_eq!(pending(&device), 1, "its write still waits");
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    let after = sync_limited(&device, &cloud);
    assert_eq!(after.pending, 1, "no write, one image");
    assert_eq!(pending(&device), 0);
    assert_eq!(sync(&device, &cloud).pending, 0, "taken");
}

#[test]
fn disconnecting_forgets_the_waiting_images_and_a_new_link_counts_them_again() {
    let cloud = Cloud::default();
    let device = refused(&cloud);
    assert_eq!(sync(&device, &cloud).pending, 1);
    device.ask(&DisconnectRemote).unwrap();
    assert_eq!(device.manager.lock().sync.images_waiting, 0);
    assert_eq!(cloud.link(&device).unwrap().pending, 1);
}
