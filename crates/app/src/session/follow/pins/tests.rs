//! The pin carry on synthetic vaults: two generations with different keys.

use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::Id;
use wa_vault::{KdfParams, ObjectKind, Profile, Vault, read_stored, seal_object, write_new_object};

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
