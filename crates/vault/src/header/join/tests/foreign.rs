//! The keyed join takes nothing but format 3 headers of the unlocked vault.

use super::{changed, merge_header, rolled_back};
use crate::Vault;
use crate::error::VaultError;
use crate::header::Header;
use crate::hex::Hex;

fn refuses(vault: &Vault, ours: &[u8], theirs: &[u8], what: &str) {
    let merged = merge_header(vault, ours, theirs);
    assert!(matches!(merged, Err(VaultError::BadHeader)), "{what}");
    assert_eq!(rolled_back(vault, ours, theirs), None, "{what}");
}

#[test]
fn headers_of_another_vault_are_never_joined() {
    let (_dir, ours, vault) = changed(&["laptop", "phone"]);
    let (_other, foreign, _) = changed(&["laptop", "phone"]);
    refuses(&vault, &ours[0], &foreign[0], "theirs is of another vault");
    refuses(
        &vault,
        &foreign[0],
        &foreign[1],
        "both are of another vault",
    );
    let rekeyed_by_another = |bytes: &[u8]| {
        let mut header = Header::parse(bytes).unwrap();
        header.key_check = Hex([7; 16]);
        header.to_json().unwrap()
    };
    let [one, other] = [&ours[0], &ours[1]].map(|bytes| rekeyed_by_another(bytes));
    refuses(&vault, &one, &other, "our id with another key");
}

#[test]
fn format_2_headers_are_never_joined() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _words) = Vault::create(
        dir.path(),
        &super::pass("one"),
        crate::Profile::Synthetic,
        super::FAST,
    )
    .unwrap();
    let first = super::header_of(dir.path());
    vault
        .change_passphrase(&super::pass("two"), super::FAST)
        .unwrap();
    let second = super::header_of(dir.path());
    refuses(&vault, &second, &first, "both are format 2 of the vault");
    let text = String::from_utf8(first).unwrap();
    let third = text.replace("\"format\": 2", "\"format\": 3").into_bytes();
    assert!(Header::parse(&third).is_ok(), "the same header in format 3");
    refuses(&vault, &second, &third, "one is format 3");
    refuses(&vault, &third, &second, "the other is format 3");
}
