//! A second re-key against the worst a place can do (ADR 0026): two offline re-keys that
//! both switched in their own copy of a synced folder, and a round run in the window
//! after a crash, between the new copy moving in and the device switching to it.

use wa_api::{GetRekey, RekeyStep, ResumeRekey};

use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::confirm;
use super::second::{NEWER, onward, start_again};
use super::second_safety::{FIRST, rekeyed_once};
use super::{NEW, sync};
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
