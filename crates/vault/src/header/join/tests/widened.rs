//! Without the key: a header takes in what another device changed, and gives up nothing.

use super::{FAST, changed, header_of, merge_header, opens, pass, rekeyed};
use crate::header::merge::HeaderMerge;
use crate::{Profile, Vault, widened};

#[test]
fn a_passphrase_set_elsewhere_opens_this_copy_too_and_none_stops() {
    let (dir, headers, _vault) = changed(&["laptop", "phone"]);
    let wide = widened(&headers[0], &headers[1]).expect("a passphrase to add");
    for name in ["laptop", "phone"] {
        assert!(opens(dir.path(), &wide, name), "{name}");
    }
    for known in [&headers[0], &headers[1], &wide] {
        assert_eq!(widened(&wide, known), None, "nothing more to add");
    }
}

#[test]
fn a_passphrase_removed_elsewhere_opens_until_a_round_with_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _words) = rekeyed(dir.path());
    let before = header_of(dir.path());
    vault.change_passphrase(&pass("new"), FAST).unwrap();
    let wide = widened(&before, &header_of(dir.path())).expect("a change to add");
    for name in ["first", "new"] {
        assert!(opens(dir.path(), &wide, name), "{name} still opens");
    }
    let HeaderMerge::Both(joined) = merge_header(&vault, &wide, &before).unwrap() else {
        panic!("the removal was kept along");
    };
    assert!(opens(dir.path(), &joined, "new"));
    assert!(!opens(dir.path(), &joined, "first"), "now it is gone");
}

#[test]
fn only_format_3_headers_of_one_vault_are_widened() {
    let (_dir, ours, _) = changed(&["laptop"]);
    let (_other, foreign, _) = changed(&["laptop"]);
    assert_eq!(widened(&ours[0], &foreign[0]), None, "another vault");
    assert_eq!(widened(&ours[0], b"{"), None, "damaged");
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _words) =
        Vault::create(dir.path(), &pass("one"), Profile::Synthetic, FAST).unwrap();
    let first = header_of(dir.path());
    vault.change_passphrase(&pass("two"), FAST).unwrap();
    assert_eq!(widened(&header_of(dir.path()), &first), None, "format 2");
}
