//! What makes two headers the same vault, and what a header tells about itself.

use secrecy::SecretString;
use wa_domain::VaultId;

use super::sample;
use crate::header::merge::{HeaderMerge, merge_headers, same_vault};
use crate::header::v3::{PreviousKey, succeeding};
use crate::header::{Header, Profile};
use crate::hex::Hex;
use crate::kdf::KdfParams;
use crate::keys::MasterKey;

type Change = (&'static str, fn(&mut Header));

#[test]
fn headers_that_differ_in_one_part_of_their_identity_are_not_one_vault() {
    let (ours, _) = sample();
    let mut later = ours.clone();
    later.created_ms += 1;
    assert!(same_vault(&ours, &later), "the time is no identity");
    let changes: [Change; 4] = [
        ("vault id", |h| h.vault_id = VaultId::from_bytes([6; 16])),
        ("vault key", |h| h.key_check = Hex([6; 16])),
        ("profile", |h| h.profile = Profile::Real),
        ("format", |h| h.format = 3),
    ];
    for (what, change) in changes {
        let mut theirs = ours.clone();
        change(&mut theirs);
        assert!(!same_vault(&ours, &theirs), "another {what}");
        assert!(!same_vault(&theirs, &ours), "another {what}, reversed");
    }
}

#[test]
fn a_header_counts_every_passphrase_that_opens_it() {
    let (ours, master) = sample();
    let pass = SecretString::from("other");
    let theirs = ours
        .with_passphrase(&master, &pass, KdfParams::fast_insecure())
        .unwrap();
    assert_eq!(theirs.passphrases(), 1, "a change replaces the old one");
    let merged = merge_headers(&ours.to_json().unwrap(), &theirs.to_json().unwrap());
    let HeaderMerge::Both(both) = merged.unwrap() else {
        panic!("both passphrases are kept");
    };
    assert_eq!(Header::parse(&both).unwrap().passphrases(), 2);
}

#[test]
fn a_rekeyed_vault_follows_only_the_id_and_the_key_it_replaced_together() {
    let (before, old) = sample();
    let new = MasterKey::from_bytes(&[8; 32]);
    let id = VaultId::from_bytes([9; 16]);
    let header = Header::fresh_in(crate::Format::V3, id, Profile::Synthetic, &new).unwrap();
    let kept = PreviousKey::wrap(&new, &header, &before, &old).unwrap();
    let header = succeeding(header, &before, vec![kept]);
    let (old_id, old_check) = (before.vault_id(), before.key_check());
    assert!(header.follows(old_id, old_check));
    assert!(!header.follows(old_id, [6; 16]), "the id with another key");
    assert!(!header.follows(id, old_check), "the key under another id");
}
