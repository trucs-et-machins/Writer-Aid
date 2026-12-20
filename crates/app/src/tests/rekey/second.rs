//! A second re-key (ADR 0020, WB-37): from format 3, into a later generation whose header
//! lives in `v3/<id>/vault.json`, while the first generation's header becomes its stub.
//! Three devices follow, one of them from two generations back, and the older folders go
//! only once every device followed.

use wa_api::{ApiError, GetSession, RekeyStep, RemoveOldVault, SessionState, StartRekey};
use wa_domain::VaultId;
use wa_sync::FORMAT3_DIR;
use wa_vault::{Format, HEADER_FILE, Header, Moved, fsx};

use super::super::Device;
use super::super::join::{body, save};
use super::super::lineage::{PAGE, count, pair, settle};
use super::super::remote::Cloud;
use super::flow::{answers, confirm, lock_others, start, three};
use super::{NEW, UNSENT, relock, sync};
use crate::paths::Slot;
use crate::tests::PASSPHRASE;

/// The passphrase the second re-key sets.
pub(super) const NEWER: &str = "synthetic passphrase after the second re-key";

/// Starts a re-key from the first generation on `device`.
pub(super) fn start_again(device: &Device) -> Result<wa_api::RekeyStatus, ApiError> {
    device.ask(&StartRekey {
        current: NEW.to_owned(),
        new: NEWER.to_owned(),
    })
}

/// A locked or stale device meets a re-key, and follows with `passphrase`.
pub(super) fn follow(device: &Device, cloud: &Cloud, passphrase: &str) {
    sync(device, cloud);
    relock(device, passphrase).unwrap();
    for _ in 0..2 {
        sync(device, cloud);
    }
}

/// The later generation of the place, by the stub over the first one's header.
pub(super) fn onward(cloud: &Cloud) -> VaultId {
    let stub = &cloud.raw()[&format!("{FORMAT3_DIR}/{HEADER_FILE}")];
    let moved = Moved::parse(stub).expect("the first generation's header became its stub");
    moved.onward_id().expect("it names a later generation")
}

/// Every place path under `v3/<id>/` of the generation `id`.
fn under(cloud: &Cloud, id: &str) -> Vec<String> {
    let prefix = format!("{FORMAT3_DIR}/{id}/");
    let all = cloud.raw().into_keys();
    all.filter(|path| path.starts_with(&prefix)).collect()
}

/// Three devices on the first generation, re-keyed by the laptop; its header.
fn first_generation(cloud: &Cloud) -> (Device, Device, Device, Header) {
    let (laptop, phone, tablet) = three(cloud);
    save(&phone, PAGE, "Written on the phone before both re-keys.");
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    for device in [&phone, &tablet] {
        follow(device, cloud, NEW);
    }
    sync(&laptop, cloud);
    let first = Header::parse(&cloud.raw()[&format!("{FORMAT3_DIR}/{HEADER_FILE}")]).unwrap();
    (laptop, phone, tablet, first)
}

/// The phone re-keys again, its fingerprint unlock on; the place chains to its new vault.
fn second_generation(cloud: &Cloud, devices: [&Device; 3], first: &Header) -> VaultId {
    let [phone, laptop, tablet] = devices;
    fsx::write_atomic(&phone.manager.paths.biometric(), b"{}").unwrap();
    lock_others(phone, &[laptop, tablet]);
    let done = start_again(phone).unwrap();
    assert_eq!(done.step, RekeyStep::Words, "{done:?}");
    let second = onward(cloud);
    assert_eq!(
        phone.manager.paths.slot(),
        Slot::Later(second),
        "its own slot"
    );
    let nested = format!("{FORMAT3_DIR}/{second}/{HEADER_FILE}");
    let header = Header::parse(&cloud.raw()[&nested]).unwrap();
    assert!(
        header.follows(first.vault_id(), first.key_check()),
        "the chain"
    );
    let older = phone.manager.paths.of(Format::V3);
    assert!(!older.biometric().exists(), "fingerprint unlock is off");
    assert!(!phone.manager.paths.biometric().exists(), "and not carried");
    confirm(phone);
    second
}

#[test]
fn two_rekeys_in_a_row_with_three_devices() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet, first) = first_generation(&cloud);
    let second = second_generation(&cloud, [&phone, &laptop, &tablet], &first);
    follow(&laptop, &cloud, NEWER);
    sync(&phone, &cloud);
    let behind = answers(&phone);
    assert!(
        behind.iter().any(|(_n, _a, f)| *f == Some(false)),
        "{behind:?}"
    );
    assert!(
        phone.ask(&RemoveOldVault).is_err(),
        "refused until it follows"
    );
    follow(&tablet, &cloud, NEWER);
    sync(&phone, &cloud);
    let followed = answers(&phone);
    assert!(
        followed.iter().all(|(_n, _a, f)| *f == Some(true)),
        "{followed:?}"
    );
    assert_eq!(
        body(&tablet, PAGE),
        "Written on the phone before both re-keys."
    );
    let removed = phone.ask(&RemoveOldVault).unwrap();
    assert!(!removed.old_folder, "gone here");
    assert!(phone.manager.paths.older().is_empty(), "both older slots");
    assert!(
        under(&cloud, &first.vault_id().to_string()).is_empty(),
        "first gone"
    );
    let left: Vec<String> = cloud.files().into_keys().collect();
    assert_eq!(left, ["vault.json"], "only the stub stays in v2/");
    assert_eq!(onward(&cloud), second, "the stub stays in v3/");
    assert!(
        under(&cloud, &second.to_string()).len() > 1,
        "the vault in use stays"
    );
}

#[test]
fn a_device_that_missed_both_rekeys_follows_and_keeps_what_it_never_sent() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    cloud.cut_after(0);
    save(&phone, PAGE, UNSENT);
    cloud.heal();
    start(&laptop).unwrap();
    confirm(&laptop);
    sync(&phone, &cloud);
    assert!(
        phone.ask(&GetSession).unwrap().rekeyed.is_some(),
        "the first noticed"
    );
    start_again(&laptop).unwrap();
    confirm(&laptop);
    let before = cloud.raw();
    let status = sync(&phone, &cloud);
    assert!(
        matches!(status.phase, wa_api::SyncPhase::Error(_)),
        "{status:?}"
    );
    assert_eq!(cloud.raw(), before, "it changed nothing there");
    assert_eq!(phone.state(), SessionState::Unlocked, "it stays open");
    assert!(
        phone.ask(&GetSession).unwrap().rekeyed.is_some(),
        "and says why"
    );
    relock(&phone, PASSPHRASE).unwrap();
    assert_eq!(
        phone.manager.paths.active(),
        Format::V2,
        "the old one opens it"
    );
    let skipped = relock(&phone, NEW).unwrap_err();
    assert!(matches!(skipped, ApiError::BadSecret), "{skipped:?}");
    relock(&phone, NEWER).unwrap();
    assert_eq!(phone.manager.paths.slot(), Slot::Later(onward(&cloud)));
    for _ in 0..3 {
        sync(&phone, &cloud);
    }
    assert_eq!(
        count(&phone, UNSENT),
        1,
        "its unsent line came back as a copy"
    );
    for device in [&laptop, &phone, &laptop] {
        sync(device, &cloud);
    }
    assert_eq!(count(&laptop, UNSENT), 1, "and reached the other device");
}

#[test]
fn writes_that_reached_the_first_generation_after_the_copy_come_along() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud, NEW);
    cloud.cut_after_put("v3/*/vault.json");
    assert!(start_again(&laptop).is_err(), "copied, not switched yet");
    cloud.heal();
    let late = "A synthetic line synced into the first generation after the copy.";
    save(&phone, PAGE, late);
    sync(&phone, &cloud);
    let done = laptop.ask(&wa_api::ResumeRekey {
        new: NEWER.to_owned(),
    });
    assert_eq!(done.unwrap().step, RekeyStep::Words);
    confirm(&laptop);
    follow(&phone, &cloud, NEWER);
    for _ in 0..3 {
        for device in [&laptop, &phone] {
            sync(device, &cloud);
        }
    }
    for device in [&laptop, &phone] {
        assert_eq!(count(device, late), 1, "in the new generation, once");
    }
}
