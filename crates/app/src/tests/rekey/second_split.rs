//! A second re-key against the worst a place can do (ADR 0026): two offline re-keys that
//! both switched in their own copy of a synced folder, and a round run in the window
//! after a crash, between the new copy moving in and the device switching to it.

use wa_api::{GetRekey, GetSession, RekeyStep, ResumeRekey, StartRekey, SyncPhase};

use super::super::join::{save, unlock};
use super::super::lineage::{PAGE, count};
use super::super::remote::Cloud;
use super::flow::confirm;
use super::second::{NEWER, onward, start_again};
use super::second_safety::{FIRST, rekeyed_once};
use super::{NEW, relock, sync};
use crate::fence::Fence;
use crate::paths::Slot;

#[test]
fn a_round_after_a_crash_never_drops_the_header_of_the_new_copy() {
    let cloud = Cloud::default();
    let (laptop, _phone) = rekeyed_once(&cloud);
    assert_eq!(start_again(&laptop).unwrap().step, RekeyStep::Words);
    let second = onward(&cloud);
    laptop.manager.paths.activate(&Slot::V3).unwrap();
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, NEW).unwrap();
    assert_eq!(laptop.manager.paths.slot(), Slot::V3, "the crash window");
    let stub = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, b"{}");
    sync(&laptop, &cloud);
    let copy = laptop.manager.paths.at(Slot::Later(second)).vault();
    assert!(
        copy.join("vault.json").is_file(),
        "the new copy's header stays"
    );
    cloud.store_raw(FIRST, &stub);
    let status = laptop.ask(&GetRekey).unwrap();
    assert_eq!(status.step, RekeyStep::Finishing, "{status:?}");
    let done = laptop.ask(&ResumeRekey {
        new: NEWER.to_owned(),
    });
    assert_eq!(done.unwrap().step, RekeyStep::Words);
    confirm(&laptop);
    assert_eq!(laptop.manager.paths.slot(), Slot::Later(second));
}

#[test]
fn of_two_offline_second_rekeys_the_one_the_folder_kept_wins_and_the_other_follows() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let first = cloud.raw()[FIRST].clone();
    start_again(&phone).unwrap();
    confirm(&phone);
    let kept = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, &first);
    let mine = "the laptop's own synthetic passphrase";
    let call = StartRekey {
        current: NEW.to_owned(),
        new: mine.to_owned(),
    };
    assert_eq!(
        laptop.ask(&call).unwrap().step,
        RekeyStep::Words,
        "its copy"
    );
    confirm(&laptop);
    let lost = "Written on the laptop, in the re-key the folder did not keep.";
    save(&laptop, PAGE, lost);
    sync(&laptop, &cloud);
    cloud.store_raw(FIRST, &kept);
    let before = cloud.raw();
    let status = sync(&laptop, &cloud);
    let SyncPhase::Error(why) = &status.phase else {
        panic!("it must stop: {status:?}");
    };
    assert!(why.contains("first"), "{why}");
    assert_eq!(cloud.raw(), before, "nothing more went into its folder");
    assert!(
        laptop.ask(&GetSession).unwrap().rekeyed.is_some(),
        "it says why"
    );
    relock(&laptop, NEWER).unwrap();
    assert_eq!(
        laptop.manager.paths.slot(),
        Slot::Later(onward(&cloud)),
        "the winner"
    );
    for _ in 0..3 {
        sync(&laptop, &cloud);
    }
    assert_eq!(count(&laptop, lost), 1, "its write came along as a copy");
    for device in [&phone, &laptop, &phone] {
        sync(device, &cloud);
    }
    assert_eq!(count(&phone, lost), 1, "and reached the winner's device");
}
