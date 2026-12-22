//! The pin carry on synthetic vaults: two generations with different keys.

use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::Id;
use wa_sync::lineage::{Dot, Lineage};
use wa_vault::{
    KdfParams, ObjectKind, Profile, Vault, read_kept, read_stored, seal_object, write_new_object,
};

use super::carry;

const LIVE: &[u8] = br#"{"state":"live","id":"00000000000000000000000001","map":"00000000000000000000000002","page":"00000000000000000000000003","x":1,"y":2,"created":1,"updated":2,"hue":"red"}"#;
const GONE: &[u8] = br#"{"state":"gone","id":"00000000000000000000000004","deleted":5}"#;
const LATER: &[u8] = br#"{"state":"later","id":"00000000000000000000000005"}"#;

fn vault_in(dir: &Path, words: &str) -> Vault {
    let pass = SecretString::from(format!("synthetic passphrase: {words}"));
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .expect("synthetic vault")
        .0
}

fn pin(n: u8) -> Id<()> {
    Id::from_bytes([n; 16])
}

/// The old generation, with one live pin, one marker and one record of a newer state.
fn old_generation(dir: &Path) -> Vault {
    let old = vault_in(dir, "old");
    write_new_object(&old, ObjectKind::Pin, &pin(1), LIVE).unwrap();
    write_new_object(&old, ObjectKind::Pin, &pin(4), GONE).unwrap();
    write_new_object(&old, ObjectKind::Pin, &pin(5), LATER).unwrap();
    old
}

fn new_generation(dir: &Path) -> Vault {
    vault_in(dir, "new")
}

#[test]
fn live_marker_and_newer_pins_are_carried_as_they_are() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = old_generation(a.path());
    let new = new_generation(b.path());
    let (old_kept, new_kept) = (a.path().join("kept"), b.path().join("kept"));
    let carried = carry(&old, &new, &old_kept, &new_kept);
    assert_eq!(carried.written, 3, "all three");
    assert_eq!(carried.pending(), 0, "none left");
    for (id, bytes) in [(1, LIVE), (4, GONE), (5, LATER)] {
        let held = read_stored(&new, ObjectKind::Pin, &pin(id)).unwrap();
        assert_eq!(
            held.map(|plain| plain.to_vec()),
            Some(bytes.to_vec()),
            "pin {id} as it was"
        );
    }
}

#[test]
fn a_second_carry_writes_nothing() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = old_generation(a.path());
    let new = new_generation(b.path());
    let (old_kept, new_kept) = (a.path().join("kept"), b.path().join("kept"));
    carry(&old, &new, &old_kept, &new_kept);
    let again = carry(&old, &new, &old_kept, &new_kept);
    assert_eq!((again.written, again.present), (0, 3), "all already there");
}

#[test]
fn a_pin_the_new_generation_holds_is_never_overwritten() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = old_generation(a.path());
    let new = new_generation(b.path());
    write_new_object(
        &new,
        ObjectKind::Pin,
        &pin(1),
        br#"{"state":"gone","id":"00000000000000000000000001","deleted":9}"#,
    )
    .unwrap();
    let (old_kept, new_kept) = (a.path().join("kept"), b.path().join("kept"));
    carry(&old, &new, &old_kept, &new_kept);
    let held = read_stored(&new, ObjectKind::Pin, &pin(1)).unwrap();
    assert!(
        held.unwrap().windows(7).any(|w| w == b"deleted"),
        "the new copy stays"
    );
}

#[test]
fn a_carry_interrupted_half_way_is_finished_by_the_next() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = old_generation(a.path());
    let new = new_generation(b.path());
    write_new_object(&new, ObjectKind::Pin, &pin(1), LIVE).unwrap();
    let (old_kept, new_kept) = (a.path().join("kept"), b.path().join("kept"));
    let first = carry(&old, &new, &old_kept, &new_kept);
    assert_eq!(
        (first.written, first.present),
        (2, 1),
        "the one already there is kept"
    );
    let second = carry(&old, &new, &old_kept, &new_kept);
    assert_eq!(
        (second.written, second.present),
        (0, 3),
        "nothing left to write"
    );
}

#[test]
fn a_pin_set_aside_in_an_older_kept_is_carried() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = vault_in(a.path(), "old");
    let new = new_generation(b.path());
    let old_kept = a.path().join("kept");
    fs::create_dir_all(&old_kept).unwrap();
    let sealed = seal_object(&old, ObjectKind::Pin, &pin(7), LIVE).unwrap();
    wa_vault::fsx::write_atomic(&old_kept.join(format!("pins-{}-stale.wa", pin(7))), &sealed)
        .unwrap();
    let new_kept = b.path().join("kept");
    let carried = carry(&old, &new, &old_kept, &new_kept);
    assert_eq!(carried.written, 1, "the set-aside pin");
    assert_eq!(
        read_stored(&new, ObjectKind::Pin, &pin(7))
            .unwrap()
            .map(|plain| plain.to_vec()),
        Some(LIVE.to_vec())
    );
}

/// A pin record of `state` for pin 1, at position `x`.
fn pin_one(state: &str, x: u8) -> Vec<u8> {
    let id = "00000000000000000000000001";
    if state == "gone" {
        return format!(r#"{{"state":"gone","id":"{id}","deleted":5}}"#).into_bytes();
    }
    format!(
        r#"{{"state":"live","id":"{id}","map":"00000000000000000000000002","page":"00000000000000000000000003","x":{x},"y":2,"created":1,"updated":2,"hue":"red"}}"#
    )
    .into_bytes()
}

/// The bytes of `plain` with a lineage stamp that builds on `parent`, when given.
fn stamped(plain: &[u8], parent: Option<&[u8]>) -> Vec<u8> {
    let mut value: serde_json::Value = serde_json::from_slice(plain).unwrap();
    let parent = parent.map(|bytes| Lineage::of(&serde_json::from_slice(bytes).unwrap()));
    Lineage::stamp(&mut value, parent.as_ref(), Dot::fresh().unwrap()).unwrap();
    serde_json::to_vec(&value).unwrap()
}

/// Pin 1 held in the new generation as `held` and in the old one as `theirs`, after a carry:
/// the pin as the new generation holds it, and the plaintexts set aside in its `kept/`.
fn meet(held: &[u8], theirs: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = vault_in(a.path(), "old");
    let new = new_generation(b.path());
    write_new_object(&old, ObjectKind::Pin, &pin(1), theirs).unwrap();
    write_new_object(&new, ObjectKind::Pin, &pin(1), held).unwrap();
    let (old_kept, new_kept) = (a.path().join("kept"), b.path().join("kept"));
    carry(&old, &new, &old_kept, &new_kept);
    let now = read_stored(&new, ObjectKind::Pin, &pin(1))
        .unwrap()
        .unwrap()
        .to_vec();
    let set_aside = super::kept_pins(&new_kept)
        .into_iter()
        .map(|(_, file)| {
            read_kept(&new, ObjectKind::Pin, &pin(1), &file)
                .unwrap()
                .unwrap()
                .to_vec()
        })
        .collect();
    (now, set_aside)
}

#[test]
fn a_marker_built_on_a_live_pin_replaces_it_and_never_the_other_way() {
    let live = stamped(&pin_one("live", 1), None);
    let marker = stamped(&pin_one("gone", 0), Some(&live));
    assert_eq!(
        meet(&live, &marker).0,
        marker,
        "the marker replaces the live pin it saw"
    );
    assert_eq!(
        meet(&marker, &live).0,
        marker,
        "a live pin older than the marker is no revival"
    );
}

#[test]
fn a_newer_move_wins_over_the_older_position_in_either_order() {
    let live = stamped(&pin_one("live", 1), None);
    let moved = stamped(&pin_one("live", 9), Some(&live));
    assert_eq!(
        meet(&live, &moved).0,
        moved,
        "the move replaces the older position"
    );
    assert_eq!(meet(&moved, &live).0, moved, "the held move stays");
}

#[test]
fn a_real_race_overwrites_nothing_and_keeps_both() {
    let (first, second) = (
        stamped(&pin_one("live", 1), None),
        stamped(&pin_one("live", 9), None),
    );
    let (now, set_aside) = meet(&first, &second);
    assert_eq!(now, first, "the held version is not overwritten");
    assert_eq!(set_aside, vec![second.clone()], "the other is kept");
    let (later, kept_too) = meet(&second, &first);
    assert_eq!(later, second, "the other order keeps its held version");
    assert_eq!(kept_too, vec![first], "and keeps the first too");
}
