//! The join, with and without the key, up to the largest header a vault reads.

use super::{header_of, merge_header, opens, rekeyed};
use crate::error::VaultError;
use crate::header::merge::HeaderMerge;
use crate::header::tests::filled;
use crate::header::{Header, MAX_HEADER_LEN};
use crate::widened;

#[test]
fn a_joined_header_may_be_as_large_as_a_vault_reads_and_no_larger() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, _words) = rekeyed(dir.path());
    let ours = header_of(dir.path());
    let theirs = |len: usize| {
        let mut rest = filled(&Header::parse(&ours).unwrap(), len);
        rest.keyslots.remove(0);
        rest.to_json().unwrap()
    };
    let (fits, too_large) = (theirs(MAX_HEADER_LEN), theirs(MAX_HEADER_LEN + 1));
    let HeaderMerge::Both(joined) = merge_header(&vault, &ours, &fits).unwrap() else {
        panic!("both sides bring passphrases");
    };
    let wide = widened(&ours, &fits).expect("the largest still fits");
    for largest in [joined, wide] {
        assert_eq!(largest.len(), MAX_HEADER_LEN);
        assert!(opens(dir.path(), &largest, "first"), "and is read back");
    }
    let refused = merge_header(&vault, &ours, &too_large);
    assert!(
        matches!(refused, Err(VaultError::BadHeader)),
        "with the key"
    );
    assert_eq!(widened(&ours, &too_large), None, "without the key");
}
