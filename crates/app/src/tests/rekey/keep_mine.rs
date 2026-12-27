//! "Keep only mine" (WB-38): one passphrase stays, every other is retired, and no order of
//! events can leave a vault that nothing opens.

use wa_api::{ApiError, ChangePassphrase, GetRekey, KeepOnlyMine, RekeyStatus};

use super::super::Device;
use super::super::lineage::pair;
use super::super::remote::Cloud;
use super::flow::{confirm, start};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

const LAPTOP: &str = "synthetic passphrase chosen on the laptop";
const PHONE: &str = "synthetic passphrase chosen on the phone";

fn keep(device: &Device, current: &str) -> Result<RekeyStatus, ApiError> {
    device.ask(&KeepOnlyMine {
        current: current.to_owned(),
    })
}

/// Laptop and phone on a re-keyed vault that both [`LAPTOP`] and [`PHONE`] open.
fn two_passphrases(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = pair(cloud);
    start(&laptop).unwrap();
    confirm(&laptop);
    sync(&phone, cloud);
    relock(&phone, NEW).unwrap();
    sync(&phone, cloud);
    cloud.cut_after(0);
    for (device, new) in [(&laptop, LAPTOP), (&phone, PHONE)] {
        let change = ChangePassphrase {
            current: NEW.to_owned(),
            new: new.to_owned(),
        };
        device.ask(&change).unwrap();
    }
    cloud.heal();
    for device in [&laptop, &phone, &laptop] {
        sync(device, cloud);
    }
    for device in [&laptop, &phone] {
        assert_eq!(device.ask(&GetRekey).unwrap().passphrases, 2);
    }
    (laptop, phone)
}

#[test]
fn the_other_passphrase_opens_nothing_once_every_device_synced() {
    let cloud = Cloud::default();
    let (laptop, phone) = two_passphrases(&cloud);
    let wrong = keep(&laptop, NEW);
    assert!(matches!(wrong, Err(ApiError::BadSecret)), "{wrong:?}");
    assert_eq!(laptop.ask(&GetRekey).unwrap().passphrases, 2, "unchanged");
    assert_eq!(keep(&laptop, LAPTOP).unwrap().passphrases, 1);
    sync(&laptop, &cloud);
    sync(&phone, &cloud);
    for device in [&laptop, &phone] {
        assert!(relock(device, PHONE).is_err(), "retired");
        relock(device, LAPTOP).unwrap();
    }
    let again = keep(&laptop, LAPTOP).unwrap();
    assert_eq!(again.passphrases, 1, "asking again changes nothing");
}

/// Each device keeps its own at the same moment: both stay, and the writer is never shut out.
#[test]
fn two_devices_keeping_their_own_at_once_never_lock_the_writer_out() {
    let cloud = Cloud::default();
    let (laptop, phone) = two_passphrases(&cloud);
    cloud.cut_after(0);
    keep(&laptop, LAPTOP).unwrap();
    keep(&phone, PHONE).unwrap();
    cloud.heal();
    for device in [&laptop, &phone, &laptop, &phone] {
        let status = sync(device, &cloud);
        assert_eq!(status.phase, wa_api::SyncPhase::Idle, "{status:?}");
    }
    for device in [&laptop, &phone] {
        relock(device, LAPTOP).unwrap();
        relock(device, PHONE).unwrap();
    }
}

#[test]
fn a_lone_passphrase_is_left_as_it_is() {
    let (device, _words) = Device::created();
    assert_eq!(device.ask(&GetRekey).unwrap().passphrases, 1);
    assert!(
        keep(&device, PASSPHRASE).is_ok(),
        "one alone: nothing to do"
    );
}

/// Kept on the laptop and synced, then on the phone, which had not synced: the phone's
/// passphrase was retired, so it is refused and the laptop's stays the only one.
#[test]
fn a_passphrase_another_device_retired_meanwhile_is_refused() {
    let cloud = Cloud::default();
    let (laptop, phone) = two_passphrases(&cloud);
    assert_eq!(keep(&laptop, LAPTOP).unwrap().passphrases, 1);
    phone.manager.lock().live = Some(Box::new(cloud));
    assert!(matches!(keep(&phone, PHONE), Err(ApiError::BadSecret)));
    assert_eq!(keep(&phone, LAPTOP).unwrap().passphrases, 1);
}
