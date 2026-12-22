//! An image written in a generation that lost a rival re-key (ADR 0026, ADR 0027): the
//! laptop re-keys offline from the same generation as the phone, the phone's re-key wins
//! in the folder, and the laptop's image, which never synced, must reach the winner.

use secrecy::SecretString;
use wa_api::{LockVault, StartRekey, SyncPhase};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::confirm;
use super::second::{NEWER, start_again};
use super::second_safety::{FIRST, rekeyed_once};
use super::{NEW, relock, sync};

/// The raw id of the image of this test.
const IMAGE: [u8; 16] = [0x33; 16];
const BYTES: &[u8] = b"race bytes";
const META: &str = r#"{"state":"live","name":"Map"}"#;

/// Writes the image into the active generation of `device`, which opens with `pass`.
fn picture_at(device: &Device, pass: &str) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, pass);
    let object = Id::<()>::from_bytes(IMAGE);
    write_new_object(&vault, ObjectKind::Attachment, &object, META.as_bytes()).unwrap();
    write_new_object(&vault, ObjectKind::Blob, &object, BYTES).unwrap();
    drop(vault);
    unlock(device, pass).unwrap();
}

/// The active generation of a locked `device`, opened with `pass`.
fn open(device: &Device, pass: &str) -> Vault {
    let pass = SecretString::from(pass.to_owned());
    Vault::unlock(&device.manager.paths.vault(), &pass).unwrap()
}

/// What the active generation of `device` holds for the image: its bytes and metadata.
fn held(device: &Device, pass: &str) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, pass);
    let object = Id::<()>::from_bytes(IMAGE);
    let blob = read_stored(&vault, ObjectKind::Blob, &object).unwrap();
    let meta = read_stored(&vault, ObjectKind::Attachment, &object).unwrap();
    drop(vault);
    unlock(device, pass).unwrap();
    (
        blob.map(|bytes| bytes.to_vec()),
        meta.map(|bytes| bytes.to_vec()),
    )
}

#[test]
fn a_rival_loser_keeps_its_image_for_the_winners_folder() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let first = cloud.raw()[FIRST].clone();
    start_again(&phone).unwrap();
    confirm(&phone);
    let winner = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, &first);
    let mine = "the laptop's own synthetic passphrase";
    let call = StartRekey {
        current: NEW.to_owned(),
        new: mine.to_owned(),
    };
    laptop.ask(&call).unwrap();
    confirm(&laptop);
    picture_at(&laptop, mine);
    sync(&laptop, &cloud);
    cloud.store_raw(FIRST, &winner);
    let stopped = sync(&laptop, &cloud);
    let SyncPhase::Error(why) = &stopped.phase else {
        panic!("it must stop: {stopped:?}");
    };
    assert!(why.contains("first"), "{why}");
    relock(&laptop, NEWER).unwrap();
    for _ in 0..3 {
        sync(&laptop, &cloud);
    }
    let (blob, meta) = held(&laptop, NEWER);
    assert_eq!(blob.as_deref(), Some(BYTES), "the bytes reached the winner");
    assert!(meta.is_some(), "and so did the metadata");
}
