//! The largest header two devices' changes may add up to.

use secrecy::SecretString;

use super::sample;
use crate::error::VaultError;
use crate::fsx::write_atomic;
use crate::header::merge::{HeaderMerge, merge_headers};
use crate::header::{Header, MAX_HEADER_LEN};
use crate::keyslot::Keyslot;
use crate::{HEADER_FILE, Vault};

/// `header` with more keyslots, until its `vault.json` is exactly `len` bytes.
pub(in crate::header) fn filled(header: &Header, len: usize) -> Header {
    let size = |sized: &Header| sized.to_json().unwrap().len();
    let mut full = header.clone();
    let mut missing = len - size(&full);
    for number in 0_u32..200 {
        let mut more = full.clone();
        more.keyslots.push(filler(&header.keyslots[0], number, 0));
        if size(&more) > len {
            break;
        }
        missing = len - size(&more);
        full = more;
    }
    for (number, slot) in (0_u32..).zip(full.keyslots.iter_mut().skip(header.keyslots.len())) {
        let wider = missing.min(3);
        *slot = filler(slot, number, wider);
        missing -= wider;
    }
    assert_eq!(size(&full), len, "filled exactly");
    full
}

/// A valid keyslot of its own whose JSON is `wider` bytes longer than the shortest.
fn filler(like: &Keyslot, number: u32, wider: usize) -> Keyslot {
    let mut json = serde_json::to_value(like).unwrap();
    json["nonce"] = format!("{number:048x}").into();
    json["kdf"]["memory_kib"] = [100, 1_000, 10_000, 100_000][wider].into();
    serde_json::from_value(json).unwrap()
}

#[test]
fn a_merged_header_may_be_as_large_as_a_vault_reads_and_no_larger() {
    let (ours, _) = sample();
    let merged = |len: usize| {
        let mut theirs = filled(&ours, len);
        theirs.keyslots.remove(0);
        merge_headers(&ours.to_json().unwrap(), &theirs.to_json().unwrap())
    };
    let HeaderMerge::Both(largest) = merged(MAX_HEADER_LEN).unwrap() else {
        panic!("both sides bring passphrases");
    };
    assert_eq!(largest.len(), MAX_HEADER_LEN);
    let dir = tempfile::tempdir().unwrap();
    write_atomic(&dir.path().join(HEADER_FILE), &largest).unwrap();
    Vault::unlock(dir.path(), &SecretString::from("pass")).unwrap();
    assert!(
        matches!(merged(MAX_HEADER_LEN + 1), Err(VaultError::BadHeader)),
        "one byte more could not be read back"
    );
}
