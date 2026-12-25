//! Pins across re-keys with several followers (ADR 0029, 10b): two followers settle to one
//! file per pin in either order, a marker removes a live pin on every device, and a pin added
//! offline before a follow reaches the new generation.

use wa_api::LockVault;
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault};

use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::pins::{LIVE, MARKER, follow, held_in_new, pin_on, place_pins, record, without_devices};
use super::{NEW, sync};

#[test]
fn two_followers_settle_to_one_file_per_pin_in_either_order() {
    for phone_first in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone, tablet) = three(&cloud);
        pin_on(&phone, LIVE, &record(LIVE, "live"));
        pin_on(&phone, MARKER, &record(MARKER, "gone"));
        for device in [&laptop, &phone, &tablet] {
            sync(device, &cloud);
        }
        lock_others(&laptop, &[&phone, &tablet]);
        start(&laptop).unwrap();
        confirm(&laptop);
        if phone_first {
            follow(&phone, &cloud);
            follow(&tablet, &cloud);
        } else {
            follow(&tablet, &cloud);
            follow(&phone, &cloud);
        }
        let settled = without_devices(&cloud);
        for device in [&phone, &tablet, &laptop] {
            sync(device, &cloud);
        }
        let names: Vec<String> = place_pins(&cloud).into_keys().collect();
        assert_eq!(names.len(), 2, "one file per pin: {names:?}");
        assert!(
            cloud.raw().keys().all(|key| !key.contains("conflict")),
            "no conflict files"
        );
        assert_eq!(
            without_devices(&cloud),
            settled,
            "a further round uploads nothing"
        );
    }
}

#[test]
fn a_marker_made_after_a_live_pin_removes_it_on_both_devices() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    pin_on(&phone, LIVE, &record(LIVE, "live"));
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud);
    follow(&tablet, &cloud);
    phone.ask(&LockVault).unwrap();
    let vault = Vault::unlock(
        &phone.manager.paths.vault(),
        &secrecy::SecretString::from(NEW.to_owned()),
    )
    .unwrap();
    let gone = record(LIVE, "gone");
    vault
        .write(ObjectKind::Pin, &Id::<()>::from_bytes(LIVE), &gone)
        .unwrap();
    drop(vault);
    unlock(&phone, NEW).unwrap();
    for _ in 0..2 {
        for device in [&phone, &tablet, &laptop] {
            sync(device, &cloud);
        }
    }
    assert_eq!(
        held_in_new(&phone, LIVE),
        Some(gone.clone()),
        "removed on the phone"
    );
    assert_eq!(
        held_in_new(&tablet, LIVE),
        Some(gone),
        "removed on the tablet"
    );
}

#[test]
fn a_pin_added_offline_before_a_follow_is_in_the_new_generation() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    let offline = record(LIVE, "live");
    pin_on(&tablet, LIVE, &offline);
    follow(&phone, &cloud);
    follow(&tablet, &cloud);
    sync(&phone, &cloud);
    sync(&phone, &cloud);
    assert_eq!(
        held_in_new(&tablet, LIVE),
        Some(offline.clone()),
        "carried by the tablet"
    );
    assert!(
        place_pins(&cloud)
            .keys()
            .any(|key| key.contains(&Id::<()>::from_bytes(LIVE).to_string())),
        "and in the place"
    );
    assert_eq!(
        held_in_new(&phone, LIVE),
        Some(offline),
        "and held by the phone"
    );
}
