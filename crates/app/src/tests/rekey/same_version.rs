//! Text in memory whose file was damaged is the same version when it is saved again (ADR 0031):
//! an unsent edit survives a sync round, and a later text of another device still wins.

use wa_api::{GetPage, PurgePage, TrashPage};
use wa_domain::Id;
use wa_vault::{ObjectKind, fsx, seal_object};
use wa_workspace::demo_page_id;

use super::super::Device;
use super::super::join::{body, save};
use super::super::lineage::{PAGE, count};
use super::super::remote::Cloud;
use super::flow::{start, three};
use super::left_out::{TEXT, page_file};
use super::{relock, sync};
use crate::tests::PASSPHRASE;

const LATER: &str = "A whole new chapter written later.";

/// Overwrites the page's file on `device`, whose vault stays open.
fn damage(device: &Device) {
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
}

#[test]
fn an_unsent_edit_of_the_last_session_survives_a_round() {
    let cloud = Cloud::default();
    let (laptop, _p, _t) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    sync(&laptop, &cloud);
    save(&laptop, PAGE, LATER);
    relock(&laptop, PASSPHRASE).unwrap();
    assert_eq!(body(&laptop, PAGE), LATER);
    damage(&laptop);
    sync(&laptop, &cloud);
    assert_eq!(body(&laptop, PAGE), LATER, "memory held it");
}

#[test]
fn the_later_text_stays_the_page_itself() {
    let cloud = Cloud::default();
    let (laptop, phone, _t) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    for d in [&laptop, &phone] {
        sync(d, &cloud);
    }
    save(&phone, PAGE, LATER);
    sync(&phone, &cloud);
    damage(&laptop);
    for d in [&laptop, &laptop, &phone, &laptop, &phone] {
        sync(d, &cloud);
    }
    for d in [&laptop, &phone] {
        assert_eq!(body(d, PAGE), LATER);
        assert_eq!(count(d, TEXT), 0, "no copy of the superseded text");
    }
}

#[test]
fn a_conflict_file_beside_a_damaged_one_does_not_stop_the_rekey() {
    let cloud = Cloud::default();
    let (laptop, _p, _t) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    sync(&laptop, &cloud);
    let whole = cloud.files()[&page_file()].clone();
    let copy = page_file().replace(".wa", " (conflicted copy).wa");
    cloud.store(&copy, &whole);
    cloud.store(&page_file(), b"damaged");
    start(&laptop).unwrap();
}

#[test]
fn a_page_of_a_newer_app_does_not_stop_the_rekey() {
    let cloud = Cloud::default();
    let (laptop, phone, _t) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    for d in [&laptop, &phone] {
        sync(d, &cloud);
    }
    let sealed = {
        let mut inner = phone.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let id = Id::<()>::from_bytes(*demo_page_id(PAGE).as_bytes());
        let plain = vault.read(ObjectKind::Page, &id).unwrap().unwrap();
        let mut record: serde_json::Value = serde_json::from_slice(&plain).unwrap();
        record["meta"]["status"] = serde_json::json!("polished");
        seal_object(
            vault,
            ObjectKind::Page,
            &id,
            &serde_json::to_vec(&record).unwrap(),
        )
        .unwrap()
    };
    cloud.store(&page_file(), &sealed);
    start(&laptop).unwrap();
}

#[test]
fn a_purge_elsewhere_wins_over_a_damaged_or_missing_file_here() {
    for gone in [false, true] {
        let cloud = Cloud::default();
        let (laptop, phone, _t) = three(&cloud);
        save(&laptop, PAGE, TEXT);
        for d in [&laptop, &phone] {
            sync(d, &cloud);
        }
        let id = demo_page_id(PAGE);
        phone.ask(&TrashPage { id }).unwrap();
        phone.ask(&PurgePage { id, seen: None }).unwrap();
        sync(&phone, &cloud);
        if gone {
            std::fs::remove_file(laptop.vault_dir().join(page_file())).unwrap();
        } else {
            damage(&laptop);
        }
        for d in [&laptop, &laptop, &phone, &laptop] {
            sync(d, &cloud);
        }
        for d in [&laptop, &phone] {
            d.ask(&GetPage { id }).unwrap_err();
            assert_eq!(count(d, TEXT), 0);
        }
    }
}

/// Purged here, marker file gone or damaged, sync on, place still holds the live page.
#[test]
fn a_purge_here_never_comes_undone() {
    for gone in [false, true] {
        let cloud = Cloud::default();
        let (laptop, phone, _t) = three(&cloud);
        save(&laptop, PAGE, TEXT);
        for d in [&laptop, &phone] {
            sync(d, &cloud);
        }
        let id = demo_page_id(PAGE);
        laptop.ask(&TrashPage { id }).unwrap();
        laptop.ask(&PurgePage { id, seen: None }).unwrap();
        if gone {
            std::fs::remove_file(laptop.vault_dir().join(page_file())).unwrap();
        } else {
            damage(&laptop);
        }
        for d in [&laptop, &laptop, &phone, &laptop] {
            sync(d, &cloud);
        }
        for d in [&laptop, &phone] {
            d.ask(&GetPage { id }).unwrap_err();
        }
    }
}
