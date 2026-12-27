//! Splits and merges between two devices: whatever the other one edited meanwhile, every
//! text ends up in a page outside the trash on both (ADR 0033).

use wa_api::{Binder, GetPage, MergeScenes, SplitScene, SyncNow, TreeNode, UndoScene};
use wa_domain::PageId;
use wa_workspace::demo_page_id;

use super::Device;
use super::join::{body, save, write};
use super::lineage::{pair, settle};
use super::remote::Cloud;

/// Two scenes that follow each other in one chapter of the demo.
const FIRST: &str = "s_lamp";
const HEAD: &str = "LAMP HEAD STAYS.";
const TAIL: &str = "LAMP TAIL MOVES.";
const NEXT: &str = "THE NEXT SCENE.";

fn walk(device: &Device, nodes: &[TreeNode], out: &mut Vec<(PageId, String)>) {
    for node in nodes {
        let id = node.page.id;
        out.push((id, device.ask(&GetPage { id }).unwrap().page.body));
        walk(device, &node.children, out);
    }
}

/// The text of every page in the binder, in order.
fn binder(device: &Device) -> Vec<(PageId, String)> {
    let mut found = Vec::new();
    walk(device, &device.ask(&Binder).unwrap(), &mut found);
    found
}

fn assert_all_hold(devices: [&Device; 2], texts: &[&str]) {
    for device in devices {
        let held = binder(device);
        for text in texts {
            assert!(
                held.iter().any(|(_, body)| body.contains(text)),
                "{text} is gone"
            );
        }
    }
}

/// Both devices hold the two-part scene and, right after it, another one; answers its id.
fn start(cloud: &Cloud) -> (Device, Device, PageId) {
    let (laptop, phone) = pair(cloud);
    let next = laptop.ask(&wa_api::CreatePage {
        kind: wa_domain::KindKey::new("scene").unwrap(),
        title: "Next".to_owned(),
        parent: parent(&laptop),
        after: Some(demo_page_id(FIRST)),
    });
    let next = next.unwrap();
    save(&laptop, FIRST, &format!("{HEAD}\n\n{TAIL}"));
    write(&laptop, next, NEXT);
    settle(&[&laptop, &phone]);
    (laptop, phone, next)
}

fn parent(device: &Device) -> Option<PageId> {
    let id = demo_page_id(FIRST);
    device.ask(&GetPage { id }).unwrap().page.meta.parent
}

fn split(device: &Device) -> wa_api::SceneSplit {
    let base = body(device, FIRST);
    let at = u32::try_from(base.find(TAIL).unwrap()).unwrap();
    let id = demo_page_id(FIRST);
    device.ask(&SplitScene { id, at, base }).unwrap()
}

fn merge(device: &Device, next: PageId) -> wa_api::ScenesMerged {
    let id = demo_page_id(FIRST);
    device.ask(&MergeScenes { id, next }).unwrap()
}

#[test]
fn an_edit_made_elsewhere_during_a_split_is_kept() {
    let cloud = Cloud::default();
    let (laptop, phone, _next) = start(&cloud);
    split(&laptop);
    save(&phone, FIRST, "PHONE REWROTE IT ALL.");
    settle(&[&laptop, &phone]);
    assert_all_hold([&laptop, &phone], &[HEAD, TAIL, "PHONE REWROTE IT ALL."]);
}

#[test]
fn an_edit_of_either_scene_made_elsewhere_during_a_merge_is_kept() {
    for edits_next in [true, false] {
        for phone_first in [true, false] {
            let cloud = Cloud::default();
            let (laptop, phone, next) = start(&cloud);
            merge(&laptop, next);
            let id = if edits_next {
                next
            } else {
                demo_page_id(FIRST)
            };
            write(&phone, id, "PHONE REWROTE IT ALL.");
            if phone_first {
                phone.ask(&SyncNow).unwrap();
            }
            settle(&[&laptop, &phone]);
            let texts = [HEAD, TAIL, NEXT, "PHONE REWROTE IT ALL."];
            assert_all_hold([&laptop, &phone], &texts);
        }
    }
}

#[test]
fn a_split_and_a_merge_at_the_same_time_lose_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone, next) = start(&cloud);
    split(&laptop);
    merge(&phone, next);
    settle(&[&laptop, &phone]);
    assert_all_hold([&laptop, &phone], &[HEAD, TAIL, NEXT]);
}

#[test]
fn the_other_device_gets_the_new_scene_before_the_old_one_shrinks() {
    for cut in 0..30 {
        let cloud = Cloud::default();
        let (laptop, phone, _next) = start(&cloud);
        split(&laptop);
        cloud.cut_after(cut);
        laptop.ask(&SyncNow).unwrap();
        cloud.heal();
        phone.ask(&SyncNow).unwrap();
        assert_all_hold([&laptop, &phone], &[HEAD, TAIL]);
        if !body(&phone, FIRST).contains(TAIL) {
            return;
        }
    }
    panic!("the split never arrived");
}

#[test]
fn an_undo_reaches_the_other_device() {
    let cloud = Cloud::default();
    let (laptop, phone, next) = start(&cloud);
    let before = binder(&phone);
    let undo = merge(&laptop, next).undo;
    settle(&[&laptop, &phone]);
    assert!(binder(&phone) != before, "merged there too");
    laptop.ask(&UndoScene { undo }).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        assert!(binder(device) == before, "as before, without copies");
    }
}

#[test]
fn words_typed_on_a_scene_merged_away_elsewhere_stay_in_the_binder() {
    let cloud = Cloud::default();
    let (laptop, phone, next) = start(&cloud);
    merge(&laptop, next);
    settle(&[&laptop, &phone]);
    write(&phone, next, "THE NEXT SCENE. AND ON.");
    settle(&[&laptop, &phone]);
    assert_all_hold([&laptop, &phone], &[HEAD, TAIL, "AND ON."]);
}
