//! Round trips, padding steps, size limits and the stored key's bytes.

use wa_domain::PageId;

use super::{opens, page, sealed_text, vault};
use crate::VaultError;
use crate::inbox::{
    HEADER_LEN, INBOX_CONTENT_MAX, INBOX_KEY_LEN, INBOX_SEALED_MAX, InboxKey, TAG_LEN,
};
use crate::padding::padded_len;

/// Sealed size of a payload whose padded plaintext is `padded` bytes.
const fn sealed_size(padded: usize) -> usize {
    HEADER_LEN + padded + TAG_LEN
}

#[test]
fn a_capture_sealed_with_the_stored_key_opens_in_its_vault_only() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ours, other) = (vault(here.path()), vault(there.path()));
    let stored = InboxKey::of(&ours).unwrap().to_bytes();
    assert_eq!(stored.len(), INBOX_KEY_LEN, "fixed length");
    let key = InboxKey::from_bytes(&stored).unwrap();
    let id = PageId::from_bytes([7; 16]);
    let sealed = key.seal(&id, b"an idea").unwrap();
    assert_eq!(opens(&ours, 7, &sealed).unwrap().as_slice(), b"an idea");
    assert!(
        matches!(opens(&other, 7, &sealed), Err(VaultError::Damaged)),
        "another vault"
    );
    assert!(
        matches!(opens(&ours, 8, &sealed), Err(VaultError::Damaged)),
        "another id"
    );
}

#[test]
fn two_seals_of_the_same_text_differ_and_both_open() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let (first, second) = (sealed_text(&key, 1, b"same"), sealed_text(&key, 1, b"same"));
    assert_ne!(first, second, "a fresh ephemeral key per capture");
    assert_eq!(opens(&vault, 1, &first).unwrap(), b"same");
    assert_eq!(opens(&vault, 1, &second).unwrap(), b"same");
}

#[test]
fn an_empty_payload_round_trips_at_the_floor() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let sealed = sealed_text(&key, 2, b"");
    assert_eq!(sealed.len(), sealed_size(4096), "padded to the floor");
    assert_eq!(opens(&vault, 2, &sealed).unwrap(), Vec::<u8>::new());
}

#[test]
fn padding_steps_are_exact() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    assert_eq!(
        sealed_text(&key, 3, &[1; 4092]).len(),
        sealed_size(4096),
        "4092 fills the floor"
    );
    assert_eq!(
        sealed_text(&key, 3, &[1; 4093]).len(),
        sealed_size(4352),
        "4093 takes the next step"
    );
    let long = sealed_text(&key, 3, &[9; 4093]);
    assert_eq!(opens(&vault, 3, &long).unwrap(), vec![9; 4093]);
}

#[test]
fn content_max_is_accepted_and_one_more_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let id: PageId = page(4);
    let largest = vec![0x5A; INBOX_CONTENT_MAX];
    let sealed = key.seal(&id, &largest).unwrap();
    assert!(sealed.len() <= INBOX_SEALED_MAX, "within the file limit");
    assert_eq!(opens(&vault, 4, &sealed).unwrap(), largest);
    assert!(
        matches!(
            key.seal(&id, &vec![0; INBOX_CONTENT_MAX + 1]),
            Err(VaultError::TooLarge)
        ),
        "one byte over the content limit"
    );
}

#[test]
fn sealed_max_bounds_every_output() {
    let worst = (0..=INBOX_CONTENT_MAX)
        .map(|len| padded_len(len).unwrap() + HEADER_LEN + TAG_LEN)
        .max()
        .unwrap();
    assert!(worst <= INBOX_SEALED_MAX, "every payload size fits");
    assert_eq!(
        sealed_size(padded_len(INBOX_CONTENT_MAX).unwrap()),
        4_325_461,
        "the largest is 4 MiB + 128 KiB + 85"
    );
}

#[test]
fn inbox_key_bytes_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let bytes = key.to_bytes();
    assert_eq!(bytes.len(), INBOX_KEY_LEN);
    let back = InboxKey::from_bytes(&bytes).unwrap();
    assert_eq!(back, key);
    assert_eq!(back.to_bytes(), bytes);
}

#[test]
fn malformed_inbox_key_bytes_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let bytes = InboxKey::of(&vault).unwrap().to_bytes();
    for len in (0..=INBOX_KEY_LEN + 8).filter(|len| *len != INBOX_KEY_LEN) {
        let mut cut = bytes.clone();
        cut.resize(len, 0);
        assert!(
            matches!(InboxKey::from_bytes(&cut), Err(VaultError::Damaged)),
            "length {len}"
        );
    }
    let mut magic = bytes;
    magic[0] ^= 1;
    assert!(
        matches!(InboxKey::from_bytes(&magic), Err(VaultError::Damaged)),
        "magic"
    );
    assert!(
        matches!(InboxKey::from_bytes(&[]), Err(VaultError::Damaged)),
        "empty"
    );
}
