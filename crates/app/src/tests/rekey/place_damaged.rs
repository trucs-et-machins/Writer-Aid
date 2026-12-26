//! A re-key and a file damaged in the sync place (WB-72): it never stops the re-key, and what
//! other devices hold comes back and converges.

use wa_api::{LockVault, RemoveOldVault};
use wa_vault::fsx;

use super::super::join::{save, unlock};
use super::super::lineage::{PAGE, count};
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::left_out::{TEXT, page_file};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

#[test]
fn a_file_damaged_in_the_place_never_stops_a_rekey() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = three(&cloud);
    cloud.store(&page_file(), b"damaged");
    save(&laptop, "maren", "One.");
    save(&laptop, "maren", "Two.");
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    start(&laptop).unwrap();
}

#[test]
fn a_file_damaged_on_both_sides_while_open_never_stops_a_rekey() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    sync(&laptop, &cloud);
    cloud.store(&page_file(), b"damaged");
    fsx::write_atomic(&laptop.vault_dir().join(page_file()), b"damaged").unwrap();
    let done = start(&laptop).unwrap();
    assert_eq!(done.left_out.pages, 0, "written again from memory");
}

#[test]
fn two_followers_with_different_versions_converge_and_lose_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    for d in [&laptop, &phone, &tablet] {
        sync(d, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    for d in [&phone, &tablet] {
        unlock(d, PASSPHRASE).unwrap();
    }
    cloud.cut_after(0);
    save(&phone, PAGE, "Phone version.");
    save(&tablet, PAGE, "Tablet version.");
    cloud.heal();
    laptop.ask(&LockVault).unwrap();
    fsx::write_atomic(&laptop.vault_dir().join(page_file()), b"damaged").unwrap();
    cloud.store(&page_file(), b"damaged");
    unlock(&laptop, PASSPHRASE).unwrap();
    laptop.manager.lock().live = Some(Box::new(cloud.clone()));
    assert_eq!(start(&laptop).unwrap().left_out.pages, 1);
    confirm(&laptop);
    for d in [&phone, &tablet] {
        sync(d, &cloud);
        relock(d, NEW).unwrap();
    }
    for _ in 0..4 {
        for d in [&phone, &tablet, &laptop] {
            sync(d, &cloud);
        }
    }
    for d in [&phone, &tablet, &laptop] {
        for t in ["Phone version.", "Tablet version."] {
            assert_eq!(count(d, t), 1, "{t}");
        }
    }
    assert!(!laptop.ask(&RemoveOldVault).unwrap().old_folder);
}
