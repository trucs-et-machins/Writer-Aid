//! From one place to another: a device left behind loses nothing.

use wa_api::{ConnectFolder, DisconnectRemote, MoveCheck, PrepareMove, SyncNow, SyncPhase};

use super::connect;
use super::fake::{Fake, Style};
use crate::fence::Fence;
use crate::tests::join::{body, save, unlock};
use crate::tests::lineage::PAGE;
use crate::tests::{Device, PASSPHRASE, files_under};

/// Whether a page of `device`, conflict copies included, says `wanted`.
fn holds(device: &Device, wanted: &str) -> bool {
    let hits = device.ask(&wa_api::SearchText {
        query: wanted.to_owned(),
        kinds: Vec::new(),
        limit: 10,
    });
    !hits.unwrap().is_empty()
}

#[test]
fn a_device_left_at_the_old_place_brings_its_work_along_later() {
    let folder = tempfile::tempdir().unwrap();
    let path = || ConnectFolder {
        path: folder.path().to_str().unwrap().to_owned(),
    };
    let (laptop, _words) = Device::created();
    laptop.ask(&path()).unwrap();
    let phone = Device::new(Fence::Dev);
    phone.ask(&path()).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    save(&phone, PAGE, "zanzibar from the phone");
    phone.ask(&SyncNow).unwrap();
    let check = laptop.ask(&PrepareMove).unwrap();
    assert_eq!(
        check,
        MoveCheck {
            reached: true,
            left: 0
        }
    );
    assert_eq!(
        body(&laptop, PAGE),
        "zanzibar from the phone",
        "fetched first"
    );
    laptop.ask(&DisconnectRemote).unwrap();
    let old = files_under(folder.path());
    let fake = Fake::new(Style::Nextcloud);
    connect(&laptop, &fake);
    save(&laptop, PAGE, "quokka from the laptop");
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(
        files_under(folder.path()),
        old,
        "the old place is untouched"
    );
    save(&phone, PAGE, "wombat from the phone");
    phone.ask(&SyncNow).unwrap();
    phone.ask(&DisconnectRemote).unwrap();
    connect(&phone, &fake);
    for _ in 0..3 {
        for device in [&laptop, &phone] {
            assert_eq!(device.ask(&SyncNow).unwrap().phase, SyncPhase::Idle);
        }
    }
    for device in [&laptop, &phone] {
        for text in ["quokka", "wombat"] {
            assert!(holds(device, text), "{text}");
        }
    }
}

#[test]
fn a_move_says_what_could_not_come_along() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    let id = wa_workspace::demo_page_id(PAGE);
    let path = format!("Writer Aid/v2/pages/{id}.wa");
    save(&device, PAGE, "Cannot be sent.");
    fake.server().refuse.insert(path, 507);
    let check = device.ask(&PrepareMove).unwrap();
    assert!(check.reached && check.left > 0, "{check:?}");
    let status = device.ask(&SyncNow).unwrap();
    assert_eq!(status.problem, Some(wa_api::SyncProblem::Full));
    fake.server().statuses.push_back(503);
    assert!(!device.ask(&PrepareMove).unwrap().reached, "offline");
}
