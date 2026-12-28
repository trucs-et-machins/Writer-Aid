//! Telling the envelopes of another format from this folder's own and from other files.

use super::{PAGE, key, seal};
use crate::envelope::is_other_format;
use crate::format::Format;
use crate::fsx::write_atomic;
use crate::has_foreign_objects;

#[test]
fn only_an_envelope_of_another_format_is_told_apart() {
    let own = seal(&key(7), &PAGE, b"a page").unwrap();
    for (bytes, format, other) in [
        (own.as_slice(), Format::V2, false),
        (own.as_slice(), Format::V3, true),
        (b"WAV3 a re-keyed one", Format::V2, true),
        (b"WAV9 a newer one", Format::V3, true),
        (b"no envelope at all", Format::V2, false),
        (b"", Format::V2, false),
    ] {
        let start = bytes.get(..4).unwrap_or_default();
        assert_eq!(
            is_other_format(bytes, format),
            other,
            "{start:?} in {format:?}"
        );
    }
}

#[test]
fn a_page_of_a_format_this_build_cannot_read_makes_the_folder_foreign() {
    let dir = tempfile::tempdir().unwrap();
    let page = wa_domain::PageId::from_bytes(PAGE.object);
    let path = dir.path().join("pages").join(format!("{page}.wa"));
    let vault = wa_domain::VaultId::from_bytes(PAGE.vault);
    let mut sealed = seal(&key(7), &PAGE, b"a page").unwrap();
    write_atomic(&path, &sealed).unwrap();
    assert!(!has_foreign_objects(dir.path(), vault).unwrap(), "its own");
    sealed[..4].copy_from_slice(b"WAV9");
    write_atomic(&path, &sealed).unwrap();
    assert!(has_foreign_objects(dir.path(), vault).unwrap(), "newer");
}
