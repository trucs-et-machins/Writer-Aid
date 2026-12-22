//! Picture states, the checks on read, the lock and the sync count during an import: real
//! sessions on synthetic vaults. The helpers come from `image_import`.

use std::fs;
use std::sync::mpsc;

use wa_api::{ApiError, CreateVault, FORGET_WORD, ForgetVault, GetImage, ImportImage, LockVault};
use wa_domain::{Attachment, AttachmentRecord, Extra, Id, Timestamp};
use wa_vault::{ObjectKind, fsx, write_new_object};

use super::Device;
use super::image_import::{blobs, import_now, pending, pick, png, record_of, rewrite_record};
use super::join::{body, save, unlock};
use crate::attachments::calls::{get, import_with, store_at};
use crate::attachments::import::{Prepared, prepare};
use crate::attachments::read::sha256_hex;
use crate::error::AppError;
use crate::session::picked;
use crate::tests::PASSPHRASE;

/// A fresh id and the time for a picture file.
fn new_file() -> (Id<()>, Timestamp) {
    (
        Id::<()>::random().expect("random"),
        Timestamp::from_millis(0),
    )
}

/// Picks a picture in `device` and cleans it, keeping the mark of the open vault.
fn cleaned_with_mark(device: &Device) -> (u64, Prepared) {
    let token = pick(device, png());
    let (mark, raw) = picked::take(&device.manager, &token).expect("taken");
    (mark, prepare(raw).expect("cleaned"))
}

/// How many picture records the open vault holds.
fn records_held(device: &Device) -> usize {
    let mut inner = device.manager.lock();
    inner.session.unlocked_mut().expect("open").images.len()
}

#[test]
fn a_lock_during_the_cleaning_writes_nothing() {
    let (device, _words) = super::image_gate::created_current();
    let (mark, prepared) = cleaned_with_mark(&device);
    let folder = blobs(&device);
    device.ask(&LockVault).expect("locked");
    let late = store_at(&device.manager, mark, &prepared, new_file(), false);
    assert!(matches!(late, Err(AppError::Api(ApiError::Locked))));
    assert_eq!(
        fs::read_dir(folder).map_or(0, Iterator::count),
        0,
        "no blob written"
    );
}

#[test]
fn a_mark_from_before_a_relock_writes_nothing() {
    let (device, _words) = super::image_gate::created_current();
    let (mark, prepared) = cleaned_with_mark(&device);
    device.ask(&LockVault).expect("locked");
    unlock(&device, PASSPHRASE).expect("unlocked again");
    let folder = blobs(&device);
    let late = store_at(&device.manager, mark, &prepared, new_file(), false);
    assert!(matches!(late, Err(AppError::Api(ApiError::Locked))));
    assert_eq!(fs::read_dir(folder).map_or(0, Iterator::count), 0);
    assert_eq!(records_held(&device), 0, "no record");
}

#[test]
fn a_mark_from_before_another_vault_opened_writes_nothing_there() {
    let (device, _words) = super::image_gate::created_current();
    let (mark, prepared) = cleaned_with_mark(&device);
    device
        .ask(&ForgetVault {
            confirm: FORGET_WORD.to_owned(),
            lose_unsynced: true,
        })
        .expect("forgets");
    device
        .ask(&CreateVault {
            passphrase: PASSPHRASE.to_owned(),
        })
        .expect("creates another vault");
    let folder = blobs(&device);
    let late = store_at(&device.manager, mark, &prepared, new_file(), false);
    assert!(matches!(late, Err(AppError::Api(ApiError::Locked))));
    assert_eq!(
        fs::read_dir(folder).map_or(0, Iterator::count),
        0,
        "no blob"
    );
    assert_eq!(records_held(&device), 0, "no record");
}

#[test]
fn a_crash_between_the_two_writes_reads_as_not_here_yet() {
    let (device, _words) = super::image_gate::created_current();
    let (mark, prepared) = cleaned_with_mark(&device);
    let (id, now) = new_file();
    {
        // A file already under this id makes the record write refuse, after the blob is written.
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().expect("open");
        open.vault()
            .write(ObjectKind::Attachment, &id, b"junk")
            .expect("junk record");
    }
    let before = pending(&device);
    store_at(&device.manager, mark, &prepared, (id, now), false)
        .expect_err("the record is refused");
    assert_eq!(
        pending(&device),
        before + 1,
        "the blob is one pending write"
    );
    let asked = get(&device.manager, &GetImage { id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureNotHere)), "{asked:?}");
    let imported = import_now(&device);
    assert!(
        get(&device.manager, &GetImage { id: imported.id }).is_ok(),
        "a retry works"
    );
}

#[test]
fn a_text_save_goes_through_while_a_picture_is_cleaned() {
    const TEXT: &str = "written while the picture is cleaned";
    let (device, _words) = super::image_gate::created_current();
    let token = pick(&device, png());
    let (started_tx, started_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (saved_tx, saved_rx) = mpsc::channel::<()>();
    let manager = &device.manager;
    let device_ref = &device;
    let (imported, during) = std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            import_with(
                manager,
                &ImportImage {
                    token,
                    anyway: false,
                },
                |raw| {
                    started_tx.send(()).expect("told");
                    go_rx.recv().expect("released");
                    prepare(raw)
                },
            )
        });
        started_rx.recv().expect("cleaning started");
        scope.spawn(move || {
            save(device_ref, "s_lamp", TEXT);
            saved_tx.send(()).expect("reported");
        });
        // The wait only bounds a failure: a save that waits for the cleaning never arrives.
        let during = saved_rx
            .recv_timeout(std::time::Duration::from_secs(30))
            .is_ok();
        go_tx.send(()).expect("released");
        (worker.join().expect("the import did not panic"), during)
    });
    assert!(
        during,
        "the text save went through while the picture was cleaned"
    );
    imported.expect("imported");
    assert_eq!(body(&device, "s_lamp"), TEXT);
}

#[test]
fn a_blob_over_the_stored_limit_is_refused_before_it_is_read() {
    let (device, _words) = super::image_gate::created_current();
    let content = vec![7_u8; 9 * 1024 * 1024];
    let id = Id::<()>::random().expect("random");
    {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().expect("open");
        write_new_object(open.vault(), ObjectKind::Blob, &id, &content).expect("blob written");
    }
    let picture = Attachment {
        id: Some(id),
        name: Some("Big".to_owned()),
        mime: "image/png".to_owned(),
        width: 1,
        height: 1,
        bytes: u64::try_from(content.len()).expect("fits"),
        sha256: sha256_hex(&content),
        created: Timestamp::from_millis(0),
        extra: Extra::new(),
    };
    rewrite_record(
        &device,
        *id.as_bytes(),
        &AttachmentRecord::Live(Box::new(picture)),
    );
    let asked = get(&device.manager, &GetImage { id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureDamaged)), "{asked:?}");
}

#[test]
fn bytes_that_do_not_match_the_record_are_damaged() {
    let (device, _words) = super::image_gate::created_current();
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
fn a_blob_that_does_not_open_is_damaged() {
    let (device, _words) = super::image_gate::created_current();
    let imported = import_now(&device);
    let name = format!("{}.wa", imported.id);
    fsx::write_atomic(&blobs(&device).join(name), b"junk").expect("overwritten");
    let asked = get(&device.manager, &GetImage { id: imported.id }).map_err(ApiError::from);
    assert!(matches!(asked, Err(ApiError::PictureDamaged)), "{asked:?}");
}

#[test]
fn a_removed_picture_is_removed_not_damaged() {
    let (device, _words) = super::image_gate::created_current();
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
