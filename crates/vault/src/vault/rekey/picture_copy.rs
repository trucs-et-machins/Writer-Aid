//! What a re-key copies of a picture (ADR 0027): a gone marker, an emptied blob, a live record
//! and its full blob all arrive in the new folder, each as it was, and open with the new key.

use std::path::Path;

use wa_domain::Id;

use super::super::Vault;
use super::super::blob::{empty_blob, write_new_object};
use super::rekey_report;
use super::tests::{FAST, NEW, pass, written};
use crate::envelope::ObjectKind;

/// The picture whose marker was written and whose blob was emptied.
const PURGED: [u8; 16] = [7; 16];
/// The picture that stays.
const KEPT: [u8; 16] = [8; 16];
/// The gone marker of [`PURGED`].
const GONE: &[u8] = b"{\"state\":\"gone\"}";
/// The live record of [`KEPT`].
const LIVE: &[u8] = b"{\"state\":\"live\"}";
/// The bytes of the blob of [`KEPT`].
const BYTES: &[u8] = b"picture bytes";

/// `dir/v2` with a purged picture (marker, emptied blob) and a kept one (record, blob).
fn pictures(dir: &Path) -> Vault {
    let old = written(dir);
    let purged = Id::<()>::from_bytes(PURGED);
    let kept = Id::<()>::from_bytes(KEPT);
    old.write(ObjectKind::Attachment, &purged, GONE).unwrap();
    write_new_object(&old, ObjectKind::Blob, &purged, b"purged bytes").unwrap();
    empty_blob(&old, &purged).unwrap();
    old.write(ObjectKind::Attachment, &kept, LIVE).unwrap();
    write_new_object(&old, ObjectKind::Blob, &kept, BYTES).unwrap();
    old
}

/// The plaintext of object `kind` `raw` in `vault`, if it is there.
fn held(vault: &Vault, kind: ObjectKind, raw: [u8; 16]) -> Option<Vec<u8>> {
    vault
        .read(kind, &Id::<()>::from_bytes(raw))
        .unwrap()
        .map(|bytes| bytes.to_vec())
}

#[test]
fn a_re_key_copies_a_gone_marker_an_emptied_blob_a_live_record_and_its_blob() {
    let dir = tempfile::tempdir().unwrap();
    let old = pictures(dir.path());
    let done = rekey_report(&old, &dir.path().join("v3"), &pass(NEW), FAST).unwrap();
    assert!(
        done.skipped.is_empty(),
        "nothing is damaged, so nothing is skipped"
    );
    assert_eq!(
        held(&done.vault, ObjectKind::Attachment, PURGED),
        Some(GONE.to_vec()),
        "the gone marker arrives as it was"
    );
    assert_eq!(
        held(&done.vault, ObjectKind::Blob, PURGED),
        Some(Vec::new()),
        "the emptied blob arrives, still empty"
    );
    assert_eq!(
        held(&done.vault, ObjectKind::Attachment, KEPT),
        Some(LIVE.to_vec()),
        "the live record arrives as it was"
    );
    assert_eq!(
        held(&done.vault, ObjectKind::Blob, KEPT),
        Some(BYTES.to_vec()),
        "the full blob arrives with its content"
    );
}
