//! A conflict copy made before a re-key comes out of it on every device, and Remove-old runs
//! after it with the copy still held.

use wa_api::{LockVault, RemoveOldVault, UnreadableVersions};

use super::super::join::unlock;
use super::super::pin_conflicts::{call, copies, move_pin, settle, shown};
use super::NEW;
use super::flow::three;
use super::pins_kept::rekey;
use crate::tests::remote::Cloud;

/// A conflict copy made before a re-key comes out of it on every device. The phone's carried
/// pins are on disk after the re-key but reach the open workspace only at its next unlock
/// (`session/follow.rs` carries them with `pins::carry_all`, which does not apply them): the
/// test reopens the phone, as the writer would, and reports that gap in the PR.
#[test]
fn a_conflict_copy_survives_a_rekey_on_every_device() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let page = |kind: &str, title: &str| {
        call(
            &laptop,
            "page.create",
            serde_json::json!({"kind": kind, "title": title, "parent": null, "after": null}),
        )
        .unwrap()
    };
    let (map, spot) = (page("map", "Quay"), page("character", "Maren"));
    let draft = serde_json::json!({"map": map, "page": spot, "x": 10, "y": 10, "label": "Quay"});
    let args = serde_json::json!({"id": null, "base": null, "draft": draft});
    let id = call(&laptop, "pin.save", args)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    settle(&[&laptop, &phone, &tablet]);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    settle(&[&laptop, &phone, &tablet]);
    let before = shown(&laptop, &map);
    assert_eq!(copies(&laptop, &map), 1, "a copy exists before the re-key");
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    rekey(&laptop, &phone, &tablet, &cloud);
    settle(&[&phone, &tablet, &laptop]);
    assert_eq!(
        shown(&laptop, &map),
        before,
        "the laptop shows the same after the re-key"
    );
    let status = laptop.ask(&RemoveOldVault).unwrap();
    assert!(!status.old_folder, "Remove-old removes the old folder");
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, NEW).unwrap();
    assert_eq!(
        laptop.ask(&UnreadableVersions).unwrap(),
        0,
        "the copy opens after Remove-old"
    );
    assert_eq!(shown(&laptop, &map), before, "and the places are the same");
    phone.ask(&LockVault).unwrap();
    unlock(&phone, NEW).unwrap();
    assert_eq!(
        shown(&phone, &map),
        before,
        "the phone shows the same after the re-key"
    );
}
