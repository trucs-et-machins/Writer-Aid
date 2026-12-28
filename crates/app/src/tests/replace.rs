//! Replacing across the book between two devices, through a lock and over real files:
//! whatever the other one wrote meanwhile, every text stays in a page or a snapshot (ADR 0039).

use wa_api::{
    ApiError, FindToReplace, ListSnapshots, LockVault, ReplaceTicked, ReplaceWhat, Replaced,
    RestoreSnapshot, SkipReason, SyncNow, TickedPage, UndoReplace,
};
use wa_domain::{Match, PageId};
use wa_workspace::demo_page_id;

use super::join::{body, save, unlock};
use super::lineage::{pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};

const FIRST: &str = "s_lamp";
const SECOND: &str = "s_arrival";

fn what() -> ReplaceWhat {
    ReplaceWhat {
        find: "Quillon".to_owned(),
        with: "Maeve".to_owned(),
        how: Match {
            whole_words: true,
            same_case: false,
        },
        root: None,
        wiki: true,
    }
}

/// Every place, as the writer ticks it.
fn ticked(device: &Device) -> Vec<TickedPage> {
    let list = device.ask(&FindToReplace { what: what() }).unwrap();
    let pages = list.pages.into_iter();
    pages
        .map(|page| TickedPage {
            id: page.page.id,
            seen: page.seen,
            spots: page.spots.into_iter().map(|spot| spot.at).collect(),
        })
        .collect()
}

fn run(device: &Device, pages: Vec<TickedPage>) -> Replaced {
    device
        .ask(&ReplaceTicked {
            what: what(),
            pages,
        })
        .unwrap()
}

/// Two devices holding a made-up name in two scenes.
fn start(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = pair(cloud);
    save(&laptop, FIRST, "Quillon came in.");
    save(&laptop, SECOND, "Nobody saw Quillon.");
    settle(&[&laptop, &phone]);
    (laptop, phone)
}

/// Whether a live page of `device` holds exactly `text`.
fn holds(device: &Device, text: &str) -> bool {
    let titles = device.ask(&wa_api::AllTitles).unwrap();
    let bodies = titles.into_iter().map(|entry| {
        let page = device.ask(&wa_api::GetPage { id: entry.id }).unwrap().page;
        page.body
    });
    bodies.into_iter().any(|held| held == text)
}

#[test]
fn it_reaches_the_other_device_and_so_does_the_undo() {
    let cloud = Cloud::default();
    let (laptop, phone) = start(&cloud);
    let done = run(&laptop, ticked(&laptop));
    assert_eq!((done.pages, done.skipped.len()), (2, 0), "both scenes");
    settle(&[&laptop, &phone]);
    assert_eq!(body(&phone, FIRST), "Maeve came in.");
    let undo = done.undo.unwrap();
    assert_eq!(laptop.ask(&UndoReplace { undo }).unwrap().pages, 2);
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert_eq!(body(device, FIRST), "Quillon came in.");
        assert_eq!(body(device, SECOND), "Nobody saw Quillon.");
    }
}

#[test]
fn a_page_that_sync_changed_after_the_list_is_skipped() {
    let cloud = Cloud::default();
    let (laptop, phone) = start(&cloud);
    let pages = ticked(&laptop);
    save(&phone, FIRST, "Quillon came in. The phone went on.");
    settle(&[&phone, &laptop]);
    let done = run(&laptop, pages);
    let skipped: Vec<(PageId, SkipReason)> =
        done.skipped.iter().map(|it| (it.id, it.why)).collect();
    assert_eq!(skipped, [(demo_page_id(FIRST), SkipReason::Changed)]);
    assert_eq!(
        body(&laptop, FIRST),
        "Quillon came in. The phone went on.",
        "as the phone wrote it"
    );
    assert_eq!(body(&laptop, SECOND), "Nobody saw Maeve.");
}

#[test]
fn an_edit_made_elsewhere_at_the_same_time_is_kept() {
    for phone_first in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone) = start(&cloud);
        run(&laptop, ticked(&laptop));
        save(&phone, FIRST, "Quillon came in. The phone went on.");
        if phone_first {
            phone.ask(&SyncNow).unwrap();
        }
        settle(&[&laptop, &phone]);
        for device in [&laptop, &phone] {
            assert!(holds(device, "Maeve came in."), "the replacement");
            assert!(
                holds(device, "Quillon came in. The phone went on."),
                "the edit"
            );
        }
    }
}

#[test]
fn an_undo_leaves_what_sync_brought_since() {
    let cloud = Cloud::default();
    let (laptop, phone) = start(&cloud);
    let undo = run(&laptop, ticked(&laptop)).undo.unwrap();
    settle(&[&laptop, &phone]);
    save(&phone, FIRST, "Maeve came in. The phone went on.");
    settle(&[&phone, &laptop]);
    let undone = laptop.ask(&UndoReplace { undo }).unwrap();
    assert_eq!((undone.pages, undone.left.len()), (1, 1), "one stays");
    assert_eq!(body(&laptop, FIRST), "Maeve came in. The phone went on.");
    assert_eq!(body(&laptop, SECOND), "Nobody saw Quillon.");
}

#[test]
fn a_sync_cut_short_shows_each_page_whole() {
    for cut in 0..8 {
        let cloud = Cloud::default();
        let (laptop, phone) = start(&cloud);
        run(&laptop, ticked(&laptop));
        cloud.cut_after(cut);
        laptop.ask(&SyncNow).unwrap();
        cloud.heal();
        phone.ask(&SyncNow).unwrap();
        let both = ["Quillon came in.", "Maeve came in."];
        assert!(both.contains(&body(&phone, FIRST).as_str()), "cut {cut}");
        settle(&[&laptop, &phone]);
        assert_eq!(body(&phone, FIRST), "Maeve came in.", "then it arrives");
    }
}

#[test]
fn after_a_lock_the_snapshots_are_the_way_back() {
    let cloud = Cloud::default();
    let (laptop, _phone) = start(&cloud);
    let undo = run(&laptop, ticked(&laptop)).undo.unwrap();
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    assert_eq!(body(&laptop, FIRST), "Maeve came in.", "on disk");
    assert_eq!(
        laptop.ask(&UndoReplace { undo }),
        Err(ApiError::NotFound),
        "the quick way is over"
    );
    let id = demo_page_id(FIRST);
    let taken = laptop.ask(&ListSnapshots { id }).unwrap();
    let kept = taken
        .iter()
        .find(|it| it.label.starts_with("Before replacing"))
        .unwrap();
    laptop.ask(&RestoreSnapshot { snapshot: kept.id }).unwrap();
    assert_eq!(body(&laptop, FIRST), "Quillon came in.");
}
